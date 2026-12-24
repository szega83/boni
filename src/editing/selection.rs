//! Selection geometry, hit testing and drag operations.

use super::*;
use crate::sel::{SelMask, SelShape};

/// What is under the mouse relative to the selection.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SelHit {
    Outside,
    Inside,
    /// 0 top-left, 1 top, 2 top-right, 3 right, 4 bottom-right, 5 bottom, 6 bottom-left, 7 left
    Handle(u8),
}

#[derive(Clone)]
pub enum SelDrag {
    New,
    Move {
        grab: egui::Pos2,
        orig: (egui::Pos2, egui::Pos2),
        poly: Vec<egui::Pos2>,
    },
    Resize {
        handle: u8,
        orig: (egui::Pos2, egui::Pos2),
    },
}

/// Zoom (percent of real pixels) that makes a w x h area fill a view of view_w x view_h pixels (clicking
/// inside a selection zooms to it; the largest zoom is 4000 %).
pub fn zoom_for_rect(view_w: f64, view_h: f64, w: f64, h: f64) -> f64 {
    ((view_w / w.max(1.0)).min(view_h / h.max(1.0)) * 100.0).clamp(1.0, 4000.0)
}

/// New corners after dragging a handle to `cur`.
pub fn resize_rect(
    orig: (egui::Pos2, egui::Pos2),
    handle: u8,
    cur: egui::Pos2,
) -> (egui::Pos2, egui::Pos2) {
    let (mut x0, mut y0) = (orig.0.x.min(orig.1.x), orig.0.y.min(orig.1.y));
    let (mut x1, mut y1) = (orig.0.x.max(orig.1.x), orig.0.y.max(orig.1.y));
    match handle {
        0 | 6 | 7 => x0 = cur.x,
        2 | 3 | 4 => x1 = cur.x,
        _ => {}
    }
    match handle {
        0 | 1 | 2 => y0 = cur.y,
        4 | 5 | 6 => y1 = cur.y,
        _ => {}
    }
    (
        egui::pos2(x0.min(x1), y0.min(y1)),
        egui::pos2(x0.max(x1), y0.max(y1)),
    )
}

/// The movement (dx, dy) that keeps the moved rectangle inside the picture.
pub fn clamp_move(
    orig: (egui::Pos2, egui::Pos2),
    delta: egui::Vec2,
    iw: f32,
    ih: f32,
) -> egui::Vec2 {
    let (min, max) = (
        egui::pos2(orig.0.x.min(orig.1.x), orig.0.y.min(orig.1.y)),
        egui::pos2(orig.0.x.max(orig.1.x), orig.0.y.max(orig.1.y)),
    );
    egui::vec2(
        delta.x.clamp(-min.x, (iw - max.x).max(-min.x)),
        delta.y.clamp(-min.y, (ih - max.y).max(-min.y)),
    )
}

pub(super) fn crop_masked(img: &RgbaImage, mask: &SelMask) -> RgbaImage {
    let mut cropped = ops::crop(img, mask.x, mask.y, mask.w, mask.h);
    if mask.shape == SelShape::Rect {
        return cropped;
    }
    for (x, y, pixel) in cropped.enumerate_pixels_mut() {
        if !mask.inside(mask.x + x, mask.y + y) {
            pixel[3] = 0;
        }
    }
    cropped
}

impl App {
    /// Crop to the selection; outside a round / freehand shape the picture becomes transparent.
    pub(crate) fn crop_selection(&mut self) {
        let Some(m) = self.sel_mask(false) else {
            return;
        };
        self.modify(|img| crop_masked(img, &m));
        self.manual_zoom = None;
    }
}

impl App {
    fn sel_to_image(
        &self,
        screen: egui::Pos2,
        ox: f32,
        oy: f32,
        zoom: f64,
        ppp: f32,
    ) -> egui::Pos2 {
        egui::pos2(
            (((screen.x - ox) * ppp) as f64 / (zoom / 100.0)) as f32,
            (((screen.y - oy) * ppp) as f64 / (zoom / 100.0)) as f32,
        )
    }

    fn sel_to_screen(&self, p: egui::Pos2, ox: f32, oy: f32, zoom: f64, ppp: f32) -> egui::Pos2 {
        egui::pos2(
            ox + (p.x as f64 * zoom / 100.0) as f32 / ppp,
            oy + (p.y as f64 * zoom / 100.0) as f32 / ppp,
        )
    }

