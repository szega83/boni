#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path = "app/actions.rs"]
mod actions;
#[path = "app/document.rs"]
mod document;
#[path = "platform/fileops.rs"]
mod fileops;
#[path = "image/image_io.rs"]
mod image_io;
#[path = "image/ops.rs"]
mod ops;
#[cfg(test)]
#[path = "automation/scene_tests.rs"]
mod scene_tests;
#[path = "automation/script.rs"]
mod script;
#[path = "app/settings.rs"]
mod settings;
#[path = "image/svg.rs"]
mod svg;
#[path = "viewer/thumbs.rs"]
mod thumbs;
pub(crate) use document::{Doc, DocToken};
#[path = "platform/assoc.rs"]
mod assoc;
#[path = "tools/batch.rs"]
mod batch;
#[path = "viewer/canvas.rs"]
mod canvas;
#[path = "widgets/colorpick.rs"]
mod colorpick;
#[path = "tools/compare.rs"]
mod compare;
#[path = "image/contrast_lut.rs"]
mod contrast_lut;
#[path = "widgets/dialog_kit.rs"]
mod dialog_kit;
#[path = "app/dialogs.rs"]
mod dialogs;
#[path = "editing/edit.rs"]
mod edit;
#[path = "editing/edit_dialogs.rs"]
mod edit_dialogs;
#[path = "editing/edit_menu.rs"]
mod edit_menu;
#[path = "effects/mod.rs"]
mod effects;
#[path = "effects/effects_dlg.rs"]
mod effects_dlg;
#[path = "platform/filedlg.rs"]
mod filedlg;
#[path = "viewer/gif_animation.rs"]
mod gif_animation;
#[path = "app/help.rs"]
mod help;
#[path = "i18n/i18n.rs"]
mod i18n;
#[path = "i18n/i18n_more.rs"]
mod i18n_more;
#[path = "widgets/icons.rs"]
mod icons;
#[path = "editing/imgmenu.rs"]
mod imgmenu;
#[path = "widgets/logo_raster.rs"]
mod logo_raster;
#[cfg(test)]
#[path = "widgets/logo_tests.rs"]
mod logo_tests;
#[path = "app/menus.rs"]
mod menus;
#[path = "editing/overlays.rs"]
mod overlays;
#[path = "editing/paint.rs"]
mod paint;
#[path = "automation/script_host.rs"]
mod script_host;
#[path = "tools/search.rs"]
mod search;
#[path = "editing/sel.rs"]
mod sel;
#[path = "editing/textdraw.rs"]
mod textdraw;
#[path = "widgets/theme.rs"]
mod theme;
#[path = "app/ui.rs"]
mod ui;
#[path = "viewer/viewmenu.rs"]
mod viewmenu;
#[path = "widgets/winctl.rs"]
mod winctl;
#[path = "platform/winframe.rs"]
mod winframe;

#[path = "app/file_list.rs"]
mod file_list;
#[path = "viewer/geometry.rs"]
mod geometry;
#[path = "app/launch.rs"]
mod launch;

use file_list::{list_images, natural_cmp, wrap_index};
use geometry::zoom_step;
use geometry::{fitted_window_size, keep_on_screen};

use eframe::egui;
use image::{DynamicImage, RgbaImage};
use image_io::*;
use settings::{FitMode, Settings, SortMode};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Narrowest window until the toolbar has been measured; the real minimum is the toolbar's width so that
/// all icons stay visible (the original does the same).
const MIN_WINDOW_W: f32 = 700.0;
/// Thickness of the scroll bars shown when the picture is larger than the window.
const SCROLLBAR: f32 = 12.0;
/// Room that must stay free around the window on the screen (title bar, taskbar).
const SCREEN_MARGIN: egui::Vec2 = egui::vec2(16.0, 70.0);
/// The Effects browser bar: its width, the room its frame takes besides, and the height it needs at least.
const FX_W: f32 = 232.0;
/// Width of the Paint bar: two tool buttons (2 x 38 + 3) and the frame's margin on both sides.
const PAINT_W: f32 = 96.0;
/// Room the Paint bar needs below its content (the panel's own vertical margin) when the window height is chosen.
const PAINT_PAD: f32 = 6.0;
const FX_MARGIN: f32 = 18.0;
const FX_MIN_H: f32 = 400.0;

