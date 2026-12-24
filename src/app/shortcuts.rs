//! Keyboard shortcut definitions and dispatch.

use super::*;

impl App {
    pub(crate) fn handle_keys(&mut self, ctx: &egui::Context) -> Vec<Action> {
        let mut out = vec![];
        // Only typing in a text box keeps the shortcuts away. A button that was clicked keeps egui's focus
        // (and would swallow Space / Enter), so that focus is given up.
        // while the eyedropper waits for a click in the picture, Esc only cancels it
        if colorpick::eyedropper_active(ctx) {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                colorpick::cancel(ctx);
            }
            return out;
        }
        if ctx.text_edit_focused() {
            return out;
        }
        if let Some(id) = ctx.memory(|m| m.focused()) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        let table = key_table();
        // Ctrl+C / Ctrl+X / Ctrl+V arrive as clipboard events instead of key presses
        ctx.input(|i| {
            for e in &i.events {
                match e {
                    egui::Event::Copy => out.push(Action::Copy),
                    egui::Event::Cut => out.push(Action::Cut),
                    egui::Event::Paste(_) | egui::Event::PasteImage(_) => out.push(Action::Paste),
                    _ => {}
                }
            }
        });
        // While a question or dialog is open, Esc belongs to it (it cancels there) and does not close the picture or the
        // program. The Effects bar is not such a dialog: it lives beside the picture.
        let escape_for_dialog = !matches!(self.dialog, Dialog::None) && !self.fx_open();
        ctx.input_mut(|i| {
            for (m, k, a) in table.iter() {
                if escape_for_dialog && matches!(*k, egui::Key::Escape | egui::Key::Enter) {
                    continue;
                }
                if i.consume_key(*m, *k) {
                    out.push(*a);
                }
            }
        });
        // Ctrl+C / X / V can arrive both as a clipboard event and as a key press: do it once
        let mut seen = vec![];
        out.retain(|a| {
            let dup = seen.contains(a);
            seen.push(*a);
            !dup
        });
        // Enter in thumbnail view opens the file instead of toggling full screen
        if self.thumbs_mode {
            out.retain(|a| *a != Action::Fullscreen);
        }
        out
    }
}

/// The keyboard shortcut table.
pub(crate) fn key_table() -> Vec<(egui::Modifiers, egui::Key, Action)> {
    use egui::{Key, Modifiers as M};
    let none = M::NONE;
    let shift = M::SHIFT;
    let ctrl = M::CTRL;
    let alt_shift = M {
        alt: true,
        shift: true,
        ..M::NONE
    };
    let ctrl_shift = M {
        ctrl: true,
        shift: true,
        ..M::NONE
    };
    let table: Vec<(M, Key, Action)> = vec![
        (none, Key::O, Action::Open),
        (shift, Key::R, Action::Reopen),
        (none, Key::T, Action::Thumbnails),
        (none, Key::B, Action::Batch),
        (ctrl, Key::F, Action::Search),
        (shift, Key::N, Action::NewImage),
        (ctrl, Key::U, Action::FineRotate),
        (ctrl, Key::D, Action::Frame),
        (ctrl, Key::E, Action::EffectsBrowser),
        (shift, Key::H, Action::Histogram),
        (shift, Key::Y, Action::RedEye),
        (ctrl_shift, Key::N, Action::Negative),
        (none, Key::F12, Action::Paint),
        (shift, Key::C, Action::CustomSel),
        (ctrl, Key::T, Action::InsertText),
        (ctrl_shift, Key::Y, Action::AutoCrop),
        (ctrl, Key::S, Action::Save),
        (none, Key::S, Action::SaveAs),
        (none, Key::F2, Action::Rename),
        (none, Key::F7, Action::MoveFile),
        (none, Key::F8, Action::CopyFile),
        (none, Key::Delete, Action::Delete),
        (none, Key::Escape, Action::Exit),
        (ctrl, Key::Z, Action::Undo),
        (ctrl, Key::J, Action::Redo),
        (ctrl, Key::C, Action::Copy),
        (ctrl, Key::Y, Action::CropSel),
        (ctrl, Key::A, Action::SelectAll),
        (none, Key::D, Action::ClearDisplay),
        (none, Key::I, Action::Info),
        (none, Key::L, Action::RotL),
        (none, Key::R, Action::RotR),
        (none, Key::V, Action::FlipV),
        (none, Key::H, Action::FlipH),
        (ctrl, Key::R, Action::Resize),
        (shift, Key::V, Action::CanvasSize),
        (ctrl, Key::G, Action::Gray),
        (shift, Key::G, Action::ColorCorr),
        (shift, Key::U, Action::AutoAdjust),
        (shift, Key::S, Action::Sharpen),
        (none, Key::P, Action::Properties),
        (none, Key::Space, Action::Next),
        (none, Key::Backspace, Action::Prev),
        (ctrl, Key::Home, Action::First),
        (ctrl, Key::End, Action::Last),
        (ctrl, Key::M, Action::Random),
        (none, Key::F5, Action::Refresh),
        (none, Key::U, Action::Refresh),
        (none, Key::Plus, Action::ZoomIn),
        (none, Key::Equals, Action::ZoomIn),
        (shift, Key::Equals, Action::ZoomIn),
        (none, Key::Minus, Action::ZoomOut),
        (ctrl, Key::H, Action::OriginalSize),
        (shift, Key::L, Action::LockZoom),
        (none, Key::Enter, Action::Fullscreen),
        (none, Key::W, Action::Slideshow),
        (shift, Key::A, Action::AutoView),
        (alt_shift, Key::S, Action::ToggleStatus),
        (alt_shift, Key::T, Action::ToggleToolbar),
        (alt_shift, Key::M, Action::ToggleMenu),
        (shift, Key::O, Action::Fit(FitMode::WindowToImage)),
        (shift, Key::W, Action::Fit(FitMode::AllToWindow)),
        (alt_shift, Key::C, Action::ToggleCaption),
        (ctrl_shift, Key::K, Action::LockScroll),
        (ctrl, Key::PageDown, Action::NextPage),
        (ctrl, Key::PageUp, Action::PrevPage),
        (shift, Key::Home, Action::FirstPage),
        (shift, Key::End, Action::LastPage),
        (none, Key::F10, Action::PageThumbs),
        (none, Key::A, Action::About),
        (none, Key::F1, Action::Help),
        (none, Key::F11, Action::Shortcuts),
    ];
    // egui ignores an extra Shift / Alt when it matches a key, so the most specific entries must come first
    // (Shift+S Sharpen before S Save as). Equal entries keep their order.
    let mut table = table;
    table.sort_by_key(|(m, _, _)| {
        std::cmp::Reverse(m.alt as u8 + m.shift as u8 + m.ctrl as u8 + m.command as u8)
    });
    table
}
