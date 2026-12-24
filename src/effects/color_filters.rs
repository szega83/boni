//! Effects that adjust channels, luminance and colour balance.

use image::{Rgba, RgbaImage};

// ------------------------------------------------------------------ effects 13 - 15: eye reduction

#[derive(Clone, Copy, PartialEq)]
pub enum EyeColour {
    Red,
    Green,
    Yellow,
}

/// Effects > Red / Green / Yellow Eye Reduction (filters 13 - 15, FUN_180027d00 cases 0xd - 0xf): pixels whose red
/// (green / yellow) is stronger than the other colours by 48 once `level` (-127 - 127) is added become grey:
/// (11 R + 16 G + 5 B) / 32 + `gray` (-127 - 127). Yellow also needs R and G above 149 and less than 61 apart.
pub fn eye_reduction(img: &RgbaImage, kind: EyeColour, level: i32, gray: i32) -> RgbaImage {
    let level = level.clamp(-127, 127);
    let gray = gray.clamp(-127, 127);
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
        let hit = match kind {
            EyeColour::Red => g + 0x30 < r + level && b + 0x30 < r + level,
            EyeColour::Green => r + 0x30 < g + level && b + 0x30 < g + level,
            EyeColour::Yellow => {
                r > 0x95 && g > 0x95 && (r - g).abs() < 0x3d && {
                    let m = r.min(g);
                    r + 0x30 < m + level && g + 0x30 < m + level
                }
            }
        };
        if hit {
            let v = (((r * 0xb + g * 0x10 + b * 5) >> 5) + gray).clamp(0, 255) as u8;
            p[0] = v;
            p[1] = v;
            p[2] = v;
        }
    }
    out
}

// ------------------------------------------------------------------ effect 20: Radial Brighten

/// The contrast curve of FUN_18004c220: for contrast < 0 value = 127 * (t^((c + 127)/127)), for contrast >= 0
/// 127 * (t^(127 / (127 - c))), with t = distance of the grey level from the nearer end of the scale / 127; the
/// upper half is mirrored (255 - value).
pub(super) fn contrast_table(contrast: i32) -> [u8; 256] {
    let k = f64::from_bits(0x3F80_2040_8102_0408); // 1 / 127
    let mut t = [0u8; 256];
    for i in 0..256usize {
        let u = if i > 127 { 255 - i } else { i } as f64;
        let v = if contrast < 0 {
            let u = if u == 0.0 { 1.0 } else { u };
            (u * k).powf((contrast + 127) as f64 * k) * 127.0
        } else {
            let e = if contrast != 127 {
                127.0 / (127 - contrast) as f64
            } else {
                127.0
            };
            (u * k).powf(e) * 127.0
        };
        let mut c = (v as i64).clamp(0, 255) as u8;
        if i > 127 {
            c = 255 - c;
        }
        t[i] = c;
    }
    t
}

/// Effects > Radial Brighten (filter no. 20, FUN_18004c450): first the contrast curve (-127 - 127), then every colour
/// value gets  ((255 - d^2 * 255) - 127) / 127 * brightness  added (1 - 255), where d is the distance from the centre
/// of the picture in half widths / half heights (at most 1): brighter in the middle, darker at the corners.
pub fn radial_brighten(img: &RgbaImage, brightness: i32, contrast: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    let table = contrast_table(contrast.clamp(-127, 127));
    let w2 = (w / 2).max(1);
    let h2 = (h / 2).max(1);
    let b = brightness.clamp(1, 255) as f32;
    let (c255, c127, k127) = (255.0f32, 127.0f32, f32::from_bits(0x3c01_0204));
    let ky = 1.0f32 / h2 as f32;
    let kx = 1.0f32 / w2 as f32;
    for y_top in 0..h {
        let y = h - 1 - y_top; // bottom-up row number
        let fy = (h2 - y) as f32 * ky;
        for x in 0..w {
            let fx = (w2 - x) as f32 * kx;
            let mut d = fx * fx + fy * fy;
            d = if d >= 0.0 { d.min(1.0) } else { 0.0 };
            let add = (((c255 - d * c255) - c127) * k127 * b) as i32;
            let p = out.get_pixel_mut(x as u32, y_top as u32);
            for c in 0..3 {
                let v = table[p[c] as usize] as i32 + add;
                p[c] = v.clamp(0, 255) as u8;
            }
        }
    }
    out
}

// ------------------------------------------------------------------ effect 26: Chromatic Aberration Correction

/// The scale of FUN_180019e00: -sign(p) * (p * 0.0001)^2, 0 for p = 0.
pub(super) fn ca_factor(p: i32) -> f64 {
    let v = p as f64 * 1e-4;
    let sign = if p > 0 { 1.0 } else { -1.0 };
    -sign * v * v
}

