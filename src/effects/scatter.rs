//! Pixel scatter and rain-drop displacement effects.

use image::RgbaImage;

// ------------------------------------------------------------------ effect 9: Explosion

/// Effects > Explosion (filter no. 9, FUN_1800296f0): every pixel swaps places with a random pixel at most `amount`
/// pixels away (the amount is at least 2 and at most a quarter of the picture size). The original picks the
/// pixels with the C library's random numbers seeded by the clock, so no two runs are alike; ours uses a fixed
/// series, so the preview stays steady while you move the slider.
pub fn explosion(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    let ax = amount.clamp(1, 99).max(2).min(w / 4);
    let ay = amount.clamp(1, 99).max(2).min(h / 4);
    if ax < 1 || ay < 1 {
        return out;
    }
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut rnd = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 33) as i32
    };
    for y in 0..h {
        for x in 0..w {
            let (lo_x, hi_x) = ((x - ax).max(0), (x + ax).min(w - 1));
            let (lo_y, hi_y) = ((y - ay).max(0), (y + ay).min(h - 1));
            let rx = rnd().abs() % (hi_x - lo_x + 1) + lo_x;
            let ry = rnd().abs() % (hi_y - lo_y + 1) + lo_y;
            let a = *out.get_pixel(x as u32, y as u32);
            let b = *out.get_pixel(rx as u32, ry as u32);
            out.put_pixel(x as u32, y as u32, b);
            out.put_pixel(rx as u32, ry as u32, a);
        }
    }
    out
}

// ------------------------------------------------------------------ effect 17: Rain Drop

/// Effects > Rain Drop (filter no. 17, FUN_18002ca10). ESTIMATED: the original scatters 51 round drops of random
/// size (5 - 40 pixels across) over the picture, each one a little magnifying lens with a light and a dark rim,
/// and uses the clock's random numbers. Ours does the same with the same numbers but its own lens and rim
/// formulas, and a fixed series of random numbers (the original differs on every run).
pub fn rain_drop(img: &RgbaImage) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    if w < 8 || h < 8 {
        return out;
    }
    let mut state: u64 = 0xD1B5_4A32_D192_ED03;
    let mut rnd = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        ((state >> 33) as f64) / ((1u64 << 31) as f64)
    };
    let strength = 40.0 * 0.01; // the original's 40 * 0.01
    let mut taken = vec![false; (w * h) as usize];
    for _ in 0..=50 {
        // 50 + 1 attempts at a free spot
        let diameter = (rnd() * 35.0 + 5.5) as i32;
        let r = diameter / 2;
        if r < 2 {
            continue;
        }
        let mut found = None;
        for _ in 0..200 {
            let cx = (rnd() * (w - 1) as f64) as i32;
            let cy = (rnd() * (h - 1) as f64) as i32;
            let mut free = !taken[(cy * w + cx) as usize];
            'scan: for yy in (cy - r).max(0)..=(cy + r).min(h - 1) {
                for xx in (cx - r).max(0)..=(cx + r).min(w - 1) {
                    if taken[(yy * w + xx) as usize] {
                        free = false;
                        break 'scan;
                    }
                }
            }
            if free {
                found = Some((cx, cy));
                break;
            }
        }
        let Some((cx, cy)) = found else { continue };
        let rf = r as f64;
        let lens = (1.0 + rf * strength).ln();
        for dy in -r..=r {
            for dx in -r..=r {
                let d = ((dx * dx + dy * dy) as f64).sqrt();
                if d > rf {
                    continue;
                }
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                taken[(y * w + x) as usize] = true;
                // the lens: a pixel at distance d shows the picture at (e^(d ln(1 + r k) / r) - 1) / k
                let src_d = if d == 0.0 {
                    0.0
                } else {
                    ((d * lens / rf).exp() - 1.0) / strength
                };
                let (sx, sy) = if d == 0.0 {
                    (cx, cy)
                } else {
                    (
                        cx + (dx as f64 / d * src_d).round() as i32,
                        cy + (dy as f64 / d * src_d).round() as i32,
                    )
                };
                let (sx, sy) = (sx.clamp(0, w - 1), sy.clamp(0, h - 1));
                let mut p = *img.get_pixel(sx as u32, sy as u32);
                // light rim at the upper left, dark rim at the lower right
                let t = d / rf;
                let side = (dx + dy) as f64 / (2.0 * rf).max(1.0); // -1 (upper left) .. 1 (lower right)
                let shade = if t > 0.75 {
                    -side * 60.0 * ((t - 0.75) / 0.25)
                } else {
                    -side * 12.0
                };
                for c in 0..3 {
                    p[c] = (p[c] as f64 + shade).clamp(0.0, 255.0) as u8;
                }
                out.put_pixel(x as u32, y as u32, p);
            }
        }
    }
    out
}
