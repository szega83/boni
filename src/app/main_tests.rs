//! Tests of `main.rs`.

use super::*;

#[cfg(test)]
mod selection_tests {
    //! The selection follows the classic image viewers: drag outside = new selection, drag a handle = resize,
    //! drag inside = move, click inside = zoom to it, click outside = dismiss.
    use super::*;
    use crate::edit::SelHit;

    /// A shown picture without a file that is not marked as changed.
    fn picture_doc(img: RgbaImage) -> Doc {
        let mut d = Doc::unsaved(img, 24, "", String::new(), 1);
        d.modified = false;
        d.name = None;
        d
    }

    fn app_with_picture() -> App {
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        app.doc = Some(picture_doc(RgbaImage::from_pixel(
            400,
            300,
            image::Rgba([10, 20, 30, 255]),
        )));
        app.view_rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        app.ppp = 1.0;
        app
    }

    // zoom 100 %, picture drawn at the view's top-left: screen position == picture position
    const O: (f32, f32, f64, f32) = (0.0, 0.0, 100.0, 1.0);

    fn hit(app: &App, x: f32, y: f32) -> SelHit {
        app.sel_hit(egui::pos2(x, y), O.0, O.1, O.2, O.3)
    }

    #[test]
    fn drag_outside_makes_a_new_selection() {
        let mut a = app_with_picture();
        a.begin_sel_drag(
            egui::pos2(50.0, 50.0),
            egui::pos2(50.0, 50.0),
            O.0,
            O.1,
            O.2,
            O.3,
        );
        a.update_sel_drag(egui::pos2(150.0, 120.0), 400.0, 300.0);
        a.end_sel_drag();
        assert_eq!(a.sel_rect_px(), Some((50, 50, 100, 70)));
    }

    #[test]
    fn handles_resize_and_inside_moves() {
        let mut a = app_with_picture();
        a.set_selection_rect(100, 100, 100, 80);
        assert_eq!(hit(&a, 150.0, 140.0), SelHit::Inside);
        assert_eq!(hit(&a, 100.0, 100.0), SelHit::Handle(0));
        assert_eq!(hit(&a, 200.0, 180.0), SelHit::Handle(4));
        assert_eq!(hit(&a, 150.0, 180.0), SelHit::Handle(5));
        assert_eq!(hit(&a, 20.0, 20.0), SelHit::Outside);
        // drag the bottom-right corner
        a.begin_sel_drag(
            egui::pos2(200.0, 180.0),
            egui::pos2(200.0, 180.0),
            O.0,
            O.1,
            O.2,
            O.3,
        );
        a.update_sel_drag(egui::pos2(260.0, 240.0), 400.0, 300.0);
        a.end_sel_drag();
        assert_eq!(
            a.sel_rect_px(),
            Some((100, 100, 160, 140)),
            "corner moved, top-left stayed"
        );
        // drag the inside: the selection moves, size stays
        a.begin_sel_drag(
            egui::pos2(150.0, 150.0),
            egui::pos2(150.0, 150.0),
            O.0,
            O.1,
            O.2,
            O.3,
        );
        a.update_sel_drag(egui::pos2(170.0, 140.0), 400.0, 300.0);
        a.end_sel_drag();
        assert_eq!(a.sel_rect_px(), Some((120, 90, 160, 140)));
        // moving past the picture edge is stopped at the edge
        a.begin_sel_drag(
            egui::pos2(150.0, 150.0),
            egui::pos2(150.0, 150.0),
            O.0,
            O.1,
            O.2,
            O.3,
        );
        a.update_sel_drag(egui::pos2(399.0, 150.0), 400.0, 300.0);
        a.end_sel_drag();
        assert_eq!(a.sel_rect_px(), Some((240, 90, 160, 140)));
    }

    #[test]
    fn click_inside_zooms_click_outside_dismisses() {
        let mut a = app_with_picture();
        a.set_selection_rect(100, 100, 200, 100);
        a.click_selection(egui::pos2(150.0, 150.0), O.0, O.1, O.2, O.3);
        assert!(a.sel.is_some(), "the selection stays after zooming");
        assert_eq!(
            a.manual_zoom,
            Some(400.0),
            "200 x 100 area fills the 800 x 600 view at 400 %"
        );
        a.click_selection(egui::pos2(10.0, 10.0), O.0, O.1, O.2, O.3);
        assert!(a.sel.is_none(), "a click outside dismisses the selection");
    }

