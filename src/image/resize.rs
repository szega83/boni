//! Resampling and working-memory checks.

use image::{RgbaImage, imageops, imageops::FilterType};

use super::check_output_size;

pub fn resize(img: &RgbaImage, w: u32, h: u32, filter: FilterType) -> RgbaImage {
    if filter == FilterType::Lanczos3 {
        return resize_original(img, w, h);
    }
    imageops::resize(img, w.max(1), h.max(1), filter)
}

/// Per-axis weights, measured from the original (Wine, /resize with /resample):
/// shrinking = area average of the covered source pixels (the original's "FastResampleDown"),
/// enlarging = Lanczos-3 with corner-aligned sampling (output 0 .. last = input 0 .. last).
fn axis_weights(n_in: usize, n_out: usize) -> Vec<Vec<(usize, f32)>> {
    if n_in == n_out {
        return (0..n_out).map(|i| vec![(i, 1.0)]).collect();
    }
    if n_out < n_in {
        let s = n_in as f64 / n_out as f64;
        return (0..n_out)
            .map(|o| {
                let (a, b) = (o as f64 * s, (o + 1) as f64 * s);
                let i1 = (b.ceil() as usize).min(n_in);
                (a.floor() as usize..i1)
                    .filter_map(|i| {
                        let w = b.min((i + 1) as f64) - a.max(i as f64);
                        if w > 1e-9 {
                            Some((i, (w / s) as f32))
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .collect();
    }
    let sinc = |x: f64| {
        if x == 0.0 {
            1.0
        } else {
            (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
        }
    };
    let lanczos = |x: f64| {
        if x.abs() < 3.0 {
            sinc(x) * sinc(x / 3.0)
        } else {
            0.0
        }
    };
    (0..n_out)
        .map(|o| {
            let c = if n_out > 1 {
                o as f64 * (n_in - 1) as f64 / (n_out - 1) as f64
            } else {
                0.0
            };
            let (lo, hi) = ((c - 3.0).floor() as i64, (c + 3.0).ceil() as i64);
            let mut v: Vec<(usize, f64)> = (lo..=hi)
                .map(|i| (i.clamp(0, n_in as i64 - 1) as usize, lanczos(i as f64 - c)))
                .collect();
            let sum: f64 = v.iter().map(|x| x.1).sum();
            v.iter_mut().for_each(|x| x.1 /= sum);
            v.into_iter().map(|(i, w)| (i, w as f32)).collect()
        })
        .collect()
}

/// The original resizes vertically first and rounds to whole grey levels before the horizontal pass
/// (measured: this reproduces its 2x shrink exactly).
fn resize_original(img: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let wx = axis_weights(iw, w);
    let wy = axis_weights(ih, h);
    // Vertical pass (source width, new height), then the horizontal pass.
    let mut tmp = vec![0u8; iw * h * 4];
    for (oy, weights) in wy.iter().enumerate() {
        for x in 0..iw {
            let rgba = weighted_pixel(img.as_raw(), weights, x, iw);
            let offset = (oy * iw + x) * 4;
            tmp[offset..offset + 4].copy_from_slice(&rgba);
        }
    }
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for (ox, weights) in wx.iter().enumerate() {
            let rgba = weighted_pixel(&tmp, weights, y * iw, 1);
            let offset = (y * w + ox) * 4;
            out[offset..offset + 4].copy_from_slice(&rgba);
        }
    }
    RgbaImage::from_raw(w as u32, h as u32, out).unwrap()
}

fn weighted_pixel(source: &[u8], weights: &[(usize, f32)], start: usize, stride: usize) -> [u8; 4] {
    let mut rgba = [0f32; 4];
    for &(i, weight) in weights {
        let offset = (start + i * stride) * 4;
        for (total, &sample) in rgba.iter_mut().zip(&source[offset..offset + 4]) {
            *total += f32::from(sample) * weight;
        }
    }
    rgba.map(|value| value.round().clamp(0.0, 255.0) as u8)
}

/// Most memory (bytes) one resize may need for the new picture plus its working buffer. **Estimated** limit.
pub const MAX_WORKING_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Checks a resize of an `sw` x `sh` picture to `w` x `h` before anything is allocated: the new picture, and the buffer
/// the filter works through (our Lanczos keeps 4 bytes per pixel of the old width and the new height, the other filters
/// 16 bytes).
pub fn check_resize(sw: u32, sh: u32, w: u32, h: u32, filter: FilterType) -> Result<(), String> {
    let _ = sh;
    check_output_size(w as u64, h as u64)?;
    let per_px = if filter == FilterType::Lanczos3 {
        4
    } else {
        16
    };
    let bytes = w as u64 * h as u64 * 4 + sw as u64 * h as u64 * per_px;
    if bytes > MAX_WORKING_BYTES {
        return Err(format!(
            "This resize would need about {} MB of memory, more than the {} MB the program allows for it.",
            bytes / (1024 * 1024),
            MAX_WORKING_BYTES / (1024 * 1024)
        ));
    }
    Ok(())
}
