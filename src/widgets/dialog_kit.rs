//! The shared look and the shared parts of all dialogs, pop-up windows and floating tool panels.
//!
//! Every dialog is made from the same pieces so that they look and behave alike:
//! * [`DialogWindow`]: the frame (corner radius, border, shadow, padding), a left aligned header with an optional close
//!   button, and the three kinds of dialog: small *modal* questions (centred, the picture behind is dimmed), floating
//!   *tool* panels (movable, at the top right, the picture stays visible for the live preview) and *workspace* windows
//!   (larger, resizable, with scrolling content and a footer that stays in view).
//! * [`footer`] with [`ButtonKind`]: primary / secondary / tertiary / destructive buttons in fixed places.
//! * [`Form`]: label column + control column, slider rows with a value box, number fields with units, linked sizes.
//! * Small parts: [`segmented`], [`anchor_grid`], [`section`], [`collapsible`], [`message`], [`empty_state`],
//!   [`properties`], [`scroll_body`], [`text_input`], [`link_toggle`].
//!
//! The colours come from the palette in `theme.rs`; the sizes are the constants of [`tokens`].

use super::theme::{self, pal};
use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, RichText, Sense, Stroke, Ui, pos2, vec2,
};

/// Sizes (in points, independent of the display scale) used by all dialogs. The values that depend on the density are the
/// standard ones here; [`Metrics`] has both sets (the code of the kit reads the set of the dialog it is drawing, see [`m`]).
pub mod tokens {
    pub const DIALOG_RADIUS: u8 = 11;
    pub const CONTROL_RADIUS: u8 = 6;
    /// Padding inside a dialog, left and right.
    pub const PAD: i8 = 16;
    /// The space around the buttons of a footer: above (from the line), at the sides and below.
    pub const FOOTER_PAD: f32 = 16.0;
    /// Space between related controls.
    pub const GAP: f32 = 8.0;
    /// Space between sections of a dialog.
    pub const SECTION_GAP: f32 = 16.0;
    pub const TITLE_SIZE: f32 = 17.5;
    pub const BODY_SIZE: f32 = 13.5;
    pub const SMALL_SIZE: f32 = 12.0;
    pub const INPUT_H: f32 = 28.0;
    pub const BUTTON_H: f32 = 30.0;
    pub const LIST_ROW_H: f32 = 26.0;
    pub const BUTTON_MIN_W: f32 = 80.0;
    /// Horizontal air inside a segment of a segmented control, and the smallest segment.
    pub const SEGMENT_PAD: f32 = 14.0;
    pub const SEGMENT_MIN_W: f32 = 44.0;
    /// Width of the label column of a form.
    pub const LABEL_W: f32 = 112.0;
    /// Width of the slider rail of a slider row.
    pub const SLIDER_W: f32 = 150.0;
    /// Width of a number field.
    pub const NUMBER_W: f32 = 72.0;
    /// Width of small, standard modal dialogs.
    pub const MODAL_W: f32 = 340.0;
    /// Width of tool panels.
    pub const TOOL_W: f32 = 392.0;
}
use tokens::*;

/// How tightly a dialog is laid out. Standard for dialogs and settings windows, compact for the floating panels of the image
/// tools (they cover the picture while it is edited, so they take less room). There is no user setting for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Density {
    #[default]
    Standard,
    Compact,
}

/// The sizes that depend on the density (points).
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    /// Padding inside the dialog, left and right.
    pub pad: i8,
    /// Space between related controls (rows of a form).
    pub gap: f32,
    /// Space between groups of controls.
    pub section: f32,
    pub input_h: f32,
    pub button_h: f32,
    /// Space above, below and at the sides of the buttons of the footer.
    pub footer_pad: f32,
}

impl Density {
    pub fn metrics(self) -> Metrics {
        match self {
            Density::Standard => Metrics {
                pad: PAD,
                gap: GAP,
                section: SECTION_GAP,
                input_h: INPUT_H,
                button_h: BUTTON_H,
                footer_pad: FOOTER_PAD,
            },
            Density::Compact => Metrics {
                pad: 12,
                gap: 6.0,
                section: 10.0,
                input_h: 26.0,
                button_h: 28.0,
                footer_pad: 12.0,
            },
        }
    }
}

thread_local! {
    static CURRENT: std::cell::Cell<Density> = const { std::cell::Cell::new(Density::Standard) };
    static WORKSPACE: std::cell::Cell<Option<egui::Rect>> = const { std::cell::Cell::new(None) };
}

/// The sizes of the dialog that is being drawn (the standard ones outside a dialog window).
pub fn m() -> Metrics {
    CURRENT.with(|c| c.get()).metrics()
}

/// Tells the kit where the picture area of the main window is: floating tool panels stay inside it, so that they do not cover
/// the menu, the toolbar or the status bar.
pub fn set_workspace(rect: egui::Rect) {
    WORKSPACE.with(|w| w.set(Some(rect)));
}

/// The picture area of the main window (see [`set_workspace`]); the whole window when it is not known.
pub fn workspace(ctx: &egui::Context) -> egui::Rect {
    let screen = ctx.content_rect();
    WORKSPACE
        .with(|w| w.get())
        .map(|r| r.intersect(screen))
        .filter(|r| r.width() > 200.0 && r.height() > 150.0)
        .unwrap_or(screen)
}

// ------------------------------------------------------------------ colours derived from the palette

/// Text that is less important: labels of read-only values, explanations.
pub fn muted() -> Color32 {
    let p = pal();
    blend(p.ink, p.chrome, 0.42)
}

/// The recessed surface of inputs and plots.
pub fn recess() -> Color32 {
    if theme::is_dark() {
        Color32::from_rgb(20, 23, 29)
    } else {
        Color32::WHITE
    }
}

/// A restrained red for destructive actions and errors.
pub fn danger() -> Color32 {
    if theme::is_dark() {
        Color32::from_rgb(178, 56, 52)
    } else {
        Color32::from_rgb(200, 58, 52)
    }
}

/// A restrained amber for warnings.
pub fn warning() -> Color32 {
    if theme::is_dark() {
        Color32::from_rgb(214, 160, 60)
    } else {
        Color32::from_rgb(176, 112, 10)
    }
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 * (1.0 - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn radius(r: u8) -> CornerRadius {
    CornerRadius::same(r)
}

/// The text and spacing of the inside of a dialog (set once for the dialog's `Ui`; the rest of the window is not touched).
pub fn apply_dialog_style(ui: &mut Ui) {
    use egui::{FontFamily::Proportional, FontId, TextStyle};
    let style = ui.style_mut();
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(BODY_SIZE, Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::new(BODY_SIZE, Proportional));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::new(SMALL_SIZE, Proportional));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(TITLE_SIZE, Proportional));
    style.spacing.item_spacing = vec2(m().gap, m().gap);
    style.spacing.interact_size.y = m().input_h;
    style.spacing.button_padding = vec2(12.0, 5.0);
    style.spacing.slider_width = SLIDER_W;
    style.spacing.combo_height = 260.0;
    style.visuals.widgets.inactive.corner_radius = radius(CONTROL_RADIUS);
    style.visuals.widgets.hovered.corner_radius = radius(CONTROL_RADIUS);
    style.visuals.widgets.active.corner_radius = radius(CONTROL_RADIUS);
}

// ------------------------------------------------------------------ the window

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// A small question or message: centred, the window behind is dimmed.
    Modal,
    /// A floating panel of an image-editing tool: movable, at the top right, the picture stays visible.
    Tool,
    /// A larger window: centred, resizable, scrolling content.
    Workspace,
}

