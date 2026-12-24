//! Gaussian and total-variation smoothing, median filtering and unsharp masking.

use image::RgbaImage;

// ------------------------------------------------------------------ helpers

/// The three colour planes (R, G, B); pixels that are fully transparent read as grey 128 (the plug-in does the same
/// for 32-bit pictures).
fn planes(img: &RgbaImage) -> [Vec<u8>; 3] {
    let n = (img.width() * img.height()) as usize;
    let mut p = [vec![0u8; n], vec![0u8; n], vec![0u8; n]];
    for (i, px) in img.pixels().enumerate() {
        for c in 0..3 {
            p[c][i] = if px[3] == 0 { 128 } else { px[c] };
        }
    }
    p
}

/// Writes the planes back, except into fully transparent pixels.
fn write_planes(img: &mut RgbaImage, p: &[Vec<u8>; 3]) {
    for (i, px) in img.pixels_mut().enumerate() {
        if px[3] != 0 {
            for c in 0..3 {
                px[c] = p[c][i];
            }
        }
    }
}

/// Runs `f` on every row, then on every column, of a plane.
fn rows_then_columns(plane: &mut [u8], w: usize, h: usize, f: &dyn Fn(&[u8], &mut [u8])) {
    let mut out = vec![0u8; w.max(h)];
    for y in 0..h {
        let row = plane[y * w..(y + 1) * w].to_vec();
        f(&row, &mut out[..w]);
        plane[y * w..(y + 1) * w].copy_from_slice(&out[..w]);
    }
    let mut col = vec![0u8; h];
    for x in 0..w {
        for y in 0..h {
            col[y] = plane[y * w + x];
        }
        f(&col, &mut out[..h]);
        for y in 0..h {
            plane[y * w + x] = out[y];
        }
    }
}

/// One box blur of radius `r` along a line: trunc(mean of the 2r+1 values around, edges repeated, * 1 + 0.5)
/// (Effects.dll FUN_180039bf0 / FUN_18003a090).
fn box_line(line: &[u8], out: &mut [u8], r: i64) {
    let n = line.len() as i64;
    if n == 0 {
        return;
    }
    let mut pre = vec![0i64; line.len() + 1];
    for i in 0..line.len() {
        pre[i + 1] = pre[i] + line[i] as i64;
    }
    let dv = 1.0 / (2 * r + 1) as f64;
    for x in 0..n {
        let (lo, hi) = (x - r, x + r);
        let left = (hi.min(-1) - lo + 1).max(0);
        let right = (hi - lo.max(n) + 1).max(0);
        let (ml, mh) = (lo.max(0), hi.min(n - 1));
        let mid = if ml <= mh {
            pre[(mh + 1) as usize] - pre[ml as usize]
        } else {
            0
        };
        let sum = left * line[0] as i64 + right * line[(n - 1) as usize] as i64 + mid;
        out[x as usize] = (sum as f64 * dv + 0.5) as i64 as u8;
    }
}

/// Stack blur of radius `r` along a line: triangle weights (r + 1 - |k|), edges repeated, integer division by
/// (r + 1)^2 (Effects.dll FUN_180055290).
fn stack_line(line: &[u8], out: &mut [u8], r: i64) {
    let n = line.len() as i64;
    if n == 0 {
        return;
    }
    let ext = r + 2;
    let total = (n + 2 * ext) as usize;
    let mut p1 = vec![0i64; total];
    let mut p2 = vec![0i64; total];
    let (mut s1, mut s2) = (0i64, 0i64);
    for i in 0..total {
        let v = line[(i as i64 - ext).clamp(0, n - 1) as usize] as i64;
        s1 += v;
        s2 += s1;
        p1[i] = s1;
        p2[i] = s2;
    }
    let div = (r + 1) * (r + 1);
    for x in 0..n {
        let idx = (x + ext) as usize;
        let tri = p2[idx + r as usize] - 2 * p2[idx - 1] + p2[idx - r as usize - 2];
        out[x as usize] = (tri / div) as u8;
    }
}

