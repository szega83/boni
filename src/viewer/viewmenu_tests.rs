//! Tests of `viewmenu.rs`.

use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join("boni_multipage_tests");
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    #[test]
    fn gif_pages_are_counted_and_loaded() {
        let p = tmp("anim.gif");
        {
            let f = std::fs::File::create(&p).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new(f);
            for c in [[255u8, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]] {
                let img = RgbaImage::from_pixel(8, 6, image::Rgba(c));
                enc.encode_frame(image::Frame::new(img)).unwrap();
            }
        }
        assert_eq!(count_pages(&p), 3);
        let (img, _) = load_page(&p, 1).unwrap();
        assert_eq!(img.dimensions(), (8, 6));
        assert!(img.get_pixel(2, 2)[1] > 200 && img.get_pixel(2, 2)[0] < 50);
        assert!(load_page(&p, 3).is_err());
    }

    #[test]
    fn tiff_pages_are_counted_and_loaded() {
        use tiff::encoder::{TiffEncoder, colortype};
        let p = tmp("multi.tif");
        {
            let f = std::fs::File::create(&p).unwrap();
            let mut enc = TiffEncoder::new(f).unwrap();
            for (i, (w, h)) in [(4u32, 3u32), (6, 5)].iter().enumerate() {
                let data: Vec<u8> = (0..w * h).flat_map(|_| [i as u8 * 100, 20, 30]).collect();
                enc.write_image::<colortype::RGB8>(*w, *h, &data).unwrap();
            }
        }
        assert_eq!(count_pages(&p), 2);
        let (img, bpp) = load_page(&p, 1).unwrap();
        assert_eq!(img.dimensions(), (6, 5));
        assert_eq!(bpp, 24);
        assert_eq!(img.get_pixel(1, 1)[0], 100);
        let (first, _) = load_page(&p, 0).unwrap();
        assert_eq!(first.dimensions(), (4, 3));
    }

    #[test]
    fn single_page_files_report_one_page() {
        let p = tmp("one.png");
        RgbaImage::new(2, 2).save(&p).unwrap();
        assert_eq!(count_pages(&p), 1);
    }

    #[test]
    fn view_shortcuts_do_not_collide() {
        let t = crate::actions::key_table();
        let find = |m: egui::Modifiers, k: egui::Key| {
            t.iter()
                .find(|(mm, kk, _)| *mm == m && *kk == k)
                .map(|x| x.2)
        };
        let shift = egui::Modifiers::SHIFT;
        let alt_shift = egui::Modifiers {
            alt: true,
            shift: true,
            ..egui::Modifiers::NONE
        };
        let ctrl_shift = egui::Modifiers {
            ctrl: true,
            shift: true,
            ..egui::Modifiers::NONE
        };
        assert_eq!(find(shift, egui::Key::A), Some(Action::AutoView));
        assert_eq!(find(alt_shift, egui::Key::C), Some(Action::ToggleCaption));
        assert_eq!(find(ctrl_shift, egui::Key::K), Some(Action::LockScroll));
        assert_eq!(
            find(egui::Modifiers::CTRL, egui::Key::PageDown),
            Some(Action::NextPage)
        );
        // a plain A must not also match Shift+A (the table is searched in order)
        let pos = |a: Action| t.iter().position(|x| x.2 == a).unwrap();
        assert!(pos(Action::AutoView) < pos(Action::About));
    }
    #[test]
    fn app_flips_pages_and_keeps_scroll_when_locked() {
        use tiff::encoder::{TiffEncoder, colortype};
        let p = tmp("app_multi.tif");
        {
            let f = std::fs::File::create(&p).unwrap();
            let mut enc = TiffEncoder::new(f).unwrap();
            for i in 0..3u32 {
                let (w, h) = (40 + i * 10, 30);
                let data: Vec<u8> = (0..w * h).flat_map(|_| [i as u8 * 50, 1, 2]).collect();
                enc.write_image::<colortype::RGB8>(w, h, &data).unwrap();
            }
        }
        let mut app = App::with_settings(
            egui::Context::default(),
            Settings::default(),
            None,
            Some(p.clone()),
        );
        assert_eq!(app.doc.as_ref().unwrap().pages, 3);
        app.goto_page(1);
        assert_eq!(app.doc.as_ref().unwrap().img.width(), 50);
        assert_eq!(app.doc.as_ref().unwrap().page, 1);
        app.goto_page(99); // clamped to the last page
        assert_eq!(app.doc.as_ref().unwrap().page, 2);
        app.goto_page(-5);
        assert_eq!(app.doc.as_ref().unwrap().page, 0);
        // scroll position: reset by default, kept when locked
        app.pan = egui::vec2(-10.0, -5.0);
        app.goto_page(1);
        assert_eq!(app.pan, egui::Vec2::ZERO);
        app.lock_scroll = true;
        app.pan = egui::vec2(-10.0, -5.0);
        app.goto_page(2);
        assert_eq!(app.pan, egui::vec2(-10.0, -5.0));
        app.open_path(&p);
        assert_eq!(app.pan, egui::vec2(-10.0, -5.0));
    }

    #[test]
    fn full_screen_zoom_follows_the_options() {
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        let mut d = Doc::unsaved(RgbaImage::new(100, 50), 24, "", String::new(), 1);
        d.modified = false;
        d.name = None;
        app.doc = Some(d);
        app.fullscreen = true;
        app.s.fs_fit_small = true;
        assert!((app.effective_zoom(egui::vec2(400.0, 400.0)) - 400.0).abs() < 0.01);
        app.s.fs_fit_small = false;
        assert!((app.effective_zoom(egui::vec2(400.0, 400.0)) - 100.0).abs() < 0.01);
        assert!((app.effective_zoom(egui::vec2(50.0, 50.0)) - 50.0).abs() < 0.01);
    }
}

#[cfg(test)]
mod container_tests {
    use super::*;

    #[test]
    fn each_page_gives_the_same_pages_as_loading_them_one_by_one() {
        let d = std::env::temp_dir().join(format!("boni_eachpage_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let gif = d.join("anim.gif");
        {
            use image::codecs::gif::GifEncoder;
            let mut enc = GifEncoder::new(std::fs::File::create(&gif).unwrap());
            for v in 0..6u8 {
                enc.encode_frame(image::Frame::new(RgbaImage::from_pixel(
                    8,
                    8,
                    image::Rgba([v * 40, 0, 0, 255]),
                )))
                .unwrap();
            }
        }
        let mut seen = vec![];
        each_page(&gif, 4, |p, img| seen.push((p, img)));
        assert_eq!(seen.len(), 4);
        for (p, img) in &seen {
            assert_eq!(*img, load_page(&gif, *p).unwrap().0, "page {p}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn multipage_files_are_recognised_by_their_content() {
        let d = std::env::temp_dir().join(format!("boni_container_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // a two-frame GIF under a PNG name
        let gif = d.join("animation.png");
        {
            use image::codecs::gif::GifEncoder;
            let mut enc = GifEncoder::new(std::fs::File::create(&gif).unwrap());
            for v in [10u8, 200] {
                enc.encode_frame(image::Frame::new(RgbaImage::from_pixel(
                    4,
                    4,
                    image::Rgba([v, 0, 0, 255]),
                )))
                .unwrap();
            }
        }
        assert_eq!(count_pages(&gif), 2);
        let plain = d.join("plain.gif");
        RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]))
            .save_with_format(&plain, image::ImageFormat::Png)
            .unwrap();
        assert_eq!(
            count_pages(&plain),
            1,
            "a PNG under a GIF name is a single picture"
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}
