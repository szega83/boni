//! View menu extras: caption, automatic viewing, scroll lock, full screen options, multipage pictures.

use super::*;
use std::io::BufReader;

// ------------------------------------------------------------ multipage files

/// The container format of a file that can hold several pages (animated GIF frames, TIFF pages), judged by the
/// content and not by the file name: an animation called `x.png` is still an animation.
fn container(path: &Path) -> Option<image::ImageFormat> {
    let f = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .format()?;
    matches!(f, image::ImageFormat::Gif | image::ImageFormat::Tiff).then_some(f)
}

pub(crate) fn is_gif(path: &Path) -> bool {
    container(path) == Some(image::ImageFormat::Gif)
}

/// Number of pages (1 for ordinary pictures or when the file cannot be read as multipage).
pub(crate) fn count_pages(path: &Path) -> usize {
    if container(path).is_none() {
        return 1;
    }
    let Ok(f) = std::fs::File::open(path) else {
        return 1;
    };
    if is_gif(path) {
        use image::AnimationDecoder;
        match image::codecs::gif::GifDecoder::new(BufReader::new(f)) {
            Ok(d) => d.into_frames().filter(|f| f.is_ok()).count().max(1),
            Err(_) => 1,
        }
    } else {
        let Ok(mut d) = tiff::decoder::Decoder::new(BufReader::new(f)) else {
            return 1;
        };
        let mut n = 1;
        while d.more_images() {
            if d.next_image().is_err() {
                break;
            }
            n += 1;
        }
        n
    }
}

/// One page as a picture; counting starts at 0.
pub(crate) fn load_page(path: &Path, page: usize) -> Result<(RgbaImage, u32), String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if is_gif(path) {
        use image::AnimationDecoder;
        let d =
            image::codecs::gif::GifDecoder::new(BufReader::new(f)).map_err(|e| e.to_string())?;
        let frame = d
            .into_frames()
            .nth(page)
            .ok_or("no such page")?
            .map_err(|e| e.to_string())?;
        Ok((frame.into_buffer(), 8))
    } else {
        use tiff::ColorType;
        use tiff::decoder::DecodingResult;
        let mut d = tiff::decoder::Decoder::new(BufReader::new(f)).map_err(|e| e.to_string())?;
        for _ in 0..page {
            d.next_image().map_err(|e| e.to_string())?;
        }
        let (w, h) = d.dimensions().map_err(|e| e.to_string())?;
        let ct = d.colortype().map_err(|e| e.to_string())?;
        let data: Vec<u8> = match d.read_image().map_err(|e| e.to_string())? {
            DecodingResult::U8(v) => v,
            DecodingResult::U16(v) => v.iter().map(|x| (x >> 8) as u8).collect(),
            _ => return Err("this page uses a sample format that is not supported".into()),
        };
        let (n, bpp) = match ct {
            ColorType::Gray(_) => (1, 8),
            ColorType::GrayA(_) => (2, 16),
            ColorType::RGB(_) => (3, 24),
            ColorType::RGBA(_) => (4, 32),
            _ => return Err("this page uses a colour type that is not supported".into()),
        };
        let px = w as usize * h as usize;
        if data.len() < px * n {
            return Err("this page could not be decoded".into());
        }
        let mut out = RgbaImage::new(w, h);
        for (i, p) in out.pixels_mut().enumerate() {
            let s = &data[i * n..i * n + n];
            *p = match n {
                1 => image::Rgba([s[0], s[0], s[0], 255]),
                2 => image::Rgba([s[0], s[0], s[0], s[1]]),
                3 => image::Rgba([s[0], s[1], s[2], 255]),
                _ => image::Rgba([s[0], s[1], s[2], s[3]]),
            };
        }
        Ok((out, bpp))
    }
}

/// Calls `f` for the first `limit` pages in order. An animated GIF is decoded in one pass (asking for the pages one by
/// one would decode the frames before each of them again and again); a page that cannot be read is skipped.
pub(crate) fn each_page(path: &Path, limit: usize, mut f: impl FnMut(usize, RgbaImage)) {
    if is_gif(path) {
        use image::AnimationDecoder;
        let Ok(file) = std::fs::File::open(path) else {
            return;
        };
        let Ok(d) = image::codecs::gif::GifDecoder::new(BufReader::new(file)) else {
            return;
        };
        for (p, frame) in d.into_frames().take(limit).enumerate() {
            if let Ok(frame) = frame {
                f(p, frame.into_buffer());
            }
        }
    } else {
        for p in 0..limit {
            if let Ok((img, _)) = load_page(path, p) {
                f(p, img);
            }
        }
    }
}

