//! Channel, colour and histogram operations.

use image::{Rgba, RgbaImage};

pub fn grayscale(img: &RgbaImage) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let y = ((30 * p[0] as u32 + 59 * p[1] as u32 + 11 * p[2] as u32 + 50) / 100) as u8;
        *p = Rgba([y, y, y, p[3]]);
    }
    out
}

/// Effects > Sepia, as the original's Effects plug-in does it (Effects.dll, filter no. 16, FUN_18002dbc0):
/// brightness v = trunc(0.59 G + 0.30 R + 0.11 B + 0.5); then R = v + 53 (255 from v = 203 up),
/// G = v + 20 (255 from v = 236 up) but at least 30, B = v - 33 (0 below v = 33) but at least 30. Alpha is kept.
pub fn sepia(img: &RgbaImage) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let v = (p[1] as f64 * 0.59 + p[0] as f64 * 0.3 + p[2] as f64 * 0.11 + 0.5) as i32;
        let r = if v < 0xcb { v + 0x35 } else { 255 };
        let g = if v < 0xec { v + 0x14 } else { 255 }.max(0x1e);
        let b = if v < 0x21 { 0 } else { v - 0x21 }.max(0x1e);
        *p = Rgba([r as u8, g as u8, b as u8, p[3]]);
    }
    out
}

/// The five Effects > Swap Colors entries, in the menu's order: RGB -> RBG,
/// BGR, BRG, GRB, GBR. The result's red, green, blue take these source channels (0 = R, 1 = G, 2 = B).
/// Estimated from the menu text: the original's handler was not found.
pub const SWAP_ORDERS: [[usize; 3]; 5] = [[0, 2, 1], [2, 1, 0], [2, 0, 1], [1, 0, 2], [1, 2, 0]];

pub fn swap_colors(img: &RgbaImage, mode: u8) -> RgbaImage {
    let o = SWAP_ORDERS[(mode as usize).min(4)];
    let mut out = img.clone();
    for p in out.pixels_mut() {
        *p = Rgba([p[o[0]], p[o[1]], p[o[2]], p[3]]);
    }
    out
}

/// Effects > Solarize (Effects.dll filter no. 18, FUN_180027d00 case 0x12): every colour value below 128 is inverted.
pub fn solarize(img: &RgbaImage) -> RgbaImage {
    invert_rgb(img, |_, value| value < 0x80)
}

pub fn negative(img: &RgbaImage) -> RgbaImage {
    negative_channels(img, [true; 3])
}

/// Stretch each channel so the used range fills 0..255 ("Auto-adjust colours").
pub fn auto_adjust(img: &RgbaImage) -> RgbaImage {
    let mut lo = [255u8; 3];
    let mut hi = [0u8; 3];
    for p in img.pixels() {
        for c in 0..3 {
            lo[c] = lo[c].min(p[c]);
            hi[c] = hi[c].max(p[c]);
        }
    }
    let mut out = img.clone();
    for p in out.pixels_mut() {
        for c in 0..3 {
            if hi[c] > lo[c] {
                let v = (p[c] as f32 - lo[c] as f32) * 255.0 / (hi[c] - lo[c]) as f32;
                p[c] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
pub struct ColorParams {
    pub brightness: f32, // -255..255
    pub contrast: f32,   // -100..100
    pub gamma: f32,      // 0.1..5.0 (1.0 = unchanged)
    pub saturation: f32, // -100..100
}

impl Default for ColorParams {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 0.0,
            gamma: 1.0,
            saturation: 0.0,
        }
    }
}

/// Contrast curve value for input `v` (0..255) at strength `c` (-100..100), blended between the
/// measured curves in contrast_lut.rs.
fn contrast_curve(v: usize, c: f32) -> f32 {
    use crate::contrast_lut::{CURVES, STRENGTHS};
    let c = c.clamp(-100.0, 100.0);
    let mut i = 0;
    while i + 2 < STRENGTHS.len() && c > STRENGTHS[i + 1] as f32 {
        i += 1;
    }
    let (c0, c1) = (STRENGTHS[i] as f32, STRENGTHS[i + 1] as f32);
    let t = ((c - c0) / (c1 - c0)).clamp(0.0, 1.0);
    CURVES[i][v] as f32 * (1.0 - t) + CURVES[i + 1][v] as f32 * t
}

/// Brightness, contrast and gamma follow measurements of the original:
///  brightness b>0: out = b + in*(255-b)/255, b<0: out = in*(255+b)/255 (rounded down);
///  gamma g: out = round(255*(in/255)^(1/g));
///  contrast: measured curves. The order of the three steps and the saturation step are estimated.
pub fn color_correct(img: &RgbaImage, cp: ColorParams) -> RgbaImage {
    let b = cp.brightness;
    let inv_g = 1.0 / cp.gamma.max(0.01);
    let mut lut = [0u8; 256];
    for (i, l) in lut.iter_mut().enumerate() {
        let mut v = i as f32;
        v = if b >= 0.0 {
            (b + v * (255.0 - b) / 255.0).floor()
        } else {
            (v * (255.0 + b) / 255.0).floor()
        };
        let vi = v.clamp(0.0, 255.0) as usize;
        v = contrast_curve(vi, cp.contrast).round();
        v = 255.0 * (v.clamp(0.0, 255.0) / 255.0).powf(inv_g);
        *l = v.round().clamp(0.0, 255.0) as u8;
    }
    let sat = 1.0 + cp.saturation / 100.0;
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let (r, g, bl) = (
            lut[p[0] as usize] as f32,
            lut[p[1] as usize] as f32,
            lut[p[2] as usize] as f32,
        );
        if cp.saturation != 0.0 {
            let y = 0.30 * r + 0.59 * g + 0.11 * bl;
            p[0] = (y + (r - y) * sat).round().clamp(0.0, 255.0) as u8;
            p[1] = (y + (g - y) * sat).round().clamp(0.0, 255.0) as u8;
            p[2] = (y + (bl - y) * sat).round().clamp(0.0, 255.0) as u8;
        } else {
            p[0] = r as u8;
            p[1] = g as u8;
            p[2] = bl as u8;
        }
    }
    out
}

pub fn count_unique_colors(img: &RgbaImage) -> usize {
    let mut set = std::collections::HashSet::new();
    for p in img.pixels() {
        set.insert(u32::from_le_bytes([p[0], p[1], p[2], 0]));
    }
    set.len()
}

/// Make the pixels close to `color` (largest channel difference <= tol) transparent.
pub fn set_transparent(img: &RgbaImage, color: [u8; 3], tol: u8) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        if (0..3).all(|c| (p[c] as i32 - color[c] as i32).unsigned_abs() as u8 <= tol) {
            p[3] = 0;
        }
    }
    out
}

