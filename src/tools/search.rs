//! File > Search files... (Ctrl+F). Texts follow the original's "Search files" dialog:
//! "Filename pattern (like: *.jpg or *.*):", "Search in (folder):", "Search subfolders",
//! "File date between: (dd-MM-yyyy)", "Find text:" with "Look in IPTC / EXIF / Comment data",
//! "Start search", "Result files:", "Remove selected", "Show in Thumbnails / Viewer / Fullscreen",
//! "Sort files", "Use selected files only for Show", "Exit".

use super::*;
use crate::dialog_kit::{self as kit, ButtonKind};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[path = "metadata_search.rs"]
mod metadata_search;
use metadata_search::file_has_text;

pub enum SearchCmd {
    Viewer(Vec<PathBuf>, usize),
    Thumbnails(Vec<PathBuf>),
    Fullscreen(Vec<PathBuf>, usize),
}

#[derive(Default)]
struct SState {
    found: Vec<PathBuf>,
    scanned: usize,
    finished: bool,
    cancel: bool,
}

#[derive(Clone)]
struct Query {
    patterns: Vec<String>,
    folder: PathBuf,
    subfolders: bool,
    date: Option<(chrono::NaiveDate, chrono::NaiveDate)>,
    text: String,
    /// Which metadata the text is looked for in (IPTC, EXIF, comment).
    fields: Fields,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Fields {
    iptc: bool,
    exif: bool,
    comment: bool,
}

impl Fields {
    fn any(self) -> bool {
        self.iptc || self.exif || self.comment
    }
}

/// Today as the search window shows it (dd-MM-yyyy). The tests that fingerprint the window get a fixed day.
fn today() -> String {
    if cfg!(test) {
        return "31-12-2030".into();
    }
    chrono::Local::now().format("%d-%m-%Y").to_string()
}

pub struct Search {
    pub open: bool,
    pattern: String,
    folder: String,
    subfolders: bool,
    date_on: bool,
    date_from: String,
    date_to: String,
    text: String,
    in_iptc: bool,
    in_exif: bool,
    in_comment: bool,
    results: Vec<PathBuf>,
    sel: HashSet<usize>,
    use_sel_only: bool,
    state: Option<Arc<Mutex<SState>>>,
    message: String,
}

impl Search {
    pub fn new(folder: PathBuf) -> Self {
        Search {
            open: true,
            pattern: "*.jpg;*.jpeg;*.png;*.gif;*.bmp;*.tif;*.tiff;*.webp".into(),
            folder: folder.display().to_string(),
            subfolders: true,
            date_on: false,
            date_from: "01-01-2000".into(),
            date_to: today(),
            text: String::new(),
            in_iptc: true,
            in_exif: true,
            in_comment: true,
            results: vec![],
            sel: HashSet::new(),
            use_sel_only: false,
            state: None,
            message: String::new(),
        }
    }

