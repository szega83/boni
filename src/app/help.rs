//! Help menu texts: a short documentation page and the list of keyboard shortcuts.

use super::*;

/// (heading, lines) of the short documentation.
pub(crate) const HELP: &[(&str, &[&str])] = &[
    (
        "Viewing",
        &[
            "Open a picture with File > Open (O), by dragging it into the window, or on the command line.",
            "Zoom with + and -, or Ctrl+mouse wheel. Ctrl+H shows the original size.",
            "View > Fit options shrink big pictures to the window.",
            "Enter toggles full screen, W starts a slideshow, T shows thumbnails of the folder.",
            "Multi-page TIFF and GIF files have page commands in the View menu.",
        ],
    ),
    (
        "Navigating",
        &[
            "Space / Backspace: next / previous picture of the folder.",
            "Ctrl+Home / Ctrl+End: first / last picture.",
            "Drag with the right or middle mouse button (or use the arrow keys) to move a zoomed picture.",
        ],
    ),
    (
        "Editing",
        &[
            "Drag with the left mouse button to select an area. Ctrl+Y crops to it, Shift+C asks for an exact size.",
            "Image menu: rotate (L, R, Ctrl+U), flip (H, V), resize (Ctrl+R), canvas size, colour depth, colour corrections, histogram and more.",
            "Edit menu: undo (Ctrl+Z), redo (Ctrl+J), cut, copy and paste, insert text (Ctrl+T).",
        ],
    ),
    (
        "Effects and Paint",
        &[
            "Ctrl+E (or the wand button) opens the Effects bar: pick an effect, adjust it, watch the live preview, then press Apply.",
            "F12 (or the palette button) opens Paint: pencil, eraser, clone (right-click sets the source), gradient, text, line, arrow, ellipse, rectangle, fill, colour replacer, straighten and measure.",
            "Transp. makes filled shapes half transparent.",
        ],
    ),
    (
        "Files",
        &[
            "Save (Ctrl+S) writes into the original folder. Save as (S) lets you choose the name and format.",
            "F2 renames, F7 moves, F8 copies and Del deletes the current file. Shift+R reloads it from disk.",
            "Batch conversion (B) converts, resizes or renames many files at once.",
            "Search files (Ctrl+F) finds pictures by name pattern.",
            "Compare images shows two pictures side by side.",
        ],
    ),
    (
        "Settings",
        &[
            "Options > Properties/Settings (P) holds the viewing, browsing and saving options. The language can be changed in Options.",
            "Set file associations makes this program open the chosen picture types. Settings are saved when you change them.",
        ],
    ),
];

