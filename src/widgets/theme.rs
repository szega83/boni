//! Colour themes: Light and Dark (Options > Theme, "System default" follows the desktop).
//! Only colours differ between the themes; sizes and positions are the same.

use eframe::egui::{self, Color32, Color32 as C};
use std::sync::atomic::{AtomicBool, Ordering};

pub const fn rgb(hex: u32) -> Color32 {
    let [_, red, green, blue] = hex.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

pub struct IconTones {
    pub base: Color32,
    pub shadow: Color32,
    pub highlight: Color32,
}

impl IconTones {
    const fn new(base: u32, shadow: u32, highlight: u32) -> Self {
        Self {
            base: rgb(base),
            shadow: rgb(shadow),
            highlight: rgb(highlight),
        }
    }
}

pub struct IconPalette {
    pub blue: IconTones,
    pub blue_mid: Color32,
    pub blue_detail: Color32,
    pub info_mark: Color32,
    pub gold: IconTones,
    pub gold_detail: Color32,
    pub teal: Color32,
    pub slate: IconTones,
    pub rose: IconTones,
}

pub struct Palette {
    pub title: C,
    pub chrome: C,
    pub canvas: C,
    pub ink: C,
    pub ink_off: C,
    pub sep: C,
    pub outline: C,
    pub hover: C,
    pub sel_border: C,
    /// The softer fill and border of a pressed tool / toolbar button.
    pub tool_fill: C,
    pub tool_border: C,
    /// Sliders and the main button: the empty rail, the filled part, the handle, and the main button's fill.
    pub rail: C,
    pub rail_fill: C,
    pub handle: C,
    pub primary: C,
    pub close_hover: C,
    pub control_hover: C,
    pub icons: IconPalette,
}

const LIGHT: Palette = Palette {
    title: C::from_rgb(242, 244, 247),
    chrome: C::from_rgb(247, 248, 250),
    canvas: C::from_rgb(212, 212, 212),
    ink: C::from_rgb(34, 38, 46),
    ink_off: C::from_rgb(180, 185, 194),
    sep: C::from_rgb(212, 216, 222),
    outline: C::from_rgb(176, 182, 192),
    hover: C::from_rgb(232, 236, 242),
    sel_border: C::from_rgb(45, 105, 200),
    tool_fill: C::from_rgb(227, 237, 248),
    tool_border: C::from_rgb(143, 179, 215),
    rail: C::from_rgb(218, 223, 231),
    rail_fill: C::from_rgb(111, 160, 220),
    handle: C::from_rgb(52, 112, 200),
    primary: C::from_rgb(45, 105, 200),
    close_hover: C::from_rgb(214, 62, 56),
    control_hover: C::from_gray(222),
    icons: IconPalette {
        blue: IconTones::new(0x326ead, 0x254972, 0xc4e4ff),
        blue_mid: rgb(0x72a9d8),
        blue_detail: rgb(0x326ead),
        info_mark: Color32::WHITE,
        gold: IconTones::new(0xe7a321, 0xb77b1c, 0xffcb61),
        gold_detail: rgb(0x754b0b),
        teal: rgb(0x168a9e),
        slate: IconTones::new(0x647c8b, 0x465a68, 0xb9c7d0),
        rose: IconTones::new(0xc76583, 0x984961, 0xf6b8ca),
    },
};

const DARK: Palette = Palette {
    title: C::from_rgb(23, 26, 33),
    chrome: C::from_rgb(31, 34, 40),
    canvas: C::from_rgb(24, 24, 24),
    ink: C::from_rgb(232, 235, 240),
    ink_off: C::from_rgb(90, 96, 108),
    sep: C::from_rgb(58, 63, 70),
    outline: C::from_rgb(64, 69, 78),
    hover: C::from_rgb(46, 51, 60),
    sel_border: C::from_rgb(90, 144, 203),
    tool_fill: C::from_rgb(43, 61, 78),
    tool_border: C::from_rgb(77, 116, 154),
    rail: C::from_rgb(52, 57, 66),
    rail_fill: C::from_rgb(89, 150, 208),
    handle: C::from_rgb(145, 189, 232),
    primary: C::from_rgb(53, 109, 167),
    close_hover: C::from_rgb(196, 52, 46),
    control_hover: C::from_rgb(50, 55, 64),
    icons: IconPalette {
        blue: IconTones::new(0x75b7f5, 0x517ea8, 0xcee8fb),
        blue_mid: rgb(0x9acbf4),
        blue_detail: rgb(0x29496a),
        info_mark: rgb(0x203b55),
        gold: IconTones::new(0xffc65a, 0xc18a3d, 0xffdb8b),
        gold_detail: rgb(0x805418),
        teal: rgb(0x52d3de),
        slate: IconTones::new(0xaec3d0, 0x748e9e, 0xd7e2e9),
        rose: IconTones::new(0xf49ab4, 0xbc718a, 0xffcfdd),
    },
};

static IS_DARK: AtomicBool = AtomicBool::new(false);

/// Called every frame with the theme that is in effect.
pub fn set_dark(dark: bool) {
    IS_DARK.store(dark, Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    IS_DARK.load(Ordering::Relaxed)
}

pub fn pal() -> &'static Palette {
    if is_dark() { &DARK } else { &LIGHT }
}

/// The grey (#D4D4D4) that `Settings::view_bg` starts with; in the dark theme it stands for "the theme's own canvas"
/// (#181818). The blue-grey that earlier versions started with counts as the default too.
pub const LIGHT_CANVAS: [u8; 3] = [212, 212, 212];
const OLD_LIGHT_CANVAS: [u8; 3] = [216, 220, 227];

/// The colour of the picture area.
pub fn canvas_color(view_bg: [u8; 3]) -> C {
    if view_bg == OLD_LIGHT_CANVAS {
        return canvas_color(LIGHT_CANVAS);
    }
    if is_dark() && view_bg == LIGHT_CANVAS {
        DARK.canvas
    } else {
        C::from_rgb(view_bg[0], view_bg[1], view_bg[2])
    }
}

/// Space above and below the title row of the Effects and Paint bars (points): between the toolbar's line and the
/// row's buttons, and between the buttons and the line under the row.
pub const HEADER_GAP: f32 = 5.0;
/// Height of the title row: that of its buttons.
pub const HEADER_ROW_H: f32 = 28.0;
/// The top margin the side panels' own frame already adds.
const PANEL_FRAME_TOP: f32 = 2.0;

/// The title row of a side bar with the line under it. The row's contents are centred in the row, and the row sits
/// exactly [`HEADER_GAP`] below the top and above the line, so the Effects and Paint titles line up.
pub fn panel_header(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.add_space((HEADER_GAP - PANEL_FRAME_TOP).max(0.0));
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), HEADER_ROW_H),
        egui::Layout::left_to_right(egui::Align::Center),
        add_contents,
    );
    let sp = ui.spacing().item_spacing.y;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), (HEADER_GAP - sp).max(0.0) + 1.8),
        egui::Sense::hover(),
    );
    let y = rect.bottom() - 0.5;
    ui.painter().line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        egui::Stroke::new(1.0, pal().sep),
    );
}

