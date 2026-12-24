//! Shapes laid over a picture: rounded corners, ovals, stars and so on, with a drop shadow.

use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ShapeKind {
    None,
    Rounded(u32),
    Ellipse,
    Hexagon,
    Star,
    Heart,
}

pub(crate) fn in_poly(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Is the point (u, v), both in -1..1 over the picture, inside the shape?
pub(crate) fn shape_inside(kind: ShapeKind, w: f32, h: f32, u: f32, v: f32) -> bool {
    match kind {
        ShapeKind::None => true,
        ShapeKind::Ellipse => u * u + v * v <= 1.0,
        ShapeKind::Rounded(r) => {
            // corner radius in pixels, at most half of the shorter side
            let r = (r as f32).min(w.min(h) / 2.0);
            let (px, py) = ((u.abs()) * w / 2.0, (v.abs()) * h / 2.0);
            let (qx, qy) = (px - (w / 2.0 - r), py - (h / 2.0 - r));
            if qx > 0.0 && qy > 0.0 {
                qx * qx + qy * qy <= r * r
            } else {
                true
            }
        }
        ShapeKind::Hexagon => in_poly(
            &[
                (1.0, 0.0),
                (0.5, 1.0),
                (-0.5, 1.0),
                (-1.0, 0.0),
                (-0.5, -1.0),
                (0.5, -1.0),
            ],
            u,
            v,
        ),
        ShapeKind::Star => {
            let mut pts = vec![];
            for i in 0..10 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 1.0 } else { 0.382 };
                // stretch to the box height a little: the star's lowest points sit at 0.81
                pts.push((r * a.cos(), r * a.sin() * 1.0));
            }
            in_poly(&pts, u * 1.05, v * 1.05 - 0.0)
        }
        ShapeKind::Heart => {
            let (x, y) = (u * 1.2, -v * 1.15 + 0.13);
            let a = x * x + y * y - 1.0;
            a * a * a - x * x * y * y * y <= 0.0
        }
    }
}

/// Cut the picture to a shape: outside becomes `bg` (None = transparent). Edges are smoothed by 3 x 3 sampling.
pub fn apply_shape(img: &RgbaImage, kind: ShapeKind, bg: Option<Rgba<u8>>) -> RgbaImage {
    if kind == ShapeKind::None {
        return img.clone();
    }
    let (w, h) = (img.width() as f32, img.height() as f32);
    let mut out = img.clone();
    for (x, y, p) in out.enumerate_pixels_mut() {
        let a = coverage(kind, (w, h), (x, y));
        match bg {
            Some(b) => {
                for c in 0..3 {
                    p[c] = (p[c] as f32 * a + b[c] as f32 * (1.0 - a)).round() as u8;
                }
                p[3] = 255;
            }
            None => p[3] = (p[3] as f32 * a).round() as u8,
        }
    }
    out
}

fn coverage(kind: ShapeKind, (w, h): (f32, f32), (x, y): (u32, u32)) -> f32 {
    let normalized = |pixel: u32, sample: u32, size: f32| {
        ((pixel as f32 + (sample as f32 + 0.5) / 3.0) / size) * 2.0 - 1.0
    };
    let mut cover = 0;
    for sy in 0..3 {
        let v = normalized(y, sy, h);
        for sx in 0..3 {
            let u = normalized(x, sx, w);
            cover += u32::from(shape_inside(kind, w, h, u, v));
        }
    }
    cover as f32 / 9.0
}

fn box_blur_alpha(a: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    for _ in 0..3 {
        let mut tmp = vec![0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let (x0, x1) = (x.saturating_sub(r), (x + r).min(w - 1));
                let s: f32 = (x0..=x1).map(|i| a[y * w + i]).sum();
                tmp[y * w + x] = s / (2 * r + 1) as f32;
            }
        }
        for y in 0..h {
            for x in 0..w {
                let (y0, y1) = (y.saturating_sub(r), (y + r).min(h - 1));
                let s: f32 = (y0..=y1).map(|i| tmp[i * w + x]).sum();
                a[y * w + x] = s / (2 * r + 1) as f32;
            }
        }
    }
}

pub struct ShadowStyle {
    pub offset: (i32, i32),
    pub blur: u32,
    pub color: [u8; 3],
    pub opacity: f32,
}

/// Soft drop shadow behind the picture (its alpha shape casts the shadow). The canvas grows to hold shadow and
/// picture; the extra area is `bg` (None = transparent).
pub fn drop_shadow(img: &RgbaImage, style: ShadowStyle, bg: Option<Rgba<u8>>) -> RgbaImage {
    let (dx, dy) = style.offset;
    let pad = style.blur as i32 * 2;
    let (w, h) = (img.width() as i32, img.height() as i32);
    let left = (pad - dx).max(0);
    let top = (pad - dy).max(0);
    let right = (pad + dx).max(0);
    let bottom = (pad + dy).max(0);
    let size = ((w + left + right) as usize, (h + top + bottom) as usize);
    let mut shadow = shadow_mask(img, size, (left + dx, top + dy));
    box_blur_alpha(&mut shadow, size.0, size.1, style.blur as usize);

    let base = bg.unwrap_or(Rgba([0, 0, 0, 0]));
    let mut out = RgbaImage::from_pixel(size.0 as u32, size.1 as u32, base);
    for (pixel, coverage) in out.pixels_mut().zip(shadow) {
        let alpha = (coverage * style.opacity).clamp(0.0, 1.0);
        if alpha > 0.0 {
            blend_shadow(pixel, style.color, alpha);
        }
    }
    for (x, y, p) in img.enumerate_pixels() {
        let pixel = out.get_pixel_mut(x + left as u32, y + top as u32);
        if p[3] == 255 {
            *pixel = *p;
        } else {
            over(pixel, [p[0], p[1], p[2]], f32::from(p[3]) / 255.0);
        }
    }
    out
}

fn shadow_mask(img: &RgbaImage, (width, height): (usize, usize), (dx, dy): (i32, i32)) -> Vec<f32> {
    let mut shadow = vec![0f32; width * height];
    for (x, y, p) in img.enumerate_pixels() {
        let (sx, sy) = (x as i32 + dx, y as i32 + dy);
        if !(0..width).contains(&(sx as usize)) {
            continue;
        }
        if !(0..height).contains(&(sy as usize)) {
            continue;
        }
        shadow[sy as usize * width + sx as usize] = f32::from(p[3]) / 255.0;
    }
    shadow
}

fn blend_shadow(pixel: &mut Rgba<u8>, color: [u8; 3], alpha: f32) {
    if pixel[3] == 0 {
        *pixel = Rgba([color[0], color[1], color[2], (alpha * 255.0).round() as u8]);
        return;
    }
    for (sample, color) in pixel.0.iter_mut().zip(color) {
        *sample = (f32::from(*sample) * (1.0 - alpha) + f32::from(color) * alpha).round() as u8;
    }
}
