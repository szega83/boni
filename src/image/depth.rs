//! Colour depth: reducing the number of colours (median cut palette, dithering), grey and black-and-white pictures, and
//! flattening the transparency.

use super::*;

// ------------------------------------------------------------------ colour depth

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DepthMode {
    TrueColor,
    Rgb565,
    Colors(u32),
}

/// Put the picture on `window` colour where it is transparent ("apply alpha to window colour").
pub fn flatten_alpha(img: &RgbaImage, window: [u8; 3]) -> RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let a = p[3] as u32;
        if a != 255 {
            for c in 0..3 {
                p[c] = ((p[c] as u32 * a + window[c] as u32 * (255 - a) + 127) / 255) as u8;
            }
            p[3] = 255;
        }
    }
    out
}

pub(crate) fn key15(r: u8, g: u8, b: u8) -> usize {
    ((r as usize >> 3) << 10) | ((g as usize >> 3) << 5) | (b as usize >> 3)
}

/// Colour histogram on 5 bits per channel, with the exact channel sums of every bin (for the averages).
pub(crate) struct Histogram15 {
    cnt: Vec<u64>,
    sum: Vec<[u64; 3]>,
}

impl Histogram15 {
    fn of(img: &RgbaImage) -> Self {
        let mut h = Histogram15 {
            cnt: vec![0u64; 32768],
            sum: vec![[0u64; 3]; 32768],
        };
        for p in img.pixels() {
            let k = key15(p[0], p[1], p[2]);
            h.cnt[k] += 1;
            for c in 0..3 {
                h.sum[k][c] += p[c] as u64;
            }
        }
        h
    }

    fn used_bins(&self) -> Vec<usize> {
        (0..32768).filter(|&k| self.cnt[k] > 0).collect()
    }

    /// Mean colour of the pixels of a group of bins.
    fn mean(&self, bin_keys: &[usize]) -> [u8; 3] {
        let mut s = [0u64; 3];
        let mut c = 0u64;
        for &k in bin_keys {
            c += self.cnt[k];
            for ch in 0..3 {
                s[ch] += self.sum[k][ch];
            }
        }
        [(s[0] / c) as u8, (s[1] / c) as u8, (s[2] / c) as u8]
    }
}

/// The 5-bit value of channel `c` (0 red, 1 green, 2 blue) of a histogram key.
pub(crate) fn key_channel(k: usize, c: usize) -> usize {
    match c {
        0 => k >> 10,
        1 => (k >> 5) & 31,
        _ => k & 31,
    }
}

/// How worth splitting a box of bins is: its population times its longest side + 1, and the axis to split along.
pub(crate) fn split_priority(h: &Histogram15, bin_keys: &[usize]) -> (u64, usize) {
    let mut lo = [31usize; 3];
    let mut hi = [0usize; 3];
    let mut pop = 0u64;
    for &k in bin_keys {
        pop += h.cnt[k];
        for c in 0..3 {
            lo[c] = lo[c].min(key_channel(k, c));
            hi[c] = hi[c].max(key_channel(k, c));
        }
    }
    let (mut axis, mut range) = (0, 0);
    for c in 0..3 {
        if hi[c] - lo[c] >= range {
            range = hi[c] - lo[c];
            axis = c;
        }
    }
    (pop * (range as u64 + 1), axis)
}

/// Sorts the box along `axis` and cuts it where half of its population is on each side.
pub(crate) fn split_at_median(
    h: &Histogram15,
    mut bin_keys: Vec<usize>,
    axis: usize,
) -> (Vec<usize>, Vec<usize>) {
    bin_keys.sort_by_key(|&k| key_channel(k, axis));
    let total: u64 = bin_keys.iter().map(|&k| h.cnt[k]).sum();
    let mut acc = 0u64;
    let mut cut = 1;
    for (j, &k) in bin_keys.iter().enumerate() {
        acc += h.cnt[k];
        if acc * 2 >= total {
            cut = (j + 1).min(bin_keys.len() - 1).max(1);
            break;
        }
    }
    let right = bin_keys.split_off(cut);
    (bin_keys, right)
}

/// Median-cut palette of at most `n` colours.
pub(crate) fn median_cut(img: &RgbaImage, n: usize) -> Vec<[u8; 3]> {
    let h = Histogram15::of(img);
    let bins = h.used_bins();
    if bins.is_empty() {
        return vec![[0, 0, 0]];
    }
    let mut boxes: Vec<Vec<usize>> = vec![bins];
    while boxes.len() < n {
        // pick the box with the biggest (population * longest side) that can still be split
        let mut best: Option<(usize, u64, usize)> = None;
        for (i, b) in boxes.iter().enumerate() {
            if b.len() < 2 {
                continue;
            }
            let (score, axis) = split_priority(&h, b);
            if best.map_or(true, |(_, s, _)| score > s) {
                best = Some((i, score, axis));
            }
        }
        let Some((i, _, axis)) = best else { break };
        let (left, right) = split_at_median(&h, boxes.swap_remove(i), axis);
        boxes.push(left);
        boxes.push(right);
    }
    boxes.iter().map(|b| h.mean(b)).collect()
}

pub(crate) fn nearest(pal: &[[u8; 3]], r: i32, g: i32, b: i32) -> usize {
    let mut best = 0;
    let mut bd = i32::MAX;
    for (i, p) in pal.iter().enumerate() {
        let d = (p[0] as i32 - r).pow(2) + (p[1] as i32 - g).pow(2) + (p[2] as i32 - b).pow(2);
        if d < bd {
            bd = d;
            best = i;
        }
    }
    best
}

