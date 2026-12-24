//! Speech-bubble geometry and rendering.

use image::RgbaImage;

type Pt = (f64, f64);

pub const BUBBLE_SHAPES: [&str; 2] = ["Ellipse", "Rounded rectangle"];
/// Tail positions (the plug-in's codes: 0 none, 1 top right, 2 top left, 21 top middle, 3 bottom left, 4 bottom
/// right, 34 bottom middle, 14 right middle, 23 left middle).
#[cfg(test)]
pub const BUBBLE_TAILS: [(i32, &str); 9] = [
    (0, "No tail"),
    (2, "Top left"),
    (21, "Top middle"),
    (1, "Top right"),
    (23, "Left middle"),
    (14, "Right middle"),
    (3, "Bottom left"),
    (34, "Bottom middle"),
    (4, "Bottom right"),
];

/// Settings of Effects > Insert Speech Bubbles/Balloons (Effects.dll FUN_180050e90, defaults from there).
#[derive(Clone, Debug, PartialEq)]
pub struct BubbleParams {
    pub width: i32,
    pub height: i32,
    pub fill: [u8; 3],
    pub border_color: [u8; 3],
    /// Border thickness (default 3).
    pub border: i32,
    /// 0 = ellipse, 1 = rounded rectangle.
    pub shape: i32,
    /// Corner radius of the rounded rectangle (default 20).
    pub corner: i32,
    pub tail_pos: i32,
    pub tail_width: i32,
    pub tail_length: i32,
    pub curved: bool,
    /// A thought bubble: the tail is a trail of circles.
    pub think: bool,
    /// Position of the bubble inside the picture, percent of the free room (50 = centred).
    pub pos_x: i32,
    pub pos_y: i32,
}

impl Default for BubbleParams {
    fn default() -> Self {
        BubbleParams {
            width: 300,
            height: 200,
            fill: [255, 255, 255],
            border_color: [0, 0, 0],
            border: 3,
            shape: 0,
            corner: 20,
            tail_pos: 34,
            tail_width: 30,
            tail_length: 40,
            curved: false,
            think: false,
            pos_x: 50,
            pos_y: 50,
        }
    }
}

/// Signed distance (negative inside) to a rounded rectangle centred at the origin with half sizes (a, b).
fn sd_round_rect(p: Pt, a: f64, b: f64, r: f64) -> f64 {
    let r = r.min(a).min(b).max(0.0);
    let q = (p.0.abs() - (a - r), p.1.abs() - (b - r));
    let outside = (q.0.max(0.0).powi(2) + q.1.max(0.0).powi(2)).sqrt();
    outside + q.0.max(q.1).min(0.0) - r
}

/// Approximate signed distance to an ellipse with half axes (a, b).
fn sd_ellipse(p: Pt, a: f64, b: f64) -> f64 {
    let k = ((p.0 / a).powi(2) + (p.1 / b).powi(2)).sqrt();
    (k - 1.0) * a.min(b)
}

/// Signed distance (negative inside) to a polygon.
fn sd_polygon(p: Pt, poly: &[Pt]) -> f64 {
    let mut d = f64::MAX;
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        let (e, w) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
        let t = ((w.0 * e.0 + w.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1e-12)).clamp(0.0, 1.0);
        let c = (w.0 - e.0 * t, w.1 - e.1 * t);
        d = d.min((c.0 * c.0 + c.1 * c.1).sqrt());
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        j = i;
    }
    if inside { -d } else { d }
}

/// The bubble's outline pieces for a body of size (w, h) centred at the origin: the signed distance to the union.
struct Bubble {
    body: (f64, f64, f64, i32), // half width, half height, corner, shape
    tail: Option<Vec<Pt>>,
    circles: Vec<(Pt, f64)>,
}

