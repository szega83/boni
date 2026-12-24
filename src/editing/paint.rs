//! Drawing tools of the Paint dialog (Edit > Show Paint dialog, F12): pencil, line, rectangle,
//! ellipse, flood fill and eraser (paints with the background colour). The pixel functions are pure so they can be tested.

use image::{Rgba, RgbaImage};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Select,
    Pencil,
    Line,
    Rect,
    Ellipse,
    Fill,
    Eraser,
    Clone,
    Gradient,
    Text,
    Arrow,
    Replace,
    Straighten,
    Measure,
}

/// Which settings of the Paint bar a tool uses (the bar shows only these).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct ToolOptions {
    pub color: bool,
    pub background: bool,
    pub width: bool,
    pub filled: bool,
    pub tolerance: bool,
    pub arrow_heads: bool,
    /// A short hint how the tool is used.
    pub hint: &'static str,
}

impl Tool {
    pub fn options(self) -> ToolOptions {
        let none = ToolOptions::default();
        match self {
            Tool::Select => none,
            Tool::Pencil => ToolOptions {
                color: true,
                width: true,
                ..none
            },
            Tool::Eraser => ToolOptions {
                background: true,
                width: true,
                hint: "Paints with the background colour.",
                ..none
            },
            Tool::Clone => ToolOptions {
                width: true,
                hint: "Right-click sets the source, then drag.",
                ..none
            },
            Tool::Gradient => ToolOptions {
                color: true,
                background: true,
                hint: "Drag from the start to the end colour.",
                ..none
            },
            Tool::Text => ToolOptions {
                color: true,
                hint: "Click where the text goes.",
                ..none
            },
            Tool::Line => ToolOptions {
                color: true,
                width: true,
                ..none
            },
            Tool::Arrow => ToolOptions {
                color: true,
                width: true,
                arrow_heads: true,
                ..none
            },
            Tool::Ellipse | Tool::Rect => ToolOptions {
                color: true,
                width: true,
                filled: true,
                ..none
            },
            Tool::Fill => ToolOptions {
                color: true,
                tolerance: true,
                ..none
            },
            Tool::Replace => ToolOptions {
                color: true,
                background: true,
                width: true,
                tolerance: true,
                hint: "Replaces the background colour with the colour.",
                ..none
            },
            Tool::Straighten => ToolOptions {
                background: true,
                hint: "Drag along a line that should be horizontal.",
                ..none
            },
            Tool::Measure => ToolOptions {
                hint: "Drag to measure a distance and angle.",
                ..none
            },
        }
    }
}

pub struct PaintState {
    pub open: bool,
    pub tool: Tool,
    pub color: [u8; 3],
    /// What the eraser paints with.
    pub bg: [u8; 3],
    pub width: u32,
    pub filled: bool,
    pub tolerance: u8,
    /// Filled rectangles and ellipses are half transparent ("Transp.").
    pub transparent: bool,
    /// Arrow tool: head at the start / at the end of the line.
    pub arrow_start: bool,
    pub arrow_end: bool,
}

impl Default for PaintState {
    fn default() -> Self {
        Self {
            open: true,
            tool: Tool::Pencil,
            color: [255, 0, 0],
            bg: [255, 255, 255],
            width: 3,
            filled: false,
            tolerance: 0,
            transparent: false,
            arrow_start: false,
            arrow_end: true,
        }
    }
}

/// Opacity of the "Transp." filling (the original lets the user set it in its pen settings).
pub const TRANSP_ALPHA: u8 = 128;

fn canvas_pixel(img: &RgbaImage, x: i64, y: i64) -> Option<(u32, u32)> {
    let (w, h) = img.dimensions();
    ((0..i64::from(w)).contains(&x) && (0..i64::from(h)).contains(&y))
        .then_some((x as u32, y as u32))
}

/// Sets a pixel; a colour with an alpha below 255 is mixed with what is there.
fn put(img: &mut RgbaImage, x: i64, y: i64, c: Rgba<u8>) {
    let Some((x, y)) = canvas_pixel(img, x, y) else {
        return;
    };
    let pixel = img.get_pixel_mut(x, y);
    if c[3] == 255 {
        *pixel = c;
    } else {
        let a = c[3] as f32 / 255.0;
        for k in 0..3 {
            pixel[k] = (c[k] as f32 * a + pixel[k] as f32 * (1.0 - a)).round() as u8;
        }
    }
}

/// Calls `f(x, y)` for every pixel under a round brush of the given width dragged along `pts`.
fn brush_pixels(pts: &[(f32, f32)], width: u32, mut f: impl FnMut(i64, i64)) {
    let r = width.max(1) as f32 / 2.0;
    let mut seen = std::collections::HashSet::new();
    let mut stamp_at = |cx: f32, cy: f32, f: &mut dyn FnMut(i64, i64)| {
        for y in (cy - r).floor() as i64..=(cy + r).ceil() as i64 {
            for x in (cx - r).floor() as i64..=(cx + r).ceil() as i64 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                if dx * dx + dy * dy <= r * r + 0.25 && seen.insert((x, y)) {
                    f(x, y);
                }
            }
        }
    };
    if pts.len() == 1 {
        stamp_at(pts[0].0, pts[0].1, &mut f);
    }
    for w in pts.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            stamp_at(w[0].0 + dx * t, w[0].1 + dy * t, &mut f);
        }
    }
}

