//! Effects that highlight differences between neighboring pixels.

use image::{Rgba, RgbaImage};

// ------------------------------------------------------------------ effect 5: Emboss

/// The next column and the next row of the original, which counts rows from the bottom: on screen the neighbour to the
/// right and the one above; at the last column / the top row the pixel itself (FUN_18002aca0).
fn next_pos(x: u32, y: u32, w: u32) -> (u32, u32) {
    (
        if x + 1 < w { x + 1 } else { x },
        if y > 0 { y - 1 } else { y },
    )
}

/// Effects > Emboss (filter no. 5, FUN_180029420): each colour value becomes 128 + (value - the value of the pixel
/// above right) * (-amount / 100), the three results are averaged into one grey.
pub fn emboss(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width(), img.height());
    let mut out = img.clone();
    let f = amount.clamp(-255, 255) as f64 * 0.01 * -1.0;
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = next_pos(x, y, w);
            let (a, b) = (img.get_pixel(x, y), img.get_pixel(nx, ny));
            let mut sum = 0i32;
            for c in 0..3 {
                let v = ((a[c] as i32 - b[c] as i32) as f64 * f + 128.0) as i64 as i32;
                sum += v.abs();
            }
            let g = (sum / 3).clamp(0, 255) as u8;
            out.put_pixel(x, y, Rgba([g, g, g, a[3]]));
        }
    }
    out
}

// ------------------------------------------------------------------ effect 7: Edge Detection (Neon edge)

/// Effects > Edge Detection (Neon edge) (filter no. 7, FUN_18002bb40): per colour value
/// sqrt(((v - right)^2 + (v - below)^2) << amount), clamped to 255; amount 0 - 5.
pub fn neon_edge(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width(), img.height());
    let mut out = img.clone();
    let shift = amount.clamp(0, 5) as u32;
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = next_pos(x, y, w);
            let cur = img.get_pixel(x, y);
            let right = img.get_pixel(nx, y);
            let below = img.get_pixel(x, ny);
            let mut px = *cur;
            for c in 0..3 {
                let dr = cur[c] as i32 - right[c] as i32;
                let dd = cur[c] as i32 - below[c] as i32;
                let v = (((dd * dd + dr * dr) << shift) as f64).sqrt() as i32;
                px[c] = v.clamp(0, 255) as u8;
            }
            out.put_pixel(x, y, px);
        }
    }
    out
}

// ------------------------------------------------------------------ effects 29 - 31: Rock, Relief, Find Edges

/// Effects > Rock (filter no. 29, FUN_18002da90): value + (value - the value of the pixel above right) * amount
/// (0 - 6), clamped; the last column and the top row stay as they are.
pub fn rock(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width(), img.height());
    let mut out = img.clone();
    let a = amount.max(0);
    for y in 1..h {
        for x in 0..w.saturating_sub(1) {
            let (c, n) = (img.get_pixel(x, y), img.get_pixel(x + 1, y - 1));
            let mut p = *c;
            for ch in 0..3 {
                p[ch] = ((c[ch] as i32 - n[ch] as i32) * a + c[ch] as i32).clamp(0, 255) as u8;
            }
            out.put_pixel(x, y, p);
        }
    }
    out
}

/// Effects > Relief (filter no. 30, FUN_18002d900): value - (value of the pixel two to the right and two above) + 128,
/// clamped; near the edges the neighbour is the nearest pixel of the picture.
pub fn relief(img: &RgbaImage) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = ((x + 2).min(w - 1), (y - 2).max(0));
            let (c, n) = (
                img.get_pixel(x as u32, y as u32),
                img.get_pixel(nx as u32, ny as u32),
            );
            let mut p = *c;
            for ch in 0..3 {
                p[ch] = (c[ch] as i32 - n[ch] as i32 + 128).clamp(0, 255) as u8;
            }
            out.put_pixel(x as u32, y as u32, p);
        }
    }
    out
}

/// Effects > Find Edges (Inverted Neon edge) (filter no. 31, FUN_180029a20): the Neon edge result turned into its negative
/// (255 - value); amount 0 - 5, start value 1.
pub fn find_edges(img: &RgbaImage, amount: i32) -> RgbaImage {
    let mut out = neon_edge(img, amount);
    for p in out.pixels_mut() {
        for c in 0..3 {
            p[c] = 255 - p[c];
        }
    }
    out
}
