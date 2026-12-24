//! Everything behind the Edit menu: selections (shapes, ratios, grids, inversion), Paint dialog,
//! Insert text, overlay/watermark, strips, auto-crop, paste special, favorites.

use super::*;
use crate::paint::Tool;
use crate::textdraw::{self, FontChoice};

#[path = "paint_tools.rs"]
mod paint_tools;
#[path = "selection.rs"]
mod selection;
pub(crate) use selection::{SelDrag, SelHit};

/// Name pattern for pictures pasted as new image (the original's "Name for pasted image (placeholders)"
/// setting; its default was not found, **estimated**).
pub const PASTE_NAME: &str = "pasted_###";

/// "Create maximized selection (ratio:)" entries in the Edit menu.
pub const RATIOS: [(&str, u32, u32); 10] = [
    ("1 : 1", 1, 1),
    ("3 : 2", 3, 2),
    ("4 : 3", 4, 3),
    ("16 : 9", 16, 9),
    ("16 : 10", 16, 10),
    ("21 : 9 (2.370:1)", 237, 100),
    ("2 : 3", 2, 3),
    ("3 : 4", 3, 4),
    ("9 : 16", 9, 16),
    ("10 : 16", 10, 16),
];

#[derive(Clone)]
pub struct TextParams {
    pub text: String,
    pub size: f32,
    pub color: [u8; 3],
    pub x: i32,
    pub y: i32,
    pub bg_on: bool,
    pub bg: [u8; 3],
    pub opacity: u8,
    pub bg_opacity: u8,
    pub bold: bool,
    pub mono: bool,
}

#[derive(Clone)]
pub struct OverlayParams {
    pub use_color: bool,
    pub color: [u8; 3],
    pub path: Option<PathBuf>,
    pub img: Option<RgbaImage>,
    pub opacity: u8,
    pub scale: u32,
    pub anchor: usize,
}

pub fn render_text(base: &RgbaImage, p: &TextParams) -> RgbaImage {
    let mut out = base.clone();
    let choice = if p.mono {
        FontChoice::Mono
    } else {
        FontChoice::Sans
    };
    let op = p.opacity as f32 / 100.0;
    if p.bg_on {
        let (w, h) = textdraw::measure(&p.text, p.size, choice);
        textdraw::fill_box(
            &mut out,
            (p.x - 2, p.y - 2),
            (w + 4, h + 4),
            p.bg,
            p.bg_opacity as f32 / 100.0,
        );
    }
    textdraw::draw_text(
        &mut out,
        &p.text,
        (p.x, p.y),
        textdraw::TextStyle {
            size: p.size,
            font: choice,
            color: p.color,
            opacity: op,
            bold: p.bold,
        },
    );
    out
}

/// Overlay region: the selection when there is one, else the whole picture.
pub fn render_overlay(
    base: &RgbaImage,
    region: (u32, u32, u32, u32),
    p: &OverlayParams,
) -> RgbaImage {
    let op = p.opacity as f32 / 100.0;
    if p.use_color {
        return ops::overlay_color(base, region, p.color, op);
    }
    let Some(ov) = &p.img else {
        return base.clone();
    };
    let k = p.scale.max(1) as f32 / 100.0;
    let (nw, nh) = (
        ((ov.width() as f32 * k).round() as u32).max(1),
        ((ov.height() as f32 * k).round() as u32).max(1),
    );
    let scaled = if (nw, nh) == ov.dimensions() {
        ov.clone()
    } else {
        ops::resize(ov, nw, nh, image::imageops::FilterType::Lanczos3)
    };
    let (rx, ry, rw, rh) = region;
    let ax = (p.anchor % 3) as i64;
    let ay = (p.anchor / 3) as i64;
    let x = rx as i64 + ((rw as i64 - nw as i64) * ax) / 2;
    let y = ry as i64 + ((rh as i64 - nh as i64) * ay) / 2;
    ops::overlay_image(base, &scaled, x, y, op)
}

