//! Magnified image pixels and color readout for the eyedropper.

use super::*;

fn loupe_pixel(img: &RgbaImage, x: i32, y: i32, width: u32, height: u32) -> egui::Color32 {
    if !(0..width).contains(&(x as u32)) {
        return egui::Color32::from_gray(90);
    }
    if !(0..height).contains(&(y as u32)) {
        return egui::Color32::from_gray(90);
    }
    let pixel = img.get_pixel(x as u32, y as u32);
    egui::Color32::from_rgb(pixel[0], pixel[1], pixel[2])
}

impl App {
    /// The eyedropper's magnifier: the pixels around the pointer, enlarged, with the colour under it.
    pub(super) fn draw_loupe(
        &self,
        painter: &egui::Painter,
        view: egui::Rect,
        at: egui::Pos2,
        x: i32,
        y: i32,
    ) {
        let Some(d) = &self.doc else { return };
        const N: i32 = 4; // 9 x 9 pixels
        const CELL: f32 = 8.0;
        let side = (2 * N + 1) as f32 * CELL;
        let width = side.max(120.0);
        let mut r =
            egui::Rect::from_min_size(at + egui::vec2(18.0, 18.0), egui::vec2(width, side + 20.0));
        if r.right() > view.right() {
            r = r.translate(egui::vec2(-(width + 36.0), 0.0));
        }
        if r.bottom() > view.bottom() {
            r = r.translate(egui::vec2(0.0, -(side + 56.0)));
        }
        painter.rect_filled(r.expand(2.0), 3.0, egui::Color32::from_gray(40));
        let (w, h) = d.img.dimensions();
        for dy in -N..=N {
            for dx in -N..=N {
                let (px, py) = (x + dx, y + dy);
                let c = loupe_pixel(&d.img, px, py, w, h);
                let cr = egui::Rect::from_min_size(
                    r.min
                        + egui::vec2(
                            (width - side) / 2.0 + (dx + N) as f32 * CELL,
                            (dy + N) as f32 * CELL,
                        ),
                    egui::vec2(CELL, CELL),
                );
                painter.rect_filled(cr, 0.0, c);
            }
        }
        let centre = egui::Rect::from_min_size(
            r.min + egui::vec2((width - side) / 2.0 + N as f32 * CELL, N as f32 * CELL),
            egui::vec2(CELL, CELL),
        );
        painter.rect_stroke(
            centre,
            0.0,
            egui::Stroke::new(1.5, egui::Color32::WHITE),
            egui::StrokeKind::Outside,
        );
        painter.rect_stroke(
            centre.expand(1.5),
            0.0,
            egui::Stroke::new(1.0, egui::Color32::BLACK),
            egui::StrokeKind::Outside,
        );
        let p = d.img.get_pixel(x as u32, y as u32);
        painter.text(
            egui::pos2(r.center().x, r.bottom() - 10.0),
            egui::Align2::CENTER_CENTER,
            format!("{}  ({}, {})", colorpick::hex([p[0], p[1], p[2]]), x, y),
            egui::FontId::proportional(11.0),
            egui::Color32::WHITE,
        );
    }
}