pub struct DialogWindow {
    title: String,
    kind: Kind,
    width: Option<f32>,
    closable: bool,
    scrolls: bool,
    density: Density,
}

/// What `DialogWindow::show` reports.
pub struct Shown<R> {
    pub inner: Option<R>,
    /// The close button in the header was clicked.
    pub closed: bool,
}

/// The height of the header row (title and close button) including its line.
fn header_height() -> f32 {
    match CURRENT.with(|c| c.get()) {
        Density::Standard => 10.0 + 24.0 + 8.0 + 1.0,
        Density::Compact => 8.0 + 22.0 + 6.0 + 1.0,
    }
}

/// The height of the footer (line, buttons and the space around them).
fn footer_height() -> f32 {
    let m = m();
    m.section - m.gap + 4.0 + 1.0 + m.footer_pad + m.button_h + m.footer_pad - 3.0
}

impl DialogWindow {
    fn new(title: &str, kind: Kind) -> Self {
        DialogWindow {
            title: crate::i18n::tr(title),
            kind,
            width: None,
            closable: kind != Kind::Modal,
            scrolls: kind != Kind::Workspace,
            density: if kind == Kind::Tool {
                Density::Compact
            } else {
                Density::Standard
            },
        }
    }

    pub fn modal(title: &str) -> Self {
        Self::new(title, Kind::Modal)
    }

    pub fn tool(title: &str) -> Self {
        Self::new(title, Kind::Tool)
    }

    pub fn workspace(title: &str) -> Self {
        Self::new(title, Kind::Workspace)
    }

    /// Let the dialog scroll its content (the footer stays in view). On by default for small and tool dialogs; a workspace
    /// window that arranges its own scrolling (`scroll_body`) leaves it off.
    pub fn scroll(mut self, yes: bool) -> Self {
        self.scrolls = yes;
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    /// The tight layout (floating tool panels use it by default) or the roomier standard one.
    pub fn density(mut self, d: Density) -> Self {
        self.density = d;
        self
    }

    pub fn show<R>(self, ctx: &egui::Context, add_contents: impl FnOnce(&mut Ui) -> R) -> Shown<R> {
        let previous = CURRENT.with(|c| c.replace(self.density));
        let shown = self.show_inner(ctx, add_contents);
        CURRENT.with(|c| c.set(previous));
        shown
    }

    fn show_inner<R>(
        self,
        ctx: &egui::Context,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> Shown<R> {
        let p = pal();
        let screen = ctx.content_rect();
        // (tool panels stay in the picture area, the rest in the window)
        let bound = if self.kind == Kind::Tool {
            workspace(ctx)
        } else {
            screen
        };
        if self.kind == Kind::Modal {
            dim_background(ctx, &self.title);
        }
        let frame = egui::Frame::new()
            .fill(if theme::is_dark() {
                Color32::from_rgb(34, 37, 44)
            } else {
                Color32::from_rgb(250, 251, 252)
            })
            .stroke(Stroke::new(1.0, p.outline))
            .corner_radius(radius(DIALOG_RADIUS))
            .shadow(egui::Shadow {
                offset: [0, 6],
                blur: 20,
                spread: 0,
                color: Color32::from_black_alpha(if theme::is_dark() { 110 } else { 45 }),
            });
        let width = self.width.unwrap_or(match self.kind {
            Kind::Modal => MODAL_W,
            Kind::Tool => TOOL_W,
            Kind::Workspace => 560.0,
        });
        let width = width.min((bound.width() - 20.0).max(220.0));
        let mut window = egui::Window::new(self.title.clone())
            .id(egui::Id::NULL.with(("dialog", self.title.clone())))
            .title_bar(false)
            .frame(frame)
            .collapsible(false)
            .constrain_to(bound);
        window = match self.kind {
            Kind::Modal => window
                .resizable(false)
                .movable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]),
            Kind::Tool => window
                .resizable(false)
                .pivot(egui::Align2::RIGHT_TOP)
                .default_pos(pos2(bound.right() - 10.0, bound.top() + 10.0)),
            Kind::Workspace => window
                .resizable(true)
                .default_width(width)
                .min_width(width.min(380.0))
                .max_size(screen.size() - vec2(24.0, 24.0))
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(screen.center()),
        };
        let mut closed = false;
        let title = self.title.clone();
        let (closable, kind, scrolls) = (self.closable, self.kind, self.scrolls);
        let out = window.show(ctx, |ui| {
            apply_dialog_style(ui);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_min_width(if kind == Kind::Workspace {
                width - 2.0
            } else {
                width
            });
            if kind != Kind::Workspace {
                ui.set_max_width(width);
            }
            closed = header(ui, &title, closable);
            // the body: padded, with the usual spacing between its parts
            let top = if m().pad < 16 { 8 } else { 12 };
            let r = egui::Frame::new()
                .inner_margin(Margin {
                    left: m().pad,
                    right: m().pad,
                    top,
                    bottom: 4,
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(m().gap, m().gap);
                    if !scrolls {
                        add_contents(ui)
                    } else {
                        // a window that is too small scrolls the content instead of running out of the picture area; the header
                        // and the footer stay where they are
                        let max_h = (bound.height()
                            - 16.0
                            - header_height()
                            - top as f32
                            - 4.0
                            - footer_height())
                        .max(120.0);
                        ui.data_mut(|d| {
                            d.insert_temp(defer_key(), true);
                            d.remove_temp::<FooterSpec>(spec_key());
                        });
                        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
                        let inner = egui::ScrollArea::vertical()
                            .max_height(max_h)
                            .auto_shrink([false, true])
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                            )
                            .show(ui, add_contents)
                            .inner;
                        ui.data_mut(|d| d.insert_temp(defer_key(), false));
                        if let Some(spec) = ui.data_mut(|d| d.remove_temp::<FooterSpec>(spec_key()))
                        {
                            let action = draw_footer(ui, spec.footer());
                            if action != FooterAction::None {
                                ui.data_mut(|d| d.insert_temp(answer_key(), action));
                                ui.ctx().request_repaint();
                            }
                        }
                        inner
                    }
                });
            r.inner
        });
        Shown {
            inner: out.and_then(|o| o.inner),
            closed,
        }
    }
}

/// The dimmed layer behind a modal dialog; it also keeps clicks from reaching the window behind.
fn dim_background(ctx: &egui::Context, title: &str) {
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::NULL.with(("dialog_dim", title.to_string())))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
            ui.painter().rect_filled(
                rect,
                0.0,
                Color32::from_black_alpha(if theme::is_dark() { 100 } else { 60 }),
            );
        });
}

/// The left aligned title row with an optional close button and a thin line under it. True when the close button was clicked.
fn header(ui: &mut Ui, title: &str, closable: bool) -> bool {
    let compact = m().pad < 16;
    let (top, bottom, size, row) = if compact {
        (8, 6, TITLE_SIZE - 1.0, 22.0)
    } else {
        (10, 8, TITLE_SIZE, 24.0)
    };
    let mut closed = false;
    egui::Frame::new()
        .inner_margin(Margin {
            left: m().pad,
            right: 8,
            top,
            bottom,
        })
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), row),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(RichText::new(title).size(size).strong().color(pal().ink));
                    if closable {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            closed = close_button(ui);
                        });
                    }
                },
            );
        });
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, pal().sep);
    closed
}

/// The header of a window of its own when it is drawn inside the main window (no system title bar): the same left aligned title,
/// close button and line as the dialogs. True when the close button was clicked.
pub fn embedded_header(ui: &mut Ui, title: &str) -> bool {
    let previous = CURRENT.with(|c| c.replace(Density::Standard));
    let closed = header(ui, title, true);
    CURRENT.with(|c| c.set(previous));
    closed
}

