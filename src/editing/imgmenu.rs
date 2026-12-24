//! Dialogs and commands of the Image menu: new picture, panorama, fine rotation, shapes and shadow, frame,
//! transparency colour, replace colour, histogram, tiles, red-eye reduction.

use super::*;
use image::Rgba;

#[path = "effects_browser.rs"]
mod effects_browser;
#[path = "histogram_window.rs"]
mod histogram_window;
#[path = "image_commands.rs"]
mod image_commands;
#[path = "image_dialog_widgets.rs"]
mod image_dialog_widgets;
#[path = "panorama.rs"]
mod panorama;

pub(crate) use histogram_window::HistState;
use panorama::build_panorama;

fn px(c: [u8; 3]) -> Rgba<u8> {
    Rgba([c[0], c[1], c[2], 255])
}

/// With a selection only the selected rectangle of `full` replaces the picture.
fn within_region(
    base: &RgbaImage,
    full: RgbaImage,
    region: Option<(u32, u32, u32, u32)>,
) -> RgbaImage {
    let Some((rx, ry, rw, rh)) = region else {
        return full;
    };
    if full.dimensions() != base.dimensions() {
        return full;
    }
    let mut out = base.clone();
    for y in ry..(ry + rh).min(base.height()) {
        for x in rx..(rx + rw).min(base.width()) {
            out.put_pixel(x, y, *full.get_pixel(x, y));
        }
    }
    out
}

/// Largest tolerance when choosing a transparent colour: "Tolerance value: (0 - 128)".
pub const TRANSPARENT_TOL_MAX: u8 = 128;

pub const SHAPE_NAMES: [&str; 6] = [
    "No shape",
    "Rounded corners",
    "Ellipse / circle",
    "Hexagon",
    "Star",
    "Heart",
];

#[derive(Clone)]
pub enum ImgDlg {
    New {
        w: u32,
        h: u32,
        bpp: u32,
        color: [u8; 3],
        transparent: bool,
        gray: bool,
    },
    Pano {
        files: Vec<PathBuf>,
        vertical: bool,
        space: u32,
        color: [u8; 3],
        names: bool,
    },
    Rotate {
        base: RgbaImage,
        deg: f32,
        fill: [u8; 3],
        transparent: bool,
        expand: bool,
    },
    Shape {
        base: RgbaImage,
        kind: usize,
        radius: u32,
        shadow: bool,
        dx: i32,
        dy: i32,
        blur: u32,
        scolor: [u8; 3],
        sopacity: u8,
        bg: [u8; 3],
        transparent: bool,
    },
    Frame {
        base: RgbaImage,
        uniform: bool,
        w: [u32; 4],
        color: [u8; 3],
        outside: bool,
    },
    Alpha {
        base: RgbaImage,
        mode: usize,
        color: [u8; 3],
        tol: u8,
        level: u8,
        window: [u8; 3],
    },
    Replace {
        base: RgbaImage,
        from: [u8; 3],
        to: [u8; 3],
        tol: u8,
        keep_shading: bool,
    },
    Tiles {
        cols: u32,
        rows: u32,
        space: u32,
        color: [u8; 3],
    },
    Blur {
        base: RgbaImage,
        amount: i32,
    },
    Browser {
        base: RgbaImage,
        sel: usize,
        vals: Vec<[i32; 2]>,
        cartoon: effects::CartoonParams,
        region: Option<(u32, u32, u32, u32)>,
    },
    Stained {
        base: RgbaImage,
        p: effects_dlg::StainedParams,
        region: Option<(u32, u32, u32, u32)>,
    },
    Skew {
        base: RgbaImage,
        p: effects_dlg::SkewParams,
    },
    Tilt {
        base: RgbaImage,
        p: effects_dlg::TiltParams,
        region: Option<(u32, u32, u32, u32)>,
    },
    Bubble {
        base: RgbaImage,
        p: effects_dlg::BubbleParams,
        region: Option<(u32, u32, u32, u32)>,
    },
}