    #[test]
    fn round_selection_corners_count_as_outside() {
        let mut a = app_with_picture();
        a.sel_shape = sel::SelShape::Round;
        a.set_selection_rect(100, 100, 100, 100);
        assert_eq!(hit(&a, 150.0, 150.0), SelHit::Inside);
        assert_eq!(
            hit(&a, 110.0, 115.0),
            SelHit::Outside,
            "inside the box but outside the ellipse"
        );
    }
}

#[cfg(test)]
mod keep_on_screen_tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    #[test]
    fn window_stays_put_unless_it_would_hang_over_the_screen() {
        let desk = vec2(1920.0, 1080.0);
        assert_eq!(
            keep_on_screen(pos2(100.0, 80.0), vec2(800.0, 600.0), desk),
            None
        );
        // too far right: pushed left only
        assert_eq!(
            keep_on_screen(pos2(1500.0, 80.0), vec2(800.0, 600.0), desk),
            Some(pos2(1120.0, 80.0))
        );
        // too low: pushed up only
        assert_eq!(
            keep_on_screen(pos2(100.0, 700.0), vec2(800.0, 600.0), desk),
            Some(pos2(100.0, 440.0))
        );
        // both
        assert_eq!(
            keep_on_screen(pos2(1500.0, 700.0), vec2(800.0, 600.0), desk),
            Some(pos2(1120.0, 440.0))
        );
        // bigger than the screen: pinned to the top left corner
        assert_eq!(
            keep_on_screen(pos2(300.0, 300.0), vec2(2000.0, 1200.0), desk),
            Some(pos2(0.0, 0.0))
        );
        // another monitor: left alone
        assert_eq!(
            keep_on_screen(pos2(2500.0, 100.0), vec2(800.0, 600.0), desk),
            None
        );
    }
}

#[cfg(test)]
mod fit_size_tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn a_picture_too_tall_for_the_screen_gets_room_for_its_scroll_bar() {
        let desk = vec2(1920.0, 1080.0);
        let s = fitted_window_size(
            egui::vec2(800.0, 3000.0),
            egui::vec2(0.0, 100.0),
            egui::vec2(480.0, 300.0),
            desk,
        );
        assert_eq!(s.y, desk.y - SCREEN_MARGIN.y);
        assert!(
            s.x >= 800.0 + SCROLLBAR,
            "the vertical bar must not make a horizontal one necessary"
        );
        // a picture that fits gets exactly its size
        let f = fitted_window_size(
            egui::vec2(800.0, 500.0),
            egui::vec2(0.0, 100.0),
            egui::vec2(480.0, 300.0),
            desk,
        );
        assert_eq!(f, vec2(800.0, 600.0));
        // side panels add their width
        let p = fitted_window_size(
            egui::vec2(800.0, 500.0),
            egui::vec2(125.0, 100.0),
            egui::vec2(480.0, 300.0),
            desk,
        );
        assert_eq!(p.x, 925.0);
    }
}