/// A small "x" without a frame.
pub fn close_button(ui: &mut Ui) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, radius(CONTROL_RADIUS), pal().hover);
    }
    let c = rect.center();
    let col = if resp.hovered() { pal().ink } else { muted() };
    let s = Stroke::new(1.4, col);
    ui.painter()
        .line_segment([c + vec2(-4.5, -4.5), c + vec2(4.5, 4.5)], s);
    ui.painter()
        .line_segment([c + vec2(-4.5, 4.5), c + vec2(4.5, -4.5)], s);
    resp.on_hover_text(crate::i18n::tr("Close")).clicked()
}

// ------------------------------------------------------------------ buttons and the footer

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ButtonKind {
    /// The main action: the accent colour.
    Primary,
    /// Cancel, Close and other supporting actions: neutral.
    Secondary,
    /// Reset and other utility actions: no frame.
    Tertiary,
    /// Actions that delete something: restrained red.
    Destructive,
}

/// A button in one of the four styles (30 points high).
pub fn button(ui: &mut Ui, text: &str, kind: ButtonKind, enabled: bool) -> egui::Response {
    if kind == ButtonKind::Tertiary {
        return tertiary_button(ui, text, enabled);
    }
    let p = pal();
    let label = crate::i18n::tr(text);
    let (fill, stroke, text_col) = match kind {
        ButtonKind::Primary => (p.primary, Stroke::NONE, Color32::WHITE),
        ButtonKind::Secondary => (
            ui.visuals().widgets.inactive.weak_bg_fill,
            ui.visuals().widgets.inactive.bg_stroke,
            p.ink,
        ),
        ButtonKind::Tertiary => (Color32::TRANSPARENT, Stroke::NONE, muted()),
        ButtonKind::Destructive => (danger(), Stroke::NONE, Color32::WHITE),
    };
    let rich = RichText::new(label).color(if enabled {
        text_col
    } else {
        text_col.gamma_multiply(0.55)
    });
    let rich = if matches!(kind, ButtonKind::Primary | ButtonKind::Destructive) {
        rich.strong()
    } else {
        rich
    };
    let mut b = egui::Button::new(rich)
        .fill(fill)
        .stroke(stroke)
        .corner_radius(radius(CONTROL_RADIUS))
        .min_size(vec2(
            if kind == ButtonKind::Tertiary {
                0.0
            } else {
                BUTTON_MIN_W
            },
            m().button_h,
        ));
    if !enabled {
        b = b.fill(fill.gamma_multiply(0.6));
    }
    let resp = ui.add_enabled(enabled, b);
    // hover and pressed shades for the coloured buttons (egui's own shading would turn them grey)
    if enabled
        && matches!(kind, ButtonKind::Primary | ButtonKind::Destructive)
        && (resp.hovered() || resp.is_pointer_button_down_on())
    {
        let shade = if resp.is_pointer_button_down_on() {
            Color32::from_black_alpha(50)
        } else {
            Color32::from_white_alpha(26)
        };
        ui.painter()
            .rect_filled(resp.rect, radius(CONTROL_RADIUS), shade);
    }
    if enabled && resp.has_focus() {
        ui.painter().rect_stroke(
            resp.rect.expand(1.5),
            radius(CONTROL_RADIUS + 1),
            Stroke::new(1.5, p.sel_border),
            egui::StrokeKind::Outside,
        );
    }
    resp
}

