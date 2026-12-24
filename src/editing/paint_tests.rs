//! Tests of `paint.rs`.

use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
    const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

    #[test]
    fn clone_clips_each_end_and_reads_the_original_pixels() {
        let green = Rgba([0, 255, 0, 255]);
        let original = RgbaImage::from_fn(3, 1, |x, _| [RED, BLUE, green][x as usize]);
        let stroke = [(-0.5, 0.5), (3.5, 0.5)];

        let mut right = original.clone();
        clone_stroke(&mut right, &stroke, 1, (-1.0, 0.0));
        assert_eq!(
            right.pixels().copied().collect::<Vec<_>>(),
            [RED, RED, BLUE]
        );

        let mut left = original;
        clone_stroke(&mut left, &stroke, 1, (1.0, 0.0));
        assert_eq!(
            left.pixels().copied().collect::<Vec<_>>(),
            [BLUE, green, green]
        );
    }

    #[test]
    fn line_and_rect() {
        let mut img = RgbaImage::from_pixel(20, 20, Rgba([255, 255, 255, 255]));
        draw_line(&mut img, (2.0, 2.0), (17.0, 2.0), 1, RED);
        assert_eq!(*img.get_pixel(10, 2), RED);
        assert_eq!(*img.get_pixel(10, 8), Rgba([255, 255, 255, 255]));
        draw_rect(&mut img, (5.0, 5.0), (15.0, 15.0), 1, true, BLUE);
        assert_eq!(*img.get_pixel(10, 10), BLUE);
        assert_eq!(*img.get_pixel(16, 16), Rgba([255, 255, 255, 255]));
    }

    #[test]
    fn ellipse_filled_and_outline() {
        let mut img = RgbaImage::from_pixel(30, 30, Rgba([255, 255, 255, 255]));
        draw_ellipse(&mut img, (5.0, 5.0), (25.0, 25.0), 2, true, RED);
        assert_eq!(*img.get_pixel(15, 15), RED);
        assert_eq!(
            *img.get_pixel(5, 5),
            Rgba([255, 255, 255, 255]),
            "corner stays empty"
        );
        let mut o = RgbaImage::from_pixel(30, 30, Rgba([255, 255, 255, 255]));
        draw_ellipse(&mut o, (5.0, 5.0), (25.0, 25.0), 2, false, RED);
        assert_eq!(
            *o.get_pixel(15, 15),
            Rgba([255, 255, 255, 255]),
            "centre stays empty"
        );
        assert_eq!(*o.get_pixel(15, 5), RED);
    }

    #[test]
    fn fill_stays_inside_walls() {
        let mut img = RgbaImage::from_pixel(10, 10, Rgba([255, 255, 255, 255]));
        for y in 0..10 {
            img.put_pixel(5, y, Rgba([0, 0, 0, 255]));
        }
        flood_fill(&mut img, 1, 1, RED, 0);
        assert_eq!(*img.get_pixel(0, 9), RED);
        assert_eq!(*img.get_pixel(5, 5), Rgba([0, 0, 0, 255]));
        assert_eq!(
            *img.get_pixel(8, 8),
            Rgba([255, 255, 255, 255]),
            "other side of the wall is untouched"
        );
        let mut g = RgbaImage::from_fn(4, 1, |x, _| Rgba([10 * x as u8, 0, 0, 255]));
        flood_fill(&mut g, 0, 0, BLUE, 15);
        assert_eq!(*g.get_pixel(1, 0), BLUE);
        assert_ne!(*g.get_pixel(3, 0), BLUE);
    }

    #[test]
    fn each_tool_shows_only_the_settings_it_uses() {
        assert_eq!(
            Tool::Pencil.options(),
            ToolOptions {
                color: true,
                width: true,
                ..Default::default()
            }
        );
        assert!(
            Tool::Rect.options().filled
                && Tool::Ellipse.options().filled
                && !Tool::Line.options().filled
        );
        assert!(Tool::Fill.options().tolerance && !Tool::Pencil.options().tolerance);
        assert!(Tool::Eraser.options().background && !Tool::Eraser.options().color);
        assert!(Tool::Arrow.options().arrow_heads && !Tool::Line.options().arrow_heads);
        let m = Tool::Measure.options();
        assert!(!(m.color || m.background || m.width || m.filled || m.tolerance));
    }

    #[test]
    fn arrow_gradient_clone_replace_straighten_measure() {
        let white = Rgba([255, 255, 255, 255]);
        let mut img = RgbaImage::from_pixel(60, 40, white);
        draw_arrow(&mut img, (5.0, 20.0), (55.0, 20.0), 2, (false, true), RED);
        assert_eq!(*img.get_pixel(30, 20), RED);
        // the head at the end is wider than the line, nothing at the start
        assert_eq!(*img.get_pixel(46, 17), RED);
        assert_eq!(*img.get_pixel(8, 17), white);
        // the tip is pointed: just before it the head is only a pixel wide, even with a thick pen
        let mut thick = RgbaImage::from_pixel(80, 40, white);
        draw_arrow(&mut thick, (5.0, 20.0), (70.0, 20.0), 8, (false, true), RED);
        assert_eq!(*thick.get_pixel(69, 20), RED);
        assert_eq!(
            *thick.get_pixel(69, 17),
            white,
            "no round cap around the tip"
        );
        assert_eq!(*thick.get_pixel(69, 23), white);
        assert_eq!(*thick.get_pixel(50, 20), RED, "the shaft is still there");
        let mut both = RgbaImage::from_pixel(60, 40, white);
        draw_arrow(&mut both, (5.0, 20.0), (55.0, 20.0), 2, (true, true), RED);
        assert_eq!(*both.get_pixel(14, 17), RED);
        // gradient from the left (red) to the right (blue)
        let mut g = RgbaImage::from_pixel(100, 10, white);
        linear_gradient(
            &mut g,
            (0, 0, 100, 10),
            (0.0, 5.0),
            (100.0, 5.0),
            [255, 0, 0],
            [0, 0, 255],
        );
        assert!(g.get_pixel(1, 5)[0] > 240 && g.get_pixel(98, 5)[2] > 240);
        assert!((g.get_pixel(50, 5)[0] as i32 - 127).abs() < 6);
        // only inside the region
        let mut r = RgbaImage::from_pixel(20, 20, white);
        linear_gradient(
            &mut r,
            (5, 5, 5, 5),
            (5.0, 5.0),
            (10.0, 5.0),
            [0, 0, 0],
            [0, 0, 0],
        );
        assert_eq!(*r.get_pixel(2, 2), white);
        assert_eq!(*r.get_pixel(7, 7), Rgba([0, 0, 0, 255]));
        // clone: copy the red dot at (5, 5) to (15, 5)
        let mut c = RgbaImage::from_pixel(30, 12, white);
        c.put_pixel(5, 5, RED);
        clone_stroke(&mut c, &[(15.0, 5.0)], 3, (-10.0, 0.0));
        assert_eq!(*c.get_pixel(15, 5), RED);
        assert_eq!(*c.get_pixel(5, 5), RED);
        // colour replacer
        let mut p = RgbaImage::from_pixel(10, 10, white);
        p.put_pixel(5, 5, RED);
        replace_stroke(
            &mut p,
            &[(0.0, 5.0), (9.0, 5.0)],
            3,
            [255, 255, 255],
            [0, 255, 0],
            0,
        );
        assert_eq!(*p.get_pixel(2, 5), Rgba([0, 255, 0, 255]));
        assert_eq!(*p.get_pixel(5, 5), RED);
        assert_eq!(*p.get_pixel(2, 9), white);
        // straighten: a line that falls to the right by 45 degrees needs a turn of -45 (anticlockwise)
        assert!((straighten_angle((0.0, 0.0), (10.0, 10.0)) + 45.0).abs() < 1e-3);
        assert!((straighten_angle((10.0, 10.0), (0.0, 0.0)) + 45.0).abs() < 1e-3);
        let (len, ang) = measure((0.0, 10.0), (10.0, 0.0));
        assert!((len - 14.1421).abs() < 1e-3 && (ang - 45.0).abs() < 1e-3);
        // transparent filling mixes with what is below
        let mut t = RgbaImage::from_pixel(10, 10, Rgba([0, 0, 0, 255]));
        draw_rect(
            &mut t,
            (2.0, 2.0),
            (8.0, 8.0),
            1,
            true,
            Rgba([255, 255, 255, TRANSP_ALPHA]),
        );
        assert!((t.get_pixel(5, 5)[0] as i32 - 128).abs() <= 1);
    }

    #[test]
    fn a_side_bar_only_widens_the_window_when_the_picture_would_be_covered() {
        let p = std::env::temp_dir().join("boni_room_test.png");
        RgbaImage::from_pixel(160, 120, RED).save(&p).unwrap();
        let mut app = crate::App::with_settings(
            eframe::egui::Context::default(),
            crate::Settings::default(),
            None,
            Some(p),
        );
        app.zoom_shown = 100.0;
        app.ppp = 1.0;
        // a 160 px picture in a 600 px wide view: a 120 px bar fits beside it
        assert_eq!(app.room_needed(600.0 - 120.0, 120.0), 0.0);
        // the picture would be 30 px under the bar: grow by that much
        assert_eq!(app.room_needed(130.0, 120.0), 30.0);
        // never more than the bar's width
        assert_eq!(app.room_needed(10.0, 120.0), 120.0);
    }

    #[test]
    fn effects_bar_follows_the_picture_and_cancelling_does_not_bring_the_old_one_back() {
        let dir = std::env::temp_dir().join("boni_follow_test");
        std::fs::create_dir_all(&dir).unwrap();
        let (pa, pb) = (dir.join("a.png"), dir.join("b.png"));
        RgbaImage::from_pixel(20, 20, RED).save(&pa).unwrap();
        RgbaImage::from_pixel(30, 10, BLUE).save(&pb).unwrap();
        let ctx = eframe::egui::Context::default();
        let mut app =
            crate::App::with_settings(ctx.clone(), crate::Settings::default(), None, Some(pa));
        app.do_img_action(&ctx, crate::Action::EffectsBrowser);
        assert!(app.fx_open());
        app.sync_dialog_with_picture(); // (every frame does this: the bar remembers its picture)
        app.open_path(&pb); // next picture while the bar is open
        app.sync_dialog_with_picture();
        assert!(app.fx_open(), "the bar stays open");
        let shown = app.doc.as_ref().unwrap().img.dimensions();
        assert_eq!(shown, (30, 10), "the new picture is shown");
        // cancel the bar: the new picture stays
        if let crate::Dialog::Img(d) = std::mem::replace(&mut app.dialog, crate::Dialog::None) {
            let base = d.base().unwrap().clone();
            assert_eq!(
                base.dimensions(),
                (30, 10),
                "the bar works on the new picture"
            );
            app.finish_preview(base, false);
        }
        assert_eq!(app.doc.as_ref().unwrap().img.dimensions(), (30, 10));
    }

    #[test]
    fn eraser_paints_with_the_background_colour() {
        let p = std::env::temp_dir().join("boni_eraser_test.png");
        RgbaImage::from_pixel(20, 20, RED).save(&p).unwrap();
        let mut app = crate::App::with_settings(
            eframe::egui::Context::default(),
            crate::Settings::default(),
            None,
            Some(p),
        );
        app.paint.tool = Tool::Eraser;
        app.paint.bg = [0, 0, 255];
        app.paint.width = 4;
        let a = eframe::egui::pos2(2.0, 10.0);
        let b = eframe::egui::pos2(18.0, 10.0);
        app.paint_pts = vec![a, b];
        app.commit_paint(a, b);
        let img = &app.doc.as_ref().unwrap().img;
        assert_eq!(*img.get_pixel(10, 10), BLUE);
        assert_eq!(*img.get_pixel(10, 2), RED);
    }
}
