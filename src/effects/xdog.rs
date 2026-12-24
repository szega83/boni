//! Difference-of-Gaussians ink for the fine-detail and full outline layers.

use super::outlines::no_outline_work;
use super::*;

/// The numbers of the XDoG branch.
#[derive(Clone, Debug, PartialEq)]
pub struct XdogTuning {
    /// Sigma of the fine and the coarse scale (pixels).
    pub sigma_fine: f32,
    pub sigma_coarse: f32,
    /// The DoG response (lightness units) at which ink begins, and the extra response until it is full, per scale.
    pub eps_fine: f32,
    pub ramp_fine: f32,
    pub eps_coarse: f32,
    pub ramp_coarse: f32,
    /// Weight of fine-scale ink (thin lines are a little lighter than the heavy ones).
    pub fine_weight: f32,
    /// Shortest connected piece of ink kept (pixels), unless it is dense.
    pub min_area: usize,
    /// Sigma of the neighbourhood in which many short lines together count as texture (fur, moss, hair).
    pub texture_sigma: f32,
}

impl XdogTuning {
    pub fn for_setting(outlines: i32, w: usize, h: usize) -> Self {
        let s = outlines.clamp(0, 100) as f32 / 100.0;
        let sf = (w.min(h) as f32 / 900.0).clamp(0.6, 3.0);
        let diag = ((w * w + h * h) as f32).sqrt();
        // the slider mostly sets the strength of the ink; the sensitivity changes only a little with it
        let sens = 1.25 - 0.6 * s;
        XdogTuning {
            sigma_fine: 0.75 * sf,
            sigma_coarse: 2.0 * sf,
            eps_fine: 0.010 * sens,
            ramp_fine: 0.016,
            eps_coarse: 0.014 * sens,
            ramp_coarse: 0.026,
            fine_weight: 0.85,
            min_area: (diag * 0.012) as usize + 6,
            texture_sigma: 5.0 * sf,
        }
    }
}

/// The ink coverage (0 - 1, continuous) of the XDoG outline extraction: the difference of two Gaussians of the
/// lightness is large on both sides of an edge; a soft (tanh) threshold turns it into ink. Two scales: the fine
/// one finds small features (eyes, spokes) as thin lines, the coarse one finds the large boundaries as heavier lines.
/// Isolated bits of ink are dropped. The colour branch's smoothing is not involved.
pub fn xdog_ink(img: &RgbaImage, outlines: i32) -> Vec<f32> {
    xdog_layer(img, outlines, true)
}

/// The fine-detail layer of the combined method: only the thin XDoG lines (eyes, mouths, lashes, spokes, seams), with
/// the texture suppression turned up so that dense fur, moss and hair do not turn into scratch-like hatching.
pub fn fine_detail_ink(img: &RgbaImage, outlines: i32) -> Vec<f32> {
    xdog_layer(img, outlines, false)
}