/// A secondary button with a small drawn glyph before its text (the glyph is painted by `glyph` into a 14 x 14 square).
pub fn button_with_glyph(
    ui: &mut Ui,
    text: &str,
    enabled: bool,
    glyph: impl FnOnce(&egui::Painter, egui::Rect, Color32),
) -> egui::Response {
    let p = pal();
    let label = crate::i18n::tr(text);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let ink = if enabled {
        p.ink
    } else {
        blend(p.ink, p.chrome, 0.55)
    };
    let galley = ui.painter().layout_no_wrap(label, font, ink);
    let size = vec2(
        (galley.size().x + 14.0 + 7.0 + 24.0).max(BUTTON_MIN_W),
        m().button_h,
    );
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let corner = radius(CONTROL_RADIUS);
    let fill = if !enabled {
        Color32::TRANSPARENT
    } else if resp.is_pointer_button_down_on() {
        blend(p.hover, Color32::BLACK, 0.18)
    } else if resp.hovered() {
        p.hover
    } else {
        ui.visuals().widgets.inactive.weak_bg_fill
    };
    ui.painter().rect_filled(rect, corner, fill);
    ui.painter().rect_stroke(
        rect,
        corner,
        Stroke::new(
            1.0,
            if enabled {
                p.outline
            } else {
                blend(p.outline, p.chrome, 0.5)
            },
        ),
        egui::StrokeKind::Inside,
    );
    let content_w = 14.0 + 7.0 + galley.size().x;
    let x0 = rect.center().x - content_w / 2.0;
    glyph(
        ui.painter(),
        egui::Rect::from_min_size(pos2(x0, rect.center().y - 7.0), vec2(14.0, 14.0)),
        ink,
    );
    ui.painter().galley(
        pos2(x0 + 21.0, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
    if enabled && resp.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            radius(CONTROL_RADIUS + 1),
            Stroke::new(1.5, p.sel_border),
            egui::StrokeKind::Outside,
        );
    }
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A button for supporting actions (Reset, Copy path, Don't save): no fill, only a faint semi-transparent outline that gives it the
/// shape of a button; normal text colour so that it does not look disabled, a soft background when the pointer is over it, a darker one while pressed, and a ring when it has the keyboard focus.
fn tertiary_button(ui: &mut Ui, text: &str, enabled: bool) -> egui::Response {
    let p = pal();
    let label = crate::i18n::tr(text);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let ink = if enabled {
        blend(p.ink, p.chrome, 0.12)
    } else {
        blend(p.ink, p.chrome, 0.62)
    };
    let galley = ui.painter().layout_no_wrap(label, font, ink);
    let size = vec2(galley.size().x + 20.0, m().button_h);
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled {
        let fill = if resp.is_pointer_button_down_on() {
            blend(p.hover, Color32::BLACK, 0.18)
        } else if resp.hovered() {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, radius(CONTROL_RADIUS), fill);
        if resp.has_focus() {
            ui.painter().rect_stroke(
                rect.expand(1.0),
                radius(CONTROL_RADIUS + 1),
                Stroke::new(1.5, p.sel_border),
                egui::StrokeKind::Outside,
            );
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
    // a faint outline, just enough to give it the shape of a button (lighter still when it is disabled)
    ui.painter().rect_stroke(
        rect,
        radius(CONTROL_RADIUS),
        Stroke::new(1.0, p.ink.gamma_multiply(if enabled { 0.28 } else { 0.14 })),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(
        pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );
    resp
}

/// What the footer reports.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum FooterAction {
    #[default]
    None,
    Primary,
    Secondary,
    Utility,
}

pub struct Footer<'a> {
    primary: Option<&'a str>,
    secondary: Option<&'a str>,
    utility: Option<&'a str>,
    destructive: bool,
    primary_enabled: bool,
    utility_enabled: bool,
    enter: bool,
}

impl<'a> Footer<'a> {
    pub fn new() -> Self {
        Footer {
            primary: None,
            secondary: None,
            utility: None,
            destructive: false,
            primary_enabled: true,
            utility_enabled: true,
            enter: true,
        }
    }

    /// The main action (bottom right).
    pub fn primary(mut self, text: &'a str) -> Self {
        self.primary = Some(text);
        self
    }

    /// Cancel / Close (left of the main action). Escape does the same.
    pub fn secondary(mut self, text: &'a str) -> Self {
        self.secondary = Some(text);
        self
    }

    /// Reset and other utility actions (bottom left).
    pub fn utility(mut self, text: &'a str) -> Self {
        self.utility = Some(text);
        self
    }

    /// The main action deletes something: red, and Enter does not trigger it.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// The utility button (Reset) is available only while there is something to reset.
    pub fn utility_enabled(mut self, yes: bool) -> Self {
        self.utility_enabled = yes;
        self
    }

    pub fn primary_enabled(mut self, yes: bool) -> Self {
        self.primary_enabled = yes;
        self
    }

    /// Whether Enter triggers the main action (not wanted next to a multi-line text box).
    pub fn enter_confirms(mut self, yes: bool) -> Self {
        self.enter = yes;
        self
    }
}

impl Default for Footer<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// The frame of an action bar at the bottom of a window of its own (Batch, Search, Compare): m().footer_pad at the sides; put
/// `ui.add_space(m().footer_pad)` above and below the buttons.
pub fn bar_frame(ui: &Ui) -> egui::Frame {
    egui::Frame::side_top_panel(ui.style()).inner_margin(Margin::symmetric(m().footer_pad as i8, 0))
}

/// The footer of a dialog that scrolls: the dialog keeps it outside the scrolling part, so it stays in view. `footer()` is
/// called inside the scrolling part, hands the footer over, and answers with what was clicked in the frame before.
#[derive(Clone, Default)]
struct FooterSpec {
    primary: Option<String>,
    secondary: Option<String>,
    utility: Option<String>,
    destructive: bool,
    primary_enabled: bool,
    utility_enabled: bool,
    enter: bool,
}

impl FooterSpec {
    fn of(f: &Footer<'_>) -> Self {
        FooterSpec {
            primary: f.primary.map(str::to_string),
            secondary: f.secondary.map(str::to_string),
            utility: f.utility.map(str::to_string),
            destructive: f.destructive,
            primary_enabled: f.primary_enabled,
            utility_enabled: f.utility_enabled,
            enter: f.enter,
        }
    }

    fn footer(&self) -> Footer<'_> {
        Footer {
            primary: self.primary.as_deref(),
            secondary: self.secondary.as_deref(),
            utility: self.utility.as_deref(),
            destructive: self.destructive,
            primary_enabled: self.primary_enabled,
            utility_enabled: self.utility_enabled,
            enter: self.enter,
        }
    }
}

fn defer_key() -> egui::Id {
    egui::Id::NULL.with("kit_footer_defer")
}
fn spec_key() -> egui::Id {
    egui::Id::NULL.with("kit_footer_spec")
}
fn answer_key() -> egui::Id {
    egui::Id::NULL.with("kit_footer_answer")
}

/// The action row at the bottom of a dialog: utility button on the left, secondary and primary on the right (primary at the
/// far right). Escape = secondary; Enter = primary (unless the primary action is destructive).
pub fn footer(ui: &mut Ui, f: Footer<'_>) -> FooterAction {
    if ui
        .data(|d| d.get_temp::<bool>(defer_key()))
        .unwrap_or(false)
    {
        ui.data_mut(|d| d.insert_temp(spec_key(), FooterSpec::of(&f)));
        return ui
            .data_mut(|d| d.remove_temp::<FooterAction>(answer_key()))
            .unwrap_or(FooterAction::None);
    }
    draw_footer(ui, f)
}

fn draw_footer(ui: &mut Ui, f: Footer<'_>) -> FooterAction {
    let mut action = FooterAction::None;
    // (the space below the line is set exactly, so the spacing between items is switched off from here on)
    ui.add_space(m().section - m().gap + 4.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    // (the line runs to the edges of the dialog, beyond the padded body; only the body's width is taken in the layout)
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let line = egui::Rect::from_min_max(
        pos2(line.left() - (m().pad as f32), line.top()),
        pos2(line.right() + (m().pad as f32), line.bottom()),
    );
    ui.ctx()
        .layer_painter(ui.layer_id())
        .rect_filled(line, 0.0, pal().sep);
    ui.add_space(m().footer_pad);
    // (the body is padded by m().pad; the buttons keep m().footer_pad from the edge of the dialog)
    let side = (m().footer_pad - (m().pad as f32)).max(0.0) as i8;
    egui::Frame::new()
        .inner_margin(Margin::symmetric(side, 0))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), m().button_h),
                Layout::left_to_right(Align::Center),
                |ui| {
                    if let Some(u) = f.utility {
                        if button(ui, u, ButtonKind::Tertiary, f.utility_enabled).clicked() {
                            action = FooterAction::Utility;
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(t) = f.primary {
                            let kind = if f.destructive {
                                ButtonKind::Destructive
                            } else {
                                ButtonKind::Primary
                            };
                            if button(ui, t, kind, f.primary_enabled).clicked() {
                                action = FooterAction::Primary;
                            }
                        }
                        if let Some(t) = f.secondary {
                            if button(ui, t, ButtonKind::Secondary, true).clicked() {
                                action = FooterAction::Secondary;
                            }
                        }
                    });
                },
            );
        });
    // (the body has a margin of 4 below, the window's border takes 1)
    ui.add_space(m().footer_pad - 3.0);
    if action == FooterAction::None {
        let (esc, enter) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::Enter),
            )
        });
        if esc && f.secondary.is_some() {
            action = FooterAction::Secondary;
        } else if esc
            && f.primary.is_some()
            && !f.destructive
            && f.utility.is_none()
            && f.secondary.is_none()
        {
            // a dialog that only has a Close / Done button: Escape closes it
            action = FooterAction::Primary;
        } else if enter && f.enter && !f.destructive && f.primary.is_some() && f.primary_enabled {
            action = FooterAction::Primary;
        }
    }
    action
}

// ------------------------------------------------------------------ forms

/// A two column layout: labels on the left, controls aligned in one column.
pub struct Form<'a> {
    ui: &'a mut Ui,
}

/// Builds a form: `form(ui, "id", |f| { f.row("Width", |ui| ...); })`.
pub fn form<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Form<'_>) -> R) -> R {
    egui::Grid::new(("form", id))
        .num_columns(2)
        .spacing([12.0, m().gap])
        .min_col_width(LABEL_W)
        .show(ui, |ui| add(&mut Form { ui }))
        .inner
}

impl Form<'_> {
    /// A label and its control(s).
    pub fn row<R>(&mut self, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.ui.label(crate::i18n::tr(label));
        let r = self.ui.horizontal(|ui| add(ui)).inner;
        self.ui.end_row();
        r
    }

    /// A row whose control is taller than a line (a picture, a selector grid): the label stays at the top.
    pub fn row_tall<R>(&mut self, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.ui.vertical(|ui| {
            ui.add_space(5.0);
            ui.label(crate::i18n::tr(label));
        });
        let r = self
            .ui
            .scope_builder(
                egui::UiBuilder::new().layout(Layout::left_to_right(Align::Min)),
                |ui| add(ui),
            )
            .inner;
        self.ui.end_row();
        r
    }

    /// A row that is greyed out when `enabled` is false.
    pub fn row_enabled<R>(
        &mut self,
        enabled: bool,
        label: &str,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> R {
        let mut out = None;
        self.ui
            .add_enabled_ui(enabled, |ui| ui.label(crate::i18n::tr(label)));
        self.ui
            .add_enabled_ui(enabled, |ui| ui.horizontal(|ui| out = Some(add(ui))));
        self.ui.end_row();
        out.expect("row")
    }

    /// Slider with an editable number: label | slider | value. Double click on the rail resets it to `default`.
    pub fn slider<N: egui::emath::Numeric>(
        &mut self,
        label: &str,
        value: &mut N,
        range: std::ops::RangeInclusive<N>,
        unit: &str,
        default: Option<N>,
    ) -> bool {
        self.slider_enabled(true, label, value, range, unit, default)
    }

    pub fn slider_enabled<N: egui::emath::Numeric>(
        &mut self,
        enabled: bool,
        label: &str,
        value: &mut N,
        range: std::ops::RangeInclusive<N>,
        unit: &str,
        default: Option<N>,
    ) -> bool {
        self.row_enabled(enabled, label, |ui| {
            slider_with_value(ui, value, range, unit, default)
        })
    }

    /// A number with its unit: label | [value] unit.
    pub fn number<N: egui::emath::Numeric>(
        &mut self,
        label: &str,
        value: &mut N,
        range: std::ops::RangeInclusive<N>,
        unit: &str,
    ) -> bool {
        self.row(label, |ui| number_field(ui, value, range, unit))
    }
}

