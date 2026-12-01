//! Position in the complex plane and the mapping between pixels and coordinates.
//!
//! The centre is kept as a [`Big`] fixed-point number (about 212 decimals), so zooming and
//! moving stay exact far beyond the 16 digits of 64-bit floating point. The half-height
//! `scale` stays an `f64`: its exponent reaches 10⁻³⁰⁰, more than enough.

use serde::{Deserialize, Serialize};

use crate::bigfix::Big;

/// Half of the visible height (in complex units) at zoom 1x.
pub const BASE_SCALE: f64 = 1.25;
/// Smallest half-height allowed: the deepest zoom the extended precision supports
/// (about 10¹⁸⁰×).
pub const MIN_SCALE: f64 = 1.0e-180;
/// Largest half-height allowed.
pub const MAX_SCALE: f64 = 8.0;
/// Below this pixel size (relative to the size of the numbers involved) 64-bit floating
/// point can no longer tell neighbouring pixels apart, and the extended precision takes over.
pub const EXTENDED_BELOW: f64 = 5.0e-15;

/// A view of the plane: its centre and half of its visible height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "ViewFile", into = "ViewFile")]
pub struct View {
    pub x: Big,
    pub y: Big,
    pub scale: f64,
}

/// How a view is written in files: the centre as rounded numbers (readable, and what older
/// versions wrote) and as full decimal text.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct ViewFile {
    cx: f64,
    cy: f64,
    scale: f64,
    re: Option<String>,
    im: Option<String>,
}

impl Default for ViewFile {
    fn default() -> Self {
        ViewFile { cx: -0.6, cy: 0.0, scale: BASE_SCALE, re: None, im: None }
    }
}

impl From<ViewFile> for View {
    fn from(f: ViewFile) -> View {
        let x = f.re.as_deref().and_then(Big::parse).unwrap_or_else(|| Big::from_f64(f.cx));
        let y = f.im.as_deref().and_then(Big::parse).unwrap_or_else(|| Big::from_f64(f.cy));
        let mut v = View { x, y, scale: f.scale };
        v.clamp();
        v
    }
}

impl From<View> for ViewFile {
    fn from(v: View) -> ViewFile {
        let digits = v.coordinate_decimals(1000) + 6;
        // The full decimal text only when the rounded number isn't already exact.
        let full = |c: &Big| (Big::from_f64(c.to_f64()) != *c).then(|| c.to_decimal(digits));
        ViewFile { cx: v.cx(), cy: v.cy(), scale: v.scale, re: full(&v.x), im: full(&v.y) }
    }
}

impl Default for View {
    fn default() -> Self {
        View::new(-0.6, 0.0, BASE_SCALE)
    }
}

impl View {
    pub fn new(cx: f64, cy: f64, scale: f64) -> View {
        View { x: Big::from_f64(cx), y: Big::from_f64(cy), scale }
    }

    /// Real part of the centre, rounded to 64-bit floating point.
    pub fn cx(&self) -> f64 {
        self.x.to_f64()
    }

    /// Imaginary part of the centre, rounded to 64-bit floating point.
    pub fn cy(&self) -> f64 {
        self.y.to_f64()
    }

    /// Size of one pixel in complex units for an image `height` pixels tall.
    pub fn pixel_size(&self, height: u32) -> f64 {
        2.0 * self.scale / height.max(1) as f64
    }

    /// Magnification relative to the starting view.
    pub fn zoom(&self) -> f64 {
        BASE_SCALE / self.scale
    }

    pub fn set_zoom(&mut self, zoom: f64) {
        self.scale = BASE_SCALE / zoom;
        self.clamp();
    }

    pub fn clamp(&mut self) {
        if !self.scale.is_finite() {
            self.scale = BASE_SCALE;
        }
        self.scale = self.scale.clamp(MIN_SCALE, MAX_SCALE);
        for c in [&mut self.x, &mut self.y] {
            let v = c.to_f64();
            if v > 4.0 {
                *c = Big::from_f64(4.0);
            } else if v < -4.0 {
                *c = Big::from_f64(-4.0);
            }
        }
    }

