//! Perturbation: one reference orbit computed with as many digits as the zoom needs (far
//! beyond 64-bit floating point), and every pixel followed as a small difference from it.
//! The graphics card follows the differences in single precision (down to pixels of about
//! 10⁻³⁰); the processor follows them in 64-bit precision, whose exponent reaches 10⁻³⁰⁰,
//! so zooms go as deep as the extended centre allows.

use std::sync::atomic::{AtomicU32, Ordering};

use rayon::prelude::*;

use super::cpu::BAILOUT2;
use super::{Cancel, INTERIOR, UNKNOWN};
use crate::bigfix::{limbs_for, Big, Num};
use crate::view::View;

/// A reference orbit and where its starting point sits in the picture.
pub struct Reference {
    /// Offset of the reference point from the picture's centre, in pixels (each a whole
    /// number plus a half, like the pixel centres).
    pub px: f64,
    pub py: f64,
    /// Z₀ = 0, Z₁, …; at least two values.
    pub orbit: Vec<[f64; 2]>,
    /// Bits used for the orbit.
    pub bits: u32,
}

/// The orbit Z₀ = 0, Zₙ₊₁ = Zₙ² + C computed with `k` words of precision. It stops after
/// the first value that escapes, after `max_iter` steps or at `max_len` values.
pub fn big_orbit(cx: &Big, cy: &Big, k: usize, max_iter: u32, max_len: usize, cancel: &Cancel<'_>) -> Vec<[f64; 2]> {
    let mut orbit = Vec::with_capacity((max_iter as usize + 1).min(max_len).min(1 << 22));
    orbit.push([0.0, 0.0]);
    let (cx, cy) = (Num::from_big(cx, k), Num::from_big(cy, k));
    let (mut x, mut y) = (Num::zero(k), Num::zero(k));
    for n in 0..max_iter.max(1) {
        let x2 = x.mul(&x);
        let y2 = y.mul(&y);
        let xy = x.mul(&y);
        x = x2.sub(&y2).add(&cx);
        y = xy.add(&xy).add(&cy);
        let (fx, fy) = (x.to_f64(), y.to_f64());
        orbit.push([fx, fy]);
        if fx * fx + fy * fy > BAILOUT2 || orbit.len() >= max_len.max(2) {
            break;
        }
        if n % 65536 == 65535 && cancel() {
            break;
        }
    }
    orbit
}

/// Follow one pixel whose distance from the reference point is (`dcx`, `dcy`): the smooth
/// iteration count, [`INTERIOR`] or [`UNKNOWN`]. When the full value comes closer to zero
/// than the difference, or the reference runs out, the difference is moved onto the start
/// of the reference ("rebasing"), which keeps it small and accurate.
pub fn iterate_perturbed(orbit: &[[f64; 2]], dcx: f64, dcy: f64, max_iter: u32) -> f32 {
    let last = orbit.len() - 1;
    let (mut dx, mut dy) = (0.0f64, 0.0f64);
    let mut m = 0usize;
    // Cycle detection on the whole state (exact repeats of reference index and difference).
    let (mut sdx, mut sdy, mut sm) = (f64::NAN, f64::NAN, usize::MAX);
    let mut next_save = 8u32;
    for n in 1..=max_iter {
        let [zx, zy] = orbit[m];
        let ndx = 2.0 * (zx * dx - zy * dy) + (dx * dx - dy * dy) + dcx;
        dy = 2.0 * (zx * dy + zy * dx) + 2.0 * dx * dy + dcy;
        dx = ndx;
        m += 1;
        let (x, y) = (orbit[m][0] + dx, orbit[m][1] + dy);
        let mz = x * x + y * y;
        if mz > BAILOUT2 {
            return (n as f64 + 1.0 - (0.5 * mz.ln()).log2()).max(0.0) as f32;
        }
        if mz < dx * dx + dy * dy || m >= last {
            dx = x;
            dy = y;
            m = 0;
        }
        if dx == sdx && dy == sdy && m == sm {
            return INTERIOR;
        }
        if n == next_save {
            (sdx, sdy, sm) = (dx, dy, m);
            next_save = next_save.saturating_mul(2);
        }
    }
    UNKNOWN
}