/// Slider with a value box, a mark at the neutral position, and reset by double click. True when the value changed.
pub fn slider_with_value<N: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    unit: &str,
    default: Option<N>,
) -> bool {
    let mut s = theme::Slider::new(value, range).suffix(unit_suffix(unit));
    if let Some(d) = default {
        s = s.mark(d.to_f64());
    }
    let resp = theme::slider(ui, s);
    let mut changed = resp.changed();
    if let (true, Some(d)) = (resp.double_clicked(), default) {
        if value.to_f64() != d.to_f64() {
            *value = d;
            changed = true;
        }
    }
    changed
}

fn unit_suffix(unit: &str) -> String {
    if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    }
}

/// A recessed number input with a unit after it. True when the value changed.
pub fn number_field<N: egui::emath::Numeric>(
    ui: &mut Ui,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    unit: &str,
) -> bool {
    let changed = ui
        .scope(|ui| {
            recessed(ui);
            ui.add_sized(
                vec2(NUMBER_W, m().input_h),
                egui::DragValue::new(value).range(range),
            )
            .changed()
        })
        .inner;
    if !unit.is_empty() {
        ui.label(RichText::new(crate::i18n::tr(unit)).color(muted()));
    }
    changed
}

/// Style for inputs: a darker surface than the dialog, a thin border.
fn recessed(ui: &mut Ui) {
    let v = &mut ui.style_mut().visuals;
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        w.weak_bg_fill = recess();
        w.bg_fill = recess();
    }
    // (a clear edge, also on the light theme where the field is as bright as the dialog)
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, pal().outline);
}

/// A single-line text input (recessed), `width` points wide. True when the text changed.
pub fn text_input(ui: &mut Ui, text: &mut String, width: f32, hint: &str) -> egui::Response {
    ui.add_sized(
        vec2(width, m().input_h),
        egui::TextEdit::singleline(text)
            .hint_text(crate::i18n::tr(hint))
            .margin(Margin::symmetric(8, 5))
            .align(egui::Align2::LEFT_CENTER),
    )
}

/// The chain button between two linked sizes (width and height): linked = drawn as joined links.
pub fn link_toggle(ui: &mut Ui, linked: &mut bool, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(m().input_h, m().input_h), Sense::click());
    let p = pal();
    if resp.clicked() {
        *linked = !*linked;
    }
    let on = *linked;
    let fill = if on {
        p.tool_fill
    } else if resp.hovered() {
        p.hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, radius(CONTROL_RADIUS), fill);
    if on {
        ui.painter().rect_stroke(
            rect,
            radius(CONTROL_RADIUS),
            Stroke::new(1.0, p.tool_border),
            egui::StrokeKind::Inside,
        );
    }
    let col = if on { p.sel_border } else { muted() };
    let s = Stroke::new(1.6, col);
    let c = rect.center();
    let gap = if on { 1.0 } else { 3.0 };
    let (w, h) = (7.0, 5.0);
    ui.painter().rect_stroke(
        egui::Rect::from_center_size(
            c + vec2(-w / 2.0 - gap / 2.0 + 1.5, 0.0),
            vec2(w * 1.5, h * 1.6),
        ),
        radius(3),
        s,
        egui::StrokeKind::Middle,
    );
    ui.painter().rect_stroke(
        egui::Rect::from_center_size(
            c + vec2(w / 2.0 + gap / 2.0 - 1.5, 0.0),
            vec2(w * 1.5, h * 1.6),
        ),
        radius(3),
        s,
        egui::StrokeKind::Middle,
    );
    resp.on_hover_text(crate::i18n::tr(tip)).clicked()
}

// ------------------------------------------------------------------ small parts

/// A row of mutually exclusive choices (one is always chosen) in one recessed container: the chosen segment is filled with the
/// accent colour, the others have no frame of their own. Tab visits the segments, Left / Right move the choice. True when the
/// choice changed.
pub fn segmented(ui: &mut Ui, selected: &mut usize, labels: &[&str]) -> bool {
    segmented_enabled(ui, true, selected, labels)
}

/// [`segmented`] that can be switched off (the whole control is dimmed and cannot be used).
pub fn segmented_enabled(
    ui: &mut Ui,
    enabled: bool,
    selected: &mut usize,
    labels: &[&str],
) -> bool {
    let p = pal();
    let font = egui::TextStyle::Button.resolve(ui.style());
    let texts: Vec<String> = labels.iter().map(|l| crate::i18n::tr(l)).collect();
    let galleys: Vec<_> = texts
        .iter()
        .map(|t| ui.painter().layout_no_wrap(t.clone(), font.clone(), p.ink))
        .collect();
    let inset = 2.0;
    let height = m().input_h;
    // the segments are as wide as their text needs (with a little air); in a narrow place the air shrinks first
    let text_total: f32 = galleys.iter().map(|g| g.size().x).sum();
    let wanted = SEGMENT_PAD * 2.0 * galleys.len() as f32 + text_total + inset * 2.0;
    let pad = if wanted > ui.available_width() {
        ((ui.available_width() - text_total - inset * 2.0) / (2.0 * galleys.len() as f32))
            .clamp(5.0, SEGMENT_PAD)
    } else {
        SEGMENT_PAD
    };
    let widths: Vec<f32> = galleys
        .iter()
        .map(|g| (g.size().x + pad * 2.0).max(SEGMENT_MIN_W.min(g.size().x + pad * 2.0 + 20.0)))
        .collect();
    let total = widths.iter().sum::<f32>() + inset * 2.0;
    let (outer, _) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
    let base = ui.auto_id_with("segmented");
    let ids: Vec<egui::Id> = (0..labels.len()).map(|i| base.with(i)).collect();
    // container
    let corner = radius(CONTROL_RADIUS);
    let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.55) };
    ui.painter().rect_filled(outer, corner, recess());
    ui.painter().rect_stroke(
        outer,
        corner,
        Stroke::new(1.0, dim(p.outline)),
        egui::StrokeKind::Inside,
    );
    let mut changed = false;
    let mut focus_to: Option<usize> = None;
    let mut x = outer.left() + inset;
    for i in 0..galleys.len() {
        let seg = egui::Rect::from_min_size(
            pos2(x, outer.top() + inset),
            vec2(widths[i], height - inset * 2.0),
        );
        x += widths[i];
        let resp = ui.interact(
            seg,
            ids[i],
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let on = *selected == i;
        let seg_corner = radius(CONTROL_RADIUS.saturating_sub(2));
        if on {
            let fill = if resp.is_pointer_button_down_on() {
                blend(p.primary, Color32::BLACK, 0.18)
            } else {
                p.primary
            };
            ui.painter().rect_filled(seg, seg_corner, dim(fill));
        } else if enabled && resp.is_pointer_button_down_on() {
            ui.painter()
                .rect_filled(seg, seg_corner, blend(p.hover, Color32::BLACK, 0.18));
        } else if enabled && resp.hovered() {
            ui.painter().rect_filled(seg, seg_corner, p.hover);
        }
        let ink = if on {
            dim(Color32::WHITE)
        } else if enabled {
            p.ink
        } else {
            blend(p.ink, p.chrome, 0.6)
        };
        // (the text is laid out in its own colour here: white on the accent, as on a primary button, on both themes)
        let g = ui
            .painter()
            .layout_no_wrap(texts[i].clone(), font.clone(), ink);
        ui.painter().galley(
            pos2(
                seg.center().x - g.size().x / 2.0,
                seg.center().y - g.size().y / 2.0,
            ),
            g,
            ink,
        );
        if enabled && resp.has_focus() {
            ui.painter().rect_stroke(
                seg.expand(1.0),
                seg_corner,
                Stroke::new(1.5, p.sel_border),
                egui::StrokeKind::Outside,
            );
            // Left / Right move the choice to the neighbour (and the focus with it): the arrows belong to the control now
            ui.memory_mut(|mem| {
                mem.set_focus_lock_filter(
                    ids[i],
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: false,
                        tab: false,
                        escape: false,
                    },
                )
            });
            let (left, right) = ui.input_mut(|inp| {
                (
                    inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft),
                    inp.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight),
                )
            });
            if left && i > 0 {
                focus_to = Some(i - 1);
            } else if right && i + 1 < galleys.len() {
                focus_to = Some(i + 1);
            }
        }
        if enabled && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && !on {
            *selected = i;
            changed = true;
        }
    }
    if let Some(i) = focus_to {
        *selected = i;
        changed = true;
        ui.memory_mut(|mem| mem.request_focus(ids[i]));
    }
    changed
}

