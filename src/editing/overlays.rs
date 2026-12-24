//! What is drawn over the picture while editing: the fixed grid, the selection with its handles and size, the marks of the
//! Clone and Measure tools and the preview of a paint stroke.

use super::*;

use crate::paint::Tool;
use crate::sel::{GRID_SIZE, SelShape};

/// Where the picture is on the screen (see `CanvasXf` in ui.rs): its origin, the zoom (percent) and the pixels per point.
#[derive(Clone, Copy)]
struct Screen {
    ox: f32,
    oy: f32,
    zoom: f64,
    ppp: f32,
}

impl Screen {
    /// A position in the picture (picture pixels) as a point of the window.
    fn to_scr(&self, x: f32, y: f32) -> egui::Pos2 {
        egui::pos2(
            self.ox + (x as f64 * self.zoom / 100.0) as f32 / self.ppp,
            self.oy + (y as f64 * self.zoom / 100.0) as f32 / self.ppp,
        )
    }
}

impl App {
    pub(crate) fn draw_overlays(
        &self,
        painter: &egui::Painter,
        origin: egui::Pos2,
        zoom: f64,
        ppp: f32,
    ) {
        let egui::Pos2 { x: ox, y: oy } = origin;
        let sc = Screen { ox, oy, zoom, ppp };
        self.draw_fixed_grid(painter, &sc);
        self.draw_selection(painter, &sc);
        self.draw_tool_marks(painter, &sc);
        self.draw_paint_preview(painter, &sc);
    }