// ------------------------------------------------------------------ effects 2, 3: Gaussian blurs

/// Box sizes whose three successive blurs approximate a Gaussian of standard deviation `sigma` (FUN_18003a660).
pub(super) fn boxes_for_gauss(sigma: f64, n: usize) -> Vec<i64> {
    let s12 = sigma * 12.0 * sigma;
    let nf = n as f64;
    let mut wl = (s12 / nf + 1.0).sqrt().floor() as i64;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let m = ((s12 - nf * (wl * wl) as f64 - 4.0 * nf * wl as f64 - 3.0 * nf)
        / (-4.0 * wl as f64 - 4.0)
        + 0.5) as i64;
    (0..n as i64)
        .map(|i| if i < m { wl } else { wl + 2 })
        .collect()
}

/// Effects > Gaussian Blur (filter no. 2, FUN_1800399f0): sigma = amount (at most the picture width), three box
/// blurs per colour plane.
pub fn gaussian_blur(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut out = img.clone();
    if w == 0 || h == 0 {
        return out;
    }
    let sigma = (amount.clamp(1, 100) as usize).min(w) as f64;
    let sizes = boxes_for_gauss(sigma, 3);
    let mut pl = planes(img);
    for p in pl.iter_mut() {
        for s in &sizes {
            let r = (s - 1) / 2;
            rows_then_columns(p, w, h, &|l, o| box_line(l, o, r));
        }
    }
    write_planes(&mut out, &pl);
    out
}

/// Effects > Fast Gaussian Blur (filter no. 3, FUN_180055290): a stack blur with radius = amount (1 - 199, at most
/// the picture width).
pub fn fast_gaussian_blur(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut out = img.clone();
    if w == 0 || h == 0 || amount < 1 {
        return out;
    }
    let r = (amount.clamp(1, 200) as usize).min(w) as i64;
    let mut pl = planes(img);
    for p in pl.iter_mut() {
        rows_then_columns(p, w, h, &|l, o| stack_line(l, o, r));
    }
    write_planes(&mut out, &pl);
    out
}

// ------------------------------------------------------------------ effect 4: Blur 2 (total variation)

/// Effects > Blur 2 (total variation method), filter no. 4. ESTIMATED: the original (FUN_18001e440 -> FUN_18001eb60,
/// 1000 lines of floating point code) was not ported; this is a standard total-variation smoothing: `iterations`
/// (1 - 10) sets how many rounds, `regularization` (-255 - 255, start 20) how strong each round is.
pub fn blur_tv(img: &RgbaImage, iterations: i32, regularization: i32) -> RgbaImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut out = img.clone();
    if w < 2 || h < 2 {
        return out;
    }
    let steps = iterations.clamp(1, 10) as usize * 8;
    let k = (regularization.unsigned_abs().max(1) as f32) / 20.0;
    for c in 0..3 {
        let f: Vec<f32> = img.pixels().map(|p| p[c] as f32).collect();
        let u = tv_smooth_plane(&f, w, h, steps, k);
        for (i, p) in out.pixels_mut().enumerate() {
            p[c] = u[i].round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// The total variation smoothing of one plane of values (0 - 255 scale): `steps` diffusion steps with the
/// strength `k`. Flat noise melts away, strong edges stay.
pub fn tv_smooth_plane(f: &[f32], w: usize, h: usize, steps: usize, k: f32) -> Vec<f32> {
    let mut current = f.to_vec();
    let mut next = current.clone();
    let mut gradient = vec![(0.0, 0.0); w * h];
    for _ in 0..steps {
        normal_gradient(&current, (w, h), &mut gradient);
        diffuse(&current, &mut next, (w, h), &gradient, k);
        std::mem::swap(&mut current, &mut next);
    }
    current
}

fn normal_gradient(plane: &[f32], (w, h): (usize, usize), gradient: &mut [(f32, f32)]) {
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let gx = plane[y * w + (x + 1).min(w - 1)] - plane[i];
            let gy = plane[(y + 1).min(h - 1) * w + x] - plane[i];
            let norm = (gx * gx + gy * gy + 1.0).sqrt();
            gradient[i] = (gx / norm, gy / norm);
        }
    }
}