    pub(crate) fn handle_centres(&self, ox: f32, oy: f32, zoom: f64, ppp: f32) -> Vec<egui::Pos2> {
        let Some((a, b)) = self.sel else {
            return vec![];
        };
        let (x0, y0, x1, y1) = (a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        [
            (x0, y0),
            (cx, y0),
            (x1, y0),
            (x1, cy),
            (x1, y1),
            (cx, y1),
            (x0, y1),
            (x0, cy),
        ]
        .iter()
        .map(|(x, y)| self.sel_to_screen(egui::pos2(*x, *y), ox, oy, zoom, ppp))
        .collect()
    }

    pub(crate) fn sel_hit(
        &self,
        screen: egui::Pos2,
        ox: f32,
        oy: f32,
        zoom: f64,
        ppp: f32,
    ) -> SelHit {
        if self.sel.is_none() {
            return SelHit::Outside;
        }
        if self.eff_shape() != SelShape::Free {
            for (i, c) in self.handle_centres(ox, oy, zoom, ppp).iter().enumerate() {
                if c.distance(screen) <= 7.0 {
                    return SelHit::Handle(i as u8);
                }
            }
        }
        let ip = self.sel_to_image(screen, ox, oy, zoom, ppp);
        if ip.x < 0.0 || ip.y < 0.0 {
            return SelHit::Outside;
        }
        match self.sel_mask(false) {
            Some(m) if m.inside(ip.x as u32, ip.y as u32) => SelHit::Inside,
            _ => SelHit::Outside,
        }
    }

    /// Mouse button pressed and dragging starts: resize a handle, move the selection, or start a new one.
    pub(crate) fn begin_sel_drag(
        &mut self,
        screen: egui::Pos2,
        ip: egui::Pos2,
        ox: f32,
        oy: f32,
        zoom: f64,
        ppp: f32,
    ) {
        match (self.sel_hit(screen, ox, oy, zoom, ppp), self.sel) {
            (SelHit::Handle(h), Some(orig)) => {
                self.sel_drag = Some(SelDrag::Resize { handle: h, orig })
            }
            (SelHit::Inside, Some(orig)) => {
                self.sel_drag = Some(SelDrag::Move {
                    grab: ip,
                    orig,
                    poly: self.sel_poly.clone(),
                });
            }
            _ => {
                self.sel = None;
                self.sel_poly.clear();
                self.drag_start = Some(ip);
                if self.sel_shape == SelShape::Free {
                    self.sel_poly.push(ip);
                }
                self.sel_drag = Some(SelDrag::New);
            }
        }
    }

    pub(crate) fn update_sel_drag(&mut self, ip: egui::Pos2, iw: f32, ih: f32) {
        match self.sel_drag.clone() {
            Some(SelDrag::New) => {
                let Some(st) = self.drag_start else { return };
                if self.sel_shape == SelShape::Free {
                    self.sel_poly.push(ip);
                    let (mut mn, mut mx) = (self.sel_poly[0], self.sel_poly[0]);
                    for q in &self.sel_poly {
                        mn = egui::pos2(mn.x.min(q.x), mn.y.min(q.y));
                        mx = egui::pos2(mx.x.max(q.x), mx.y.max(q.y));
                    }
                    self.sel = Some((mn, mx));
                } else {
                    self.sel = Some((st, ip));
                }
            }
            Some(SelDrag::Move { grab, orig, poly }) => {
                let d = clamp_move(orig, ip - grab, iw, ih);
                self.sel = Some((orig.0 + d, orig.1 + d));
                self.sel_poly = poly.iter().map(|q| *q + d).collect();
            }
            Some(SelDrag::Resize { handle, orig }) => {
                let cur = egui::pos2(ip.x.clamp(0.0, iw), ip.y.clamp(0.0, ih));
                self.sel = Some(resize_rect(orig, handle, cur));
            }
            None => {}
        }
    }

    pub(crate) fn end_sel_drag(&mut self) {
        let was = self.sel_drag.take();
        self.drag_start = None;
        if let Some(SelDrag::New) | Some(SelDrag::Resize { .. }) = was {
            if let Some((a, b)) = self.sel {
                let tiny = (a.x - b.x).abs() < 2.0 || (a.y - b.y).abs() < 2.0;
                if tiny
                    || (self.sel_shape == SelShape::Free
                        && self.sel_poly.len() < 3
                        && was_new(&was))
                {
                    self.sel = None;
                    self.sel_poly.clear();
                }
            }
        }
    }

    /// A click (no dragging): inside the selection zooms to it, outside dismisses it.
    pub(crate) fn click_selection(
        &mut self,
        screen: egui::Pos2,
        ox: f32,
        oy: f32,
        zoom: f64,
        ppp: f32,
    ) {
        if self.sel.is_none() {
            return;
        }
        match self.sel_hit(screen, ox, oy, zoom, ppp) {
            SelHit::Outside => {
                self.sel = None;
                self.sel_poly.clear();
            }
            _ => self.zoom_to_selection(),
        }
    }

    pub(crate) fn zoom_to_selection(&mut self) {
        let Some((x, y, w, h)) = self.sel_rect_px() else {
            return;
        };
        let view = self.view_rect;
        let ppp = self.ppp as f64;
        let z = zoom_for_rect(
            view.width() as f64 * ppp,
            view.height() as f64 * ppp,
            w as f64,
            h as f64,
        );
        self.manual_zoom = Some(z);
        let (cx, cy) = (x as f64 + w as f64 / 2.0, y as f64 + h as f64 / 2.0);
        self.pan = egui::vec2(
            view.width() / 2.0 - (cx * z / 100.0 / ppp) as f32,
            view.height() / 2.0 - (cy * z / 100.0 / ppp) as f32,
        );
    }
}

fn was_new(d: &Option<SelDrag>) -> bool {
    matches!(d, Some(SelDrag::New))
}

impl App {
    /// The shape in use; a freehand shape without enough points counts as a rectangle.
    pub(crate) fn eff_shape(&self) -> SelShape {
        if self.sel_shape == SelShape::Free && self.sel_poly.len() < 3 {
            SelShape::Rect
        } else {
            self.sel_shape
        }
    }

    pub(crate) fn sel_mask(&self, apply_invert: bool) -> Option<SelMask> {
        let (x, y, w, h) = self.sel_rect_px()?;
        Some(SelMask {
            x,
            y,
            w,
            h,
            shape: self.eff_shape(),
            poly: self.sel_poly.iter().map(|p| (p.x, p.y)).collect(),
            invert: apply_invert && self.invert_sel,
        })
    }

    pub(crate) fn set_selection_rect(&mut self, x: u32, y: u32, w: u32, h: u32) {
        self.sel = Some((
            egui::pos2(x as f32, y as f32),
            egui::pos2((x + w) as f32, (y + h) as f32),
        ));
        self.sel_poly.clear();
        if self.sel_shape == SelShape::Free {
            self.sel_shape = SelShape::Rect;
        }
    }
}