impl Bubble {
    fn new(p: &BubbleParams, w: f64, h: f64) -> Bubble {
        let (a, b) = (w / 2.0, h / 2.0);
        let body = (a, b, p.corner as f64, p.shape);
        let mut tail = None;
        let mut circles = vec![];
        if p.tail_pos != 0 {
            // base centre on the body's edge, outward direction
            let corner_off = |frac: f64| frac;
            let (bx, by, nx, ny) = match p.tail_pos {
                21 => (0.0, -b, 0.0, -1.0),
                34 => (0.0, b, 0.0, 1.0),
                14 => (a, 0.0, 1.0, 0.0),
                23 => (-a, 0.0, -1.0, 0.0),
                2 => (-a * corner_off(0.5), -b, 0.0, -1.0),
                1 => (a * corner_off(0.5), -b, 0.0, -1.0),
                3 => (-a * corner_off(0.5), b, 0.0, 1.0),
                _ => (a * corner_off(0.5), b, 0.0, 1.0),
            };
            // on an ellipse the edge point above / below x is further in
            let (bx, by) = if p.shape == 0 && ny != 0.0 {
                let ex = (bx / a).clamp(-0.999, 0.999);
                (bx, ny * b * (1.0 - ex * ex).sqrt())
            } else {
                (bx, by)
            };
            let len = p.tail_length.max(1) as f64;
            let tw = p.tail_width.max(1) as f64 / 2.0;
            let (tx, ty) = (-ny, nx); // along the edge
            if p.think {
                let n = 3;
                for i in 0..n {
                    let f = (i as f64 + 0.5) / n as f64;
                    let r = (tw * 0.8) * (1.0 - 0.6 * f);
                    let off = len * f + r;
                    circles.push(((bx + nx * off, by + ny * off), r));
                }
            } else {
                let overlap = tw.min(len); // base goes a little into the body so that no seam shows
                let tip = if p.curved {
                    (bx + nx * len + tx * tw * 1.5, by + ny * len + ty * tw * 1.5)
                } else {
                    (bx + nx * len, by + ny * len)
                };
                let b1 = (bx - tx * tw - nx * overlap, by - ty * tw - ny * overlap);
                let b2 = (bx + tx * tw - nx * overlap, by + ty * tw - ny * overlap);
                let e1 = (bx - tx * tw, by - ty * tw);
                let e2 = (bx + tx * tw, by + ty * tw);
                let mut poly = vec![b1, e1];
                if p.curved {
                    // both sides bend towards the side the tip leans to
                    let c = (
                        bx + nx * len * 0.55 + tx * tw * 0.2,
                        by + ny * len * 0.55 + ty * tw * 0.2,
                    );
                    for i in 1..=8 {
                        let t = i as f64 / 8.0;
                        let q = (
                            (1.0 - t) * (1.0 - t) * e1.0
                                + 2.0 * (1.0 - t) * t * c.0
                                + t * t * tip.0,
                            (1.0 - t) * (1.0 - t) * e1.1
                                + 2.0 * (1.0 - t) * t * c.1
                                + t * t * tip.1,
                        );
                        poly.push(q);
                    }
                    let c2 = (
                        bx + nx * len * 0.5 + tx * tw * 1.1,
                        by + ny * len * 0.5 + ty * tw * 1.1,
                    );
                    for i in (0..8).rev() {
                        let t = i as f64 / 8.0;
                        let q = (
                            (1.0 - t) * (1.0 - t) * e2.0
                                + 2.0 * (1.0 - t) * t * c2.0
                                + t * t * tip.0,
                            (1.0 - t) * (1.0 - t) * e2.1
                                + 2.0 * (1.0 - t) * t * c2.1
                                + t * t * tip.1,
                        );
                        poly.push(q);
                    }
                    poly.push(b2);
                } else {
                    poly.push(tip);
                    poly.push(e2);
                    poly.push(b2);
                }
                tail = Some(poly);
            }
        }
        Bubble {
            body,
            tail,
            circles,
        }
    }

    fn sd(&self, p: Pt) -> f64 {
        let (a, b, r, shape) = self.body;
        let mut d = if shape == 0 {
            sd_ellipse(p, a, b)
        } else {
            sd_round_rect(p, a, b, r)
        };
        if let Some(t) = &self.tail {
            d = d.min(sd_polygon(p, t));
        }
        for (c, r) in &self.circles {
            d = d.min(((p.0 - c.0).powi(2) + (p.1 - c.1).powi(2)).sqrt() - r);
        }
        d
    }

