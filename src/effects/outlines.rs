//! The outlines of Cartoonize (our own, not in the original): the structure-tensor contours, the XDoG ink, and the combined
//! two-layer method. Digital Paint never uses any of this (a test scans the source to make sure).

use super::*;

/// Nothing to draw: the Outlines setting is 0, or the picture is too small to have edges.
pub(super) fn no_outline_work(outlines: i32, w: usize, h: usize) -> bool {
    outlines <= 0 || w < 3 || h < 3
}

/// A Gaussian blur of one plane.
pub(crate) fn gaussian_plane(f: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.3 {
        return f.to_vec();
    }
    let r = (sigma * 3.0).ceil() as isize;
    let mut k: Vec<f32> = (-r..=r)
        .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);
    let tmp = gaussian_horizontal(f, (w, h), &k);
    gaussian_vertical(&tmp, (w, h), &k)
}

/// Every value becomes the weighted sum of the values around it in its row (the edge value repeated). The sum is made as
/// one multiply-add over the whole row per weight: contiguous memory the processor can read ahead and vectorize,
/// instead of a bounds-checked, clamped lookup per tap. The additions happen in the same order as in the plain
/// loop over the taps, so the result is bit for bit the same.
fn gaussian_horizontal(plane: &[f32], (w, h): (usize, usize), weights: &[f32]) -> Vec<f32> {
    let radius = weights.len() / 2;
    let mut out = vec![0.0; w * h];
    par::rows(&mut out, w, |y, row| {
        let src = &plane[y * w..(y + 1) * w];
        // the row with `radius` copies of its first and last value at both ends
        let mut padded = Vec::with_capacity(w + 2 * radius);
        padded.resize(radius, src[0]);
        padded.extend_from_slice(src);
        padded.resize(w + 2 * radius, src[w - 1]);
        for (j, weight) in weights.iter().enumerate() {
            for (acc, v) in row.iter_mut().zip(&padded[j..j + w]) {
                *acc += weight * v;
            }
        }
    });
    out
}

/// The same down the columns: an output row is the weighted sum of whole rows above and below it.
fn gaussian_vertical(plane: &[f32], (w, h): (usize, usize), weights: &[f32]) -> Vec<f32> {
    let radius = (weights.len() / 2) as isize;
    let mut out = vec![0.0; w * h];
    par::rows(&mut out, w, |y, row| {
        for (j, weight) in weights.iter().enumerate() {
            let yy = (y as isize + j as isize - radius).clamp(0, h as isize - 1) as usize;
            for (acc, v) in row.iter_mut().zip(&plane[yy * w..(yy + 1) * w]) {
                *acc += weight * v;
            }
        }
    });
    out
}

fn sample_plane(f: &[f32], (w, h): (usize, usize), (x, y): (f32, f32)) -> f32 {
    let (x, y) = (x.clamp(0.0, w as f32 - 1.0), y.clamp(0.0, h as f32 - 1.0));
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (x - x0 as f32, y - y0 as f32);
    (f[y0 * w + x0] * (1.0 - tx) + f[y0 * w + x1] * tx) * (1.0 - ty)
        + (f[y1 * w + x0] * (1.0 - tx) + f[y1 * w + x1] * tx) * ty
}

/// The numbers the single Outlines setting (0 - 100) stands for. Strength and size of the picture are taken into account
/// so that the same setting looks alike on a thumbnail and on a large photo.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineTuning {
    /// Edge strength (OKLab units, after smoothing) from which a line may start / continue.
    pub hi: f32,
    pub lo: f32,
    /// Shortest stroke kept (pixels); shorter ones only survive when they are strong.
    pub min_len: usize,
    /// A stroke counts as strong (and survives when short) from this edge strength.
    pub strong: f32,
    /// Two opposite weak edges closer than this are the two sides of a thin highlight (or dark hair) and go.
    pub pair_width: f32,
    /// How many times the lines are grown by a pixel.
    pub grow: i32,
    /// Sigma of the smoothing that the edge detection looks through (the colour branch is not affected).
    pub sigma: f32,
}

impl OutlineTuning {
    /// The numbers for the structural contours of the combined outline method: only long, coherent boundaries of
    /// large shapes (silhouettes, big folds), seen through a stronger smoothing, without exceptions for short
    /// strong strokes (mouths and eyes belong to the fine-detail layer); the Outlines setting hardly changes what is
    /// found (that is the ink's job). Sizes and widths scale with the picture size.
    pub fn structural(outlines: i32, w: usize, h: usize) -> Self {
        let (s, sf, diag, pair_width) = outline_scale(outlines, w, h);
        OutlineTuning {
            hi: 0.080 - 0.030 * s,
            lo: 0.030 - 0.010 * s,
            min_len: (diag * (0.048 - 0.010 * s)) as usize,
            strong: f32::MAX,
            pair_width,
            grow: (sf.round() as i32).max(1),
            sigma: 2.2 * sf,
        }
    }

