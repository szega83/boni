//! Background thumbnail loader for the thumbnail view.

use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// What a file looked like when it was read (modification time and size); a different stamp means a new picture.
type Stamp = Option<(std::time::SystemTime, u64)>;

fn stamp_of(p: &Path) -> Stamp {
    std::fs::metadata(p)
        .ok()
        .map(|m| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len()))
}

type Done = (PathBuf, Stamp, Option<egui::ColorImage>);

/// How often a cached entry (a thumbnail or a failure) is compared with the file again.
const RECHECK: Duration = Duration::from_secs(2);

pub struct ThumbCache {
    ctx: egui::Context,
    tex: HashMap<PathBuf, (egui::TextureHandle, Stamp, Instant)>,
    /// Files that could not be decoded: not tried again (and no endless repaint) until the file changes.
    failed: HashMap<PathBuf, (Stamp, Instant)>,
    pending: HashSet<PathBuf>,
    tx: Sender<(PathBuf, Stamp, u32, u32)>,
    rx: Receiver<Done>,
    recheck: Duration,
    /// Number of decode jobs sent (for the tests).
    #[allow(dead_code)]
    pub requests: usize,
}

impl ThumbCache {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, work_rx) = channel::<(PathBuf, Stamp, u32, u32)>();
        let (done_tx, rx) = channel::<Done>();
        let c = ctx.clone();
        std::thread::spawn(move || {
            while let Ok((path, stamp, w, h)) = work_rx.recv() {
                let ci = make_thumb(&path, w, h);
                if done_tx.send((path, stamp, ci)).is_err() {
                    break;
                }
                c.request_repaint();
            }
        });
        Self {
            ctx,
            tex: HashMap::new(),
            failed: HashMap::new(),
            pending: HashSet::new(),
            tx,
            rx,
            recheck: RECHECK,
            requests: 0,
        }
    }

    /// Forgets what is known about a file (after it was saved, replaced or repaired).
    #[allow(dead_code)]
    pub fn forget(&mut self, path: &Path) {
        self.tex.remove(path);
        self.failed.remove(path);
    }

    pub fn get(&mut self, path: &Path, w: u32, h: u32) -> Option<egui::TextureHandle> {
        while let Ok((p, stamp, ci)) = self.rx.try_recv() {
            self.pending.remove(&p);
            match ci {
                Some(ci) => {
                    let t = self.ctx.load_texture(
                        format!("thumb:{}", p.display()),
                        ci,
                        egui::TextureOptions::LINEAR,
                    );
                    self.failed.remove(&p);
                    self.tex.insert(p, (t, stamp, Instant::now()));
                }
                None => {
                    self.tex.remove(&p);
                    self.failed.insert(p, (stamp, Instant::now()));
                }
            }
        }
        // a cached answer is trusted until the file looks different (checked now and then, not on every frame); a frame is
        // scheduled for the next check, so that a repaired or replaced file shows up although nothing else happens
        if self.tex.contains_key(path) || self.failed.contains_key(path) {
            self.ctx.request_repaint_after(self.recheck);
        }
        if let Some((t, stamp, checked)) = self.tex.get_mut(path) {
            if checked.elapsed() < self.recheck {
                return Some(t.clone());
            }
            *checked = Instant::now();
            if stamp_of(path) == *stamp {
                return Some(t.clone());
            }
            self.tex.remove(path);
        } else if let Some((stamp, checked)) = self.failed.get_mut(path) {
            if checked.elapsed() < self.recheck {
                return None;
            }
            *checked = Instant::now();
            if stamp_of(path) == *stamp {
                return None;
            }
            self.failed.remove(path);
        }
        if !self.pending.contains(path) && self.pending.len() < 64 {
            self.pending.insert(path.to_path_buf());
            self.requests += 1;
            let _ = self.tx.send((path.to_path_buf(), stamp_of(path), w, h));
        }
        None
    }
}

fn make_thumb(path: &Path, w: u32, h: u32) -> Option<egui::ColorImage> {
    let img = if crate::svg::is_svg(path) {
        image::DynamicImage::ImageRgba8(crate::svg::load(path).ok()?)
    } else {
        image::open(path).ok()?
    };
    let t = img.thumbnail(w, h).to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [t.width() as usize, t.height() as usize],
        t.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_picture_is_tried_once_until_it_changes() {
        let d = std::env::temp_dir().join(format!("boni_thumbs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("bad.png");
        std::fs::write(&f, b"not a picture").unwrap();
        let mut c = ThumbCache::new(egui::Context::default());
        c.recheck = Duration::ZERO;
        let wait = |c: &mut ThumbCache, want_picture: bool| {
            for _ in 0..200 {
                if c.get(&f, 32, 32).is_some() == want_picture && c.pending.is_empty() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("no result");
        };
        wait(&mut c, false);
        let n = c.requests;
        for _ in 0..100 {
            assert!(c.get(&f, 32, 32).is_none());
        }
        assert_eq!(c.requests, n, "the failure is remembered");
        // repaired (the size differs, so the stamp does): decoded again
        image::RgbaImage::from_pixel(40, 20, image::Rgba([1, 2, 3, 255]))
            .save(&f)
            .unwrap();
        wait(&mut c, true);
        assert_eq!(c.requests, n + 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
