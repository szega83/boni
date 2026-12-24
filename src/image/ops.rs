//! Pixel operations for the image menu (rotate, flip, resize, colours, sharpen ...).

#[cfg(test)]
use image::imageops::FilterType;
use image::{Rgba, RgbaImage, imageops};

pub fn rotate_left(img: &RgbaImage) -> RgbaImage {
    imageops::rotate270(img)
}

pub fn rotate_right(img: &RgbaImage) -> RgbaImage {
    imageops::rotate90(img)
}

pub fn flip_h(img: &RgbaImage) -> RgbaImage {
    imageops::flip_horizontal(img)
}

pub fn flip_v(img: &RgbaImage) -> RgbaImage {
    imageops::flip_vertical(img)
}

pub fn crop(img: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> RgbaImage {
    imageops::crop_imm(img, x, y, w, h).to_image()
}

/// Change canvas size: new picture of `nw` x `nh` filled with `fill`, the old picture placed at
/// one of 9 anchor positions (0 = left top ... 4 = centre ... 8 = right bottom). When the canvas
/// is smaller the picture is cut.
pub fn change_canvas(
    img: &RgbaImage,
    nw: u32,
    nh: u32,
    anchor: usize,
    fill: Rgba<u8>,
) -> RgbaImage {
    let (nw, nh) = (nw.max(1), nh.max(1));
    let mut out = RgbaImage::from_pixel(nw, nh, fill);
    let (ow, oh) = (img.width() as i64, img.height() as i64);
    let ax = (anchor % 3) as i64; // 0 left, 1 centre, 2 right
    let ay = (anchor / 3) as i64; // 0 top, 1 middle, 2 bottom
    let ox = ((nw as i64 - ow) * ax) / 2;
    let oy = ((nh as i64 - oh) * ay) / 2;
    imageops::replace(&mut out, img, ox, oy);
    out
}

// ------------------------------------------------------------------ Edit menu helpers

/// Auto-crop borders: the border colour is the colour of the top-left pixel; rows and columns around the
/// picture that differ from it by at most `tol` in every channel are cut off. None = nothing to crop.
pub fn auto_crop_rect(img: &RgbaImage, tol: u8) -> Option<(u32, u32, u32, u32)> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let bg = *img.get_pixel(0, 0);
    let is_bg = |x: u32, y: u32| {
        let p = img.get_pixel(x, y);
        (0..3).all(|c| (p[c] as i32 - bg[c] as i32).unsigned_abs() as u8 <= tol)
    };
    let row_bg = |y: u32| (0..w).all(|x| is_bg(x, y));
    let col_bg = |x: u32, y0: u32, y1: u32| (y0..y1).all(|y| is_bg(x, y));
    let mut top = 0;
    while top < h && row_bg(top) {
        top += 1;
    }
    if top == h {
        return None; // the whole picture is border colour
    }
    let mut bottom = h;
    while bottom > top && row_bg(bottom - 1) {
        bottom -= 1;
    }
    let mut left = 0;
    while left < w && col_bg(left, top, bottom) {
        left += 1;
    }
    let mut right = w;
    while right > left && col_bg(right - 1, top, bottom) {
        right -= 1;
    }
    Some((left, top, right - left, bottom - top))
}

/// Direction of a strip: whole rows (a horizontal strip) or whole columns (a vertical one).
#[derive(Clone, Copy)]
enum Strip {
    Rows,
    Cols,
}

impl Strip {
    /// Size of the picture along the strip's own direction (rows: the height).
    fn extent(self, w: u32, h: u32) -> u32 {
        match self {
            Strip::Rows => h,
            Strip::Cols => w,
        }
    }

    /// Picture size after `len` more (or fewer) rows / columns.
    fn resized(self, w: u32, h: u32, len: i64) -> (u32, u32) {
        match self {
            Strip::Rows => (w, (h as i64 + len) as u32),
            Strip::Cols => ((w as i64 + len) as u32, h),
        }
    }

    /// Where the pixel at (x, y) lands when `len` rows / columns are opened up from position `at` on.
    fn shifted(self, x: u32, y: u32, at: u32, len: u32) -> (u32, u32) {
        let moved = |v: u32| if v < at { v } else { v + len };
        match self {
            Strip::Rows => (x, moved(y)),
            Strip::Cols => (moved(x), y),
        }
    }
}

fn remove_strip(img: &RgbaImage, kind: Strip, at: u32, len: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let along = kind.extent(w, h);
    let at = at.min(along);
    let len = len.min(along - at);
    if len >= along {
        return img.clone();
    }
    let (nw, nh) = kind.resized(w, h, -(len as i64));
    RgbaImage::from_fn(nw, nh, |x, y| {
        let (sx, sy) = kind.shifted(x, y, at, len);
        *img.get_pixel(sx, sy)
    })
}

fn insert_strip(img: &RgbaImage, kind: Strip, at: u32, len: u32, fill: Rgba<u8>) -> RgbaImage {
    let (w, h) = img.dimensions();
    let at = at.min(kind.extent(w, h));
    let (nw, nh) = kind.resized(w, h, len as i64);
    let mut out = RgbaImage::from_pixel(nw, nh, fill);
    for (x, y, p) in img.enumerate_pixels() {
        let (dx, dy) = kind.shifted(x, y, at, len);
        out.put_pixel(dx, dy, *p);
    }
    out
}

