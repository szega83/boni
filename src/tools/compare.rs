//! File > Compare images... Two pictures side by side. Texts and controls follow the original's
//! "Compare images" dialog: Load file, Lock Zoom, Locked Scrolling, Show difference image (channel),
//! Previous file, Next file, Swap images, Exit dialog, "File: ..." labels and the hint line.

use super::*;
use crate::dialog_kit::{self as kit, ButtonKind};

struct Pane {
    path: Option<PathBuf>,
    img: Option<RgbaImage>,
    tex: Option<egui::TextureHandle>,
    zoom: Option<f64>, // manual zoom in percent of real pixels; None = fit
    pan: egui::Vec2,
    shown_zoom: f64, // the zoom the picture was drawn with (percent)
    bytes: u64,
}

impl Pane {
    fn empty() -> Self {
        Pane {
            path: None,
            img: None,
            tex: None,
            zoom: None,
            pan: egui::Vec2::ZERO,
            shown_zoom: 100.0,
            bytes: 0,
        }
    }

    fn load(&mut self, ctx: &egui::Context, path: &Path) -> Result<(), String> {
        let (img, _, _) = load_image(path)?;
        self.tex = Some(make_texture(ctx, "compare", &img));
        self.img = Some(img);
        self.path = Some(path.to_path_buf());
        self.bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        self.zoom = None;
        self.pan = egui::Vec2::ZERO;
        Ok(())
    }
}

fn make_texture(ctx: &egui::Context, name: &str, img: &RgbaImage) -> egui::TextureHandle {
    let max = ctx.input(|i| i.max_texture_side) as u32;
    let (w, h) = (img.width(), img.height());
    let owned;
    let src: &RgbaImage = if w > max || h > max {
        let k = max as f64 / w.max(h) as f64;
        owned = image::imageops::resize(
            img,
            ((w as f64 * k) as u32).max(1),
            ((h as f64 * k) as u32).max(1),
            image::imageops::FilterType::Triangle,
        );
        &owned
    } else {
        img
    };
    let ci = egui::ColorImage::from_rgba_unmultiplied(
        [src.width() as usize, src.height() as usize],
        src.as_raw(),
    );
    ctx.load_texture(name, ci, egui::TextureOptions::LINEAR)
}

pub struct Compare {
    pub open: bool,
    left: Pane,
    right: Pane,
    lock_zoom: bool,
    lock_scroll: bool,
    show_diff: bool,
    channel: usize, // 0 all, 1 red, 2 green, 3 blue
    diff: Option<(egui::TextureHandle, (u32, u32))>,
    diff_dirty: bool,
    error: String,
}

#[derive(Default)]
struct PaneEvent {
    zoom_changed: bool,
    pan_changed: bool,
}

impl Compare {
    pub fn new() -> Self {
        Compare {
            open: true,
            left: Pane::empty(),
            right: Pane::empty(),
            lock_zoom: false,
            lock_scroll: false,
            show_diff: false,
            channel: 0,
            diff: None,
            diff_dirty: true,
            error: String::new(),
        }
    }

    /// Loads the picture currently shown in the main window (and a neighbour) when the window opens.
    pub fn preload(&mut self, ctx: &egui::Context, left: Option<&Path>, right: Option<&Path>) {
        if let Some(p) = left {
            let _ = self.left.load(ctx, p);
        }
        if let Some(p) = right {
            let _ = self.right.load(ctx, p);
        }
        self.diff_dirty = true;
    }

    fn rebuild_diff(&mut self, ctx: &egui::Context) {
        self.diff_dirty = false;
        self.diff = None;
        let (Some(a), Some(b)) = (&self.left.img, &self.right.img) else {
            return;
        };
        let (w, h) = (a.width().min(b.width()), a.height().min(b.height()));
        let mut d = RgbaImage::new(w, h);
        for (x, y, p) in d.enumerate_pixels_mut() {
            let (pa, pb) = (a.get_pixel(x, y), b.get_pixel(x, y));
            let df = |c: usize| (pa[c] as i32 - pb[c] as i32).unsigned_abs() as u8;
            *p = match self.channel {
                1 => image::Rgba([df(0), df(0), df(0), 255]),
                2 => image::Rgba([df(1), df(1), df(1), 255]),
                3 => image::Rgba([df(2), df(2), df(2), 255]),
                _ => image::Rgba([df(0), df(1), df(2), 255]),
            };
        }
        self.diff = Some((make_texture(ctx, "compare_diff", &d), (w, h)));
    }