/// Effects > Chromatic Aberration Correction (filter no. 26, FUN_180016c40): red and green are scaled about the centre
/// of the picture by  1 - sign * (shift * 0.0001)^2 * distance  (red by the first slider, green by the second,
/// 0 - 100 each), blue stays; bilinear sampling. The original proposes start values by looking at the picture; ours
/// starts at 0 (ESTIMATED). Rows are counted from the bottom as in the original.
pub fn chromatic_aberration(img: &RgbaImage, red: i32, green: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    let (fr, fg) = (ca_factor(red.clamp(0, 100)), ca_factor(green.clamp(0, 100)));
    let (cx, cy) = (w as f64 * 0.5, h as f64 * 0.5);
    for y_top in 0..h {
        let yd = h - 1 - y_top;
        let dy = yd as f64 - cy;
        for x in 0..w {
            let dx = x as f64 - cx;
            let r = (dx * dx + dy * dy).sqrt();
            let (sr, sg) = (r * fr + 1.0, r * fg + 1.0);
            // the picture is addressed bottom-up
            let rr = sample_dib(img, 0, sr * dx + cx, sr * dy + cy);
            let gg = sample_dib(img, 1, sg * dx + cx, sg * dy + cy);
            let mut p = *img.get_pixel(x as u32, y_top as u32);
            p[0] = rr;
            p[1] = gg;
            out.put_pixel(x as u32, y_top as u32, p);
        }
    }
    out
}

/// Bilinear sample with the row number counted from the bottom.
fn sample_dib(img: &RgbaImage, c: usize, x: f64, y_dib: f64) -> u8 {
    let h = img.height() as i32;
    let (w, _) = (img.width() as i32, 0);
    // flip the image view: row y_dib of the bottom-up picture is row h-1-y_dib of ours
    let ix = (x as i64).clamp(0, (w - 1) as i64) as i32;
    let iy = (y_dib as i64).clamp(0, (h - 1) as i64) as i32;
    let (fx, fy) = (x - ix as f64, y_dib - iy as f64);
    let at = |xx: i32, yd: i32| img.get_pixel(xx as u32, (h - 1 - yd) as u32)[c] as f64;
    let x1 = if ix < w - 1 { ix + 1 } else { ix };
    let y1 = if iy < h - 1 { iy + 1 } else { iy };
    let (p00, p10, p01, p11) = (at(ix, iy), at(x1, iy), at(ix, y1), at(x1, y1));
    let v = ((p11 - p01 - p10 + p00) * fx - (p00 - p01)) * fy + (p10 - p00) * fx + p00;
    (v as i64).clamp(0, 255) as u8
}

// ------------------------------------------------------------------ effect 33: Stretch Histogram

/// Effects > Stretch Histogram (filter no. 33, FUN_18002df40 with all three colours): every colour plane is stretched
/// on its own so that its darkest value becomes 0 and its brightest 255: floor((v - lowest) * 255 / (highest - lowest) + 0.5).
/// A plane with one value only is left as it is.
pub fn stretch_histogram(img: &RgbaImage) -> RgbaImage {
    let mut out = img.clone();
    for c in 0..3 {
        let (mut lo, mut hi) = (255u8, 0u8);
        for p in img.pixels() {
            lo = lo.min(p[c]);
            hi = hi.max(p[c]);
        }
        let span = hi as i32 - lo as i32;
        if span <= 0 {
            continue;
        }
        let factor = ((255 - span) as f64 + 0.5).floor() + span as f64;
        let factor = factor / span as f64;
        for p in out.pixels_mut() {
            let v = ((p[c] as i32 - lo as i32) as f64 * factor + 0.5).floor() as i32;
            p[c] = v.clamp(0, 255) as u8;
        }
    }
    out
}

// ------------------------------------------------------------------ effect 39: Shift colors

/// Effects > Shift colors (filter no. 39, FUN_18002dd40): blue and green are mixed into each other, one after the other:
/// B = (G * a + (255 - a) * B) >> 8, then G = (G * (255 - a) + B * a) >> 8, with a = amount (0 - 255, start 128);
/// a = 0 changes nothing, a = 255 copies green into blue.
pub fn shift_colors(img: &RgbaImage, amount: i32) -> RgbaImage {
    let a = amount.clamp(0, 255) as u32;
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let (g, b) = (p[1] as u32, p[2] as u32);
        let nb = if a == 0 {
            b
        } else if a == 255 {
            g
        } else {
            (g * a + (255 - a) * b) >> 8
        };
        let ng = if a == 0 {
            g
        } else if a == 255 {
            nb
        } else {
            (g * (255 - a) + nb * a) >> 8
        };
        p[1] = ng as u8;
        p[2] = nb as u8;
    }
    out
}

// ------------------------------------------------------------------ effects 40 - 42: Metallic, Gold, Ice

