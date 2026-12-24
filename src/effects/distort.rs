//! The distorting effects: Explosion, Rain drop, Fragment, Twirl and Swirl, the shifts, Radial and Zoom blur, Fish eye,
//! Circular waves, Polar coordinates, Cylinder.

use super::*;

// ------------------------------------------------------------------ effect 21: Fragment

/// Effects > Fragment (filter no. 21, FUN_18002a350): the mean (sum / 4, truncated) of four copies of the picture
/// moved by `distance` pixels (1 - 50) up, down, left and right; at the edges the border row / column is repeated.
pub fn fragment(img: &RgbaImage, distance: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let d = distance.clamp(1, 50);
    let mut out = img.clone();
    for y in 0..h {
        for x in 0..w {
            let ps = [
                img.get_pixel(x as u32, (y + d).min(h - 1) as u32),
                img.get_pixel(x as u32, (y - d).max(0) as u32),
                img.get_pixel((x + d).min(w - 1) as u32, y as u32),
                img.get_pixel((x - d).max(0) as u32, y as u32),
            ];
            let mut px = *img.get_pixel(x as u32, y as u32);
            for c in 0..4 {
                px[c] = ((ps[0][c] as u32 + ps[1][c] as u32 + ps[2][c] as u32 + ps[3][c] as u32)
                    >> 2) as u8;
            }
            out.put_pixel(x as u32, y as u32, px);
        }
    }
    out
}

// ------------------------------------------------------------------ effects 22, 23: Twirl and Swirl

/// Effects > Twirl (filter no. 22, FUN_18002e8c0): every pixel takes the colour of the point that is turned around the
/// centre of the picture by  amount * pi/8 * (1 - 2 * ... )  more precisely by  (1 - t) * s - t * s  with
/// s = amount * pi / 8 and t = distance from the centre / length of the diagonal; amount -100 - 100. (Rows are counted
/// from the bottom, as in the original.)
pub fn twirl(img: &RgbaImage, amount: i32) -> RgbaImage {
    let a = amount.clamp(-100, 100) as f64;
    let (s1, s2) = (
        -a * std::f64::consts::PI * 0.125,
        a * std::f64::consts::PI * 0.125,
    );
    let inverse_diagonal = 1.0 / diagonal(img);
    remap_radius(img, |dx, dy, radius| {
        let t = inverse_diagonal * radius;
        if t > 1.0 {
            return None;
        }
        let angle = dy.atan2(dx) + ((1.0 - t) * s2 + t * s1);
        Some((angle.cos() * radius, angle.sin() * radius))
    })
}

/// Effects > Swirl (filter no. 23, FUN_18002e600): inside a circle of half the diagonal, every pixel takes the colour of
/// the point at the same distance from the centre but at the angle turned by  distance / amount  radians
/// (amount -255 - 255); the original measures the angle from the pixel towards the centre, which also mirrors the
/// picture left to right, and so do we. (Rows are counted from the bottom, as in the original.)
pub fn swirl(img: &RgbaImage, amount: i32) -> RgbaImage {
    let a = amount.clamp(-255, 255);
    if a == 0 {
        return img.clone();
    }
    let limit = diagonal(img) * 0.5;
    remap_radius(img, |dx, dy, radius| {
        if radius >= limit {
            return None;
        }
        // Normalize the reversed integer offsets to positive zero on each centre axis.
        let dx = 0.0 - dx;
        let dy = 0.0 - dy;
        let angle = dy.atan2(dx) + radius / a as f64;
        Some((angle.cos() * radius, -(angle.sin() * radius)))
    })
}

fn diagonal(img: &RgbaImage) -> f64 {
    let (w, h) = (img.width() as i32 as f64, img.height() as i32 as f64);
    (w * w + h * h).sqrt()
}

