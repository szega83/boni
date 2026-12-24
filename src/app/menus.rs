//! The menu bar: the File, Edit, Image, Effects, Options, View and Help menus.

use super::*;

/// A menu entry with its shortcut text; clicking it queues the action and closes the menu.
pub(crate) fn item(
    ui: &mut egui::Ui,
    actions: &mut Vec<Action>,
    label: &str,
    sc: &str,
    a: Action,
    enabled: bool,
) {
    let mut b = egui::Button::new(i18n::tr(label));
    if !sc.is_empty() {
        b = b.shortcut_text(sc);
    }
    if ui.add_enabled(enabled, b).clicked() {
        actions.push(a);
        ui.close();
    }
}
pub(crate) fn todo(ui: &mut egui::Ui, label: &str, sc: &str) {
    let mut b = egui::Button::new(format!("(X) {}", i18n::tr(label)));
    if !sc.is_empty() {
        b = b.shortcut_text(sc);
    }
    ui.add_enabled(false, b);
}

impl App {
    pub(crate) fn menus(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let has = self.doc.is_some();
        crate::theme::menu_button(ui, i18n::tr("File"), |ui| self.menu_file(ui, actions, has));
        crate::theme::menu_button(ui, i18n::tr("Edit"), |ui| self.edit_menu(ui, actions, has));
        crate::theme::menu_button(ui, i18n::tr("Image"), |ui| {
            self.menu_image(ui, actions, has)
        });
        // Effects: a menu of its own next to Image (Effects browser, Blur, Emboss, Oil Paint, Edge Detection, Median Filter, Explosion, Pixelize, Rain Drops, 3D Button, Sepia, Swap Colors, Stained Glass, Skew/Shear, Tilt-Shift and Speech Bubbles work; the other entries are not built yet)
        crate::theme::menu_button(ui, i18n::tr("Effects"), |ui| {
            self.menu_effects(ui, actions, has)
        });
        crate::theme::menu_button(ui, i18n::tr("Options"), |ui| self.menu_options(ui, actions));
        crate::theme::menu_button(ui, i18n::tr("View"), |ui| self.menu_view(ui, actions, has));
        crate::theme::menu_button(ui, i18n::tr("Help"), |ui| self.menu_help(ui, actions));
    }

