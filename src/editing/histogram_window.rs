//! Histogram display and cached statistics for the current region.

use super::*;

#[derive(Default)]
pub struct HistState {
    pub open: bool,
    pub channel: usize, // 0 all colours, 1 red, 2 green, 3 blue, 4 brightness
    pub log: bool,
    key: Option<(u64, Option<(u32, u32, u32, u32)>)>,
    data: Option<[[u32; 256]; 4]>,
}

impl App {
    pub(crate) fn hist_window(&mut self, ctx: &egui::Context) {
        if !self.hist.open {
            return;
        }
        let Some(d) = &self.doc else {
            self.hist.open = false;
            return;
        };
        let region = self.sel_rect_px();
        let key = (d.version, region);
        if self.hist.key != Some(key) || self.hist.data.is_none() {
            self.hist.data = Some(ops::histogram(&d.img, region));
            self.hist.key = Some(key);
        }
        let data = self.hist.data.unwrap();
        use crate::dialog_kit::{self as kit, DialogWindow};
        let (mut channel, mut log) = (self.hist.channel, self.hist.log);
        let colours = [
            egui::Color32::from_rgb(226, 74, 70),
            egui::Color32::from_rgb(84, 190, 90),
            egui::Color32::from_rgb(86, 132, 235),
            egui::Color32::from_gray(170),
        ];
        // the plot takes what the picture area leaves (header, controls, axis and the table of numbers are fixed parts)
        let rows = if channel == 0 { 4.0 } else { 1.0 };
        let plot_h = (kit::workspace(ctx).height()
            - 16.0
            - 37.0
            - 12.0
            - 34.0
            - 22.0
            - 24.0
            - rows * 24.0
            - 14.0
            - if self.sel_rect_px().is_some() {
                22.0
            } else {
                0.0
            })
        .clamp(80.0, 190.0);
        let shown = DialogWindow::tool("Histogram")
            .width(540.0)
            .scroll(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let _ = kit::segmented(
                        ui,
                        &mut channel,
                        &["All colours", "Red", "Green", "Blue", "Brightness"],
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.checkbox(&mut log, crate::i18n::tr("Logarithmic"));
                    });
                });
                // the plot: a dark surface, grid lines every quarter, the three channels drawn over each other
                let plot_w = ui.available_width();
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(plot_w, plot_h), egui::Sense::hover());
                let p = ui.painter_at(rect.expand(1.0));
                p.rect_filled(rect, 4.0, kit::recess());
                for q in 1..4 {
                    let x = rect.min.x + rect.width() * q as f32 / 4.0;
                    p.line_segment(
                        [egui::pos2(x, rect.min.y), egui::pos2(x, rect.max.y)],
                        egui::Stroke::new(1.0, crate::theme::pal().sep),
                    );
                }
                for q in 1..4 {
                    let y = rect.min.y + rect.height() * q as f32 / 4.0;
                    p.line_segment(
                        [egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)],
                        egui::Stroke::new(1.0, crate::theme::pal().sep.gamma_multiply(0.55)),
                    );
                }
                let alpha = |c: egui::Color32, a: u8| {
                    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
                };
                let series: Vec<(usize, egui::Color32)> = match channel {
                    0 => vec![
                        (0, alpha(colours[0], 150)),
                        (1, alpha(colours[1], 150)),
                        (2, alpha(colours[2], 150)),
                    ],
                    1 => vec![(0, colours[0])],
                    2 => vec![(1, colours[1])],
                    3 => vec![(2, colours[2])],
                    _ => vec![(3, colours[3])],
                };
                let scale = |c: u32| if log { (1.0 + c as f32).ln() } else { c as f32 };
                let max = series
                    .iter()
                    .flat_map(|(s, _)| data[*s].iter())
                    .map(|c| scale(*c))
                    .fold(1.0f32, f32::max);
                for (s, col) in &series {
                    for (i, c) in data[*s].iter().enumerate() {
                        let hgt = scale(*c) / max * (rect.height() - 4.0);
                        let (x0, x1) = (
                            rect.min.x + i as f32 * plot_w / 256.0,
                            rect.min.x + (i + 1) as f32 * plot_w / 256.0,
                        );
                        p.rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(x0, rect.max.y - hgt),
                                egui::pos2(x1, rect.max.y),
                            ),
                            0.0,
                            *col,
                        );
                    }
                }
                p.rect_stroke(
                    rect,
                    4.0,
                    egui::Stroke::new(1.0, crate::theme::pal().outline),
                    egui::StrokeKind::Inside,
                );
                // the value axis
                let axis = ui
                    .allocate_exact_size(egui::vec2(plot_w, 14.0), egui::Sense::hover())
                    .0;
                for (k, v) in [0, 64, 128, 192, 255].iter().enumerate() {
                    let x = axis.min.x + axis.width() * k as f32 / 4.0;
                    let (align, x) = match k {
                        0 => (egui::Align2::LEFT_CENTER, axis.min.x),
                        4 => (egui::Align2::RIGHT_CENTER, axis.max.x),
                        _ => (egui::Align2::CENTER_CENTER, x),
                    };
                    ui.painter().text(
                        egui::pos2(x, axis.center().y),
                        align,
                        v.to_string(),
                        egui::FontId::proportional(kit::tokens::SMALL_SIZE - 1.0),
                        kit::muted(),
                    );
                }
                ui.add_space(4.0);
                // the statistics: names with the channel colour, numbers aligned to the right
                egui::Grid::new("histstats")
                    .num_columns(6)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("");
                        for h in ["Pixels", "Mean", "Std. dev.", "Median", "Min / Max"] {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(crate::i18n::tr(h)).color(kit::muted()),
                                    )
                                },
                            );
                        }
                        ui.end_row();
                        let rows: Vec<(&str, usize)> = match channel {
                            0 => vec![("Red", 0), ("Green", 1), ("Blue", 2), ("Brightness", 3)],
                            1 => vec![("Red", 0)],
                            2 => vec![("Green", 1)],
                            3 => vec![("Blue", 2)],
                            _ => vec![("Brightness", 3)],
                        };
                        for (n, s) in rows {
                            let st = ops::hist_stats(&data[s]);
                            ui.horizontal(|ui| {
                                let (dot, _) = ui.allocate_exact_size(
                                    egui::vec2(10.0, 10.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(dot, 2.0, colours[s]);
                                ui.label(crate::i18n::tr(n));
                            });
                            for text in [
                                st.count.to_string(),
                                format!("{:.2}", st.mean),
                                format!("{:.2}", st.std_dev),
                                st.median.to_string(),
                                format!("{} / {}", st.min, st.max),
                            ] {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| ui.label(text),
                                );
                            }
                            ui.end_row();
                        }
                    });
                if region.is_some() {
                    kit::hint(ui, "Of the selected area.");
                }
                ui.add_space(2.0);
            });
        let open = !shown.closed;
        self.hist.channel = channel;
        self.hist.log = log;
        self.hist.open = open;
    }
}
