//! The shown picture and everything that belongs to it: its pixels, its undo and redo history, whether it was changed,
//! where it came from, which page of a multipage file it shows. The window (`App`) decides *when* things happen; the rules
//! of what a change, an undo or a live preview do to the picture are here, in one place.

use image::RgbaImage;
use std::path::{Path, PathBuf};

pub(crate) struct Doc {
    /// Which opened (or newly made) picture this is; unlike the path it differs for a file that is opened again.
    pub(crate) id: u64,
    pub(crate) img: RgbaImage,
    pub(crate) path: Option<PathBuf>,
    pub(crate) undo: Vec<RgbaImage>,
    pub(crate) redo: Vec<RgbaImage>,
    pub(crate) modified: bool,
    /// Changes whenever the shown pixels change (the picture is drawn again).
    pub(crate) version: u64,
    pub(crate) bpp: u32,
    pub(crate) format: String,
    pub(crate) disk: u64,
    pub(crate) date: String,
    /// The name of a picture that has no file (new picture, clipboard).
    pub(crate) name: Option<String>,
    /// page shown (0-based) and number of pages of a multipage file
    pub(crate) page: usize,
    pub(crate) pages: usize,
}

/// Which picture (and page) a delayed answer was asked for; the path is for actions on the file itself.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DocToken {
    pub(crate) id: u64,
    pub(crate) page: usize,
    pub(crate) path: Option<PathBuf>,
}