pub fn remove_hstrip(img: &RgbaImage, y: u32, h: u32) -> RgbaImage {
    remove_strip(img, Strip::Rows, y, h)
}

pub fn remove_vstrip(img: &RgbaImage, x: u32, w: u32) -> RgbaImage {
    remove_strip(img, Strip::Cols, x, w)
}

pub fn insert_hstrip(img: &RgbaImage, y: u32, h: u32, fill: Rgba<u8>) -> RgbaImage {
    insert_strip(img, Strip::Rows, y, h, fill)
}

pub fn insert_vstrip(img: &RgbaImage, x: u32, w: u32, fill: Rgba<u8>) -> RgbaImage {
    insert_strip(img, Strip::Cols, x, w, fill)
}

/// Largest rectangle with the ratio rw:rh that fits into the picture, centred.
pub fn max_ratio_rect(iw: u32, ih: u32, rw: u32, rh: u32) -> (u32, u32, u32, u32) {
    let (rw, rh) = (rw.max(1) as u64, rh.max(1) as u64);
    let (mut w, mut h) = (iw as u64, ih as u64);
    if w * rh > h * rw {
        w = (h * rw / rh).max(1);
    } else {
        h = (w * rh / rw).max(1);
    }
    (
        ((iw as u64 - w) / 2) as u32,
        ((ih as u64 - h) / 2) as u32,
        w as u32,
        h as u32,
    )
}

/// Rotate by any angle (positive = clockwise) with smooth edges. `expand` grows the canvas so nothing is cut off;
/// the new corners get `fill`.
pub fn rotate_angle(img: &RgbaImage, deg: f32, fill: Rgba<u8>, expand: bool) -> RgbaImage {
    let d = deg.rem_euclid(360.0);
    if d == 0.0 {
        return img.clone();
    }
    // (quarter turns of a fixed, non-square canvas keep its size and are clipped: they go through the general path)
    let whole_canvas = expand || img.width() == img.height();
    if d == 90.0 && whole_canvas {
        return rotate_right(img);
    }
    if d == 180.0 {
        return imageops::rotate180(img);
    }
    if d == 270.0 && whole_canvas {
        return rotate_left(img);
    }
    let (w, h) = (img.width() as f32, img.height() as f32);
    let (s, c) = match d {
        90.0 => (1.0, 0.0),
        270.0 => (-1.0, 0.0),
        _ => d.to_radians().sin_cos(),
    };
    let (nw, nh) = if expand {
        (
            (w * c.abs() + h * s.abs()).ceil().max(1.0),
            (w * s.abs() + h * c.abs()).ceil().max(1.0),
        )
    } else {
        (w, h)
    };
    let mut out = RgbaImage::from_pixel(nw as u32, nh as u32, fill);
    let (cx, cy, ncx, ncy) = (w / 2.0, h / 2.0, nw / 2.0, nh / 2.0);
    for y in 0..nh as u32 {
        for x in 0..nw as u32 {
            // inverse rotation of the destination pixel centre
            let (dx, dy) = (x as f32 + 0.5 - ncx, y as f32 + 0.5 - ncy);
            let sx = dx * c + dy * s + cx - 0.5;
            let sy = -dx * s + dy * c + cy - 0.5;
            if sx < -0.5 || sy < -0.5 || sx > w - 0.5 || sy > h - 0.5 {
                continue;
            }
            let (x0, y0) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - x0, sy - y0);
            let px = |xx: f32, yy: f32| {
                let xi = xx.clamp(0.0, w - 1.0) as u32;
                let yi = yy.clamp(0.0, h - 1.0) as u32;
                *img.get_pixel(xi, yi)
            };
            let (p00, p10, p01, p11) = (
                px(x0, y0),
                px(x0 + 1.0, y0),
                px(x0, y0 + 1.0),
                px(x0 + 1.0, y0 + 1.0),
            );
            let mut o = [0u8; 4];
            for k in 0..4 {
                let top = p00[k] as f32 * (1.0 - fx) + p10[k] as f32 * fx;
                let bot = p01[k] as f32 * (1.0 - fx) + p11[k] as f32 * fx;
                o[k] = (top * (1.0 - fy) + bot * fy).round() as u8;
            }
            out.put_pixel(x, y, Rgba(o));
        }
    }
    out
}

mod resize;
pub(crate) use resize::{check_resize, resize};

mod color;
pub(crate) use color::{
    ColorParams, auto_adjust, color_correct, count_unique_colors, grayscale, hist_stats, histogram,
    negative, negative_channels, red_eye, replace_color, sepia, set_opacity, set_transparent,
    show_channel, solarize, swap_colors,
};

mod neighborhood;
pub(crate) use neighborhood::{blur, sharpen};

mod composite;
pub(crate) use composite::{
    Side, add_frame, append_side, check_output_size, over, overlay_color, overlay_image, panorama,
    panorama_size, tile_image, tile_size,
};

mod depth;
mod shapes;
pub(crate) use depth::*;
pub(crate) use shapes::*;

#[cfg(test)]
mod ops_tests;
