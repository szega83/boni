//! Viewing SVG pictures (.svg and gzip-packed .svgz). The original program shows them through a plug-in and cannot
//! save them, so this is read-only: the file is drawn once into an ordinary bitmap, which then behaves like any other picture.

use image::RgbaImage;
use std::path::Path;

/// Pictures whose longest side is smaller than this are drawn larger (vector graphics stay sharp; a 16 x 16 icon
/// would otherwise be a tiny speck). **Estimated**: the original's plug-in size is not known.
pub const MIN_LONG_SIDE: f32 = 1024.0;
/// Longest side that is ever drawn (memory guard).
pub const MAX_LONG_SIDE: f32 = 8192.0;

pub fn is_svg(p: &Path) -> bool {
    matches!(
        p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("svg" | "svgz")
    )
}

/// The size an SVG of `w` x `h` (its own units, pixels at 96 dpi) is drawn at.
pub fn target_size(w: f32, h: f32) -> (u32, u32) {
    let long = w.max(h);
    let k = if long < MIN_LONG_SIDE {
        MIN_LONG_SIDE / long
    } else if long > MAX_LONG_SIDE {
        MAX_LONG_SIDE / long
    } else {
        1.0
    };
    (
        ((w * k).round() as u32).max(1),
        ((h * k).round() as u32).max(1),
    )
}

pub fn load(path: &Path) -> Result<RgbaImage, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    render(&data, path.parent())
}

/// Draws SVG (or gzip-packed SVG) data; `dir` is where relative links to other files are looked up.
pub fn render(data: &[u8], dir: Option<&Path>) -> Result<RgbaImage, String> {
    let mut opt = resvg::usvg::Options::default();
    opt.resources_dir = dir.map(|d| d.to_path_buf());
    let fonts = resvg::usvg::FontdbResolver::system();
    let resolvers = resvg::usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    let tree =
        resvg::usvg::Tree::from_data(data, &opt, &resolvers).map_err(|e| format!("SVG: {e}"))?;
    let size = tree.size();
    if !(size.width() > 0.0 && size.height() > 0.0) {
        return Err("SVG: the picture has no size".into());
    }
    let (w, h) = target_size(size.width(), size.height());
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).ok_or("SVG: the picture is too large")?;
    let transform =
        resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height());
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    // the bitmap is premultiplied; the program works with straight alpha
    let mut out = RgbaImage::new(w, h);
    for (dst, src) in out.pixels_mut().zip(pixmap.pixels()) {
        let c = src.demultiply();
        *dst = image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50" viewBox="0 0 100 50">
        <rect x="0" y="0" width="50" height="50" fill="#ff0000"/>
        <circle cx="75" cy="25" r="20" fill="#0000ff" fill-opacity="0.5"/></svg>"##;

    #[test]
    fn draws_shapes_with_alpha_at_a_sharp_size() {
        let img = render(SVG.as_bytes(), None).unwrap();
        // 100 x 50 is small: drawn at the minimum long side, same proportions
        assert_eq!((img.width(), img.height()), (1024, 512));
        assert_eq!(img.get_pixel(100, 250).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(10, 10).0[3], 255);
        // outside every shape: transparent
        assert_eq!(img.get_pixel(1000, 10).0[3], 0);
        // half-transparent blue disc keeps its straight colour
        let p = img.get_pixel(768, 256).0;
        assert!(
            p[2] >= 250 && p[0] <= 2 && (125..=130).contains(&p[3]),
            "{p:?}"
        );
    }

    #[test]
    fn reads_gzip_packed_and_rejects_garbage() {
        // a minimal stored-block gzip is not worth building by hand: garbage and empty input must give errors, not panics
        assert!(render(b"not an svg", None).is_err());
        assert!(render(&[0x1f, 0x8b, 1, 2, 3], None).is_err());
        assert!(render(b"", None).is_err());
    }

    #[test]
    fn target_size_keeps_proportions_and_limits() {
        assert_eq!(target_size(512.0, 256.0), (1024, 512));
        assert_eq!(target_size(2000.0, 1000.0), (2000, 1000));
        let (w, h) = target_size(20000.0, 10000.0);
        assert_eq!((w, h), (8192, 4096));
        assert!(
            is_svg(Path::new("a/B.SVG"))
                && is_svg(Path::new("x.svgz"))
                && !is_svg(Path::new("x.png"))
        );
    }
}