    fn step_right(&mut self, ctx: &egui::Context, delta: i64) {
        let Some(p) = self.right.path.clone() else {
            return;
        };
        let Some(dir) = p.parent() else { return };
        let list = list_images(dir, SortMode::NaturalName, false);
        if list.is_empty() {
            return;
        }
        let i = list.iter().position(|f| *f == p).unwrap_or(0);
        let n = wrap_index(i, delta, list.len());
        if let Err(e) = self.right.load(ctx, &list[n]) {
            self.error = e;
        }
        self.diff_dirty = true;
    }

    fn pick(&mut self, ctx: &egui::Context, left: bool) {
        let start = if left {
            self.left.path.clone()
        } else {
            self.right.path.clone()
        };
        let mut spec =
            crate::filedlg::Spec::new(crate::filedlg::Kind::File).filter("Images", IMAGE_EXTS);
        if let Some(d) = start.as_ref().and_then(|p| p.parent()) {
            spec = spec.dir(d);
        }
        crate::filedlg::start(
            ctx,
            if left {
                "compare_left"
            } else {
                "compare_right"
            },
            spec,
        );
    }

    /// Takes the picture chosen in a file dialog that was closed.
    fn poll_pick(&mut self, ctx: &egui::Context) {
        for (id, left) in [("compare_left", true), ("compare_right", false)] {
            if let Some(Some(p)) = crate::filedlg::poll_one(id) {
                let pane = if left {
                    &mut self.left
                } else {
                    &mut self.right
                };
                match pane.load(ctx, &p) {
                    Ok(()) => self.error.clear(),
                    Err(e) => self.error = e,
                }
                self.diff_dirty = true;
            }
        }
    }

