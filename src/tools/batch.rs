//! Batch conversion / rename window (File > Batch Conversion/Rename..., key B).

use super::*;
use crate::dialog_kit as kit;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[path = "batch_controls.rs"]
mod batch_controls;
#[path = "batch_destinations.rs"]
mod batch_destinations;
#[path = "batch_job.rs"]
mod batch_job;
#[path = "batch_queue.rs"]
mod batch_queue;
pub(crate) use batch_destinations::expand_name;
use batch_destinations::{dest_for, plan_destinations};
use batch_job::run_job;

pub const FORMATS: &[(&str, &str)] = &[
    ("JPG - JPG/JPEG Format", "jpg"),
    ("PNG - Portable Network Graphics", "png"),
    ("BMP - Windows Bitmap", "bmp"),
    ("GIF - Graphics Interchange Format", "gif"),
    ("TIF - Tagged Image File Format", "tif"),
    ("WEBP - WebP Format", "webp"),
    ("ICO - Windows Icon", "ico"),
    ("TGA - Truevision Targa", "tga"),
    ("QOI - Quite OK Image", "qoi"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Work {
    Convert,
    Rename,
    ConvertRename,
}

#[derive(Clone, Copy, PartialEq)]
pub enum RenMode {
    Copy,
    Move,
    InPlace,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Conflict {
    Error,
    Duplicate,
    Overwrite,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ResizeMode {
    None,
    Percent,
    Size,
    LongSide,
    ShortSide,
}

#[derive(Clone)]
pub struct Adv {
    pub resize: ResizeMode,
    pub percent: f32,
    pub w: u32,
    pub h: u32,
    pub keep: bool,
    pub side: u32,
    pub no_enlarge: bool,
    pub no_shrink: bool,
    pub rot: u8, // 0 none, 1 left, 2 right
    pub flip_h: bool,
    pub flip_v: bool,
    pub gray: bool,
    pub negative: bool,
    pub auto_adjust: bool,
    pub sharpen: bool,
    pub color: ops::ColorParams,
}

impl Default for Adv {
    fn default() -> Self {
        Self {
            resize: ResizeMode::None,
            percent: 50.0,
            w: 1024,
            h: 768,
            keep: true,
            side: 1024,
            no_enlarge: false,
            no_shrink: false,
            rot: 0,
            flip_h: false,
            flip_v: false,
            gray: false,
            negative: false,
            auto_adjust: false,
            sharpen: false,
            color: ops::ColorParams::default(),
        }
    }
}

/// Everything a running batch needs (copied out of the dialog).
#[derive(Clone)]
struct Opts {
    work: Work,
    ext: String,
    quality: u8,
    adv: Option<Adv>,
    pattern: String,
    start: u32,
    incr: u32,
    ren_mode: RenMode,
    conflict: Conflict,
    search: Vec<(String, String)>,
    outdir: PathBuf,
    files: Vec<PathBuf>,
    threads: usize,
}

#[derive(Default)]
struct JobState {
    done: usize,
    total: usize,
    errors: usize,
    log: Vec<String>,
    finished: bool,
}

pub struct Batch {
    pub open: bool,
    work: Work,
    format: usize,
    use_adv: bool,
    adv: Adv,
    pattern: String,
    start: u32,
    incr: u32,
    ren_mode: RenMode,
    conflict: Conflict,
    search: [(String, String); 3],
    output: String,
    subfolders: bool,
    show_preview: bool,
    multithread: bool,
    threads: usize,
    files: Vec<PathBuf>,
    in_sel: HashSet<usize>,
    browse: PathBuf,
    entries: Vec<(PathBuf, bool)>,
    br_sel: HashSet<usize>,
    show_adv: bool,
    show_fmt_opts: bool,
    show_ren_opts: bool,
    job: Option<Arc<Mutex<JobState>>>,
    report: Option<(String, Vec<String>)>,
    thumbs: Option<thumbs::ThumbCache>,
}

impl Batch {
    pub fn new(start_dir: PathBuf) -> Self {
        let mut b = Batch {
            open: true,
            work: Work::Convert, // Batch/Work default 0
            format: 0,           // Batch/SaveExtension default jpg
            use_adv: false,      // Batch/UseAdvanced default 0
            adv: Adv::default(),
            pattern: "image###".into(), // Batch/RenamePattern default
            start: 1,                   // Batch/RenameIndex default 1
            incr: 1,                    // Batch/RenameIncrement default 1
            ren_mode: RenMode::Copy,    // Batch/RenamingCopy default 1 (copy originals)
            conflict: Conflict::Error,  // Batch/RenameOverwrite default 0
            search: Default::default(),
            output: std::env::temp_dir().display().to_string(), // original: C:\TEMP
            subfolders: false,                                  // Batch/AddSubfolders default 0
            show_preview: true,                                 // Batch/Preview default 1
            multithread: false,                                 // Batch/Threads default 0
            threads: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(2)
                .max(2),
            files: vec![],
            in_sel: HashSet::new(),
            browse: start_dir,
            entries: vec![],
            br_sel: HashSet::new(),
            show_adv: false,
            show_fmt_opts: false,
            show_ren_opts: false,
            job: None,
            report: None,
            thumbs: None,
        };
        b.refresh_entries();
        b
    }

    #[cfg(test)]
    pub(crate) fn set_scene_thread_count(&mut self) {
        // The batch dialog displays this value even when multithreading is off.
        self.threads = 2;
    }

    fn refresh_entries(&mut self) {
        let mut dirs = vec![];
        let mut files = vec![];
        if let Ok(rd) = std::fs::read_dir(&self.browse) {
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if p.is_dir() {
                    dirs.push(p);
                } else if is_image(&p) {
                    files.push(p);
                }
            }
        }
        let key = |p: &PathBuf| {
            p.file_name()
                .map(|s| s.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };
        dirs.sort_by_key(key);
        files.sort_by(|a, b| natural_cmp(&key(a), &key(b)));
        self.entries = dirs
            .into_iter()
            .map(|p| (p, true))
            .chain(files.into_iter().map(|p| (p, false)))
            .collect();
        self.br_sel.clear();
    }

    fn add_files(&mut self, list: Vec<PathBuf>) {
        for p in list {
            if !self.files.contains(&p) {
                self.files.push(p);
            }
        }
    }

    fn collect_dir(dir: &Path, recurse: bool, out: &mut Vec<PathBuf>) {
        let mut visited = std::collections::HashSet::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            out.append(&mut list_images(&d, SortMode::NaturalName, false));
            if recurse {
                // (reversed, so that the first sub-folder comes first; every folder only once, also behind links)
                stack.extend(fileops::new_subdirs(&d, &mut visited).into_iter().rev());
            }
        }
    }

    fn options(&self, quality: u8) -> Opts {
        self.options_for(quality, usize::MAX)
    }

    /// The options of a job over the first `limit` files only (a cheap way to look at the first names).
    fn options_for(&self, quality: u8, limit: usize) -> Opts {
        Opts {
            work: self.work,
            ext: FORMATS[self.format].1.to_string(),
            quality,
            adv: if self.use_adv {
                Some(self.adv.clone())
            } else {
                None
            },
            pattern: self.pattern.clone(),
            start: self.start,
            incr: self.incr,
            ren_mode: self.ren_mode,
            conflict: self.conflict,
            search: self.search.iter().cloned().collect(),
            outdir: PathBuf::from(&self.output),
            files: self.files.iter().take(limit).cloned().collect(),
            threads: if self.multithread && self.conflict != Conflict::Duplicate {
                self.threads
            } else {
                1
            },
        }
    }

    /// Draw the whole window content. Returns true when the window should close.
    /// The settings of the left side: kind of work, output format, name pattern, output folder, options.
    pub fn ui(&mut self, ui: &mut egui::Ui, quality: &mut u8) -> bool {
        let ctx = ui.ctx().clone();
        let mut close = false;
        if self.thumbs.is_none() {
            self.thumbs = Some(thumbs::ThumbCache::new(ctx.clone()));
        }
        let running = self
            .job
            .as_ref()
            .map(|j| !j.lock().unwrap().finished)
            .unwrap_or(false);
        if running {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }

        kit::apply_dialog_style(ui);
        egui::Panel::bottom("batch_footer")
            .resizable(false)
            .show_separator_line(true)
            .frame(kit::bar_frame(ui))
            .show(ui, |ui| {
                self.action_bar(ui, running, *quality, &mut close);
            });
        egui::Panel::left("batch_left")
            .resizable(false)
            .exact_size(330.0)
            .show(ui, |ui| {
                let view_h = ui.available_height();
                ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 5.0;
                        self.settings_panel(ui, running);
                        // the preview takes the room that is left (at least a small one: then the column scrolls)
                        let left = view_h - ui.min_rect().height() - 52.0;
                        self.preview_box(ui, left.clamp(70.0, 150.0));
                        ui.add_space(6.0);
                    });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_enabled_ui(!running, |ui| self.right_side(ui));
        });

        self.popups(&ctx, quality);
        close
    }

    fn test_rename(&mut self, quality: u8) {
        let o = self.options(quality);
        let mut lines = vec![];
        for (i, src) in o.files.iter().enumerate() {
            let dest = dest_for(&o, i, src);
            let note = if dest.exists() {
                "   [already exists]"
            } else {
                ""
            };
            lines.push(format!(
                "{}  \u{2192}  {}{}",
                src.display(),
                dest.display(),
                note
            ));
        }
        self.report = Some(("Test rename (nothing was changed)".into(), lines));
    }

    fn start_batch(&mut self, quality: u8) {
        let o = self.options(quality);
        if o.work != Work::Rename || o.ren_mode != RenMode::InPlace {
            if let Err(e) = std::fs::create_dir_all(&o.outdir) {
                self.report = Some((
                    "Batch error".into(),
                    vec![format!("Cannot create output folder: {e}")],
                ));
                return;
            }
        }
        let state = Arc::new(Mutex::new(JobState {
            total: o.files.len(),
            ..Default::default()
        }));
        self.job = Some(state.clone());
        std::thread::spawn(move || run_job(o, state));
    }
}

#[cfg(test)]
#[path = "batch_tests.rs"]
mod batch_tests;
