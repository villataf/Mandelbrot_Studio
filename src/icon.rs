//! The application icon: a Mandelbrot set on a dark rounded square, drawn by the program's
//! own calculation. The picture files in `assets/` are made by the ignored test
//! `make_icon_files` (`cargo test make_icon_files -- --ignored`); the window icon is read
//! from `assets/icon-256.png`, built into the program.

use std::sync::Arc;

use eframe::egui;

/// The icon built into the program.
const ICON_PNG: &[u8] = include_bytes!("../assets/icon-256.png");

/// The window icon (title bar and task bar on Windows and Linux/X11, Dock on macOS).
pub fn window_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(egui::IconData { rgba: img.into_raw(), width, height }))
}

/// Draw the icon at `size`×`size` pixels, RGBA.
#[cfg(test)]
pub fn draw(size: u32) -> Vec<u8> {
    use crate::compute::{cpu, FractalParams};
    use crate::palette::{colorize_supersampled, ColorMap, ColorSettings, Lut};
    use crate::view::View;

    let ss = 4usize;
    let n = size as usize;
    let params = FractalParams { view: View::new(-0.72, 0.0, 1.32), max_iter: 400 };
    let never = || false;
    let data = cpu::render(&params, size * ss as u32, size * ss as u32, &never, None).unwrap();
    let mut colors = ColorSettings::default();
    colors.palette.interior = [8, 10, 28];
    colors.density = 1.4;
    let rgb = colorize_supersampled(&data, n, n, ss, &Lut::new(&colors.palette), ColorMap::from(&colors));

    // Rounded square: corners transparent, edge softened over one pixel.
    let radius = size as f32 * 0.2;
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let cx = fx.clamp(radius, size as f32 - radius);
            let cy = fy.clamp(radius, size as f32 - radius);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let alpha = (radius - d + 0.5).clamp(0.0, 1.0);
            let i = (y * n + x) * 4;
            out[i..i + 3].copy_from_slice(&rgb[(y * n + x) * 3..(y * n + x) * 3 + 3]);
            out[i + 3] = (alpha * 255.0).round() as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_icon_loads() {
        let icon = window_icon().expect("icon decodes");
        assert_eq!((icon.width, icon.height), (256, 256));
        // Transparent corner, opaque middle.
        assert_eq!(icon.rgba[3], 0);
        let mid = (128 * 256 + 128) * 4;
        assert_eq!(icon.rgba[mid + 3], 255);
    }

    /// Writes assets/icon-*.png and assets/icon.ico. Run by hand when the design changes.
    #[test]
    #[ignore]
    fn make_icon_files() {
        use image::codecs::ico::{IcoEncoder, IcoFrame};
        use image::{ExtendedColorType, ImageEncoder};

        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        std::fs::create_dir_all(&dir).unwrap();
        let mut frames = Vec::new();
        for size in [16u32, 24, 32, 48, 64, 128, 256, 512, 1024] {
            let rgba = draw(size);
            let path = dir.join(format!("icon-{size}.png"));
            let file = std::fs::File::create(&path).unwrap();
            image::codecs::png::PngEncoder::new(file)
                .write_image(&rgba, size, size, ExtendedColorType::Rgba8)
                .unwrap();
            if size <= 256 {
                frames.push(IcoFrame::as_png(&rgba, size, size, ExtendedColorType::Rgba8).unwrap());
            }
        }
        let ico = std::fs::File::create(dir.join("icon.ico")).unwrap();
        IcoEncoder::new(ico).encode_images(&frames).unwrap();
    }
}
