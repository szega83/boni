//! The picture area: the picture (zoomed, scrolled, with its checkerboard and overlays), what the mouse does in it, the
//! scroll bars, the eyedropper loupe, and the thumbnail view.

use super::*;

#[path = "canvas_pointer.rs"]
mod canvas_pointer;
#[path = "eyedropper_loupe.rs"]
mod eyedropper_loupe;
#[path = "scroll_bars.rs"]
mod scroll_bars;
#[path = "thumbnail_view.rs"]
mod thumbnail_view;
use canvas_pointer::CanvasXf;

impl App {
    /// Checkerboard under transparent parts of the picture.
    fn draw_checkerboard(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        rect: egui::Rect,
    ) {
        const SQ: f32 = 8.0;
        let tex = self.checker_tex.get_or_insert_with(|| {
            // 2 x 2 squares of 8 x 8 pixels, repeated
            let mut px = vec![egui::Color32::WHITE; 16 * 16];
            for y in 0..16 {
                for x in 0..16 {
                    if (x / 8 + y / 8) % 2 == 1 {
                        px[y * 16 + x] = egui::Color32::from_gray(204);
                    }
                }
            }
            ctx.load_texture(
                "checker",
                egui::ColorImage::new([16, 16], px),
                egui::TextureOptions::NEAREST_REPEAT,
            )
        });
        let uv = egui::Rect::from_min_max(
            egui::pos2(0.0, 0.0),
            egui::pos2(rect.width() / (2.0 * SQ), rect.height() / (2.0 * SQ)),
        );
        painter.image(tex.id(), rect, uv, egui::Color32::WHITE);
    }

    pub(crate) fn image_ui(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ctx = ui.ctx().clone();
        let view = ui.available_rect_before_wrap();
        self.view_rect = view;
        self.view_chrome = ctx.content_rect().size() - view.size();
        if !self.fullscreen {
            self.chrome = egui::vec2(
                self.view_chrome.x.clamp(0.0, 400.0),
                self.view_chrome.y.clamp(40.0, 300.0),
            );
        }
        let resp = ui.allocate_rect(view, egui::Sense::click_and_drag());
        let Some((iw, ih)) = self.image_size() else {
            self.zoom_shown = 100.0;
            return;
        };

        self.wheel_input(&resp, view, actions);
        let zoom = self.effective_zoom(view.size());
        self.zoom_shown = zoom;

        // --- input: drags (left = selection, right/middle = pan)
        let (ox, oy) = self.image_origin(view, zoom, iw, ih);
        let ppp = self.ppp;
        let xf = CanvasXf {
            ox,
            oy,
            zoom,
            ppp,
            iw,
            ih,
        };
        let eye_sample = self.canvas_pointer(&ctx, &resp, &xf, actions);
        self.arrow_key_pan(&ctx);
        // (a click on the selection changes the zoom and the scroll position: the rest of the frame uses the new zoom, or the
        // new position would be pulled back to the old picture size)
        let zoom = self.effective_zoom(view.size());
        self.zoom_shown = zoom;
        // clamp pan
        let dw = (iw * zoom / 100.0).round() as f32 / ppp;
        let dh = (ih * zoom / 100.0).round() as f32 / ppp;
        let (min_pan_x, min_pan_y) = self.pan_limits(view, dw, dh);
        self.pan.x = self.pan.x.clamp(min_pan_x, 0.0);
        self.pan.y = self.pan.y.clamp(min_pan_y, 0.0);

        // --- texture
        let (ox, oy) = self.image_origin(view, zoom, iw, ih);
        let img_rect = egui::Rect::from_min_size(egui::pos2(ox, oy), egui::vec2(dw, dh));
        self.ensure_texture(
            &ctx,
            zoom,
            (dw * ppp).round() as u32,
            (dh * ppp).round() as u32,
        );
        let painter = ui.painter_at(view);
        if self.s.checkerboard {
            self.draw_checkerboard(&ctx, &painter, img_rect);
        }
        if let Some(tex) = &self.tex {
            painter.image(
                tex.id(),
                img_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        self.draw_overlays(&painter, img_rect.min, zoom, ppp);
        self.scroll_bars(ui, view, dw, dh);
        if let Some((h, x, y)) = eye_sample {
            self.draw_loupe(&painter, view, h, x, y);
        }
        if self.fullscreen && self.s.fs_show_name {
            if let Some(d) = &self.doc {
                let name = d.shown_name().unwrap_or_default();
                let font = egui::FontId::proportional(14.0);
                let galley = painter.layout_no_wrap(name, font, egui::Color32::WHITE);
                let r = egui::Rect::from_min_size(
                    view.min + egui::vec2(8.0, 8.0),
                    galley.size() + egui::vec2(12.0, 6.0),
                );
                painter.rect_filled(r, 3.0, egui::Color32::from_black_alpha(150));
                painter.galley(r.min + egui::vec2(6.0, 3.0), galley, egui::Color32::WHITE);
            }
        }
    }

    fn wheel_input(
        &mut self,
        response: &egui::Response,
        view: egui::Rect,
        actions: &mut Vec<Action>,
    ) {
        if !response.hovered() {
            return;
        }
        let (ctrl, wheel) = response.ctx.input(|input| {
            let wheel = input
                .events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                })
                .sum::<f32>();
            (input.modifiers.ctrl, wheel)
        });
        if wheel == 0.0 {
            return;
        }
        if ctrl {
            self.step_zoom(if wheel > 0.0 { 1 } else { -1 }, view, response.hover_pos());
        } else if self.s.wheel_browse {
            actions.push(if wheel > 0.0 {
                Action::Prev
            } else {
                Action::Next
            });
        } else {
            self.pan.y += wheel * 40.0;
        }
    }

