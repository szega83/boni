//! Applying paint gestures and displaying the paint tools panel.

use super::*;
use crate::paint::Tool;
use crate::textdraw;

impl App {
    pub(crate) fn commit_paint(&mut self, start: egui::Pos2, cur: egui::Pos2) {
        let (tool, width, filled) = (self.paint.tool, self.paint.width, self.paint.filled);
        let c = textdraw::pixel(if tool == Tool::Eraser {
            self.paint.bg
        } else {
            self.paint.color
        });
        let pts: Vec<(f32, f32)> = self.paint_pts.iter().map(|p| (p.x, p.y)).collect();
        let (a, b) = ((start.x, start.y), (cur.x, cur.y));
        // "Transp.": filled rectangles and ellipses are half transparent
        let fill_c = if filled && self.paint.transparent {
            image::Rgba([c[0], c[1], c[2], paint::TRANSP_ALPHA])
        } else {
            c
        };
        match tool {
            Tool::Pencil | Tool::Eraser => self.modify(|i| {
                let mut o = i.clone();
                paint::draw_polyline(&mut o, &pts, width, c);
                o
            }),
            Tool::Line => self.modify(|i| {
                let mut o = i.clone();
                paint::draw_line(&mut o, a, b, width, c);
                o
            }),
            Tool::Rect => self.modify(|i| {
                let mut o = i.clone();
                paint::draw_rect(&mut o, a, b, width, filled, fill_c);
                o
            }),
            Tool::Ellipse => self.modify(|i| {
                let mut o = i.clone();
                paint::draw_ellipse(&mut o, a, b, width, filled, fill_c);
                o
            }),
            Tool::Arrow => {
                let heads = (self.paint.arrow_start, self.paint.arrow_end);
                self.modify(|i| {
                    let mut o = i.clone();
                    paint::draw_arrow(&mut o, a, b, width, heads, c);
                    o
                })
            }
            Tool::Gradient => {
                let (c0, c1) = (self.paint.color, self.paint.bg);
                let region = self.sel_rect_px();
                self.modify(|i| {
                    let mut o = i.clone();
                    let r = region.unwrap_or((0, 0, i.width(), i.height()));
                    paint::linear_gradient(&mut o, r, a, b, c0, c1);
                    o
                });
            }
            Tool::Clone => {
                if let Some(off) = self.clone_off.take() {
                    self.modify(|i| {
                        let mut o = i.clone();
                        paint::clone_stroke(&mut o, &pts, width, off);
                        o
                    });
                }
            }
            Tool::Replace => {
                let (from, to, tol) = (self.paint.bg, self.paint.color, self.paint.tolerance);
                self.modify(|i| {
                    let mut o = i.clone();
                    paint::replace_stroke(&mut o, &pts, width, from, to, tol);
                    o
                });
            }
            Tool::Straighten => {
                if (a.0 - b.0).abs() + (a.1 - b.1).abs() >= 3.0 {
                    let deg = paint::straighten_angle(a, b);
                    let fill = textdraw::pixel(self.paint.bg);
                    self.modify(|i| ops::rotate_angle(i, deg, fill, true));
                    self.manual_zoom = None;
                    self.last_msg = format!("Rotated by {deg:.2} degrees");
                }
            }
            Tool::Measure => {
                let (len, ang) = paint::measure(a, b);
                self.measure_line = Some((start, cur));
                self.last_msg = format!("Length: {len:.1} px, angle: {ang:.1} degrees");
            }
            _ => {}
        }
        self.paint_pts.clear();
    }

    pub(crate) fn paint_click(&mut self, p: egui::Pos2) {
        let c = textdraw::pixel(if self.paint.tool == Tool::Eraser {
            self.paint.bg
        } else {
            self.paint.color
        });
        let (w, h) = match self.image_size() {
            Some((w, h)) => (w as f32, h as f32),
            None => return,
        };
        if p.x < 0.0 || p.y < 0.0 || p.x >= w || p.y >= h {
            return;
        }
        match self.paint.tool {
            Tool::Pencil | Tool::Eraser => {
                let width = self.paint.width;
                self.modify(|i| {
                    let mut o = i.clone();
                    paint::draw_polyline(&mut o, &[(p.x, p.y)], width, c);
                    o
                });
            }
            Tool::Text => {
                let col = self.paint.color;
                self.start_text(p.x as i32, p.y as i32, col);
            }
            Tool::Fill => {
                let tol = self.paint.tolerance;
                self.modify(|i| {
                    let mut o = i.clone();
                    paint::flood_fill(&mut o, p.x as u32, p.y as u32, c, tol);
                    o
                });
            }
            _ => {}
        }
    }