impl App {
    /// Show page `n` (0-based, clamped) of the displayed multipage picture.
    pub(crate) fn goto_page(&mut self, n: i64) {
        let Some(d) = self.doc.as_ref() else { return };
        let (Some(path), pages) = (d.path.clone(), d.pages) else {
            return;
        };
        if pages <= 1 {
            self.last_msg = "This picture has only one page".into();
            return;
        }
        let n = n.clamp(0, pages as i64 - 1) as usize;
        if self.ask_save(Pending::Page(n as i64)) {
            return;
        }
        self.anim = None; // a page chosen by hand stops the animation
        match load_page(&path, n) {
            Ok((img, bpp)) => {
                self.sync_dialog_with_picture();
                let version = self.next_version();
                if let Some(d) = self.doc.as_mut() {
                    d.show_page(img, bpp, n, version);
                }
                self.sync_dialog_with_picture();
                self.sel = None;
                if !self.lock_scroll {
                    self.pan = egui::Vec2::ZERO;
                }
                if !self.lock_zoom {
                    self.manual_zoom = None;
                }
                if self.fit_resizes_window() {
                    self.pending_fit_window = true;
                }
                self.last_msg = format!("Page {} / {}", n + 1, pages);
            }
            Err(e) => self.show_message(format!("Can't show page {}:\n\n{}", n + 1, e)),
        }
    }

    pub(crate) fn page_now(&self) -> (usize, usize) {
        self.doc
            .as_ref()
            .map(|d| (d.page, d.pages))
            .unwrap_or((0, 1))
    }

    pub(crate) fn do_view_action(&mut self, _ctx: &egui::Context, a: Action) {
        match a {
            Action::ToggleCaption => {
                self.show_caption = !self.show_caption;
            }
            Action::AutoView => {
                if self.slideshow.is_some() {
                    self.slideshow = None;
                    self.last_msg = "Automatic viewing stopped".into();
                } else if !self.files.is_empty() {
                    self.slideshow = Some(Instant::now());
                    self.thumbs_mode = false;
                    self.last_msg = format!(
                        "Automatic viewing: next picture every {} s",
                        self.s.slideshow_secs
                    );
                }
            }
            Action::LockScroll => self.lock_scroll = !self.lock_scroll,
            Action::FullscreenOptions => self.dialog = Dialog::FullscreenOpts,
            Action::NextPage => {
                let (p, _) = self.page_now();
                self.goto_page(p as i64 + 1);
            }
            Action::PrevPage => {
                let (p, _) = self.page_now();
                self.goto_page(p as i64 - 1);
            }
            Action::FirstPage => self.goto_page(0),
            Action::LastPage => self.goto_page(i64::MAX / 2),
            Action::GotoPage => {
                let (p, n) = self.page_now();
                if n > 1 {
                    self.dialog = Dialog::GotoPage { n: p as u32 + 1 };
                } else {
                    self.last_msg = "This picture has only one page".into();
                }
            }
            Action::PageThumbs => self.want_page_thumbs = true,
            Action::AutoPageThumbs => {
                self.s.auto_page_thumbs = !self.s.auto_page_thumbs;
                self.s.save();
            }
            _ => {}
        }
    }