    pub fn for_setting(outlines: i32, w: usize, h: usize) -> Self {
        let (s, sf, diag, pair_width) = outline_scale(outlines, w, h);
        OutlineTuning {
            hi: 0.075 - 0.07 * s,
            lo: 0.026 - 0.023 * s,
            min_len: (diag * (0.034 - 0.020 * s)).max(8.0) as usize,
            strong: 0.140 - 0.13 * s,
            pair_width,
            grow: if s < 0.2 {
                0
            } else if s < 0.7 {
                1
            } else {
                2
            } + if sf >= 1.8 { 1 } else { 0 },
            sigma: 1.4 * sf,
        }
    }
}

fn outline_scale(outlines: i32, w: usize, h: usize) -> (f32, f32, f32, f32) {
    let strength = outlines.clamp(0, 100) as f32 / 100.0;
    let scale = (w.min(h) as f32 / 900.0).clamp(0.5, 3.0);
    let diagonal = ((w * w + h * h) as f32).sqrt();
    (strength, scale, diagonal, (3.5 * scale).clamp(2.0, 7.0))
}

/// Edges with a direction: strength (thin lines after non-maximum suppression), the gradient of the lightness at
/// each pixel.
pub(crate) struct EdgeField {
    pub(crate) mag: Vec<f32>,
    pub(crate) gl: Vec<(f32, f32)>,
}

/// Strength of the edges of the picture (OKLab lightness and colour), measured on a copy that is smoothed on its own
/// (total variation for the lightness, a Gaussian for the colour), thinned to one-pixel lines.
pub(crate) fn structure_edges(img: &RgbaImage, sigma: f32) -> EdgeField {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let n = w * h;
    let lab = oklab_planes(img);
    let (lp, ap, bp) = (
        lab[0].iter().map(|l| l * 255.0).collect::<Vec<f32>>(),
        &lab[1],
        &lab[2],
    );
    // (the three planes are smoothed at the same time)
    let (ls, (asm, bsm)) = par::join(
        || -> Vec<f32> {
            gaussian_plane(&tv_smooth_plane(&lp, w, h, 24, 1.0), w, h, sigma * 0.7)
                .iter()
                .map(|v| v / 255.0)
                .collect()
        },
        || {
            par::join(
                || gaussian_plane(ap, w, h, sigma * 1.4),
                || gaussian_plane(bp, w, h, sigma * 1.4),
            )
        },
    );
    let at = |f: &[f32], x: isize, y: isize| {
        f[(y.clamp(0, h as isize - 1) as usize) * w + x.clamp(0, w as isize - 1) as usize]
    };
    let grad = |f: &[f32], x: isize, y: isize| {
        (
            (at(f, x + 1, y) - at(f, x - 1, y)) * 0.5,
            (at(f, x, y + 1) - at(f, x, y - 1)) * 0.5,
        )
    };
    let wc = 1.5f32;
    let tensor: Vec<(f32, f32, (f32, f32))> = par::map_index(n, |i| {
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        {
            let (lx, ly) = grad(&ls, x, y);
            let (ax, ay) = grad(&asm, x, y);
            let (bx, by) = grad(&bsm, x, y);
            // the structure tensor of the three planes: strength and direction of the strongest change
            let jxx = lx * lx + wc * wc * (ax * ax + bx * bx);
            let jyy = ly * ly + wc * wc * (ay * ay + by * by);
            let jxy = lx * ly + wc * wc * (ax * ay + bx * by);
            let tr = jxx + jyy;
            let disc = ((jxx - jyy) * (jxx - jyy) + 4.0 * jxy * jxy).sqrt();
            (
                (0.5 * (tr + disc)).sqrt(),
                0.5 * (2.0 * jxy).atan2(jxx - jyy),
                (lx, ly),
            )
        }
    });
    let raw: Vec<f32> = tensor.iter().map(|t| t.0).collect();
    let theta: Vec<f32> = tensor.iter().map(|t| t.1).collect();
    let gl: Vec<(f32, f32)> = tensor.iter().map(|t| t.2).collect();
    // non-maximum suppression: keep a pixel only where it is the strongest across the edge
    let mag: Vec<f32> = par::map_index(n, |i| {
        let (x, y) = (i % w, i / w);
        let m = raw[i];
        if m <= 0.0 {
            return 0.0;
        }
        let (dx, dy) = (theta[i].cos(), theta[i].sin());
        let a = sample_plane(&raw, (w, h), (x as f32 + dx, y as f32 + dy));
        let b = sample_plane(&raw, (w, h), (x as f32 - dx, y as f32 - dy));
        if m >= a && m > b { m } else { 0.0 }
    });
    EdgeField { mag, gl }
}

/// The outline layer: line strength 0 - 1 per pixel. Steps: independent smoothing and structure edges (thin lines),
/// hysteresis, removal of short strokes and of the double edges of thin highlights, line strength that follows the
/// edge strength, growing to the line width, antialiasing.
pub fn outline_strength(img: &RgbaImage, outlines: i32) -> Vec<f32> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if no_outline_work(outlines, w, h) {
        return vec![0.0; w * h];
    }
    outline_strength_tuned(img, &OutlineTuning::for_setting(outlines, w, h))
}

