//! Tests of `batch.rs`.

use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(work: Work) -> Opts {
        Opts {
            work,
            ext: "png".into(),
            quality: 80,
            adv: None,
            pattern: "image###".into(),
            start: 1,
            incr: 1,
            ren_mode: RenMode::Copy,
            conflict: Conflict::Error,
            search: vec![],
            outdir: PathBuf::from("/out"),
            files: vec![],
            threads: 1,
        }
    }

    #[test]
    fn names() {
        assert_eq!(expand_name("image###", "a", "d", 7), "image007");
        assert_eq!(expand_name("$N_#", "pic", "d", 12), "pic_12");
        assert_eq!(expand_name("$D-$N-##", "pic", "trip", 3), "trip-pic-03");
        let o = opts(Work::Rename);
        assert_eq!(
            dest_for(&o, 0, Path::new("/in/x.jpg")),
            PathBuf::from("/out/image001.jpg")
        );
        assert_eq!(
            dest_for(&o, 4, Path::new("/in/x.jpg")),
            PathBuf::from("/out/image005.jpg")
        );
        let c = opts(Work::Convert);
        assert_eq!(
            dest_for(&c, 0, Path::new("/in/photo.bmp")),
            PathBuf::from("/out/photo.png")
        );
        let cr = opts(Work::ConvertRename);
        assert_eq!(
            dest_for(&cr, 1, Path::new("/in/photo.bmp")),
            PathBuf::from("/out/image002.png")
        );
    }

    #[test]
    fn real_run() {
        let base = std::env::temp_dir().join("boni_batch_test");
        let _ = std::fs::remove_dir_all(&base);
        let (src, out) = (base.join("src"), base.join("out"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        let mut files = vec![];
        for n in 0..3 {
            let p = src.join(format!("pic{n}.png"));
            RgbaImage::from_pixel(40, 20, image::Rgba([n * 50, 10, 10, 255]))
                .save(&p)
                .unwrap();
            files.push(p);
        }
        let mut o = opts(Work::ConvertRename);
        o.outdir = out.clone();
        o.files = files.clone();
        o.ext = "jpg".into();
        o.adv = Some(Adv {
            resize: ResizeMode::Percent,
            percent: 50.0,
            ..Default::default()
        });
        o.threads = 2;
        let st = Arc::new(Mutex::new(JobState {
            total: 3,
            ..Default::default()
        }));
        run_job(o.clone(), st.clone());
        let s = st.lock().unwrap();
        assert!(s.finished && s.errors == 0, "{:?}", s.log);
        let img = image::open(out.join("image002.jpg")).unwrap();
        assert_eq!((img.width(), img.height()), (20, 10));
        drop(s);
        // second run: names exist -> errors (no overwrite)
        let st2 = Arc::new(Mutex::new(JobState {
            total: 3,
            ..Default::default()
        }));
        run_job(o.clone(), st2.clone());
        assert_eq!(st2.lock().unwrap().errors, 3);
        // duplicate mode
        let mut o2 = o;
        o2.conflict = Conflict::Duplicate;
        o2.threads = 1;
        let st3 = Arc::new(Mutex::new(JobState {
            total: 3,
            ..Default::default()
        }));
        run_job(o2, st3.clone());
        assert_eq!(st3.lock().unwrap().errors, 0);
        assert!(out.join("image001 (1).jpg").exists());
        // rename in place keeps contents
        let mut r = opts(Work::Rename);
        r.ren_mode = RenMode::InPlace;
        r.files = files;
        r.pattern = "renamed_##".into();
        let st4 = Arc::new(Mutex::new(JobState {
            total: 3,
            ..Default::default()
        }));
        run_job(r, st4.clone());
        assert_eq!(st4.lock().unwrap().errors, 0);
        assert!(src.join("renamed_03.png").exists() && !src.join("pic0.png").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("boni_batch_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn run(o: Opts) -> (usize, Vec<String>) {
        let st = Arc::new(Mutex::new(JobState {
            total: o.files.len(),
            ..Default::default()
        }));
        run_job(o, st.clone());
        let s = st.lock().unwrap();
        (s.errors, s.log.clone())
    }

    fn png(p: &Path, v: u8) {
        RgbaImage::from_pixel(8, 8, image::Rgba([v, 0, 0, 255]))
            .save(p)
            .unwrap();
    }

    #[test]
    fn equal_names_from_different_folders_never_share_a_destination() {
        let base = scratch("same_name");
        let (a, b, out) = (base.join("a"), base.join("b"), base.join("out"));
        for d in [&a, &b, &out] {
            std::fs::create_dir_all(d).unwrap();
        }
        png(&a.join("pic.png"), 10);
        png(&b.join("pic.png"), 200);
        let mut o = opts(Work::Convert);
        o.outdir = out.clone();
        o.files = vec![a.join("pic.png"), b.join("pic.png")];
        o.ext = "bmp".into();
        o.threads = 2;
        // numbering: both are written, under two names, the first entry getting the plain one
        o.conflict = Conflict::Duplicate;
        let (errors, log) = run(o.clone());
        assert_eq!(errors, 0, "{log:?}");
        let red = |p: PathBuf| image::open(p).unwrap().to_rgba8().get_pixel(0, 0).0[0];
        assert_eq!(
            (red(out.join("pic.bmp")), red(out.join("pic (1).bmp"))),
            (10, 200)
        );
        // error policy: the second one fails, the first one is intact
        std::fs::remove_dir_all(&out).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        o.conflict = Conflict::Error;
        let (errors, _) = run(o.clone());
        assert_eq!(errors, 1);
        assert_eq!(red(out.join("pic.bmp")), 10);
        // overwrite: not silently one over the other either
        std::fs::remove_dir_all(&out).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        o.conflict = Conflict::Overwrite;
        let (errors, _) = run(o);
        assert_eq!(errors, 1);
        assert_eq!(red(out.join("pic.bmp")), 10);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_queued_file_is_never_the_victim_of_another_entry() {
        let base = scratch("queued");
        let (png_p, jpg_p) = (base.join("photo.png"), base.join("photo.jpg"));
        png(&png_p, 90);
        let jpg_bytes = {
            save_image(
                &RgbaImage::from_pixel(8, 8, image::Rgba([30, 30, 30, 255])),
                &jpg_p,
                90,
            )
            .unwrap();
            std::fs::read(&jpg_p).unwrap()
        };
        let mut o = opts(Work::Convert);
        o.outdir = base.clone();
        o.files = vec![png_p.clone(), jpg_p.clone()];
        o.ext = "jpg".into();
        o.conflict = Conflict::Overwrite;
        o.threads = 2;
        let (errors, log) = run(o);
        assert_eq!(errors, 2, "{log:?}");
        assert_eq!(
            std::fs::read(&jpg_p).unwrap(),
            jpg_bytes,
            "the queued JPEG survived"
        );
        assert!(png_p.exists());
        // renaming onto another pending input is refused as well, and nothing moves
        let (x, y) = (base.join("x.png"), base.join("y.png"));
        png(&x, 1);
        png(&y, 2);
        let mut r = opts(Work::Rename);
        r.ren_mode = RenMode::InPlace;
        r.pattern = "y".into();
        r.files = vec![x.clone(), y.clone()];
        r.conflict = Conflict::Overwrite;
        let (errors, _) = run(r.clone());
        assert_eq!(errors, 1, "x -> y refused, y -> y unchanged");
        assert!(x.exists());
        assert_eq!(image::open(&y).unwrap().to_rgba8().get_pixel(0, 0).0[0], 2);
        // a rename to the file's own name is a no-op, not a collision to be numbered
        r.conflict = Conflict::Duplicate;
        r.files = vec![y.clone()];
        let (errors, log) = run(r);
        assert_eq!(errors, 0);
        assert!(y.exists() && log[0].contains("unchanged"), "{log:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    #[cfg(unix)]
    fn an_output_name_that_is_a_link_to_a_queued_input_is_seen_as_that_input() {
        let base = scratch("linked");
        let (src, out) = (base.join("src"), base.join("out"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        png(&src.join("photo.png"), 60);
        let other = src.join("other.jpg");
        save_image(
            &RgbaImage::from_pixel(8, 8, image::Rgba([30, 30, 30, 255])),
            &other,
            90,
        )
        .unwrap();
        let jpg_bytes = std::fs::read(&other).unwrap();
        // out/photo.jpg is a link to the queued src/other.jpg
        std::os::unix::fs::symlink(&other, out.join("photo.jpg")).unwrap();
        let mut o = opts(Work::Convert);
        o.outdir = out.clone();
        o.files = vec![src.join("photo.png"), other.clone()];
        o.ext = "jpg".into();
        o.conflict = Conflict::Overwrite;
        let (errors, log) = run(o);
        assert!(errors >= 1, "{log:?}");
        assert_eq!(
            std::fs::read(&other).unwrap(),
            jpg_bytes,
            "the queued JPEG was not written over through the link"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
