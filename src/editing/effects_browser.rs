//! Effects browser sidebar and controls for the selected effect.

use super::*;

impl ImgDlg {
    /// The Effects browser as a vertical bar: the header with the OK / Cancel buttons, the effects grouped by type
    /// (the chosen row is highlighted as a whole) and the settings of the chosen one. Returns 0 = still open,
    /// 1 = OK, 2 = cancelled.
    pub fn browser_ui(&mut self, ui: &mut egui::Ui) -> i32 {
        let ImgDlg::Browser {
            sel, vals, cartoon, ..
        } = self
        else {
            return 0;
        };
        let tr = i18n::tr;
        let mut result = 0;
        let pal = crate::theme::pal();
        // header: the title on the left, OK (the main action) and Cancel on the right
        // (a row of fixed height, so that the title and the buttons sit in the middle between the top and the line)
        crate::theme::panel_header(ui, |ui| {
            ui.label(egui::RichText::new(tr("Effects")).strong().size(16.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let cancel = egui::Button::new(tr("Cancel"))
                    .fill(egui::Color32::TRANSPARENT)
                    .stroke(egui::Stroke::new(
                        1.0,
                        ui.visuals().widgets.inactive.bg_stroke.color,
                    ))
                    .min_size(egui::vec2(60.0, 28.0));
                if ui.add(cancel).clicked() {
                    result = 2;
                }
                let ok = egui::Button::new(
                    egui::RichText::new(tr("Apply"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(pal.primary)
                .stroke(egui::Stroke::NONE)
                .min_size(egui::vec2(60.0, 28.0));
                if ui.add_enabled(effects::available(*sel), ok).clicked() {
                    result = 1;
                }
            });
        });
        // the settings of the chosen effect stay pinned below the list, whatever the list shows
        egui::Panel::bottom("fx_settings")
            .resizable(false)
            .show_separator_line(true)
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 0,
                right: 0,
                top: 6,
                bottom: 8,
            }))
            .show(ui, |ui| {
                ui.add_space(2.0);
                ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(60.0);
                if !effects::available(*sel) {
                    ui.label(crate::i18n::tr("Not built yet."));
                } else if *sel == 48 {
                    let tr = i18n::tr;
                    ui.label(format!("{}:", tr("Smoothing")));
                    crate::theme::slider(
                        ui,
                        crate::theme::Slider::new(&mut cartoon.smoothing, 0..=10),
                    );
                    ui.label(format!("{}:", tr("Colour levels")));
                    crate::theme::slider(
                        ui,
                        crate::theme::Slider::new(&mut cartoon.levels, 3..=32),
                    );
                    ui.label(format!("{}:", tr("Outlines")));
                    crate::theme::slider(
                        ui,
                        crate::theme::Slider::new(&mut cartoon.outline, 0..=100),
                    );
                } else if let Some((lo, hi, _)) = effects::amount_range(*sel) {
                    let (n1, n2) = effects::slider_names(*sel);
                    ui.label(format!("{}:", crate::i18n::tr(n1)));
                    crate::theme::slider(
                        ui,
                        crate::theme::Slider::new(&mut vals[*sel][0], lo..=hi),
                    );
                    if let Some((lo2, hi2, _)) = effects::second_range(*sel) {
                        ui.label(format!("{}:", crate::i18n::tr(n2)));
                        crate::theme::slider(
                            ui,
                            crate::theme::Slider::new(&mut vals[*sel][1], lo2..=hi2),
                        );
                    }
                    if *sel == 8 {
                        vals[8][0] |= 1; // the window size is odd
                    }
                    if matches!(*sel, 4 | 44 | 45) {
                        ui.label(
                            egui::RichText::new(crate::i18n::tr("(estimated, not an exact copy)"))
                                .size(11.0)
                                .color(egui::Color32::GRAY),
                        );
                    }
                    if *sel == 9 {
                        ui.label(
                            egui::RichText::new(crate::i18n::tr(
                                "The original shuffles differently every time.",
                            ))
                            .size(11.0)
                            .color(egui::Color32::GRAY),
                        );
                    }
                } else {
                    ui.label(crate::i18n::tr("This effect has no settings."));
                }
            });
        // a small filter box above the list (the categories stay; empty groups are hidden while filtering)
        let filter_id = egui::Id::NULL.with("fx_filter");
        let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut filter)
                .hint_text(tr("Search effects"))
                .desired_width(ui.available_width())
                .margin(egui::vec2(6.0, 4.0)),
        );
        ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
        let needle = filter.trim().to_lowercase();
        ui.add_space(2.0);
        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical()
            .id_salt("fx_list")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut shown_groups = 0;
                for (group, members) in effects::CATEGORIES.iter() {
                    let members: Vec<usize> = members
                        .iter()
                        .copied()
                        .filter(|&nr| {
                            needle.is_empty()
                                || tr(effects::NAMES[nr - 1]).to_lowercase().contains(&needle)
                        })
                        .collect();
                    if members.is_empty() {
                        continue;
                    }
                    shown_groups += 1;
                    if shown_groups > 1 {
                        ui.add_space(6.0);
                    }
                    // the group heading: the small name, then a thin line to the edge, so that the groups stand apart
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(
                            egui::RichText::new(tr(group))
                                .size(11.0)
                                .strong()
                                .color(ui.visuals().weak_text_color()),
                        );
                        let (line, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 11.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().line_segment(
                            [
                                egui::pos2(line.left(), line.center().y),
                                egui::pos2(line.right(), line.center().y),
                            ],
                            egui::Stroke::new(1.0, pal.sep),
                        );
                    });
                    for &nr in members.iter() {
                        let name = effects::NAMES[nr - 1];
                        let (rect, resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 26.0),
                            egui::Sense::click(),
                        );
                        let selected = *sel == nr;
                        if selected {
                            ui.painter().rect_filled(rect, 6.0, pal.tool_fill);
                            ui.painter().rect_stroke(
                                rect,
                                6.0,
                                egui::Stroke::new(1.0, pal.tool_border),
                                egui::StrokeKind::Inside,
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, 6.0, pal.hover);
                        }
                        let mut color = if selected {
                            pal.ink
                        } else {
                            ui.visuals().text_color()
                        };
                        if !effects::available(nr) {
                            color = ui.visuals().weak_text_color();
                        }
                        let text = egui::RichText::new(tr(name)).color(color);
                        let text = if selected { text.strong() } else { text };
                        let galley = egui::WidgetText::from(text).into_galley(
                            ui,
                            Some(egui::TextWrapMode::Truncate),
                            rect.width() - 20.0,
                            egui::TextStyle::Body,
                        );
                        ui.painter().galley(
                            egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0),
                            galley,
                            color,
                        );
                        let resp = resp.on_hover_text(tr(name));
                        if resp.clicked() {
                            *sel = nr;
                        }
                        // bring the selected effect into view when the bar opens
                        let seen_key = egui::Id::NULL.with("effects_browser_seen");
                        if selected && ui.data(|d| d.get_temp::<usize>(seen_key)) != Some(nr) {
                            resp.scroll_to_me(Some(egui::Align::Center));
                            ui.data_mut(|d| d.insert_temp(seen_key, nr));
                        }
                    }
                }
                if shown_groups == 0 {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(tr("No matching effects"))
                            .color(ui.visuals().weak_text_color()),
                    );
                }
            });
        result
    }
}