/// A slider in the style of the toolbar buttons: a thin rounded rail, the part up to the handle in the accent colour,
/// a round handle without an outline, and the value box beside it. Same builder methods as `egui::Slider`.
pub struct Slider<'a> {
    get_set: Box<dyn FnMut(Option<f64>) -> f64 + 'a>,
    range: (f64, f64),
    integer: bool,
    suffix: String,
    text: String,
    log: bool,
    step: Option<f64>,
    /// A small mark on the rail (the neutral or default value).
    mark: Option<f64>,
}

impl<'a> Slider<'a> {
    pub fn new<N: egui::emath::Numeric>(
        value: &'a mut N,
        range: std::ops::RangeInclusive<N>,
    ) -> Self {
        let (lo, hi) = (range.start().to_f64(), range.end().to_f64());
        let get_set = move |new: Option<f64>| {
            if let Some(v) = new {
                *value = N::from_f64(v);
            }
            value.to_f64()
        };
        Slider {
            get_set: Box::new(get_set),
            range: (lo.min(hi), lo.max(hi)),
            integer: N::INTEGRAL,
            suffix: String::new(),
            text: String::new(),
            log: false,
            step: None,
            mark: None,
        }
    }

    pub fn suffix(mut self, s: impl ToString) -> Self {
        self.suffix = s.to_string();
        self
    }

