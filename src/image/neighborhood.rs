//! Blur and sharpening over the eight surrounding pixels.

use image::RgbaImage;

/// Effects > Blur, as the original's Effects plug-in does it (Effects.dll, filter no. 1, FUN_180026130):
/// every pixel except the 1-pixel border becomes  trunc(avg8 * f + c * (1 - f))  per colour channel, where avg8 is the
/// mean of its 8 neighbours, c the pixel itself and f = amount / 100 (amount 1 - 99, default 33). Alpha is kept.
pub fn blur(img: &RgbaImage, amount: i32) -> RgbaImage {
    let f = amount.clamp(1, 99) as f64 * 0.01;
    filter_neighbors(img, |center, sum| {
        let v = sum as f64 * 0.125 * f + center as f64 * (1.0 - f);
        v as i64 as u8
    })
}

/// Measured from the original (Wine, /sharpen=N): for every pixel except the 1-pixel border,
/// out = in + floor((8*in - sum of the 8 neighbours) * N / 200).
/// Matches the original exactly for N = 20 and 50; at N = 100 the original is 1 lower on a few bright pixels. Alpha is kept.
pub fn sharpen(img: &RgbaImage, strength: i32) -> RgbaImage {
    filter_neighbors(img, |center, sum| {
        let delta = ((8 * center - sum) * strength).div_euclid(200);
        (center + delta).clamp(0, 255) as u8
    })
}

fn filter_neighbors(img: &RgbaImage, filter: impl Fn(i32, i32) -> u8) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    if w < 3 || h < 3 {
        return out;
    }
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let px = out.get_pixel_mut(x as u32, y as u32);
            let sum = neighbor_sum(img, x, y);
            for (channel, sum) in sum.into_iter().enumerate() {
                px[channel] = filter(i32::from(px[channel]), sum);
            }
        }
    }
    out
}

fn neighbor_sum(img: &RgbaImage, x: i32, y: i32) -> [i32; 3] {
    const OFFSETS: [(i32, i32); 8] = [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ];
    let mut sum = [0; 3];
    for (dx, dy) in OFFSETS {
        let sample = img.get_pixel((x + dx) as u32, (y + dy) as u32);
        for (total, value) in sum.iter_mut().zip(sample.0) {
            *total += i32::from(value);
        }
    }
    sum
}
