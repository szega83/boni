//! Reading and writing picture files: which extensions are known, decoding (also SVG, view-only), and encoding through
//! a temporary file so that a failed save cannot damage an existing file.

use image::{DynamicImage, RgbaImage};
use std::path::{Path, PathBuf};

use crate::{fileops, svg};

pub(crate) const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "gif", "bmp", "dib", "tif", "tiff", "webp", "ico", "tga",
    "pbm", "pgm", "ppm", "pnm", "qoi", "hdr", "dds", "svg", "svgz",
];

pub(crate) fn is_image(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub(crate) fn is_jpeg(p: &Path) -> bool {
    matches!(
        p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("jpg" | "jpeg" | "jpe")
    )
}

pub(crate) fn load_image(path: &Path) -> Result<(RgbaImage, u32, String), String> {
    use image::ImageDecoder;
    if svg::is_svg(path) {
        return Ok((svg::load(path)?, 32, "SVG".into()));
    }
    let reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let format = reader
        .format()
        .map(|f| format!("{:?}", f).to_ascii_uppercase())
        .unwrap_or_default();
    let mut dec = reader.into_decoder().map_err(|e| e.to_string())?;
    let orient = dec
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut dynimg = DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
    // Apply EXIF orientation when loading the image.
    dynimg.apply_orientation(orient);
    let bpp = match dynimg.color() {
        image::ColorType::L8 => 8,
        image::ColorType::La8 => 16,
        image::ColorType::Rgb8 => 24,
        image::ColorType::Rgba8 => 32,
        other => other.bits_per_pixel() as u32,
    };
    Ok((dynimg.to_rgba8(), bpp, format))
}

/// Extensions the program can write (reading is wider: SVG, DDS and HDR are view-only).
pub(crate) const SAVE_EXTS: &[&str] = &[
    "jpg", "jpeg", "jpe", "png", "bmp", "tga", "tif", "tiff", "gif", "webp", "qoi", "ico", "pbm",
    "pgm", "ppm", "pnm",
];

/// The size a picture will have once it is loaded (EXIF orientation applied), read from the file header only; None if it
/// cannot be told without decoding (SVG, unknown files).
pub(crate) fn oriented_dimensions(path: &Path) -> Option<(u32, u32)> {
    use image::ImageDecoder;
    if svg::is_svg(path) {
        return None;
    }
    let mut dec = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let (w, h) = dec.dimensions();
    let turned = matches!(
        dec.orientation()
            .unwrap_or(image::metadata::Orientation::NoTransforms),
        image::metadata::Orientation::Rotate90
            | image::metadata::Orientation::Rotate270
            | image::metadata::Orientation::Rotate90FlipH
            | image::metadata::Orientation::Rotate270FlipH
    );
    Some(if turned { (h, w) } else { (w, h) })
}

pub(crate) fn can_save_as(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SAVE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

/// The file name a Save As answer is saved under: an answer without extension becomes a PNG, one with an extension
/// that cannot be written (for example .svg) is refused instead of being filled with a picture of another format.
pub(crate) fn save_target(p: &Path) -> Result<PathBuf, String> {
    if p.extension().is_none() {
        let mut s = p.as_os_str().to_os_string();
        s.push(".png");
        return Ok(PathBuf::from(s));
    }
    if can_save_as(p) {
        Ok(p.to_path_buf())
    } else {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_string();
        Err(format!(
            "Saving as .{ext} is not supported. Use PNG, JPG, BMP, GIF, TIFF, WebP, ICO, TGA or QOI."
        ))
    }
}

pub(crate) fn save_image(img: &RgbaImage, path: &Path, quality: u8) -> Result<(), String> {
    save_image_with(img, path, quality, true)
}

/// Writes the picture through a temporary file next to `path`, so that a failed write cannot damage an existing
/// file. With `replace` false an existing file is an error. The format is the one the requested name says.
pub(crate) fn save_image_with(
    img: &RgbaImage,
    path: &Path,
    quality: u8,
    replace: bool,
) -> Result<(), String> {
    if !can_save_as(path) {
        return Err(save_target(path)
            .err()
            .unwrap_or_else(|| "this file name has no extension".into()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    fileops::write_atomically(path, replace, |out| encode_image(img, &ext, out, quality))
}

/// Encodes into `out`; the data is flushed here, so that a failure while the last block is written is reported.
fn encode_image(
    img: &RgbaImage,
    ext: &str,
    out: &mut std::fs::File,
    quality: u8,
) -> Result<(), String> {
    use std::io::Write;
    let mut w = std::io::BufWriter::new(out);
    match ext {
        "jpg" | "jpeg" | "jpe" => {
            let rgb = DynamicImage::ImageRgba8(img.clone()).to_rgb8();
            let enc =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut w, quality.clamp(1, 100));
            rgb.write_with_encoder(enc).map_err(|e| e.to_string())?;
        }
        _ => {
            if ext == "ico" && (img.width() > 256 || img.height() > 256) {
                return Err("ICO images can be at most 256 x 256 pixels".into());
            }
            let format = image::ImageFormat::from_extension(ext)
                .ok_or_else(|| format!("Saving as .{ext} is not supported."))?;
            img.write_to(&mut w, format).map_err(|e| e.to_string())?;
        }
    }
    w.flush().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_for_the_panorama_check_follow_the_exif_orientation() {
        // a 40 x 20 JPEG whose EXIF says "rotate 90 degrees": loaded as 20 x 40
        let dir = std::env::temp_dir().join(format!("boni_orient_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let plain = dir.join("plain.jpg");
        save_image(
            &RgbaImage::from_pixel(40, 20, image::Rgba([90, 90, 90, 255])),
            &plain,
            90,
        )
        .unwrap();
        assert_eq!(oriented_dimensions(&plain), Some((40, 20)));
        let mut bytes = std::fs::read(&plain).unwrap();
        // APP1 Exif segment, big-endian TIFF with one entry: Orientation (0x0112) = 6
        let exif: Vec<u8> = [
            b"Exif\0\0".as_slice(),
            &[
                b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0,
                0, 0,
            ],
        ]
        .concat();
        let mut seg = vec![0xff, 0xe1];
        seg.extend(((exif.len() + 2) as u16).to_be_bytes());
        seg.extend(&exif);
        bytes.splice(2..2, seg);
        let turned = dir.join("turned.jpg");
        std::fs::write(&turned, &bytes).unwrap();
        let (img, _, _) = load_image(&turned).unwrap();
        assert_eq!(
            oriented_dimensions(&turned),
            Some((img.width(), img.height())),
            "the same size as the loaded picture"
        );
        assert_eq!((img.width(), img.height()), (20, 40));
        assert_eq!(oriented_dimensions(&dir.join("art.svg")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
