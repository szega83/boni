//! Scrollbar painting and pointer interaction on a zoomed image.

use super::*;

fn scroll_track(view: egui::Rect, vertical: bool, adjacent_bar: bool) -> egui::Rect {
    let reserved = if adjacent_bar { SCROLLBAR } else { 0.0 };
    if vertical {
        egui::Rect::from_min_max(
            egui::pos2(view.right() - SCROLLBAR, view.top()),
            egui::pos2(view.right(), view.bottom() - reserved),
        )
    } else {
        egui::Rect::from_min_max(
            egui::pos2(view.left(), view.bottom() - SCROLLBAR),
            egui::pos2(view.right() - reserved, view.bottom()),
        )
    }
}

impl App {
    /// Scroll bars along the right and bottom edge of the picture area, drawn when the picture is larger than the area.
    pub(super) fn scroll_bars(&mut self, ui: &mut egui::Ui, view: egui::Rect, dw: f32, dh: f32) {
        let (need_h, need_v) = self.scroll_need(view, dw, dh);
        if !need_h && !need_v {
            return;
        }
        let (min_x, min_y) = self.pan_limits(view, dw, dh);
        let ink = theme::pal().ink;
        let track_col = egui::Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 28);
        for (vertical, needed, other) in [(true, need_v, need_h), (false, need_h, need_v)] {
            if !needed {
                continue;
            }
            let track = scroll_track(view, vertical, other);
            let (track_len, view_len, content_len, pan, min_pan) = if vertical {
                (track.height(), track.height(), dh, self.pan.y, min_y)
            } else {
                (track.width(), track.width(), dw, self.pan.x, min_x)
            };
            let thumb_len =
                (track_len * (view_len / content_len)).clamp(28.0_f32.min(track_len), track_len);
            let range = min_pan.abs().max(1.0); // how far the picture can move
            let frac = (-pan / range).clamp(0.0, 1.0);
            let off = frac * (track_len - thumb_len);
            let thumb = if vertical {
                egui::Rect::from_min_size(
                    egui::pos2(track.left(), track.top() + off),
                    egui::vec2(SCROLLBAR, thumb_len),
                )
            } else {
                egui::Rect::from_min_size(
                    egui::pos2(track.left() + off, track.top()),
                    egui::vec2(thumb_len, SCROLLBAR),
                )
            };
            ui.painter().rect_filled(track, 0.0, track_col);
            let id = egui::Id::NULL.with(("scrollbar", vertical));
            let track_resp = ui.interact(track, id.with("track"), egui::Sense::click());
            let thumb_resp = ui.interact(thumb, id.with("thumb"), egui::Sense::drag());
            let mut new_pan = pan;
            if thumb_resp.dragged() {
                let d = if vertical {
                    thumb_resp.drag_delta().y
                } else {
                    thumb_resp.drag_delta().x
                };
                if track_len > thumb_len {
                    new_pan -= d * range / (track_len - thumb_len);
                }
            } else if track_resp.clicked() {
                if let Some(p) = track_resp.interact_pointer_pos() {
                    let before = if vertical {
                        p.y < thumb.top()
                    } else {
                        p.x < thumb.left()
                    };
                    new_pan += if before { view_len } else { -view_len } * 0.9;
                }
            }
            let new_pan = new_pan.clamp(min_pan, 0.0);
            if vertical {
                self.pan.y = new_pan;
            } else {
                self.pan.x = new_pan;
            }
            let hot = thumb_resp.hovered() || thumb_resp.dragged();
            let alpha = if thumb_resp.dragged() {
                200
            } else if hot {
                160
            } else {
                110
            };
            ui.painter().rect_filled(
                thumb.shrink(2.0),
                4.0,
                egui::Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), alpha),
            );
        }
        if need_h && need_v {
            let corner = egui::Rect::from_min_max(
                egui::pos2(view.right() - SCROLLBAR, view.bottom() - SCROLLBAR),
                view.max,
            );
            ui.painter().rect_filled(corner, 0.0, track_col);
        }
    }
}