fn fill_triangle(img: &mut RgbaImage, p: [(f32, f32); 3], c: Rgba<u8>) {
    let (x0, x1) = (
        p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor() as i64,
        p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as i64,
    );
    let (y0, y1) = (
        p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor() as i64,
        p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil() as i64,
    );
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
    if area.abs() < 1e-6 {
        return;
    }
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (qx, qy) = (x as f32 + 0.5, y as f32 + 0.5);
            let w0 = ((p[1].0 - qx) * (p[2].1 - qy) - (p[2].0 - qx) * (p[1].1 - qy)) / area;
            let w1 = ((p[2].0 - qx) * (p[0].1 - qy) - (p[0].0 - qx) * (p[2].1 - qy)) / area;
            let w2 = 1.0 - w0 - w1;
            if w0 >= -0.02 && w1 >= -0.02 && w2 >= -0.02 {
                put(img, x, y, c);
            }
        }
    }
}

/// The Arrow tool: a line from `a` to `b` with an arrow head at the end(s) asked for. The head is as long as three
/// pen widths (at least 10 pixels) and 80 % as wide.
pub fn draw_arrow(
    img: &mut RgbaImage,
    a: (f32, f32),
    b: (f32, f32),
    width: u32,
    heads: (bool, bool),
    c: Rgba<u8>,
) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        draw_line(img, a, b, width, c);
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let head = ((width as f32 * 3.0).max(10.0)).min(len * 0.8);
    let half = head * 0.4;
    // the shaft stops inside the head, so that its round end cannot poke out of the tip: the tip stays pointed
    let inset = head * 0.65;
    let from = if heads.0 {
        (a.0 + ux * inset, a.1 + uy * inset)
    } else {
        a
    };
    let to = if heads.1 {
        (b.0 - ux * inset, b.1 - uy * inset)
    } else {
        b
    };
    draw_line(img, from, to, width, c);
    for (tip, dir, on) in [(a, (-ux, -uy), heads.0), (b, (ux, uy), heads.1)] {
        if !on {
            continue;
        }
        let base = (tip.0 - dir.0 * head, tip.1 - dir.1 * head);
        let (nx, ny) = (-dir.1, dir.0);
        fill_triangle(
            img,
            [
                tip,
                (base.0 + nx * half, base.1 + ny * half),
                (base.0 - nx * half, base.1 - ny * half),
            ],
            c,
        );
    }
}

/// The Gradient tool: inside `region` (x, y, w, h) every pixel gets the colour that lies at its place along the line
/// from `a` (colour `c0`) to `b` (colour `c1`).
pub fn linear_gradient(
    img: &mut RgbaImage,
    region: (u32, u32, u32, u32),
    a: (f32, f32),
    b: (f32, f32),
    c0: [u8; 3],
    c1: [u8; 3],
) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let (rx, ry, rw, rh) = region;
    for y in ry..(ry + rh).min(img.height()) {
        for x in rx..(rx + rw).min(img.width()) {
            let t = if len2 < 1e-6 {
                0.0
            } else {
                (((x as f32 + 0.5 - a.0) * dx + (y as f32 + 0.5 - a.1) * dy) / len2).clamp(0.0, 1.0)
            };
            let o = img.get_pixel_mut(x, y);
            for k in 0..3 {
                o[k] = (c0[k] as f32 + (c1[k] as f32 - c0[k] as f32) * t).round() as u8;
            }
        }
    }
}

/// The Clone tool: paints under the brush with the pixels of the picture `offset` away (taken from the picture as it
/// was before the stroke).
pub fn clone_stroke(img: &mut RgbaImage, pts: &[(f32, f32)], width: u32, offset: (f32, f32)) {
    let src = img.clone();
    let (dx, dy) = (offset.0.round() as i64, offset.1.round() as i64);
    brush_pixels(pts, width, |x, y| {
        let Some((sx, sy)) = canvas_pixel(&src, x.saturating_add(dx), y.saturating_add(dy)) else {
            return;
        };
        let Some((x, y)) = canvas_pixel(img, x, y) else {
            return;
        };
        img.put_pixel(x, y, *src.get_pixel(sx, sy));
    });
}

/// The Color replacer: under the brush every pixel whose colour is within `tol` of `from` becomes `to`.
pub fn replace_stroke(
    img: &mut RgbaImage,
    pts: &[(f32, f32)],
    width: u32,
    from: [u8; 3],
    to: [u8; 3],
    tol: u8,
) {
    brush_pixels(pts, width, |x, y| {
        if let Some((x, y)) = canvas_pixel(img, x, y) {
            let p = img.get_pixel_mut(x, y);
            if (0..3).all(|k| (p[k] as i32 - from[k] as i32).unsigned_abs() as u8 <= tol) {
                p[0] = to[0];
                p[1] = to[1];
                p[2] = to[2];
            }
        }
    });
}