/// A 3 x 3 selector of a position (0..=8, row by row from the top left); the chosen one is filled with the accent colour.
pub fn anchor_grid(ui: &mut Ui, selected: &mut usize) -> bool {
    code_grid(ui, selected, [0, 1, 2, 3, 4, 5, 6, 7, 8], false)
}

/// A 3 x 3 selector whose cells stand for the given values (row by row from the top left). With `centre_is_none` the
/// middle cell is drawn as "nothing" (a ring), for choices like "no tail".
pub fn code_grid<T: PartialEq + Copy>(
    ui: &mut Ui,
    selected: &mut T,
    values: [T; 9],
    centre_is_none: bool,
) -> bool {
    const NAMES: [&str; 9] = [
        "Top left",
        "Top",
        "Top right",
        "Left",
        "Centre",
        "Right",
        "Bottom left",
        "Bottom",
        "Bottom right",
    ];
    let p = pal();
    let cell = 24.0;
    let gap = 3.0;
    let (rect, _) = ui.allocate_exact_size(
        vec2(cell * 3.0 + gap * 2.0, cell * 3.0 + gap * 2.0),
        Sense::hover(),
    );
    let base = ui.auto_id_with("code_grid");
    let mut changed = false;
    let mut focus_to = None;
    for (i, value) in values.iter().enumerate() {
        let (cx, cy) = ((i % 3) as f32, (i / 3) as f32);
        let r = egui::Rect::from_min_size(
            rect.min + vec2(cx * (cell + gap), cy * (cell + gap)),
            vec2(cell, cell),
        );
        let resp = ui.interact(r, base.with(i), Sense::click());
        let on = *selected == *value;
        let fill = if on {
            p.primary
        } else if resp.hovered() {
            p.hover
        } else {
            recess()
        };
        ui.painter().rect_filled(r, radius(4), fill);
        ui.painter().rect_stroke(
            r,
            radius(4),
            Stroke::new(1.0, if on { p.sel_border } else { p.outline }),
            egui::StrokeKind::Inside,
        );
        if resp.has_focus() {
            ui.painter().rect_stroke(
                r.expand(1.0),
                radius(5),
                Stroke::new(1.5, p.sel_border),
                egui::StrokeKind::Outside,
            );
        }
        let ink = if on {
            Color32::WHITE
        } else if resp.hovered() {
            p.ink
        } else {
            muted()
        };
        let c = r.center();
        let (dx, dy) = (cx - 1.0, cy - 1.0);
        if dx == 0.0 && dy == 0.0 {
            if centre_is_none {
                // "none": a ring with a slash
                ui.painter().circle_stroke(c, 5.0, Stroke::new(1.4, ink));
                let d = 3.5;
                ui.painter()
                    .line_segment([c + vec2(-d, d), c + vec2(d, -d)], Stroke::new(1.4, ink));
            } else {
                // the middle: a small square
                ui.painter().rect_stroke(
                    egui::Rect::from_center_size(c, vec2(9.0, 9.0)),
                    radius(2),
                    Stroke::new(1.5, ink),
                    egui::StrokeKind::Middle,
                );
            }
        } else {
            // an arrow towards the position
            let v = vec2(dx, dy).normalized();
            let (tail, tip) = (c - v * 5.0, c + v * 5.5);
            let st = Stroke::new(1.5, ink);
            ui.painter().line_segment([tail, tip], st);
            for angle in [2.6_f32, -2.6] {
                ui.painter().line_segment(
                    [tip, tip + egui::emath::Rot2::from_angle(angle) * v * 4.5],
                    st,
                );
            }
        }
        let name = if centre_is_none && i == 4 {
            "No tail"
        } else {
            NAMES[i]
        };
        let resp = resp.on_hover_text(crate::i18n::tr(name));
        if resp.clicked() && !on {
            *selected = *value;
            changed = true;
        }
        // the arrow keys move the choice (and the focus) inside the grid
        if resp.has_focus() {
            let step = ui.input_mut(|inp| {
                let mut st = (0i32, 0i32);
                for (key, d) in [
                    (egui::Key::ArrowLeft, (-1, 0)),
                    (egui::Key::ArrowRight, (1, 0)),
                    (egui::Key::ArrowUp, (0, -1)),
                    (egui::Key::ArrowDown, (0, 1)),
                ] {
                    if inp.consume_key(egui::Modifiers::NONE, key) {
                        st = (st.0 + d.0, st.1 + d.1);
                    }
                }
                st
            });
            if step != (0, 0) {
                let (nx, ny) = (
                    (cx as i32 + step.0).clamp(0, 2),
                    (cy as i32 + step.1).clamp(0, 2),
                );
                let n = (ny * 3 + nx) as usize;
                if n != i {
                    *selected = values[n];
                    changed = true;
                    focus_to = Some(n);
                }
            }
        }
    }
    if let Some(n) = focus_to {
        ui.memory_mut(|mem| mem.request_focus(base.with(n)));
    }
    changed
}

/// Large choice tiles, each with a small drawing (for example: pictures side by side / one under the other).
/// A drawing for a choice tile: paints into the rectangle with the given colour.
pub type TileDrawing = fn(&egui::Painter, egui::Rect, Color32);