/// The plug-in's blend of two values at `t` (0 - 255): `a` at t = 0, `b` at t = 255, otherwise
/// trunc(((255 - t) * a + t * b) / 256).
fn blend_ab(t: f64, a: f64, b: f64) -> u8 {
    let v = if t == 0.0 {
        a
    } else if t == 255.0 {
        b
    } else {
        ((255.0 - t) * a + t * b) * (1.0 / 256.0)
    };
    (v as i64) as u8
}

/// The grey-level curve of Metallic (FUN_180026ab0): four bands (rising, falling, rising, falling) over the values
/// 1 - 63, 63 - 126, 127 - 189 and 189 - 252, turned round (rotated) by `shift`.
#[cfg(test)]
pub fn metallic_curve(shift: i32) -> [u8; 256] {
    metallic_table(shift)
}

fn metallic_table(shift: i32) -> [u8; 256] {
    let mut t = [0u8; 256];
    let step = 255 / 4;
    let mut end = step;
    for band in 0..4 {
        let even = band % 2 == 0;
        let lo = if even { 1 - step + end } else { -step + end };
        let (start_v, end_v) = if even { (0.0, 255.0) } else { (255.0, 0.0) };
        if band % 2 == 1 {
            t[255] = 0;
        } else {
            t[255] = 255;
        }
        if lo < end {
            for idx in lo..=end {
                let tt = (idx - lo) as f64 * (255.0 / (end - lo) as f64);
                t[idx as usize] = blend_ab(tt, start_v, end_v);
            }
        }
        end += step;
    }
    // FUN_18002de50: the table is rotated by the shift
    let old = t;
    for i in 0..256usize {
        t[(i + shift.clamp(0, 255) as usize) & 255] = old[i];
    }
    t
}

/// Tables of the Gold / Ice tints (FUN_1800262f0 / FUN_1800266e0): three pieces, 0 - 55, 55 - 155 and 155 - 255, each
/// blending between two colour levels per channel.
fn tint_tables(pieces: [[(f64, f64); 3]; 3]) -> [[u8; 256]; 3] {
    let (c330, c318) = (4.545_454_545_454_546_f64, 2.550_000_000_000_000_3_f64);
    let mut t = [[0u8; 256]; 3];
    for i in 0..56usize {
        let tt = i as f64 * c330;
        for c in 0..3 {
            let (a, b) = pieces[0][c];
            t[c][i] = blend_ab(tt, a, b);
        }
    }
    for k in 0..=100usize {
        let tt = k as f64 * c318;
        for c in 0..3 {
            let (a, b) = pieces[1][c];
            t[c][55 + k] = blend_ab(tt, a, b);
        }
    }
    for k in 0..=100usize {
        let tt = k as f64 * c318;
        for c in 0..3 {
            let (a, b) = pieces[2][c];
            t[c][155 + k] = blend_ab(tt, a, b);
        }
    }
    t
}

/// Effects > Metallic / Metallic - Gold / Metallic - Ice (filters no. 40 - 42, FUN_18002b3d0): the picture is made
/// grey ((R + G + B) / 3), run through the four-band curve above (shifted by `amount`, 0 - 128, start 15), and for
/// Gold / Ice through a colour table (mode 2 / 3).
pub fn metallic(img: &RgbaImage, amount: i32, mode: u8) -> RgbaImage {
    let curve = metallic_table(amount);
    let tint = match mode {
        2 => Some(tint_tables([
            [(0.0, 190.0), (0.0, 55.0), (0.0, 0.0)],
            [(190.0, 255.0), (55.0, 190.0), (0.0, 50.0)],
            [(255.0, 255.0), (190.0, 255.0), (50.0, 255.0)],
        ])),
        3 => Some(tint_tables([
            [(0.0, 0.0), (0.0, 65.0), (0.0, 205.0)],
            [(0.0, 65.0), (65.0, 205.0), (205.0, 255.0)],
            [(65.0, 255.0), (205.0, 255.0), (255.0, 255.0)],
        ])),
        _ => None,
    };
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let g = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as usize;
        let v = curve[g] as usize;
        match &tint {
            Some(t) => {
                p[0] = t[0][v];
                p[1] = t[1][v];
                p[2] = t[2][v];
            }
            None => {
                p[0] = v as u8;
                p[1] = v as u8;
                p[2] = v as u8;
            }
        }
    }
    out
}

// ------------------------------------------------------------------ effect 43: Color Temperature

