//! The colour button used everywhere in the program: a swatch that opens a picker with an eyedropper
//! ("pick from the image"), basic and recent colours, a hex field, RGB sliders and the hue / saturation square.

use eframe::egui;

const RECENT_MAX: usize = 12;

fn target_key() -> egui::Id {
    egui::Id::NULL.with("eyedropper_target")
}
fn result_key() -> egui::Id {
    egui::Id::NULL.with("eyedropper_result")
}
fn recent_key() -> egui::Id {
    egui::Id::NULL.with("recent_colours")
}
fn avail_key() -> egui::Id {
    egui::Id::NULL.with("eyedropper_available")
}

/// True while the program waits for a click in the picture to take a colour from.
pub(crate) fn eyedropper_active(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<egui::Id>(target_key())).is_some()
}

/// The program tells the pickers every frame whether a picture is on screen to pick from.
pub(crate) fn set_available(ctx: &egui::Context, yes: bool) {
    ctx.data_mut(|d| d.insert_temp(avail_key(), yes));
}

pub(crate) fn cancel(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<egui::Id>(target_key()));
    ctx.request_repaint();
}

/// A colour was clicked in the picture: hand it to the button that asked.
pub(crate) fn finish(ctx: &egui::Context, rgb: [u8; 3]) {
    let target = ctx.data(|d| d.get_temp::<egui::Id>(target_key()));
    if let Some(t) = target {
        ctx.data_mut(|d| {
            d.insert_temp(result_key(), (t, rgb));
            d.remove::<egui::Id>(target_key());
        });
        remember(ctx, rgb);
        ctx.request_repaint();
    }
}

fn remember(ctx: &egui::Context, rgb: [u8; 3]) {
    ctx.data_mut(|d| {
        let list = d.get_temp_mut_or_insert_with::<Vec<[u8; 3]>>(recent_key(), Vec::new);
        list.retain(|c| *c != rgb);
        list.insert(0, rgb);
        list.truncate(RECENT_MAX);
    });
}

fn swatch(ui: &mut egui::Ui, rgb: [u8; 3], size: f32, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    ui.painter()
        .rect_filled(rect, 2.0, egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    let stroke = if selected {
        egui::Stroke::new(2.0, egui::Color32::from_rgb(30, 110, 220))
    } else if resp.hovered() {
        egui::Stroke::new(1.5, egui::Color32::from_gray(60))
    } else {
        egui::Stroke::new(1.0, egui::Color32::from_gray(150))
    };
    ui.painter()
        .rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Inside);
    resp.on_hover_text(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]))
}

pub(crate) fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