pub fn action_label(a: Action) -> Option<&'static str> {
    Some(match a {
        Action::Open => "Open...",
        Action::Save => "Save",
        Action::SaveAs => "Save as...",
        Action::Rename => "Rename File...",
        Action::MoveFile => "Move File...",
        Action::CopyFile => "Copy File...",
        Action::Delete => "Delete File",
        Action::CropSel => "Crop selection (Cut out)",
        Action::RotL => "Rotate Left",
        Action::RotR => "Rotate Right",
        Action::FlipV => "Vertical Flip",
        Action::FlipH => "Horizontal Flip",
        Action::Resize => "Resize/Resample...",
        Action::CanvasSize => "Change canvas size...",
        Action::IncreaseDepth => "Increase colour depth...",
        Action::DecreaseDepth => "Decrease colour depth...",
        Action::Gray => "Convert to greyscale",
        Action::Negative => "Negative (invert image)",
        Action::ColorCorr => "Colour corrections...",
        Action::AutoAdjust => "Auto-adjust colours",
        Action::Sharpen => "Sharpen",
        Action::Sepia => "Sepia",
        Action::SwapColors(_) => "Swap colours",
        Action::StainedGlass => "Stained Glass effect...",
        Action::SkewShear => "Skew/Shear image effect...",
        Action::TiltShift => "Tilt-Shift effect...",
        Action::SpeechBubble => "Insert Speech Bubbles/Balloons...",
        Action::Blur => "Blur",
        Action::EffectsBrowser => "Effects browser...",
        Action::Effect(_) => "Effects",
        Action::Info => "Information...",
        Action::Cut => "Cut - selection",
        Action::Copy => "Copy",
        Action::Paste => "Paste",
        Action::Batch => "Batch Conversion/Rename...",
        Action::Search => "Search files...",
        Action::Compare => "Compare images...",
        Action::Paint => "Show Paint dialog",
        Action::CustomSel => "Create custom selection...",
        Action::MaxCenterSel => "Maximise and centre selection",
        Action::InsertText => "Insert text...",
        Action::InsertOverlay => "Insert overlay/watermark colour/image...",
        Action::CutOutside => "Cut - area outside of the selection",
        Action::AutoCrop => "Auto-crop borders",
        Action::AutoCropShow => "Auto-crop borders - Show selection",
        Action::CropVisible => "Crop visible image area",
        Action::CaptureVisible => "Capture visible window area (incl. zoom)",
        _ => return None,
    })
}

impl App {
    // ------------------------------------------------------------ selection helpers

    /// An effect from the Image menu: applied to the selection (or outside of it when inverted).
    pub(crate) fn modify_fx(&mut self, f: impl FnOnce(&RgbaImage) -> RgbaImage) {
        let sel = self.sel;
        match self.sel_mask(true) {
            Some(mask) => {
                self.modify(|i| sel::blend_masked(i, &f(i), &mask));
                self.sel = sel; // the selection stays after an effect
            }
            None => self.modify(f),
        }
    }

    pub(crate) fn copy_cut(&mut self, cut: bool) {
        let Some(d) = &self.doc else { return };
        let mask = self.sel_mask(false);
        if cut && mask.is_none() {
            self.last_msg = "Cut needs a selection: drag a rectangle over the picture".into();
            return;
        }
        let img = match &mask {
            Some(m) => selection::crop_masked(&d.img, m),
            None => d.img.clone(),
        };
        if !self.clip_set(&img) {
            self.last_msg = "Could not access the clipboard".into();
            return;
        }
        self.last_msg = if cut {
            "Cut to clipboard".into()
        } else {
            "Copied to clipboard".into()
        };
        if let (true, Some(m)) = (cut, mask) {
            let sel = self.sel;
            self.modify(|i| {
                let mut o = i.clone();
                for y in m.y..m.y + m.h {
                    for x in m.x..m.x + m.w {
                        if m.inside(x, y) {
                            o.put_pixel(x, y, image::Rgba(CUT_FILL));
                        }
                    }
                }
                o
            });
            self.sel = sel;
        }
    }