    /// Whether the zoom is at the deepest level allowed.
    pub fn at_precision_limit(&self) -> bool {
        self.scale <= MIN_SCALE * 1.0001
    }

    /// Pixel size relative to the size of the numbers involved (at least 2, the size of
    /// the orbits near the set).
    pub fn relative_pixel(&self, height: u32) -> f64 {
        let mag = self.cx().abs().max(self.cy().abs()).max(2.0);
        self.pixel_size(height) / mag
    }

    /// Whether an image `height` pixels tall needs more than 64-bit precision.
    pub fn needs_extended(&self, height: u32) -> bool {
        self.relative_pixel(height) < EXTENDED_BELOW
    }

    /// The view moved by a complex offset (added exactly).
    pub fn offset(&self, dx: f64, dy: f64) -> View {
        View { x: self.x.add(&Big::from_f64(dx)), y: self.y.add(&Big::from_f64(dy)), scale: self.scale }
    }

    /// Where `other`'s centre is relative to this one, as a complex offset.
    pub fn offset_to(&self, other: &View) -> (f64, f64) {
        (other.x.sub(&self.x).to_f64(), other.y.sub(&self.y).to_f64())
    }

    /// Complex coordinate of a point given in (continuous) pixel units of a `w`×`h` image,
    /// rounded to 64 bits (for display and quick sums).
    #[allow(dead_code)]
    pub fn pixel_to_complex(&self, px: f64, py: f64, w: f64, h: f64) -> (f64, f64) {
        let (dx, dy) = self.pixel_offset(px, py, w, h);
        (self.cx() + dx, self.cy() + dy)
    }

    /// Complex offset from the centre of the point under pixel (`px`, `py`).
    pub fn pixel_offset(&self, px: f64, py: f64, w: f64, h: f64) -> (f64, f64) {
        let ps = 2.0 * self.scale / h;
        ((px - w * 0.5) * ps, -(py - h * 0.5) * ps)
    }

    /// The exact point under pixel (`px`, `py`), as a view centred there (same scale).
    pub fn at_pixel(&self, px: f64, py: f64, w: f64, h: f64) -> View {
        let (dx, dy) = self.pixel_offset(px, py, w, h);
        self.offset(dx, dy)
    }

    /// Zoom by `factor` (>1 zooms in) keeping the point under (px, py) fixed.
    #[allow(dead_code)]
    pub fn zoom_at(&mut self, px: f64, py: f64, w: f64, h: f64, factor: f64) {
        let point = self.at_pixel(px, py, w, h);
        self.scale = (self.scale / factor).clamp(MIN_SCALE, MAX_SCALE);
        let (dx, dy) = self.pixel_offset(px, py, w, h);
        *self = View { scale: self.scale, ..point.offset(-dx, -dy) };
        self.clamp();
    }

    /// Move the view by a number of pixels.
    pub fn pan_pixels(&mut self, dx: f64, dy: f64, h: f64) {
        let ps = 2.0 * self.scale / h;
        *self = self.offset(-dx * ps, dy * ps);
        self.clamp();
    }

    /// The centre a fraction `w` of the way from `from` to `to`, `rem` (= 1 − w, worked out
    /// by the caller as accurately as it can) being what is left. Counting from the nearer
    /// end keeps the rounding small at both ends, which matters when one end is a very deep
    /// view. The scale is left to the caller.
    pub fn lerp_centre(from: &View, to: &View, w: f64, rem: f64) -> View {
        let (dx, dy) = from.offset_to(to);
        if w <= 0.5 {
            from.offset(dx * w, dy * w)
        } else {
            to.offset(-dx * rem, -dy * rem)
        }
    }

    /// Number of decimals worth showing for coordinates at this zoom.
    pub fn coordinate_decimals(&self, height: u32) -> usize {
        let ps = self.pixel_size(height);
        ((-ps.log10()).ceil() as i64 + 3).clamp(4, 200) as usize
    }
}