    pub fn text(mut self, s: impl ToString) -> Self {
        self.text = s.to_string();
        self
    }

    pub fn logarithmic(mut self, on: bool) -> Self {
        self.log = on;
        self
    }

    /// Draws a small mark on the rail at `value` (where the neutral setting is).
    pub fn mark(mut self, value: f64) -> Self {
        self.mark = Some(value);
        self
    }

    pub fn step_by(mut self, step: f64) -> Self {
        self.step = Some(step);
        self
    }

    /// Position of the value on the rail, 0 - 1.
    fn to_t(&self, v: f64) -> f64 {
        let (lo, hi) = self.range;
        if hi <= lo {
            return 0.0;
        }
        if self.log && lo > 0.0 {
            ((v.max(lo)).ln() - lo.ln()) / (hi.ln() - lo.ln())
        } else {
            (v - lo) / (hi - lo)
        }
        .clamp(0.0, 1.0)
    }

    /// The value `steps` keyboard / wheel steps away: whole numbers step by 1, others by the step size or a hundredth
    /// of the range.
    fn stepped(&self, v: f64, steps: f64) -> f64 {
        let (lo, hi) = self.range;
        let next = if self.integer {
            v + steps
        } else if let Some(st) = self.step {
            v + steps * st
        } else {
            self.from_t(self.to_t(v) + steps * 0.01)
        };
        let next = if self.integer { next.round() } else { next };
        next.clamp(lo, hi)
    }

    fn from_t(&self, t: f64) -> f64 {
        let (lo, hi) = self.range;
        let t = t.clamp(0.0, 1.0);
        let v = if self.log && lo > 0.0 {
            (lo.ln() + t * (hi.ln() - lo.ln())).exp()
        } else {
            lo + t * (hi - lo)
        };
        let v = match self.step {
            Some(st) if st > 0.0 => (v / st).round() * st,
            _ => v,
        };
        (if self.integer { v.round() } else { v }).clamp(lo, hi)
    }
}