/// The structure branch with its numbers given (see `OutlineTuning`).
pub(crate) fn outline_strength_tuned(img: &RgbaImage, t: &OutlineTuning) -> Vec<f32> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let field = structure_edges(img, t.sigma);
    let mut keep = hysteresis(&field.mag, w, h, t.lo, t.hi);
    drop_short_strokes(&mut keep, &field.mag, w, h, t.min_len, t.strong);
    drop_edge_pairs(&mut keep, &field, w, h, t.pair_width, t.strong.max(0.09));
    drop_short_strokes(&mut keep, &field.mag, w, h, t.min_len, t.strong);
    // line strength follows the edge strength (weak contours lighter, strong ones solid)
    let mut line = vec![0f32; w * h];
    for i in 0..w * h {
        if keep[i] {
            line[i] = 0.6 + 0.4 * ((field.mag[i] - t.lo) / (t.strong - t.lo)).clamp(0.0, 1.0);
        }
    }
    let line = grow_lines(&line, w, h, t.grow);
    // antialiasing: a light blur, then the peak is brought back to full strength
    let soft = gaussian_plane(&line, w, h, 0.75);
    soft.iter()
        .zip(&line)
        .map(|(s, l)| (s * 1.35).min(1.0).max(*l * 0.0))
        .collect()
}

// --- experimental outline branch: XDoG ink, drawn as a darkening of the colours

/// How the line layer of Cartoonize is made and laid on the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutlineMethod {
    /// Structure edges with hysteresis (`outline_strength`), a fixed dark colour blended over them. The earlier
    /// version, kept for comparison (the tests and `dump_outline_ab` use it); the effect itself uses `Xdog`.
    #[allow(dead_code)]
    Contour,
    /// XDoG ink (`xdog_ink`), laid on by darkening the colours underneath (`darken_with_ink`).
    #[allow(dead_code)]
    Xdog,
    /// Two layers with a visual hierarchy: structural contours (long coherent boundaries, `structural_contours`)
    /// at full ink and fine details (thin XDoG lines, `fine_detail_ink`) at about a third of it.
    Combined,
}

/// How strong the fine-detail layer is drawn compared to the structural contours.
pub const FINE_DETAIL_WEIGHT: f32 = 0.32;

/// The structural layer: long coherent contours of large shapes, line strength 0 - 1 (0 for Outlines = 0).
pub fn structural_contours(img: &RgbaImage, outlines: i32) -> Vec<f32> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if no_outline_work(outlines, w, h) {
        return vec![0.0; w * h];
    }
    outline_strength_tuned(img, &OutlineTuning::structural(outlines, w, h))
}

/// The two layers together as one coverage (0 - 1): the structural contours get the full ink strength (a little
/// more than the slider says, so that they lead), the fine details a third of it.
pub fn combined_ink(img: &RgbaImage, outlines: i32) -> Vec<f32> {
    let strength = ink_strength(outlines);
    // (the two layers are independent: made at the same time)
    let (s, f) = par::join(
        || structural_contours(img, outlines),
        || fine_detail_ink(img, outlines),
    );
    let sk = (strength * 1.25).min(1.0);
    s.iter()
        .zip(&f)
        .map(|(s, f)| {
            let (a, b) = (s * sk, f * strength * FINE_DETAIL_WEIGHT);
            1.0 - (1.0 - a) * (1.0 - b)
        })
        .collect()
}

/// How dark the ink is at full coverage for the Outlines setting (0 - 100): none at 0, then rising so that low values
/// give light line work and high values black lines.
pub fn ink_strength(outlines: i32) -> f32 {
    let s = outlines.clamp(0, 100) as f32 / 100.0;
    if s <= 0.0 {
        0.0
    } else {
        1.0 - (1.0 - s).powf(2.4)
    }
}

/// Lays ink on the colour layer by darkening what is there: in OKLab the lightness is multiplied by
/// `1 - coverage * strength` (towards a black that keeps a trace of the colour) and the chroma a little less than
/// that, so the line is a darker shade of the surface it runs over rather than a black stripe.
pub fn darken_with_ink(colour: &mut RgbaImage, coverage: &[f32], strength: f32) {
    let w = colour.width() as usize;
    par::pixels_init(
        colour,
        || None::<([u8; 3], f32, [u8; 3])>,
        |last, x, y, px| {
            let k = (coverage[y as usize * w + x as usize] * strength).clamp(0.0, 1.0);
            if k <= 0.003 {
                return;
            }
            let rgb = [px[0], px[1], px[2]];
            if let Some((from, kk, to)) = *last {
                if from == rgb && (kk - k).abs() < 0.004 {
                    px[0] = to[0];
                    px[1] = to[1];
                    px[2] = to[2];
                    return;
                }
            }
            let [l, a, b] = rgb_to_oklab(rgb[0], rgb[1], rgb[2]);
            let dark = 1.0 - 0.97 * k;
            let chroma_keep = 1.0 - 0.45 * k;
            let out = oklab_to_rgb([l * dark, a * chroma_keep, b * chroma_keep]);
            *last = Some((rgb, k, out));
            px[0] = out[0];
            px[1] = out[1];
            px[2] = out[2];
        },
    );
}