    fn visible_image_rect(&self) -> Option<(u32, u32, u32, u32)> {
        let (iw, ih) = self.image_size()?;
        let view = self.view_rect;
        let zoom = self.effective_zoom(view.size());
        let (ox, oy) = self.image_origin(view, zoom, iw, ih);
        let k = zoom / 100.0 / self.ppp as f64; // screen points per picture pixel
        let x0 = ((view.min.x - ox) as f64 / k).max(0.0).floor();
        let y0 = ((view.min.y - oy) as f64 / k).max(0.0).floor();
        let x1 = (((view.max.x - ox) as f64 / k).min(iw)).ceil();
        let y1 = (((view.max.y - oy) as f64 / k).min(ih)).ceil();
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        Some((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
    }

    pub(crate) fn record_favorite(&mut self, a: Action) {
        if action_label(a).is_none() || a == Action::Paint {
            return;
        }
        self.favorites.retain(|f| *f != a);
        self.favorites.insert(0, a);
        self.favorites.truncate(10);
    }

    pub(crate) fn next_paste_name(&mut self) -> String {
        let n = self.paste_counter as u64;
        self.paste_counter += 1;
        batch::expand_name(PASTE_NAME, "", "", n)
    }

    // ------------------------------------------------------------ actions

    pub(crate) fn do_edit_action(&mut self, ctx: &egui::Context, a: Action) {
        let has = self.doc.is_some();
        match a {
            Action::Paint => {
                self.paint.open = !self.paint.open;
                if self.paint.open && self.paint.tool == Tool::Select {
                    self.paint.tool = Tool::Pencil;
                }
            }
            Action::CustomSel => {
                if let Some((w, h)) = self.image_size() {
                    let (x, y, sw, sh) =
                        self.sel_rect_px()
                            .unwrap_or((0, 0, w as u32 / 2, h as u32 / 2));
                    self.dialog = Dialog::CustomSel { x, y, w: sw, h: sh };
                }
            }
            Action::MaxRatio(rw, rh) => {
                if let Some((w, h)) = self.image_size() {
                    let (x, y, sw, sh) = ops::max_ratio_rect(w as u32, h as u32, rw, rh);
                    self.set_selection_rect(x, y, sw, sh);
                }
            }
            Action::MaxRatioCurrent | Action::MaxCenterSel => {
                if let (Some((w, h)), Some((_, _, sw, sh))) =
                    (self.image_size(), self.sel_rect_px())
                {
                    let (x, y, nw, nh) = ops::max_ratio_rect(w as u32, h as u32, sw, sh);
                    self.set_selection_rect(x, y, nw, nh);
                } else if has {
                    self.last_msg = "Make a selection first".into();
                }
            }
            Action::RestoreSel => {
                if let Some((a, b, shape, poly)) = self.last_sel.clone() {
                    self.sel = Some((a, b));
                    self.sel_shape = shape;
                    self.sel_poly = poly;
                }
            }
            Action::InsertText => {
                let (x, y) = self
                    .sel_rect_px()
                    .map(|r| (r.0 as i32, r.1 as i32))
                    .unwrap_or((10, 10));
                self.start_text(x, y, [255, 255, 255]);
            }
            Action::InsertOverlay => {
                if let Some(d) = &self.doc {
                    let p = OverlayParams {
                        use_color: false,
                        color: [255, 255, 255],
                        path: None,
                        img: None,
                        opacity: 50,
                        scale: 100,
                        anchor: 4,
                    };
                    self.dialog = Dialog::Overlay {
                        base: d.img.clone(),
                        p,
                    };
                }
            }
            Action::CutOutside => {
                let Some(m) = self.sel_mask(false) else {
                    self.last_msg = "Make a selection first".into();
                    return;
                };
                let sel = self.sel;
                self.modify(|i| {
                    let mut o = i.clone();
                    for (x, y, p) in o.enumerate_pixels_mut() {
                        if !m.inside(x, y) {
                            *p = image::Rgba(CUT_FILL);
                        }
                    }
                    o
                });
                self.sel = sel;
            }
            Action::StripRemoveH
            | Action::StripRemoveV
            | Action::StripInsertH
            | Action::StripInsertV => {
                let Some((x, y, w, h)) = self.sel_rect_px() else {
                    self.last_msg =
                        "Make a selection first (its height or width sets the strip)".into();
                    return;
                };
                let fill = image::Rgba(CUT_FILL);
                match a {
                    Action::StripRemoveH => self.modify(|i| ops::remove_hstrip(i, y, h)),
                    Action::StripRemoveV => self.modify(|i| ops::remove_vstrip(i, x, w)),
                    Action::StripInsertH => self.modify(|i| ops::insert_hstrip(i, y, h, fill)),
                    _ => self.modify(|i| ops::insert_vstrip(i, x, w, fill)),
                }
                self.manual_zoom = None;
            }
            Action::AutoCrop | Action::AutoCropShow => self.auto_crop(a == Action::AutoCropShow),
            Action::CropVisible | Action::CaptureVisible => {
                self.crop_visible(a == Action::CaptureVisible)
            }
            Action::PasteSpecial(side) => {
                if !has {
                    return;
                }
                match self.clip_get() {
                    None => self.last_msg = "There is no image in the clipboard".into(),
                    Some(clip) => {
                        self.modify(|i| ops::append_side(i, &clip, side, image::Rgba(CUT_FILL)));
                        self.manual_zoom = None;
                        self.last_msg = "Pasted on the side".into();
                    }
                }
            }
            Action::PasteCounter => {
                self.dialog = Dialog::PasteCounter {
                    n: self.paste_counter,
                }
            }
            Action::ClearClipboard => {
                if self.clipboard.is_none() {
                    self.clipboard = arboard::Clipboard::new().ok();
                }
                let ok = self
                    .clipboard
                    .as_mut()
                    .map(|c| c.clear().is_ok())
                    .unwrap_or(false);
                self.last_msg = if ok {
                    "Clipboard cleared".into()
                } else {
                    "Could not access the clipboard".into()
                };
            }
            _ => {}
        }
        let _ = ctx;
    }

    fn auto_crop(&mut self, select_only: bool) {
        let tol = self.s.autocrop_tol;
        let border = self
            .doc
            .as_ref()
            .and_then(|d| ops::auto_crop_rect(&d.img, tol));
        let Some((x, y, w, h)) = border else {
            self.last_msg = "Nothing to crop: no border found".into();
            return;
        };
        if select_only {
            self.set_selection_rect(x, y, w, h);
        } else {
            self.modify(|img| ops::crop(img, x, y, w, h));
            self.manual_zoom = None;
        }
    }

    fn crop_visible(&mut self, at_zoom: bool) {
        let Some((x, y, w, h)) = self.visible_image_rect() else {
            return;
        };
        let zoom = self.zoom_shown;
        self.modify(|img| {
            let part = ops::crop(img, x, y, w, h);
            if !at_zoom || (zoom - 100.0).abs() < 0.5 {
                return part;
            }
            let width = ((f64::from(w) * zoom / 100.0).round() as u32).max(1);
            let height = ((f64::from(h) * zoom / 100.0).round() as u32).max(1);
            ops::resize(&part, width, height, image::imageops::FilterType::Lanczos3)
        });
        self.manual_zoom = None;
    }

    /// Show a preview image without touching the undo list.
    pub(crate) fn set_preview(&mut self, img: RgbaImage) {
        let v = self.next_version();
        if let Some(d) = self.doc.as_mut() {
            d.show_preview(img, v);
        }
    }

    /// The live preview ends: `keep` = confirmed (the shown pixels stay, `base` becomes the undo step), else `base` is shown.
    pub(crate) fn finish_preview(&mut self, base: RgbaImage, keep: bool) {
        let v = self.next_version();
        let levels = self.s.undo_levels;
        if let Some(d) = self.doc.as_mut() {
            if keep {
                d.commit_preview(base, levels, true, v);
            } else {
                d.cancel_preview(base, v);
            }
        }
    }

    /// Opens the Insert text dialog with the text at (x, y).
    pub(crate) fn start_text(&mut self, x: i32, y: i32, color: [u8; 3]) {
        if let Some(d) = &self.doc {
            let size = (d.img.height() as f32 / 14.0).clamp(14.0, 96.0);
            let p = TextParams {
                text: "Text".into(),
                size,
                color,
                x,
                y,
                bg_on: false,
                bg: [0, 0, 0],
                opacity: 100,
                bg_opacity: 100,
                bold: false,
                mono: false,
            };
            let base = d.img.clone();
            let img = render_text(&base, &p);
            self.set_preview(img);
            self.dialog = Dialog::Text { base, p };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_overlay_render() {
        let base = RgbaImage::from_pixel(100, 60, image::Rgba([0, 0, 0, 255]));
        let p = TextParams {
            text: "Hi".into(),
            size: 30.0,
            color: [255, 255, 255],
            x: 5,
            y: 5,
            bg_on: false,
            bg: [0; 3],
            opacity: 100,
            bg_opacity: 100,
            bold: false,
            mono: false,
        };
        let out = render_text(&base, &p);
        assert!(out.pixels().filter(|q| q[0] > 128).count() > 20);
        let faint = render_text(
            &base,
            &TextParams {
                opacity: 20,
                ..p.clone()
            },
        );
        assert!(
            faint.pixels().map(|q| q[0] as u32).max().unwrap() <= 60,
            "20 % opacity must stay dark"
        );
        let boxed = render_text(
            &base,
            &TextParams {
                bg_on: true,
                bg: [200, 0, 0],
                ..p.clone()
            },
        );
        assert_eq!(
            boxed.get_pixel(4, 4)[0],
            200,
            "background box behind the text"
        );
        let half = render_text(
            &base,
            &TextParams {
                bg_on: true,
                bg: [200, 0, 0],
                bg_opacity: 50,
                ..p.clone()
            },
        );
        assert_eq!(
            half.get_pixel(4, 4)[0],
            100,
            "background transparency is separate from the text's"
        );
        let both = render_text(
            &base,
            &TextParams {
                bg_on: true,
                bg: [200, 0, 0],
                bg_opacity: 100,
                opacity: 0,
                ..p
            },
        );
        assert_eq!(both.get_pixel(4, 4)[0], 200);
        assert!(
            both.pixels().all(|q| q[1] == 0 && q[2] == 0),
            "fully transparent text leaves only the box"
        );
        let ov = OverlayParams {
            use_color: true,
            color: [255, 255, 255],
            path: None,
            img: None,
            opacity: 50,
            scale: 100,
            anchor: 4,
        };
        let c = render_overlay(&base, (0, 0, 50, 60), &ov);
        assert_eq!(c.get_pixel(10, 10)[0], 128);
        assert_eq!(c.get_pixel(80, 10)[0], 0, "outside the region stays");
        let small = RgbaImage::from_pixel(10, 10, image::Rgba([255, 255, 255, 255]));
        let ovi = OverlayParams {
            use_color: false,
            img: Some(small),
            anchor: 0,
            opacity: 100,
            ..ov
        };
        let w = render_overlay(&base, (0, 0, 100, 60), &ovi);
        assert_eq!(w.get_pixel(5, 5)[0], 255);
        assert_eq!(w.get_pixel(50, 30)[0], 0);
    }

    #[test]
    fn every_edit_action_has_a_label_or_is_internal() {
        assert_eq!(action_label(Action::AutoCrop), Some("Auto-crop borders"));
        assert!(action_label(Action::ZoomIn).is_none());
    }
}
