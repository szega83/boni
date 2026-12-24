//! The Edit menu.

use super::*;
use crate::edit::*;
use crate::paint::Tool;
use crate::sel::{Grid, SelShape};

impl App {
    pub(crate) fn edit_menu(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>, has: bool) {
        fn it(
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
        let has_sel = self.sel.is_some();
        crate::theme::menu_button(ui, i18n::tr("Favorite menus"), |ui| {
            let favs = self.favorites.clone();
            let mut any = false;
            for a in favs {
                if let Some(l) = action_label(a) {
                    any = true;
                    if ui.button(l).clicked() {
                        actions.push(a);
                        ui.close();
                    }
                }
            }
            if !any {
                ui.add_enabled(
                    false,
                    egui::Button::new(crate::i18n::tr("(commands you use appear here)")),
                );
            }
            ui.separator();
            if ui.button(i18n::tr("Clear Favorite menus")).clicked() {
                self.favorites.clear();
                ui.close();
            }
        });
        ui.separator();
        it(ui, actions, "Undo", "Ctrl+Z", Action::Undo, has);
        it(ui, actions, "Redo", "Ctrl+J", Action::Redo, has);
        ui.separator();
        if ui
            .checkbox(&mut self.paint.open, i18n::tr("Show Paint dialog   (F12)"))
            .clicked()
        {
            if self.paint.open && self.paint.tool == Tool::Select {
                self.paint.tool = Tool::Pencil;
            }
            ui.close();
        }
        ui.separator();
        it(
            ui,
            actions,
            "Create custom selection...",
            "Shift+C",
            Action::CustomSel,
            has,
        );
        crate::theme::menu_button(ui, i18n::tr("Create maximized selection (ratio:)"), |ui| {
            for (l, w, h) in RATIOS {
                it(ui, actions, l, "", Action::MaxRatio(w, h), has);
            }
            ui.separator();
            it(
                ui,
                actions,
                "Current custom selection",
                "",
                Action::MaxRatioCurrent,
                has_sel,
            );
        });
        it(
            ui,
            actions,
            "Restore last selection",
            "",
            Action::RestoreSel,
            has && self.last_sel.is_some(),
        );
        it(
            ui,
            actions,
            "Maximise and centre selection",
            "",
            Action::MaxCenterSel,
            has_sel,
        );
        if ui
            .checkbox(
                &mut self.invert_sel,
                i18n::tr("Use inverted selection (for effects in Image menu)"),
            )
            .clicked()
        {
            ui.close();
        }
        crate::theme::menu_button(ui, i18n::tr("Set selection shape and grid"), |ui| {
            ui.radio_value(
                &mut self.sel_shape,
                SelShape::Rect,
                i18n::tr("Rectangle selection (default)"),
            );
            ui.radio_value(
                &mut self.sel_shape,
                SelShape::Round,
                i18n::tr("Round selection"),
            );
            ui.radio_value(
                &mut self.sel_shape,
                SelShape::Free,
                i18n::tr("Freehand selection"),
            );
            ui.separator();
            ui.radio_value(&mut self.grid, Grid::None, i18n::tr("No grid"));
            ui.radio_value(&mut self.grid, Grid::Golden, i18n::tr("Golden Ratio grid"));
            ui.radio_value(&mut self.grid, Grid::Thirds, i18n::tr("Thirds grid"));
            ui.radio_value(&mut self.grid, Grid::Fourths, i18n::tr("Fourths grid"));
            ui.separator();
            ui.checkbox(&mut self.fixed_grid, i18n::tr("Show fixed grid"));
        });
        it(ui, actions, "Select all", "Ctrl+A", Action::SelectAll, has);
        ui.separator();
        it(
            ui,
            actions,
            "Insert text...",
            "Ctrl+T",
            Action::InsertText,
            has,
        );
        it(
            ui,
            actions,
            "Insert overlay/watermark colour/image...",
            "",
            Action::InsertOverlay,
            has,
        );
        ui.separator();
        it(
            ui,
            actions,
            "Cut - selection",
            "Ctrl+X",
            Action::Cut,
            has && has_sel,
        );
        it(
            ui,
            actions,
            "Cut - area outside of the selection",
            "",
            Action::CutOutside,
            has && has_sel,
        );
        crate::theme::menu_button(ui, i18n::tr("Remove/Insert Strip (uses selection)"), |ui| {
            it(
                ui,
                actions,
                "Remove horizontal strip (sel. height)",
                "",
                Action::StripRemoveH,
                has && has_sel,
            );
            it(
                ui,
                actions,
                "Remove vertical strip (sel. width)",
                "",
                Action::StripRemoveV,
                has && has_sel,
            );
            it(
                ui,
                actions,
                "Insert horizontal strip (sel. height)",
                "",
                Action::StripInsertH,
                has && has_sel,
            );
            it(
                ui,
                actions,
                "Insert vertical strip (sel. width)",
                "",
                Action::StripInsertV,
                has && has_sel,
            );
        });
        it(
            ui,
            actions,
            "Crop selection (Cut out)",
            "Ctrl+Y",
            Action::CropSel,
            has && has_sel,
        );
        it(
            ui,
            actions,
            "Auto-crop borders",
            "Ctrl+Shift+Y",
            Action::AutoCrop,
            has,
        );
        it(
            ui,
            actions,
            "Auto-crop borders - Show selection",
            "",
            Action::AutoCropShow,
            has,
        );
        it(
            ui,
            actions,
            "Crop visible image area (if scrollbars visible)",
            "",
            Action::CropVisible,
            has,
        );
        it(
            ui,
            actions,
            "Capture visible window area (incl. zoom)",
            "",
            Action::CaptureVisible,
            has,
        );
        ui.separator();
        it(ui, actions, "Copy", "Ctrl+C", Action::Copy, has);
        it(ui, actions, "Paste", "Ctrl+V", Action::Paste, true);
        crate::theme::menu_button(ui, i18n::tr("Paste Special (add on side)"), |ui| {
            it(
                ui,
                actions,
                "to Right",
                "",
                Action::PasteSpecial(ops::Side::Right),
                has,
            );
            it(
                ui,
                actions,
                "to Left",
                "",
                Action::PasteSpecial(ops::Side::Left),
                has,
            );
            it(
                ui,
                actions,
                "to Bottom",
                "",
                Action::PasteSpecial(ops::Side::Bottom),
                has,
            );
            it(
                ui,
                actions,
                "to Top",
                "",
                Action::PasteSpecial(ops::Side::Top),
                has,
            );
            ui.separator();
            it(
                ui,
                actions,
                "Change paste counter",
                "",
                Action::PasteCounter,
                true,
            );
        });
        ui.separator();
        it(
            ui,
            actions,
            "Delete (Clear display)",
            "D",
            Action::ClearDisplay,
            has,
        );
        it(
            ui,
            actions,
            "Clear Clipboard",
            "",
            Action::ClearClipboard,
            true,
        );
    }
}