#[cfg(test)]
mod save_and_browse_tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("boni_main_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn app() -> App {
        App::with_settings(egui::Context::default(), Settings::default(), None, None)
    }

    #[test]
    fn save_targets_are_checked_before_anything_is_written() {
        assert_eq!(
            save_target(Path::new("/x/pic")).unwrap(),
            PathBuf::from("/x/pic.png")
        );
        assert_eq!(
            save_target(Path::new("/x/pic.JPG")).unwrap(),
            PathBuf::from("/x/pic.JPG")
        );
        assert!(save_target(Path::new("/x/pic.svg")).is_err());
        assert!(save_target(Path::new("/x/pic.hdr")).is_err());
        assert!(save_target(Path::new("/x/pic.txt")).is_err());
    }

    #[test]
    fn a_failed_save_keeps_the_existing_file_and_unsupported_names_write_nothing() {
        let d = scratch("save");
        let img = RgbaImage::from_pixel(300, 10, image::Rgba([1, 2, 3, 255]));
        let f = d.join("keep.ico");
        std::fs::write(&f, b"precious").unwrap();
        // an ICO this big cannot be encoded: the old file must survive
        assert!(save_image(&img, &f, 80).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"precious");
        // the SVG that a picture was drawn from is never filled with a PNG
        let svg = d.join("art.svg");
        std::fs::write(&svg, b"<svg/>").unwrap();
        assert!(save_image(&img, &svg, 80).is_err());
        assert_eq!(std::fs::read(&svg).unwrap(), b"<svg/>");
        assert!(save_image(&img, &d.join("noext"), 80).is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "no stray files");
        // ordinary saves work and replace
        for name in ["a.png", "a.jpg", "a.bmp", "a.gif", "a.tif", "a.webp"] {
            let p = d.join(name);
            save_image(&img, &p, 80).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(std::fs::metadata(&p).unwrap().len() > 0);
        }
        save_image(&img, &d.join("a.png"), 80).unwrap();
        assert!(save_image_with(&img, &d.join("a.png"), 80, false).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn saving_over_a_view_only_file_or_a_multipage_file_is_refused() {
        let d = scratch("inplace");
        let svg = d.join("art.svg");
        std::fs::write(&svg, br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30"><rect width="40" height="30" fill="#f00"/></svg>"##).unwrap();
        let mut a = app();
        assert!(a.open_path(&svg));
        assert!(!a.can_save_in_place());
        a.save_to(&svg, 80);
        assert!(matches!(a.dialog, Dialog::Message(_)));
        assert!(std::fs::read(&svg).unwrap().starts_with(b"<svg"));
        // Save As to a PNG works and the document then belongs to the PNG
        a.dialog = Dialog::None;
        let png = d.join("art.png");
        a.save_to(&png, 80);
        assert!(png.exists() && a.doc.as_ref().unwrap().path.as_deref() == Some(png.as_path()));
        assert!(a.can_save_in_place());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn browsing_moves_only_when_the_picture_could_be_read() {
        let d = scratch("browse");
        let img = RgbaImage::from_pixel(6, 6, image::Rgba([9, 9, 9, 255]));
        for n in ["a.png", "c.png"] {
            img.save(d.join(n)).unwrap();
        }
        std::fs::write(d.join("b.png"), b"not a picture").unwrap();
        let mut a = app();
        assert!(a.open_path(&d.join("a.png")));
        assert_eq!(a.files.len(), 3);
        a.goto_index(1);
        assert_eq!(a.index, 0, "the broken file did not move the position");
        assert!(a.doc.as_ref().unwrap().path.as_deref() == Some(d.join("a.png").as_path()));
        assert!(matches!(a.dialog, Dialog::Message(_)));
        a.dialog = Dialog::None;
        a.step(1);
        assert_eq!(a.index, 2, "stepping skips the unreadable neighbour");
        assert!(a.doc.as_ref().unwrap().path.as_deref() == Some(d.join("c.png").as_path()));
        // a failed open keeps a custom (search result) list
        a.custom_list = true;
        a.dialog = Dialog::None;
        assert!(!a.open_path(&d.join("b.png")));
        assert!(a.custom_list && a.index == 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod unsaved_changes_tests {
    use super::*;

    #[test]
    fn replacing_or_closing_a_changed_picture_asks_first() {
        let d = std::env::temp_dir().join(format!("boni_unsaved_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let img = RgbaImage::from_pixel(6, 6, image::Rgba([9, 9, 9, 255]));
        for n in ["a.png", "b.png"] {
            img.save(d.join(n)).unwrap();
        }
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        // a clean picture is replaced at once
        assert!(app.open_path(&d.join("a.png")));
        app.step(1);
        assert!(app.doc.as_ref().unwrap().path.as_deref() == Some(d.join("b.png").as_path()));
        assert!(!matches!(app.dialog, Dialog::SaveChanges { .. }));
        // an edited one asks, and stays
        app.doc.as_mut().unwrap().modified = true;
        app.step(1);
        assert!(matches!(
            app.dialog,
            Dialog::SaveChanges {
                then: Pending::Step(1)
            }
        ));
        assert!(app.doc.as_ref().unwrap().path.as_deref() == Some(d.join("b.png").as_path()));
        app.dialog = Dialog::None;
        assert!(!app.open_path(&d.join("a.png")));
        assert!(matches!(
            app.dialog,
            Dialog::SaveChanges {
                then: Pending::Open(_)
            }
        ));
        // giving the changes up continues
        app.dialog = Dialog::None;
        app.doc.as_mut().unwrap().modified = false;
        assert!(app.open_path(&d.join("a.png")));
        // the question can be switched off
        app.doc.as_mut().unwrap().modified = true;
        app.s.ask_save_changes = false;
        assert!(app.open_path(&d.join("b.png")));
        let _ = std::fs::remove_dir_all(&d);
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("boni_unsaved_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_failed_transition_keeps_the_changed_mark_and_the_search_list_waits_for_the_open() {
        let d = scratch("fail");
        let img = RgbaImage::from_pixel(6, 6, image::Rgba([9, 9, 9, 255]));
        img.save(d.join("a.png")).unwrap();
        img.save(d.join("c.png")).unwrap();
        std::fs::write(d.join("bad.png"), b"nothing").unwrap();
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        assert!(app.open_path(&d.join("a.png")));
        let folder_list = app.files.clone();
        app.doc.as_mut().unwrap().modified = true;
        // a search result list: asked first, nothing changes until the answer
        let list = vec![d.join("c.png"), d.join("bad.png")];
        assert!(!app.open_from_list(&d.join("c.png"), list.clone(), false));
        assert!(matches!(app.dialog, Dialog::SaveChanges { .. }));
        assert_eq!(app.files, folder_list);
        assert!(!app.custom_list);
        // "Don't save" for a file that cannot be read: the edited picture stays and is still marked as changed
        app.dialog = Dialog::None;
        app.resume(&egui::Context::default(), Pending::Open(d.join("bad.png")));
        assert!(app.doc.as_ref().unwrap().modified);
        assert!(app.doc.as_ref().unwrap().path.as_deref() == Some(d.join("a.png").as_path()));
        assert!(
            !app.skip_prompt,
            "the exemption lasts for one transition only"
        );
        // a readable one from a list: the list is taken over with the picture
        app.dialog = Dialog::None;
        app.resume(
            &egui::Context::default(),
            Pending::OpenFromList(d.join("c.png"), list.clone(), false),
        );
        assert!(app.custom_list && app.files == list);
        assert!(!app.doc.as_ref().unwrap().modified);
        // an unreadable file from a list changes nothing
        let before = (app.files.clone(), app.index);
        assert!(!app.open_from_list(&d.join("bad.png"), vec![d.join("bad.png")], false));
        assert_eq!((app.files.clone(), app.index), before);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn new_pictures_and_clearing_ask_first_and_a_live_preview_is_given_back() {
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        let base = RgbaImage::from_pixel(6, 6, image::Rgba([50, 50, 50, 255]));
        app.set_new_doc(base.clone(), 24, "first");
        assert!(app.doc.as_ref().unwrap().modified);
        // a second new picture would replace the changed first one
        app.set_new_doc(RgbaImage::new(3, 3), 24, "second");
        assert!(matches!(
            app.dialog,
            Dialog::SaveChanges {
                then: Pending::NewDoc(_)
            }
        ));
        assert_eq!(app.doc.as_ref().unwrap().name.as_deref(), Some("first"));
        app.dialog = Dialog::None;
        app.do_action(&egui::Context::default(), Action::ClearDisplay);
        assert!(matches!(
            app.dialog,
            Dialog::SaveChanges {
                then: Pending::Command(Action::ClearDisplay)
            }
        ));
        assert!(app.doc.is_some());
        // a live preview is cancelled before the question replaces its dialog: the shown picture is the base again
        app.dialog = Dialog::None;
        let preview = RgbaImage::from_pixel(6, 6, image::Rgba([200, 0, 0, 255]));
        app.doc.as_mut().unwrap().img = preview;
        app.dialog = Dialog::Color {
            base: base.clone(),
            cp: ops::ColorParams::default(),
        };
        app.set_new_doc(RgbaImage::new(2, 2), 24, "third");
        assert!(matches!(app.dialog, Dialog::SaveChanges { .. }));
        assert_eq!(app.doc.as_ref().unwrap().img, base);
        // the same for the JPEG quality question
        app.dialog = Dialog::Color {
            base: base.clone(),
            cp: ops::ColorParams::default(),
        };
        app.doc.as_mut().unwrap().img = RgbaImage::from_pixel(6, 6, image::Rgba([1, 2, 3, 255]));
        app.ask_jpeg_quality(PathBuf::from("/x/y.jpg"));
        assert!(matches!(app.dialog, Dialog::JpgSave { .. }));
        assert_eq!(app.doc.as_ref().unwrap().img, base);
    }

    #[test]
    fn delayed_file_answers_belong_to_their_picture_page_and_path() {
        let d = scratch("picker");
        let img = RgbaImage::from_pixel(6, 6, image::Rgba([9, 9, 9, 255]));
        img.save(d.join("a.png")).unwrap();
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        assert!(app.open_path(&d.join("a.png")));
        let remember = |app: &mut App, id: &'static str| {
            let t = app.doc_token();
            app.picker_doc.insert(id, t.unwrap());
        };
        remember(&mut app, "saveas");
        assert!(app.picker_still_current("saveas", false));
        // another page of the same picture
        remember(&mut app, "saveas");
        app.doc.as_mut().unwrap().page = 1;
        assert!(!app.picker_still_current("saveas", false));
        assert!(matches!(app.dialog, Dialog::Message(_)));
        // the same picture, but renamed: fine for Save As, not for Move
        app.dialog = Dialog::None;
        app.doc.as_mut().unwrap().page = 0;
        remember(&mut app, "saveas");
        remember(&mut app, "move");
        app.doc.as_mut().unwrap().path = Some(d.join("renamed.png"));
        assert!(app.picker_still_current("saveas", false));
        assert!(!app.picker_still_current("move", true));
        // nothing noted: nothing is done
        assert!(!app.picker_still_current("copy", true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(unix)]
    fn saving_through_a_link_uses_the_format_of_the_requested_name() {
        let d = scratch("linkfmt");
        let img = RgbaImage::from_pixel(8, 8, image::Rgba([90, 20, 20, 255]));
        let real = d.join("real.png");
        img.save(&real).unwrap();
        std::os::unix::fs::symlink(&real, d.join("photo.jpg")).unwrap();
        save_image(&img, &d.join("photo.jpg"), 90).unwrap();
        let bytes = std::fs::read(&real).unwrap();
        assert!(
            bytes.starts_with(&[0xff, 0xd8]),
            "JPEG data, as the name photo.jpg says"
        );
        assert!(
            d.join("photo.jpg")
                .symlink_metadata()
                .unwrap()
                .file_type()
                .is_symlink(),
            "the link stays a link"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn review_follow_ups_hold() {
        let d = scratch("review2");
        let img = RgbaImage::from_pixel(6, 6, image::Rgba([9, 9, 9, 255]));
        img.save(d.join("a.png")).unwrap();
        std::fs::write(d.join("b.png"), b"nothing").unwrap();
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        assert!(app.open_path(&d.join("a.png")));

        // Next never "arrives" at the shown picture again when every other file is unreadable (its changes would be lost)
        app.s.ask_save_changes = false;
        app.doc.as_mut().unwrap().modified = true;
        app.step(1);
        assert!(
            app.doc.as_ref().unwrap().modified,
            "the edited picture was not reloaded"
        );
        assert!(matches!(app.dialog, Dialog::Message(_)));
        app.dialog = Dialog::None;
        app.s.ask_save_changes = true;

        // Move is refused while there are unsaved changes (nothing is moved, nothing is left pointing at a missing file)
        let target = scratch("review2_target");
        app.transfer_current_file(&target, true);
        assert!(matches!(app.dialog, Dialog::Message(_)));
        assert!(d.join("a.png").exists() && std::fs::read_dir(&target).unwrap().count() == 0);
        assert_eq!(
            app.doc.as_ref().unwrap().path.as_deref(),
            Some(d.join("a.png").as_path())
        );
        // copying is fine, and a clean picture can be moved
        app.dialog = Dialog::None;
        app.transfer_current_file(&target, false);
        assert!(target.join("a.png").exists() && d.join("a.png").exists());
        std::fs::remove_file(target.join("a.png")).unwrap();
        app.doc.as_mut().unwrap().modified = false;
        app.transfer_current_file(&target, true);
        assert!(target.join("a.png").exists() && !d.join("a.png").exists());
        app.doc = None;
        assert!(app.open_path(&target.join("a.png")));

        // a failed save while a live preview is open gives the preview back
        let base = app.doc.as_ref().unwrap().img.clone();
        app.dialog = Dialog::Color {
            base: base.clone(),
            cp: ops::ColorParams::default(),
        };
        app.doc.as_mut().unwrap().img = RgbaImage::from_pixel(6, 6, image::Rgba([250, 0, 0, 255]));
        app.save_to(&d.join("x.svg"), 80);
        assert!(matches!(app.dialog, Dialog::Message(_)));
        assert_eq!(
            app.doc.as_ref().unwrap().img,
            base,
            "the preview did not stay in the document"
        );

        // a search result list of relative paths is kept as the browsing list
        app.dialog = Dialog::None;
        app.doc.as_mut().unwrap().modified = false;
        let cwd = std::env::current_dir().unwrap();
        let rel = |p: &Path| {
            p.strip_prefix(&cwd)
                .map(|r| r.to_path_buf())
                .unwrap_or_else(|_| p.to_path_buf())
        };
        let list = vec![rel(&target.join("a.png"))];
        assert!(app.open_from_list(&rel(&target.join("a.png")), list, true));
        assert!(app.custom_list && app.files.iter().all(|f| f.is_absolute()));
        assert!(
            app.want_fullscreen,
            "full screen is asked for once the picture is shown"
        );

        // with a question pending, no full screen yet
        app.want_fullscreen = false;
        app.doc.as_mut().unwrap().modified = true;
        assert!(!app.open_from_list(&target.join("a.png"), vec![target.join("a.png")], true));
        assert!(!app.want_fullscreen);
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&target);
    }

    #[test]
    fn a_failed_navigation_never_leaves_a_preview_that_could_be_saved() {
        let d = scratch("failnav");
        let img = RgbaImage::from_pixel(6, 6, image::Rgba([9, 9, 9, 255]));
        img.save(d.join("a.png")).unwrap();
        std::fs::write(d.join("bad.png"), b"nothing").unwrap();
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        app.s.ask_save_changes = false;
        assert!(app.open_path(&d.join("a.png")));
        let base = app.doc.as_ref().unwrap().img.clone();
        // a live preview is shown (an effect dialog), then a file that cannot be read is opened
        app.dialog = Dialog::Color {
            base: base.clone(),
            cp: ops::ColorParams::default(),
        };
        app.doc.as_mut().unwrap().img = RgbaImage::from_pixel(6, 6, image::Rgba([250, 0, 0, 255]));
        assert!(!app.open_path(&d.join("bad.png")));
        assert!(matches!(app.dialog, Dialog::Message(_)));
        assert_eq!(
            app.doc.as_ref().unwrap().img,
            base,
            "the preview was given back"
        );
        // so a save afterwards writes the committed picture
        app.dialog = Dialog::None;
        app.save_to(&d.join("saved.png"), 80);
        let saved = image::open(d.join("saved.png")).unwrap().to_rgba8();
        assert_eq!(saved, base);
        // Next with unreadable neighbours only: the same for a step
        app.dialog = Dialog::Color {
            base: base.clone(),
            cp: ops::ColorParams::default(),
        };
        app.doc.as_mut().unwrap().img = RgbaImage::from_pixel(6, 6, image::Rgba([0, 250, 0, 255]));
        app.files = vec![d.join("bad.png"), d.join("a.png")];
        app.index = 1;
        app.step(1);
        assert_eq!(app.doc.as_ref().unwrap().img, base);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn next_in_a_list_of_one_does_not_reload_the_shown_picture() {
        let d = scratch("single");
        RgbaImage::from_pixel(6, 6, image::Rgba([9, 9, 9, 255]))
            .save(d.join("only.png"))
            .unwrap();
        let mut app = App::with_settings(egui::Context::default(), Settings::default(), None, None);
        app.s.ask_save_changes = false;
        assert!(app.open_path(&d.join("only.png")));
        assert_eq!(app.files.len(), 1);
        app.doc.as_mut().unwrap().modified = true;
        app.doc.as_mut().unwrap().img = RgbaImage::from_pixel(6, 6, image::Rgba([1, 2, 3, 255]));
        app.step(1);
        app.step(-1);
        assert!(
            app.doc.as_ref().unwrap().modified,
            "the edited picture is still there"
        );
        assert_eq!(
            app.doc.as_ref().unwrap().img.get_pixel(0, 0).0,
            [1, 2, 3, 255]
        );
        // a list of one entry that is another file than the shown one still works
        std::fs::copy(d.join("only.png"), d.join("other.png")).unwrap();
        app.files = vec![d.join("other.png")];
        app.index = 0;
        app.step(1);
        assert_eq!(
            app.doc.as_ref().unwrap().path.as_deref(),
            Some(d.join("other.png").as_path())
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}