    /// The fixed grid over the whole picture.
    fn draw_fixed_grid(&self, painter: &egui::Painter, sc: &Screen) {
        let to_scr = |x: f32, y: f32| sc.to_scr(x, y);
        let Screen { zoom, ppp, .. } = *sc;
        if !self.fixed_grid {
            return;
        }
        let Some((iw, ih)) = self.image_size() else {
            return;
        };
        let step_screen = (GRID_SIZE as f64 * zoom / 100.0) as f32 / ppp;
        if !(step_screen >= 6.0) {
            return;
        }
        let stroke = egui::Stroke::new(
            1.0,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 90),
        );
        let mut x = GRID_SIZE as f32;
        while (x as f64) < iw {
            painter.line_segment([to_scr(x, 0.0), to_scr(x, ih as f32)], stroke);
            x += GRID_SIZE as f32;
        }
        let mut y = GRID_SIZE as f32;
        while (y as f64) < ih {
            painter.line_segment([to_scr(0.0, y), to_scr(iw as f32, y)], stroke);
            y += GRID_SIZE as f32;
        }
    }

    /// The selection: outline, handles, grid lines and size.
    fn draw_selection(&self, painter: &egui::Painter, sc: &Screen) {
        let to_scr = |x: f32, y: f32| sc.to_scr(x, y);
        let Screen { ox, oy, zoom, ppp } = *sc;
        let Some((a, b)) = self.sel else { return };
        let r = egui::Rect::from_two_pos(to_scr(a.x, a.y), to_scr(b.x, b.y));
        let black = egui::Stroke::new(1.0, egui::Color32::BLACK);
        let white = egui::Stroke::new(1.0, egui::Color32::WHITE);
        match self.eff_shape() {
            SelShape::Rect => {
                painter.rect_stroke(r, 0.0, black, egui::StrokeKind::Outside);
                painter.rect_stroke(r.shrink(1.0), 0.0, white, egui::StrokeKind::Inside);
            }
            SelShape::Round => {
                painter.add(egui::epaint::EllipseShape::stroke(
                    r.center(),
                    r.size() / 2.0,
                    black,
                ));
                painter.add(egui::epaint::EllipseShape::stroke(
                    r.center(),
                    (r.size() / 2.0 - egui::vec2(1.0, 1.0)).max(egui::Vec2::ZERO),
                    white,
                ));
            }
            SelShape::Free => {
                let pts: Vec<egui::Pos2> = self.sel_poly.iter().map(|p| to_scr(p.x, p.y)).collect();
                if pts.len() > 1 {
                    painter.add(egui::Shape::closed_line(pts.clone(), black));
                    painter.add(egui::Shape::closed_line(pts, white));
                }
            }
        }
        if self.eff_shape() != SelShape::Free {
            for c in self.handle_centres(ox, oy, zoom, ppp) {
                let hr = egui::Rect::from_center_size(c, egui::vec2(7.0, 7.0));
                painter.rect_filled(hr, 0.0, egui::Color32::WHITE);
                painter.rect_stroke(hr, 0.0, black, egui::StrokeKind::Outside);
            }
        }
        let (bx, by) = (a.x.min(b.x), a.y.min(b.y));
        let (bw, bh) = ((a.x - b.x).abs(), (a.y - b.y).abs());
        let gstroke = egui::Stroke::new(
            1.0,
            egui::Color32::from_rgba_unmultiplied(255, 230, 80, 200),
        );
        for ((x0, y0), (x1, y1)) in sel::grid_lines(self.grid, bx, by, bw, bh) {
            painter.line_segment([to_scr(x0, y0), to_scr(x1, y1)], gstroke);
        }
        if let Some((_, _, w, h)) = self.sel_rect_px() {
            painter.text(
                r.left_top() + egui::vec2(4.0, 4.0),
                egui::Align2::LEFT_TOP,
                format!(
                    "{} x {}{}",
                    w,
                    h,
                    if self.invert_sel {
                        crate::i18n::tr("  (inverted)")
                    } else {
                        String::new()
                    }
                ),
                egui::FontId::proportional(12.0),
                egui::Color32::YELLOW,
            );
        }
    }

    /// The clone source and the last measured line.
    fn draw_tool_marks(&self, painter: &egui::Painter, sc: &Screen) {
        let to_scr = |x: f32, y: f32| sc.to_scr(x, y);
        if !self.paint.open {
            return;
        }
        if let (Tool::Clone, Some(s)) = (self.paint.tool, self.clone_src) {
            let c = to_scr(s.x, s.y);
            let st = egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 200, 0));
            painter.line_segment([c - egui::vec2(8.0, 0.0), c + egui::vec2(8.0, 0.0)], st);
            painter.line_segment([c - egui::vec2(0.0, 8.0), c + egui::vec2(0.0, 8.0)], st);
        }
        if let (Tool::Measure, Some((a, b))) = (self.paint.tool, self.measure_line) {
            let st = egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 200, 0));
            let (pa, pb) = (to_scr(a.x, a.y), to_scr(b.x, b.y));
            painter.line_segment([pa, pb], st);
            painter.circle_stroke(pa, 4.0, st);
            painter.circle_stroke(pb, 4.0, st);
            let (len, ang) = paint::measure((a.x, a.y), (b.x, b.y));
            painter.text(
                pb + egui::vec2(8.0, -8.0),
                egui::Align2::LEFT_BOTTOM,
                format!("{len:.1} px, {ang:.1}\u{b0}"),
                egui::FontId::proportional(13.0),
                egui::Color32::YELLOW,
            );
        }
    }

    /// The paint tool preview while dragging.
    fn draw_paint_preview(&self, painter: &egui::Painter, sc: &Screen) {
        let to_scr = |x: f32, y: f32| sc.to_scr(x, y);
        let Screen { zoom, ppp, .. } = *sc;
        if !self.paint.open || self.paint.tool == Tool::Select {
            return;
        }
        let pc = if self.paint.tool == Tool::Eraser {
            self.paint.bg
        } else {
            self.paint.color
        };
        let col = egui::Color32::from_rgb(pc[0], pc[1], pc[2]);
        let sw = (self.paint.width as f64 * zoom / 100.0) as f32 / ppp;
        let stroke = egui::Stroke::new(sw.max(1.0), col);
        match (self.paint.tool, self.drag_start, self.paint_cur) {
            (Tool::Pencil | Tool::Eraser, _, _) if self.paint_pts.len() > 1 => {
                let pts: Vec<egui::Pos2> =
                    self.paint_pts.iter().map(|p| to_scr(p.x, p.y)).collect();
                painter.add(egui::Shape::line(pts, stroke));
            }
            (Tool::Line | Tool::Arrow, Some(s), Some(c)) => {
                painter.line_segment([to_scr(s.x, s.y), to_scr(c.x, c.y)], stroke);
            }
            (Tool::Gradient | Tool::Straighten | Tool::Measure, Some(s), Some(c)) => {
                let thin = egui::Stroke::new(1.5, egui::Color32::from_rgb(255, 200, 0));
                painter.line_segment([to_scr(s.x, s.y), to_scr(c.x, c.y)], thin);
                painter.circle_stroke(to_scr(s.x, s.y), 4.0, thin);
                painter.circle_stroke(to_scr(c.x, c.y), 4.0, thin);
            }
            (Tool::Clone | Tool::Replace, _, _) if self.paint_pts.len() > 1 => {
                let pts: Vec<egui::Pos2> =
                    self.paint_pts.iter().map(|p| to_scr(p.x, p.y)).collect();
                painter.add(egui::Shape::line(
                    pts,
                    egui::Stroke::new(
                        sw.max(1.0),
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                    ),
                ));
            }
            (Tool::Rect, Some(s), Some(c)) => {
                let r = egui::Rect::from_two_pos(to_scr(s.x, s.y), to_scr(c.x, c.y));
                if self.paint.filled {
                    painter.rect_filled(r, 0.0, col);
                } else {
                    painter.rect_stroke(r, 0.0, stroke, egui::StrokeKind::Middle);
                }
            }
            (Tool::Ellipse, Some(s), Some(c)) => {
                let r = egui::Rect::from_two_pos(to_scr(s.x, s.y), to_scr(c.x, c.y));
                if self.paint.filled {
                    painter.add(egui::epaint::EllipseShape::filled(
                        r.center(),
                        r.size() / 2.0,
                        col,
                    ));
                } else {
                    painter.add(egui::epaint::EllipseShape::stroke(
                        r.center(),
                        r.size() / 2.0,
                        stroke,
                    ));
                }
            }
            _ => {}
        }
    }
}