    /// Build the page thumbnail window when it was asked for (or shown automatically).
    pub(crate) fn page_thumbs_tick(&mut self, ctx: &egui::Context) {
        if !self.want_page_thumbs {
            return;
        }
        self.want_page_thumbs = false;
        let Some(d) = self.doc.as_ref() else { return };
        let (Some(path), pages) = (d.path.clone(), d.pages) else {
            return;
        };
        if pages <= 1 {
            self.last_msg = "This picture has only one page".into();
            return;
        }
        let (tw, th) = (self.s.thumb_w.min(160), self.s.thumb_h.min(120));
        let mut items = vec![];
        each_page(&path, pages.min(200), |p, img| {
            let t = DynamicImage::ImageRgba8(img).thumbnail(tw, th).to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [t.width() as usize, t.height() as usize],
                t.as_raw(),
            );
            items.push((
                p,
                ctx.load_texture(format!("page{p}"), ci, egui::TextureOptions::LINEAR),
            ));
        });
        self.dialog = Dialog::PageThumbs {
            items,
            total: pages,
        };
    }

    /// Keeps the mouse cursor hidden in full screen when the option asks for it.
    pub(crate) fn cursor_tick(&mut self, ctx: &egui::Context) {
        let hide = self.fullscreen && self.s.fs_hide_cursor;
        if hide != self.cursor_hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!hide));
            self.cursor_hidden = hide;
        }
    }

    pub(crate) fn view_dialog(&mut self, ctx: &egui::Context, dlg: Dialog) {
        use crate::dialog_kit::{self as kit, DialogWindow, Footer, FooterAction};
        match dlg {
            Dialog::FullscreenOpts => {
                let shown = DialogWindow::modal("Full screen options")
                    .width(380.0)
                    .show(ctx, |ui| {
                        ui.checkbox(
                            &mut self.s.fs_fit_small,
                            i18n::tr("Enlarge small pictures to the screen size"),
                        );
                        ui.checkbox(
                            &mut self.s.fs_hide_cursor,
                            i18n::tr("Hide the mouse cursor"),
                        );
                        ui.checkbox(
                            &mut self.s.fs_show_name,
                            i18n::tr("Show the file name on the picture"),
                        );
                        kit::form(ui, "fsopts", |f| {
                            f.row("Background", |ui| {
                                crate::colorpick::color_button(ui, &mut self.s.fs_back);
                            });
                        });
                        kit::footer(ui, Footer::new().primary("Done"))
                    });
                if matches!(
                    shown.inner,
                    Some(FooterAction::Primary | FooterAction::Secondary)
                ) || shown.closed
                {
                    self.s.save();
                } else {
                    self.dialog = Dialog::FullscreenOpts;
                }
            }
            Dialog::GotoPage { mut n } => {
                let total = self.page_now().1 as u32;
                let mut result = 0;
                let shown = DialogWindow::modal("Go to page")
                    .width(320.0)
                    .show(ctx, |ui| {
                        kit::form(ui, "gotopage", |f| {
                            f.number("Page", &mut n, 1..=total.max(1), &format!("/ {total}"));
                        });
                        match kit::footer(ui, Footer::new().primary("Go").secondary("Cancel")) {
                            FooterAction::Primary => 1,
                            FooterAction::Secondary => 2,
                            _ => 0,
                        }
                    });
                result = shown.inner.unwrap_or(result);
                if shown.closed {
                    result = 2;
                }
                match result {
                    1 => self.goto_page(n as i64 - 1),
                    2 => {}
                    _ => self.dialog = Dialog::GotoPage { n },
                }
            }
            Dialog::PageThumbs { items, total } => {
                let current = self.doc.as_ref().map(|d| d.page);
                let mut pick = None;
                let title = format!("{} ({total})", i18n::tr("Page thumbnails"));
                let body_h = kit::body_height(ctx, 120.0);
                let shown = DialogWindow::workspace(&title)
                    .width(ctx.content_rect().width().min(640.0) - 30.0)
                    .show(ctx, |ui| {
                        kit::scroll_body(ui, body_h, |ui| {
                            let cols = ((ui.available_width() / 150.0) as usize).max(1);
                            egui::Grid::new("pagegrid")
                                .spacing([10.0, 12.0])
                                .show(ui, |ui| {
                                    for (n, (p, t)) in items.iter().enumerate() {
                                        ui.vertical_centered(|ui| {
                                            let selected = current == Some(*p);
                                            let r = ui.add(
                                                egui::Button::image(
                                                    egui::Image::new(t)
                                                        .fit_to_exact_size(t.resolution_vec2()),
                                                )
                                                .fill(kit::recess()),
                                            );
                                            if selected {
                                                ui.painter().rect_stroke(
                                                    r.rect.expand(2.0),
                                                    4.0,
                                                    egui::Stroke::new(
                                                        2.0,
                                                        crate::theme::pal().sel_border,
                                                    ),
                                                    egui::StrokeKind::Outside,
                                                );
                                            }
                                            if r.clicked() {
                                                pick = Some(*p);
                                            }
                                            let text = egui::RichText::new(format!("{}", p + 1));
                                            ui.label(if selected {
                                                text.strong().color(crate::theme::pal().sel_border)
                                            } else {
                                                text.color(kit::muted())
                                            });
                                        });
                                        if (n + 1) % cols == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                        });
                    });
                match pick {
                    Some(p) => self.goto_page(p as i64),
                    None if !shown.closed => self.dialog = Dialog::PageThumbs { items, total },
                    None => {}
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "viewmenu_tests.rs"]
mod viewmenu_tests;