/// The Straighten tool: the angle (degrees, clockwise, -90 .. 90) by which the picture must be turned so that the line
/// from `a` to `b` becomes horizontal.
pub fn straighten_angle(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (mut dx, mut dy) = (b.0 - a.0, b.1 - a.1);
    if dx < 0.0 {
        dx = -dx;
        dy = -dy;
    }
    -(dy.atan2(dx).to_degrees())
}

/// Length (pixels) and angle (degrees, relative to a horizontal line, counter-clockwise, -90 .. 90) of a measured line.
pub fn measure(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    let (mut ddx, mut ddy) = (dx, -dy);
    if ddx < 0.0 {
        ddx = -ddx;
        ddy = -ddy;
    }
    (len, ddy.atan2(ddx).to_degrees())
}

fn stamp(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, c: Rgba<u8>) {
    let (x0, x1) = ((cx - r).floor() as i64, (cx + r).ceil() as i64);
    let (y0, y1) = ((cy - r).floor() as i64, (cy + r).ceil() as i64);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            if dx * dx + dy * dy <= r * r + 0.25 {
                put(img, x, y, c);
            }
        }
    }
}

pub fn draw_line(img: &mut RgbaImage, a: (f32, f32), b: (f32, f32), width: u32, c: Rgba<u8>) {
    let r = (width.max(1) as f32) / 2.0;
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as usize;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        stamp(img, a.0 + dx * t, a.1 + dy * t, r, c);
    }
}

pub fn draw_polyline(img: &mut RgbaImage, pts: &[(f32, f32)], width: u32, c: Rgba<u8>) {
    if pts.len() == 1 {
        stamp(img, pts[0].0, pts[0].1, width.max(1) as f32 / 2.0, c);
    }
    for w in pts.windows(2) {
        draw_line(img, w[0], w[1], width, c);
    }
}

pub fn draw_rect(
    img: &mut RgbaImage,
    a: (f32, f32),
    b: (f32, f32),
    width: u32,
    filled: bool,
    c: Rgba<u8>,
) {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    if filled {
        for y in y0.floor() as i64..=y1.ceil() as i64 - 1 {
            for x in x0.floor() as i64..=x1.ceil() as i64 - 1 {
                put(img, x, y, c);
            }
        }
    } else {
        draw_line(img, (x0, y0), (x1, y0), width, c);
        draw_line(img, (x1, y0), (x1, y1), width, c);
        draw_line(img, (x1, y1), (x0, y1), width, c);
        draw_line(img, (x0, y1), (x0, y0), width, c);
    }
}

pub fn draw_ellipse(
    img: &mut RgbaImage,
    a: (f32, f32),
    b: (f32, f32),
    width: u32,
    filled: bool,
    c: Rgba<u8>,
) {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
    if rx < 0.5 || ry < 0.5 {
        draw_line(img, a, b, width, c);
        return;
    }
    if filled {
        for y in y0.floor() as i64..=y1.ceil() as i64 {
            for x in x0.floor() as i64..=x1.ceil() as i64 {
                let (dx, dy) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / ry);
                if dx * dx + dy * dy <= 1.0 {
                    put(img, x, y, c);
                }
            }
        }
    } else {
        let n = ((rx + ry) * 4.0).ceil().max(16.0) as usize;
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32 * std::f32::consts::TAU;
                (cx + rx * t.cos(), cy + ry * t.sin())
            })
            .collect();
        draw_polyline(img, &pts, width, c);
    }
}

/// Flood fill from (x, y); `tol` = largest colour-channel difference still counted as the same colour.
pub fn flood_fill(img: &mut RgbaImage, x: u32, y: u32, c: Rgba<u8>, tol: u8) {
    if x >= img.width() || y >= img.height() {
        return;
    }
    let seed = *img.get_pixel(x, y);
    let close =
        |p: &Rgba<u8>| (0..3).all(|k| (p[k] as i32 - seed[k] as i32).unsigned_abs() as u8 <= tol);
    if tol == 0 && seed == c {
        return;
    }
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut seen = vec![false; w * h];
    let mut stack = vec![(x as usize, y as usize)];
    while let Some((px, py)) = stack.pop() {
        if seen[py * w + px] {
            continue;
        }
        if !close(img.get_pixel(px as u32, py as u32)) {
            continue;
        }
        seen[py * w + px] = true;
        img.put_pixel(px as u32, py as u32, c);
        stack.extend(
            [
                px.checked_sub(1).map(|x| (x, py)),
                (px + 1 < w).then_some((px + 1, py)),
                py.checked_sub(1).map(|y| (px, y)),
                (py + 1 < h).then_some((px, py + 1)),
            ]
            .into_iter()
            .flatten(),
        );
    }
}

#[cfg(test)]
#[path = "paint_tests.rs"]
mod paint_tests;