    fn arrow_key_pan(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        self.pan += ctx.input(|input| {
            let pressed = |key| i32::from(input.key_down(key));
            let x = pressed(egui::Key::ArrowLeft) - pressed(egui::Key::ArrowRight);
            let y = pressed(egui::Key::ArrowUp) - pressed(egui::Key::ArrowDown);
            egui::vec2(x as f32 * 20.0, y as f32 * 20.0)
        });
    }

    fn ensure_texture(&mut self, ctx: &egui::Context, zoom: f64, dw: u32, dh: u32) {
        let Some(d) = self.doc.as_ref() else { return };
        let max_side = ctx.input(|i| i.max_texture_side) as u32;
        let (w, h) = (d.img.width(), d.img.height());
        // resample for downscaled display
        let want_resample = zoom < 100.0 && self.s.resample_fit && dw >= 1 && dh >= 1;
        let (tw, th) = if want_resample {
            (dw.max(1), dh.max(1))
        } else {
            (w, h)
        };
        let (tw, th) = if tw > max_side || th > max_side {
            let k = (max_side as f64 / tw.max(th) as f64).min(1.0);
            (
                ((tw as f64 * k) as u32).max(1),
                ((th as f64 * k) as u32).max(1),
            )
        } else {
            (tw, th)
        };
        let key = (d.version, tw, th);
        if self.tex.is_some() && self.tex_key == key {
            return;
        }
        let rgba: std::borrow::Cow<RgbaImage> = if (tw, th) == (w, h) {
            std::borrow::Cow::Borrowed(&d.img)
        } else {
            std::borrow::Cow::Owned(image::imageops::resize(
                &d.img,
                tw,
                th,
                image::imageops::FilterType::Triangle,
            ))
        };
        let ci =
            egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], rgba.as_raw());
        let opts = if zoom >= 100.0 && !self.s.zoom_resample {
            egui::TextureOptions::NEAREST
        } else {
            egui::TextureOptions::LINEAR
        };
        self.tex = Some(ctx.load_texture("image", ci, opts));
        self.tex_key = key;
    }
}