fn remap_radius(
    img: &RgbaImage,
    offset: impl Fn(f64, f64, f64) -> Option<(f64, f64)>,
) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let (cx, cy) = (w / 2, h / 2);
    let mut out = img.clone();
    for x in 0..w {
        for yd in 0..h {
            let (dx, dy) = ((x - cx) as f64, (yd - cy) as f64);
            let radius = (dx * dx + dy * dy).sqrt();
            let Some((sx, sy)) = offset(dx, dy, radius) else {
                continue;
            };
            let sx = ((sx + cx as f64) as i32).clamp(0, w - 1);
            let sy = ((sy + cy as f64) as i32).clamp(0, h - 1);
            out.put_pixel(
                x as u32,
                (h - 1 - yd) as u32,
                *img.get_pixel(sx as u32, (h - 1 - sy) as u32),
            );
        }
    }
    out
}

// ------------------------------------------------------------------ effects 24, 25: Horizontal / Vertical Shift

/// A steady stand-in for the C library's `rand()` (the original seeds it with the clock).
pub(crate) fn make_rand(seed: u64) -> impl FnMut() -> i32 {
    let mut state = seed;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 33) as i32
    }
}

/// Effects > Horizontal Shift (filter no. 24, FUN_18002aac0): every row is moved sideways by a random distance
/// between -amount/2 and +amount/2 (amount 1 - 99, at most the width); the gap is filled with the row's edge pixel.
/// The original uses the clock's random numbers; ours a fixed series (ESTIMATED).
pub fn horizontal_shift(img: &RgbaImage, amount: i32) -> RgbaImage {
    shift_strips(img, amount, ShiftAxis::Horizontal)
}

/// Effects > Vertical Shift (filter no. 25, FUN_18002f6c0): the same for columns. Random series estimated as above.
pub fn vertical_shift(img: &RgbaImage, amount: i32) -> RgbaImage {
    shift_strips(img, amount, ShiftAxis::Vertical)
}

#[derive(Clone, Copy)]
enum ShiftAxis {
    Horizontal,
    Vertical,
}

impl ShiftAxis {
    fn orient<T>(self, along: T, across: T) -> (T, T) {
        match self {
            Self::Horizontal => (along, across),
            Self::Vertical => (across, along),
        }
    }
}

