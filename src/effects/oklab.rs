//! Colour in OKLab: conversion from and to sRGB (with gamut mapping) and the soft quantization of the lightness that
//! Cartoonize and Digital Paint use.

use super::*;

// --- colour quantization in OKLab

/// sRGB value (0 - 255) to linear light: read from a table of the 256 possible answers (made with the formula, so the
/// values are the same) instead of a `powf` for every colour value of every pixel.
pub(crate) fn srgb_to_linear(v: u8) -> f32 {
    static TABLE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let c = i as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    })[v as usize]
}

pub(crate) fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB (0 - 255) to OKLab (L 0 - 1, a and b about -0.4 .. 0.4).
pub fn rgb_to_oklab(r: u8, g: u8, b: u8) -> [f32; 3] {
    let (r, g, b) = (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

/// OKLab to linear sRGB (may be outside 0 - 1: out of gamut).
pub(crate) fn oklab_to_linear(lab: [f32; 3]) -> [f32; 3] {
    let l = lab[0] + 0.3963377774 * lab[1] + 0.2158037573 * lab[2];
    let m = lab[0] - 0.1055613458 * lab[1] - 0.0638541728 * lab[2];
    let s = lab[0] - 0.0894841775 * lab[1] - 1.2914855480 * lab[2];
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
}

pub(crate) fn in_gamut(c: [f32; 3]) -> bool {
    c.iter().all(|v| *v >= -0.0005 && *v <= 1.0005)
}

/// OKLab to sRGB 8 bit. A colour outside the sRGB gamut keeps its lightness and hue and loses only as much chroma as
/// needed (found by bisection), instead of having single channels clipped, which would shift the hue.
pub fn oklab_to_rgb(lab: [f32; 3]) -> [u8; 3] {
    let mut lin = oklab_to_linear(lab);
    if !in_gamut(lin) {
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..10 {
            let mid = (lo + hi) / 2.0;
            if in_gamut(oklab_to_linear([lab[0], lab[1] * mid, lab[2] * mid])) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lin = oklab_to_linear([lab[0], lab[1] * lo, lab[2] * lo]);
    }
    [0, 1, 2].map(|i| (linear_to_srgb(lin[i].clamp(0.0, 1.0)) * 255.0).round() as u8)
}

/// The lightness `l` (0 - 1) moved to the nearest of `levels` equally spaced shades, with a soft step: inside a band
/// around the middle between two shades the lightness runs smoothly from one shade to the next, elsewhere it sits
/// on the shade. So the surfaces are flat, but there are no hard jumps along gentle gradients (no banding).
pub fn soft_level(l: f32, levels: i32) -> f32 {
    let n = (levels.clamp(2, 64) - 1) as f32;
    let p = l.clamp(0.0, 1.0) * n;
    let k = p.floor();
    let t = p - k;
    const HALF_BAND: f32 = 0.2; // the step happens between 0.3 and 0.7 of the way to the next shade
    let x = ((t - (0.5 - HALF_BAND)) / (2.0 * HALF_BAND)).clamp(0.0, 1.0);
    ((k + x * x * (3.0 - 2.0 * x)) / n).clamp(0.0, 1.0)
}

/// Reduces the picture to a few lightness shades ("cel shading"): in OKLab only the lightness is quantized (softly,
/// see `soft_level`), the colour components a and b stay as they are, so skin tones and hues keep their natural
/// look (`chroma_gain` raises the chroma a little for vibrancy); colours that leave the sRGB gamut lose chroma, not hue.
pub fn quantize_lightness(img: &RgbaImage, levels: i32, chroma_gain: f32) -> RgbaImage {
    let mut out = img.clone();
    // pictures have large flat areas: every worker remembers the last conversion it did
    par::pixels_init(
        &mut out,
        || None::<([u8; 3], [u8; 3])>,
        |last, _, _, p| {
            let rgb = [p[0], p[1], p[2]];
            if let Some((from, to)) = *last {
                if from == rgb {
                    p[0] = to[0];
                    p[1] = to[1];
                    p[2] = to[2];
                    return;
                }
            }
            let [l, a, b] = rgb_to_oklab(rgb[0], rgb[1], rgb[2]);
            let q = oklab_to_rgb([soft_level(l, levels), a * chroma_gain, b * chroma_gain]);
            *last = Some((rgb, q));
            p[0] = q[0];
            p[1] = q[1];
            p[2] = q[2];
        },
    );
    out
}

/// The OKLab planes (L, a, b) of a picture, made on all cores.
pub(crate) fn oklab_planes(img: &RgbaImage) -> [Vec<f32>; 3] {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let lab: Vec<[f32; 3]> = par::map_index(w * h, |i| {
        let p = img.get_pixel((i % w) as u32, (i / w) as u32);
        rgb_to_oklab(p[0], p[1], p[2])
    });
    [0, 1, 2].map(|c| lab.iter().map(|v| v[c]).collect())
}
