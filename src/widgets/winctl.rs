//! Our own minimise / maximise / close buttons and edge resizing, used while the title bar is hidden
//! (View > Show/hide caption). The buttons sit at the right end of the menu bar (or the toolbar).

use super::*;

/// Width of the three buttons together.
pub(crate) const CONTROLS_W: f32 = 3.0 * 34.0;

/// Width of the invisible grab border around a window without a title bar.
const EDGE: f32 = 5.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn control_button(ui: &mut egui::Ui, glyph: Glyph, tip: &str, size: egui::Vec2) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hot = resp.hovered();
    if hot {
        let fill = if glyph == Glyph::Close {
            crate::theme::pal().close_hover
        } else {
            crate::theme::pal().control_hover
        };
        ui.painter().rect_filled(rect, 3.0, fill);
    }
    let col = if hot && glyph == Glyph::Close {
        egui::Color32::WHITE
    } else {
        crate::theme::pal().ink
    };
    let st = egui::Stroke::new(1.3, col);
    let c = rect.center();
    let p = ui.painter();
    match glyph {
        Glyph::Minimize => {
            p.line_segment([c + egui::vec2(-5.0, 3.0), c + egui::vec2(5.0, 3.0)], st);
        }
        Glyph::Maximize => {
            p.rect_stroke(
                egui::Rect::from_center_size(c, egui::vec2(10.0, 9.0)),
                0.0,
                st,
                egui::StrokeKind::Middle,
            );
        }
        Glyph::Restore => {
            p.rect_stroke(
                egui::Rect::from_center_size(c + egui::vec2(-1.0, 1.5), egui::vec2(8.0, 7.0)),
                0.0,
                st,
                egui::StrokeKind::Middle,
            );
            p.line_segment([c + egui::vec2(-1.0, -3.5), c + egui::vec2(4.5, -3.5)], st);
            p.line_segment([c + egui::vec2(4.5, -3.5), c + egui::vec2(4.5, 3.0)], st);
        }
        Glyph::Close => {
            p.line_segment([c + egui::vec2(-4.5, -4.5), c + egui::vec2(4.5, 4.5)], st);
            p.line_segment([c + egui::vec2(-4.5, 4.5), c + egui::vec2(4.5, -4.5)], st);
        }
    }
    resp.on_hover_text(tip).clicked()
}

/// What the empty part of the title bar (and the texts in it) do: drag the window, double-click maximises.
fn caption_drag(ctx: &egui::Context, resp: &egui::Response, maximized: bool) {
    if resp.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if resp.double_clicked() {
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
}

/// A text of the title bar: not selectable (it would take the mouse and stop the window from being dragged by it), and a
/// handle like the rest of the bar. A long text is cut with "..." so that the window buttons always stay in view.
fn caption_text(ui: &mut egui::Ui, text: egui::RichText, max_width: f32, maximized: bool) {
    let ctx = ui.ctx().clone();
    let label = egui::Label::new(text)
        .selectable(false)
        .truncate()
        .sense(egui::Sense::click_and_drag());
    let resp = ui
        .scope(|ui| {
            ui.set_max_width(max_width.max(24.0));
            ui.add(label)
        })
        .inner;
    caption_drag(&ctx, &resp, maximized);
}

impl App {
    /// True while the window has no system title bar and so needs the buttons of its own.
    pub(crate) fn own_caption(&self) -> bool {
        !self.fullscreen
    }

    /// Fills the rest of the row it is called in: a handle to drag the window (double-click maximises)
    /// and the three buttons at the right end.
    pub(crate) fn window_controls(&mut self, ui: &mut egui::Ui, big: bool) {
        let size = if big {
            egui::vec2(44.0, 32.0)
        } else {
            egui::vec2(32.0, 20.0)
        };
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if control_button(ui, Glyph::Close, &crate::i18n::tr("Close"), size) {
                self.request_exit(&ctx);
            }
            let (g, tip) = if maximized {
                (Glyph::Restore, crate::i18n::tr("Restore"))
            } else {
                (Glyph::Maximize, crate::i18n::tr("Maximize"))
            };
            if control_button(ui, g, &tip, size) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            if control_button(ui, Glyph::Minimize, &crate::i18n::tr("Minimize"), size) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            let size = egui::vec2(ui.available_width().max(0.0), size.y);
            let (_, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
            caption_drag(&ctx, &resp, maximized);
        });
    }

    /// Without a title bar the window edges still have to be grabbable for resizing.
    pub(crate) fn edge_resize(&mut self, ctx: &egui::Context) {
        use egui::ResizeDirection as D;
        if !self.own_caption() || ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let r = ctx.content_rect();
        let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        if !r.contains(p) {
            return;
        }
        let (l, rt, t, b) = (
            p.x - r.left() < EDGE,
            r.right() - p.x < EDGE,
            p.y - r.top() < EDGE,
            r.bottom() - p.y < EDGE,
        );
        let dir = match (l, rt, t, b) {
            (true, _, true, _) => Some(D::NorthWest),
            (_, true, true, _) => Some(D::NorthEast),
            (true, _, _, true) => Some(D::SouthWest),
            (_, true, _, true) => Some(D::SouthEast),
            (true, ..) => Some(D::West),
            (_, true, ..) => Some(D::East),
            (_, _, true, _) => Some(D::North),
            (_, _, _, true) => Some(D::South),
            _ => None,
        };
        if let Some(d) = dir {
            ctx.set_cursor_icon(match d {
                D::North | D::South => egui::CursorIcon::ResizeVertical,
                D::East | D::West => egui::CursorIcon::ResizeHorizontal,
                D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
                D::NorthEast | D::SouthWest => egui::CursorIcon::ResizeNeSw,
            });
            if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
            }
        }
    }
}

/// Panel frame of the title bar, menu bar, toolbar and status bar.
pub(crate) fn chrome_frame(margin: egui::Margin) -> egui::Frame {
    egui::Frame::NONE
        .fill(crate::theme::pal().chrome)
        .inner_margin(margin)
}

impl App {
    /// The title bar: logo, program name, the picture's file name, and the window buttons at the right.
    pub(crate) fn title_bar(&mut self, ui: &mut egui::Ui) {
        let name = self
            .doc
            .as_ref()
            .map(|d| {
                d.shown_name()
                    .unwrap_or_else(|| crate::i18n::tr("Untitled"))
                    + if d.modified { " *" } else { "" }
            })
            .unwrap_or_default();
        egui::Panel::top("titlebar")
            .frame(
                egui::Frame::NONE
                    .fill(crate::theme::pal().title)
                    .inner_margin(egui::Margin {
                        left: 12,
                        right: 2,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show(ui, |ui| {
                let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.set_height(32.0);
                    // room kept for the three window buttons and a little bar to grab
                    let buttons = 3.0 * 44.0 + 2.0 * 2.0 + 24.0;
                    crate::icons::logo(ui, 14.0);
                    caption_text(
                        ui,
                        egui::RichText::new(crate::i18n::tr("Boni"))
                            .strong()
                            .size(15.0),
                        ui.available_width() - buttons,
                        maximized,
                    );
                    if !name.is_empty() {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(1.0, 18.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, 0.0, crate::theme::pal().sep);
                        ui.add_space(6.0);
                        caption_text(
                            ui,
                            egui::RichText::new(name).size(15.0),
                            ui.available_width() - buttons,
                            maximized,
                        );
                    }
                    self.window_controls(ui, true);
                });
            });
    }
}