fn shift_strips(img: &RgbaImage, amount: i32, axis: ShiftAxis) -> RgbaImage {
    let (length, count) = axis.orient(img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    if length <= 0 {
        return out;
    }
    let max_shift = amount.clamp(1, 99).min(length);
    let seed = match axis {
        ShiftAxis::Horizontal => 0x2545_F491_4F6C_DD1D,
        ShiftAxis::Vertical => 0x9E37_79B9_7F4A_7C15,
    };
    let mut rnd = make_rand(seed);
    for strip in 0..count {
        let shift = rnd() % (max_shift + 1) - (max_shift + 1) / 2;
        for pos in 0..length {
            let from = (pos - shift).clamp(0, length - 1);
            let (sx, sy) = axis.orient(from as u32, strip as u32);
            let (x, y) = axis.orient(pos as u32, strip as u32);
            out.put_pixel(x, y, *img.get_pixel(sx, sy));
        }
    }
    out
}

// ------------------------------------------------------------------ effect 32: Fish Eye

/// Effects > Fish Eye (filter no. 32, FUN_180029bf0): inside the circle of the smaller half-side around the centre a
/// pixel at distance r takes the colour of the point at distance r'. For amount k = amount * 0.001 > 0:
/// r' = (e^(r * ln(1 + k R) / R) - 1) / k; for k < 0: r' = ln(1 + |k| r) * R / ln(1 + |k| R) (R = the radius);
/// same angle. Outside the circle nothing changes. -255 - 255, start 20. Rows are counted from the bottom.
pub fn fish_eye(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    if amount == 0 {
        return out;
    }
    let k = amount.clamp(-255, 255) as f64 * 0.001;
    let rad = (w.min(h) / 2) as f64;
    let l = (k.abs() * rad + 1.0).ln();
    let (cx, cy) = (w / 2, h / 2);
    for yd in -cy..(h - cy) {
        for dx in -cx..(w - cx) {
            let r = ((dx * dx + yd * yd) as f64).sqrt();
            if r > rad {
                continue;
            }
            let th = (yd as f64).atan2(dx as f64);
            let rp = if k > 0.0 {
                (((r * l / rad).exp()) - 1.0) / k
            } else {
                (k * -1.0 * r + 1.0).ln() * (rad / l)
            };
            let sx = (((th.cos() * rp) as i32) + cx).clamp(0, w - 1);
            let sy = (((th.sin() * rp) as i32) + cy).clamp(0, h - 1);
            let (x, y_dib) = (dx + cx, yd + cy);
            out.put_pixel(
                x as u32,
                (h - 1 - y_dib) as u32,
                *img.get_pixel(sx as u32, (h - 1 - sy) as u32),
            );
        }
    }
    out
}

// ------------------------------------------------------------------ effect 36: Circular Waves

/// Effects > Circular Waves (filter no. 36, FUN_180027040): every pixel takes the colour of the point shifted by
/// (amount * sin(a), amount * cos(a)) with a = amount * distance from the centre * 0.01745 (amount 0 - 20,
/// start 5): concentric ripples. Rows are counted from the bottom, as in the original.
pub fn circular_waves(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    let a = amount.max(0);
    let k = f64::from_bits(0x3F91_DF24_171E_A105);
    let (w2, h2) = (w / 2, h / 2);
    for x in 0..w {
        for yd in 0..h {
            let dx = (w2 - x) as f64;
            let dy = (h2 - yd) as f64;
            let r = (dx * dx + dy * dy).sqrt();
            let ang = a as f64 * r * k;
            let sx = ((ang.sin() * a as f64 + x as f64) as i32).clamp(0, w - 1);
            let sy = ((ang.cos() * a as f64 + yd as f64) as i32).clamp(0, h - 1);
            out.put_pixel(
                x as u32,
                (h - 1 - yd) as u32,
                *img.get_pixel(sx as u32, (h - 1 - sy) as u32),
            );
        }
    }
    out
}

// ------------------------------------------------------------------ effect 37: Polar coordinates

/// Effects > Polar coordinates (filter no. 37, FUN_18002c100). ESTIMATED: the original (with an elliptical radius
/// function and a gap-filling pass) was only partly decoded. Ours: the picture is wrapped into polar form: the column
/// of a source pixel follows the angle around the centre (a full turn = the picture's width, 1 / 2 pi = 0.159155 as in
/// the original), the row the distance from the centre (centre = bottom row, the edge of the circle = top row).
pub fn polar_coordinates(img: &RgbaImage) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let rmax = (w.min(h) as f64) / 2.0;
    let inv_turn = 0.159_154_943_091_895_35; // 1 / (2 pi)
    for y in 0..h {
        for x in 0..w {
            let dx = x as f64 - cx;
            let dy = y as f64 - cy;
            let r = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx);
            let sx = ((w as f64 * ang * inv_turn + cx) as i32).clamp(0, w - 1);
            let sy = (((h as f64 - r * h as f64 / rmax) - 1.0) as i32).clamp(0, h - 1);
            out.put_pixel(x as u32, y as u32, *img.get_pixel(sx as u32, sy as u32));
        }
    }
    out
}

// ------------------------------------------------------------------ effect 38: Cylindrical effect

/// Effects > Cylindrical effect (filter no. 38, FUN_1800275f0): like Fish Eye, but only sideways: a pixel at the
/// horizontal distance d from the centre line (at most the smaller half-side R) takes its colour from the same row at
/// the distance d' (formulas of Fish Eye with k = amount * 0.001, amount -30 - 30, start 10).
pub fn cylindrical(img: &RgbaImage, amount: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut out = img.clone();
    if amount == 0 {
        return out;
    }
    let k = amount.clamp(-30, 30) as f64 * 0.001;
    let rad = (w.min(h) / 2) as f64;
    let l = (k.abs() * rad + 1.0).ln();
    let cx = w / 2;
    for y in 0..h {
        for dx in -cx..(w - cx) {
            let d = (dx as f64).abs();
            if d > rad {
                continue;
            }
            let dp = if k > 0.0 {
                ((d / (rad / l)).exp() - 1.0) / k
            } else {
                (k * -1.0 * d + 1.0).ln() * (rad / l)
            };
            let sx = (if dx < 0 { -(dp as i32) } else { dp as i32 } + cx).clamp(0, w - 1);
            out.put_pixel(
                (dx + cx) as u32,
                y as u32,
                *img.get_pixel(sx as u32, y as u32),
            );
        }
    }
    out
}