pub fn choice_tiles(ui: &mut Ui, selected: &mut usize, tiles: &[(&str, TileDrawing)]) -> bool {
    let p = pal();
    let mut changed = false;
    ui.horizontal(|ui| {
        for (i, (label, draw)) in tiles.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(vec2(122.0, 64.0), Sense::click());
            let on = *selected == i;
            ui.painter().rect_filled(
                rect,
                radius(CONTROL_RADIUS),
                if on {
                    p.tool_fill
                } else if resp.hovered() {
                    p.hover
                } else {
                    recess()
                },
            );
            ui.painter().rect_stroke(
                rect,
                radius(CONTROL_RADIUS),
                Stroke::new(1.0, if on { p.sel_border } else { p.outline }),
                egui::StrokeKind::Inside,
            );
            draw(
                ui.painter(),
                egui::Rect::from_min_max(
                    rect.min + vec2(10.0, 8.0),
                    pos2(rect.max.x - 10.0, rect.max.y - 22.0),
                ),
                if on { p.sel_border } else { muted() },
            );
            ui.painter().text(
                pos2(rect.center().x, rect.max.y - 11.0),
                egui::Align2::CENTER_CENTER,
                crate::i18n::tr(label),
                egui::FontId::proportional(SMALL_SIZE),
                if on { p.ink } else { muted() },
            );
            if resp.clicked() && !on {
                *selected = i;
                changed = true;
            }
        }
    });
    changed
}

/// A section heading with a line: used to divide a long form into parts.
pub fn section(ui: &mut Ui, title: &str) {
    ui.add_space(m().section / 2.0 - m().gap / 2.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(crate::i18n::tr(title))
                .size(SMALL_SIZE + 1.0)
                .strong()
                .color(blend(pal().ink, pal().chrome, 0.28)),
        );
        let w = ui.available_width();
        let (line, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
        ui.painter().rect_filled(
            egui::Rect::from_center_size(line.center(), vec2(line.width(), 1.0)),
            0.0,
            pal().sep,
        );
    });
}

/// A thin line between two groups of controls that need no heading of their own.
pub fn divider(ui: &mut Ui) {
    ui.add_space(m().section / 2.0 - m().gap / 2.0);
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, pal().sep);
}

/// A section that can be folded away (advanced settings).
pub fn collapsible(ui: &mut Ui, title: &str, default_open: bool, add: impl FnOnce(&mut Ui)) {
    egui::CollapsingHeader::new(
        RichText::new(crate::i18n::tr(title))
            .size(BODY_SIZE)
            .color(muted()),
    )
    .default_open(default_open)
    .show(ui, add);
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MessageKind {
    Info,
    Warning,
    Error,
}

/// An information, warning or error note: tinted surface with an accent bar on the left.
pub fn message(ui: &mut Ui, kind: MessageKind, text: &str) {
    let p = pal();
    let accent = match kind {
        MessageKind::Info => p.sel_border,
        MessageKind::Warning => warning(),
        MessageKind::Error => danger(),
    };
    let fill = blend(
        if theme::is_dark() {
            Color32::from_rgb(34, 37, 44)
        } else {
            Color32::WHITE
        },
        accent,
        0.12,
    );
    let r = egui::Frame::new()
        .fill(fill)
        .corner_radius(radius(CONTROL_RADIUS))
        .inner_margin(Margin {
            left: 14,
            right: 10,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(crate::i18n::tr(text));
        });
    let bar = egui::Rect::from_min_max(
        r.response.rect.min,
        pos2(r.response.rect.min.x + 3.0, r.response.rect.max.y),
    );
    ui.painter().rect_filled(
        bar,
        CornerRadius {
            nw: CONTROL_RADIUS,
            sw: CONTROL_RADIUS,
            ne: 0,
            se: 0,
        },
        accent,
    );
}

/// What is shown where a list or a result area is still empty.
pub fn empty_state(ui: &mut Ui, text: &str, height: f32) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height),
        Layout::centered_and_justified(egui::Direction::TopDown),
        |ui| {
            ui.label(RichText::new(crate::i18n::tr(text)).color(muted()));
        },
    );
}

/// A keyboard shortcut drawn as key caps: "Ctrl+Shift+S" becomes three caps.
/// Paints keycaps for `combo` ("Ctrl+S") so that the last one ends at `right`, centred on the height `cy`; returns the left end.
/// For lists in which the keys form a right aligned column.
pub fn paint_keycaps_right(ui: &Ui, right: f32, cy: f32, combo: &str) -> f32 {
    let p = pal();
    let font = egui::FontId::monospace(SMALL_SIZE);
    let mut x = right;
    let keys: Vec<&str> = combo.split('+').collect();
    for (i, key) in keys.iter().enumerate().rev() {
        let galley = ui
            .painter()
            .layout_no_wrap(key.to_string(), font.clone(), p.ink);
        let (w, h) = (galley.size().x + 12.0, galley.size().y + 4.0);
        let r = egui::Rect::from_min_size(pos2(x - w, cy - h / 2.0), vec2(w, h));
        ui.painter().rect_filled(
            r,
            radius(4),
            if theme::is_dark() {
                Color32::from_rgb(44, 48, 57)
            } else {
                Color32::from_rgb(238, 241, 245)
            },
        );
        ui.painter().rect_stroke(
            r,
            radius(4),
            Stroke::new(1.0, p.outline),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            pos2(r.left() + 6.0, cy - galley.size().y / 2.0),
            galley,
            p.ink,
        );
        x = r.left() - 3.0;
        if i > 0 {
            let plus = ui.painter().layout_no_wrap(
                "+".into(),
                egui::FontId::proportional(SMALL_SIZE),
                muted(),
            );
            x -= plus.size().x;
            ui.painter()
                .galley(pos2(x, cy - plus.size().y / 2.0), plus, muted());
            x -= 3.0;
        }
    }
    x + 3.0
}

/// One compact row of a list (26 points high): the name in the normal text colour, the folder (or another detail) after it in
/// the muted one; both are cut at the right edge (the whole text is in the tooltip). Selected and hovered rows are marked.
pub fn list_row(ui: &mut Ui, selected: bool, name: &str, detail: &str) -> egui::Response {
    let p = pal();
    let (rect, resp) =
        ui.allocate_exact_size(vec2(ui.available_width(), LIST_ROW_H), Sense::click());
    if selected {
        ui.painter()
            .rect_filled(rect, radius(CONTROL_RADIUS), p.tool_fill);
        ui.painter().rect_stroke(
            rect,
            radius(CONTROL_RADIUS),
            Stroke::new(1.0, p.tool_border),
            egui::StrokeKind::Inside,
        );
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, radius(CONTROL_RADIUS), p.hover);
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let room = rect.width() - 20.0;
    let name_galley = ui
        .painter()
        .layout(name.to_string(), font.clone(), p.ink, room);
    let cy = rect.center().y;
    let x = rect.left() + 10.0;
    let name_w = name_galley.size().x.min(room);
    ui.painter()
        .with_clip_rect(rect.shrink2(vec2(6.0, 0.0)))
        .galley(pos2(x, cy - name_galley.size().y / 2.0), name_galley, p.ink);
    let left = room - name_w - 12.0;
    if !detail.is_empty() && left > 40.0 {
        let mut job = egui::text::LayoutJob::simple_singleline(
            detail.to_string(),
            egui::FontId::proportional(SMALL_SIZE + 1.0),
            muted(),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(left);
        let g = ui.painter().layout_job(job);
        ui.painter()
            .galley(pos2(x + name_w + 12.0, cy - g.size().y / 2.0), g, muted());
    }
    let tip = if detail.is_empty() {
        name.to_string()
    } else {
        format!("{detail}/{name}")
    };
    resp.on_hover_text(tip)
}

/// Read-only name / value rows: muted names, bright values that can be selected and copied.
pub fn properties(ui: &mut Ui, id: &str, rows: &[(String, String)]) {
    egui::Grid::new(("properties", id))
        .num_columns(2)
        .spacing([16.0, 6.0])
        .show(ui, |ui| {
            for (name, value) in rows {
                ui.label(RichText::new(crate::i18n::tr(name)).color(muted()));
                ui.add(egui::Label::new(RichText::new(value)).selectable(true));
                ui.end_row();
            }
        });
}

/// Scrolling content of a dialog: as high as needed, but at most `max_height`.
pub fn scroll_body<R>(ui: &mut Ui, max_height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
    egui::ScrollArea::vertical()
        .max_height(max_height)
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, add)
        .inner
}