/// Draws the slider (see [`Slider`]).
pub fn slider(ui: &mut egui::Ui, mut s: Slider<'_>) -> egui::Response {
    let p = pal();
    let mut changed = false;
    let mut response = ui
        .horizontal(|ui| {
            let enabled = ui.is_enabled();
            let (rect, resp) = ui.allocate_exact_size(
                egui::vec2(ui.spacing().slider_width, 20.0),
                egui::Sense::click_and_drag(),
            );
            if enabled {
                // arrow keys and the mouse wheel move the handle too (the value box takes typed numbers)
                let mut steps = 0.0f32;
                if resp.has_focus() {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            resp.id,
                            egui::EventFilter {
                                horizontal_arrows: true,
                                vertical_arrows: true,
                                ..Default::default()
                            },
                        )
                    });
                    ui.input_mut(|i| {
                        for (key, d) in [
                            (egui::Key::ArrowRight, 1.0),
                            (egui::Key::ArrowUp, 1.0),
                            (egui::Key::ArrowLeft, -1.0),
                            (egui::Key::ArrowDown, -1.0),
                            (egui::Key::PageUp, 10.0),
                            (egui::Key::PageDown, -10.0),
                        ] {
                            while i.consume_key(egui::Modifiers::NONE, key) {
                                steps += d;
                            }
                        }
                    });
                    let (home, end) = ui.input_mut(|i| {
                        (
                            i.consume_key(egui::Modifiers::NONE, egui::Key::Home),
                            i.consume_key(egui::Modifiers::NONE, egui::Key::End),
                        )
                    });
                    if home || end {
                        let v = if home { s.range.0 } else { s.range.1 };
                        if v != (s.get_set)(None) {
                            (s.get_set)(Some(v));
                            changed = true;
                        }
                    }
                }
                if resp.hovered() {
                    let acc_id = resp.id.with("wheel");
                    let delta = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
                    if delta != 0.0 {
                        let mut acc: f32 =
                            ui.data(|d| d.get_temp(acc_id)).unwrap_or(0.0) + delta / 24.0;
                        let whole = acc.trunc();
                        acc -= whole;
                        ui.data_mut(|d| d.insert_temp(acc_id, acc));
                        steps += whole;
                    }
                }
                if steps != 0.0 {
                    let cur = (s.get_set)(None);
                    let v = s.stepped(cur, steps as f64);
                    if v != cur {
                        (s.get_set)(Some(v));
                        changed = true;
                    }
                }
            }
            let handle_r = 8.0;
            let (x0, x1) = (rect.left() + handle_r, rect.right() - handle_r);
            if enabled {
                if let (true, Some(pos)) = (
                    resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on(),
                    resp.interact_pointer_pos(),
                ) {
                    let v = s.from_t(((pos.x - x0) / (x1 - x0)) as f64);
                    if v != (s.get_set)(None) {
                        (s.get_set)(Some(v));
                        changed = true;
                    }
                }
            }
            let fade = |c: C| if enabled { c } else { c.gamma_multiply(0.4) };
            let cur = (s.get_set)(None);
            let t = s.to_t(cur) as f32;
            let cx = x0 + (x1 - x0) * t;
            let cy = rect.center().y;
            let rail = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 2.0, cy - 3.0),
                egui::pos2(rect.right() - 2.0, cy + 3.0),
            );
            ui.painter().rect_filled(rail, 3.0, fade(p.rail));
            ui.painter().rect_filled(
                egui::Rect::from_min_max(
                    rail.min,
                    egui::pos2(cx.max(rail.left() + 6.0), rail.max.y),
                ),
                3.0,
                fade(p.rail_fill),
            );
            if let Some(m) = s.mark {
                let mx = x0 + (x1 - x0) * s.to_t(m) as f32;
                ui.painter().rect_filled(
                    egui::Rect::from_center_size(egui::pos2(mx, cy), egui::vec2(2.0, 10.0)),
                    1.0,
                    fade(p.ink.gamma_multiply(0.5)),
                );
            }
            let r = if enabled && (resp.hovered() || resp.dragged()) {
                handle_r + 1.0
            } else {
                handle_r
            };
            ui.painter()
                .circle_filled(egui::pos2(cx, cy), r, fade(p.handle));
            if enabled && resp.has_focus() {
                ui.painter().circle_stroke(
                    egui::pos2(cx, cy),
                    r + 2.5,
                    egui::Stroke::new(1.5, p.handle.gamma_multiply(0.55)),
                );
            }
            // the value box
            let (lo, hi) = s.range;
            let speed = ((hi - lo) / 200.0).max(if s.integer { 1.0 } else { 0.01 });
            let mut dv = egui::DragValue::from_get_set(&mut s.get_set)
                .range(lo..=hi)
                .speed(speed);
            if !s.suffix.is_empty() {
                dv = dv.suffix(s.suffix.clone());
            }
            if s.integer {
                dv = dv.max_decimals(0);
            } else if s.step.is_none() {
                dv = dv.max_decimals(3);
            }
            if ui.add(dv).changed() {
                changed = true;
            }
            if !s.text.is_empty() {
                ui.label(s.text.clone());
            }
            resp
        })
        .inner;
    if changed {
        response.mark_changed();
    }
    response
}

pub fn preference(n: u8) -> egui::ThemePreference {
    match n {
        1 => egui::ThemePreference::Light,
        2 => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    }
}