/// Choose the reference for a `w`×`h` picture of `view` and compute its orbit: first the
/// centre's orbit, then, among a coarse grid of points followed against it, the one that
/// keeps iterating longest (pixels that outlast the reference lose accuracy).
pub fn reference(view: &View, w: u32, h: u32, max_iter: u32, max_len: usize, cancel: &Cancel<'_>) -> Reference {
    let ps = view.pixel_size(h);
    let k = limbs_for(ps);
    let bits = 64 * (k as u32 - 1);
    // The reference sits on a pixel centre, so every pixel is a whole number of pixels away.
    let (ox, oy) = (0.5 * ((w + 1) % 2) as f64, 0.5 * ((h + 1) % 2) as f64);
    let at = |px: f64, py: f64| view.offset(px * ps, -py * ps);
    let first = at(ox, oy);
    let orbit0 = big_orbit(&first.x, &first.y, k, max_iter, max_len, cancel);

    let (gx, gy) = (24u32, 14u32);
    let mut points: Vec<(f64, f64)> = vec![(ox, oy)];
    for j in 0..gy {
        for i in 0..gx {
            let px = ((i as f64 + 0.5) / gx as f64 * w as f64).floor();
            let py = ((j as f64 + 0.5) / gy as f64 * h as f64).floor();
            points.push((px + 0.5 - w as f64 * 0.5, py + 0.5 - h as f64 * 0.5));
        }
    }
    let scored: Vec<(f64, f64, f64)> = points
        .par_iter()
        .map(|&(px, py)| {
            if cancel() {
                return (px, py, -1.0);
            }
            let v = iterate_perturbed(&orbit0, (px - ox) * ps, -(py - oy) * ps, max_iter);
            let score = if v == INTERIOR {
                f64::INFINITY
            } else if v == UNKNOWN {
                max_iter as f64 + 1.0
            } else {
                v as f64
            };
            (px, py, score)
        })
        .collect();
    let (bx, by) = scored
        .into_iter()
        .max_by(|a, b| {
            a.2.total_cmp(&b.2)
                // On a tie, the point nearest the centre.
                .then((b.0 * b.0 + b.1 * b.1).total_cmp(&(a.0 * a.0 + a.1 * a.1)))
        })
        .map(|(px, py, _)| (px, py))
        .unwrap_or((ox, oy));
    if (bx, by) == (ox, oy) || cancel() {
        return Reference { px: ox, py: oy, orbit: orbit0, bits };
    }
    let best = at(bx, by);
    let orbit = big_orbit(&best.x, &best.y, k, max_iter, max_len, cancel);
    Reference { px: bx, py: by, orbit, bits }
}