    fn start(&mut self) {
        let date = if self.date_on {
            let a = chrono::NaiveDate::parse_from_str(self.date_from.trim(), "%d-%m-%Y");
            let b = chrono::NaiveDate::parse_from_str(self.date_to.trim(), "%d-%m-%Y");
            match (a, b) {
                (Ok(a), Ok(b)) => Some((a, b)),
                _ => {
                    self.message = "The dates must look like dd-MM-yyyy".into();
                    return;
                }
            }
        } else {
            None
        };
        let fields = Fields {
            iptc: self.in_iptc,
            exif: self.in_exif,
            comment: self.in_comment,
        };
        if !self.text.trim().is_empty() && !fields.any() {
            self.message = "Choose where to look for the text: IPTC, EXIF or Comment data".into();
            return;
        }
        let q = Query {
            patterns: self
                .pattern
                .split(|c| c == ';' || c == ',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            folder: PathBuf::from(&self.folder),
            subfolders: self.subfolders,
            date,
            text: self.text.trim().to_string(),
            fields,
        };
        if !q.folder.is_dir() {
            self.message = "The search folder does not exist".into();
            return;
        }
        self.results.clear();
        self.sel.clear();
        self.message.clear();
        let st = Arc::new(Mutex::new(SState::default()));
        self.state = Some(st.clone());
        std::thread::spawn(move || {
            run_search(&q, &st);
            st.lock().unwrap().finished = true;
        });
    }

    /// Returns (close window, command for the main window).
    pub fn ui(&mut self, ui: &mut egui::Ui) -> (bool, Option<SearchCmd>) {
        let running = self.poll_results();
        if running {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        kit::apply_dialog_style(ui);
        let mut close = false;
        let mut cmd = None;
        egui::Panel::bottom("search_footer")
            .resizable(false)
            .show_separator_line(true)
            .frame(kit::bar_frame(ui))
            .show(ui, |ui| {
                ui.add_space(kit::m().footer_pad);
                self.result_actions(ui, running, &mut cmd, &mut close);
                ui.add_space(kit::m().footer_pad);
            });
        egui::CentralPanel::default().show(ui, |ui| {
            // (a small window scrolls instead of squeezing the result list away)
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.add_space(4.0);
                    self.search_fields(ui, running);
                    self.search_controls(ui, running);
                    ui.add_space(4.0);
                    kit::section(ui, "Results");
                    self.list_tools(ui, running);
                    if let Some(c) = self.result_list(ui, running) {
                        cmd = Some(c);
                    }
                });
        });
        if !running && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        (close, cmd)
    }

    fn poll_results(&mut self) -> bool {
        let Some(st) = &self.state else { return false };
        let s = st.lock().unwrap();
        self.results = s.found.clone();
        if !s.finished {
            self.message = format!(
                "Searching ... {} files looked at, {} found",
                s.scanned,
                s.found.len()
            );
        } else if self.message.starts_with("Searching") {
            self.message = crate::i18n::plural(
                s.found.len(),
                "Search finished: {} file found",
                "Search finished: {} files found",
            );
        }
        !s.finished
    }

    /// The Search / Stop button (the main action of the window) and what the search reports.
    fn search_controls(&mut self, ui: &mut egui::Ui, running: bool) {
        ui.horizontal(|ui| {
            if running {
                if kit::button(ui, "Stop", ButtonKind::Secondary, true).clicked() {
                    if let Some(st) = &self.state {
                        st.lock().unwrap().cancel = true;
                    }
                }
            } else if kit::button(ui, "Search", ButtonKind::Primary, true).clicked() {
                self.start();
            }
            if !self.message.is_empty() {
                ui.label(egui::RichText::new(crate::i18n::tr(&self.message)).color(kit::muted()));
            }
        });
    }