impl ImgDlg {
    pub fn title(&self) -> &'static str {
        match self {
            ImgDlg::New { .. } => "New image",
            ImgDlg::Pano { .. } => "Merge images",
            ImgDlg::Rotate { .. } => "Rotate image",
            ImgDlg::Shape { .. } => "Shape and shadow",
            ImgDlg::Frame { .. } => "Frame",
            ImgDlg::Alpha { .. } => "Transparency",
            ImgDlg::Replace { .. } => "Replace colour",
            ImgDlg::Tiles { .. } => "Tiled image",
            ImgDlg::Blur { .. } => "Blur",
            ImgDlg::Browser { .. } => "Effects browser",
            ImgDlg::Stained { .. } => "Stained glass",
            ImgDlg::Skew { .. } => "Skew image",
            ImgDlg::Tilt { .. } => "Tilt-shift",
            ImgDlg::Bubble { .. } => "Speech bubble",
        }
    }

    /// The untouched picture the live preview is made from.
    pub fn base(&self) -> Option<&RgbaImage> {
        match self {
            ImgDlg::Rotate { base, .. }
            | ImgDlg::Shape { base, .. }
            | ImgDlg::Frame { base, .. }
            | ImgDlg::Alpha { base, .. }
            | ImgDlg::Replace { base, .. }
            | ImgDlg::Blur { base, .. }
            | ImgDlg::Browser { base, .. }
            | ImgDlg::Stained { base, .. }
            | ImgDlg::Skew { base, .. }
            | ImgDlg::Tilt { base, .. }
            | ImgDlg::Bubble { base, .. } => Some(base),
            _ => None,
        }
    }

    pub fn key(&self) -> String {
        match self {
            ImgDlg::Rotate {
                deg,
                fill,
                transparent,
                expand,
                ..
            } => format!("{deg}{fill:?}{transparent}{expand}"),
            ImgDlg::Shape {
                kind,
                radius,
                shadow,
                dx,
                dy,
                blur,
                scolor,
                sopacity,
                bg,
                transparent,
                ..
            } => format!(
                "{kind}{radius}{shadow}{dx}{dy}{blur}{scolor:?}{sopacity}{bg:?}{transparent}"
            ),
            ImgDlg::Frame {
                uniform,
                w,
                color,
                outside,
                ..
            } => format!("{uniform}{w:?}{color:?}{outside}"),
            ImgDlg::Alpha {
                mode,
                color,
                tol,
                level,
                ..
            } => format!("{mode}{color:?}{tol}{level}"),
            ImgDlg::Replace {
                from,
                to,
                tol,
                keep_shading,
                ..
            } => format!("{from:?}{to:?}{tol}{keep_shading}"),
            ImgDlg::Blur { amount, .. } => format!("{amount}"),
            ImgDlg::Browser {
                sel, vals, cartoon, ..
            } => format!("{sel}/{:?}/{cartoon:?}", vals[*sel]),
            ImgDlg::Stained { p, .. } => format!("{p:?}"),
            ImgDlg::Skew { p, .. } => format!("{p:?}"),
            ImgDlg::Tilt { p, .. } => format!("{p:?}"),
            ImgDlg::Bubble { p, .. } => format!("{p:?}"),
            _ => String::new(),
        }
    }

    /// The picture the dialog would produce now (for the dialogs with a live preview).
    pub fn render(&self) -> Option<RgbaImage> {
        Some(match self {
            ImgDlg::Rotate {
                base,
                deg,
                fill,
                transparent,
                expand,
            } => {
                let f = if *transparent {
                    Rgba([fill[0], fill[1], fill[2], 0])
                } else {
                    px(*fill)
                };
                ops::rotate_angle(base, *deg, f, *expand)
            }
            ImgDlg::Shape {
                base,
                kind,
                radius,
                shadow,
                dx,
                dy,
                blur,
                scolor,
                sopacity,
                bg,
                transparent,
            } => {
                let k = match kind {
                    1 => ops::ShapeKind::Rounded(*radius),
                    2 => ops::ShapeKind::Ellipse,
                    3 => ops::ShapeKind::Hexagon,
                    4 => ops::ShapeKind::Star,
                    5 => ops::ShapeKind::Heart,
                    _ => ops::ShapeKind::None,
                };
                let bgo = if *transparent { None } else { Some(px(*bg)) };
                let shaped = ops::apply_shape(base, k, None);
                if *shadow {
                    ops::drop_shadow(
                        &shaped,
                        ops::ShadowStyle {
                            offset: (*dx, *dy),
                            blur: *blur,
                            color: *scolor,
                            opacity: f32::from(*sopacity) / 100.0,
                        },
                        bgo,
                    )
                } else if let (Some(b), true) = (bgo, k != ops::ShapeKind::None) {
                    ops::flatten_alpha(&shaped, [b[0], b[1], b[2]])
                } else {
                    shaped
                }
            }
            ImgDlg::Frame {
                base,
                uniform,
                w,
                color,
                outside,
            } => {
                let wd = if *uniform { [w[0]; 4] } else { *w };
                ops::add_frame(base, wd, px(*color), *outside)
            }
            ImgDlg::Alpha {
                base,
                mode,
                color,
                tol,
                level,
                window,
            } => match mode {
                0 => ops::set_transparent(base, *color, *tol),
                1 => ops::flatten_alpha(base, *window),
                2 => ops::flatten_alpha(base, *color),
                _ => ops::set_opacity(base, *level),
            },
            ImgDlg::Replace {
                base,
                from,
                to,
                tol,
                keep_shading,
            } => ops::replace_color(base, *from, *to, *tol, *keep_shading),
            ImgDlg::Blur { base, amount } => ops::blur(base, *amount),
            ImgDlg::Browser {
                base,
                sel,
                vals,
                cartoon,
                region,
            } => {
                let full = if *sel == 48 {
                    effects::cartoonize(base, cartoon)
                } else {
                    effects::apply(base, *sel, vals[*sel][0], vals[*sel][1])
                        .unwrap_or_else(|| base.clone())
                };
                match region {
                    // with a selection only the selected rectangle changes
                    Some((rx, ry, rw, rh)) => {
                        let mut out = base.clone();
                        for y in *ry..(ry + rh).min(base.height()) {
                            for x in *rx..(rx + rw).min(base.width()) {
                                out.put_pixel(x, y, *full.get_pixel(x, y));
                            }
                        }
                        out
                    }
                    None => full,
                }
            }
            ImgDlg::Stained { base, p, region } => {
                within_region(base, effects_dlg::stained_glass(base, p), *region)
            }
            ImgDlg::Skew { base, p } => effects_dlg::skew_shear(base, p),
            ImgDlg::Tilt { base, p, region } => {
                within_region(base, effects_dlg::tilt_shift(base, p), *region)
            }
            ImgDlg::Bubble { base, p, region } => effects_dlg::speech_bubble(base, p, *region),
            _ => return None,
        })
    }

    pub fn wants_pick(&self) -> bool {
        matches!(self, ImgDlg::Alpha { mode: 0, .. } | ImgDlg::Replace { .. })
    }

    /// A click into the picture chose a colour.
    pub fn pick(&mut self, x: u32, y: u32) -> bool {
        match self {
            ImgDlg::Alpha { base, color, .. } if x < base.width() && y < base.height() => {
                let p = base.get_pixel(x, y);
                *color = [p[0], p[1], p[2]];
                true
            }
            ImgDlg::Replace { base, from, .. } if x < base.width() && y < base.height() => {
                let p = base.get_pixel(x, y);
                *from = [p[0], p[1], p[2]];
                true
            }
            _ => false,
        }
    }
}