    pub(crate) fn menu_file(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, has: bool) {
        item(ui, actions, "Open...", "O", Action::Open, true);
        item(ui, actions, "Reopen", "Shift+R", Action::Reopen, has);
        crate::theme::menu_button(ui, i18n::tr("Open Recent files"), |ui| {
            let recent = self.s.recent.clone();
            if recent.is_empty() {
                ui.add_enabled(false, egui::Button::new(crate::i18n::tr("(empty)")));
            }
            for r in recent {
                let name = r
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                if ui
                    .button(name)
                    .on_hover_text(r.display().to_string())
                    .clicked()
                {
                    self.thumbs_mode = false;
                    self.open_path(&r);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(i18n::tr("Clear Recent files")).clicked() {
                self.s.recent.clear();
                ui.close();
            }
        });
        crate::theme::menu_button(ui, i18n::tr("Open Recent saved files"), |ui| {
            let saved = self.s.recent_saved.clone();
            if saved.is_empty() {
                ui.add_enabled(false, egui::Button::new(crate::i18n::tr("(empty)")));
            }
            for r in saved {
                // the whole path is shown in the list
                if ui.button(r.display().to_string()).clicked() {
                    self.thumbs_mode = false;
                    self.open_path(&r);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(i18n::tr("Clear Recent files")).clicked() {
                self.s.recent_saved.clear();
                ui.close();
            }
        });
        ui.separator();
        item(ui, actions, "Thumbnails", "T", Action::Thumbnails, true);
        item(ui, actions, "Slideshow", "W", Action::Slideshow, true);
        item(
            ui,
            actions,
            "Batch Conversion/Rename...",
            "B",
            Action::Batch,
            true,
        );
        item(
            ui,
            actions,
            "Search files...",
            "Ctrl+F",
            Action::Search,
            true,
        );
        ui.separator();
        item(ui, actions, "Rename File...", "F2", Action::Rename, has);
        item(ui, actions, "Move File...", "F7", Action::MoveFile, has);
        item(ui, actions, "Copy File...", "F8", Action::CopyFile, has);
        item(ui, actions, "Delete File", "Del", Action::Delete, has);
        ui.separator();
        item(
            ui,
            actions,
            "Save (original folder)",
            "Ctrl+S",
            Action::Save,
            has,
        );
        item(ui, actions, "Save as...", "S", Action::SaveAs, has);
        item(ui, actions, "Compare images...", "", Action::Compare, true);
        ui.separator();
        item(ui, actions, "Exit", "Esc", Action::Exit, true);
    }

    pub(crate) fn menu_image(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, has: bool) {
        item(ui, actions, "Information...", "I", Action::Info, has);
        ui.separator();
        item(
            ui,
            actions,
            "Create New (empty) image...",
            "Shift+N",
            Action::NewImage,
            true,
        );
        item(
            ui,
            actions,
            "Merge images (Simple Panorama image)...",
            "",
            Action::Panorama,
            true,
        );
        ui.separator();
        item(
            ui,
            actions,
            "Rotate Left (counter-clockwise)",
            "L",
            Action::RotL,
            has,
        );
        item(
            ui,
            actions,
            "Rotate Right (clockwise)",
            "R",
            Action::RotR,
            has,
        );
        item(
            ui,
            actions,
            "Custom/Fine rotation...",
            "Ctrl+U",
            Action::FineRotate,
            has,
        );
        item(ui, actions, "Vertical Flip", "V", Action::FlipV, has);
        item(ui, actions, "Horizontal Flip", "H", Action::FlipH, has);
        ui.separator();
        item(
            ui,
            actions,
            "Resize/Resample...",
            "Ctrl+R",
            Action::Resize,
            has,
        );
        item(
            ui,
            actions,
            "Change canvas size...",
            "Shift+V",
            Action::CanvasSize,
            has,
        );
        item(
            ui,
            actions,
            "Add Shadow, Shapes, Rounded corners...",
            "",
            Action::ShapeDlg,
            has,
        );
        item(
            ui,
            actions,
            "Add Hexagon/Star/Heart...",
            "",
            Action::ShapeHexStar,
            has,
        );
        item(
            ui,
            actions,
            "Add border/frame...",
            "Ctrl+D",
            Action::Frame,
            has,
        );
        ui.separator();
        item(
            ui,
            actions,
            "Increase colour depth...",
            "",
            Action::IncreaseDepth,
            has,
        );
        item(
            ui,
            actions,
            "Decrease colour depth...",
            "",
            Action::DecreaseDepth,
            has,
        );
        item(
            ui,
            actions,
            "Convert to greyscale",
            "Ctrl+G",
            Action::Gray,
            has,
        );
        crate::theme::menu_button(ui, i18n::tr("Show channel"), |ui| {
            item(ui, actions, "Red", "", Action::ShowChannel(0), has);
            item(ui, actions, "Green", "", Action::ShowChannel(1), has);
            item(ui, actions, "Blue", "", Action::ShowChannel(2), has);
            item(ui, actions, "Alpha", "", Action::ShowChannel(3), has);
        });
        crate::theme::menu_button(ui, i18n::tr("Negative (invert image)"), |ui| {
            item(
                ui,
                actions,
                "All channels",
                "Ctrl+Shift+N",
                Action::Negative,
                has,
            );
            item(ui, actions, "Red channel", "", Action::NegChannel(1), has);
            item(ui, actions, "Green channel", "", Action::NegChannel(2), has);
            item(ui, actions, "Blue channel", "", Action::NegChannel(3), has);
        });
        ui.separator();
        item(
            ui,
            actions,
            "Colour corrections...",
            "Shift+G",
            Action::ColorCorr,
            has,
        );
        item(
            ui,
            actions,
            "Edit or set alpha/transparency colour...",
            "",
            Action::AlphaDlg,
            has,
        );
        item(
            ui,
            actions,
            "Histogram...",
            "Shift+H",
            Action::Histogram,
            has,
        );
        item(
            ui,
            actions,
            "Replace colour...",
            "",
            Action::ReplaceColor,
            has,
        );
        item(
            ui,
            actions,
            "Create Tiled images...",
            "",
            Action::Tiles,
            has,
        );
        item(
            ui,
            actions,
            "Auto-adjust colours",
            "Shift+U",
            Action::AutoAdjust,
            has,
        );
        item(ui, actions, "Sharpen", "Shift+S", Action::Sharpen, has);
        item(
            ui,
            actions,
            "Red eye reduction (selection)",
            "Shift+Y",
            Action::RedEye,
            has && self.sel.is_some(),
        );
    }

    pub(crate) fn menu_effects(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, has: bool) {
        for (l, sc) in [
            ("Effects browser...", "Ctrl+E"),
            ("", ""),
            ("3D Button", ""),
            ("Blur", ""),
            ("Emboss", ""),
            ("Oil Paint", ""),
            ("Digital Paint", ""),
            ("Edge Detection", ""),
            ("Median Filter", ""),
            ("Explosion", ""),
            ("Pixelize", ""),
            ("Sepia", ""),
            ("Rain Drops", ""),
            ("Stained Glass effect...", ""),
            ("Skew/Shear image effect...", ""),
            ("Tilt-Shift effect...", ""),
            ("Insert Speech Bubbles/Balloons...", ""),
            ("", ""),
            ("Swap colours: RGB -> RBG", ""),
            ("Swap colours: RGB -> BGR", ""),
            ("Swap colours: RGB -> BRG", ""),
            ("Swap colours: RGB -> GRB", ""),
            ("Swap colours: RGB -> GBR", ""),
        ] {
            if l.is_empty() {
                ui.separator();
            } else if l == "Sepia" {
                item(ui, actions, "Sepia", "", Action::Sepia, has);
            } else if l == "Effects browser..." {
                item(
                    ui,
                    actions,
                    "Effects browser...",
                    "Ctrl+E",
                    Action::EffectsBrowser,
                    has,
                );
            } else if let Some(nr) = [
                ("Emboss", 5u8),
                ("Oil Paint", 6),
                ("Digital Paint", 49),
                ("Edge Detection", 7),
                ("Median Filter", 8),
                ("Explosion", 9),
                ("Pixelize", 10),
                ("Rain Drops", 17),
                ("3D Button", 19),
            ]
            .iter()
            .find(|(n, _)| *n == l)
            .map(|x| x.1)
            {
                item(ui, actions, l, "", Action::Effect(nr), has);
            } else if let Some(a) = [
                ("Stained Glass effect...", Action::StainedGlass),
                ("Skew/Shear image effect...", Action::SkewShear),
                ("Tilt-Shift effect...", Action::TiltShift),
                ("Insert Speech Bubbles/Balloons...", Action::SpeechBubble),
            ]
            .iter()
            .find(|(n, _)| *n == l)
            .map(|x| x.1)
            {
                item(ui, actions, l, "", a, has);
            } else if let Some(m) = ["RBG", "BGR", "BRG", "GRB", "GBR"]
                .iter()
                .position(|n| l.ends_with(&format!("-> {n}")))
            {
                item(ui, actions, l, "", Action::SwapColors(m as u8), has);
            } else if l == "Blur" {
                item(ui, actions, "Blur", "", Action::Blur, has);
            } else {
                todo(ui, l, sc);
            }
        }
    }

    pub(crate) fn menu_options(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        item(
            ui,
            actions,
            "Properties/Settings...",
            "P",
            Action::Properties,
            true,
        );
        ui.separator();
        crate::theme::menu_button(ui, i18n::tr("Theme"), |ui| {
            for (n, l) in [(0u8, "System default"), (1, "Light"), (2, "Dark")] {
                if ui.radio(self.s.theme == n, i18n::tr(l)).clicked() {
                    self.s.theme = n;
                    ui.ctx().set_theme(theme::preference(n));
                    self.s.save();
                    ui.close();
                }
            }
        });
        #[cfg(target_os = "linux")]
        if ui.checkbox(&mut self.s.linux_x11, i18n::tr("Keep the window's top left corner in place (X11, restart needed)")).on_hover_text(crate::i18n::tr("Wayland desktops re-centre a window whenever its size changes; X11 lets the program keep it where it is. Takes effect the next time the program starts.")).clicked() {
            self.s.save();
        }
        crate::theme::menu_button(ui, i18n::tr("Language"), |ui| {
            for l in i18n::available_languages() {
                if ui
                    .radio(self.s.language == l.code, l.name.clone())
                    .clicked()
                {
                    self.s.language = i18n::set_language(&l.code);
                    self.s.save();
                    ui.close();
                }
            }
            ui.separator();
            ui.scope(|ui| {
                ui.set_max_width(230.0);
                ui.label(egui::RichText::new(i18n::tr("More languages: put .lang files into a Languages folder next to the program.")).size(11.0).color(ui.visuals().weak_text_color()));
            });
        });
        item(
            ui,
            actions,
            "Set file associations...",
            "",
            Action::Associations,
            true,
        );
        item(
            ui,
            actions,
            "Show Fullscreen options...",
            "",
            Action::FullscreenOptions,
            true,
        );
        ui.separator();
        crate::theme::menu_button(ui, i18n::tr("Display options (window mode)"), |ui| {
            let cur = self.s.fit;
            for (m, l) in [
                (
                    FitMode::WindowToImage,
                    "Fit window to image (1:1, recommended)",
                ),
                (FitMode::AllToWindow, "Fit images to window"),
                (FitMode::BigToWindow, "Fit only big images to window"),
                (FitMode::Width, "Fit images to window width"),
                (FitMode::Height, "Fit images to window height"),
                (FitMode::SmallSide, "Fit small image side to window"),
                (FitMode::AllToDesktop, "Fit images to desktop"),
                (FitMode::BigToDesktop, "Fit only big images to desktop"),
            ] {
                if ui.radio(cur == m, i18n::tr(l)).clicked() {
                    actions.push(Action::Fit(m));
                    ui.close();
                }
            }
            todo(ui, "Fit images to desktop width", "");
            todo(ui, "Fit images to desktop height", "");
            todo(ui, "Fit small image side to desktop", "");
            if ui
                .radio(cur == FitMode::None, i18n::tr("Do not fit anything"))
                .clicked()
            {
                actions.push(Action::Fit(FitMode::None));
                ui.close();
            }
            ui.separator();
            ui.checkbox(
                &mut self.s.resample_fit,
                i18n::tr("Use Resample for fitting (better quality)"),
            );
            todo(ui, "Use Resample for zooming", "");
            todo(ui, "Apply sharpen after Resample", "");
            ui.checkbox(
                &mut self.s.center_small,
                i18n::tr("Centre (smaller) images in the window"),
            );
        });
        crate::theme::menu_button(ui, i18n::tr("Sort file list"), |ui| {
            let mut changed = false;
            for (m, l) in [
                (SortMode::Name, "by Name"),
                (SortMode::NaturalName, "by Name (natural/logic order)"),
                (SortMode::Date, "by Date"),
                (SortMode::Size, "by Size"),
                (SortMode::Extension, "by Extension (file type)"),
                (SortMode::NoSort, "No sort"),
            ] {
                if ui.radio_value(&mut self.s.sort, m, i18n::tr(l)).clicked() {
                    changed = true;
                }
            }
            ui.separator();
            if ui
                .checkbox(&mut self.s.sort_desc, i18n::tr("Descending"))
                .clicked()
            {
                changed = true;
            }
            if changed {
                self.resort();
                self.s.save();
            }
        });
    }

    pub(crate) fn menu_view(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, has: bool) {
        if ui
            .checkbox(&mut self.show_status, i18n::tr("Show/hide status bar"))
            .clicked()
        {
            ui.close();
        }
        if ui
            .checkbox(&mut self.show_toolbar, i18n::tr("Show/hide toolbar"))
            .clicked()
        {
            ui.close();
        }
        if ui
            .checkbox(&mut self.show_menu, i18n::tr("Show/hide menu bar"))
            .clicked()
        {
            ui.close();
        }
        if ui
            .checkbox(
                &mut self.show_caption.clone(),
                i18n::tr("Show/hide caption  (Alt+Shift+C)"),
            )
            .clicked()
        {
            actions.push(Action::ToggleCaption);
            ui.close();
        }
        ui.separator();
        item(
            ui,
            actions,
            "Full screen",
            "Enter",
            Action::Fullscreen,
            true,
        );
        ui.separator();
        item(
            ui,
            actions,
            "Next File in Folder/List",
            "Space",
            Action::Next,
            has,
        );
        item(
            ui,
            actions,
            "Previous File in Folder/List",
            "Backspace",
            Action::Prev,
            has,
        );
        item(
            ui,
            actions,
            "First File in Folder/List",
            "Ctrl+Home",
            Action::First,
            has,
        );
        item(
            ui,
            actions,
            "Last File in Folder/List",
            "Ctrl+End",
            Action::Last,
            has,
        );
        item(
            ui,
            actions,
            "Random File in Folder/List",
            "Ctrl+M",
            Action::Random,
            has,
        );
        item(ui, actions, "Refresh", "F5 or U", Action::Refresh, has);
        if ui
            .checkbox(
                &mut self.slideshow.is_some(),
                i18n::tr("Start/Stop automatic viewing  (Shift+A)"),
            )
            .clicked()
        {
            actions.push(Action::AutoView);
            ui.close();
        }
        ui.separator();
        item(ui, actions, "Zoom In", "+", Action::ZoomIn, has);
        item(ui, actions, "Zoom Out", "-", Action::ZoomOut, has);
        if ui
            .checkbox(&mut self.lock_zoom, i18n::tr("Lock Zoom  (Shift+L)"))
            .clicked()
        {
            ui.close();
        }
        if ui
            .checkbox(
                &mut self.lock_scroll.clone(),
                i18n::tr("Lock Scroll position  (Ctrl+Shift+K)"),
            )
            .clicked()
        {
            actions.push(Action::LockScroll);
            ui.close();
        }
        item(
            ui,
            actions,
            "Original size",
            "Ctrl+H",
            Action::OriginalSize,
            has,
        );
        ui.separator();
        let pages = self.doc.as_ref().map(|d| d.pages).unwrap_or(1);
        let multi = pages > 1;
        crate::theme::menu_button(ui, i18n::tr("Multipage images"), |ui| {
            item(
                ui,
                actions,
                "Next page",
                "Ctrl+PgDown",
                Action::NextPage,
                multi,
            );
            item(
                ui,
                actions,
                "Previous page",
                "Ctrl+PgUp",
                Action::PrevPage,
                multi,
            );
            item(
                ui,
                actions,
                "First page",
                "Shift+Home",
                Action::FirstPage,
                multi,
            );
            item(
                ui,
                actions,
                "Last page",
                "Shift+End",
                Action::LastPage,
                multi,
            );
            item(
                ui,
                actions,
                "Open page number...",
                "",
                Action::GotoPage,
                multi,
            );
            ui.separator();
            item(
                ui,
                actions,
                "Show page thumbnails...",
                "F10",
                Action::PageThumbs,
                multi,
            );
            if ui
                .checkbox(
                    &mut self.s.auto_page_thumbs.clone(),
                    i18n::tr("Auto-show page thumbnails"),
                )
                .clicked()
            {
                actions.push(Action::AutoPageThumbs);
                ui.close();
            }
        });
    }

    pub(crate) fn menu_help(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        item(ui, actions, "Boni Help", "F1", Action::Help, true);
        item(
            ui,
            actions,
            "Keyboard Shortcuts",
            "F11",
            Action::Shortcuts,
            true,
        );
        ui.separator();
        item(ui, actions, "About Boni...", "A", Action::About, true);
    }
}
