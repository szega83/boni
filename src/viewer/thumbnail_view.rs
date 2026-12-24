//! The selectable thumbnail grid.

use super::*;

impl App {
    pub(crate) fn thumbs_ui(&mut self, ui: &mut egui::Ui) {
        let (tw, th) = (self.s.thumb_w as f32, self.s.thumb_h as f32);
        let files = self.files.clone();
        if files.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new(crate::i18n::tr("No images in this folder"))
                        .color(egui::Color32::GRAY),
                );
            });
            return;
        }
        let mut open: Option<usize> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    for (i, p) in files.iter().enumerate() {
                        let cell = egui::vec2(tw + 12.0, th + 30.0);
                        let (rect, resp) = ui.allocate_exact_size(cell, egui::Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let selected = i == self.thumb_sel;
                        if selected {
                            ui.painter().rect_filled(
                                rect,
                                3.0,
                                egui::Color32::from_rgb(0, 78, 152),
                            );
                        } else if resp.hovered() {
                            ui.painter()
                                .rect_filled(rect, 3.0, egui::Color32::from_gray(50));
                        }
                        let inner = egui::Rect::from_min_size(
                            rect.min + egui::vec2(6.0, 4.0),
                            egui::vec2(tw, th),
                        );
                        match self.thumb_cache.get(p, self.s.thumb_w, self.s.thumb_h) {
                            Some(t) => {
                                let r = egui::Rect::from_center_size(
                                    inner.center(),
                                    t.resolution_vec2(),
                                );
                                ui.painter().image(
                                    t.id(),
                                    r,
                                    egui::Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    egui::Color32::WHITE,
                                );
                            }
                            None => {
                                ui.painter()
                                    .rect_filled(inner, 2.0, egui::Color32::from_gray(35));
                            }
                        }
                        let name = p
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        ui.painter().text(
                            egui::pos2(rect.center().x, rect.max.y - 16.0),
                            egui::Align2::CENTER_CENTER,
                            elide(&name, 22),
                            egui::FontId::proportional(12.0),
                            egui::Color32::WHITE,
                        );
                        if resp.clicked() {
                            self.thumb_sel = i;
                        }
                        if resp.double_clicked() {
                            open = Some(i);
                        }
                    }
                });
            });
        ui.ctx().input(|i| {
            if i.key_pressed(egui::Key::Enter) {
                open = Some(self.thumb_sel);
            }
        });
        if let Some(i) = open {
            self.thumbs_mode = false;
            self.goto_index(i);
        }
    }
}
