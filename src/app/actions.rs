//! Menu / keyboard commands.

use super::*;

#[path = "clipboard.rs"]
mod clipboard;
#[path = "file_dialogs.rs"]
mod file_dialogs;
#[path = "shortcuts.rs"]
mod shortcuts;
#[cfg(test)]
pub(crate) use shortcuts::key_table;

impl App {
    pub(crate) fn do_action(&mut self, ctx: &egui::Context, a: Action) {
        match a {
            Action::Open => self.open_file_dialog(ctx),
            Action::Reopen => {
                if let Some(p) = self.doc.as_ref().and_then(|d| d.path.clone()) {
                    self.open_path(&p);
                }
            }
            Action::Thumbnails => self.toggle_thumbnails(),
            Action::Batch => {
                let dir = self.start_dir().unwrap_or_else(|| PathBuf::from("."));
                match self.batch.as_mut() {
                    Some(b) => b.open = true,
                    None => {
                        self.batch = Some(batch::Batch::new(dir));
                    }
                }
            }
            Action::Search => {
                let dir = self.start_dir().unwrap_or_else(|| PathBuf::from("."));
                match self.search.as_mut() {
                    Some(sr) => sr.open = true,
                    None => {
                        self.search = Some(search::Search::new(dir));
                    }
                }
            }
            Action::Compare => {
                let cur = self.doc.as_ref().and_then(|d| d.path.clone());
                let next = if self.files.len() > 1 {
                    Some(self.files[wrap_index(self.index, 1, self.files.len())].clone())
                } else {
                    None
                };
                let mut c = compare::Compare::new();
                c.preload(ctx, cur.as_deref(), next.as_deref());
                self.compare = Some(c);
            }
            Action::Save => self.save_current_file(ctx),
            Action::SaveAs => self.save_as_dialog(ctx),
            Action::Rename => {
                if let Some(p) = self.doc.as_ref().and_then(|d| d.path.clone()) {
                    let name = p
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    self.dialog = Dialog::Rename { text: name };
                }
            }
            Action::MoveFile | Action::CopyFile => {
                if self.doc.as_ref().and_then(|d| d.path.clone()).is_none() {
                    return;
                }
                let id = if a == Action::MoveFile {
                    "move"
                } else {
                    "copy"
                };
                self.start_picker(ctx, id, filedlg::Spec::new(filedlg::Kind::Folder));
            }
            Action::Delete => {
                if self.doc.as_ref().and_then(|d| d.path.as_ref()).is_some() {
                    self.dialog = Dialog::ConfirmDelete;
                }
            }
            Action::Exit => {
                if self.fullscreen {
                    self.fullscreen = false;
                    self.slideshow = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                } else {
                    self.request_exit(ctx);
                }
            }
            Action::Undo => self.undo(),
            Action::Redo => self.redo(),
            Action::Copy | Action::Cut => self.copy_cut(a == Action::Cut),
            Action::Paste => self.paste_clipboard(),
            Action::CropSel => self.crop_selection(),
            Action::SelectAll => {
                if let Some((w, h)) = self.image_size() {
                    self.sel = Some((egui::pos2(0.0, 0.0), egui::pos2(w as f32, h as f32)));
                }
            }
            Action::ClearDisplay => {
                if self.ask_save(Pending::Command(Action::ClearDisplay)) {
                    return;
                }
                self.replace_document(None);
                self.tex = None;
                self.sel = None;
            }
            Action::Info => {
                if let Some(d) = &self.doc {
                    let colors = ops::count_unique_colors(&d.img);
                    self.dialog = Dialog::Info { colors };
                }
            }
            Action::RotL => {
                self.modify(ops::rotate_left);
                self.pan = egui::Vec2::ZERO;
            }
            Action::RotR => {
                self.modify(ops::rotate_right);
                self.pan = egui::Vec2::ZERO;
            }
            Action::FlipV => self.modify(ops::flip_v),
            Action::FlipH => self.modify(ops::flip_h),
            Action::Resize => {
                if let Some((w, h)) = self.image_size() {
                    self.dialog = Dialog::Resize(dialogs::ResizeOptions::new(w as u32, h as u32));
                }
            }
            Action::CanvasSize => {
                if let Some((w, h)) = self.image_size() {
                    self.dialog = Dialog::Canvas {
                        w: w as u32,
                        h: h as u32,
                        anchor: 4,
                        color: self.s.back_color,
                    };
                }
            }
            Action::IncreaseDepth => {
                if let Some(d) = &self.doc {
                    let target = [4u32, 8, 24, 32]
                        .into_iter()
                        .find(|&b| b > d.bpp)
                        .unwrap_or(32);
                    self.dialog = Dialog::Increase { target };
                }
            }
            Action::DecreaseDepth => {
                if let Some(d) = &self.doc {
                    // original: default option 1 (65536 colours) for 24/32 BPP, 256 colours below
                    let mode = if d.bpp < 24 { 2 } else { 1 };
                    self.dialog = Dialog::Decrease {
                        mode,
                        custom: DEFAULT_CUSTOM_COLORS,
                        dither: DEFAULT_DITHER,
                        gray: false,
                    };
                }
            }
            Action::Gray => self.modify_fx(ops::grayscale),
            Action::Negative => self.modify_fx(ops::negative),
            Action::ColorCorr => {
                if let Some(d) = &self.doc {
                    self.dialog = Dialog::Color {
                        base: d.img.clone(),
                        cp: ops::ColorParams::default(),
                    };
                }
            }
            Action::AutoAdjust => self.modify_fx(ops::auto_adjust),
            Action::Sharpen => self.modify_fx(|i| ops::sharpen(i, SHARPEN_STRENGTH)),
            Action::Sepia => self.modify_fx(ops::sepia),
            Action::SwapColors(m) => self.modify_fx(|i| ops::swap_colors(i, m)),
            Action::Properties => self.dialog = Dialog::Properties,
            Action::Next => self.step(1),
            Action::Prev => self.step(-1),
            Action::First => self.goto_index(0),
            Action::Last => {
                let n = self.files.len();
                if n > 0 {
                    self.goto_index(n - 1)
                }
            }
            Action::Random => {
                let n = self.files.len() as u64;
                if n > 0 {
                    let v = self.next_version();
                    self.goto_index((v % n) as usize);
                }
            }
            Action::Refresh => {
                self.resort();
                if let Some(p) = self.doc.as_ref().and_then(|d| d.path.clone()) {
                    if p.exists() {
                        self.open_path(&p);
                    }
                }
            }
            Action::ZoomIn | Action::ZoomOut => {
                let rect = self.view_rect;
                self.step_zoom(if a == Action::ZoomIn { 1 } else { -1 }, rect, None);
            }
            Action::OriginalSize => {
                let rect = self.view_rect;
                let cur = self.effective_zoom(rect.size());
                self.set_zoom(100.0, None, rect, cur);
            }
            Action::LockZoom => self.lock_zoom = !self.lock_zoom,
            Action::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                if !self.fullscreen {
                    self.slideshow = None;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            Action::Slideshow => self.toggle_slideshow(ctx),
            Action::ToggleStatus => self.show_status = !self.show_status,
            Action::ToggleToolbar => self.show_toolbar = !self.show_toolbar,
            Action::ToggleMenu => self.show_menu = !self.show_menu,
            Action::About => self.dialog = Dialog::About,
            Action::Help => self.dialog = Dialog::Help,
            Action::Shortcuts => self.dialog = Dialog::Shortcuts,
            Action::ToggleCaption
            | Action::AutoView
            | Action::LockScroll
            | Action::FullscreenOptions
            | Action::NextPage
            | Action::PrevPage
            | Action::FirstPage
            | Action::LastPage
            | Action::GotoPage
            | Action::PageThumbs
            | Action::AutoPageThumbs => self.do_view_action(ctx, a),
            Action::NewImage
            | Action::Panorama
            | Action::FineRotate
            | Action::ShapeDlg
            | Action::ShapeHexStar
            | Action::Frame
            | Action::Blur
            | Action::EffectsBrowser
            | Action::StainedGlass
            | Action::SkewShear
            | Action::TiltShift
            | Action::SpeechBubble
            | Action::Effect(_)
            | Action::ShowChannel(..)
            | Action::NegChannel(..)
            | Action::AlphaDlg
            | Action::Histogram
            | Action::ReplaceColor
            | Action::Tiles
            | Action::RedEye => self.do_img_action(ctx, a),
            Action::Associations => {
                let checked = assoc::EXTS
                    .iter()
                    .map(|e| assoc::is_associated(e.0))
                    .collect();
                self.dialog = Dialog::Associations {
                    checked,
                    msg: String::new(),
                };
            }
            Action::Paint
            | Action::CustomSel
            | Action::MaxRatio(..)
            | Action::MaxRatioCurrent
            | Action::RestoreSel
            | Action::MaxCenterSel
            | Action::InsertText
            | Action::InsertOverlay
            | Action::CutOutside
            | Action::StripRemoveH
            | Action::StripRemoveV
            | Action::StripInsertH
            | Action::StripInsertV
            | Action::AutoCrop
            | Action::AutoCropShow
            | Action::CropVisible
            | Action::CaptureVisible
            | Action::PasteSpecial(..)
            | Action::PasteCounter
            | Action::ClearClipboard => self.do_edit_action(ctx, a),
            Action::Fit(m) => {
                self.s.fit = m;
                self.manual_zoom = None;
                self.pan = egui::Vec2::ZERO;
                if m == FitMode::WindowToImage {
                    self.pending_fit_window = true;
                }
                self.s.save();
            }
        }
    }

    fn toggle_thumbnails(&mut self) {
        self.thumbs_mode = !self.thumbs_mode;
        if !self.thumbs_mode {
            return;
        }
        if let Some(dir) = self.files.is_empty().then(|| self.start_dir()).flatten() {
            self.files = list_images(&dir, self.s.sort, self.s.sort_desc);
            self.index = 0;
        }
        self.thumb_sel = self.index;
    }

    fn toggle_slideshow(&mut self, ctx: &egui::Context) {
        if self.slideshow.take().is_some() || self.files.is_empty() {
            return;
        }
        self.slideshow = Some(Instant::now());
        if !self.fullscreen {
            self.fullscreen = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
        self.thumbs_mode = false;
    }
}

impl App {
    /// A result list from the Search window becomes the list we browse.
    pub(crate) fn apply_search_cmd(&mut self, ctx: &egui::Context, cmd: search::SearchCmd) {
        let fullscreen = matches!(cmd, search::SearchCmd::Fullscreen(..));
        match cmd {
            search::SearchCmd::Viewer(list, i) | search::SearchCmd::Fullscreen(list, i) => {
                if let Some(p) = list.get(i).cloned() {
                    self.thumbs_mode = false;
                    self.open_from_list(&p, list, fullscreen);
                }
            }
            search::SearchCmd::Thumbnails(list) => {
                self.files = list;
                self.custom_list = true;
                self.index = 0;
                self.thumb_sel = 0;
                self.thumbs_mode = true;
            }
        }
        let _ = ctx;
    }
}