/// Read a coordinate typed or saved as text: short numbers (17 significant digits or fewer)
/// are read as 64-bit numbers, so a number written from one reads back identical; longer
/// ones keep every digit.
pub fn parse_coordinate(s: &str) -> Option<Big> {
    let digits = s
        .chars()
        .take_while(|c| *c != 'e' && *c != 'E')
        .filter(|c| c.is_ascii_digit())
        .skip_while(|c| *c == '0')
        .count();
    if digits <= 17 {
        parse_number(s).filter(|v| v.abs() < 1e18).map(Big::from_f64)
    } else {
        Big::parse(s)
    }
}

/// A plain-text representation that survives a round trip exactly.
pub fn f64_exact(v: f64) -> String {
    format!("{v:?}")
}

/// Parse a number typed by a person: accepts a decimal comma and spaces.
pub fn parse_number(s: &str) -> Option<f64> {
    let cleaned: String = s
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\'' && *c != '_')
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let cleaned = cleaned.trim_end_matches(['x', 'X']);
    let v: f64 = cleaned.parse().ok()?;
    v.is_finite().then_some(v)
}

/// Human-friendly zoom, e.g. "1.25e+08×".
pub fn format_zoom(zoom: f64) -> String {
    if zoom < 1000.0 {
        format!("{zoom:.2}×")
    } else {
        format!("{zoom:.3e}×")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_point_under_cursor() {
        let mut v = View::default();
        let before = v.pixel_to_complex(100.0, 50.0, 800.0, 600.0);
        v.zoom_at(100.0, 50.0, 800.0, 600.0, 3.0);
        let after = v.pixel_to_complex(100.0, 50.0, 800.0, 600.0);
        assert!((before.0 - after.0).abs() < 1e-12);
        assert!((before.1 - after.1).abs() < 1e-12);
        assert!((v.zoom() - 3.0).abs() < 1e-9);
    }

    #[test]
    fn deep_moves_stay_exact() {
        // At zoom 1e40 a pan of one pixel is far below what f64 can add to the centre.
        let mut v = View::new(-0.743_643_887_037_158_7, 0.131_825_904_205_311_97, 1e-40);
        let start = v;
        v.pan_pixels(10.0, 0.0, 1000.0);
        let (dx, dy) = start.offset_to(&v);
        assert!((dx / (-10.0 * 2e-40 / 1000.0) - 1.0).abs() < 1e-9, "{dx}");
        assert_eq!(dy, 0.0);
        assert!(v.needs_extended(1000));
        assert!(!View::default().needs_extended(1000));
    }

    #[test]
    fn file_round_trip_keeps_every_digit() {
        let v = View {
            x: Big::parse("-1.7499999999999999999999999999999999999123456789").unwrap(),
            y: Big::parse("0.0000000000000000000000000000000000000987654321").unwrap(),
            scale: 1e-40,
        };
        let json = serde_json::to_string(&v).unwrap();
        let back: View = serde_json::from_str(&json).unwrap();
        let (dx, dy) = back.offset_to(&v);
        assert!(dx.abs() < 1e-48 && dy.abs() < 1e-48, "{dx} {dy}");
        assert_eq!(back.scale, v.scale);
        // Older files only have cx, cy and scale.
        let old: View = serde_json::from_str(r#"{"cx":-0.75,"cy":0.1,"scale":0.01}"#).unwrap();
        assert_eq!((old.cx(), old.cy(), old.scale), (-0.75, 0.1, 0.01));
    }

    #[test]
    fn parses_human_numbers() {
        assert_eq!(parse_number(" -0,75 "), Some(-0.75));
        assert_eq!(parse_number("1e10x"), Some(1e10));
        assert_eq!(parse_number("abc"), None);
        let x = -0.743_643_887_037_158_7_f64;
        assert_eq!(parse_number(&f64_exact(x)), Some(x));
    }
}
