//! Batch settings, the action footer and the option windows.

use super::*;
use crate::dialog_kit::{self as kit, ButtonKind, DialogWindow, MessageKind};

impl Batch {
    /// The left side: the kind of work first, then only the settings that belong to it.
    pub(super) fn settings_panel(&mut self, ui: &mut egui::Ui, running: bool) {
        ui.add_enabled_ui(!running, |ui| {
            ui.add_space(4.0);
            let mut mode = match self.work {
                Work::Convert => 0,
                Work::Rename => 1,
                Work::ConvertRename => 2,
            };
            if kit::segmented(ui, &mut mode, &["Convert", "Rename", "Both"]) {
                self.work = [Work::Convert, Work::Rename, Work::ConvertRename][mode];
            }
            kit::hint(
                ui,
                match self.work {
                    Work::Convert => {
                        "Convert the files to another format (and resize them, if you like)."
                    }
                    Work::Rename => "Give the files new names (they keep their format).",
                    Work::ConvertRename => "Convert the files and give the result files new names.",
                },
            );
            if self.work != Work::Rename {
                self.convert_settings(ui);
            }
            if self.work != Work::Convert {
                self.rename_settings(ui);
            }
            self.output_settings(ui);
            kit::section(ui, "Options");
            ui.checkbox(
                &mut self.subfolders,
                crate::i18n::tr("Include subfolders (for \"Add all\" button; not remembered)"),
            );
            ui.checkbox(
                &mut self.show_preview,
                crate::i18n::tr("Show Preview image"),
            );
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut self.multithread,
                    crate::i18n::tr("Use multithreading, threads:"),
                );
                ui.add_enabled(
                    self.multithread,
                    egui::DragValue::new(&mut self.threads).range(2..=64),
                );
            });
        });
    }

    fn convert_settings(&mut self, ui: &mut egui::Ui) {
        ui.add_space(2.0);
        ui.label(crate::i18n::tr("Output format"));
        egui::ComboBox::from_id_salt("bfmt")
            .width(ui.available_width() - 8.0)
            .selected_text(FORMATS[self.format].0)
            .show_ui(ui, |ui| {
                for (i, f) in FORMATS.iter().enumerate() {
                    ui.selectable_value(&mut self.format, i, f.0);
                }
            });
        if kit::button(ui, "Format options", ButtonKind::Secondary, true).clicked() {
            self.show_fmt_opts = true;
        }
        ui.checkbox(
            &mut self.use_adv,
            crate::i18n::tr("Use advanced options (for bulk resizing...)"),
        );
        if kit::button(ui, "Advanced options", ButtonKind::Secondary, self.use_adv).clicked() {
            self.show_adv = true;
        }
    }

    fn rename_settings(&mut self, ui: &mut egui::Ui) {
        if self.work == Work::ConvertRename {
            kit::divider(ui);
        }
        ui.label(crate::i18n::tr("Name pattern:"));
        kit::text_input(
            ui,
            &mut self.pattern,
            ui.available_width() - 8.0,
            "image###",
        );
        if kit::button(ui, "Rename options", ButtonKind::Secondary, true).clicked() {
            self.show_ren_opts = true;
        }
        // a live preview of the first names, with a warning for names that are empty, already taken, or the same twice
        if !self.files.is_empty() {
            const SHOWN: usize = 3;
            let o = self.options_for(0, 500);
            let names: Vec<String> = o
                .files
                .iter()
                .enumerate()
                .map(|(i, src)| {
                    dest_for(&o, i, src)
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default()
                })
                .collect();
            let unique: std::collections::HashSet<&String> = names.iter().collect();
            let repeated = names.len() - unique.len();
            egui::Frame::new()
                .fill(kit::recess())
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(
                        egui::RichText::new(crate::i18n::tr("Preview of the new names"))
                            .size(kit::tokens::SMALL_SIZE)
                            .color(kit::muted()),
                    );
                    for (i, src) in o.files.iter().take(SHOWN).enumerate() {
                        let old = src
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let dest = dest_for(&o, i, src);
                        let new = &names[i];
                        let problem = if new.is_empty() || new.starts_with('.') && new.len() == 1 {
                            Some("Empty name")
                        } else if dest.exists()
                            && fileops::identity(&dest) != fileops::identity(src)
                        {
                            Some("Already exists")
                        } else {
                            None
                        };
                        let half = ((ui.available_width() - 22.0) / 2.0).max(40.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let cell = |ui: &mut egui::Ui, text: egui::RichText, tip: String| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(half, 18.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.add(egui::Label::new(text).truncate())
                                            .on_hover_text(tip);
                                    },
                                );
                            };
                            cell(
                                ui,
                                egui::RichText::new(&old).color(kit::muted()),
                                old.clone(),
                            );
                            ui.label(egui::RichText::new("\u{2192}").color(kit::muted()));
                            let ink = if problem.is_some() {
                                kit::warning()
                            } else {
                                crate::theme::pal().ink
                            };
                            cell(
                                ui,
                                egui::RichText::new(new).color(ink),
                                match problem {
                                    Some(p) => crate::i18n::tr(p),
                                    None => new.clone(),
                                },
                            );
                        });
                    }
                    if self.files.len() > SHOWN {
                        ui.label(
                            egui::RichText::new(crate::i18n::tr(&format!(
                                "Showing {} of {} files",
                                SHOWN,
                                self.files.len()
                            )))
                            .size(kit::tokens::SMALL_SIZE)
                            .color(kit::muted()),
                        );
                    }
                });
            if repeated > 0 {
                kit::message(
                    ui,
                    MessageKind::Warning,
                    &crate::i18n::tr(&format!("{} names in the list are used twice.", repeated)),
                );
            }
        }
    }

    fn output_settings(&mut self, ui: &mut egui::Ui) {
        kit::section(ui, "Output folder");
        if self.work == Work::Rename && self.ren_mode == RenMode::InPlace {
            kit::message(
                ui,
                MessageKind::Warning,
                "The files are renamed where they are; the output folder is not used.",
            );
            return;
        }
        kit::text_input(ui, &mut self.output, ui.available_width() - 8.0, "");
        kit::hint(ui, "Placeholders can be used, like $D.");
        ui.horizontal_wrapped(|ui| {
            if kit::button(ui, "Browse", ButtonKind::Secondary, true).clicked() {
                crate::filedlg::start(
                    ui.ctx(),
                    "batch_output",
                    crate::filedlg::Spec::new(crate::filedlg::Kind::Folder)
                        .dir(self.output.clone()),
                );
            }
            if kit::button(
                ui,
                "Use current ('Look in') folder",
                ButtonKind::Tertiary,
                true,
            )
            .clicked()
            {
                self.output = self.browse.display().to_string();
            }
        });
        if let Some(Some(d)) = crate::filedlg::poll_one("batch_output") {
            self.output = d.display().to_string();
        }
    }

    /// The picture of the first selected input file.
    pub(super) fn preview_box(&mut self, ui: &mut egui::Ui, height: f32) {
        if !self.show_preview {
            return;
        }
        kit::section(ui, "Preview");
        let size = egui::vec2(ui.available_width() - 8.0, height);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter().rect_filled(rect, 6.0, kit::recess());
        ui.painter().rect_stroke(
            rect,
            6.0,
            egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            egui::StrokeKind::Inside,
        );
        let sel = self
            .in_sel
            .iter()
            .min()
            .and_then(|i| self.files.get(*i))
            .cloned();
        let mut shown = false;
        if let (Some(p), Some(tc)) = (sel, self.thumbs.as_mut()) {
            if let Some(t) = tc.get(&p, size.x as u32 - 4, size.y as u32 - 4) {
                let r = egui::Rect::from_center_size(rect.center(), t.resolution_vec2());
                ui.painter().image(
                    t.id(),
                    r,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                shown = true;
            }
        }
        if !shown {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                crate::i18n::tr("Select an input file to see it here."),
                egui::FontId::proportional(kit::tokens::SMALL_SIZE + 0.5),
                kit::muted(),
            );
        }
    }

    /// The bar at the bottom of the window: what will happen, progress, and the actions. `close` is set by Close.
    pub(super) fn action_bar(
        &mut self,
        ui: &mut egui::Ui,
        running: bool,
        quality: u8,
        close: &mut bool,
    ) {
        let popup_open =
            self.show_adv || self.show_fmt_opts || self.show_ren_opts || self.report.is_some();
        ui.add_space(kit::m().footer_pad);
        ui.horizontal(|ui| {
            ui.set_min_height(kit::m().button_h);
            if self.work != Work::Convert
                && kit::button(
                    ui,
                    "Run test rename",
                    ButtonKind::Tertiary,
                    !self.files.is_empty() && !running,
                )
                .clicked()
            {
                self.test_rename(quality);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::button(
                    ui,
                    "Start batch",
                    ButtonKind::Primary,
                    !self.files.is_empty() && !running,
                )
                .clicked()
                {
                    self.start_batch(quality);
                }
                if kit::button(ui, "Close", ButtonKind::Secondary, true).clicked() {
                    *close = true;
                }
                self.status_line(ui);
            });
        });
        ui.add_space(kit::m().footer_pad);
        if !popup_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            *close = true;
        }
    }

    /// Text or progress in the middle of the action bar (laid out right to left, so it fills the space left of the buttons).
    fn status_line(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let Some(job) = self.job.clone() else {
                let text = match self.files.len() {
                    0 => crate::i18n::tr("No input files yet."),
                    n => crate::i18n::plural(n, "{} file ready", "{} files ready"),
                };
                ui.label(egui::RichText::new(text).color(kit::muted()));
                return;
            };
            let (done, total, errors, finished) = {
                let j = job.lock().unwrap();
                (j.done, j.total, j.errors, j.finished)
            };
            if !finished {
                ui.add(
                    egui::ProgressBar::new(if total > 0 {
                        done as f32 / total as f32
                    } else {
                        1.0
                    })
                    .desired_width(ui.available_width().min(260.0))
                    .text(format!("{done} / {total}")),
                );
            } else {
                ui.label(format!(
                    "{}, {}",
                    crate::i18n::plural(
                        done.saturating_sub(errors),
                        "{} file processed",
                        "{} files processed"
                    ),
                    crate::i18n::plural(errors, "{} error", "{} errors")
                ));
                if kit::button(ui, "Show details", ButtonKind::Tertiary, true).clicked() {
                    let log = job.lock().unwrap().log.clone();
                    self.report = Some(("Batch result".into(), log));
                }
            }
        });
    }

    pub(super) fn popups(&mut self, ctx: &egui::Context, quality: &mut u8) {
        if self.show_fmt_opts {
            let shown = DialogWindow::workspace("Format options")
                .width(380.0)
                .show(ctx, |ui| {
                    if FORMATS[self.format].1 == "jpg" {
                        kit::form(ui, "bfmtq", |f| {
                            f.slider("Save quality", quality, 1..=100, "", Some(80));
                        });
                    } else {
                        ui.label(crate::i18n::tr("This format has no extra options."));
                    }
                    kit::footer(ui, kit::Footer::new().primary("Done"))
                });
            self.show_fmt_opts = !(shown.closed || shown.inner == Some(kit::FooterAction::Primary));
        }
        if self.show_ren_opts {
            let h = kit::body_height(ctx, 120.0);
            let shown = DialogWindow::workspace("Rename options")
                .width(520.0)
                .show(ctx, |ui| {
                    kit::scroll_body(ui, h, |ui| self.rename_options(ui));
                    kit::footer(ui, kit::Footer::new().primary("Done"))
                });
            self.show_ren_opts = !(shown.closed || shown.inner == Some(kit::FooterAction::Primary));
        }
        if self.show_adv {
            let h = kit::body_height(ctx, 120.0);
            let shown = DialogWindow::workspace("Advanced options")
                .width(560.0)
                .show(ctx, |ui| {
                    kit::scroll_body(ui, h, |ui| self.advanced_options(ui));
                    kit::footer(ui, kit::Footer::new().primary("Done"))
                });
            self.show_adv = !(shown.closed || shown.inner == Some(kit::FooterAction::Primary));
        }
        if let Some((title, lines)) = self.report.clone() {
            let h = kit::body_height(ctx, 120.0);
            let shown = DialogWindow::workspace(&title)
                .width(620.0)
                .show(ctx, |ui| {
                    kit::scroll_body(ui, h.min(360.0), |ui| {
                        for l in &lines {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(l).size(kit::tokens::SMALL_SIZE + 0.5),
                                )
                                .wrap(),
                            );
                        }
                        if lines.is_empty() {
                            kit::empty_state(ui, "(nothing to report)", 80.0);
                        }
                    });
                    let mut f = kit::Footer::new().primary("Close");
                    if !lines.is_empty() {
                        f = f.utility("Copy");
                    }
                    let a = kit::footer(ui, f);
                    if a == kit::FooterAction::Utility {
                        ui.ctx().copy_text(lines.join("\n"));
                    }
                    a
                });
            if shown.closed || shown.inner == Some(kit::FooterAction::Primary) {
                self.report = None;
            }
        }
    }

    fn rename_options(&mut self, ui: &mut egui::Ui) {
        kit::section(ui, "Name");
        kit::hint(
            ui,
            "$N = old file name, without extension\n$D = name of the input folder\n#  = one digit of the counter (## = two digits ...)",
        );
        kit::form(ui, "brename", |f| {
            f.number("Start counter:", &mut self.start, 0..=99_999_999, "");
            f.number("Increment:", &mut self.incr, 1..=100_000, "");
        });
        kit::section(ui, "What happens to the files");
        ui.radio_value(
            &mut self.ren_mode,
            RenMode::Copy,
            crate::i18n::tr("Copy the originals to the output folder (recommended)"),
        );
        ui.radio_value(
            &mut self.ren_mode,
            RenMode::Move,
            crate::i18n::tr("Move the originals to the output folder"),
        );
        ui.radio_value(
            &mut self.ren_mode,
            RenMode::InPlace,
            crate::i18n::tr("Rename the original files (they are not kept)"),
        );
        kit::section(ui, "If the new name already exists");
        ui.radio_value(
            &mut self.conflict,
            Conflict::Error,
            crate::i18n::tr("Do not rename (report an error)"),
        );
        ui.radio_value(
            &mut self.conflict,
            Conflict::Duplicate,
            crate::i18n::tr("Add a number to the name (1), (2) ..."),
        );
        ui.radio_value(
            &mut self.conflict,
            Conflict::Overwrite,
            crate::i18n::tr("Overwrite existing files (the old files are lost)"),
        );
        if self.conflict == Conflict::Overwrite || self.ren_mode == RenMode::InPlace {
            kit::message(
                ui,
                MessageKind::Warning,
                "These choices can change or replace your original files.",
            );
        }
        kit::section(ui, "Search and replace in the new name");
        for (i, (s, r)) in self.search.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}.", i + 1));
                kit::text_input(ui, s, 170.0, "search");
                ui.label("\u{2192}");
                kit::text_input(ui, r, 170.0, "replace");
            });
        }
    }

    fn advanced_options(&mut self, ui: &mut egui::Ui) {
        let a = &mut self.adv;
        kit::section(ui, "Resize");
        ui.radio_value(
            &mut a.resize,
            ResizeMode::None,
            crate::i18n::tr("No resize"),
        );
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut a.resize,
                ResizeMode::Percent,
                crate::i18n::tr("Set new size as percentage of original:"),
            );
            kit::number_field(ui, &mut a.percent, 1.0..=1000.0, "%");
        });
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut a.resize,
                ResizeMode::Size,
                crate::i18n::tr("Set new size:"),
            );
            kit::number_field(ui, &mut a.w, 1..=30000, "px");
            ui.label("\u{00D7}");
            kit::number_field(ui, &mut a.h, 1..=30000, "px");
            ui.checkbox(&mut a.keep, crate::i18n::tr("Preserve aspect ratio"));
        });
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut a.resize,
                ResizeMode::LongSide,
                crate::i18n::tr("Set long side to:"),
            );
            ui.radio_value(
                &mut a.resize,
                ResizeMode::ShortSide,
                crate::i18n::tr("Set short side to:"),
            );
            kit::number_field(ui, &mut a.side, 1..=30000, "px");
        });
        ui.checkbox(
            &mut a.no_enlarge,
            crate::i18n::tr("Don't enlarge smaller images"),
        );
        ui.checkbox(
            &mut a.no_shrink,
            crate::i18n::tr("Don't shrink bigger images"),
        );
        kit::section(ui, "Rotate and flip");
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Rotate:"));
            ui.radio_value(&mut a.rot, 0, crate::i18n::tr("none"));
            ui.radio_value(&mut a.rot, 1, crate::i18n::tr("left"));
            ui.radio_value(&mut a.rot, 2, crate::i18n::tr("right"));
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut a.flip_h, crate::i18n::tr("Horizontal flip"));
            ui.checkbox(&mut a.flip_v, crate::i18n::tr("Vertical flip"));
        });
        kit::section(ui, "Colours");
        ui.horizontal(|ui| {
            ui.checkbox(&mut a.gray, crate::i18n::tr("Convert to greyscale"));
            ui.checkbox(&mut a.negative, crate::i18n::tr("Negative"));
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut a.auto_adjust, crate::i18n::tr("Auto-adjust colours"));
            ui.checkbox(&mut a.sharpen, crate::i18n::tr("Sharpen"));
        });
        kit::form(ui, "badv", |f| {
            f.slider(
                "Brightness",
                &mut a.color.brightness,
                -255.0..=255.0,
                "",
                Some(0.0),
            );
            f.slider(
                "Contrast",
                &mut a.color.contrast,
                -100.0..=100.0,
                "",
                Some(0.0),
            );
            f.slider("Gamma", &mut a.color.gamma, 0.1..=5.0, "", Some(1.0));
            f.slider(
                "Saturation",
                &mut a.color.saturation,
                -100.0..=100.0,
                "",
                Some(0.0),
            );
        });
    }
}
