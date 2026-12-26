//! Clipboard reads, writes and paste into a new document.

use super::*;

impl App {
    /// Edit > Paste: into the selection (stretched to fit), else the clipboard picture becomes the displayed picture.
    pub(super) fn paste_clipboard(&mut self) {
        match self.clip_get() {
            None => self.last_msg = "There is no image in the clipboard".into(),
            Some(clip) => {
                if self.doc.is_some() {
                    if let Some((x, y, w, h)) = self.sel_rect_px() {
                        // paste into the selection (stretched to fit, the original's default)
                        let fitted =
                            ops::resize(&clip, w, h, image::imageops::FilterType::Lanczos3);
                        self.modify(|i| {
                            let mut o = i.clone();
                            image::imageops::replace(&mut o, &fitted, x as i64, y as i64);
                            o
                        });
                        self.sel = Some((
                            egui::pos2(x as f32, y as f32),
                            egui::pos2((x + w) as f32, (y + h) as f32),
                        ));
                        self.last_msg = "Pasted into selection".into();
                        return;
                    }
                }
                // no selection: the clipboard picture becomes the displayed picture
                if self.ask_save(Pending::Command(Action::Paste)) {
                    return;
                }
                let bpp = if clip.pixels().any(|p| p[3] != 255) {
                    32
                } else {
                    24
                };
                let version = self.next_version();
                let pasted_name = self.next_paste_name();
                self.replace_document(Some(Doc::unsaved(
                    clip,
                    bpp,
                    "Clipboard",
                    pasted_name,
                    version,
                )));
                self.sel = None;
                self.pan = egui::Vec2::ZERO;
                self.manual_zoom = None;
                self.thumbs_mode = false;
                self.last_msg = "Pasted from clipboard".into();
            }
        }
    }

    pub(crate) fn clip_set(&mut self, img: &RgbaImage) -> bool {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        let Some(cb) = self.clipboard.as_mut() else {
            return false;
        };
        cb.set_image(arboard::ImageData {
            width: img.width() as usize,
            height: img.height() as usize,
            bytes: std::borrow::Cow::Borrowed(img.as_raw()),
        })
        .is_ok()
    }

    pub(crate) fn clip_get(&mut self) -> Option<RgbaImage> {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        let d = self.clipboard.as_mut()?.get_image().ok()?;
        RgbaImage::from_raw(d.width as u32, d.height as u32, d.bytes.into_owned())
    }
}