/// Decrease colour depth. Palette modes use median cut (or evenly spaced greys when `gray`),
/// optionally with Floyd-Steinberg error diffusion (the original's default is on).
pub fn reduce_colors(
    img: &RgbaImage,
    mode: DepthMode,
    dither: bool,
    gray: bool,
    window: [u8; 3],
) -> RgbaImage {
    let flat = flatten_alpha(img, window);
    match mode {
        DepthMode::TrueColor => flat,
        DepthMode::Rgb565 => {
            let mut out = flat;
            for p in out.pixels_mut() {
                let (r, g, b) = (p[0] >> 3, p[1] >> 2, p[2] >> 3);
                p[0] = (r << 3) | (r >> 2);
                p[1] = (g << 2) | (g >> 4);
                p[2] = (b << 3) | (b >> 2);
            }
            out
        }
        DepthMode::Colors(n) => {
            let n = n.clamp(2, 256) as usize;
            let pal: Vec<[u8; 3]> = if gray {
                (0..n)
                    .map(|i| {
                        let v = (i * 255 / (n - 1)) as u8;
                        [v, v, v]
                    })
                    .collect()
            } else if n == 2 {
                vec![[0, 0, 0], [255, 255, 255]]
            } else {
                median_cut(&flat, n)
            };
            let (w, h) = (flat.width() as usize, flat.height() as usize);
            let mut lut = vec![-1i16; 32768];
            let mut look = |r: i32, g: i32, b: i32| -> usize {
                let k = key15(
                    r.clamp(0, 255) as u8,
                    g.clamp(0, 255) as u8,
                    b.clamp(0, 255) as u8,
                );
                if lut[k] < 0 {
                    // nearest to the centre of the 5-bit cell
                    let cr = ((k >> 10) << 3 | 4) as i32;
                    let cg = (((k >> 5) & 31) << 3 | 4) as i32;
                    let cb = ((k & 31) << 3 | 4) as i32;
                    lut[k] = nearest(&pal, cr, cg, cb) as i16;
                }
                lut[k] as usize
            };
            let mut out = flat.clone();
            if !dither {
                for p in out.pixels_mut() {
                    let q = pal[look(p[0] as i32, p[1] as i32, p[2] as i32)];
                    p[0] = q[0];
                    p[1] = q[1];
                    p[2] = q[2];
                }
                return out;
            }
            // Floyd-Steinberg
            let mut err = vec![[0f32; 3]; (w + 2) * 2];
            let mut cur = 0usize;
            for y in 0..h {
                let nxt = 1 - cur;
                for e in err[nxt * (w + 2)..(nxt + 1) * (w + 2)].iter_mut() {
                    *e = [0.0; 3];
                }
                for x in 0..w {
                    let p = flat.get_pixel(x as u32, y as u32);
                    let e = err[cur * (w + 2) + x + 1];
                    let v = [p[0] as f32 + e[0], p[1] as f32 + e[1], p[2] as f32 + e[2]];
                    let idx = look(
                        v[0].round() as i32,
                        v[1].round() as i32,
                        v[2].round() as i32,
                    );
                    let q = pal[idx];
                    let d = [v[0] - q[0] as f32, v[1] - q[1] as f32, v[2] - q[2] as f32];
                    for c in 0..3 {
                        err[cur * (w + 2) + x + 2][c] += d[c] * 7.0 / 16.0;
                        err[nxt * (w + 2) + x][c] += d[c] * 3.0 / 16.0;
                        err[nxt * (w + 2) + x + 1][c] += d[c] * 5.0 / 16.0;
                        err[nxt * (w + 2) + x + 2][c] += d[c] * 1.0 / 16.0;
                    }
                    out.put_pixel(x as u32, y as u32, Rgba([q[0], q[1], q[2], 255]));
                }
                cur = nxt;
            }
            out
        }
    }
}

#[cfg(test)]
mod depth_tests {
    use super::*;

    #[test]
    fn canvas_places_image() {
        let img = RgbaImage::from_pixel(4, 2, Rgba([1, 2, 3, 255]));
        let out = change_canvas(&img, 8, 6, 4, Rgba([9, 9, 9, 255]));
        assert_eq!((out.width(), out.height()), (8, 6));
        assert_eq!(out.get_pixel(2, 2).0, [1, 2, 3, 255]); // centre: x offset 2, y offset 2
        assert_eq!(out.get_pixel(0, 0).0, [9, 9, 9, 255]);
        let tl = change_canvas(&img, 8, 6, 0, Rgba([9, 9, 9, 255]));
        assert_eq!(tl.get_pixel(0, 0).0, [1, 2, 3, 255]);
        let br = change_canvas(&img, 8, 6, 8, Rgba([9, 9, 9, 255]));
        assert_eq!(br.get_pixel(7, 5).0, [1, 2, 3, 255]);
        let cut = change_canvas(&img, 2, 2, 0, Rgba([9, 9, 9, 255]));
        assert_eq!(cut.get_pixel(1, 1).0, [1, 2, 3, 255]);
    }

    #[test]
    fn color_reduction_respects_the_palette_size() {
        let source = RgbaImage::from_fn(32, 24, |x, y| {
            Rgba([(x * 8) as u8, (y * 10) as u8, ((x + y) * 4) as u8, 255])
        });
        for colors in [2, 16, 256] {
            let reduced = reduce_colors(&source, DepthMode::Colors(colors), true, false, [0, 0, 0]);
            let palette = reduced
                .pixels()
                .map(|p| p.0)
                .collect::<std::collections::HashSet<_>>();
            assert_eq!(reduced.dimensions(), source.dimensions());
            assert!((2..=colors as usize).contains(&palette.len()));
            assert!(palette.iter().all(|p| p[3] == 255));
        }
    }
}