fn diffuse(
    plane: &[f32],
    next: &mut [f32],
    (w, h): (usize, usize),
    gradient: &[(f32, f32)],
    strength: f32,
) {
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let dx = gradient[i].0 - if x > 0 { gradient[i - 1].0 } else { 0.0 };
            let dy = gradient[i].1 - if y > 0 { gradient[i - w].1 } else { 0.0 };
            next[i] = plane[i] + 0.12_f32 * strength * (dx + dy) * 4.0;
        }
    }
}

// ------------------------------------------------------------------ effect 8: Median filter

/// Effects > Median filter (Noise removal) (filter no. 8, FUN_18002aee0): every colour value becomes the median of
/// the n x n square around it (n = 3 - 9, odd; fewer values at the edges; the mean of the two middle ones when the
/// number of values is even).
pub fn median(img: &RgbaImage, size: i32) -> RgbaImage {
    let mut out = img.clone();
    let half = (size | 1).clamp(3, 9) / 2;
    let mut channels: [Vec<i32>; 3] = std::array::from_fn(|_| Vec::new());
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        collect_neighborhood(img, (x as i32, y as i32), half, &mut channels);
        for (sample, values) in pixel.0.iter_mut().zip(&mut channels) {
            values.sort_unstable();
            let mid = values.len() / 2;
            *sample = if values.len() % 2 == 0 {
                ((values[mid - 1] + values[mid]) / 2) as u8
            } else {
                values[mid] as u8
            };
        }
    }
    out
}

fn collect_neighborhood(
    img: &RgbaImage,
    (x, y): (i32, i32),
    half: i32,
    channels: &mut [Vec<i32>; 3],
) {
    for values in channels.iter_mut() {
        values.clear();
    }
    let right = (x + half).min(img.width() as i32 - 1);
    let bottom = (y + half).min(img.height() as i32 - 1);
    for yy in (y - half).max(0)..=bottom {
        for xx in (x - half).max(0)..=right {
            let pixel = img.get_pixel(xx as u32, yy as u32);
            for (values, sample) in channels.iter_mut().zip(pixel.0) {
                values.push(i32::from(sample));
            }
        }
    }
}

// ------------------------------------------------------------------ effect 12: Unsharp mask

/// Effects > Unsharp mask (filter no. 12, FUN_18002ecb0): a = amount * 0.5 (amount 0 - 10, at most 10.0);
/// every value becomes trunc(value * (a + 1) - blurred * a), clamped, where "blurred" is the mean (sum / 25) of the
/// 5 x 5 square around the pixel. Squares reaching over the right / bottom edge repeat the last column / row; over
/// the left / top edge the pixel itself is used instead.
pub fn unsharp_mask(img: &RgbaImage, amount: i32) -> RgbaImage {
    let mut out = img.clone();
    let a = amount.clamp(0, 10) as f64 * 0.5;
    if a <= 0.0 {
        return out;
    }
    let k = a + 1.0;
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        let sum = unsharp_neighborhood(img, (x as i32, y as i32));
        for (sample, total) in pixel.0.iter_mut().zip(sum) {
            let blurred = (total / 25) as f64;
            *sample = ((f64::from(*sample) * k - blurred * a) as i64).clamp(0, 255) as u8;
        }
    }
    out
}

fn unsharp_neighborhood(img: &RgbaImage, (x, y): (i32, i32)) -> [i32; 3] {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut sum = [0; 3];
    for yy in y - 2..=y + 2 {
        for xx in x - 2..=x + 2 {
            let (sx, sy) = if yy < 0 || xx < 0 {
                (x, y)
            } else {
                (xx.min(w - 1), yy.min(h - 1))
            };
            let pixel = img.get_pixel(sx as u32, sy as u32);
            for (total, sample) in sum.iter_mut().zip(pixel.0) {
                *total += i32::from(sample);
            }
        }
    }
    sum
}
