//! Tilt-shift focus masks and triangle blur.

use image::RgbaImage;

pub const TILT_MODES: [&str; 3] = ["Horizontal band", "Vertical band", "Elliptical"];

/// Settings of Effects > Tilt-Shift (Effects.dll FUN_18005f8b0 / TiltShift_W).
#[derive(Clone, Debug, PartialEq)]
pub struct TiltParams {
    /// 0 = horizontal band in focus, 1 = vertical band, 2 = elliptical area.
    pub mode: i32,
    /// Size of the sharp area in percent, 1 - 99 (default 25).
    pub focus: i32,
    /// Blur radius, 1 - 200 (default 15).
    pub blur: i32,
    /// Contrast, default 20.
    pub contrast: i32,
    /// Saturation, default 60.
    pub saturation: i32,
}

impl Default for TiltParams {
    fn default() -> Self {
        TiltParams {
            mode: 0,
            focus: 25,
            blur: 15,
            contrast: 20,
            saturation: 60,
        }
    }
}

/// The two-pass triangle blur of FUN_180055290: weights (r + 1 - |k|), sum (r + 1)^2, the edge pixel repeated.
pub(super) fn triangle_blur(img: &RgbaImage, radius: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let r = radius.clamp(1, 200).min(w);
    let div = ((r + 1) * (r + 1)) as u32;
    let mut mid = img.clone();
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for k in -r..=r {
                let xx = (x + k).clamp(0, w - 1);
                let wt = (r + 1 - k.abs()) as u32;
                let p = img.get_pixel(xx as u32, y as u32);
                for c in 0..3 {
                    sum[c] += p[c] as u32 * wt;
                }
            }
            let o = mid.get_pixel_mut(x as u32, y as u32);
            for c in 0..3 {
                o[c] = (sum[c] / div) as u8;
            }
        }
    }
    let mut out = mid.clone();
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for k in -r..=r {
                let yy = (y + k).clamp(0, h - 1);
                let wt = (r + 1 - k.abs()) as u32;
                let p = mid.get_pixel(x as u32, yy as u32);
                for c in 0..3 {
                    sum[c] += p[c] as u32 * wt;
                }
            }
            let o = out.get_pixel_mut(x as u32, y as u32);
            for c in 0..3 {
                o[c] = (sum[c] / div) as u8;
            }
        }
    }
    out
}

/// The mask value (0 = sharp, 255 = fully out of focus) at pixel (x, y) (rows from the top).
pub(super) fn tilt_mask(w: i32, h: i32, mode: i32, focus: i32, x: i32, y: i32) -> f64 {
    let ramp = |pos: i32, len: i32, centre: i32, half: i32| -> f64 {
        // 0 inside the band, then rising linearly to 255 at the picture's edge
        if pos < centre - half {
            let span = (centre - half).max(1) as f64;
            (255.0 * ((centre - half - pos) as f64 / span)).clamp(0.0, 255.0)
        } else if pos >= centre + half {
            let span = (len - (centre + half)).max(1) as f64;
            (255.0 * ((pos - (centre + half)) as f64 / span)).clamp(0.0, 255.0)
        } else {
            0.0
        }
    };
    match mode {
        0 => ramp(y, h, h / 2, ((h as f32 * 0.01 * focus as f32) as i32) / 2),
        1 => ramp(x, w, w / 2, ((w as f32 * 0.01 * focus as f32) as i32) / 2),
        _ => {
            // a circle of min(w, h) * focus % in the middle stays sharp, the ellipse that fills the picture is blurred
            // all the way out (estimated polarity: the plug-in inverts the path-gradient brush for this mode)
            let (a, b) = (w as f64 / 2.0, h as f64 / 2.0);
            let (dx, dy) = (x as f64 + 0.5 - a, y as f64 + 0.5 - b);
            let r = (dx * dx + dy * dy).sqrt();
            if r < 1e-9 {
                return 0.0;
            }
            let (c, s) = (dx / r, dy / r);
            let re = 1.0 / ((c / a).powi(2) + (s / b).powi(2)).sqrt();
            let rf = (w.min(h) as f64 * 0.01 * focus as f64) / 2.0;
            if r >= re {
                255.0
            } else if re <= rf || r < rf {
                0.0
            } else {
                255.0 * ((r - rf) / (re - rf)).clamp(0.0, 1.0)
            }
        }
    }
}

/// The contrast curve of FUN_18004c220: an S-shaped power curve about the middle grey.
pub(super) fn contrast_table(p: i32) -> [u8; 256] {
    let p = p.clamp(-127, 126);
    let mut t = [0u8; 256];
    for i in 0..256usize {
        let u = if i > 127 { 255 - i } else { i } as f64;
        let v = if p < 0 {
            let u = u.max(1.0);
            (u / 127.0).powf((p + 127) as f64 / 127.0) * 127.0
        } else {
            (u / 127.0).powf(127.0 / (127 - p) as f64) * 127.0
        };
        let v = (v as i32).clamp(0, 255) as u8;
        t[i] = if i > 127 { 255 - v } else { v };
    }
    t
}

/// Effects > Tilt-Shift (TiltShift_W -> FUN_18003d610): a copy of the picture is blurred (triangle blur), mixed with
/// the sharp picture through a mask that is black in the focus area and grows to white towards the edges, then
/// contrast (FUN_18004c220) and saturation (FUN_18004c660) are applied. The mix weight of the blurred picture is
/// trunc(0.3 |g - 128| + 0.59 g + 0.11 g + 0.5) of 256 for the mask grey g (FUN_18003acd0), result =
/// (sharp * (255 - wt) + blurred * wt) >> 8. **Estimated**: the elliptical mode's mask and the settings' ranges.
pub fn tilt_shift(img: &RgbaImage, p: &TiltParams) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w < 2 || h < 2 {
        return img.clone();
    }
    let blurred = triangle_blur(img, p.blur);
    let focus = p.focus.clamp(1, 99);
    let mut out = img.clone();
    let lut = contrast_table(p.contrast);
    let s = p.saturation;
    for y in 0..h {
        for x in 0..w {
            let g = tilt_mask(w, h, p.mode, focus, x, y).floor();
            let dist = (g - 128.0).abs() * 0.3 + g * 0.59 + g * 0.11 + 0.5;
            let wb = ((dist as i64) & 0xff) as u32; // weight of the blurred picture
            let ws = 255 - wb;
            let sharp = img.get_pixel(x as u32, y as u32);
            let blur = blurred.get_pixel(x as u32, y as u32);
            let o = out.get_pixel_mut(x as u32, y as u32);
            let mut c = [0i32; 3];
            for k in 0..3 {
                let v = ((sharp[k] as u32 * ws + blur[k] as u32 * wb) >> 8) as usize;
                c[k] = lut[v] as i32;
            }
            let lum = (c[2] * 28 + c[0] * 77 + c[1] * 151) >> 8;
            for k in 0..3 {
                let v = (c[k] * (s + 256) - lum * s + 127) / 256;
                o[k] = v.clamp(0, 255) as u8;
            }
        }
    }
    out
}
