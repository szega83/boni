//! Panorama inputs, optional filename labels and assembly.

use super::*;
use crate::textdraw::{self, FontChoice};

pub(super) fn build_panorama(
    files: &[PathBuf],
    vertical: bool,
    space: u32,
    color: [u8; 3],
    names: bool,
) -> Result<(RgbaImage, usize), String> {
    // Refuse oversized output before decoding the pictures.
    let sizes: Vec<_> = files
        .iter()
        .filter_map(|path| image_io::oriented_dimensions(path))
        .collect();
    ops::panorama_size(&sizes, vertical, space)?;
    let mut images = Vec::new();
    let mut failed = Vec::new();
    for path in files {
        match load_image(path) {
            Ok((mut img, _, _)) => {
                if names {
                    draw_filename(&mut img, path);
                }
                images.push(img);
            }
            Err(error) => failed.push(format!("{}: {error}", path.display())),
        }
    }
    if images.is_empty() {
        return Err(format!("No picture could be read.\n{}", failed.join("\n")));
    }
    Ok((
        ops::panorama(&images, vertical, space, px(color))?,
        failed.len(),
    ))
}

fn draw_filename(img: &mut RgbaImage, path: &Path) {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    let size = (img.height() as f32 / 24.0).clamp(12.0, 64.0);
    let y = (img.height() as f32 - size * 1.6) as i32;
    for (origin, color) in [((7, y + 1), [0; 3]), ((6, y), [255; 3])] {
        textdraw::draw_text(
            img,
            &name,
            origin,
            textdraw::TextStyle {
                size,
                font: FontChoice::Sans,
                color,
                opacity: 1.0,
                bold: true,
            },
        );
    }
}
