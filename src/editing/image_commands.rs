//! Image menu commands and construction of their dialogs.

use super::*;

impl App {
    pub(crate) fn do_img_action(&mut self, _ctx: &egui::Context, a: Action) {
        let (iw, ih) = self
            .image_size()
            .map(|(w, h)| (w as u32, h as u32))
            .unwrap_or((640, 480));
        let base = self.doc.as_ref().map(|d| d.img.clone());
        match a {
            Action::NewImage => {
                self.dialog = Dialog::Img(Box::new(ImgDlg::New {
                    w: iw,
                    h: ih,
                    bpp: 24,
                    color: [255, 255, 255],
                    transparent: false,
                    gray: false,
                }));
            }
            Action::Panorama => {
                let files = self
                    .doc
                    .as_ref()
                    .and_then(|d| d.path.clone())
                    .into_iter()
                    .collect();
                self.dialog = Dialog::Img(Box::new(ImgDlg::Pano {
                    files,
                    vertical: false,
                    space: 0,
                    color: [0, 0, 0],
                    names: false,
                }));
            }
            Action::FineRotate => {
                if let Some(base) = base {
                    self.dialog = Dialog::Img(Box::new(ImgDlg::Rotate {
                        base,
                        deg: 0.0,
                        fill: [255, 255, 255],
                        transparent: false,
                        expand: true,
                    }));
                }
            }
            Action::ShapeDlg | Action::ShapeHexStar => {
                if let Some(base) = base {
                    let radius = base.width().min(base.height()) / 8;
                    let kind = if a == Action::ShapeDlg { 1 } else { 3 };
                    self.open_img_dialog(ImgDlg::Shape {
                        base,
                        kind,
                        radius,
                        shadow: false,
                        dx: 8,
                        dy: 8,
                        blur: 8,
                        scolor: [0, 0, 0],
                        sopacity: 60,
                        bg: [255, 255, 255],
                        transparent: false,
                    });
                }
            }
            Action::EffectsBrowser | Action::Effect(_) if self.fx_open() => {
                // already open: an effect from the menu chooses it in the bar, the toolbar button / Ctrl+E closes the bar
                if let (Action::Effect(n), Dialog::Img(d)) = (a, &mut self.dialog) {
                    if let ImgDlg::Browser { sel, .. } = &mut **d {
                        *sel = (n as usize).clamp(1, 49);
                    }
                    // (the bar compares its settings from one frame to the next, and this change comes between two
                    // frames: the preview has to be made now or it would keep showing the previous effect)
                    let preview = d.render();
                    if let Some(img) = preview {
                        self.set_preview(img);
                    }
                } else if let Dialog::Img(d) = std::mem::replace(&mut self.dialog, Dialog::None) {
                    if let Some(base) = d.base() {
                        self.finish_preview(base.clone(), false);
                    }
                }
            }
            Action::EffectsBrowser | Action::Effect(_) => {
                if let Some(base) = base {
                    let sel = match a {
                        Action::Effect(n) => n as usize,
                        _ => self.s.effects_filter,
                    }
                    .clamp(1, 49);
                    let mut vals = effects::defaults();
                    vals[1][0] = self.s.blur_amount;
                    let region = self.sel_rect_px();
                    self.open_img_dialog(ImgDlg::Browser {
                        base,
                        sel,
                        vals,
                        cartoon: Default::default(),
                        region,
                    });
                }
            }
            Action::StainedGlass => {
                if let Some(base) = base {
                    let region = self.sel_rect_px();
                    self.open_img_dialog(ImgDlg::Stained {
                        base,
                        p: Default::default(),
                        region,
                    });
                }
            }
            Action::SkewShear => {
                if let Some(base) = base {
                    self.open_img_dialog(ImgDlg::Skew {
                        base,
                        p: Default::default(),
                    });
                }
            }
            Action::TiltShift => {
                if let Some(base) = base {
                    let region = self.sel_rect_px();
                    self.open_img_dialog(ImgDlg::Tilt {
                        base,
                        p: Default::default(),
                        region,
                    });
                }
            }
            Action::SpeechBubble => {
                if let Some(base) = base {
                    let region = self.sel_rect_px();
                    self.open_img_dialog(ImgDlg::Bubble {
                        base,
                        p: Default::default(),
                        region,
                    });
                }
            }
            Action::Blur => {
                if let Some(base) = base {
                    let amount = self.s.blur_amount;
                    self.open_img_dialog(ImgDlg::Blur { base, amount });
                }
            }
            Action::Frame => {
                if let Some(base) = base {
                    self.open_img_dialog(ImgDlg::Frame {
                        base,
                        uniform: true,
                        w: [20; 4],
                        color: [0, 0, 0],
                        outside: true,
                    });
                }
            }
            Action::AlphaDlg => {
                if let Some(base) = base {
                    let p = *base.get_pixel(0, 0);
                    self.dialog = Dialog::Img(Box::new(ImgDlg::Alpha {
                        base,
                        mode: 0,
                        color: [p[0], p[1], p[2]],
                        tol: 0,
                        level: 100,
                        window: self.s.view_bg,
                    }));
                }
            }
            Action::ReplaceColor => {
                if let Some(base) = base {
                    self.dialog = Dialog::Img(Box::new(ImgDlg::Replace {
                        base,
                        from: [255, 255, 255],
                        to: [255, 0, 0],
                        tol: 20,
                        keep_shading: true,
                    }));
                }
            }
            Action::Tiles => {
                if base.is_some() {
                    self.dialog = Dialog::Img(Box::new(ImgDlg::Tiles {
                        cols: 2,
                        rows: 2,
                        space: 0,
                        color: [0, 0, 0],
                    }));
                }
            }
            Action::ShowChannel(c) => {
                if base.is_some() {
                    self.modify_fx(|i| ops::show_channel(i, c as usize));
                }
            }
            Action::NegChannel(c) => {
                if base.is_some() {
                    let which = [c == 1, c == 2, c == 3];
                    self.modify_fx(|i| ops::negative_channels(i, which));
                }
            }
            Action::Histogram => {
                self.hist.open = !self.hist.open;
            }
            Action::RedEye => match self.sel_mask(false) {
                Some(m) => {
                    let sel = self.sel;
                    self.modify(|i| sel::blend_masked(i, &ops::red_eye(i), &m));
                    self.sel = sel;
                }
                None => {
                    self.last_msg =
                        "Red eye reduction works inside the selection: select the eyes first".into()
                }
            },
            _ => {}
        }
    }
}
