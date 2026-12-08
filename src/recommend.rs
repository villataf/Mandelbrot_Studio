//! Suggesting how many iterations a place needs.

use rayon::prelude::*;

use crate::compute::{cpu, perturb, Cancel, UNKNOWN};
use crate::view::{View, BASE_SCALE};

/// A suggested iteration count and how it was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Recommendation {
    pub iterations: u32,
    pub reason: String,
}

/// A rule of thumb from the zoom depth alone.
pub fn heuristic(view: &View) -> u32 {
    let depth = (BASE_SCALE / view.scale).log10().max(0.0);
    round_nice(100.0 + 60.0 * depth.powf(1.6))
}

/// Round to two significant figures.
pub fn round_nice(v: f64) -> u32 {
    if v < 100.0 {
        return v.round().max(16.0) as u32;
    }
    let mag = 10f64.powf(v.log10().floor() - 1.0);
    ((v / mag).round() * mag) as u32
}

/// Height in pixels assumed for "one pixel" of the picture on screen.
const SCREEN_HEIGHT: f64 = 1100.0;
/// Pairs of neighbouring sample points (one inside the set, one outside) followed to the
/// edge of the set.
const MAX_EDGES: usize = 600;

/// Escape count at a point given as an offset from the view's centre.
fn escape_at(view: &View, dx: f64, dy: f64, cap: u32) -> f32 {
    if view.needs_extended(SCREEN_HEIGHT as u32) {
        // Beyond 64 bits the offset is added exactly, then the point is followed with the
        // extended method (a one-pixel picture centred there).
        let p = view.offset(dx, dy);
        let tiny = View { scale: view.scale * 1e-6, ..p };
        perturb::render_cpu(&tiny, 1, 1, cap, &|| false, None).map(|r| r.0[0]).unwrap_or(UNKNOWN)
    } else {
        cpu::iterate(view.cx() + dx, view.cy() + dy, cap)
    }
}

