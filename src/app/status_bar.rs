//! Status bar rendering and image status text.

use super::*;

impl App {
    /// The status bar: segments with thin dividers.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let segs = self.status_segments();
        egui::Panel::bottom("statusbar")
            .frame(chrome_frame(egui::Margin::symmetric(12, 5)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let n = segs.len();
                    for (i, s) in segs.into_iter().enumerate() {
                        ui.label(i18n::tr(&s));
                        if i + 1 < n {
                            let (r, _) =
                                ui.allocate_exact_size(egui::vec2(1.0, 16.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 0.0, theme::pal().sep);
                        }
                    }
                });
            });
    }

    fn status_segments(&self) -> Vec<String> {
        match &self.doc {
            None => vec![i18n::tr(EMPTY_STATUS)],
            Some(d) => {
                let (disk, date) = (d.disk, d.date.clone());
                let mem = d.img.width() as u64 * d.img.height() as u64 * (d.bpp as u64 / 8).max(1);
                let mut v = vec![];
                if !self.files.is_empty() {
                    v.push(format!("{} / {}", self.index + 1, self.files.len()));
                }
                v.push(format!(
                    "{} \u{d7} {} \u{b7} {} BPP",
                    d.img.width(),
                    d.img.height(),
                    d.bpp
                ));
                v.push(format!("{:.0}%", self.zoom_shown));
                v.push(i18n::tr(&format!(
                    "File: {}",
                    if disk > 0 {
                        human_size(disk)
                    } else {
                        i18n::tr("unsaved")
                    }
                )));
                v.push(format!("Memory: {}", human_size(mem)));
                if d.pages > 1 {
                    v.push(format!("Page {} / {}", d.page + 1, d.pages));
                }
                if !date.is_empty() {
                    v.push(date);
                }
                if !self.last_msg.is_empty() {
                    v.push(self.last_msg.clone());
                }
                v
            }
        }
    }
}
