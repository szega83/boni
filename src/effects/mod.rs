//! The Effects browser: the list of the original Effects plug-in's filters (Effects.dll, FUN_180047730), with the
//! ones this program can do. The numbers are the plug-in's filter numbers.

use image::RgbaImage;

use crate::ops;

pub const NAMES: [&str; 49] = [
    "Blur",
    "Gaussian Blur",
    "Fast Gaussian Blur",
    "Blur 2 (total variation method)",
    "Emboss",
    "Oil Paint",
    "Edge Detection (Neon edge)",
    "Median filter (Noise removal)",
    "Explosion",
    "Pixelize",
    "Sharpen",
    "Unsharp mask",
    "Red Eye Reduction",
    "Green Eye Reduction",
    "Yellow Eye Reduction",
    "Sepia",
    "Rain Drop",
    "Solarize",
    "3D Button",
    "Radial Brighten",
    "Fragment",
    "Twirl",
    "Swirl",
    "Horizontal Shift",
    "Vertical Shift",
    "Chromatic Aberration Correction",
    "Radial Blur",
    "Zoom Blur",
    "Rock",
    "Relief",
    "Find Edges (Inverted Neon edge)",
    "Fish Eye",
    "Stretch Histogram",
    "Noise",
    "White Noise (Snow)",
    "Circular Waves",
    "Polar coordinates",
    "Cylindrical effect",
    "Shift colours",
    "Metallic",
    "Metallic - Gold",
    "Metallic - Ice",
    "Colour temperature",
    "Histogram Optimization",
    "Histogram Equalization",
    "Blinds - Horizontal",
    "Blinds - Vertical",
    "Cartoonize",
    "Digital Paint",
];

/// The effects grouped by type for the browser's list (every effect number 1 - 47 appears once).
pub const CATEGORIES: &[(&str, &[usize])] = &[
    ("Blur", &[1, 2, 3, 4, 27, 28]),
    ("Sharpen and edges", &[11, 12, 5, 29, 30, 7, 31]),
    ("Colour and tone", &[16, 18, 20, 26, 33, 39, 43, 44, 45]),
    ("Metallic", &[40, 41, 42]),
    ("Red eye", &[13, 14, 15]),
    ("Distort", &[22, 23, 32, 36, 37, 38, 21, 9, 10]),
    ("Shift and stripes", &[24, 25, 46, 47]),
    ("Noise", &[8, 34, 35]),
    ("Artistic", &[6, 49, 17, 19, 48]),
];

/// The sliders of an effect: (min, max, default) of the first one, and of the second one if it has two
/// (ranges and defaults from Effects.dll FUN_180047b10), `None` = the effect has no amount.
pub fn amount_range(nr: usize) -> Option<(i32, i32, i32)> {
    Some(match nr {
        1 => (1, 99, 33),
        2 => (1, 99, 5),
        3 => (1, 199, 10),
        4 => (1, 10, 2),
        5 => (-255, 255, 60),
        6 => (0, 255, 50),
        7 => (0, 5, 1),
        8 => (3, 9, 3),
        9 => (1, 99, 3),
        10 => (2, 50, 5),
        11 => (1, 99, 20),
        12 => (0, 10, 1),
        29 => (0, 6, 3),
        31 => (0, 5, 1),
        32 => (-255, 255, 20),
        34 => (-255, 255, 50),
        35 => (1, 100, 50),
        36 => (0, 20, 5),
        38 => (-30, 30, 10),
        39 => (0, 255, 128),
        40..=42 => (0, 128, 15),
        43 => (1000, 10000, 3000),
        44 | 45 => (0, 768, 0),
        46 | 47 => (1, 255, 10),
        13..=15 => (-127, 127, 20),
        19 => (1, 99, 15),
        20 => (1, 255, 50),
        21 => (1, 50, 15),
        22 => (-100, 100, 10),
        23 => (-255, 255, 10),
        24 | 25 => (1, 99, 10),
        26 => (0, 100, 0),
        27 => (0, 30, 2),
        28 => (0, 100, 50),
        49 => (0, 10, 5),
        _ => return None,
    })
}

/// The second slider (only Blur 2: "Regularization").
pub fn second_range(nr: usize) -> Option<(i32, i32, i32)> {
    match nr {
        4 => Some((-255, 255, 20)),
        13..=15 => Some((-127, 127, 0)),
        20 => Some((-127, 127, 10)),
        26 => Some((0, 100, 0)),
        49 => Some((4, 12, 8)),
        _ => None,
    }
}

