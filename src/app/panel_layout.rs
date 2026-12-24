//! Fit the viewport to the toolbar and visible side panels.

use super::*;

impl App {
    pub(super) fn fit_window_to_panels(&mut self, ctx: &egui::Context) {
        if !self.fullscreen {
            let chrome = ctx.content_rect().size() - self.view_rect.size();
            self.chrome = egui::vec2(chrome.x.clamp(0.0, 400.0), chrome.y.clamp(40.0, 300.0));
        }

        let can_resize =
            !self.fullscreen && ctx.input(|i| !i.viewport().maximized.unwrap_or(false));
        self.fit_effects_panel(ctx, can_resize);
        self.fit_paint_panel(ctx, can_resize);
        if !self.fullscreen {
            self.update_minimum_size(ctx, can_resize);
        }
        self.paint_target_w = None;
    }

    pub(super) fn fit_window_to_picture(&mut self, ctx: &egui::Context) {
        let dims = self.doc.as_ref().map(|d| d.img.dimensions());
        let size_changed = dims != self.last_dims;
        self.last_dims = dims;
        // Repeat the request during startup because the window may ignore early requests.
        if (size_changed || self.frames < 15) && dims.is_some() && self.fit_resizes_window() {
            self.pending_fit_window = true;
        }
        if !std::mem::take(&mut self.pending_fit_window) {
            return;
        }
        let Some((w, h)) = self.image_size() else {
            return;
        };
        if self.fullscreen || ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }

        let zoom = self.effective_zoom(self.view_rect.size());
        let chrome = ctx.content_rect().size() - self.view_rect.size();
        let chrome_h = chrome.y.clamp(40.0, 200.0);
        let side_w = chrome.x.clamp(0.0, 300.0);
        let min_w = (self.toolbar_w + 24.0).max(480.0);
        let image = egui::vec2(
            (w * zoom / 100.0) as f32 / self.ppp,
            (h * zoom / 100.0) as f32 / self.ppp,
        );
        let size = fitted_window_size(
            image,
            egui::vec2(side_w, chrome_h),
            egui::vec2(min_w, self.last_min.y.max(300.0)),
            self.desktop,
        );
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        self.keep_resized_window_on_screen(ctx, size);
        if std::env::var_os("BONI_DEBUG_WIN").is_some() {
            let outer = ctx.input(|i| i.viewport().outer_rect);
            eprintln!("fit: size {:?} outer {:?}", size, outer);
        }
    }

    fn fit_effects_panel(&mut self, ctx: &egui::Context, can_resize: bool) {
        let open = self.fx_open();
        if open == self.fx_was_open {
            return;
        }
        self.fx_was_open = open;
        if !can_resize {
            self.fx_grow = 0.0;
            return;
        }
        if open {
            let bar = FX_W + FX_MARGIN;
            self.fx_grow = self.grow_for_panel(ctx, self.view_rect.width() - bar, bar);
        } else {
            self.shrink_after_panel(ctx, self.fx_grow);
            self.fx_grow = 0.0;
        }
    }

    fn fit_paint_panel(&mut self, ctx: &egui::Context, can_resize: bool) {
        if self.paint.open != self.paint_was_open {
            self.paint_was_open = self.paint.open;
            self.paint_grow_pending = self.paint.open;
            if !self.paint.open {
                if can_resize {
                    self.shrink_after_panel(ctx, self.paint_grow);
                }
                self.paint_grow = 0.0;
            }
        }
        if !self.paint_grow_pending || self.fullscreen {
            return;
        }
        if !self.paint.open {
            return;
        }
        let fx_width = if self.fx_open() {
            FX_W + FX_MARGIN
        } else {
            0.0
        };
        let bar = self.chrome.x - fx_width;
        if !(bar > 60.0) {
            return;
        }
        self.paint_grow_pending = false;
        if can_resize {
            self.paint_grow = self.grow_for_panel(ctx, self.view_rect.width(), bar);
        }
    }

    fn grow_for_panel(&mut self, ctx: &egui::Context, view_width: f32, bar_width: f32) -> f32 {
        let cur = ctx.content_rect().size();
        let grow = self.room_needed(view_width, bar_width);
        let target = (cur.x + grow)
            .min(self.desktop.x - SCREEN_MARGIN.x)
            .max(cur.x);
        let growth = target - cur.x;
        if growth > 0.5 {
            let size = egui::vec2(target, cur.y);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            self.paint_target_w = Some(target);
            self.keep_resized_window_on_screen(ctx, size);
        }
        growth
    }

    fn keep_resized_window_on_screen(&self, ctx: &egui::Context, size: egui::Vec2) {
        let Some(outer) = ctx.input(|i| i.viewport().outer_rect) else {
            return;
        };
        if let Some(pos) = keep_on_screen(outer.min, size, self.desktop) {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        }
    }

    fn shrink_after_panel(&self, ctx: &egui::Context, growth: f32) {
        if growth > 0.5 {
            let cur = ctx.content_rect().size();
            let size = egui::vec2((cur.x - growth).max(self.last_min.x), cur.y);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
    }

    fn update_minimum_size(&mut self, ctx: &egui::Context, can_resize: bool) {
        let min_width = (self.toolbar_w + 24.0).max(480.0);
        let chrome_height =
            (ctx.content_rect().height() - self.view_rect.height()).clamp(40.0, 300.0);
        let side_height = if self.fx_open() {
            self.paint_h.max(FX_MIN_H)
        } else {
            self.paint_h
        };
        let min_height = 300.0_f32
            .max(chrome_height + side_height)
            .min(self.desktop.y - SCREEN_MARGIN.y);
        let want = egui::vec2(min_width.min(self.desktop.x - SCREEN_MARGIN.x), min_height);
        if !((want - self.last_min).length() > 0.5) {
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(want));
        self.last_min = want;
        let mut cur = ctx.content_rect().size();
        if let Some(w) = self.paint_target_w {
            cur.x = cur.x.max(w);
        }
        if cur.y < want.y - 0.5 && can_resize {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                cur.x.max(want.x),
                want.y,
            )));
        }
        ctx.request_repaint();
    }
}
