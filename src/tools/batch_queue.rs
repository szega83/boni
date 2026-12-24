//! Input browser and queue management for batch conversion.

use super::*;

impl Batch {
    pub(super) fn right_side(&mut self, ui: &mut egui::Ui) {
        use crate::dialog_kit::{self as kit, ButtonKind};
        let frame = |ui: &egui::Ui| {
            egui::Frame::NONE
                .fill(kit::recess())
                .corner_radius(egui::CornerRadius::same(6))
                .stroke(egui::Stroke::new(
                    1.0,
                    ui.visuals().widgets.noninteractive.bg_stroke.color,
                ))
        };
        ui.add_space(4.0);
        kit::section(ui, "Choose files");
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Look in:"));
            let mut path = self.browse.display().to_string();
            let r = kit::text_input(ui, &mut path, (ui.available_width() - 44.0).max(80.0), "");
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let p = PathBuf::from(&path);
                if p.is_dir() {
                    self.browse = p;
                    self.refresh_entries();
                }
            }
            if ui
                .add(egui::Button::new("\u{2B06}").min_size(egui::vec2(28.0, 28.0)))
                .on_hover_text(crate::i18n::tr("Up one level"))
                .clicked()
            {
                if let Some(parent) = self.browse.parent() {
                    self.browse = parent.to_path_buf();
                    self.refresh_entries();
                }
            }
        });
        // folder / file list
        let mut enter: Option<PathBuf> = None;
        let mut add_now: Option<PathBuf> = None;
        let list_h = (ui.available_height() * 0.38).clamp(110.0, 300.0);
        frame(ui).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("brow")
                .max_height(list_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_height(list_h);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (i, (p, is_dir)) in self.entries.iter().enumerate() {
                        let name = p
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let label = if *is_dir {
                            format!("\u{1F4C1} {name}")
                        } else {
                            name
                        };
                        let r = kit::list_row(ui, self.br_sel.contains(&i), &label, "");
                        if r.clicked() {
                            let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                            if !ctrl {
                                self.br_sel.clear();
                            }
                            if !self.br_sel.insert(i) && ctrl {
                                self.br_sel.remove(&i);
                            }
                        }
                        if r.double_clicked() {
                            if *is_dir {
                                enter = Some(p.clone());
                            } else {
                                add_now = Some(p.clone());
                            }
                        }
                    }
                    if self.entries.is_empty() {
                        kit::empty_state(ui, "This folder has no pictures.", 60.0);
                    }
                });
        });
        if let Some(d) = enter {
            self.browse = d;
            self.refresh_entries();
        }
        if let Some(p) = add_now {
            self.add_files(vec![p]);
        }
        ui.horizontal(|ui| {
            if kit::button(ui, "Add", ButtonKind::Secondary, true).clicked() {
                let list: Vec<PathBuf> = self
                    .br_sel
                    .iter()
                    .filter_map(|i| self.entries.get(*i))
                    .filter(|e| !e.1)
                    .map(|e| e.0.clone())
                    .collect();
                let mut dirs: Vec<PathBuf> = self
                    .br_sel
                    .iter()
                    .filter_map(|i| self.entries.get(*i))
                    .filter(|e| e.1)
                    .map(|e| e.0.clone())
                    .collect();
                let mut all = list;
                for d in dirs.drain(..) {
                    Self::collect_dir(&d, self.subfolders, &mut all);
                }
                self.add_files(all);
            }
            if kit::button(ui, "Add all", ButtonKind::Secondary, true).clicked() {
                let mut all = vec![];
                let dir = self.browse.clone();
                Self::collect_dir(&dir, self.subfolders, &mut all);
                self.add_files(all);
            }
            ui.label(
                egui::RichText::new(crate::i18n::tr("Common graphic files"))
                    .size(kit::tokens::SMALL_SIZE)
                    .color(kit::muted()),
            )
            .on_hover_text(crate::i18n::tr(
                "Only pictures the program can open are listed.",
            ));
        });
        kit::section(ui, "Input files");
        let has = !self.files.is_empty();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                egui::RichText::new(if has {
                    crate::i18n::plural(self.files.len(), "{} file", "{} files")
                } else {
                    crate::i18n::tr("No files yet")
                })
                .size(kit::tokens::SMALL_SIZE + 0.5)
                .color(kit::muted()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::button(ui, "Save as TXT", ButtonKind::Tertiary, has).clicked() {
                    crate::filedlg::start(
                        ui.ctx(),
                        "batch_save_txt",
                        crate::filedlg::Spec::new(crate::filedlg::Kind::Save)
                            .filter("Text", &["txt"])
                            .name("batch_files.txt"),
                    );
                }
                if kit::button(ui, "Load TXT", ButtonKind::Tertiary, true).clicked() {
                    crate::filedlg::start(
                        ui.ctx(),
                        "batch_load_txt",
                        crate::filedlg::Spec::new(crate::filedlg::Kind::File)
                            .filter("Text", &["txt"]),
                    );
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let has = !self.files.is_empty();
            let sel = !self.in_sel.is_empty();
            if kit::button(ui, "Remove", ButtonKind::Tertiary, sel).clicked() {
                let sel = self.in_sel.clone();
                let mut i = 0;
                self.files.retain(|_| {
                    let keep = !sel.contains(&i);
                    i += 1;
                    keep
                });
                self.in_sel.clear();
            }
            if kit::button(ui, "Remove all", ButtonKind::Tertiary, has).clicked() {
                self.files.clear();
                self.in_sel.clear();
            }
            if kit::button(ui, "Move up", ButtonKind::Tertiary, sel).clicked() {
                self.move_selected(-1);
            }
            if kit::button(ui, "Move down", ButtonKind::Tertiary, sel).clicked() {
                self.move_selected(1);
            }
            if kit::button(ui, "Sort files", ButtonKind::Tertiary, has).clicked() {
                self.files.sort_by(|a, b| {
                    natural_cmp(
                        &a.to_string_lossy().to_lowercase(),
                        &b.to_string_lossy().to_lowercase(),
                    )
                });
                self.in_sel.clear();
            }
        });
        if let Some(Some(p)) = crate::filedlg::poll_one("batch_load_txt") {
            if let Ok(t) = std::fs::read_to_string(p) {
                let list = t
                    .lines()
                    .map(|l| PathBuf::from(l.trim()))
                    .filter(|p| p.is_file())
                    .collect();
                self.add_files(list);
            }
        }
        if let Some(Some(p)) = crate::filedlg::poll_one("batch_save_txt") {
            let t: Vec<String> = self.files.iter().map(|f| f.display().to_string()).collect();
            let _ = std::fs::write(p, t.join("\n"));
        }
        frame(ui).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("infiles")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_min_height(ui.available_height());
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (i, p) in self.files.iter().enumerate() {
                        let name = p
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| p.display().to_string());
                        let folder = p
                            .parent()
                            .map(|d| d.display().to_string())
                            .unwrap_or_default();
                        let r = kit::list_row(ui, self.in_sel.contains(&i), &name, &folder);
                        if r.clicked() {
                            let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                            if !ctrl {
                                self.in_sel.clear();
                            }
                            if !self.in_sel.insert(i) && ctrl {
                                self.in_sel.remove(&i);
                            }
                        }
                    }
                    if self.files.is_empty() {
                        kit::empty_state(ui, "Choose pictures above and press Add.", 80.0);
                    }
                });
        });
    }

    fn move_selected(&mut self, dir: i32) {
        let mut sel: Vec<usize> = self.in_sel.iter().copied().collect();
        sel.sort();
        if dir > 0 {
            sel.reverse();
        }
        let mut new_sel = HashSet::new();
        for i in sel {
            let j = i as i32 + dir;
            if j < 0 || j as usize >= self.files.len() || new_sel.contains(&(j as usize)) {
                new_sel.insert(i);
                continue;
            }
            self.files.swap(i, j as usize);
            new_sel.insert(j as usize);
        }
        self.in_sel = new_sel;
    }
}