    fn result_list(&mut self, ui: &mut egui::Ui, running: bool) -> Option<SearchCmd> {
        let list_h = ui.available_height().max(130.0);
        let frame = egui::Frame::NONE
            .fill(kit::recess())
            .corner_radius(egui::CornerRadius::same(6))
            .stroke(egui::Stroke::new(
                1.0,
                ui.visuals().widgets.noninteractive.bg_stroke.color,
            ));
        frame
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height(list_h)
                    .show(ui, |ui| {
                        ui.set_min_height(list_h - 4.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        let mut open = None;
                        for (i, path) in self.results.iter().enumerate() {
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| path.display().to_string());
                            let folder = path
                                .parent()
                                .map(|d| d.display().to_string())
                                .unwrap_or_default();
                            let row = kit::list_row(ui, self.sel.contains(&i), &name, &folder);
                            if row.clicked() {
                                let multi = ui.input(|input| {
                                    input.modifiers.command || input.modifiers.shift
                                });
                                Self::select_result(&mut self.sel, i, multi);
                            }
                            if row.double_clicked() {
                                open = Some(i);
                            }
                        }
                        if self.results.is_empty() {
                            let text = if running {
                                "Searching ..."
                            } else if self.state.is_some() {
                                "No files found."
                            } else {
                                "Set the criteria above and press Search."
                            };
                            kit::empty_state(ui, text, list_h - 8.0);
                        }
                        open
                    })
                    .inner
            })
            .inner
            .map(|i| SearchCmd::Viewer(self.results.clone(), i))
    }

    fn select_result(selection: &mut HashSet<usize>, index: usize, multi: bool) {
        if !multi {
            selection.clear();
        }
        if !selection.insert(index) {
            selection.remove(&index);
        }
    }

    fn search_fields(&mut self, ui: &mut egui::Ui, running: bool) {
        let mut go = false;
        ui.add_enabled_ui(!running, |ui| {
            kit::section(ui, "Where and what");
            let w = (ui.available_width() - kit::tokens::LABEL_W - 12.0 - 100.0).max(160.0);
            kit::form(ui, "search", |f| {
                f.row("File name pattern", |ui| {
                    let r = kit::text_input(ui, &mut self.pattern, w, "*.jpg  or  *.*");
                    go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                f.row("Search in (folder):", |ui| {
                    let r = kit::text_input(ui, &mut self.folder, w, "");
                    go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if kit::button(ui, "Browse", ButtonKind::Secondary, true).clicked() {
                        crate::filedlg::start(
                            ui.ctx(),
                            "search_folder",
                            crate::filedlg::Spec::new(crate::filedlg::Kind::Folder)
                                .dir(self.folder.clone()),
                        );
                    }
                    if let Some(Some(d)) = crate::filedlg::poll_one("search_folder") {
                        self.folder = d.display().to_string();
                    }
                });
                f.row("", |ui| {
                    ui.checkbox(&mut self.subfolders, crate::i18n::tr("Search subfolders"));
                });
            });
            // the filters are folded away until they are wanted (open from the start when one is in use)
            let in_use = self.date_on || !self.text.trim().is_empty();
            kit::collapsible(ui, "Narrow it down (date, metadata text)", in_use, |ui| {
                kit::form(ui, "search2", |f| {
                    f.row("File date between:", |ui| {
                        ui.checkbox(&mut self.date_on, "");
                        ui.add_enabled_ui(self.date_on, |ui| {
                            kit::text_input(ui, &mut self.date_from, 100.0, "dd-MM-yyyy");
                            ui.label(crate::i18n::tr("and"));
                            kit::text_input(ui, &mut self.date_to, 100.0, "dd-MM-yyyy");
                        });
                    });
                    f.row("Find text:", |ui| {
                        let r = kit::text_input(ui, &mut self.text, 260.0, "");
                        go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    });
                    f.row_enabled(!self.text.trim().is_empty(), "", |ui| {
                        ui.checkbox(&mut self.in_iptc, crate::i18n::tr("Look in IPTC data"));
                        ui.checkbox(&mut self.in_exif, crate::i18n::tr("Look in EXIF data"));
                        ui.checkbox(
                            &mut self.in_comment,
                            crate::i18n::tr("Look in Comment data"),
                        );
                    });
                });
            });
        });
        if go && !running {
            self.start();
        }
    }

    /// The tools of the result list: count, remove, sort, and what "Show" uses.
    fn list_tools(&mut self, ui: &mut egui::Ui, running: bool) {
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(crate::i18n::plural(
                        self.results.len(),
                        "{} file found",
                        "{} files found",
                    ))
                    .color(kit::muted()),
                );
                if kit::button(
                    ui,
                    "Remove selected",
                    ButtonKind::Secondary,
                    !self.sel.is_empty(),
                )
                .clicked()
                {
                    self.remove_selected_results();
                }
                if kit::button(
                    ui,
                    "Sort files",
                    ButtonKind::Secondary,
                    !self.results.is_empty(),
                )
                .clicked()
                {
                    if let Some(st) = &self.state {
                        st.lock().unwrap().found.sort_by(|a, b| {
                            natural_cmp(
                                &a.to_string_lossy().to_lowercase(),
                                &b.to_string_lossy().to_lowercase(),
                            )
                        });
                    }
                    self.sel.clear();
                }
                ui.checkbox(
                    &mut self.use_sel_only,
                    crate::i18n::tr("Use selected files only for \"Show\""),
                );
            });
        });
    }

    /// The bottom row: where to show the results (left), Close (right).
    fn result_actions(
        &mut self,
        ui: &mut egui::Ui,
        running: bool,
        cmd: &mut Option<SearchCmd>,
        close: &mut bool,
    ) {
        ui.horizontal(|ui| {
            let list = self.show_list();
            let first = self.sel.iter().min().copied().unwrap_or(0);
            let first_in_list = if self.use_sel_only { 0 } else { first };
            let enabled = !list.is_empty() && !running;
            if kit::button(ui, "Show in Viewer", ButtonKind::Primary, enabled).clicked() {
                *cmd = Some(SearchCmd::Viewer(list.clone(), first_in_list));
            }
            if kit::button(ui, "Show in Thumbnails", ButtonKind::Secondary, enabled).clicked() {
                *cmd = Some(SearchCmd::Thumbnails(list.clone()));
            }
            if kit::button(ui, "Show in Fullscreen", ButtonKind::Secondary, enabled).clicked() {
                *cmd = Some(SearchCmd::Fullscreen(list.clone(), first_in_list));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::button(ui, "Close", ButtonKind::Secondary, true).clicked() {
                    *close = true;
                }
            });
        });
    }

    fn remove_selected_results(&mut self) {
        if let Some(st) = &self.state {
            let mut s = st.lock().unwrap();
            let mut i = 0;
            s.found.retain(|_| {
                let keep = !self.sel.contains(&i);
                i += 1;
                keep
            });
            self.results = s.found.clone();
        } else {
            self.results.clear();
        }
        self.sel.clear();
    }

    fn show_list(&self) -> Vec<PathBuf> {
        if self.use_sel_only && !self.sel.is_empty() {
            let mut idx: Vec<usize> = self.sel.iter().copied().collect();
            idx.sort();
            idx.into_iter()
                .filter_map(|i| self.results.get(i).cloned())
                .collect()
        } else {
            self.results.clone()
        }
    }
}