/// Multiply the transparency of the whole picture: `level` 0..100 % opaque.
pub fn set_opacity(img: &RgbaImage, level: u8) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        p[3] = (p[3] as f32 * level as f32 / 100.0).round() as u8;
    }
    out
}

/// Replace a colour. With `keep_shading` every pixel near `from` is moved by the difference (to - from), more
/// weakly the further it is from `from`; otherwise pixels within the tolerance become exactly `to`.
pub fn replace_color(
    img: &RgbaImage,
    from: [u8; 3],
    to: [u8; 3],
    tol: u8,
    keep_shading: bool,
) -> RgbaImage {
    let mut out = img.clone();
    let delta: [f32; 3] = std::array::from_fn(|c| f32::from(to[c]) - f32::from(from[c]));
    for pixel in out.pixels_mut() {
        let distance = (0..3).map(|c| pixel[c].abs_diff(from[c])).max().unwrap();
        if distance > tol {
            continue;
        }
        let rgb: [u8; 3] = if keep_shading {
            let k = 1.0 - f32::from(distance) / (f32::from(tol) + 1.0);
            std::array::from_fn(|c| {
                (f32::from(pixel[c]) + delta[c] * k)
                    .round()
                    .clamp(0.0, 255.0) as u8
            })
        } else {
            to
        };
        pixel.0[..3].copy_from_slice(&rgb);
    }
    out
}

/// Show one channel (0 red, 1 green, 2 blue, 3 alpha) as a grey picture.
pub fn show_channel(img: &RgbaImage, ch: usize) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let v = p[ch.min(3)];
        *p = Rgba([v, v, v, 255]);
    }
    out
}

/// Invert only the channels that are `true` (red, green, blue).
pub fn negative_channels(img: &RgbaImage, which: [bool; 3]) -> RgbaImage {
    invert_rgb(img, |channel, _| which[channel])
}

fn invert_rgb(img: &RgbaImage, invert: impl Fn(usize, u8) -> bool) -> RgbaImage {
    let mut out = img.clone();
    for pixel in out.pixels_mut() {
        for (channel, sample) in pixel.0[..3].iter_mut().enumerate() {
            if invert(channel, *sample) {
                *sample = 255 - *sample;
            }
        }
    }
    out
}

/// Red-eye reduction: strongly red pixels get the average of green and blue for red.
pub fn red_eye(img: &RgbaImage) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
        if r > 60.0 && r > 1.4 * g.max(b) {
            p[0] = ((g + b) / 2.0).round() as u8;
        }
    }
    out
}

/// Histogram of a region: red, green, blue and luminance counts.
pub fn histogram(img: &RgbaImage, region: Option<(u32, u32, u32, u32)>) -> [[u32; 256]; 4] {
    let mut h = [[0u32; 256]; 4];
    let (x0, y0, w, hh) = region.unwrap_or((0, 0, img.width(), img.height()));
    for y in y0..(y0 + hh).min(img.height()) {
        for x in x0..(x0 + w).min(img.width()) {
            let p = img.get_pixel(x, y);
            for c in 0..3 {
                h[c][p[c] as usize] += 1;
            }
            let l = ((30 * p[0] as u32 + 59 * p[1] as u32 + 11 * p[2] as u32 + 50) / 100) as usize;
            h[3][l] += 1;
        }
    }
    h
}

#[derive(Debug, PartialEq)]
pub struct HistStats {
    pub count: u64,
    pub mean: f64,
    pub std_dev: f64,
    pub median: u32,
    pub min: u32,
    pub max: u32,
}

pub fn hist_stats(h: &[u32; 256]) -> HistStats {
    let count: u64 = h.iter().map(|&c| c as u64).sum();
    if count == 0 {
        return HistStats {
            count: 0,
            mean: 0.0,
            std_dev: 0.0,
            median: 0,
            min: 0,
            max: 0,
        };
    }
    let mean = h
        .iter()
        .enumerate()
        .map(|(v, &c)| v as f64 * c as f64)
        .sum::<f64>()
        / count as f64;
    let var = h
        .iter()
        .enumerate()
        .map(|(v, &c)| (v as f64 - mean).powi(2) * c as f64)
        .sum::<f64>()
        / count as f64;
    let mut acc = 0u64;
    let mut median = 0;
    for (v, &c) in h.iter().enumerate() {
        acc += c as u64;
        if acc * 2 >= count {
            median = v as u32;
            break;
        }
    }
    let min = h.iter().position(|&c| c > 0).unwrap_or(0) as u32;
    let max = h.iter().rposition(|&c| c > 0).unwrap_or(0) as u32;
    HistStats {
        count,
        mean,
        std_dev: var.sqrt(),
        median,
        min,
        max,
    }
}