/// (heading, [(keys, what it does)]) of the keyboard shortcuts.
pub(crate) const SHORTCUTS: &[(&str, &[(&str, &str)])] = &[
    (
        "File",
        &[
            ("O", "Open"),
            ("Shift+R", "Reopen"),
            ("T", "Thumbnails"),
            ("W", "Slideshow"),
            ("B", "Batch conversion/rename"),
            ("Ctrl+F", "Search files"),
            ("Ctrl+S", "Save"),
            ("S", "Save as"),
            ("F2", "Rename file"),
            ("F7", "Move file"),
            ("F8", "Copy file"),
            ("Del", "Delete file"),
            ("Esc", "Exit"),
        ],
    ),
    (
        "Edit",
        &[
            ("Ctrl+Z", "Undo"),
            ("Ctrl+J", "Redo"),
            ("Ctrl+X / Ctrl+C / Ctrl+V", "Cut / copy / paste"),
            ("Ctrl+A", "Select all"),
            ("Ctrl+Y", "Crop selection"),
            ("Shift+C", "Custom selection"),
            ("Ctrl+T", "Insert text"),
            ("D", "Clear display"),
            ("F12", "Paint"),
        ],
    ),
    (
        "Image",
        &[
            ("I", "Information"),
            ("Shift+N", "Create new image"),
            ("L / R", "Rotate left / right"),
            ("Ctrl+U", "Custom rotation"),
            ("H / V", "Flip horizontally / vertically"),
            ("Ctrl+R", "Resize/resample"),
            ("Shift+V", "Change canvas size"),
            ("Ctrl+D", "Add border/frame"),
            ("Ctrl+Y / Ctrl+Shift+Y", "Crop selection / auto-crop"),
            ("Ctrl+G", "Convert to greyscale"),
            ("Ctrl+Shift+N", "Negative"),
            ("Shift+G", "Colour corrections"),
            ("Shift+U", "Auto-adjust colours"),
            ("Shift+S", "Sharpen"),
            ("Shift+H", "Histogram"),
            ("Shift+Y", "Red-eye reduction"),
            ("Ctrl+E", "Effects browser"),
        ],
    ),
    (
        "View",
        &[
            ("Space / Backspace", "Next / previous file"),
            ("Ctrl+Home / Ctrl+End", "First / last file"),
            ("Ctrl+M", "Random file"),
            ("F5 or U", "Refresh"),
            ("+ / -", "Zoom in / out"),
            ("Ctrl+H", "Original size"),
            ("Shift+L", "Lock zoom"),
            ("Shift+O", "Fit window to image"),
            ("Shift+W", "Fit all pictures to window"),
            ("Enter", "Full screen"),
            ("Shift+A", "Auto view"),
            (
                "Alt+Shift+S / T / M / C",
                "Toggle status bar / toolbar / menu / caption",
            ),
            ("Ctrl+Shift+K", "Lock scroll position"),
            ("Ctrl+PgDown / Ctrl+PgUp", "Next / previous page"),
            ("Shift+Home / Shift+End", "First / last page"),
            ("F10", "Page thumbnails"),
            ("Arrow keys", "Move a zoomed picture"),
            (
                "Mouse wheel",
                "Browse or scroll (see Settings); Ctrl+wheel zooms",
            ),
        ],
    ),
    (
        "Options and Help",
        &[
            ("P", "Properties/Settings"),
            ("F1", "Help"),
            ("F11", "Shortcuts"),
            ("A", "About"),
        ],
    ),
];