/// Suggest iterations for a place in two ways and take the larger:
///
/// 1. the slowest-escaping points of a sample grid (99.5% of them escape within the
///    suggestion), which matters where the picture is made of filaments only;
/// 2. the edge of the set: wherever a sample point inside the set sits next to one
///    outside, the edge between them is found by halving the distance until the outside
///    point is less than one screen pixel from it, and its escape count is recorded. Pixels
///    touching the set need about that many iterations, otherwise they turn black and the
///    set looks fatter than it is (a mini-Mandelbrot surrounded by a black blob).
///
/// Returns `None` when cancelled.
pub fn analyse(view: &View, aspect: f64, cancel: &Cancel<'_>) -> Option<Recommendation> {
    let rule = heuristic(view);
    let cap = (rule as u64 * 50).clamp(20_000, 500_000) as u32;
    let w = 128u32;
    let h = ((w as f64 / aspect.max(0.2)).round() as u32).clamp(32, 128);
    let ps = 2.0 * view.scale / h as f64;
    let off = |c: f64, r: f64| ((c + 0.5 - w as f64 * 0.5) * ps, -(r + 0.5 - h as f64 * 0.5) * ps);
    let values: Vec<f32> = if view.needs_extended(h) {
        // Beyond 64-bit precision: the same sample with the extended-precision method.
        perturb::render_cpu(view, w, h, cap, cancel, None)?.0
    } else {
        let (vcx, vcy) = (view.cx(), view.cy());
        (0..h)
            .into_par_iter()
            .flat_map_iter(|row| {
                (0..w).map(move |col| {
                    if cancel() {
                        return UNKNOWN;
                    }
                    let (dx, dy) = off(col as f64, row as f64);
                    cpu::iterate(vcx + dx, vcy + dy, cap)
                })
            })
            .collect()
    };
    if cancel() {
        return None;
    }
    let mut escaped: Vec<f32> = values.iter().copied().filter(|v| *v >= 0.0).collect();
    if escaped.is_empty() {
        return Some(Recommendation {
            iterations: rule,
            reason: "zona interna all'insieme: valore stimato dallo zoom".into(),
        });
    }
    escaped.sort_by(|a, b| a.total_cmp(b));
    let idx = ((escaped.len() as f64 * 0.995) as usize).min(escaped.len() - 1);
    let slow = escaped[idx] as f64;
    let bulk = slow * 1.25 + 64.0;

    // 2. The edge of the set: neighbouring sample points, one inside (or undecided), one out.
    let at = |c: u32, r: u32| values[(r * w + c) as usize];
    let mut pairs: Vec<((u32, u32), (u32, u32))> = Vec::new();
    for r in 0..h {
        for c in 0..w {
            if at(c, r) >= 0.0 {
                continue;
            }
            for (nc, nr) in [(c + 1, r), (c, r + 1), (c.wrapping_sub(1), r), (c, r.wrapping_sub(1))] {
                if nc < w && nr < h && at(nc, nr) >= 0.0 {
                    pairs.push(((c, r), (nc, nr)));
                }
            }
        }
    }
    // Spread evenly when there are many.
    let step = (pairs.len() / MAX_EDGES).max(1);
    let screen_pixel = 2.0 * view.scale / SCREEN_HEIGHT;
    let mut edge: Vec<f32> = pairs
        .par_iter()
        .step_by(step)
        .filter_map(|&((ic, ir), (oc, or))| {
            if cancel() {
                return None;
            }
            let (mut ix, mut iy) = off(ic as f64, ir as f64);
            let (mut ox, mut oy) = off(oc as f64, or as f64);
            let mut out_value = at(oc, or);
            while ((ox - ix).powi(2) + (oy - iy).powi(2)).sqrt() > screen_pixel {
                let (mx, my) = ((ix + ox) * 0.5, (iy + oy) * 0.5);
                let v = escape_at(view, mx, my, cap);
                if v >= 0.0 {
                    (ox, oy, out_value) = (mx, my, v);
                } else {
                    (ix, iy) = (mx, my);
                }
            }
            Some(out_value)
        })
        .collect();
    if cancel() {
        return None;
    }
    let mut border = 0.0;
    if !edge.is_empty() {
        edge.sort_by(|a, b| a.total_cmp(b));
        // Three edge pixels in four get their colour; the rest are the deepest spots of the
        // edge (necks and cusps), which would need far more for very little.
        border = edge[((edge.len() as f64 * 0.75) as usize).min(edge.len() - 1)] as f64;
    }
    let suggested = bulk.max(border * 1.15).max(100.0);
    let iterations = round_nice(suggested).min(cap);
    let reason = if border * 1.15 > bulk {
        format!(
            "bordo dell'insieme: a un pixel dal bordo i punti escono dopo circa {} iterazioni (analisi di {} punti e {} tratti di bordo)",
            border.ceil() as u64,
            values.len(),
            edge.len()
        )
    } else {
        format!(
            "analisi di {} punti: il 99,5% di quelli esterni esce entro {} iterazioni",
            values.len(),
            slow.ceil() as u64
        )
    };
    Some(Recommendation { iterations, reason })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeper_needs_more() {
        let shallow = View::default();
        let deep = View::new(-0.743_643_887_037_158_7, 0.131_825_904_205_311_97, 1e-8);
        let never = || false;
        let a = analyse(&shallow, 1.5, &never).unwrap();
        let b = analyse(&deep, 1.5, &never).unwrap();
        assert!(b.iterations > a.iterations, "{a:?} {b:?}");
        assert!(heuristic(&deep) > heuristic(&shallow));
    }

    #[test]
    fn rounding() {
        assert_eq!(round_nice(1234.0), 1200);
        assert_eq!(round_nice(56.0), 56);
    }
}

#[cfg(test)]
mod places {
    use super::*;

    fn suggest(v: View) -> (u32, std::time::Duration) {
        let never = || false;
        let t = std::time::Instant::now();
        let r = analyse(&v, 1.78, &never).unwrap();
        (r.iterations, t.elapsed())
    }

    /// The place of the person's screenshot: a mini-Mandelbrot that turned into a black blob
    /// with the 280 iterations suggested before; it needs at least 1600.
    #[test]
    fn mini_mandelbrot_gets_enough() {
        let (n, _) = suggest(View::new(-0.556990981, 0.635356702, 1.25 / 895.844));
        assert!(n >= 1600, "{n}");
    }

    #[test]
    #[ignore]
    fn print_places() {
        for (name, v) in [
            ("iniziale", View::default()),
            ("cavallucci", View::new(-0.743_643_887_037_158_7, 0.131_825_904_205_311_97, 2e-3)),
            ("elefanti", View::new(0.2825, 0.01, 0.02)),
            ("spirale", View::new(-0.088, 0.654, 0.012)),
            ("mini", View::new(-1.754_877_666_246_693, 0.0, 0.025)),
            ("profondo", View::new(-0.743_643_887_037_158_7, 0.131_825_904_205_311_97, 1e-9)),
            ("screenshot", View::new(-0.556990981, 0.635356702, 1.25 / 895.844)),
        ] {
            let (n, t) = suggest(v);
            println!("{name}: {n} in {t:?}");
        }
    }
}