    /// Returns true when the window should close. The content sits on normal panels so the window
    /// has an opaque background.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        kit::apply_dialog_style(ui);
        let ctx = ui.ctx().clone();
        let mut close = false;
        egui::Panel::bottom("compare_footer").resizable(false).show_separator_line(true).frame(kit::bar_frame(ui)).show(ui, |ui| {
            ui.add_space(kit::m().footer_pad);
            ui.horizontal(|ui| {
                ui.set_min_height(kit::m().button_h);
                if !self.error.is_empty() {
                    ui.colored_label(kit::danger(), crate::i18n::tr(&self.error));
                } else {
                    ui.label(
                        egui::RichText::new(crate::i18n::tr("Hints: Use Mouse wheel to scroll image; Ctrl+Mouse wheel to Zoom; Right mouse button to Drag image"))
                            .size(kit::tokens::SMALL_SIZE)
                            .color(kit::muted()),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close |= kit::button(ui, "Close", ButtonKind::Secondary, true).clicked();
                });
            });
            ui.add_space(kit::m().footer_pad);
        });
        let body_frame = egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 6,
            bottom: 8,
        });
        egui::CentralPanel::default()
            .frame(body_frame)
            .show(ui, |ui| {
                self.poll_pick(&ctx);
                if self.diff_dirty {
                    self.rebuild_diff(&ctx);
                }
                self.shared_controls(ui);
                self.panes(ui, &ctx);
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        close
    }

    /// The controls that act on both pictures.
    fn shared_controls(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(crate::i18n::tr("Both pictures"))
                    .size(kit::tokens::SMALL_SIZE + 0.5)
                    .strong()
                    .color(kit::muted()),
            );
            ui.checkbox(&mut self.lock_zoom, crate::i18n::tr("Lock Zoom"));
            ui.checkbox(&mut self.lock_scroll, crate::i18n::tr("Locked Scrolling"));
            if ui
                .checkbox(
                    &mut self.show_diff,
                    crate::i18n::tr("Show difference image, channel:"),
                )
                .changed()
            {
                self.diff_dirty = true;
            }
            let names = ["All", "Red", "Green", "Blue"];
            ui.add_enabled_ui(self.show_diff, |ui| {
                egui::ComboBox::from_id_salt("cmpch")
                    .width(80.0)
                    .selected_text(crate::i18n::tr(names[self.channel]))
                    .show_ui(ui, |ui| {
                        for (i, n) in names.iter().enumerate() {
                            if ui
                                .selectable_value(&mut self.channel, i, crate::i18n::tr(n))
                                .clicked()
                            {
                                self.diff_dirty = true;
                            }
                        }
                    });
            });
            if kit::button(ui, "Swap images", ButtonKind::Secondary, true).clicked() {
                std::mem::swap(&mut self.left, &mut self.right);
                self.diff_dirty = true;
            }
        });
        ui.add_space(4.0);
        // the settings of both pictures end here; below, each picture has its own controls
        let (line, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().rect_filled(line, 0.0, crate::theme::pal().sep);
        ui.add_space(6.0);
    }

    /// Two columns: a header for each picture (name, size, zoom and the controls of that picture), then the picture.
    fn panes(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let head_h = 58.0;
        let avail = ui.available_size();
        let (area, _) = ui.allocate_exact_size(
            egui::vec2(avail.x, avail.y.max(120.0)),
            egui::Sense::hover(),
        );
        let gap = 8.0;
        let half = (area.width() - gap) / 2.0;
        let col = |i: usize| {
            egui::Rect::from_min_size(
                area.min + egui::vec2((half + gap) * i as f32, 0.0),
                egui::vec2(half, area.height()),
            )
        };
        let (lcol, rcol) = (col(0), col(1));
        let body =
            |c: egui::Rect| egui::Rect::from_min_max(c.min + egui::vec2(0.0, head_h + 6.0), c.max);

        let show_diff = self.show_diff && self.diff.is_some();
        let l_ev = {
            let size = self.left.img.as_ref().map(|i| (i.width(), i.height()));
            let tex = self.left.tex.clone();
            draw_pane(
                ui,
                "cmp_left",
                body(lcol),
                &mut self.left,
                tex.as_ref().zip(size),
            )
        };
        let r_ev = {
            let (tex, size) = if show_diff {
                let (t, s) = self.diff.as_ref().unwrap();
                (Some(t.clone()), Some(*s))
            } else {
                (
                    self.right.tex.clone(),
                    self.right.img.as_ref().map(|i| (i.width(), i.height())),
                )
            };
            draw_pane(
                ui,
                "cmp_right",
                body(rcol),
                &mut self.right,
                tex.as_ref().zip(size),
            )
        };
        self.sync_panes(l_ev, r_ev);
        // the same thin frame around both picture areas
        for c in [lcol, rcol] {
            ui.painter().rect_stroke(
                body(c),
                0.0,
                egui::Stroke::new(1.0, crate::theme::pal().outline),
                egui::StrokeKind::Inside,
            );
        }

        let head = |c: egui::Rect| egui::Rect::from_min_size(c.min, egui::vec2(c.width(), head_h));
        let diff_title = crate::i18n::tr(&format!(
            "Difference image ({})",
            crate::i18n::tr(["All channels", "Red", "Green", "Blue"][self.channel])
        ));
        self.pane_header(ui, ctx, head(lcol), true, None);
        self.pane_header(
            ui,
            ctx,
            head(rcol),
            false,
            if show_diff { Some(diff_title) } else { None },
        );
    }

    fn pane_header(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        rect: egui::Rect,
        left: bool,
        diff_title: Option<String>,
    ) {
        let (name, details) = {
            let p = if left { &self.left } else { &self.right };
            match (&p.path, &p.img) {
                (Some(path), Some(i)) => {
                    let n = path
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    (
                        n,
                        format!(
                            "{} \u{00D7} {} px  \u{00B7}  {}  \u{00B7}  {:.0} %",
                            i.width(),
                            i.height(),
                            human_size(p.bytes),
                            p.shown_zoom
                        ),
                    )
                }
                _ => (crate::i18n::tr("No picture loaded"), String::new()),
            }
        };
        let (name, details) = match diff_title {
            Some(t) => (t, String::new()),
            None => (name, details),
        };
        let tag = crate::i18n::tr(if left { "Left" } else { "Right" });
        let mut action = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tag)
                        .size(kit::tokens::SMALL_SIZE)
                        .strong()
                        .color(crate::theme::pal().sel_border),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !left {
                        if kit::button(ui, "Next file", ButtonKind::Secondary, true).clicked() {
                            action = Some(1);
                        }
                        if kit::button(ui, "Previous file", ButtonKind::Secondary, true).clicked() {
                            action = Some(-1);
                        }
                    }
                    if kit::button(ui, "Load file", ButtonKind::Secondary, true)
                        .on_hover_text(crate::i18n::tr(if left {
                            "Load the left picture"
                        } else {
                            "Load the right picture"
                        }))
                        .clicked()
                    {
                        action = Some(0);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&name).strong()).truncate())
                            .on_hover_text(&name);
                    });
                });
            });
            ui.label(
                egui::RichText::new(details)
                    .size(kit::tokens::SMALL_SIZE)
                    .color(kit::muted()),
            );
        });
        match action {
            Some(0) => self.pick(ctx, left),
            Some(d) if !left => self.step_right(ctx, d),
            _ => {}
        }
    }

    fn sync_panes(&mut self, left: PaneEvent, right: PaneEvent) {
        if self.lock_zoom {
            sync_value(
                left.zoom_changed,
                right.zoom_changed,
                &mut self.left.zoom,
                &mut self.right.zoom,
            );
        }
        if self.lock_scroll {
            sync_value(
                left.pan_changed,
                right.pan_changed,
                &mut self.left.pan,
                &mut self.right.pan,
            );
        }
    }
}

