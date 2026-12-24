//! Pointer gestures on the canvas, including tool, eyedropper and selection input.

use super::*;

/// Where the picture is on the screen: the origin of its top left corner (points), the zoom (percent), the number of
/// pixels per point and the picture's size.
#[derive(Clone, Copy)]
pub(super) struct CanvasXf {
    pub(super) ox: f32,
    pub(super) oy: f32,
    pub(super) zoom: f64,
    pub(super) ppp: f32,
    pub(super) iw: f64,
    pub(super) ih: f64,
}

impl CanvasXf {
    /// A point of the window as a position in the picture (in picture pixels).
    fn to_img(&self, p: egui::Pos2) -> egui::Pos2 {
        egui::pos2(
            (((p.x - self.ox) * self.ppp) as f64 / (self.zoom / 100.0)) as f32,
            (((p.y - self.oy) * self.ppp) as f64 / (self.zoom / 100.0)) as f32,
        )
    }

    /// Keeps a position inside the picture.
    fn clamp(&self, p: egui::Pos2) -> egui::Pos2 {
        egui::pos2(
            p.x.clamp(0.0, self.iw as f32),
            p.y.clamp(0.0, self.ih as f32),
        )
    }
}

impl App {
    /// Sample the image under the crosshair, and accept the color on a click.
    fn eyedropper_pointer(
        &mut self,
        ctx: &egui::Context,
        resp: &egui::Response,
        xf: &CanvasXf,
    ) -> Option<(egui::Pos2, i32, i32)> {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        ctx.request_repaint();
        let hover = resp.hover_pos()?;
        let ip = xf.to_img(hover);
        let (x, y) = (ip.x.floor() as i32, ip.y.floor() as i32);
        if !(0.0..xf.iw).contains(&(x as f64)) {
            return None;
        }
        if !(0.0..xf.ih).contains(&(y as f64)) {
            return None;
        }
        if let (true, Some(doc)) = (resp.clicked(), &self.doc) {
            let pixel = doc.img.get_pixel(x as u32, y as u32);
            colorpick::finish(ctx, [pixel[0], pixel[1], pixel[2]]);
        }
        Some((hover, x, y))
    }

    /// The mouse with a Paint tool chosen: a drag draws, a click acts, the right button sets the Clone source.
    fn paint_pointer(&mut self, resp: &egui::Response, xf: &CanvasXf) {
        let pos = resp.interact_pointer_pos().map(|pos| xf.to_img(pos));
        let clamped = pos.map(|pos| xf.clamp(pos));
        if let (true, Some(pos)) = (resp.drag_started_by(egui::PointerButton::Primary), clamped) {
            self.begin_paint_stroke(pos);
        }
        if let (true, paint::Tool::Clone, Some(pos)) =
            (resp.secondary_clicked(), self.paint.tool, clamped)
        {
            self.clone_src = Some(pos);
        }
        if let (true, Some(pos)) = (resp.dragged_by(egui::PointerButton::Primary), clamped) {
            self.paint_cur = Some(pos);
            if matches!(
                self.paint.tool,
                paint::Tool::Pencil
                    | paint::Tool::Eraser
                    | paint::Tool::Clone
                    | paint::Tool::Replace
            ) {
                self.paint_pts.push(pos);
            }
        }
        if resp.drag_stopped() {
            if let (Some(st), Some(cur)) = (self.drag_start.take(), self.paint_cur.take()) {
                self.commit_paint(st, cur);
            }
        }
        if let (true, Some(pos)) = (resp.clicked(), pos) {
            self.paint_click(pos);
        }
    }

    fn begin_paint_stroke(&mut self, pos: egui::Pos2) {
        self.drag_start = Some(pos);
        self.paint_cur = Some(pos);
        self.paint_pts = vec![pos];
        self.measure_line = None;
        if self.paint.tool == paint::Tool::Clone {
            self.clone_off = self.clone_src.map(|s| (s.x - pos.x, s.y - pos.y));
            if self.clone_off.is_none() {
                self.last_msg =
                    "Clone tool: right-click in the picture first to set the source point".into();
            }
        }
    }