pub fn visuals(dark: bool) -> egui::Visuals {
    let p = if dark { &DARK } else { &LIGHT };
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let ink = p.ink;
    v.panel_fill = p.chrome;
    v.window_fill = if dark {
        C::from_rgb(34, 37, 44)
    } else {
        C::from_rgb(250, 251, 252)
    };
    v.extreme_bg_color = if dark {
        C::from_rgb(20, 23, 29)
    } else {
        C::WHITE
    };
    v.faint_bg_color = if dark {
        C::from_rgb(36, 40, 47)
    } else {
        C::from_rgb(242, 244, 247)
    };
    v.selection.bg_fill = if dark {
        C::from_rgb(74, 134, 220)
    } else {
        C::from_rgb(45, 105, 200)
    };
    v.selection.stroke = egui::Stroke::new(1.0, C::WHITE);
    v.hyperlink_color = p.sel_border;
    v.window_corner_radius = egui::CornerRadius::same(11);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.window_stroke = egui::Stroke::new(1.0, p.outline);
    v.widgets.noninteractive.bg_stroke.color = p.sep;
    v.widgets.noninteractive.fg_stroke.color = ink;
    let r = egui::CornerRadius::same(6);
    let (inactive, hovered, active, border, hot) = if dark {
        (
            C::from_rgb(42, 46, 54),
            C::from_rgb(52, 58, 68),
            C::from_rgb(52, 74, 99),
            C::from_rgb(70, 76, 88),
            C::from_rgb(98, 112, 136),
        )
    } else {
        (
            C::from_rgb(238, 241, 245),
            C::from_rgb(228, 233, 240),
            C::from_rgb(214, 230, 250),
            C::from_rgb(208, 213, 221),
            C::from_rgb(170, 184, 206),
        )
    };
    for (w, fill, stroke) in [
        (&mut v.widgets.inactive, inactive, border),
        (&mut v.widgets.hovered, hovered, hot),
        (&mut v.widgets.active, active, p.sel_border),
        (&mut v.widgets.open, hovered, hot),
    ] {
        w.corner_radius = r;
        w.weak_bg_fill = fill;
        w.bg_fill = fill;
        w.bg_stroke = egui::Stroke::new(1.0, stroke);
        w.fg_stroke.color = ink;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_steps_by_keyboard_and_wheel_stay_inside_the_range() {
        let mut n = 5i32;
        let s = Slider::new(&mut n, 0..=10);
        assert_eq!(s.stepped(5.0, 1.0), 6.0);
        assert_eq!(s.stepped(5.0, -3.0), 2.0);
        assert_eq!(s.stepped(9.0, 10.0), 10.0, "PageUp stops at the end");
        assert_eq!(s.stepped(1.0, -10.0), 0.0);
        let mut f = 0.5f32;
        let s = Slider::new(&mut f, 0.0..=1.0);
        assert!(
            (s.stepped(0.5, 1.0) - 0.51).abs() < 1e-9,
            "a hundredth of the range"
        );
        let mut r = 0.0f64;
        let s = Slider::new(&mut r, 0.0..=360.0).step_by(0.1);
        assert!((s.stepped(10.0, 1.0) - 10.1).abs() < 1e-9);
    }

    #[test]
    fn preference_numbers_and_canvas_default() {
        assert_eq!(preference(0), egui::ThemePreference::System);
        assert_eq!(preference(1), egui::ThemePreference::Light);
        assert_eq!(preference(2), egui::ThemePreference::Dark);
        set_dark(false);
        assert_eq!(canvas_color(LIGHT_CANVAS), LIGHT.canvas);
        set_dark(true);
        assert_eq!(canvas_color(LIGHT_CANVAS), DARK.canvas);
        assert_eq!(DARK.canvas, C::from_rgb(0x18, 0x18, 0x18));
        assert_eq!(LIGHT.canvas, C::from_rgb(0xd4, 0xd4, 0xd4));
        assert_eq!(
            canvas_color([216, 220, 227]),
            DARK.canvas,
            "the old default counts as the default"
        );
        // a colour the user chose stays in both themes
        assert_eq!(canvas_color([1, 2, 3]), C::from_rgb(1, 2, 3));
        set_dark(false);
    }
}

/// A menu (or sub-menu) button whose menu scrolls when the window is too small to show all of it. egui's own menus have
/// no scrolling and would run off the screen; the entries below the edge could not be reached.
pub fn menu_button(
    ui: &mut egui::Ui,
    title: impl Into<egui::WidgetText>,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.menu_button(title, |ui| {
        // (a little less than the whole window: the menu may move up to fit; the scroll bar appears only when needed)
        let max_h = (ui.ctx().content_rect().height() - 16.0).max(80.0);
        // (egui hands the menu only the room below its button; it is let to grow and the menu is moved up to fit)
        ui.set_max_height(max_h);
        egui::ScrollArea::vertical()
            .max_height(max_h)
            .auto_shrink([true, true])
            .show(ui, add_contents);
    });
}