impl App {
    pub(crate) fn set_new_doc(&mut self, img: RgbaImage, bpp: u32, name: &str) {
        if self.ask_save(Pending::NewDoc(Box::new((
            img.clone(),
            bpp,
            name.to_string(),
        )))) {
            return;
        }
        let version = self.next_version();
        self.doc = Some(Doc::unsaved(img, bpp, "New", name.into(), version));
        self.sel = None;
        self.sel_poly.clear();
        self.pan = egui::Vec2::ZERO;
        self.manual_zoom = None;
        self.thumbs_mode = false;
    }

    fn open_img_dialog(&mut self, d: ImgDlg) {
        if let Some(img) = d.render() {
            self.set_preview(img);
        }
        self.dialog = Dialog::Img(Box::new(d));
    }

    /// A click in the picture while a colour-picking dialog is open.
    pub(crate) fn img_pick(&mut self, ip: egui::Pos2) {
        if ip.x < 0.0 || ip.y < 0.0 {
            return;
        }
        let mut img = None;
        if let Dialog::Img(d) = &mut self.dialog {
            if d.pick(ip.x as u32, ip.y as u32) {
                img = d.render();
            }
        }
        if let Some(img) = img {
            self.set_preview(img);
        }
    }

    pub(crate) fn img_dialog_wants_pick(&self) -> bool {
        matches!(&self.dialog, Dialog::Img(d) if d.wants_pick())
    }