pub(crate) fn new_doc_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Doc {
    /// A picture read from a file.
    pub(crate) fn from_file(
        img: RgbaImage,
        path: PathBuf,
        bpp: u32,
        format: String,
        disk: u64,
        date: String,
        pages: usize,
        version: u64,
    ) -> Doc {
        Doc {
            id: new_doc_id(),
            img,
            path: Some(path),
            undo: vec![],
            redo: vec![],
            modified: false,
            version,
            bpp,
            format,
            disk,
            date,
            name: None,
            page: 0,
            pages,
        }
    }

    /// A picture that has no file yet (new picture, panorama, clipboard); it counts as changed.
    pub(crate) fn unsaved(
        img: RgbaImage,
        bpp: u32,
        format: &str,
        name: String,
        version: u64,
    ) -> Doc {
        Doc {
            id: new_doc_id(),
            img,
            path: None,
            undo: vec![],
            redo: vec![],
            modified: true,
            version,
            bpp,
            format: format.into(),
            disk: 0,
            date: String::new(),
            name: Some(name),
            page: 0,
            pages: 1,
        }
    }

    pub(crate) fn token(&self) -> DocToken {
        DocToken {
            id: self.id,
            page: self.page,
            path: self.path.clone(),
        }
    }

    /// The name to show: the file's name, else the name of a picture without file.
    pub(crate) fn shown_name(&self) -> Option<String> {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .or_else(|| self.name.clone())
    }

    /// Puts the picture that was shown before a change on the undo list (at most `levels` of them; 0 = no undo).
    fn remember(&mut self, old: RgbaImage, levels: usize) {
        if levels > 0 {
            self.undo.push(old);
            while self.undo.len() > levels {
                self.undo.remove(0);
            }
        }
    }

    /// A change of the picture: the new pixels are shown, the old ones can be undone.
    pub(crate) fn change(&mut self, new: RgbaImage, levels: usize, version: u64) {
        let old = std::mem::replace(&mut self.img, new);
        self.remember(old, levels);
        self.redo.clear();
        self.modified = true;
        self.version = version;
    }

    /// Edit > Undo. Nothing happens when there is nothing to undo.
    pub(crate) fn undo(&mut self, version: u64) {
        if let Some(prev) = self.undo.pop() {
            let cur = std::mem::replace(&mut self.img, prev);
            self.redo.push(cur);
            self.modified = true;
            self.version = version;
        }
    }

    pub(crate) fn redo(&mut self, version: u64) {
        if let Some(next) = self.redo.pop() {
            let cur = std::mem::replace(&mut self.img, next);
            self.undo.push(cur);
            self.modified = true;
            self.version = version;
        }
    }

    /// A live preview: shown, but not part of the history (the picture it was made from is kept by the dialog).
    pub(crate) fn show_preview(&mut self, img: RgbaImage, version: u64) {
        self.img = img;
        self.version = version;
    }

    /// The preview is confirmed: the shown pixels stay, `base` (the picture the preview was made from) becomes the undo step.
    /// `changed`: the picture counts as changed (a dialog that was confirmed without any change does not mark it).
    pub(crate) fn commit_preview(
        &mut self,
        base: RgbaImage,
        levels: usize,
        changed: bool,
        version: u64,
    ) {
        self.remember(base, levels);
        self.redo.clear();
        self.modified = self.modified || changed;
        self.version = version;
    }

    /// The preview is cancelled: `base` is shown again.
    pub(crate) fn cancel_preview(&mut self, base: RgbaImage, version: u64) {
        self.img = base;
        self.version = version;
    }

    /// A frame of a playing animation: shown like a preview, the history and the changed mark are not touched.
    pub(crate) fn show_frame(&mut self, img: RgbaImage, page: usize, version: u64) {
        self.img = img;
        self.page = page;
        self.version = version;
    }

    /// Another page of a multipage file replaces the picture; its history and changed mark go.
    pub(crate) fn show_page(&mut self, img: RgbaImage, bpp: u32, page: usize, version: u64) {
        self.img = img;
        self.bpp = bpp;
        self.undo.clear();
        self.redo.clear();
        self.modified = false;
        self.version = version;
        self.page = page;
    }

    /// The picture was written to `path` (a single picture, whatever it was before).
    pub(crate) fn saved_as(&mut self, path: &Path, disk: u64, date: String) {
        self.pages = 1;
        self.page = 0;
        self.path = Some(path.to_path_buf());
        self.modified = false;
        self.disk = disk;
        self.date = date;
        self.format = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_uppercase();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(v: u8) -> RgbaImage {
        RgbaImage::from_pixel(2, 2, image::Rgba([v, v, v, 255]))
    }

    fn doc() -> Doc {
        Doc::from_file(
            px(1),
            PathBuf::from("/x/a.png"),
            24,
            "PNG".into(),
            10,
            "d".into(),
            1,
            1,
        )
    }

    #[test]
    fn changes_undo_and_redo_keep_the_history_straight() {
        let mut d = doc();
        assert!(!d.modified);
        d.change(px(2), 2, 2);
        d.change(px(3), 2, 3);
        d.change(px(4), 2, 4);
        assert_eq!(
            (d.img.get_pixel(0, 0)[0], d.undo.len()),
            (4, 2),
            "only the last two steps are kept"
        );
        d.undo(5);
        assert_eq!(d.img.get_pixel(0, 0)[0], 3);
        d.undo(6);
        assert_eq!(d.img.get_pixel(0, 0)[0], 2);
        d.undo(7);
        assert_eq!(
            (d.img.get_pixel(0, 0)[0], d.version),
            (2, 6),
            "nothing left to undo: nothing happens"
        );
        d.redo(8);
        assert_eq!(d.img.get_pixel(0, 0)[0], 3);
        d.change(px(9), 2, 9);
        assert!(d.redo.is_empty(), "a new change ends the redo history");
        let mut none = doc();
        none.change(px(2), 0, 2);
        assert!(
            none.undo.is_empty() && none.modified,
            "undo levels 0: changed, but nothing to undo"
        );
    }

    #[test]
    fn a_preview_is_not_history_until_it_is_confirmed() {
        let mut d = doc();
        let base = d.img.clone();
        d.show_preview(px(50), 2);
        assert!(d.undo.is_empty() && !d.modified);
        d.cancel_preview(base.clone(), 3);
        assert_eq!(d.img, base);
        d.show_preview(px(60), 4);
        d.commit_preview(base.clone(), 5, false, 5);
        assert_eq!(
            (d.undo.len(), d.modified, d.img.get_pixel(0, 0)[0]),
            (1, false, 60),
            "confirmed without a change: not marked"
        );
        d.show_preview(px(70), 6);
        d.commit_preview(px(60), 5, true, 7);
        assert!(d.modified && d.undo.len() == 2);
        d.undo(8);
        assert_eq!(d.img.get_pixel(0, 0)[0], 60);
    }

    #[test]
    fn pages_saving_names_and_tokens() {
        let mut d = doc();
        d.change(px(2), 3, 2);
        let t = d.token();
        d.show_page(px(7), 8, 1, 3);
        assert!(!d.modified && d.undo.is_empty() && d.page == 1);
        assert_ne!(t, d.token(), "another page is another token");
        assert_eq!(d.shown_name().as_deref(), Some("a.png"));
        d.saved_as(Path::new("/y/b.jpg"), 99, "now".into());
        assert_eq!(
            (
                d.shown_name().as_deref(),
                d.format.as_str(),
                d.pages,
                d.disk
            ),
            (Some("b.jpg"), "JPG", 1, 99)
        );
        let n = Doc::unsaved(px(1), 24, "New", "new_image".into(), 1);
        assert!(n.modified && n.path.is_none() && n.shown_name().as_deref() == Some("new_image"));
        assert_ne!(n.id, d.id);
    }
}
