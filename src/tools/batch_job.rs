//! Image processing and execution of a batch job.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn apply_adv(img: RgbaImage, a: &Adv) -> Result<RgbaImage, String> {
    let mut img = img;
    let (w, h) = (img.width() as f64, img.height() as f64);
    let target: Option<(u32, u32)> = match a.resize {
        ResizeMode::None => None,
        ResizeMode::Percent => Some((
            ((w * a.percent as f64 / 100.0).round() as u32).max(1),
            ((h * a.percent as f64 / 100.0).round() as u32).max(1),
        )),
        ResizeMode::Size => {
            if a.keep {
                let k = (a.w as f64 / w).min(a.h as f64 / h);
                Some((
                    ((w * k).round() as u32).max(1),
                    ((h * k).round() as u32).max(1),
                ))
            } else {
                Some((a.w, a.h))
            }
        }
        ResizeMode::LongSide | ResizeMode::ShortSide => {
            let cur = if a.resize == ResizeMode::LongSide {
                w.max(h)
            } else {
                w.min(h)
            };
            let k = a.side as f64 / cur;
            Some((
                ((w * k).round() as u32).max(1),
                ((h * k).round() as u32).max(1),
            ))
        }
    };
    if let Some((nw, nh)) = target {
        let bigger = nw as f64 > w || nh as f64 > h;
        let smaller = (nw as f64) < w || (nh as f64) < h;
        if !(a.no_enlarge && bigger)
            && !(a.no_shrink && smaller)
            && (nw, nh) != (img.width(), img.height())
        {
            ops::check_resize(
                img.width(),
                img.height(),
                nw,
                nh,
                image::imageops::FilterType::Lanczos3,
            )?;
            img = ops::resize(&img, nw, nh, image::imageops::FilterType::Lanczos3);
        }
    }
    match a.rot {
        1 => img = ops::rotate_left(&img),
        2 => img = ops::rotate_right(&img),
        _ => {}
    }
    if a.flip_h {
        img = ops::flip_h(&img);
    }
    if a.flip_v {
        img = ops::flip_v(&img);
    }
    if a.auto_adjust {
        img = ops::auto_adjust(&img);
    }
    if a.color != ops::ColorParams::default() {
        img = ops::color_correct(&img, a.color);
    }
    if a.gray {
        img = ops::grayscale(&img);
    }
    if a.negative {
        img = ops::negative(&img);
    }
    if a.sharpen {
        img = ops::sharpen(&img, SHARPEN_STRENGTH);
    }
    Ok(img)
}

fn process_one(o: &Opts, i: usize, planned: &Result<PathBuf, String>) -> Result<String, String> {
    let src = &o.files[i];
    let dest = planned.clone()?;
    let replace = o.conflict == Conflict::Overwrite;
    if let Some(p) = dest.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    match o.work {
        Work::Rename => {
            if fileops::identity(&dest) == fileops::identity(src) {
                return Ok(format!("{}  (unchanged)", src.display()));
            }
            // (the destination was free when planned; unless overwriting, a file that turned up since is not replaced)
            let done = match (o.ren_mode, replace) {
                (RenMode::Copy, true) => std::fs::copy(src, &dest)
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                (RenMode::Copy, false) => fileops::copy_new(src, &dest),
                (_, true) => std::fs::rename(src, &dest)
                    .or_else(|_| std::fs::copy(src, &dest).and_then(|_| std::fs::remove_file(src)))
                    .map_err(|e| e.to_string()),
                (_, false) => fileops::move_new(src, &dest),
            };
            done.map_err(|e| format!("{}: {e}", src.display()))?;
        }
        _ => {
            if fileops::identity(&dest) == fileops::identity(src) {
                return Err(format!(
                    "\"{}\" would overwrite its own source",
                    src.display()
                ));
            }
            let (img, _, _) = load_image(src).map_err(|e| format!("{}: {e}", src.display()))?;
            let img = match &o.adv {
                Some(a) => apply_adv(img, a).map_err(|e| format!("{}: {e}", src.display()))?,
                None => img,
            };
            save_image_with(&img, &dest, o.quality, replace)
                .map_err(|e| format!("{}: {e}", dest.display()))?;
        }
    }
    Ok(format!("{}  \u{2192}  {}", src.display(), dest.display()))
}

pub(super) fn run_job(o: Opts, state: Arc<Mutex<JobState>>) {
    let next = AtomicUsize::new(0);
    let total = o.files.len();
    let plan = plan_destinations(&o);
    let worker = || loop {
        let i = next.fetch_add(1, Ordering::SeqCst);
        if i >= total {
            break;
        }
        let r = process_one(&o, i, &plan[i]);
        let mut s = state.lock().unwrap();
        s.done += 1;
        match r {
            Ok(l) => s.log.push(format!("OK     {l}")),
            Err(e) => {
                s.errors += 1;
                s.log.push(format!("ERROR  {e}"));
            }
        }
    };
    if o.threads > 1 {
        std::thread::scope(|sc| {
            for _ in 0..o.threads.min(total.max(1)) {
                sc.spawn(&worker);
            }
        });
    } else {
        worker();
    }
    state.lock().unwrap().finished = true;
}
