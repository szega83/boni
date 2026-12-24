//! Affine shear with premultiplied-alpha sampling.

use image::{Rgba, RgbaImage};

/// Settings of Effects > Skew/Shear (Effects.dll FUN_18004faa0 / SkewShear_W).
#[derive(Clone, Debug, PartialEq)]
pub struct SkewParams {
    /// Horizontal shear, -256 .. 256 (1/100 each; default 10).
    pub x: i32,
    /// Vertical shear, -256 .. 256 (default 0).
    pub y: i32,
    /// Keep the old canvas size instead of making room for the sheared picture.
    pub old_canvas: bool,
    /// Draw the old picture, stretched, behind the sheared one.
    pub old_image: bool,
    /// Colour of the new background.
    pub color: [u8; 3],
}

impl Default for SkewParams {
    fn default() -> Self {
        SkewParams {
            x: 10,
            y: 0,
            old_canvas: false,
            old_image: false,
            color: [0, 0, 0],
        }
    }
}

/// Bilinear sample of the premultiplied colour at the continuous source position (x, y); `None` outside the picture.
fn sample_premul(img: &RgbaImage, x: f64, y: f64) -> Option<[f64; 4]> {
    let (w, h) = (img.width() as f64, img.height() as f64);
    if x < 0.0 || y < 0.0 || x >= w || y >= h {
        return None;
    }
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - ix, fy - iy);
    let get = |xx: f64, yy: f64| {
        let p = img.get_pixel(xx.clamp(0.0, w - 1.0) as u32, yy.clamp(0.0, h - 1.0) as u32);
        let a = p[3] as f64 / 255.0;
        [
            p[0] as f64 * a,
            p[1] as f64 * a,
            p[2] as f64 * a,
            p[3] as f64,
        ]
    };
    let (p00, p10, p01, p11) = (
        get(ix, iy),
        get(ix + 1.0, iy),
        get(ix, iy + 1.0),
        get(ix + 1.0, iy + 1.0),
    );
    let mut out = [0.0; 4];
    for k in 0..4 {
        out[k] = (p00[k] * (1.0 - tx) + p10[k] * tx) * (1.0 - ty)
            + (p01[k] * (1.0 - tx) + p11[k] * tx) * ty;
    }
    Some(out)
}

/// Effects > Skew/Shear (FUN_18003c220, drawn with GDI+): x' = x + sx * y, y' = y + sy * x with sx, sy = value / 100
/// (rows counted from the top), moved so that nothing is cut off when the shear is negative. The canvas grows by
/// height * |sx| and width * |sy| unless the old canvas is kept; the background is the chosen colour (transparent for
/// pictures with an alpha layer), or the old picture stretched. The original resamples with GDI+'s high-quality
/// bicubic filter; ours uses bilinear sampling with 2 x 2 samples per pixel.
pub fn skew_shear(img: &RgbaImage, p: &SkewParams) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let sx = p.x.clamp(-256, 256) as f32 * 0.01;
    let sy = p.y.clamp(-256, 256) as f32 * 0.01;
    let (extra_w, extra_h) = if p.old_canvas {
        (0.0f32, 0.0f32)
    } else {
        (h as f32 * sx.abs(), w as f32 * sy.abs())
    };
    let (nw, nh) = (w + extra_w as i32, h + extra_h as i32);
    let has_alpha = img.pixels().any(|q| q[3] != 255);
    let bg = if has_alpha {
        Rgba([p.color[0], p.color[1], p.color[2], 0])
    } else {
        Rgba([p.color[0], p.color[1], p.color[2], 255])
    };
    let mut out = RgbaImage::from_pixel(nw.max(1) as u32, nh.max(1) as u32, bg);
    if p.old_image {
        for y in 0..out.height() {
            for x in 0..out.width() {
                let (u, v) = (
                    (x as f64 + 0.5) * w as f64 / out.width() as f64,
                    (y as f64 + 0.5) * h as f64 / out.height() as f64,
                );
                if let Some(c) = sample_premul(img, u, v) {
                    let a = c[3] / 255.0;
                    let un = |k: usize| {
                        if a > 0.0 {
                            (c[k] / a).round().clamp(0.0, 255.0) as u8
                        } else {
                            0
                        }
                    };
                    out.put_pixel(x, y, Rgba([un(0), un(1), un(2), c[3].round() as u8]));
                }
            }
        }
    }
    let (sx, sy) = (sx as f64, sy as f64);
    let det = 1.0 - sx * sy;
    if det.abs() < 1e-6 {
        return out;
    }
    let tx = if sx < 0.0 { extra_w as i32 as f64 } else { 0.0 };
    let ty = if sy < 0.0 { extra_h as i32 as f64 } else { 0.0 };
    let _ = (tx, ty);
    let (tx, ty) = (
        if sx < 0.0 { extra_w as f64 } else { 0.0 },
        if sy < 0.0 { extra_h as f64 } else { 0.0 },
    );
    for y in 0..out.height() {
        for x in 0..out.width() {
            let mut acc = [0.0f64; 4];
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let (xx, yy) = (x as f64 + ox - tx, y as f64 + oy - ty);
                let (sxp, syp) = ((xx - sx * yy) / det, (yy - sy * xx) / det);
                if let Some(c) = sample_premul(img, sxp, syp) {
                    for k in 0..4 {
                        acc[k] += c[k] / 4.0;
                    }
                }
            }
            let a = acc[3] / 255.0;
            if a <= 0.0 {
                continue;
            }
            // composite over what is there (the background or the stretched old picture)
            let o = *out.get_pixel(x, y);
            let oa = o[3] as f64 / 255.0;
            let ra = a + oa * (1.0 - a);
            let mut px = [0u8; 4];
            for k in 0..3 {
                let v = (acc[k] + o[k] as f64 * oa * (1.0 - a)) / ra;
                px[k] = v.round().clamp(0.0, 255.0) as u8;
            }
            px[3] = (ra * 255.0).round().clamp(0.0, 255.0) as u8;
            out.put_pixel(x, y, Rgba(px));
        }
    }
    out
}