/// Default zoom steps, in percent.
const ZOOM_TABLE: &[f64] = &[
    1.0, 2.0, 3.0, 10.0, 14.0, 16.0, 19.0, 21.0, 25.0, 28.0, 33.0, 38.0, 43.0, 50.0, 57.0, 66.0,
    76.0, 87.0, 100.0, 115.0, 132.0, 150.0, 174.0, 200.0, 230.0, 260.0, 300.0, 350.0, 400.0, 450.0,
    500.0, 600.0, 700.0, 800.0, 900.0, 1000.0, 1200.0, 1400.0, 1600.0, 2000.0, 3000.0,
];

/// Colour the area is filled with by Edit > Cut (the original's "Background colour for cutting" setting; its default was not found, so white is **estimated**).
const CUT_FILL: [u8; 4] = [255, 255, 255, 255];

/// Status text of the empty window.
const EMPTY_STATUS: &str = "No file loaded (use File->Open menu)";
/// Decrease-colour-depth dialog defaults: custom colours 200, Floyd-Steinberg on.
const DEFAULT_CUSTOM_COLORS: u32 = 200;
const DEFAULT_DITHER: bool = true;

/// Strength used by the Image > Sharpen command.
const SHARPEN_STRENGTH: i32 = 20;

// ---------------------------------------------------------------- document

/// What waits for the answer of the "Save the changes?" question.
#[derive(Clone, Debug, PartialEq)]
enum Pending {
    Open(PathBuf),
    /// Open a file from a list of pictures (a Search result; the flag: then show it full screen): the list is taken over only if the file could be opened.
    OpenFromList(PathBuf, Vec<PathBuf>, bool),
    /// A new picture (File > New, Panorama) that replaces the shown one.
    NewDoc(Box<(RgbaImage, u32, String)>),
    /// A command that replaces or clears the shown picture (Paste as new picture, Clear display).
    Command(Action),
    Step(i64),
    Page(i64),
    Exit,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Open,
    Reopen,
    Thumbnails,
    Batch,
    Associations,
    NewImage,
    Panorama,
    FineRotate,
    ShapeDlg,
    ShapeHexStar,
    Frame,
    ShowChannel(u8),
    NegChannel(u8),
    AlphaDlg,
    Histogram,
    ReplaceColor,
    Tiles,
    RedEye,
    Paint,
    CustomSel,
    MaxRatio(u32, u32),
    MaxRatioCurrent,
    RestoreSel,
    MaxCenterSel,
    InsertText,
    InsertOverlay,
    CutOutside,
    StripRemoveH,
    StripRemoveV,
    StripInsertH,
    StripInsertV,
    AutoCrop,
    AutoCropShow,
    CropVisible,
    CaptureVisible,
    PasteSpecial(ops::Side),
    PasteCounter,
    ClearClipboard,
    Search,
    Compare,
    Save,
    SaveAs,
    Rename,
    MoveFile,
    CopyFile,
    Delete,
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    CropSel,
    SelectAll,
    ClearDisplay,
    Info,
    RotL,
    RotR,
    FlipV,
    FlipH,
    Resize,
    CanvasSize,
    IncreaseDepth,
    DecreaseDepth,
    Gray,
    Negative,
    ColorCorr,
    AutoAdjust,
    Sharpen,
    Sepia,
    SwapColors(u8),
    StainedGlass,
    SkewShear,
    TiltShift,
    SpeechBubble,
    Blur,
    EffectsBrowser,
    Effect(u8),
    Properties,
    Next,
    Prev,
    First,
    Last,
    Random,
    Refresh,
    ZoomIn,
    ZoomOut,
    OriginalSize,
    LockZoom,
    Fullscreen,
    Slideshow,
    ToggleStatus,
    ToggleToolbar,
    ToggleMenu,
    About,
    Help,
    Shortcuts,
    Fit(FitMode),
    ToggleCaption,
    AutoView,
    LockScroll,
    FullscreenOptions,
    NextPage,
    PrevPage,
    FirstPage,
    LastPage,
    GotoPage,
    PageThumbs,
    AutoPageThumbs,
}