impl App {
    pub(crate) fn help_dialog(&mut self, ctx: &egui::Context, shortcuts: bool) {
        use crate::dialog_kit::{self as kit, DialogWindow, Footer, FooterAction};
        let title = if shortcuts {
            "Keyboard shortcuts"
        } else {
            "Help"
        };
        let filter_id = egui::Id::NULL.with(("help_filter", shortcuts));
        let mut filter: String = ctx.data(|d| d.get_temp(filter_id)).unwrap_or_default();
        let body_h = kit::body_height(ctx, 190.0);
        let shown = DialogWindow::workspace(title)
            .width(if shortcuts { 560.0 } else { 640.0 })
            .show(ctx, |ui| {
                kit::text_input(ui, &mut filter, ui.available_width(), "Search");
                let needle = filter.trim().to_lowercase();
                let matches = |texts: &[&str]| {
                    needle.is_empty()
                        || texts.iter().any(|t| {
                            i18n::tr(t).to_lowercase().contains(&needle)
                                || t.to_lowercase().contains(&needle)
                        })
                };
                let mut any = false;
                kit::scroll_body(ui, body_h, |ui| {
                    ui.spacing_mut().item_spacing.y = if shortcuts { 0.0 } else { 6.0 };
                    if shortcuts {
                        for (head, rows) in SHORTCUTS {
                            let rows: Vec<_> = rows
                                .iter()
                                .filter(|(k, what)| matches(&[k, what]))
                                .collect();
                            if rows.is_empty() {
                                continue;
                            }
                            any = true;
                            kit::section(ui, head);
                            for (k, what) in rows {
                                // one row: what it does on the left, the keys on the right (the same columns in every category)
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(ui.available_width(), 25.0),
                                    egui::Sense::hover(),
                                );
                                if resp.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        4.0,
                                        crate::theme::pal().hover.gamma_multiply(0.6),
                                    );
                                }
                                let (mut x, cy) = (rect.right() - 6.0, rect.center().y);
                                let combos: Vec<&str> = k.split(" / ").collect();
                                for (i, combo) in combos.iter().enumerate().rev() {
                                    x = kit::paint_keycaps_right(ui, x, cy, &i18n::tr(combo));
                                    if i > 0 {
                                        x -= 12.0;
                                        ui.painter().text(
                                            egui::pos2(x + 4.0, cy),
                                            egui::Align2::CENTER_CENTER,
                                            "/",
                                            egui::FontId::proportional(12.0),
                                            kit::muted(),
                                        );
                                    }
                                }
                                let text_rect = egui::Rect::from_min_max(
                                    rect.min + egui::vec2(6.0, 0.0),
                                    egui::pos2((x - 10.0).max(rect.left() + 40.0), rect.max.y),
                                );
                                let mut left = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(text_rect)
                                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                );
                                left.add(egui::Label::new(i18n::tr(what)).truncate());
                            }
                        }
                    } else {
                        for (head, lines) in HELP {
                            let lines: Vec<_> =
                                lines.iter().filter(|l| matches(&[head, l])).collect();
                            if lines.is_empty() {
                                continue;
                            }
                            any = true;
                            kit::section(ui, head);
                            for l in lines {
                                // a bullet and the text, wrapped under itself
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.add_space(4.0);
                                    ui.label(egui::RichText::new("\u{2022}").color(kit::muted()));
                                    ui.add(egui::Label::new(i18n::tr(l)).wrap());
                                });
                                ui.add_space(2.0);
                            }
                        }
                    }
                    if !any {
                        kit::empty_state(ui, "Nothing matches the search.", 80.0);
                    }
                });
                kit::footer(ui, Footer::new().primary("Close"))
            });
        ctx.data_mut(|d| d.insert_temp(filter_id, filter));
        if matches!(
            shown.inner,
            Some(FooterAction::Primary | FooterAction::Secondary)
        ) || shown.closed
        {
            return;
        }
        self.dialog = if shortcuts {
            Dialog::Shortcuts
        } else {
            Dialog::Help
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_of_the_table_is_listed_in_the_shortcut_help() {
        let text: String = SHORTCUTS
            .iter()
            .flat_map(|(_, r)| r.iter().map(|(k, _)| format!("{k};")))
            .collect();
        for k in [
            "Ctrl+S",
            "Ctrl+Z",
            "Ctrl+J",
            "Ctrl+R",
            "F12",
            "F10",
            "F5",
            "Shift+W",
            "Ctrl+Shift+K",
            "F2",
            "F7",
            "F8",
        ] {
            assert!(text.contains(k), "{k} missing");
        }
        assert!(!HELP.is_empty());
    }

    #[test]
    fn help_keys_are_bound() {
        let t = crate::actions::key_table();
        let has = |k: egui::Key, a: Action| {
            t.iter()
                .any(|(m, kk, aa)| *m == egui::Modifiers::NONE && *kk == k && *aa == a)
        };
        assert!(has(egui::Key::F1, Action::Help));
        assert!(has(egui::Key::F11, Action::Shortcuts));
    }

    fn press(app: &mut App, m: egui::Modifiers, k: egui::Key) -> Vec<Action> {
        let ctx = egui::Context::default();
        let mut out = vec![];
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key: k,
                physical_key: Some(k),
                pressed: true,
                repeat: false,
                modifiers: m,
            }],
            ..Default::default()
        };
        let mut full = ctx.run_ui(input, |ui| out = app.handle_keys(ui.ctx()));
        // the headless frame is never painted: egui panics in a texture delta's destructor if it was neither applied nor cleared
        full.textures_delta.clear();
        out
    }

    #[test]
    fn every_key_of_the_table_fires_its_own_action_and_nothing_else() {
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        for (m, k, a) in crate::actions::key_table() {
            let got = press(&mut app, m, k);
            let want = crate::actions::key_table()
                .into_iter()
                .find(|(mm, kk, _)| *mm == m && *kk == k)
                .unwrap()
                .2;
            assert_eq!(got, vec![want], "{m:?}+{k:?} (listed for {a:?})");
        }
    }

    #[test]
    fn scroll_bars_appear_only_for_pictures_larger_than_the_view() {
        let app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        let view = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 500.0));
        assert_eq!(app.scroll_need(view, 400.0, 300.0), (false, false));
        assert_eq!(app.scroll_need(view, 1200.0, 300.0), (true, false));
        assert_eq!(app.scroll_need(view, 400.0, 900.0), (false, true));
        // the vertical bar takes room, so a picture just a little narrower than the view needs the horizontal bar too
        assert_eq!(app.scroll_need(view, 795.0, 900.0), (true, true));
        let (mx, my) = app.pan_limits(view, 1200.0, 900.0);
        assert!(mx <= -(1200.0 - 800.0) && my <= -(900.0 - 500.0));
    }
}