    /// How far the bubble reaches out of the body in each direction (left, up, right, down).
    fn extent(&self) -> (f64, f64, f64, f64) {
        let (a, b, _, _) = self.body;
        let (mut l, mut u, mut r, mut d) = (a, b, a, b);
        let mut grow = |p: Pt| {
            l = l.max(-p.0);
            r = r.max(p.0);
            u = u.max(-p.1);
            d = d.max(p.1);
        };
        if let Some(t) = &self.tail {
            t.iter().for_each(|p| grow(*p));
        }
        for (c, rad) in &self.circles {
            grow((c.0 - rad, c.1 - rad));
            grow((c.0 + rad, c.1 + rad));
        }
        (l, u, r, d)
    }
}

/// Effects > Insert Speech Bubbles/Balloons: draws a filled bubble with a border and a tail onto the picture. With a
/// selection the bubble's body takes the selection's rectangle, else it has the chosen size and is placed by the
/// position settings (and made smaller if it does not fit). **Estimated**: the plug-in builds a GDI+ path
/// (FUN_1800525c0, FUN_180053610 ...) that was not ported; the settings and their defaults are the plug-in's.
pub fn speech_bubble(
    img: &RgbaImage,
    p: &BubbleParams,
    region: Option<(u32, u32, u32, u32)>,
) -> RgbaImage {
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let mut q = p.clone();
    let (mut bw, mut bh) = (p.width.max(10) as f64, p.height.max(10) as f64);
    let (mut cx, mut cy);
    if let Some((rx, ry, rw, rh)) = region.filter(|r| r.2 > 4 && r.3 > 4) {
        bw = rw as f64;
        bh = rh as f64;
        cx = rx as f64 + bw / 2.0;
        cy = ry as f64 + bh / 2.0;
        q.width = rw as i32;
        q.height = rh as i32;
    } else {
        // make room for the tail: shrink the body when body + tail do not fit
        let probe = Bubble::new(&q, bw, bh);
        let (l, u, r, d) = probe.extent();
        let (tw, th) = (l + r, u + d);
        let k = (iw / tw).min(ih / th).min(1.0);
        bw *= k;
        bh *= k;
        let bubble = Bubble::new(&q, bw, bh);
        let (l, u, r, d) = bubble.extent();
        let free_x = (iw - (l + r)).max(0.0);
        let free_y = (ih - (u + d)).max(0.0);
        cx = l + free_x * p.pos_x.clamp(0, 100) as f64 / 100.0;
        cy = u + free_y * p.pos_y.clamp(0, 100) as f64 / 100.0;
    }
    cx = cx.clamp(0.0, iw);
    cy = cy.clamp(0.0, ih);
    let bubble = Bubble::new(&q, bw, bh);
    let border = p.border.max(0) as f64;
    let (l, u, r, d) = bubble.extent();
    let pad = border + 2.0;
    let x0 = ((cx - l - pad).floor().max(0.0)) as u32;
    let x1 = ((cx + r + pad).ceil().min(iw)) as u32;
    let y0 = ((cy - u - pad).floor().max(0.0)) as u32;
    let y1 = ((cy + d + pad).ceil().min(ih)) as u32;
    let mut out = img.clone();
    const N: i32 = 3;
    for y in y0..y1 {
        for x in x0..x1 {
            // coverage of: fill and border colours
            let (mut fill_c, mut border_c) = (0.0, 0.0);
            for sy in 0..N {
                for sx in 0..N {
                    let pt = (
                        x as f64 + (sx as f64 + 0.5) / N as f64 - cx,
                        y as f64 + (sy as f64 + 0.5) / N as f64 - cy,
                    );
                    let sd = bubble.sd(pt);
                    if sd <= 0.0 {
                        if border > 0.0 && sd > -border {
                            border_c += 1.0;
                        } else {
                            fill_c += 1.0;
                        }
                    }
                }
            }
            let total = (N * N) as f64;
            let (fa, ba) = (fill_c / total, border_c / total);
            let a = fa + ba;
            if a <= 0.0 {
                continue;
            }
            let o = out.get_pixel_mut(x, y);
            for k in 0..3 {
                let col = (p.fill[k] as f64 * fa + p.border_color[k] as f64 * ba) / a;
                o[k] = (o[k] as f64 * (1.0 - a) + col * a)
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            o[3] = (o[3] as f64 + (255.0 - o[3] as f64) * a)
                .round()
                .clamp(0.0, 255.0) as u8;
        }
    }
    out
}