pub(crate) fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let t = s.trim().trim_start_matches('#');
    let t: String = if t.len() == 3 {
        t.chars().flat_map(|c| [c, c]).collect()
    } else {
        t.to_string()
    };
    if t.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(&t, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// A small eyedropper: a slanted barrel with a bulb at the top and a tip at the bottom left.
fn eyedropper_glyph(painter: &egui::Painter, r: egui::Rect, ink: egui::Color32) {
    let st = egui::Stroke::new(1.4, ink);
    let p = |x: f32, y: f32| {
        egui::pos2(
            r.left() + x / 14.0 * r.width(),
            r.top() + y / 14.0 * r.height(),
        )
    };
    // barrel
    painter.line_segment([p(2.0, 12.0), p(9.0, 5.0)], egui::Stroke::new(2.6, ink));
    // tip
    painter.line_segment([p(1.0, 13.0), p(2.2, 11.8)], st);
    // bulb / head
    painter.line_segment([p(8.0, 3.5), p(11.5, 7.0)], egui::Stroke::new(2.0, ink));
    painter.line_segment([p(10.2, 1.4), p(12.6, 3.8)], egui::Stroke::new(2.4, ink));
}

/// Hue, saturation and value (all 0..1, like the usual colour dialogs) of a colour.
fn hsv_of(rgb: [u8; 3]) -> [f32; 3] {
    let (h, s, v) = egui::ecolor::hsv_from_rgb([
        rgb[0] as f32 / 255.0,
        rgb[1] as f32 / 255.0,
        rgb[2] as f32 / 255.0,
    ]);
    [h, s, v]
}

fn rgb_of(hsv: [f32; 3]) -> [u8; 3] {
    let c = egui::ecolor::rgb_from_hsv((hsv[0], hsv[1], hsv[2]));
    [
        (c[0] * 255.0).round() as u8,
        (c[1] * 255.0).round() as u8,
        (c[2] * 255.0).round() as u8,
    ]
}

fn to_color32(rgb: [u8; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// A rectangle painted with a colour function (the gradients of the picker): a small grid of vertices, so that the colours
/// between the corners are right.
fn gradient_mesh(
    ui: &egui::Ui,
    rect: egui::Rect,
    nx: usize,
    ny: usize,
    color_at: impl Fn(f32, f32) -> egui::Color32,
) {
    let mut mesh = egui::Mesh::default();
    let uv = egui::pos2(0.0, 0.0);
    for j in 0..=ny {
        let t = j as f32 / ny as f32;
        for i in 0..=nx {
            let u = i as f32 / nx as f32;
            let pos = egui::pos2(
                rect.left() + u * rect.width(),
                rect.top() + t * rect.height(),
            );
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv,
                color: color_at(u, t),
            });
        }
    }
    let row = (nx + 1) as u32;
    for j in 0..ny as u32 {
        for i in 0..nx as u32 {
            let k = j * row + i;
            mesh.indices
                .extend([k, k + 1, k + row + 1, k, k + row + 1, k + row]);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Arrow keys move a picker control that has the keyboard focus: one step, ten with Shift. Returns (dx, dy) in steps.
fn arrow_steps(ui: &egui::Ui, resp: &egui::Response) -> (f32, f32) {
    if !resp.has_focus() {
        return (0.0, 0.0);
    }
    let mut d = (0.0, 0.0);
    ui.input_mut(|i| {
        let step = if i.modifiers.shift { 10.0 } else { 1.0 };
        for (key, dx, dy) in [
            (egui::Key::ArrowLeft, -1.0, 0.0),
            (egui::Key::ArrowRight, 1.0, 0.0),
            (egui::Key::ArrowUp, 0.0, 1.0),
            (egui::Key::ArrowDown, 0.0, -1.0),
        ] {
            if i.consume_key(egui::Modifiers::NONE, key)
                || i.consume_key(egui::Modifiers::SHIFT, key)
            {
                d.0 += dx * step;
                d.1 += dy * step;
            }
        }
    });
    d
}

/// The saturation / value square and the hue bar. True when the colour was changed.
fn hsv_controls(ui: &mut egui::Ui, hsv: &mut [f32; 3], width: f32) -> bool {
    let pal = crate::theme::pal();
    let mut changed = false;
    // square: saturation to the right, value upwards
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(width, 140.0), egui::Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos() {
        hsv[1] = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        hsv[2] = ((rect.bottom() - pos.y) / rect.height()).clamp(0.0, 1.0);
        changed = true;
    }
    let (dx, dy) = arrow_steps(ui, &resp);
    if dx != 0.0 || dy != 0.0 {
        hsv[1] = (hsv[1] + dx / 100.0).clamp(0.0, 1.0);
        hsv[2] = (hsv[2] + dy / 100.0).clamp(0.0, 1.0);
        changed = true;
    }
    let hue = hsv[0];
    gradient_mesh(ui, rect, 16, 16, |u, t| {
        to_color32(rgb_of([hue, u, 1.0 - t]))
    });
    ui.painter().rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0, pal.outline),
        egui::StrokeKind::Inside,
    );
    let thumb = egui::pos2(
        rect.left() + hsv[1] * rect.width(),
        rect.bottom() - hsv[2] * rect.height(),
    );
    ui.painter().circle_stroke(
        thumb,
        6.5,
        egui::Stroke::new(3.0, egui::Color32::from_black_alpha(110)),
    );
    ui.painter()
        .circle_stroke(thumb, 6.0, egui::Stroke::new(2.0, egui::Color32::WHITE));
    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(1.5),
            3.0,
            egui::Stroke::new(1.5, pal.sel_border),
            egui::StrokeKind::Outside,
        );
    }
    let resp = resp.on_hover_text(crate::i18n::tr(
        "Saturation and brightness (arrow keys fine-tune)",
    ));
    let _ = resp;

    // hue bar
    let (bar, resp) =
        ui.allocate_exact_size(egui::vec2(width, 16.0), egui::Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos() {
        hsv[0] = ((pos.x - bar.left()) / bar.width()).clamp(0.0, 0.9999);
        changed = true;
    }
    let (dx, _) = arrow_steps(ui, &resp);
    if dx != 0.0 {
        hsv[0] = (hsv[0] + dx / 360.0).rem_euclid(1.0);
        changed = true;
    }
    gradient_mesh(ui, bar, 24, 1, |u, _| {
        to_color32(rgb_of([u.min(0.9999), 1.0, 1.0]))
    });
    ui.painter().rect_stroke(
        bar,
        2.0,
        egui::Stroke::new(1.0, pal.outline),
        egui::StrokeKind::Inside,
    );
    let x = bar.left() + hsv[0] * bar.width();
    let handle = egui::Rect::from_center_size(
        egui::pos2(x, bar.center().y),
        egui::vec2(6.0, bar.height() + 6.0),
    );
    ui.painter().rect_stroke(
        handle.expand(1.0),
        3.0,
        egui::Stroke::new(1.0, egui::Color32::from_black_alpha(130)),
        egui::StrokeKind::Outside,
    );
    ui.painter().rect_filled(handle, 2.0, egui::Color32::WHITE);
    if resp.has_focus() {
        ui.painter().rect_stroke(
            bar.expand(2.0),
            3.0,
            egui::Stroke::new(1.5, pal.sel_border),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_text(crate::i18n::tr("Hue (arrow keys fine-tune)"));
    changed
}

/// A colour swatch button. Clicking it opens the picker; the colour in `rgb` changes as it is edited.
pub(crate) fn color_button(ui: &mut egui::Ui, rgb: &mut [u8; 3]) -> egui::Response {
    let ctx = ui.ctx().clone();
    let popup_id = ui.auto_id_with("colorpick_popup");
    let (rect, mut resp) = ui.allocate_exact_size(
        egui::vec2(44.0, ui.spacing().interact_size.y.max(20.0)),
        egui::Sense::click(),
    );
    let open = egui::Popup::is_id_open(&ctx, popup_id);
    let col = egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    let vis = ui.style().interact_selectable(&resp, open);
    ui.painter().rect_filled(rect.shrink(1.0), 3.0, col);
    // (a visible edge also for white and black swatches, on both themes)
    let edge = if open || resp.hovered() || resp.has_focus() {
        egui::Stroke::new(1.5, crate::theme::pal().sel_border)
    } else {
        egui::Stroke::new(1.0, crate::theme::pal().outline)
    };
    let _ = vis;
    ui.painter()
        .rect_stroke(rect, 3.0, edge, egui::StrokeKind::Inside);

    // a colour that was taken from the picture for this button
    let got = ctx.data(|d| d.get_temp::<(egui::Id, [u8; 3])>(result_key()));
    if let Some((id, c)) = got {
        if id == resp.id {
            *rgb = c;
            ctx.data_mut(|d| d.remove::<(egui::Id, [u8; 3])>(result_key()));
            resp.mark_changed();
        }
    }
    resp = resp.on_hover_text(crate::i18n::tr("Click to choose a colour"));

    let button_id = resp.id;
    let mut picked_up_eyedropper = false;
    let mut close_picker = false;
    // below the swatch when there is room, otherwise above, otherwise beside it; always inside the window
    const ALTERNATIVES: [egui::RectAlign; 7] = [
        egui::RectAlign::TOP_START,
        egui::RectAlign::BOTTOM_END,
        egui::RectAlign::TOP_END,
        egui::RectAlign::RIGHT_START,
        egui::RectAlign::LEFT_START,
        egui::RectAlign::RIGHT_END,
        egui::RectAlign::LEFT_END,
    ];
    egui::Popup::menu(&resp)
        .id(popup_id)
        .align(egui::RectAlign::BOTTOM_START)
        .align_alternatives(&ALTERNATIVES)
        .gap(4.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            use crate::dialog_kit as kit;
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                let pal = crate::theme::pal();
                let width = 252.0;
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                // (a menu draws its buttons without a frame; the picker wants the usual outline)
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1.0, pal.outline);
                ui.set_min_width(width);
                ui.set_max_width(width);
                // the colour the picker was opened with, to compare with and to go back to
                let orig_key = popup_id.with("orig");
                let orig =
                    ui.data_mut(|d| *d.get_temp_mut_or_insert_with::<[u8; 3]>(orig_key, || *rgb));
                let mut changed = false;

                // header: the same look as the dialogs (left aligned title, close button, line)
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(crate::i18n::tr("Choose colour"))
                            .strong()
                            .size(14.5)
                            .color(pal.ink),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::close_button(ui) {
                            close_picker = true;
                        }
                    });
                });
                let (line, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(line, 0.0, pal.sep);

                // hue / saturation / value: the hue is kept while the colour is grey or black
                let hsv_key = popup_id.with("hsv");
                let mut hsv = ui
                    .data(|d| d.get_temp::<([f32; 3], [u8; 3])>(hsv_key))
                    .filter(|(_, c)| c == rgb)
                    .map(|(h, _)| h)
                    .unwrap_or_else(|| hsv_of(*rgb));
                if hsv_controls(ui, &mut hsv, width) {
                    *rgb = rgb_of(hsv);
                    changed = true;
                }
                ui.data_mut(|d| d.insert_temp(hsv_key, (hsv, *rgb)));

                // old | new, the hex code and the way back to the colour the picker was opened with
                ui.horizontal(|ui| {
                    let (r, resp) =
                        ui.allocate_exact_size(egui::vec2(60.0, 26.0), egui::Sense::hover());
                    let half = r.width() / 2.0;
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(r.min, egui::vec2(half, r.height())),
                        0.0,
                        egui::Color32::from_rgb(orig[0], orig[1], orig[2]),
                    );
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            r.min + egui::vec2(half, 0.0),
                            egui::vec2(half, r.height()),
                        ),
                        0.0,
                        egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                    );
                    ui.painter().rect_stroke(
                        r,
                        3.0,
                        egui::Stroke::new(1.0, pal.outline),
                        egui::StrokeKind::Inside,
                    );
                    resp.on_hover_text(crate::i18n::tr(
                        "Left: the colour the picker was opened with. Right: the new colour.",
                    ));
                    ui.label(egui::RichText::new(crate::i18n::tr("Hex")).color(kit::muted()));
                    let hk = popup_id.with("hex");
                    let mut text = ui
                        .data(|d| d.get_temp::<(String, [u8; 3])>(hk))
                        .filter(|(_, c)| c == rgb)
                        .map(|(t, _)| t)
                        .unwrap_or_else(|| hex(*rgb));
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .desired_width(78.0)
                            .margin(egui::vec2(6.0, 4.0)),
                    );
                    if te.changed() {
                        if let Some(c) = parse_hex(&text) {
                            *rgb = c;
                            changed = true;
                        }
                    }
                    ui.data_mut(|d| d.insert_temp(hk, (text, *rgb)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::button(
                            ui,
                            &crate::i18n::tr("Reset"),
                            kit::ButtonKind::Tertiary,
                            *rgb != orig,
                        )
                        .on_hover_text(crate::i18n::tr(
                            "Back to the colour this picker was opened with",
                        ))
                        .clicked()
                        {
                            *rgb = orig;
                            changed = true;
                        }
                    });
                });

                // R G B
                ui.horizontal(|ui| {
                    // (the number fields look like the other input fields)
                    let field_fill = ui.visuals().extreme_bg_color;
                    ui.visuals_mut().widgets.inactive.bg_fill = field_fill;
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = field_fill;
                    for (i, name) in ["R", "G", "B"].into_iter().enumerate() {
                        ui.label(egui::RichText::new(name).color(kit::muted()));
                        let mut v = rgb[i];
                        if ui
                            .add_sized(
                                [62.0, 24.0],
                                egui::DragValue::new(&mut v).range(0..=255).speed(0.5),
                            )
                            .changed()
                        {
                            rgb[i] = v;
                            changed = true;
                        }
                    }
                });

                let recent: Vec<[u8; 3]> = ui
                    .data(|d| d.get_temp::<Vec<[u8; 3]>>(recent_key()))
                    .unwrap_or_default();
                if !recent.is_empty() {
                    ui.label(
                        egui::RichText::new(crate::i18n::tr("Recent colours"))
                            .size(12.0)
                            .color(kit::muted()),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                        for c in &recent {
                            if swatch(ui, *c, 20.0, *c == *rgb).clicked() {
                                *rgb = *c;
                                changed = true;
                            }
                        }
                    });
                }

                let (line, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 1.0),
                    egui::Sense::hover(),
                );
                ui.painter().rect_filled(line, 0.0, pal.sep);
                let avail = ui
                    .data(|d| d.get_temp::<bool>(avail_key()))
                    .unwrap_or(false);
                let b = kit::button_with_glyph(ui, "Pick from image", avail, eyedropper_glyph);
                if b.on_hover_text(crate::i18n::tr(
                    "Click a pixel of the picture to take its colour (Esc cancels)",
                ))
                .on_disabled_hover_text(crate::i18n::tr("Open a picture first"))
                .clicked()
                {
                    picked_up_eyedropper = true;
                }
                if changed {
                    resp.mark_changed();
                }
            });
        });
    if !egui::Popup::is_id_open(&ctx, popup_id) {
        ctx.data_mut(|d| d.remove::<[u8; 3]>(popup_id.with("orig")));
    }
    if close_picker {
        egui::Popup::close_id(&ctx, popup_id);
    }
    if picked_up_eyedropper {
        egui::Popup::close_id(&ctx, popup_id);
        ctx.data_mut(|d| d.insert_temp(target_key(), button_id));
        ctx.request_repaint();
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hsv_square_gives_the_colour_back() {
        for rgb in [
            [0u8, 0, 0],
            [255, 255, 255],
            [12, 200, 99],
            [255, 0, 128],
            [128, 128, 128],
            [3, 2, 1],
        ] {
            assert_eq!(rgb_of(hsv_of(rgb)), rgb, "{rgb:?}");
        }
        // pure red at the right-hand top corner of the square
        assert_eq!(rgb_of([0.0, 1.0, 1.0]), [255, 0, 0]);
    }

    #[test]
    fn hex_round_trip() {
        assert_eq!(hex([255, 0, 128]), "#FF0080");
        assert_eq!(parse_hex("#ff0080"), Some([255, 0, 128]));
        assert_eq!(parse_hex("f08"), Some([255, 0, 136]));
        assert_eq!(parse_hex("12345"), None);
        assert_eq!(parse_hex("zzzzzz"), None);
    }

    #[test]
    fn eyedropper_hands_the_colour_to_the_button_that_asked() {
        let ctx = egui::Context::default();
        assert!(!eyedropper_active(&ctx));
        let id = egui::Id::NULL.with("some button");
        ctx.data_mut(|d| d.insert_temp(target_key(), id));
        assert!(eyedropper_active(&ctx));
        finish(&ctx, [1, 2, 3]);
        assert!(!eyedropper_active(&ctx));
        assert_eq!(
            ctx.data(|d| d.get_temp::<(egui::Id, [u8; 3])>(result_key())),
            Some((id, [1, 2, 3]))
        );
        assert_eq!(
            ctx.data(|d| d.get_temp::<Vec<[u8; 3]>>(recent_key())),
            Some(vec![[1, 2, 3]])
        );
    }
}