    pub(crate) fn img_dialog(&mut self, ctx: &egui::Context, mut d: Box<ImgDlg>) {
        // the Effects browser lives in its side bar (`effects_panel`), not in a window
        if matches!(*d, ImgDlg::Browser { .. }) {
            self.dialog = Dialog::Img(d);
            return;
        }
        let before = d.key();
        let window = match &*d {
            ImgDlg::New { .. } => crate::dialog_kit::DialogWindow::modal(d.title()).width(400.0),
            ImgDlg::Pano { .. } => crate::dialog_kit::DialogWindow::workspace(d.title())
                .width(480.0)
                .scroll(true),
            _ => crate::dialog_kit::DialogWindow::tool(d.title()),
        };
        let shown = window.show(ctx, |ui| d.ui(ui));
        let mut result = shown.inner.unwrap_or(0);
        if shown.closed {
            result = 2;
        }
        self.img_dialog_after(d, before, result);
    }

    /// Updates the preview and handles OK / Cancel after a dialog (or the Effects bar) was drawn.
    fn img_dialog_after(&mut self, d: Box<ImgDlg>, before: String, result: i32) {
        if d.key() != before {
            if let Some(img) = d.render() {
                self.set_preview(img);
            }
        }
        match result {
            0 => self.dialog = Dialog::Img(d),
            2 => {
                if let Some(base) = d.base() {
                    self.finish_preview(base.clone(), false);
                }
            }
            _ => self.finish_img_dialog(*d),
        }
    }

    /// A dialog with a live preview works on a copy ("base") of the picture it was started on. When another picture is
    /// shown meanwhile (next / previous, open ...), the Effects bar is moved over to the new picture (its settings
    /// stay); the other dialogs are closed, since cancelling them would put the old picture back.
    pub(crate) fn sync_dialog_with_picture(&mut self) {
        let has_base = matches!(&self.dialog, Dialog::Img(d) if d.base().is_some())
            || matches!(
                &self.dialog,
                Dialog::Text { .. } | Dialog::Color { .. } | Dialog::Overlay { .. }
            );
        let key = self.doc.as_ref().map(|d| (d.id, d.page));
        let (true, Some(key)) = (has_base, key) else {
            self.dlg_doc_key = None;
            return;
        };
        let old = self.dlg_doc_key.replace(key);
        if old.is_none() || old == Some(key) {
            return;
        }
        let Some(doc) = &self.doc else { return };
        if let Dialog::Img(d) = &mut self.dialog {
            if let ImgDlg::Browser { base, region, .. } = &mut **d {
                *base = doc.img.clone();
                *region = None;
                if let Some(preview) = d.render() {
                    self.set_preview(preview);
                }
                return;
            }
        }
        self.dialog = Dialog::None;
        self.dlg_doc_key = None;
    }