fn sync_value<T: Copy>(left_changed: bool, right_changed: bool, left: &mut T, right: &mut T) {
    if left_changed {
        *right = *left;
    } else if right_changed {
        *left = *right;
    }
}

fn draw_pane(
    ui: &mut egui::Ui,
    id: &str,
    rect: egui::Rect,
    pane: &mut Pane,
    image: Option<(&egui::TextureHandle, (u32, u32))>,
) -> PaneEvent {
    let ppp = ui.ctx().pixels_per_point();
    let Pane { zoom, pan, .. } = &mut *pane;
    let mut ev = PaneEvent::default();
    let resp = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, egui::Color32::BLACK);
    let Some((tex, (iw, ih))) = image else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            crate::i18n::tr("No picture loaded"),
            egui::FontId::proportional(14.0),
            egui::Color32::from_gray(130),
        );
        return ev;
    };
    let (iw, ih) = (iw as f64, ih as f64);
    let fit = ((rect.width() * ppp) as f64 / iw)
        .min((rect.height() * ppp) as f64 / ih)
        .min(1.0)
        * 100.0;
    let cur = zoom.unwrap_or(fit);

    let origin = |z: f64, pan: egui::Vec2| -> egui::Pos2 {
        let (dw, dh) = ((iw * z / 100.0) as f32 / ppp, (ih * z / 100.0) as f32 / ppp);
        let x = if dw <= rect.width() {
            rect.min.x + (rect.width() - dw) / 2.0
        } else {
            rect.min.x + pan.x.clamp(rect.width() - dw, 0.0)
        };
        let y = if dh <= rect.height() {
            rect.min.y + (rect.height() - dh) / 2.0
        } else {
            rect.min.y + pan.y.clamp(rect.height() - dh, 0.0)
        };
        egui::pos2(x, y)
    };

    // wheel: Ctrl = zoom, plain = scroll
    let (ctrl, wheel) = ui.ctx().input(|i| {
        let mut sum = egui::Vec2::ZERO;
        for e in &i.events {
            if let egui::Event::MouseWheel { delta, .. } = e {
                sum += *delta;
            }
        }
        (i.modifiers.ctrl, sum)
    });
    if resp.hovered() && wheel != egui::Vec2::ZERO {
        if ctrl && wheel.y != 0.0 {
            if let Some(new) = zoom_step(cur, if wheel.y > 0.0 { 1 } else { -1 }, 10, 0, iw, ih) {
                let anchor = resp.hover_pos().unwrap_or(rect.center());
                let o = origin(cur, *pan);
                let (ix, iy) = (
                    ((anchor.x - o.x) * ppp) as f64 / (cur / 100.0),
                    ((anchor.y - o.y) * ppp) as f64 / (cur / 100.0),
                );
                *zoom = Some(new);
                pan.x = anchor.x - rect.min.x - (ix * new / 100.0) as f32 / ppp;
                pan.y = anchor.y - rect.min.y - (iy * new / 100.0) as f32 / ppp;
                ev.zoom_changed = true;
                ev.pan_changed = true;
            }
        } else {
            *pan += wheel * 40.0;
            ev.pan_changed = true;
        }
    }
    if [
        egui::PointerButton::Secondary,
        egui::PointerButton::Middle,
        egui::PointerButton::Primary,
    ]
    .into_iter()
    .any(|button| resp.dragged_by(button))
    {
        *pan += resp.drag_delta();
        ev.pan_changed = true;
    }
    let z = zoom.unwrap_or(fit);
    let (dw, dh) = ((iw * z / 100.0) as f32 / ppp, (ih * z / 100.0) as f32 / ppp);
    pan.x = pan.x.clamp((rect.width() - dw).min(0.0), 0.0);
    pan.y = pan.y.clamp((rect.height() - dh).min(0.0), 0.0);
    let o = origin(z, *pan);
    painter.image(
        tex.id(),
        egui::Rect::from_min_size(o, egui::vec2(dw, dh)),
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    pane.shown_zoom = z;
    ev
}
