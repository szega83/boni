//! Compositing, canvas composition and output-size validation.

use image::{Rgba, RgbaImage, imageops};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Right,
    Left,
    Bottom,
    Top,
}

/// Paste Special: add the clipboard picture on one side of the picture (the canvas grows).
pub fn append_side(img: &RgbaImage, clip: &RgbaImage, side: Side, fill: Rgba<u8>) -> RgbaImage {
    let (w, h) = img.dimensions();
    let (cw, ch) = clip.dimensions();
    let (nw, nh, ip, cp) = match side {
        Side::Right => (w + cw, h.max(ch), (0, 0), (w as i64, 0)),
        Side::Left => (w + cw, h.max(ch), (cw as i64, 0), (0, 0)),
        Side::Bottom => (w.max(cw), h + ch, (0, 0), (0, h as i64)),
        Side::Top => (w.max(cw), h + ch, (0, ch as i64), (0, 0)),
    };
    let mut out = RgbaImage::from_pixel(nw, nh, fill);
    imageops::replace(&mut out, img, ip.0, ip.1);
    imageops::replace(&mut out, clip, cp.0, cp.1);
    out
}

/// Straight-alpha "source over": lays the colour `rgb` with coverage `a` (0..1) over the pixel `d`. On an opaque pixel
/// this is the plain mix of the two colours; on a (partly) transparent one the colour counts in proportion to what is
/// behind it, so that drawing on a transparent canvas shows up.
pub fn over(d: &mut Rgba<u8>, rgb: [u8; 3], a: f32) {
    let a = a.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    if d[3] == 255 {
        for c in 0..3 {
            d[c] = (d[c] as f32 * (1.0 - a) + rgb[c] as f32 * a).round() as u8;
        }
        return;
    }
    let da = d[3] as f32 / 255.0;
    let out_a = a + da * (1.0 - a);
    for c in 0..3 {
        d[c] = ((rgb[c] as f32 * a + d[c] as f32 * da * (1.0 - a)) / out_a)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    d[3] = (out_a * 255.0).round() as u8;
}

/// Lay `ov` over `base` with its top-left corner at (x, y); `opacity` 0..1 multiplies the overlay's own alpha.
pub fn overlay_image(base: &RgbaImage, ov: &RgbaImage, x: i64, y: i64, opacity: f32) -> RgbaImage {
    let mut out = base.clone();
    for (ox, oy, p) in ov.enumerate_pixels() {
        let (dx, dy) = (x + ox as i64, y + oy as i64);
        if !(0..i64::from(base.width())).contains(&dx) {
            continue;
        }
        if !(0..i64::from(base.height())).contains(&dy) {
            continue;
        }
        let a = (p[3] as f32 / 255.0) * opacity.clamp(0.0, 1.0);
        over(
            out.get_pixel_mut(dx as u32, dy as u32),
            [p[0], p[1], p[2]],
            a,
        );
    }
    out
}

/// Colour overlay on a rectangle (the whole picture when `rect` covers it).
pub fn overlay_color(
    base: &RgbaImage,
    rect: (u32, u32, u32, u32),
    color: [u8; 3],
    opacity: f32,
) -> RgbaImage {
    let mut out = base.clone();
    let a = opacity.clamp(0.0, 1.0);
    for y in rect.1..(rect.1 + rect.3).min(base.height()) {
        for x in rect.0..(rect.0 + rect.2).min(base.width()) {
            over(out.get_pixel_mut(x, y), color, a);
        }
    }
    out
}

/// Frame around (`outside`: the picture grows) or over the edges (inside) of the picture. Widths: left, top, right, bottom.
pub fn add_frame(img: &RgbaImage, wd: [u32; 4], color: Rgba<u8>, outside: bool) -> RgbaImage {
    let (w, h) = img.dimensions();
    if outside {
        let mut out = RgbaImage::from_pixel(w + wd[0] + wd[2], h + wd[1] + wd[3], color);
        imageops::replace(&mut out, img, wd[0] as i64, wd[1] as i64);
        out
    } else {
        let mut out = img.clone();
        for (x, y, p) in out.enumerate_pixels_mut() {
            if x < wd[0] || y < wd[1] || x + wd[2] >= w || y + wd[3] >= h {
                *p = color;
            }
        }
        out
    }
}

/// Most pixels a picture made by the program may have (256 million = 1 GiB of RGBA); larger results are refused
/// with a message instead of exhausting the memory. **Estimated** limit.
pub const MAX_OUTPUT_PIXELS: u64 = 256 * 1024 * 1024;

/// Checks the size of a picture that is about to be made (all arithmetic in 64 bits, so that it cannot overflow).
pub fn check_output_size(w: u64, h: u64) -> Result<(u32, u32), String> {
    if w == 0 || h == 0 {
        return Err("The picture would be empty.".into());
    }
    if w > u32::MAX as u64 || h > u32::MAX as u64 || w * h > MAX_OUTPUT_PIXELS {
        return Err(format!(
            "The result would be {w} x {h} pixels, more than the {} million pixels the program can handle.",
            MAX_OUTPUT_PIXELS / 1_000_000
        ));
    }
    Ok((w as u32, h as u32))
}

/// Size of the picture `tile_image` makes.
pub fn tile_size(w: u32, h: u32, cols: u32, rows: u32, space: u32) -> Result<(u32, u32), String> {
    let (cols, rows) = (cols.max(1) as u64, rows.max(1) as u64);
    check_output_size(
        cols * w as u64 + (cols - 1) * space as u64,
        rows * h as u64 + (rows - 1) * space as u64,
    )
}

/// Size of the picture `panorama` makes.
pub fn panorama_size(
    sizes: &[(u32, u32)],
    vertical: bool,
    space: u32,
) -> Result<(u32, u32), String> {
    if sizes.is_empty() {
        return Ok((1, 1));
    }
    let gaps = space as u64 * (sizes.len() as u64 - 1);
    let sum = |f: fn(&(u32, u32)) -> u32| sizes.iter().map(|s| f(s) as u64).sum::<u64>();
    let max = |f: fn(&(u32, u32)) -> u32| sizes.iter().map(|s| f(s) as u64).max().unwrap_or(1);
    if vertical {
        check_output_size(max(|s| s.0), sum(|s| s.1) + gaps)
    } else {
        check_output_size(sum(|s| s.0) + gaps, max(|s| s.1))
    }
}

/// Repeat the picture `cols` x `rows` times with `space` pixels between the copies.
pub fn tile_image(
    img: &RgbaImage,
    cols: u32,
    rows: u32,
    space: u32,
    color: Rgba<u8>,
) -> Result<RgbaImage, String> {
    let (w, h) = img.dimensions();
    let (cols, rows) = (cols.max(1), rows.max(1));
    let (ow, oh) = tile_size(w, h, cols, rows, space)?;
    let mut out = RgbaImage::from_pixel(ow, oh, color);
    for r in 0..rows {
        for c in 0..cols {
            imageops::replace(
                &mut out,
                img,
                c as i64 * (w + space) as i64,
                r as i64 * (h + space) as i64,
            );
        }
    }
    Ok(out)
}

/// Simple panorama: the pictures side by side (or one under the other) with spacing.
pub fn panorama(
    imgs: &[RgbaImage],
    vertical: bool,
    space: u32,
    color: Rgba<u8>,
) -> Result<RgbaImage, String> {
    if imgs.is_empty() {
        return Ok(RgbaImage::new(1, 1));
    }
    let sizes: Vec<(u32, u32)> = imgs.iter().map(|i| i.dimensions()).collect();
    let (w, h) = panorama_size(&sizes, vertical, space)?;
    let mut out = RgbaImage::from_pixel(w, h, color);
    let mut pos = 0i64;
    for i in imgs {
        if vertical {
            imageops::replace(&mut out, i, 0, pos);
            pos += (i.height() + space) as i64;
        } else {
            imageops::replace(&mut out, i, pos, 0);
            pos += (i.width() + space) as i64;
        }
    }
    Ok(out)
}