    /// Classic-viewer selection: drag outside = new selection, drag a handle = resize, drag inside = move, click inside =
    /// zoom to the selection, click outside = dismiss; the mouse cursor shows what a drag would do.
    fn selection_pointer(&mut self, ctx: &egui::Context, resp: &egui::Response, xf: &CanvasXf) {
        let CanvasXf {
            ox,
            oy,
            zoom,
            ppp,
            iw,
            ih,
        } = *xf;
        let hover = resp.hover_pos();
        let to_img = |p: egui::Pos2| xf.to_img(p);
        let clamp_img = |p: egui::Pos2| xf.clamp(p);
        // Classic-viewer selection: drag outside = new selection, drag a handle = resize,
        // drag inside = move, click inside = zoom to the selection, click outside = dismiss
        let press = ctx.input(|i| i.pointer.press_origin());
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(p) = press.or(resp.interact_pointer_pos()) {
                let ip = clamp_img(to_img(p));
                self.begin_sel_drag(p, ip, ox, oy, zoom, ppp);
            }
        }
        if resp.dragged_by(egui::PointerButton::Primary) {
            if let Some(p) = resp.interact_pointer_pos() {
                let ip = clamp_img(to_img(p));
                self.update_sel_drag(ip, iw as f32, ih as f32);
            }
        }
        if resp.drag_stopped() {
            self.end_sel_drag();
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                self.click_selection(p, ox, oy, zoom, ppp);
            }
        }
        if let Some(icon) = hover.and_then(|pos| self.selection_cursor(pos, xf)) {
            ctx.set_cursor_icon(icon);
        }
    }

    fn selection_cursor(&self, pos: egui::Pos2, xf: &CanvasXf) -> Option<egui::CursorIcon> {
        use egui::CursorIcon;

        if let Some(drag) = &self.sel_drag {
            return matches!(drag, edit::SelDrag::Move { .. }).then_some(CursorIcon::Grabbing);
        }
        let CanvasXf {
            ox, oy, zoom, ppp, ..
        } = *xf;
        match self.sel_hit(pos, ox, oy, zoom, ppp) {
            edit::SelHit::Handle(0 | 4) => Some(CursorIcon::ResizeNwSe),
            edit::SelHit::Handle(2 | 6) => Some(CursorIcon::ResizeNeSw),
            edit::SelHit::Handle(1 | 5) => Some(CursorIcon::ResizeVertical),
            edit::SelHit::Handle(_) => Some(CursorIcon::ResizeHorizontal),
            edit::SelHit::Inside => Some(CursorIcon::Grab),
            edit::SelHit::Outside => None,
        }
    }

    pub(super) fn canvas_pointer(
        &mut self,
        ctx: &egui::Context,
        resp: &egui::Response,
        xf: &CanvasXf,
        actions: &mut Vec<Action>,
    ) -> Option<(egui::Pos2, i32, i32)> {
        let to_img = |p: egui::Pos2| xf.to_img(p);
        let text_pick = matches!(self.dialog, Dialog::Text { .. });
        let painting = self.paint.open && self.paint.tool != paint::Tool::Select && !text_pick;
        // the eyedropper of a colour button: the next click in the picture is a colour, not a tool action
        let eye = colorpick::eyedropper_active(ctx);
        let mut eye_sample: Option<(egui::Pos2, i32, i32)> = None;
        if eye {
            eye_sample = self.eyedropper_pointer(ctx, resp, xf);
        } else if painting {
            self.paint_pointer(resp, xf);
        } else if self.img_dialog_wants_pick() && resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                self.img_pick(to_img(p));
            }
        } else if text_pick && resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                self.place_text(to_img(pos));
            }
        } else {
            self.selection_pointer(ctx, resp, xf);
        }
        if resp.dragged_by(egui::PointerButton::Secondary)
            || resp.dragged_by(egui::PointerButton::Middle)
        {
            let d = resp.drag_delta();
            self.pan += d;
        }
        if resp.double_clicked() && !painting && !eye {
            actions.push(Action::Fullscreen);
        }
        eye_sample
    }

    fn place_text(&mut self, pos: egui::Pos2) {
        let Dialog::Text { base, p } = &mut self.dialog else {
            return;
        };
        p.x = pos.x as i32;
        p.y = pos.y as i32;
        let img = edit::render_text(base, p);
        self.set_preview(img);
    }
}
