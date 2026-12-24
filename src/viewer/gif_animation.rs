//! Playing an animated GIF: the frames are decoded once when the file is opened and shown one after the other with their
//! own delays. The animation stops as soon as the picture is changed, another page is chosen by hand, or a dialog with a
//! live preview owns the picture; the pages can still be stepped through by hand (View > Multipage images).

use super::*;
use image::AnimationDecoder;
use std::time::{Duration, Instant};

/// Most memory the decoded frames may use; a larger animation is not played (its pages can still be browsed).
const MAX_FRAME_BYTES: usize = 512 * 1024 * 1024;
/// GIFs often carry a delay of 0 or 1 hundredth of a second; browsers (and so most animations) take that as 0.1 s.
const FAST_DELAY: Duration = Duration::from_millis(20);
const DEFAULT_DELAY: Duration = Duration::from_millis(100);

pub(crate) struct Animation {
    doc_id: u64,
    frames: Vec<(RgbaImage, Duration)>,
    at: usize,
    next: Instant,
}

/// The frames of a GIF with their delays; None if the file cannot be decoded or is too large to keep in memory.
pub(crate) fn decode_frames(path: &Path) -> Option<Vec<(RgbaImage, Duration)>> {
    let file = std::fs::File::open(path).ok()?;
    let decoder = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file)).ok()?;
    let mut frames = vec![];
    let mut bytes = 0usize;
    for frame in decoder.into_frames() {
        let frame = frame.ok()?;
        let (n, d) = frame.delay().numer_denom_ms();
        let ms = if d == 0 { 0 } else { n as u64 / d as u64 };
        let delay = if ms < FAST_DELAY.as_millis() as u64 {
            DEFAULT_DELAY
        } else {
            Duration::from_millis(ms)
        };
        let img = frame.into_buffer();
        bytes += img.as_raw().len();
        if bytes > MAX_FRAME_BYTES {
            return None;
        }
        frames.push((img, delay));
    }
    Some(frames)
}

impl Animation {
    pub(crate) fn new(doc_id: u64, frames: Vec<(RgbaImage, Duration)>, now: Instant) -> Self {
        let first = frames[0].1;
        Animation {
            doc_id,
            frames,
            at: 0,
            next: now + first,
        }
    }
}

impl App {
    /// Called every frame of the window: shows the next frame of a playing animation when its time has come, and asks for
    /// the next repaint at the right moment.
    pub(crate) fn animation_tick(&mut self, ctx: &egui::Context) {
        if let Some(wait) = self.advance_animation(Instant::now()) {
            ctx.request_repaint_after(wait);
        }
    }

    /// The part of `animation_tick` that does not need a window: returns how long until the next frame is due, None if no
    /// animation is playing.
    pub(crate) fn advance_animation(&mut self, now: Instant) -> Option<Duration> {
        let a = self.anim.as_mut()?;
        let still_ours = self.doc.as_ref().is_some_and(|d| {
            d.id == a.doc_id && d.page == a.at && !d.modified && d.undo.is_empty()
        });
        if !still_ours {
            self.anim = None;
            return None;
        }
        // paused while a dialog (a live preview) or the thumbnail view is in front
        if !matches!(self.dialog, Dialog::None) || self.thumbs_mode {
            return Some(Duration::from_millis(250));
        }
        if now >= a.next {
            a.at = (a.at + 1) % a.frames.len();
            let (img, delay) = (a.frames[a.at].0.clone(), a.frames[a.at].1);
            // (a window that was not drawn for a while does not play the missed frames in a rush)
            a.next = now + delay;
            let at = a.at;
            let version = self.next_version();
            if let Some(d) = self.doc.as_mut() {
                d.show_frame(img, at, version);
            }
            return Some(delay);
        }
        Some(a.next - now)
    }

    /// Starts playing if the file just opened is an animated GIF (more than one frame) and the option is on.
    pub(crate) fn start_gif_animation(
        &mut self,
        doc_id: u64,
        frames: Option<Vec<(RgbaImage, Duration)>>,
    ) {
        self.anim = None;
        if let Some(frames) = frames.filter(|f| f.len() > 1) {
            if self.s.animate_gifs {
                self.anim = Some(Animation::new(doc_id, frames, Instant::now()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gif(path: &Path, delays_cs: &[u16]) {
        use image::codecs::gif::GifEncoder;
        let mut enc = GifEncoder::new(std::fs::File::create(path).unwrap());
        for (i, d) in delays_cs.iter().enumerate() {
            let img = RgbaImage::from_pixel(8, 8, image::Rgba([(i as u8 + 1) * 60, 0, 0, 255]));
            let frame = image::Frame::from_parts(
                img,
                0,
                0,
                image::Delay::from_numer_denom_ms(*d as u32 * 10, 1),
            );
            enc.encode_frame(frame).unwrap();
        }
    }

    fn app() -> App {
        App::with_settings(egui::Context::default(), Settings::default(), None, None)
    }

    #[test]
    fn an_animated_gif_plays_with_its_own_delays_and_stops_when_the_picture_is_changed() {
        let dir = std::env::temp_dir().join(format!("boni_gifanim_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.gif");
        gif(&path, &[10, 50, 0]); // 0.1 s, 0.5 s, "0" (= 0.1 s)
        let mut app = app();
        assert!(app.open_path(&path));
        assert_eq!(app.doc.as_ref().unwrap().pages, 3);
        assert!(app.anim.is_some(), "an animation is playing");
        let red = |app: &App| app.doc.as_ref().unwrap().img.get_pixel(0, 0)[0];
        let t0 = Instant::now();
        assert_eq!(red(&app), 60);
        assert!(app.advance_animation(t0).is_some());
        assert_eq!(red(&app), 60, "the first frame stays for its delay");
        let w = app
            .advance_animation(t0 + Duration::from_millis(150))
            .unwrap();
        assert_eq!((red(&app), app.doc.as_ref().unwrap().page), (120, 1));
        assert!(
            w >= Duration::from_millis(450),
            "the second frame waits 0.5 s: {w:?}"
        );
        app.advance_animation(t0 + Duration::from_millis(700));
        assert_eq!(red(&app), 180);
        app.advance_animation(t0 + Duration::from_millis(850));
        assert_eq!(
            (red(&app), app.doc.as_ref().unwrap().page),
            (60, 0),
            "and round again"
        );
        assert!(
            !app.doc.as_ref().unwrap().modified && app.doc.as_ref().unwrap().undo.is_empty(),
            "playing is not a change"
        );
        // a dialog in front pauses it
        app.dialog = Dialog::About;
        app.advance_animation(t0 + Duration::from_secs(5));
        assert_eq!(red(&app), 60);
        app.dialog = Dialog::None;
        // a change of the picture stops it for good
        app.doc
            .as_mut()
            .unwrap()
            .change(RgbaImage::new(8, 8), 5, 99);
        assert!(app.advance_animation(t0 + Duration::from_secs(9)).is_none() && app.anim.is_none());
        // the option switches it off
        app.doc.as_mut().unwrap().modified = false;
        app.s.animate_gifs = false;
        assert!(app.open_path(&path));
        assert!(app.anim.is_none() && app.doc.as_ref().unwrap().pages == 3);
        // a still GIF is not an animation
        let still = dir.join("still.gif");
        gif(&still, &[10]);
        app.s.animate_gifs = true;
        assert!(app.open_path(&still));
        assert!(app.anim.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
