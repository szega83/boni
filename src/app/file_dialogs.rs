//! File pickers, save dialogs and transfer commands.

use super::*;

impl App {
    pub(crate) fn doc_token(&self) -> Option<DocToken> {
        self.doc.as_ref().map(|d| d.token())
    }

    /// Notes which picture a file dialog was opened for. The dialog stays open while the window keeps working, and its
    /// answer must not be applied to a different picture (or page) that is shown meanwhile. Only a dialog that really
    /// started counts: while another one is open, nothing is noted and the old note stays valid.
    pub(super) fn start_picker(
        &mut self,
        ctx: &egui::Context,
        id: &'static str,
        spec: filedlg::Spec,
    ) {
        let token = self.doc_token();
        if filedlg::start(ctx, id, spec) {
            match token {
                Some(t) => {
                    self.picker_doc.insert(id, t);
                }
                None => {
                    self.picker_doc.remove(id);
                }
            }
        }
    }

    /// True if the picture is still the one the dialog was opened for (for actions on the file itself also its path);
    /// otherwise the answer is dropped with a message.
    pub(crate) fn picker_still_current(&mut self, id: &'static str, same_path: bool) -> bool {
        let started_for = self.picker_doc.remove(id);
        let now = self.doc_token();
        let ok = match (&started_for, &now) {
            (Some(a), Some(b)) => {
                a.id == b.id && a.page == b.page && (!same_path || a.path == b.path)
            }
            _ => false,
        };
        if !ok {
            self.show_message("Another picture, page or file name was shown while the file dialog was open, so nothing was done.");
        }
        ok
    }

    /// The JPEG quality question before saving as `path`. A live preview is cancelled first: the question replaces the
    /// dialog that owns the picture the preview was made from.
    pub(crate) fn ask_jpeg_quality(&mut self, path: PathBuf) {
        self.cancel_live_preview();
        self.dialog = Dialog::JpgSave {
            path,
            quality: self.s.jpeg_quality,
            doc: self.doc_token(),
        };
    }

    /// Takes the answers of the file dialogs that were closed since the last frame (see `filedlg`).
    pub(crate) fn poll_file_dialogs(&mut self) {
        if let Some(Some(p)) = filedlg::poll_one("open") {
            self.thumbs_mode = false;
            self.open_path(&p);
        }
        if let Some(Some(p)) = filedlg::poll_one("saveas") {
            if !self.picker_still_current("saveas", false) {
                return;
            }
            let p = match save_target(&p) {
                Ok(p) => p,
                Err(e) => {
                    self.show_message(e);
                    return;
                }
            };
            if is_jpeg(&p) {
                self.ask_jpeg_quality(p);
            } else {
                let q = self.s.jpeg_quality;
                self.save_to(&p, q);
            }
        }
        for (id, moving) in [("move", true), ("copy", false)] {
            let Some(Some(dir)) = filedlg::poll_one(id) else {
                continue;
            };
            if !self.picker_still_current(id, true) {
                continue;
            }
            self.transfer_current_file(&dir, moving);
        }
    }

    /// File > Move / Copy to folder: puts the shown file into `dir` (never replacing a file; a move needs the changes of the
    /// shown picture to be dealt with first).
    pub(crate) fn transfer_current_file(&mut self, dir: &Path, moving: bool) {
        let Some(p) = self.doc.as_ref().and_then(|d| d.path.clone()) else {
            return;
        };
        if moving && self.needs_save_prompt() {
            // (the shown picture would be left pointing at a file that is gone, with its changes unsaved)
            self.show_message("This picture has unsaved changes. Save them (or give them up) before the file is moved.");
            return;
        }
        match fileops::transfer(&p, dir, moving) {
            Ok(Some(dest)) => {
                if moving {
                    self.after_file_removed(&p);
                }
                self.last_msg = if moving {
                    format!("Moved: {}", dest.display())
                } else {
                    format!("Copied: {}", dest.display())
                };
            }
            Ok(None) => self.last_msg = "The file is already in that folder.".into(),
            Err(e) => self.show_message(format!("File operation failed:\n{e}")),
        }
    }

    /// File > Save as...: opens the file dialog (the answer is taken in `poll_file_dialogs`).
    pub(super) fn save_as_dialog(&mut self, ctx: &egui::Context) {
        if self.doc.is_none() {
            return;
        }
        let name = self
            .doc
            .as_ref()
            .and_then(|d| d.path.as_ref())
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().to_string())
            .or_else(|| self.doc.as_ref().and_then(|d| d.name.clone()))
            .unwrap_or_else(|| "image".into());
        let mut spec = filedlg::Spec::new(filedlg::Kind::Save)
            .name(format!("{name}.png"))
            .filter("PNG", &["png"])
            .filter("JPG/JPEG", &["jpg", "jpeg"])
            .filter("BMP", &["bmp"])
            .filter("GIF", &["gif"])
            .filter("TIFF", &["tif", "tiff"])
            .filter("WebP", &["webp"])
            .filter("ICO", &["ico"])
            .filter("TGA", &["tga"])
            .filter("QOI", &["qoi"]);
        if let Some(dir) = self.start_dir() {
            spec = spec.dir(dir);
        }
        self.start_picker(ctx, "saveas", spec);
    }

    pub(super) fn open_file_dialog(&mut self, ctx: &egui::Context) {
        let mut spec = filedlg::Spec::new(filedlg::Kind::File)
            .filter("Images", IMAGE_EXTS)
            .filter("All files", &["*"]);
        if let Some(dir) = self.start_dir() {
            spec = spec.dir(dir);
        }
        filedlg::start(ctx, "open", spec);
    }

    pub(super) fn save_current_file(&mut self, ctx: &egui::Context) {
        let Some(doc) = &self.doc else { return };
        let Some(path) = doc.path.clone().filter(|_| self.can_save_in_place()) else {
            self.save_as_dialog(ctx);
            return;
        };
        if is_jpeg(&path) {
            self.ask_jpeg_quality(path);
        } else {
            self.save_to(&path, self.s.jpeg_quality);
        }
    }
}