/// The height that dialog content may use so that header and footer stay in view in the current window.
pub fn body_height(ctx: &egui::Context, reserved: f32) -> f32 {
    (ctx.content_rect().height() - reserved - 24.0).max(120.0)
}

/// Muted small text (explanations under a control).
pub fn hint(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(crate::i18n::tr(text))
            .size(SMALL_SIZE)
            .color(muted()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a footer in a fresh frame in which `key` was pressed and reports what it answered.
    fn press(key: Option<egui::Key>, footer_spec: impl Fn() -> Footer<'static>) -> FooterAction {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        if let Some(key) = key {
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let mut out = FooterAction::None;
        let _ = ctx.run_ui(input, |ui| {
            out = footer(ui, footer_spec());
        });
        out
    }

    /// One frame with the segmented control, `key` pressed in it.
    fn segment_frame(ctx: &egui::Context, sel: &mut usize, key: Option<egui::Key>) {
        let mut input = egui::RawInput::default();
        if let Some(key) = key {
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let _ = ctx.run_ui(input, |ui| {
            segmented(ui, sel, &["One", "Two", "Three"]);
        });
    }

    #[test]
    fn a_segmented_control_is_used_with_tab_and_the_arrow_keys() {
        let ctx = egui::Context::default();
        let mut sel = 0usize;
        segment_frame(&ctx, &mut sel, None);
        // Tab puts the focus on the first segment, Right moves the choice (and the focus) on, Left back, and the ends stay
        for key in [
            egui::Key::Tab,
            egui::Key::ArrowRight,
            egui::Key::ArrowRight,
            egui::Key::ArrowRight,
        ] {
            segment_frame(&ctx, &mut sel, Some(key));
            segment_frame(&ctx, &mut sel, None);
        }
        assert_eq!(sel, 2, "Right, Right, Right ends at the last segment");
        segment_frame(&ctx, &mut sel, Some(egui::Key::ArrowLeft));
        assert_eq!(sel, 1);
    }

    #[test]
    fn tab_stays_inside_a_modal_dialog() {
        let ctx = egui::Context::default();
        let behind = egui::Id::NULL.with("behind");
        let mut sel = 0usize;
        for step in 0..6 {
            let mut input = egui::RawInput::default();
            if step % 2 == 1 {
                let key = egui::Key::Tab;
                input.events.push(egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    let r = ui.add(egui::Button::new("behind"));
                    ui.data_mut(|d| d.insert_temp(behind, r.id));
                });
                DialogWindow::modal("Test").show(ui.ctx(), |ui| {
                    segmented(ui, &mut sel, &["One", "Two"]);
                });
            });
        }
        let back: egui::Id = ctx.data(|d| d.get_temp(behind)).unwrap();
        let focused = ctx.memory(|m| m.focused());
        assert!(focused.is_some(), "Tab focuses something");
        assert_ne!(
            focused,
            Some(back),
            "the button behind the dialog is out of reach"
        );
    }

    #[test]
    fn a_disabled_segmented_control_cannot_be_changed() {
        let ctx = egui::Context::default();
        let mut sel = 0usize;
        for key in [egui::Key::Tab, egui::Key::ArrowRight, egui::Key::ArrowRight] {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            let _ = ctx.run_ui(input, |ui| {
                segmented_enabled(ui, false, &mut sel, &["One", "Two"]);
            });
        }
        assert_eq!(sel, 0);
    }

    #[test]
    fn enter_confirms_and_escape_cancels() {
        let both = || Footer::new().primary("Apply").secondary("Cancel");
        assert_eq!(press(None, both), FooterAction::None);
        assert_eq!(press(Some(egui::Key::Enter), both), FooterAction::Primary);
        assert_eq!(
            press(Some(egui::Key::Escape), both),
            FooterAction::Secondary
        );
    }

    #[test]
    fn enter_never_triggers_a_destructive_or_disabled_or_switched_off_action() {
        let destructive = || {
            Footer::new()
                .primary("Move to trash")
                .secondary("Cancel")
                .destructive()
        };
        assert_eq!(
            press(Some(egui::Key::Enter), destructive),
            FooterAction::None
        );
        assert_eq!(
            press(Some(egui::Key::Escape), destructive),
            FooterAction::Secondary
        );
        let disabled = || {
            Footer::new()
                .primary("Apply")
                .secondary("Cancel")
                .primary_enabled(false)
        };
        assert_eq!(press(Some(egui::Key::Enter), disabled), FooterAction::None);
        let multiline = || {
            Footer::new()
                .primary("Insert")
                .secondary("Cancel")
                .enter_confirms(false)
        };
        assert_eq!(press(Some(egui::Key::Enter), multiline), FooterAction::None);
    }

    #[test]
    fn a_dialog_with_only_a_main_button_closes_with_escape() {
        let only = || Footer::new().primary("Done");
        assert_eq!(press(Some(egui::Key::Escape), only), FooterAction::Primary);
        // with a utility button next to it Escape must not count as the main action
        let with_utility = || Footer::new().primary("Apply").utility("Reset");
        assert_eq!(
            press(Some(egui::Key::Escape), with_utility),
            FooterAction::None
        );
    }

    #[test]
    fn the_compact_density_is_smaller_than_the_standard_one_but_keeps_the_controls_usable() {
        let (s, c) = (Density::Standard.metrics(), Density::Compact.metrics());
        assert!(
            c.pad < s.pad && c.gap < s.gap && c.section < s.section && c.footer_pad < s.footer_pad
        );
        assert!(c.input_h < s.input_h && c.button_h < s.button_h);
        // (never smaller than the sizes agreed for compact panels)
        assert!(c.input_h >= 24.0 && c.button_h >= 26.0 && c.footer_pad >= 10.0 && c.pad >= 12);
        assert_eq!((s.pad, s.footer_pad, s.button_h), (16, 16.0, 30.0));
    }

    #[test]
    fn a_scrolling_dialog_hands_its_footer_over_and_answers_from_the_frame_before() {
        let ctx = egui::Context::default();
        ctx.data_mut(|d| d.insert_temp(defer_key(), true));
        ctx.data_mut(|d| d.insert_temp(answer_key(), FooterAction::Primary));
        let mut got = FooterAction::None;
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            got = footer(ui, Footer::new().primary("Apply").secondary("Cancel"));
        });
        assert_eq!(got, FooterAction::Primary);
        let spec = ctx
            .data(|d| d.get_temp::<FooterSpec>(spec_key()))
            .expect("the footer is kept for the dialog");
        assert_eq!(spec.primary.as_deref(), Some("Apply"));
        // the answer is used up
        assert!(
            ctx.data(|d| d.get_temp::<FooterAction>(answer_key()))
                .is_none()
        );
    }

    #[test]
    fn colours_blend_between_two_ends() {
        let (a, b) = (Color32::from_rgb(0, 0, 0), Color32::from_rgb(200, 100, 50));
        assert_eq!(blend(a, b, 0.0), a);
        assert_eq!(blend(a, b, 1.0), b);
        assert_eq!(blend(a, b, 0.5), Color32::from_rgb(100, 50, 25));
    }
}