/// Case-insensitive wildcard match: `*` = any run of characters, `?` = one character.
pub fn wildcard_match(pattern: &str, name: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let n: Vec<char> = name.to_lowercase().chars().collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let (mut star, mut mark) = (None::<usize>, 0usize);
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn matches(q: &Query, path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if !q.patterns.iter().any(|p| wildcard_match(p, &name)) {
        return false;
    }
    if let Some((a, b)) = q.date {
        let Ok(m) = std::fs::metadata(path).and_then(|m| m.modified()) else {
            return false;
        };
        let d = chrono::DateTime::<chrono::Local>::from(m).date_naive();
        if d < a || d > b {
            return false;
        }
    }
    if !q.text.is_empty() && !file_has_text(path, &q.text, q.fields) {
        return false;
    }
    true
}

fn run_search(q: &Query, st: &Arc<Mutex<SState>>) {
    let mut stack = vec![q.folder.clone()];
    let mut visited = HashSet::new();
    while let Some(dir) = stack.pop() {
        if q.subfolders {
            // (reversed, so that the first sub-folder is searched first)
            stack.extend(
                crate::fileops::new_subdirs(&dir, &mut visited)
                    .into_iter()
                    .rev(),
            );
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            if st.lock().unwrap().cancel {
                return;
            }
            if p.is_dir() {
                continue;
            }
            let ok = matches(q, &p);
            let mut s = st.lock().unwrap();
            s.scanned += 1;
            if ok {
                s.found.push(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcards() {
        assert!(wildcard_match("*.jpg", "Photo.JPG"));
        assert!(wildcard_match("*.*", "a.b"));
        assert!(wildcard_match("img??.png", "img01.png"));
        assert!(!wildcard_match("img??.png", "img1.png"));
        assert!(wildcard_match("*cat*", "my_Cat_pic.gif"));
        assert!(!wildcard_match("*.jpg", "a.png"));
    }

    #[test]
    fn real_search() {
        let base = std::env::temp_dir().join("boni_search_test");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("sub")).unwrap();
        std::fs::write(base.join("a.jpg"), b"xx hello World xx").unwrap();
        std::fs::write(base.join("b.png"), b"nothing").unwrap();
        std::fs::write(base.join("sub").join("c.jpg"), b"HELLO").unwrap();
        let run = |sub: bool, pat: &str, text: &str| {
            let q = Query {
                patterns: vec![pat.to_string()],
                folder: base.clone(),
                subfolders: sub,
                date: None,
                text: text.to_string(),
                fields: Fields {
                    iptc: true,
                    exif: true,
                    comment: true,
                },
            };
            let st = Arc::new(Mutex::new(SState::default()));
            run_search(&q, &st);
            let n = st.lock().unwrap().found.len();
            n
        };
        assert_eq!(run(true, "*.jpg", ""), 2);
        assert_eq!(run(false, "*.jpg", ""), 1);
        assert_eq!(run(true, "*.*", ""), 3);
        assert_eq!(run(true, "*.jpg", "hello"), 2);
        assert_eq!(run(true, "*.*", "world"), 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn each_selected_field_is_searched_on_its_own() {
        let seg = |marker: u8, body: &[u8]| {
            let mut v = vec![0xff, marker];
            v.extend(((body.len() + 2) as u16).to_be_bytes());
            v.extend(body);
            v
        };
        let mut jpg = vec![0xff, 0xd8];
        jpg.extend(seg(0xe1, b"Exif\0\0 token-exif"));
        let mut app13 = b"Photoshop 3.0\0".to_vec();
        // a path resource (0x07d0) that mentions a token, then the IPTC resource (0x0404)
        app13.extend(b"8BIM\x07\xd0\x00\x00\x00\x00\x00\x0cpath-token-x");
        app13.extend(b"8BIM\x04\x04\x00\x00\x00\x00\x00\x0ctoken-iptc  ");
        jpg.extend(seg(0xed, &app13));
        jpg.extend(seg(0xfe, b"token-comment"));
        jpg.extend([
            0xff, 0xda, 0, 2, b'x', b'x', b'x', b'x', b' ', b't', b'o', b'k', b'e', b'n', b'-',
            b'p', b'i', b'x', 0xff, 0xd9,
        ]);
        let p = std::env::temp_dir().join(format!("boni_search_fields_{}.jpg", std::process::id()));
        std::fs::write(&p, &jpg).unwrap();
        let f = |iptc, exif, comment| Fields {
            iptc,
            exif,
            comment,
        };
        for (token, only) in [
            ("token-exif", f(false, true, false)),
            ("token-iptc", f(true, false, false)),
            ("token-comment", f(false, false, true)),
        ] {
            for fields in [
                f(true, false, false),
                f(false, true, false),
                f(false, false, true),
                f(true, true, true),
            ] {
                let want = fields == only || fields == f(true, true, true);
                assert_eq!(
                    file_has_text(&p, token, fields),
                    want,
                    "{token} in {fields:?}"
                );
            }
        }
        assert!(
            !file_has_text(&p, "token-exif", f(false, false, false)),
            "nothing selected finds nothing"
        );
        assert!(
            !file_has_text(&p, "path-token", f(true, false, false)),
            "other Photoshop resources are not IPTC"
        );
        assert!(
            !file_has_text(&p, "token-pix", f(true, true, true)),
            "picture data is not metadata"
        );
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn png_comments_after_the_picture_data_are_found() {
        let chunk = |kind: &[u8; 4], data: &[u8]| {
            let mut v = (data.len() as u32).to_be_bytes().to_vec();
            v.extend(kind);
            v.extend(data);
            v.extend([0, 0, 0, 0]); // (the checksum is not looked at)
            v
        };
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        png.extend(chunk(b"IHDR", &[0; 13]));
        png.extend(chunk(b"IDAT", &[7; 3000]));
        png.extend(chunk(b"tEXt", b"Comment\0late-token"));
        png.extend(chunk(b"IEND", b""));
        let p = std::env::temp_dir().join(format!("boni_search_png_{}.png", std::process::id()));
        std::fs::write(&p, &png).unwrap();
        let comment_only = Fields {
            iptc: false,
            exif: false,
            comment: true,
        };
        assert!(file_has_text(&p, "late-token", comment_only));
        assert!(!file_has_text(
            &p,
            "late-token",
            Fields {
                iptc: true,
                exif: true,
                comment: false
            }
        ));
        let _ = std::fs::remove_file(&p);
    }
}