    /// Is the Effects browser bar open?
    pub(crate) fn fx_open(&self) -> bool {
        matches!(&self.dialog, Dialog::Img(d) if matches!(**d, ImgDlg::Browser { .. }))
    }

    /// The Effects browser: a vertical bar on the left side of the window (drawn before the central panel so that it
    /// takes its space). The picture shows the live preview.
    pub(crate) fn effects_panel(&mut self, ui: &mut egui::Ui) {
        if !self.fx_open() {
            return;
        }
        let Dialog::Img(mut d) = std::mem::replace(&mut self.dialog, Dialog::None) else {
            return;
        };
        let before = d.key();
        let mut result = 0;
        egui::Panel::left("effects_panel")
            .resizable(false)
            .exact_size(FX_W)
            .show(ui, |ui| {
                result = d.browser_ui(ui);
            });
        self.img_dialog_after(d, before, result);
    }

    fn finish_img_dialog(&mut self, d: ImgDlg) {
        match d {
            ImgDlg::New {
                w,
                h,
                bpp,
                color,
                transparent,
                gray,
            } => {
                let mut c = color;
                if gray {
                    let y =
                        ((30 * c[0] as u32 + 59 * c[1] as u32 + 11 * c[2] as u32 + 50) / 100) as u8;
                    c = [y, y, y];
                }
                let a = if transparent && bpp == 32 { 0 } else { 255 };
                let img = RgbaImage::from_pixel(w, h, Rgba([c[0], c[1], c[2], a]));
                self.set_new_doc(img, bpp, "new_image");
            }
            ImgDlg::Pano {
                files,
                vertical,
                space,
                color,
                names,
            } => match build_panorama(&files, vertical, space, color, names) {
                Ok((out, skipped)) => {
                    self.set_new_doc(out, 24, "panorama");
                    if skipped > 0 {
                        self.last_msg = crate::i18n::plural(
                            skipped as usize,
                            "{} picture skipped",
                            "{} pictures skipped",
                        );
                    }
                }
                Err(error) => self.show_message(error),
            },
            ImgDlg::Tiles {
                cols,
                rows,
                space,
                color,
            } => {
                let size = self
                    .doc
                    .as_ref()
                    .map(|d| ops::tile_size(d.img.width(), d.img.height(), cols, rows, space));
                match size {
                    Some(Err(e)) => self.show_message(e),
                    Some(Ok(_)) => {
                        // (the size was checked above, so this cannot fail)
                        self.modify(|i| {
                            ops::tile_image(i, cols, rows, space, px(color))
                                .unwrap_or_else(|_| i.clone())
                        });
                        self.manual_zoom = None;
                    }
                    None => {}
                }
            }
            ImgDlg::Browser {
                base, sel, vals, ..
            } => {
                self.s.effects_filter = sel;
                self.s.blur_amount = vals[1][0];
                self.s.save();
                self.finish_preview(base, true);
            }
            ImgDlg::Blur { base, amount } => {
                self.s.blur_amount = amount;
                self.s.save();
                self.finish_preview(base, true);
            }
            other => {
                // live-preview dialogs: keep what the preview shows, remember the original for undo
                if let Some(base) = other.base().cloned() {
                    self.finish_preview(base, true);
                    let has_alpha = self
                        .doc
                        .as_ref()
                        .map(|d| d.img.pixels().any(|p| p[3] != 255))
                        .unwrap_or(false);
                    if let (true, Some(d)) = (has_alpha, self.doc.as_mut()) {
                        d.bpp = 32;
                    }
                }
            }
        }
    }
}