/// The plug-in's colour table for the temperatures 1000 K - 10000 K in steps of 500 K: the (R, G, B) the picture is
/// multiplied with (as a fraction of 255).
const TEMPERATURES: [(i32, [u32; 3]); 19] = [
    (1000, [255, 56, 0]),
    (1500, [255, 109, 0]),
    (2000, [255, 137, 18]),
    (2500, [255, 161, 72]),
    (3000, [255, 180, 107]),
    (3500, [255, 196, 137]),
    (4000, [255, 209, 163]),
    (4500, [255, 219, 186]),
    (5000, [255, 228, 206]),
    (5500, [255, 236, 224]),
    (6000, [255, 243, 239]),
    (6500, [255, 249, 253]),
    (7000, [245, 243, 255]),
    (7500, [235, 238, 255]),
    (8000, [227, 233, 255]),
    (8500, [220, 229, 255]),
    (9000, [214, 225, 255]),
    (9500, [208, 222, 255]),
    (10000, [204, 219, 255]),
];

/// Effects > Color Temperature (filter no. 43, FUN_180024dc0): each colour value is multiplied with the table entry of
/// the temperature (1000 - 10000 K, rounded down to a multiple of 500, start 3000) and divided by 255.
pub fn color_temperature(img: &RgbaImage, kelvin: i32) -> RgbaImage {
    let k = if kelvin < 1000 {
        1000
    } else {
        kelvin.min(10000)
    };
    let key = (k / 500) * 500;
    let rgb = TEMPERATURES
        .iter()
        .find(|(t, _)| *t == key)
        .map(|(_, c)| *c)
        .unwrap_or([255, 180, 107]);
    let mut out = img.clone();
    for p in out.pixels_mut() {
        for c in 0..3 {
            p[c] = ((p[c] as u32 * rgb[c]) / 255) as u8;
        }
    }
    out
}

// ------------------------------------------------------------------ effects 44 - 45: histogram

fn luminance(p: &Rgba<u8>) -> usize {
    ((30 * p[0] as u32 + 59 * p[1] as u32 + 11 * p[2] as u32 + 50) / 100).min(255) as usize
}

/// Number of luminance bins for the histogram effects: 0 = all 256, else the value (2 - 256).
fn hist_bins(bins: i32) -> usize {
    if bins <= 0 {
        256
    } else {
        (bins as usize).clamp(2, 256)
    }
}

/// The luminance histogram in `bins` bins.
fn luminance_histogram(img: &RgbaImage, bins: usize) -> Vec<u64> {
    let mut h = vec![0u64; bins];
    for p in img.pixels().filter(|p| p[3] != 0) {
        h[luminance(p) * bins / 256] += 1;
    }
    h
}

/// Scales the colour values of every pixel so that its luminance becomes `map(luminance)` (estimated: the original
/// code, FUN_180043400, is too large to read through).
fn remap_luminance(img: &RgbaImage, map: impl Fn(usize) -> f64) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut().filter(|p| p[3] != 0) {
        let y = luminance(p);
        let target = map(y);
        if y == 0 {
            let v = target.round().clamp(0.0, 255.0) as u8;
            p[0] = v;
            p[1] = v;
            p[2] = v;
        } else {
            let f = target / y as f64;
            for c in 0..3 {
                p[c] = (p[c] as f64 * f).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Effects > Histogram Equalization (filter no. 45, estimated): spreads the luminance evenly over 0 - 255.
pub fn histogram_equalization(img: &RgbaImage, bins: i32) -> RgbaImage {
    let n = hist_bins(bins);
    let h = luminance_histogram(img, n);
    let total: u64 = h.iter().sum();
    if total == 0 {
        return img.clone();
    }
    let mut cdf = vec![0f64; n];
    let mut acc = 0u64;
    for (i, c) in h.iter().enumerate() {
        acc += c;
        cdf[i] = acc as f64 / total as f64;
    }
    remap_luminance(img, |y| cdf[y * n / 256] * 255.0)
}

/// Effects > Histogram Optimization (filter no. 44, estimated): stretches the luminance between the values that
/// leave 0.5 % of the pixels out on each side.
pub fn histogram_optimization(img: &RgbaImage, bins: i32) -> RgbaImage {
    let n = hist_bins(bins);
    let h = luminance_histogram(img, n);
    let total: u64 = h.iter().sum();
    if total == 0 {
        return img.clone();
    }
    let cut = total as f64 * 0.005;
    let (mut lo, mut hi) = (0usize, n - 1);
    let mut acc = 0f64;
    for (i, c) in h.iter().enumerate() {
        acc += *c as f64;
        if acc > cut {
            lo = i;
            break;
        }
    }
    acc = 0.0;
    for (i, c) in h.iter().enumerate().rev() {
        acc += *c as f64;
        if acc > cut {
            hi = i;
            break;
        }
    }
    let lo_y = (lo * 256 / n) as f64;
    let hi_y = ((hi + 1) * 256 / n - 1) as f64;
    if hi_y <= lo_y {
        return img.clone();
    }
    remap_luminance(img, |y| {
        ((y as f64 - lo_y) / (hi_y - lo_y) * 255.0).clamp(0.0, 255.0)
    })
}
