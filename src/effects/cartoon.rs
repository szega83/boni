//! The shared colour layer for Cartoonize and Digital Paint, and the Cartoonize outline pipeline.

use image::RgbaImage;

use crate::ops;

use super::{
    OutlineMethod, blur_tv, combined_ink, darken_with_ink, ink_strength, median, outline_strength,
    quantize_lightness, xdog_ink,
};

// ------------------------------------------------------------------ effect 48: Cartoonize (our own, not in the original)

/// The three settings of Effects > Cartoonize.
#[derive(Clone, Debug, PartialEq)]
pub struct CartoonParams {
    /// How much the surfaces are simplified (strength of the total variation blur), 0 - 10 (0 = no smoothing).
    pub smoothing: i32,
    /// How many lightness shades the picture is reduced to, 3 - 32 (fewer = flatter).
    pub levels: i32,
    /// How strong the outlines are, 0 - 100: more outline means weaker edges count and the lines get thicker.
    pub outline: i32,
}

impl Default for CartoonParams {
    fn default() -> Self {
        CartoonParams {
            smoothing: 5,
            levels: 8,
            outline: 35,
        }
    }
}

/// The inner knobs of the pipeline that the three settings drive (and that are fixed otherwise).
#[derive(Clone, Debug, PartialEq)]
pub struct CartoonTuning {
    pub smooth_iterations: i32,
    pub levels: i32,
    pub saturation: f32,
    pub contrast: f32,
    /// Chroma factor of the lightness quantizer (1.0 = the colours as they are).
    pub chroma_gain: f32,
    /// The Outlines setting (0 - 100); 0 draws no lines. The outline processing derives all its numbers from it.
    pub outlines: i32,
    pub outline: [u8; 3],
    pub opacity: f32,
    /// How the lines are made and laid on.
    pub method: OutlineMethod,
}

impl CartoonParams {
    pub fn tuning(&self) -> CartoonTuning {
        let o = self.outline.clamp(0, 100);
        CartoonTuning {
            smooth_iterations: self.smoothing.clamp(0, 10),
            levels: self.levels.clamp(3, 32),
            saturation: 0.0,
            contrast: 0.0,
            chroma_gain: 1.12,
            outlines: o,
            outline: [25, 25, 30],
            opacity: if o == 0 { 0.0 } else { 1.0 },
            method: OutlineMethod::Combined,
        }
    }
}

/// The colour layer of Cartoonize (and all of Digital Paint): total variation smoothing (skipped for 0), then the
/// lightness quantized in OKLab, then the median filter against specks; no saturation / contrast unless asked for.
fn colour_layer(img: &RgbaImage, t: &CartoonTuning) -> RgbaImage {
    let smooth = if t.smooth_iterations == 0 {
        img.clone()
    } else {
        blur_tv(img, t.smooth_iterations, 20)
    };
    let flat = median(&quantize_lightness(&smooth, t.levels, t.chroma_gain), 3);
    if t.saturation == 0.0 && t.contrast == 0.0 {
        flat
    } else {
        ops::color_correct(
            &flat,
            ops::ColorParams {
                saturation: t.saturation,
                contrast: t.contrast,
                ..Default::default()
            },
        )
    }
}

/// Effects > Digital Paint: the colour half of Cartoonize without any outlines (so the outline branch is not computed at
/// all). Smoothing 0 - 10 (the total variation blur, 0 = none), colour levels 4 - 12 (lightness shades). Same result as
/// Cartoonize with Outlines = 0 and the same two settings.
pub fn digital_paint(img: &RgbaImage, smoothing: i32, levels: i32) -> RgbaImage {
    if img.width() < 2 || img.height() < 2 {
        return img.clone();
    }
    let t = CartoonParams {
        smoothing,
        levels: levels.clamp(4, 12),
        outline: 0,
    }
    .tuning();
    let mut out = colour_layer(img, &t);
    for (i, px) in out.pixels_mut().enumerate() {
        px[3] = img.as_raw()[i * 4 + 3];
    }
    out
}

/// Effects > Cartoonize: a cartoon look made from existing parts, no learning involved.
/// 1. the picture is smoothed with the edge-preserving total variation blur (Blur 2);
/// 2. colour branch: only the lightness of the smoothed picture is quantized (OKLab, soft steps), the colours stay;
///    the median filter removes specks; saturation and contrast can be raised with the colour correction of the
///    Image menu (unused by default);
/// 3. edge branch (independent of 2, `xdog_ink`): XDoG ink from the original picture (difference of Gaussians of
///    lightness and colour at a fine and a coarse scale, soft threshold, continuous coverage; lines are thin for
///    small features and heavier for large boundaries; isolated bits are dropped);
/// 4. the ink darkens the colour layer in proportion to the Outlines setting (`darken_with_ink`), instead of laying a
///    black stripe over it.
/// The picture's size and the alpha channel stay as they are.
pub fn cartoonize(img: &RgbaImage, p: &CartoonParams) -> RgbaImage {
    cartoonize_with(img, &p.tuning())
}

pub fn cartoonize_with(img: &RgbaImage, t: &CartoonTuning) -> RgbaImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if w < 2 || h < 2 {
        return img.clone();
    }
    // the colour branch and the edge branch do not depend on each other: they run at the same time
    // (the edge branch looks at the original picture through a smoothing of its own)
    let (mut colour, ink) = super::par::join(
        || colour_layer(img, t),
        || match t.method {
            _ if t.outlines <= 0 => None, // no outlines: the outline branch is not computed at all
            OutlineMethod::Contour => Some((outline_strength(img, t.outlines), 0.0)),
            OutlineMethod::Xdog => Some((xdog_ink(img, t.outlines), ink_strength(t.outlines))),
            // the strengths are already in the coverage
            OutlineMethod::Combined => Some((combined_ink(img, t.outlines), 1.0)),
        },
    );
    match (t.method, ink) {
        (_, None) => {}
        (OutlineMethod::Contour, Some((mask, _))) => {
            for (i, px) in colour.pixels_mut().enumerate() {
                let m = mask[i] * t.opacity;
                for c in 0..3 {
                    px[c] = (px[c] as f32 * (1.0 - m) + t.outline[c] as f32 * m).round() as u8;
                }
            }
        }
        (_, Some((ink, strength))) => darken_with_ink(&mut colour, &ink, strength),
    }
    for (i, px) in colour.pixels_mut().enumerate() {
        px[3] = img.as_raw()[i * 4 + 3];
    }
    colour
}
