//! Toolbar buttons and zoom controls.

use super::*;

impl App {
    /// The tool bar: buttons for the common commands, the zoom box and the page buttons.
    pub(super) fn toolbar(
        &mut self,
        ui: &mut egui::Ui,
        actions: &mut Vec<Action>,
        controls_in_toolbar: bool,
    ) {
        use icons::{Icon, button, button_on, group_separator};
        enum Tb {
            /// icon, tip, command, enabled
            Btn(Icon, &'static str, Action, bool),
            /// a button that can be shown pressed: icon, tip, command, enabled, pressed
            Toggle(Icon, &'static str, Action, bool, bool),
            Sep,
            /// the zoom box with the zoom table
            ZoomBox,
        }
        let has = self.doc.is_some();
        let (page, pages) = self.page_now();
        // (the two page buttons turn the pages of a multipage picture - TIFF, GIF ...; on others they are greyed out)
        let (can_prev, can_next) = toolbar_page_buttons(page, pages);
        let (fx_open, paint_open) = (self.fx_open(), self.paint.open);
        let items = [
            Tb::Btn(Icon::Open, "Open (O)", Action::Open, true),
            Tb::Btn(Icon::Film, "Thumbnails (T)", Action::Thumbnails, true),
            Tb::Btn(Icon::Save, "Save as... (S)", Action::SaveAs, has),
            Tb::Btn(Icon::Delete, "Delete file (Del)", Action::Delete, has),
            Tb::Sep,
            Tb::Btn(
                Icon::Cut,
                "Cut selection (Ctrl+X)",
                Action::Cut,
                has && self.sel.is_some(),
            ),
            Tb::Btn(Icon::Copy, "Copy (Ctrl+C)", Action::Copy, has),
            Tb::Btn(Icon::Paste, "Paste (Ctrl+V)", Action::Paste, true),
            Tb::Sep,
            Tb::Btn(Icon::Undo, "Undo (Ctrl+Z)", Action::Undo, has),
            Tb::Btn(Icon::Info, "Image information (I)", Action::Info, has),
            Tb::Sep,
            Tb::Btn(Icon::Minus, "Zoom out (-)", Action::ZoomOut, has),
            Tb::ZoomBox,
            Tb::Btn(Icon::Plus, "Zoom in (+)", Action::ZoomIn, has),
            Tb::Sep,
            Tb::Btn(Icon::Left, "Previous file (Backspace)", Action::Prev, has),
            Tb::Btn(Icon::Right, "Next file (Space)", Action::Next, has),
            Tb::Sep,
            Tb::Btn(
                Icon::RotL,
                "Previous page (Ctrl+PgUp)",
                Action::PrevPage,
                has && can_prev,
            ),
            Tb::Btn(
                Icon::RotR,
                "Next page (Ctrl+PgDown)",
                Action::NextPage,
                has && can_next,
            ),
            Tb::Sep,
            Tb::Btn(
                Icon::Tools,
                "Properties / Settings (P)",
                Action::Properties,
                true,
            ),
            Tb::Sep,
            Tb::Toggle(
                Icon::Effects,
                "Effects browser (Ctrl+E)",
                Action::EffectsBrowser,
                has || fx_open,
                fx_open,
            ),
            Tb::Toggle(
                Icon::Paint,
                "Show Paint tools (F12)",
                Action::Paint,
                true,
                paint_open,
            ),
        ];
        egui::Panel::top("toolbar")
            .frame(chrome_frame(egui::Margin::symmetric(8, 4)))
            .show(ui, |ui| {
                let row = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    for item in items {
                        match item {
                            Tb::Btn(icon, tip, a, enabled) => {
                                if button(ui, icon, tip, enabled) {
                                    actions.push(a);
                                }
                            }
                            Tb::Toggle(icon, tip, a, enabled, on) => {
                                if button_on(ui, icon, tip, enabled, on) {
                                    actions.push(a);
                                }
                            }
                            Tb::Sep => group_separator(ui),
                            Tb::ZoomBox => self.zoom_box(ui, has),
                        }
                    }
                    let icons_w = ui.min_rect().width();
                    if controls_in_toolbar {
                        self.window_controls(ui, false);
                    }
                    icons_w
                });
                self.toolbar_w = row.inner
                    + if controls_in_toolbar {
                        winctl::CONTROLS_W + 8.0
                    } else {
                        0.0
                    };
            });
    }

    /// The zoom box of the tool bar: the zoom shown, and the zoom table to choose from.
    fn zoom_box(&mut self, ui: &mut egui::Ui, has: bool) {
        let zoom_now = self.zoom_shown;
        let mut picked: Option<f64> = None;
        egui::ComboBox::from_id_salt("zoombox")
            .width(58.0)
            .selected_text(if has {
                format!("{:.0}%", zoom_now)
            } else {
                String::new()
            })
            .show_ui(ui, |ui| {
                for z in ZOOM_TABLE {
                    if ui.selectable_label(false, format!("{:.0}%", z)).clicked() {
                        picked = Some(*z);
                    }
                }
            });
        if let Some(z) = picked {
            let rect = self.view_rect;
            let cur = self.effective_zoom(rect.size());
            self.set_zoom(z, None, rect, cur);
        }
    }
}

/// Which of the toolbar's two page buttons can be used: the previous-page button from the second page on, the
/// next-page button until the last page; neither on a picture with a single page.
pub(crate) fn toolbar_page_buttons(page: usize, pages: usize) -> (bool, bool) {
    (pages > 1 && page > 0, pages > 1 && page + 1 < pages)
}

#[cfg(test)]
mod toolbar_tests {
    use super::*;

    #[test]
    fn the_page_buttons_work_only_on_multipage_pictures_and_stop_at_the_ends() {
        assert_eq!(
            toolbar_page_buttons(0, 1),
            (false, false),
            "a regular picture: both greyed out"
        );
        assert_eq!(toolbar_page_buttons(0, 0), (false, false));
        assert_eq!(toolbar_page_buttons(0, 5), (false, true), "first page");
        assert_eq!(toolbar_page_buttons(2, 5), (true, true));
        assert_eq!(toolbar_page_buttons(4, 5), (true, false), "last page");
    }
}
