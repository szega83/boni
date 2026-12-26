//! Oil paint, pixelization, bevels and blinds.

use image::{Rgba, RgbaImage};

// ------------------------------------------------------------------ effect 6: Oil Paint

/// Effects > Oil Paint (filter no. 6, FUN_18002bd00 / FUN_18002b4d0): every pixel gets the average colour of the
/// most common brightness class in the (2r+1)^2 square around it; r = amount / 50 (1 - 5), the number of classes is
/// the amount (10 - 255).
pub fn oil_paint(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    let amount = amount.clamp(0, 255);
    let r = (amount / 50).clamp(1, 5);
    let levels = amount.clamp(10, 255);
    let k = levels as f64 * (1.0 / 255.0);
    // the class of every pixel, computed once
    let raw = img.as_raw();
    let class: Vec<u8> = img
        .pixels()
        .map(|p| {
            let lum = ((p[1] as f64 * 0.59 + p[0] as f64 * 0.3 + p[2] as f64 * 0.11) as i64 & 0xff)
                as f64;
            ((lum * k) as i64 & 0xff) as u8
        })
        .collect();
    // One worker keeps the class tables between its pixels and puts back only the entries it touched (at most
    // (2r+1)^2 of the 256), instead of clearing 4 KB and scanning all classes for every pixel. The winner is the class
    // with the most pixels, the lowest class number among equals: the same as scanning the classes in order.
    struct Tables {
        count: [u32; 256],
        sum: [[u32; 3]; 256],
        touched: Vec<u8>,
    }
    super::par::pixels_init(
        &mut out,
        || Tables {
            count: [0; 256],
            sum: [[0; 3]; 256],
            touched: Vec::with_capacity(128),
        },
        |t, x, y, out_pixel| {
            let (x, y) = (x as i32, y as i32);
            for yy in (y - r).max(0)..=(y + r).min(h - 1) {
                for xx in (x - r).max(0)..=(x + r).min(w - 1) {
                    let i = (yy * w + xx) as usize;
                    let c = class[i] as usize;
                    let p = &raw[i * 4..i * 4 + 3];
                    if t.count[c] == 0 {
                        t.touched.push(c as u8);
                    }
                    t.count[c] += 1;
                    for ch in 0..3 {
                        t.sum[c][ch] += p[ch] as u32;
                    }
                }
            }
            let (mut best, mut best_n) = (0usize, 0u32);
            for &c in &t.touched {
                let c = c as usize;
                let n = t.count[c];
                if n > best_n || (n == best_n && c < best) {
                    best = c;
                    best_n = n;
                }
            }
            if best_n > 0 {
                let sum = t.sum[best];
                *out_pixel = Rgba([
                    (sum[0] / best_n) as u8,
                    (sum[1] / best_n) as u8,
                    (sum[2] / best_n) as u8,
                    out_pixel[3],
                ]);
            }
            for &c in &t.touched {
                t.count[c as usize] = 0;
                t.sum[c as usize] = [0; 3];
            }
            t.touched.clear();
        },
    );
    out
}

// ------------------------------------------------------------------ effect 10: Pixelize

/// Effects > Pixelize (filter no. 10, FUN_18002bea0): the picture is cut into squares of `size` pixels (2 - 50);
/// each square gets the colour of its centre pixel. In the last column / row of squares the centre is taken from
/// the width / height that is left minus one, as the original does.
pub fn pixelize(img: &RgbaImage, size: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    let n = if size < 1 { 2 } else { size.min(50) };
    let mut by = 0;
    while by < h {
        let ch = if by > h - 1 - n { h - 1 - by } else { n };
        let mut bx = 0;
        while bx < w {
            let cw = if bx > w - 1 - n { w - 1 - bx } else { n };
            let c = *img.get_pixel((bx + cw / 2) as u32, (by + ch / 2) as u32);
            for y in by..(by + n).min(h) {
                for x in bx..(bx + n).min(w) {
                    out.put_pixel(x as u32, y as u32, c);
                }
            }
            bx += n;
        }
        by += n;
    }
    out
}

// ------------------------------------------------------------------ effect 19: 3D Button

/// Blends the grey value `c` (0 or 255) over a pixel with opacity `a` / 255, the way the plug-in does.
fn blend_edge(p: &mut Rgba<u8>, c: u32, a: u32) {
    for ch in 0..3 {
        p[ch] = ((c * a + (255 - a) * p[ch] as u32) >> 8) as u8;
    }
}

/// Effects > 3D Button (filter no. 19, FUN_180027320): a bevelled frame `width` pixels wide (1 - 99; none when it is
/// more than half the picture's width) over the edges. Left strip: white at 25 % (65/255), top strip: white at 47 %
/// (120/255), right strip: black at 25 %, bottom strip: black at 47 %; the strips meet along the diagonals of the
/// corners. (The original works on the picture bottom-up; this is the same picture as seen on screen.)
pub fn button_3d(img: &RgbaImage, width: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    let n = if w / 2 < width { 0 } else { width };
    for y_top in 0..h {
        let y = h - 1 - y_top; // row number counted from the bottom, as in the original
        for x in 0..w {
            let hit = if x < n && y < h - x && x <= y {
                Some((255, 0x41))
            } else if y < n && x <= w - y && y <= x {
                Some((0, 0x78))
            } else if w - n <= x && w - x <= y && y < h - w + x {
                Some((0, 0x41))
            } else if h - n <= y {
                Some((255, 0x78))
            } else {
                None
            };
            if let Some((c, a)) = hit {
                let mut p = *out.get_pixel(x as u32, y_top as u32);
                blend_edge(&mut p, c, a);
                out.put_pixel(x as u32, y_top as u32, p);
            }
        }
    }
    out
}

/// Effects > Blinds - Horizontal / Vertical (filters no. 46 and 47, FUN_180027d00 cases 0x2e/0x2f): the picture is cut
/// into `strips` strips; inside each strip the brightness rises from black to 242/256 across the strip's length.
pub fn blinds(img: &RgbaImage, vertical: bool, strips: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let n = strips.clamp(1, 255);
    let len = ((if vertical { w } else { h }) / n).max(2);
    let step = f64::from_bits(0x406E_4800_0000_0001) / (len as f64 - 1.0);
    let mut out = img.clone();
    for (x, y, p) in out.enumerate_pixels_mut() {
        let yd = h - 1 - y as i32; // the original counts rows from the bottom
        let pos = if vertical { x as i32 % len } else { yd % len };
        let t = (pos as f64 * step).clamp(0.0, 255.0);
        let a = ((t + 0.5) as i32 & 0xff) as u32;
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a) >> 8) as u8;
        }
    }
    out
}