/// Names of the sliders.
pub fn slider_names(nr: usize) -> (&'static str, &'static str) {
    match nr {
        4 => ("Iterations", "Regularization"),
        49 => ("Smoothing", "Colour levels"),
        13 => ("Red level", "Grey level (result)"),
        20 => ("Brightness", "Contrast"),
        26 => ("Red shift", "Green shift"),
        44 | 45 => ("Luminance bins", ""),
        46 | 47 => ("Strips", ""),
        14 => ("Green level", "Grey level (result)"),
        15 => ("Yellow level", "Grey level (result)"),
        _ => ("Amount", ""),
    }
}

/// Start values of all effects (index = effect number).
pub fn defaults() -> Vec<[i32; 2]> {
    (0..=49)
        .map(|nr| {
            [
                amount_range(nr).map(|r| r.2).unwrap_or(0),
                second_range(nr).map(|r| r.2).unwrap_or(0),
            ]
        })
        .collect()
}

/// Can this program do effect number `nr` (1-based)?
pub fn available(nr: usize) -> bool {
    matches!(nr, 1..=49)
}

/// Applies effect `nr` with its two values; `None` when it is not available yet.
pub fn apply(img: &RgbaImage, nr: usize, a: i32, b: i32) -> Option<RgbaImage> {
    Some(match nr {
        1 => ops::blur(img, a),
        2 => gaussian_blur(img, a),
        3 => fast_gaussian_blur(img, a),
        4 => blur_tv(img, a, b),
        5 => emboss(img, a),
        6 => oil_paint(img, a),
        7 => neon_edge(img, a),
        8 => median(img, a),
        9 => explosion(img, a),
        10 => pixelize(img, a),
        11 => ops::sharpen(img, a),
        12 => unsharp_mask(img, a),
        13 => eye_reduction(img, EyeColour::Red, a, b),
        14 => eye_reduction(img, EyeColour::Green, a, b),
        15 => eye_reduction(img, EyeColour::Yellow, a, b),
        17 => rain_drop(img),
        19 => button_3d(img, a),
        20 => radial_brighten(img, a, b),
        21 => fragment(img, a),
        22 => twirl(img, a),
        23 => swirl(img, a),
        24 => horizontal_shift(img, a),
        25 => vertical_shift(img, a),
        26 => chromatic_aberration(img, a, b),
        27 => radial_blur(img, a),
        28 => zoom_blur(img, a),
        29 => rock(img, a),
        30 => relief(img),
        31 => find_edges(img, a),
        32 => fish_eye(img, a),
        33 => stretch_histogram(img),
        34 => noise(img, a),
        35 => white_noise(img, a),
        36 => circular_waves(img, a),
        37 => polar_coordinates(img),
        38 => cylindrical(img, a),
        39 => shift_colors(img, a),
        40 => metallic(img, a, 1),
        41 => metallic(img, a, 2),
        42 => metallic(img, a, 3),
        43 => color_temperature(img, a),
        44 => histogram_optimization(img, a),
        45 => histogram_equalization(img, a),
        46 => blinds(img, false, a),
        47 => blinds(img, true, a),
        48 => cartoonize(img, &CartoonParams::default()),
        49 => digital_paint(img, a, b),
        16 => ops::sepia(img),
        18 => ops::solarize(img),
        _ => return None,
    })
}

mod cartoon;
mod color_filters;
mod distort;
mod edges;
mod motion_blur;
mod noise;
mod oklab;
mod outline_strokes;
mod outlines;
pub(crate) mod par;
mod scatter;
mod smoothing;
mod stylize;
mod xdog;

#[cfg(test)]
use cartoon::cartoonize_with;
pub(crate) use cartoon::{CartoonParams, cartoonize, digital_paint};
#[cfg(test)]
pub(crate) use color_filters::metallic_curve;
pub(crate) use color_filters::{
    EyeColour, chromatic_aberration, color_temperature, eye_reduction, histogram_equalization,
    histogram_optimization, metallic, radial_brighten, shift_colors, stretch_histogram,
};
pub(crate) use distort::*;
pub(crate) use edges::{emboss, find_edges, neon_edge, relief, rock};
pub(crate) use motion_blur::{radial_blur, zoom_blur};
pub(crate) use noise::{noise, white_noise};
pub(crate) use oklab::*;
pub(crate) use outline_strokes::*;
pub(crate) use outlines::*;
pub(crate) use scatter::{explosion, rain_drop};
pub(crate) use smoothing::{
    blur_tv, fast_gaussian_blur, gaussian_blur, median, tv_smooth_plane, unsharp_mask,
};
pub(crate) use stylize::{blinds, button_3d, oil_paint, pixelize};
pub(crate) use xdog::*;

#[cfg(test)]
mod tests;
