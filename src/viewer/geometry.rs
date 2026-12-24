//! Zoom, scroll bounds and window geometry for the image viewer.

use super::*;

/// Where the window has to go so that a window of `size` (points) whose top left corner is at `pos` stays on the
/// screen (`desktop` = size of the monitor, its top left taken as 0,0). `None` = it fits, do not move it.
/// Only the sides that hang over are pushed: up and / or left, never the other way.
pub(crate) fn keep_on_screen(
    pos: egui::Pos2,
    size: egui::Vec2,
    desktop: egui::Vec2,
) -> Option<egui::Pos2> {
    // a window on another monitor (or an unknown position) is left alone
    if pos.x < -8.0 || pos.x >= desktop.x {
        return None;
    }
    if pos.y < -8.0 || pos.y >= desktop.y {
        return None;
    }
    let limit = egui::vec2(desktop.x, desktop.y - 40.0); // keep clear of a task bar
    let mut np = pos;
    if pos.x + size.x > limit.x {
        np.x = (limit.x - size.x).max(0.0);
    }
    if pos.y + size.y > limit.y {
        np.y = (limit.y - size.y).max(0.0);
    }
    if (np - pos).length() > 0.5 {
        Some(np)
    } else {
        None
    }
}

/// Fit the image and surrounding panels within the screen. A scrollbar in one direction
/// reserves space in the other direction where the window still has room to grow.
pub(crate) fn fitted_window_size(
    image: egui::Vec2,
    chrome: egui::Vec2,
    minimum: egui::Vec2,
    desktop: egui::Vec2,
) -> egui::Vec2 {
    let (mut w, mut h) = (image.x + chrome.x, image.y + chrome.y);
    let (min_w, min_h) = (minimum.x, minimum.y);
    let (cap_w, cap_h) = (desktop.x - SCREEN_MARGIN.x, desktop.y - SCREEN_MARGIN.y);
    let over_w = w.max(min_w) > cap_w;
    let over_h = h.max(min_h) > cap_h;
    if over_h && !over_w {
        w += SCROLLBAR + 1.0;
    }
    if over_w && !over_h {
        h += SCROLLBAR + 1.0;
    }
    egui::vec2(w.max(min_w).min(cap_w), h.max(min_h).min(cap_h))
}

impl App {
    pub(super) fn image_size(&self) -> Option<(f64, f64)> {
        self.doc
            .as_ref()
            .map(|d| (d.img.width() as f64, d.img.height() as f64))
    }

    /// How much wider the window must become so that a side bar of width `bar` does not cover the picture, when the
    /// picture has `view_w` points of room beside the bar: nothing if the (small) picture fits, else the missing part.
    pub(super) fn room_needed(&self, view_w: f32, bar: f32) -> f32 {
        match self.image_size() {
            Some((iw, _)) if !self.thumbs_mode => {
                let shown = (iw * self.zoom_shown / 100.0) as f32 / self.ppp.max(0.1);
                (shown - view_w).clamp(0.0, bar)
            }
            _ => bar,
        }
    }

    /// Zoom percentage to use for the current view.
    pub(super) fn effective_zoom(&self, view: egui::Vec2) -> f64 {
        let Some((iw, ih)) = self.image_size() else {
            return 100.0;
        };
        if let Some(z) = self.manual_zoom {
            return z;
        }
        let vw = (view.x.max(1.0) * self.ppp) as f64;
        let vh = (view.y.max(1.0) * self.ppp) as f64;
        let fit_all = (vw / iw).min(vh / ih) * 100.0;
        let z = if self.fullscreen {
            // full screen: always shrink big pictures; small ones only when the option asks for it
            if self.s.fs_fit_small {
                fit_all
            } else {
                fit_all.min(100.0)
            }
        } else {
            match self.s.fit {
                FitMode::WindowToImage | FitMode::None => 100.0,
                FitMode::AllToWindow => fit_all,
                FitMode::BigToWindow => fit_all.min(100.0),
                FitMode::AllToDesktop | FitMode::BigToDesktop => {
                    // the largest window the screen allows minus the bars around the picture area
                    let dw = ((self.desktop.x - SCREEN_MARGIN.x - self.chrome.x).max(200.0)
                        * self.ppp) as f64;
                    let dh = ((self.desktop.y - SCREEN_MARGIN.y - self.chrome.y).max(150.0)
                        * self.ppp) as f64;
                    let f = (dw / iw).min(dh / ih) * 100.0;
                    if self.s.fit == FitMode::BigToDesktop {
                        f.min(100.0)
                    } else {
                        f
                    }
                }
                FitMode::Width => vw / iw * 100.0,
                FitMode::Height => vh / ih * 100.0,
                FitMode::SmallSide => {
                    if iw < ih {
                        vw / iw * 100.0
                    } else {
                        vh / ih * 100.0
                    }
                }
            }
        };
        z.max(1.0)
    }

    /// Step the zoom in or out while keeping the anchor in view.
    pub(super) fn step_zoom(
        &mut self,
        dir: i32,
        view_rect: egui::Rect,
        anchor: Option<egui::Pos2>,
    ) {
        let Some((iw, ih)) = self.image_size() else {
            return;
        };
        let cur = self.effective_zoom(view_rect.size());
        let Some(new) = zoom_step(cur, dir, self.s.zoom_factor, self.s.zoom_option, iw, ih) else {
            return;
        };
        self.set_zoom(new, anchor, view_rect, cur);
    }