/// Calculate a `w`×`h` picture on the processor with an extended-precision reference.
/// Returns `None` when cancelled, otherwise the values and the bits used.
pub fn render_cpu(
    view: &View,
    w: u32,
    h: u32,
    max_iter: u32,
    cancel: &Cancel<'_>,
    progress: Option<&AtomicU32>,
) -> Option<(Vec<f32>, u32)> {
    let r = reference(view, w, h, max_iter, usize::MAX, cancel);
    if cancel() {
        return None;
    }
    let ps = view.pixel_size(h);
    let (wu, hu) = (w as usize, h as usize);
    let mut data = vec![0f32; wu * hu];
    data.par_chunks_mut(wu).enumerate().for_each(|(row, out)| {
        if cancel() {
            return;
        }
        let py = row as f64 + 0.5 - h as f64 * 0.5;
        let dcy = -(py - r.py) * ps;
        for (col, v) in out.iter_mut().enumerate() {
            let px = col as f64 + 0.5 - w as f64 * 0.5;
            *v = iterate_perturbed(&r.orbit, (px - r.px) * ps, dcy, max_iter);
        }
        if let Some(pr) = progress {
            pr.fetch_add(1, Ordering::Relaxed);
        }
    });
    (!cancel()).then_some((data, r.bits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compute::cpu;

    #[test]
    fn perturbation_matches_direct_calculation_when_zoomed_in() {
        let view = View::new(-0.743_643_887_037_158_7, 0.131_825_904_205_311_97, 1.0e-9);
        let (w, h) = (64u32, 36u32);
        let never = || false;
        let (data, _) = render_cpu(&view, w, h, 5000, &never, None).unwrap();
        let ps = view.pixel_size(h);
        let mut same = 0;
        for row in 0..h {
            for col in 0..w {
                let dx = col as f64 + 0.5 - w as f64 * 0.5;
                let dy = row as f64 + 0.5 - h as f64 * 0.5;
                let direct = cpu::iterate(view.cx() + dx * ps, view.cy() - dy * ps, 5000);
                let pert = data[(row * w + col) as usize];
                if (direct < 0.0 && pert < 0.0) || (direct - pert).abs() < 0.5 {
                    same += 1;
                }
            }
        }
        let share = same as f64 / (w * h) as f64;
        assert!(share > 0.9, "only {share} of pixels match");
    }

    /// At zoom 10⁴⁷, on the real axis: points just left of the tip −2 escape, points just
    /// right of it belong to the set (the real interval [−2, ¼] is inside it). 64-bit
    /// numbers can't even tell these points apart.
    #[test]
    fn tip_of_the_set_at_zoom_1e47() {
        let view = View { x: Big::from_f64(-2.0), y: Big::ZERO, scale: 5e-48 };
        let never = || false;
        let (row, bits) = render_cpu(&view, 40, 1, 3000, &never, None).unwrap();
        assert!(bits >= 192, "{bits}");
        for (col, v) in row.iter().enumerate() {
            if col < 20 {
                assert!(*v >= 0.0, "column {col} (left of −2) should escape: {v}");
            } else {
                assert!(*v < 0.0, "column {col} (right of −2) should stay: {v}");
            }
        }
    }

    /// Far beyond 64-bit precision: the same place drawn at two zooms 10⁵ apart must agree
    /// where they overlap (the inner picture is the centre of the outer one, magnified).
    #[test]
    fn extended_precision_is_self_consistent() {
        // Around the tip of the set at −2, where nearby points escape after a number of
        // steps that depends on their distance: 64-bit numbers would see one flat colour.
        let centre = View {
            x: Big::parse("-1.9999999999999999999999999999997").unwrap(),
            y: Big::parse("0.0000000000000000000000000000002").unwrap(),
            scale: 1e-30,
        };
        assert!(centre.needs_extended(100));
        let never = || false;
        // Outer: 500×500 over 2e-30; inner: 10×10 over 4e-32 = the outer's middle 10 pixels.
        let (outer, bits) = render_cpu(&centre, 500, 500, 5000, &never, None).unwrap();
        let mut inner_view = centre;
        inner_view.scale = 2e-32;
        let (inner, _) = render_cpu(&inner_view, 10, 10, 5000, &never, None).unwrap();
        assert!(bits >= 128, "{bits}");
        let mut same = 0;
        for r in 0..10 {
            for c in 0..10 {
                let a = outer[(245 + r) * 500 + 245 + c];
                let b = inner[r * 10 + c];
                if (a < 0.0 && b < 0.0) || (a - b).abs() < 0.5 {
                    same += 1;
                }
            }
        }
        assert!(same >= 90, "{same}/100 pixels agree");
        // And the picture has detail (many different values, not one flat colour).
        let mut levels: Vec<i64> = outer.iter().filter(|v| **v >= 0.0).map(|v| (*v * 4.0) as i64).collect();
        levels.sort_unstable();
        levels.dedup();
        assert!(levels.len() > 20, "only {} different values", levels.len());
    }
}