enum Dialog {
    None,
    /// "Save the changes?" before `then` replaces the edited picture or closes the program.
    SaveChanges {
        then: Pending,
    },
    Resize(dialogs::ResizeOptions),
    Color {
        base: RgbaImage,
        cp: ops::ColorParams,
    },
    Text {
        base: RgbaImage,
        p: edit::TextParams,
    },
    Overlay {
        base: RgbaImage,
        p: edit::OverlayParams,
    },
    CustomSel {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
    },
    PasteCounter {
        n: u32,
    },
    Img(Box<imgmenu::ImgDlg>),
    FullscreenOpts,
    GotoPage {
        n: u32,
    },
    PageThumbs {
        items: Vec<(usize, egui::TextureHandle)>,
        total: usize,
    },
    Associations {
        checked: Vec<bool>,
        msg: String,
    },
    Canvas {
        w: u32,
        h: u32,
        anchor: usize,
        color: [u8; 3],
    },
    Increase {
        target: u32,
    },
    Decrease {
        mode: usize,
        custom: u32,
        dither: bool,
        gray: bool,
    },
    Info {
        colors: usize,
    },
    About,
    Help,
    Shortcuts,
    Properties,
    JpgSave {
        path: PathBuf,
        quality: u8,
        doc: Option<DocToken>,
    },
    Rename {
        text: String,
    },
    ConfirmDelete,
    Message(String),
}

struct App {
    s: Settings,
    doc: Option<Doc>,
    files: Vec<PathBuf>,
    index: usize,
    // view
    manual_zoom: Option<f64>,
    zoom_shown: f64,
    ppp: f32,
    desktop: egui::Vec2,
    view_rect: egui::Rect,
    /// What surrounds the picture area (title bar, menu, toolbar, status bar, side bars), measured in the same frame as
    /// `view_rect`. (The window size of the frame must not be mixed with the picture area of another frame: after a
    /// resize that made the zoom jump for a moment.)
    view_chrome: egui::Vec2,
    /// The worker that makes the live preview of an effect (its answer: generation, picture), the settings that wait for
    /// it, and the generation that is still wanted (see `imgmenu.rs`, `request_preview`).
    render_job: Option<std::sync::mpsc::Receiver<(u64, Option<RgbaImage>)>>,
    render_next: Option<Box<crate::imgmenu::ImgDlg>>,
    render_gen: u64,
    /// OK was pressed while the preview was still being made.
    render_ok_pending: bool,
    /// Make every preview in the frame that asks for it (tests and `--script` runs: the result must not depend on timing).
    sync_render: bool,
    pan: egui::Vec2,
    sel: Option<(egui::Pos2, egui::Pos2)>,
    drag_start: Option<egui::Pos2>,
    lock_zoom: bool,
    tex: Option<egui::TextureHandle>,
    tex_key: (u64, u32, u32),
    fullscreen: bool,
    show_status: bool,
    show_toolbar: bool,
    show_menu: bool,
    slideshow: Option<Instant>,
    dialog: Dialog,
    last_msg: String,
    // thumbnails
    thumbs_mode: bool,
    thumb_sel: usize,
    thumb_cache: thumbs::ThumbCache,
    // misc
    rng: u64,
    pending_fit_window: bool,
    last_title: String,
    // screenshot
    screenshot: Option<PathBuf>,
    frames: u32,
    shot_requested: bool,
    /// Developer option `--script`: the commands that drive the window (see `script.rs`).
    script: Option<script::Runner>,
    clipboard: Option<arboard::Clipboard>,
    batch: Option<batch::Batch>,
    search: Option<search::Search>,
    compare: Option<compare::Compare>,
    custom_list: bool,
    sel_shape: sel::SelShape,
    sel_poly: Vec<egui::Pos2>,
    grid: sel::Grid,
    fixed_grid: bool,
    invert_sel: bool,
    last_sel: Option<(egui::Pos2, egui::Pos2, sel::SelShape, Vec<egui::Pos2>)>,
    paint: paint::PaintState,
    paint_pts: Vec<egui::Pos2>,
    paint_cur: Option<egui::Pos2>,
    /// Clone tool: the source point (set with a right click) and the offset of the stroke being drawn.
    clone_src: Option<egui::Pos2>,
    /// Which picture the open preview dialog (Effects bar, text, colour ...) was started on.
    dlg_doc_key: Option<(u64, usize)>,
    /// The program may close now (the unsaved changes were dealt with).
    close_ok: bool,
    /// The picture that was current when a file dialog (Save As, Move, Copy) was opened, per dialog.
    picker_doc: std::collections::HashMap<&'static str, DocToken>,
    /// The question about unsaved changes was answered: the transition that follows is not asked about again.
    skip_prompt: bool,
    /// Go to full screen as soon as the picture that was asked for (Search > Show in fullscreen) is shown.
    want_fullscreen: bool,
    clone_off: Option<(f32, f32)>,
    /// Measure tool: the last measured line.
    measure_line: Option<(egui::Pos2, egui::Pos2)>,
    favorites: Vec<Action>,
    paste_counter: u32,
    sel_drag: Option<edit::SelDrag>,
    hist: imgmenu::HistState,
    toolbar_w: f32,
    last_min: egui::Vec2,
    last_dims: Option<(u32, u32)>,
    /// A playing animated GIF (see `viewer/gif_animation.rs`).
    anim: Option<gif_animation::Animation>,
    show_caption: bool,
    lock_scroll: bool,
    cursor_hidden: bool,
    want_page_thumbs: bool,
    checker_tex: Option<egui::TextureHandle>,
    /// Height the Paint panel needs to show all its tools (measured while it is open).
    paint_h: f32,
    fx_was_open: bool,
    fx_grow: f32,
    /// Height / width of the menu, tool and status bars and side panels around the picture area (measured).
    chrome: egui::Vec2,
    /// Paint panel: was it open last frame, is the window still to be widened for it, and by how much it was widened.
    paint_was_open: bool,
    paint_grow_pending: bool,
    paint_grow: f32,
    /// Width the window was just asked to get (so that another resize in the same frame keeps it).
    paint_target_w: Option<f32>,
}

impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot: Option<PathBuf>,
        start: Option<PathBuf>,
    ) -> Self {
        if std::env::args().any(|a| a == "--script") {
            cc.egui_ctx.set_embed_viewports(true);
        }
        let s = if screenshot.is_some() || std::env::args().any(|a| a == "--script") {
            Settings::default()
        } else {
            Settings::load()
        };
        cc.egui_ctx
            .set_visuals_of(egui::Theme::Light, theme::visuals(false));
        cc.egui_ctx
            .set_visuals_of(egui::Theme::Dark, theme::visuals(true));
        cc.egui_ctx.set_theme(theme::preference(s.theme));
        Self::with_settings(cc.egui_ctx.clone(), s, screenshot, start)
    }

    fn with_settings(
        ctx: egui::Context,
        s: Settings,
        screenshot: Option<PathBuf>,
        start: Option<PathBuf>,
    ) -> Self {
        i18n::set_language(&s.language);
        let mut app = App {
            s,
            doc: None,
            files: vec![],
            index: 0,
            manual_zoom: None,
            zoom_shown: 100.0,
            ppp: 1.0,
            desktop: egui::vec2(1600.0, 900.0),
            view_rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 500.0)),
            view_chrome: egui::vec2(0.0, 134.0),
            render_job: None,
            render_next: None,
            render_gen: 0,
            render_ok_pending: false,
            sync_render: cfg!(test),
            pan: egui::Vec2::ZERO,
            sel: None,
            drag_start: None,
            lock_zoom: false,
            tex: None,
            tex_key: (0, 0, 0),
            fullscreen: false,
            show_status: true,
            show_toolbar: true,
            show_menu: true,
            slideshow: None,
            dialog: Dialog::None,
            last_msg: String::new(),
            thumbs_mode: false,
            thumb_sel: 0,
            thumb_cache: thumbs::ThumbCache::new(ctx.clone()),
            rng: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(88172645463325252)
                | 1,
            pending_fit_window: false,
            last_title: String::new(),
            screenshot,
            frames: 0,
            shot_requested: false,
            script: None,
            clipboard: arboard::Clipboard::new().ok(),
            batch: None,
            search: None,
            compare: None,
            custom_list: false,
            sel_shape: sel::SelShape::Rect,
            sel_poly: vec![],
            grid: sel::Grid::None,
            fixed_grid: false,
            invert_sel: sel::DEFAULT_INVERT_SEL,
            last_sel: None,
            paint: paint::PaintState {
                open: false,
                ..Default::default()
            },
            paint_pts: vec![],
            paint_cur: None,
            clone_src: None,
            dlg_doc_key: None,
            close_ok: false,
            picker_doc: Default::default(),
            skip_prompt: false,
            want_fullscreen: false,
            clone_off: None,
            measure_line: None,
            favorites: vec![],
            paste_counter: 1,
            sel_drag: None,
            hist: imgmenu::HistState::default(),
            toolbar_w: MIN_WINDOW_W,
            checker_tex: None,
            paint_h: 0.0,
            fx_was_open: false,
            fx_grow: 0.0,
            chrome: egui::vec2(0.0, 150.0),
            paint_was_open: false,
            paint_grow_pending: false,
            paint_grow: 0.0,
            paint_target_w: None,
            last_min: egui::Vec2::ZERO,
            last_dims: None,
            anim: None,
            show_caption: true,
            lock_scroll: false,
            cursor_hidden: false,
            want_page_thumbs: false,
        };
        if let Some(p) = start {
            app.open_path(&p);
        }
        app
    }

    // ------------------------------------------------------------ loading

    /// Opens a file and shows the reason in a dialog if that fails. True when the picture is now shown.
    fn open_path(&mut self, path: &Path) -> bool {
        if self.ask_save(Pending::Open(path.to_path_buf())) {
            return false;
        }
        match self.try_open(path) {
            Ok(()) => true,
            Err(e) => {
                self.show_message(e);
                false
            }
        }
    }

    /// Whether a picture with unsaved changes would be lost by replacing it now.
    fn needs_save_prompt(&self) -> bool {
        self.s.ask_save_changes && self.doc.as_ref().is_some_and(|d| d.modified)
    }

    /// Asks "Save the changes?" if there are any; `then` is done after the answer. True: the question is shown, the
    /// caller must not go on.
    fn ask_save(&mut self, then: Pending) -> bool {
        if self.skip_prompt || !self.needs_save_prompt() {
            return false;
        }
        if matches!(self.dialog, Dialog::SaveChanges { .. }) {
            return true;
        }
        self.slideshow = None; // automatic viewing stops at a changed picture
        self.cancel_live_preview();
        self.dialog = Dialog::SaveChanges { then };
        true
    }

    /// Ends a live preview (effect bar, text, colour, overlay dialogs) as if cancelled: the picture the preview was made
    /// from is shown again. For the moments when such a dialog is replaced by another question.
    fn cancel_live_preview(&mut self) {
        let base = match &self.dialog {
            Dialog::Img(d) => d.base().cloned(),
            Dialog::Text { base, .. }
            | Dialog::Color { base, .. }
            | Dialog::Overlay { base, .. } => Some(base.clone()),
            _ => None,
        };
        if let Some(base) = base {
            self.cancel_preview_job();
            self.finish_preview(base, false);
            self.dialog = Dialog::None;
        }
    }

    /// Does what waited for the answer (the picture is saved or its changes were given up, so nothing is asked again).
    fn resume(&mut self, ctx: &egui::Context, then: Pending) {
        // (the document keeps its "changed" mark: if the transition fails, the edited picture is still there, unsaved)
        self.skip_prompt = true;
        match then {
            Pending::Open(p) => {
                self.open_path(&p);
            }
            Pending::OpenFromList(p, list, fullscreen) => {
                self.open_from_list(&p, list, fullscreen);
            }
            Pending::NewDoc(n) => {
                let (img, bpp, name) = *n;
                self.set_new_doc(img, bpp, &name);
            }
            Pending::Command(a) => self.do_action(ctx, a),
            Pending::Step(d) => self.step(d),
            Pending::Page(n) => self.goto_page(n),
            Pending::Exit => {
                self.close_ok = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        self.skip_prompt = false;
    }

    /// Opens a picture of a list of pictures (Search results). The list replaces the folder list only if the picture could
    /// be opened (and, with unsaved changes, only after the answer).
    pub(crate) fn open_from_list(
        &mut self,
        path: &Path,
        list: Vec<PathBuf>,
        fullscreen: bool,
    ) -> bool {
        if self.ask_save(Pending::OpenFromList(
            path.to_path_buf(),
            list.clone(),
            fullscreen,
        )) {
            return false;
        }
        match self.try_open_in(path, Some(list)) {
            Ok(()) => {
                self.want_fullscreen |= fullscreen;
                true
            }
            Err(e) => {
                self.show_message(e);
                false
            }
        }
    }

    /// Closes the window, after asking about unsaved changes.
    pub(crate) fn request_exit(&mut self, ctx: &egui::Context) {
        if !self.ask_save(Pending::Exit) {
            self.close_ok = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Keep a preview tied to its picture when another action can follow in the same frame.
    fn replace_document(&mut self, doc: Option<Doc>) {
        self.sync_dialog_with_picture();
        self.doc = doc;
        self.sync_dialog_with_picture();
    }

    /// Opens a file. Nothing changes (picture, folder list, position) unless the file could be decoded.
    fn try_open(&mut self, path: &Path) -> Result<(), String> {
        self.try_open_in(path, None)
    }

    /// `try_open`, optionally with a list of pictures to browse in (taken over only when the file was opened).
    fn try_open_in(&mut self, path: &Path, list: Option<Vec<PathBuf>>) -> Result<(), String> {
        // (a bare file name has no folder to scan and would never match the entries of its folder)
        let path = &std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let (img, bpp, format) = load_image(path).map_err(|error| {
            format!(
                "Can't open file for reading: \"{}\"\n\n{}",
                path.display(),
                error
            )
        })?;
        if let Some(list) = list {
            // (a search in a relative folder gives relative paths: they must look like the opened path)
            self.files = list
                .into_iter()
                .map(|p| std::path::absolute(&p).unwrap_or(p))
                .collect();
            self.custom_list = true;
        }
        // a list made by Search keeps being used while we browse inside it
        let keep_list = self.custom_list && self.files.iter().any(|f| f == path);
        if !keep_list {
            self.custom_list = false;
        }
        let path = path.to_path_buf();
        let same_dir = self
            .doc
            .as_ref()
            .and_then(|d| d.path.as_ref())
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            == path.parent().map(|x| x.to_path_buf());
        let version = self.next_version();
        let (disk, date) = file_info(&path);
        // an animated GIF is decoded once: the frames are what is played, and their number is the number of pages
        let frames = if viewmenu::is_gif(&path) {
            gif_animation::decode_frames(&path)
        } else {
            None
        };
        let pages = frames
            .as_ref()
            .map_or_else(|| viewmenu::count_pages(&path), |f| f.len().max(1));
        self.replace_document(Some(Doc::from_file(
            img,
            path.clone(),
            bpp,
            format,
            disk,
            date,
            pages,
            version,
        )));
        let doc_id = self.doc.as_ref().map_or(0, |d| d.id);
        self.start_gif_animation(doc_id, frames);
        if !keep_list {
            self.update_folder_list(&path, same_dir);
        }
        self.index = self.files.iter().position(|f| *f == path).unwrap_or(0);
        self.sel = None;
        if !self.lock_scroll {
            self.pan = egui::Vec2::ZERO;
        }
        if !self.lock_zoom {
            self.manual_zoom = None;
        }
        if pages > 1 && self.s.auto_page_thumbs {
            self.want_page_thumbs = true;
        }
        if matches!(
            self.s.fit,
            FitMode::WindowToImage | FitMode::AllToDesktop | FitMode::BigToDesktop
        ) {
            self.pending_fit_window = true;
        }
        self.s.add_recent(&path);
        self.s.last_dir = path.parent().map(|p| p.to_path_buf());
        self.last_msg.clear();
        Ok(())
    }

    fn update_folder_list(&mut self, path: &Path, same_dir: bool) {
        if same_dir && self.files.iter().any(|file| file == path) {
            return;
        }
        self.scan_folder(path);
    }

    fn next_version(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    fn modify(&mut self, f: impl FnOnce(&RgbaImage) -> RgbaImage) {
        let levels = self.s.undo_levels;
        let v = self.next_version();
        if let Some(d) = self.doc.as_mut() {
            let new = f(&d.img);
            d.change(new, levels, v);
        }
        self.sel = None;
    }

    fn undo(&mut self) {
        let v = self.next_version();
        if let Some(d) = self.doc.as_mut() {
            d.undo(v);
        }
        self.sel = None;
    }

    fn redo(&mut self) {
        let v = self.next_version();
        if let Some(d) = self.doc.as_mut() {
            d.redo(v);
        }
        self.sel = None;
    }

    fn sel_rect_px(&self) -> Option<(u32, u32, u32, u32)> {
        let d = self.doc.as_ref()?;
        let (a, b) = self.sel?;
        let x0 = a.x.min(b.x).max(0.0).round() as u32;
        let y0 = a.y.min(b.y).max(0.0).round() as u32;
        let x1 = (a.x.max(b.x).round() as u32).min(d.img.width());
        let y1 = (a.y.max(b.y).round() as u32).min(d.img.height());
        if x1 > x0 && y1 > y0 {
            Some((x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }

    // ------------------------------------------------------------ files

    /// Whether Save may write the picture back into the file it came from: not for view-only formats (SVG, DDS, HDR)
    /// and not for pages of a multipage file, where it would turn the file into a single picture.
    fn can_save_in_place(&self) -> bool {
        self.doc
            .as_ref()
            .is_some_and(|d| d.path.as_ref().is_some_and(|p| can_save_as(p)) && d.pages <= 1)
    }

    /// The picture without a live preview: the base of an open effect dialog, else what the document holds.
    fn committed_img(&self) -> Option<&RgbaImage> {
        match &self.dialog {
            Dialog::Img(d) => d.base(),
            Dialog::Text { base, .. }
            | Dialog::Color { base, .. }
            | Dialog::Overlay { base, .. } => Some(base),
            _ => None,
        }
        .or_else(|| self.doc.as_ref().map(|d| &d.img))
    }

    fn save_to(&mut self, path: &Path, quality: u8) {
        let path = match save_target(path) {
            Ok(p) => p,
            Err(e) => {
                self.show_message(e);
                return;
            }
        };
        let path = path.as_path();
        let in_place_ok = self.can_save_in_place();
        // (while a live preview is shown, what is saved is the picture the preview was made from)
        let committed = self.committed_img().cloned();
        let Some(d) = self.doc.as_mut() else { return };
        if !in_place_ok
            && d.path
                .as_deref()
                .is_some_and(|cur| fileops::same_file(cur, path))
        {
            self.show_message("This picture cannot be saved over the file it was opened from (a view-only format or a multipage file).\nChoose another file name with Save As.");
            return;
        }
        let Some(committed) = committed else { return };
        match save_image(&committed, path, quality) {
            Ok(()) => {
                // what was saved is the single picture that is shown
                let (disk, date) = file_info(path);
                d.saved_as(path, disk, date);
                let p = path.to_path_buf();
                self.s.add_recent_saved(&p);
                self.last_msg = format!("Saved: {}", p.display());
                self.resort();
            }
            Err(e) => self.show_message(format!(
                "Can't write the file: \"{}\"\n\n{}",
                path.display(),
                e
            )),
        }
    }

    fn start_dir(&self) -> Option<PathBuf> {
        self.doc
            .as_ref()
            .and_then(|d| d.path.as_ref())
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .or_else(|| self.s.last_dir.clone())
            .or_else(|| std::env::current_dir().ok())
    }

    /// The shown file was moved away or deleted: the next picture of the list is shown (changes of a file that is gone
    /// are not asked about; Move refuses to start with unsaved changes).
    fn after_file_removed(&mut self, p: &Path) {
        self.files.retain(|f| f != p);
        if self.files.is_empty() {
            self.replace_document(None);
            self.tex = None;
        } else {
            let i = self.index.min(self.files.len() - 1);
            let before = std::mem::replace(&mut self.skip_prompt, true);
            self.goto_index(i);
            self.skip_prompt = before;
        }
    }

    /// Shows a message. A live preview is ended first: the message replaces the dialog that owns the committed picture, and
    /// the preview must not stay behind in the document (a retry would then save it).
    pub(crate) fn show_message(&mut self, text: impl Into<String>) {
        self.cancel_live_preview();
        self.dialog = Dialog::Message(text.into());
    }
}

fn fmt_bytes(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn fmt_size(n: u64) -> String {
    let kb = n as f64 / 1024.0;
    if kb >= 1024.0 {
        format!("{:.2}  MB ({} Bytes)", kb / 1024.0, fmt_bytes(n))
    } else {
        format!("{:.2}  KB ({} Bytes)", kb, fmt_bytes(n))
    }
}

fn file_info(p: &Path) -> (u64, String) {
    match std::fs::metadata(p) {
        Ok(m) => {
            let when = m
                .modified()
                .ok()
                .map(|t| {
                    chrono::DateTime::<chrono::Local>::from(t)
                        .format("%Y-%m-%d %H:%M:%S")
                        .to_string()
                })
                .unwrap_or_default();
            (m.len(), when)
        }
        Err(_) => (0, String::new()),
    }
}

fn elide(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max - 1).collect();
        format!("{t}…")
    }
}

fn main() -> eframe::Result {
    launch::run()
}

fn human_size(n: u64) -> String {
    let kb = n as f64 / 1024.0;
    if kb >= 1024.0 {
        format!("{:.2} MB", kb / 1024.0)
    } else {
        format!("{:.2} KB", kb)
    }
}

#[cfg(test)]
#[path = "app/main_tests.rs"]
mod main_tests;