pub(crate) fn xdog_layer(img: &RgbaImage, outlines: i32, with_heavy_lines: bool) -> Vec<f32> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    if no_outline_work(outlines, w, h) {
        return vec![0.0; w * h];
    }
    let t = XdogTuning::for_setting(outlines, w, h);
    // OKLab lightness and the two colour planes: edges between colours of the same lightness count too
    let n = w * h;
    let (mut l, mut ca, mut cb) = (vec![0f32; n], vec![0f32; n], vec![0f32; n]);
    for (i, p) in img.pixels().enumerate() {
        let [a, b, c] = rgb_to_oklab(p[0], p[1], p[2]);
        l[i] = a;
        ca[i] = b;
        cb[i] = c;
    }
    let dog = |sigma: f32| -> Vec<f32> {
        let band = |plane: &[f32]| -> Vec<f32> {
            let (g1, g2) = (
                gaussian_plane(plane, w, h, sigma),
                gaussian_plane(plane, w, h, sigma * 1.6),
            );
            g1.iter().zip(&g2).map(|(a, b)| a - b).collect()
        };
        let (dl, da, db) = (band(&l), band(&ca), band(&cb));
        // large on both sides of an edge, but the bright side counts less: the line hugs the dark side (like ink drawn
        // on the darker object) and leaves only a thin rim on the light side, which keeps bright surroundings clean
        (0..n)
            .map(|i| {
                let u = if dl[i] > 0.0 { dl[i] * 0.55 } else { -dl[i] };
                (u * u + 0.64 * (da[i] * da[i] + db[i] * db[i])).sqrt()
            })
            .collect()
    };
    // fine scale: a crisp line along every edge that is clear enough (soft tanh threshold, continuous ink)
    let phi = 2.0 / t.ramp_fine;
    let fine: Vec<f32> = dog(t.sigma_fine)
        .iter()
        .map(|&u| {
            if u <= t.eps_fine {
                0.0
            } else {
                (phi * (u - t.eps_fine)).tanh()
            }
        })
        .collect();
    // coarse scale: how large the structure is that the edge belongs to; large boundaries get a heavier line (the fine
    // line grown by a pixel), small features keep the thin one
    let big: Vec<f32> = dog(t.sigma_coarse)
        .iter()
        .map(|&u| ((u - t.eps_coarse) / t.ramp_coarse).clamp(0.0, 1.0))
        .map(|x| x * x * (3.0 - 2.0 * x))
        .collect();
    let wide = grow_lines(&fine, w, h, 1);
    let widest = grow_lines(&wide, w, h, 1);
    let mut ink: Vec<f32> = (0..w * h)
        .map(|i| {
            // the larger the structure, the heavier the line: thin (small features), medium, heavy (silhouettes)
            let heavy = ((big[i] - 0.55) / 0.45).clamp(0.0, 1.0);
            if with_heavy_lines {
                (fine[i] * t.fine_weight)
                    .max(wide[i] * big[i])
                    .max(widest[i] * heavy)
                    .powf(0.75)
            } else {
                (fine[i] * t.fine_weight).powf(0.75)
            }
        })
        .collect();
    // texture: where many short lines sit close together (fur, moss, hair) only the boundaries of large structures stay,
    // the rest is thinned out; isolated fine lines (eyes, mouths, spokes) are not in such a crowd and stay
    // (a long continuous line is no texture, however close its neighbours: spokes, seams, hair outlines)
    let on: Vec<bool> = fine.iter().map(|v| *v > 0.3).collect();
    let run = stroke_sizes(&on, w, h);
    let crowd = gaussian_plane(
        &on.iter()
            .map(|b| if *b { 1.0 } else { 0.0 })
            .collect::<Vec<f32>>(),
        w,
        h,
        t.texture_sigma,
    );
    // (the fine layer is stricter: its crowd limit is lower and it removes nearly all of a crowd)
    let (crowd_from, crowd_span, crowd_cut) = if with_heavy_lines {
        (0.16, 0.18, 0.75)
    } else {
        (0.11, 0.14, 0.95)
    };
    for i in 0..w * h {
        let x = ((crowd[i] - crowd_from) / crowd_span).clamp(0.0, 1.0);
        let long = (run[i] as f32 / (t.min_area as f32 * 6.0)).clamp(0.0, 1.0);
        ink[i] *= 1.0 - crowd_cut * x * x * (3.0 - 2.0 * x) * (1.0 - big[i]) * (1.0 - long);
    }
    // coherence: drop connected pieces of ink that are small, unless they are dense
    let mut keep: Vec<bool> = ink.iter().map(|v| *v > 0.35).collect();
    drop_short_strokes(&mut keep, &ink, w, h, t.min_area, 0.9);
    let kept = grow_lines(
        &keep
            .iter()
            .map(|k| if *k { 1.0 } else { 0.0 })
            .collect::<Vec<f32>>(),
        w,
        h,
        1,
    );
    for (v, k) in ink.iter_mut().zip(&kept) {
        *v *= k;
    }
    ink
}