    /// The Paint tools: a vertical toolbar on the right side of the window (F12 or the palette button shows / hides it).
    /// The inside of the Paint panel: the tool buttons, then the settings the chosen tool uses. `close` is set by the x.
    fn paint_panel_content(&mut self, ui: &mut egui::Ui, close: &mut bool) {
        use crate::icons::{Icon, toggle};
        let tools = [
            (Tool::Select, Icon::ToolSelect, "Select"),
            (Tool::Pencil, Icon::ToolPencil, "Pencil"),
            (
                Tool::Eraser,
                Icon::ToolEraser,
                "Eraser (paints with the background colour)",
            ),
            (
                Tool::Clone,
                Icon::ToolClone,
                "Clone (right-click sets the source)",
            ),
            (
                Tool::Gradient,
                Icon::ToolGradient,
                "Gradient (colour to background colour)",
            ),
            (Tool::Text, Icon::ToolText, "Text"),
            (Tool::Line, Icon::ToolLine, "Line"),
            (Tool::Arrow, Icon::ToolArrow, "Arrow"),
            (Tool::Ellipse, Icon::ToolEllipse, "Ellipse"),
            (Tool::Rect, Icon::ToolRect, "Rectangle"),
            (Tool::Fill, Icon::ToolFill, "Fill"),
            (
                Tool::Replace,
                Icon::ToolReplace,
                "Colour replacer (background colour to colour)",
            ),
            (
                Tool::Straighten,
                Icon::ToolStraighten,
                "Straighten (drag along a line that should be horizontal)",
            ),
            (
                Tool::Measure,
                Icon::ToolMeasure,
                "Measure (distance and angle)",
            ),
        ];
        // the same fixed-height header row as the Effects bar, so that both titles sit at the same height
        crate::theme::panel_header(ui, |ui| {
            ui.label(
                egui::RichText::new(crate::i18n::tr("Paint"))
                    .strong()
                    .size(16.0),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::dialog_kit::close_button(ui) {
                    *close = true;
                }
            });
        });
        egui::Grid::new("paint_tools")
            .spacing([3.0, 3.0])
            .show(ui, |ui| {
                for (n, (t, icon, tip)) in tools.iter().enumerate() {
                    if toggle(ui, *icon, tip, self.paint.tool == *t) {
                        self.paint.tool = *t;
                    }
                    if n % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        let tip = tools
            .iter()
            .find(|t| t.0 == self.paint.tool)
            .map(|t| crate::i18n::tr(t.2))
            .unwrap_or_default();
        ui.label(egui::RichText::new(tip.split(" (").next().unwrap_or("")).strong());
        self.paint_tool_settings(ui);
    }

    /// Only the settings the chosen tool uses.
    fn paint_tool_settings(&mut self, ui: &mut egui::Ui) {
        // only the settings the chosen tool uses
        let o = self.paint.tool.options();
        if o.color || o.background {
            ui.separator();
            if o.color {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Colour"));
                    if o.background {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("\u{21c5}")
                                .on_hover_text(i18n::tr("Swap the colours"))
                                .clicked()
                            {
                                std::mem::swap(&mut self.paint.color, &mut self.paint.bg);
                            }
                        });
                    }
                });
                crate::colorpick::color_button(ui, &mut self.paint.color);
            }
            if o.background {
                ui.label(crate::i18n::tr("Background"));
                crate::colorpick::color_button(ui, &mut self.paint.bg);
            }
        }
        if o.width || o.filled || o.tolerance || o.arrow_heads {
            ui.separator();
        }
        if o.width {
            ui.label(crate::i18n::tr("Width:"));
            ui.add_sized(
                [ui.available_width().min(90.0), 24.0],
                egui::DragValue::new(&mut self.paint.width)
                    .range(1..=200)
                    .suffix(" px"),
            );
        }
        if o.filled {
            ui.checkbox(&mut self.paint.filled, i18n::tr("Filled"))
                .on_hover_text(crate::i18n::tr("Filled shapes"));
            ui.add_enabled(
                self.paint.filled,
                egui::Checkbox::new(&mut self.paint.transparent, i18n::tr("Transp.")),
            )
            .on_hover_text(crate::i18n::tr(
                "Filled rectangles and ellipses are half transparent",
            ));
        }
        if o.arrow_heads {
            ui.label(crate::i18n::tr("Arrow heads:"));
            ui.checkbox(&mut self.paint.arrow_start, i18n::tr("Start"));
            ui.checkbox(&mut self.paint.arrow_end, i18n::tr("End"));
        }
        if o.tolerance {
            ui.label(crate::i18n::tr("Tolerance:"));
            crate::dialog_kit::number_field(ui, &mut self.paint.tolerance, 0..=255, "");
        }
        if !o.hint.is_empty() {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(i18n::tr(o.hint))
                    .size(11.0)
                    .color(ui.visuals().weak_text_color()),
            );
        }
    }

    pub(crate) fn paint_panel(&mut self, ui: &mut egui::Ui) {
        if !self.paint.open {
            self.paint_h = 0.0;
            return;
        }
        let mut close = false;
        let mut needed = 0.0;
        egui::Panel::right("paint_panel")
            .resizable(false)
            .exact_size(PAINT_W)
            .show(ui, |ui| {
                // a scroll area as the last resort when the screen is too small for all the tools
                let out = egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.paint_panel_content(ui, &mut close);
                    });
                needed = out.content_size.y;
            });
        self.paint_h = if needed > 0.0 {
            needed + PAINT_PAD
        } else {
            self.paint_h
        };
        if close {
            self.paint.open = false;
        }
    }
}