    pub(super) fn set_zoom(
        &mut self,
        new: f64,
        anchor: Option<egui::Pos2>,
        view: egui::Rect,
        old: f64,
    ) {
        let Some((iw, ih)) = self.image_size() else {
            return;
        };
        let anchor = anchor.unwrap_or(view.center());
        // image coordinate currently under the anchor
        let (ox, oy) = self.image_origin(view, old, iw, ih);
        let ix = ((anchor.x - ox) * self.ppp) as f64 / (old / 100.0);
        let iy = ((anchor.y - oy) * self.ppp) as f64 / (old / 100.0);
        self.manual_zoom = Some(new);
        let nw = (iw * new / 100.0) as f32 / self.ppp;
        let nh = (ih * new / 100.0) as f32 / self.ppp;
        let mut px = anchor.x - view.min.x - (ix * new / 100.0) as f32 / self.ppp;
        let mut py = anchor.y - view.min.y - (iy * new / 100.0) as f32 / self.ppp;
        px = px.clamp((view.width() - nw).min(0.0), 0.0);
        py = py.clamp((view.height() - nh).min(0.0), 0.0);
        self.pan = egui::vec2(px, py);
        // with the window following the picture, zooming resizes the window too
        if self.fit_resizes_window() {
            self.pending_fit_window = true;
        }
    }

    /// Display options that make the window follow the picture (fit window to image, fit to desktop).
    pub(super) fn fit_resizes_window(&self) -> bool {
        matches!(
            self.s.fit,
            FitMode::WindowToImage | FitMode::AllToDesktop | FitMode::BigToDesktop
        )
    }

    /// Which scroll bars the picture needs in `view` (horizontal, vertical): none in full screen. A bar takes
    /// `SCROLLBAR` points of the other direction, which can make the other bar necessary too.
    pub(super) fn scroll_need(&self, view: egui::Rect, dw: f32, dh: f32) -> (bool, bool) {
        if self.fullscreen {
            return (false, false);
        }
        let mut h = dw > view.width() + 0.5;
        let mut v = dh > view.height() + 0.5;
        if h && !v {
            v = dh > view.height() - SCROLLBAR;
        }
        if v && !h {
            h = dw > view.width() - SCROLLBAR;
        }
        (h, v)
    }

    /// Smallest pan (most scrolled) in x and y; both are zero or negative.
    pub(super) fn pan_limits(&self, view: egui::Rect, dw: f32, dh: f32) -> (f32, f32) {
        let (h, v) = self.scroll_need(view, dw, dh);
        let mx = (view.width() - dw - if v { SCROLLBAR } else { 0.0 }).min(0.0);
        let my = (view.height() - dh - if h { SCROLLBAR } else { 0.0 }).min(0.0);
        (mx, my)
    }

    pub(super) fn image_origin(&self, view: egui::Rect, zoom: f64, iw: f64, ih: f64) -> (f32, f32) {
        let dw = (iw * zoom / 100.0).round() as f32 / self.ppp;
        let dh = (ih * zoom / 100.0).round() as f32 / self.ppp;
        let (h, v) = self.scroll_need(view, dw, dh);
        let (mx, my) = self.pan_limits(view, dw, dh);
        let axis_offset =
            |needs_bar: bool, content: f32, available: f32, pan: f32, min_pan: f32| {
                if !needs_bar && content <= available {
                    if self.s.center_small {
                        (available - content) / 2.0
                    } else {
                        0.0
                    }
                } else {
                    pan.clamp(min_pan, 0.0)
                }
            };
        let x = view.min.x + axis_offset(h, dw, view.width(), self.pan.x, mx);
        let y = view.min.y + axis_offset(v, dh, view.height(), self.pan.y, my);
        (x, y)
    }

    // ------------------------------------------------------------ editing
}

/// Compute the next zoom percentage. Return `None` at a zoom limit.
pub(crate) fn zoom_step(
    cur: f64,
    dir: i32,
    factor: i32,
    option: u8,
    iw: f64,
    ih: f64,
) -> Option<f64> {
    let f = factor.max(1) as f64;
    let new = match option {
        1 => cur + f * dir as f64,
        2 => {
            if dir > 0 {
                ZOOM_TABLE
                    .iter()
                    .copied()
                    .find(|&t| t > cur + 0.5)
                    .unwrap_or(4000.0)
            } else {
                ZOOM_TABLE
                    .iter()
                    .rev()
                    .copied()
                    .find(|&t| t < cur - 0.5)
                    .unwrap_or(1.0)
            }
        }
        _ => {
            let k = (f + 100.0) / 100.0;
            if dir > 0 { cur * k } else { cur / k }
        }
    };
    let w = (iw * new / 100.0 + 0.5) as i64;
    let h = (ih * new / 100.0 + 0.5) as i64;
    let reject = ((w < 2 || h < 2) && new < 100.0)
        || ((w > 999_999 || h > 999_999) && new > 200.0)
        || (new < 1.0 && dir == -1)
        || (new > 4000.0 && dir == 1);
    if reject { None } else { Some(new) }
}
