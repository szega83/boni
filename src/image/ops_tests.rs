//! Tests of the picture operations.

use super::*;

#[cfg(test)]
mod clip_tests {
    #[test]
    fn clipboard_roundtrip() {
        let Ok(mut cb) = arboard::Clipboard::new() else {
            println!("no clipboard here");
            return;
        };
        let img = image::RgbaImage::from_fn(5, 3, |x, y| {
            image::Rgba([x as u8 * 40, y as u8 * 80, 7, 255])
        });
        let ok = cb
            .set_image(arboard::ImageData {
                width: 5,
                height: 3,
                bytes: std::borrow::Cow::Borrowed(img.as_raw()),
            })
            .is_ok();
        if !ok {
            println!("could not set image");
            return;
        }
        let got = cb.get_image().expect("image back");
        assert_eq!((got.width, got.height), (5, 3));
        assert_eq!(got.bytes.as_ref(), img.as_raw().as_slice());
        println!("clipboard round trip ok");
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;

    fn px(v: u8) -> Rgba<u8> {
        Rgba([v, v, v, 255])
    }

    #[test]
    fn drawing_on_transparent_pixels_shows_and_on_opaque_ones_mixes_as_before() {
        // opaque source on a transparent canvas: fully visible
        let base = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 0, 0]));
        let ov = RgbaImage::from_pixel(2, 2, Rgba([200, 100, 50, 255]));
        let out = overlay_image(&base, &ov, 1, 1, 1.0);
        assert_eq!(out.get_pixel(1, 1).0, [200, 100, 50, 255]);
        assert_eq!(out.get_pixel(0, 0).0, [0, 0, 0, 0]);
        // half opacity: the colour stays, the coverage halves
        let half = overlay_image(&base, &ov, 1, 1, 0.5);
        let p = half.get_pixel(1, 1).0;
        assert_eq!(&p[..3], &[200, 100, 50]);
        assert!((127..=128).contains(&p[3]), "{p:?}");
        // opaque destination: the old mix
        let white = RgbaImage::from_pixel(4, 4, Rgba([255, 255, 255, 255]));
        assert_eq!(
            overlay_image(&white, &ov, 0, 0, 0.5).get_pixel(0, 0).0,
            [228, 178, 153, 255]
        );
        let tinted = overlay_color(&base, (0, 0, 4, 4), [10, 20, 30], 1.0);
        assert_eq!(tinted.get_pixel(3, 3).0, [10, 20, 30, 255]);
        // text and its background box
        let mut t = RgbaImage::from_pixel(60, 30, Rgba([0, 0, 0, 0]));
        crate::textdraw::fill_box(&mut t, (2, 2), (10, 10), [255, 0, 0], 1.0);
        assert_eq!(t.get_pixel(5, 5).0, [255, 0, 0, 255]);
        crate::textdraw::draw_text(
            &mut t,
            "Hi",
            (14, 2),
            crate::textdraw::TextStyle {
                size: 20.0,
                font: crate::textdraw::FontChoice::Sans,
                color: [0, 0, 255],
                opacity: 1.0,
                bold: false,
            },
        );
        assert!(
            t.pixels().any(|p| p[3] > 200 && p[2] > 200 && p[0] < 30),
            "the glyphs are visible"
        );
    }

    #[test]
    fn quarter_turns_honour_a_fixed_canvas() {
        // 7 x 3 with a marked pixel in every column of the middle row
        let img = RgbaImage::from_fn(7, 3, |x, y| {
            if y == 1 {
                Rgba([10 + x as u8 * 10, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        });
        let fill = Rgba([0, 0, 255, 255]);
        // expanded: the canvas turns with the picture
        let e = rotate_angle(&img, 90.0, fill, true);
        assert_eq!(e.dimensions(), (3, 7));
        assert_eq!(e.get_pixel(1, 0).0[0], 10, "the left end is now on top");
        // fixed: size and centre stay, what does not fit is clipped, what is not covered gets the fill
        let f = rotate_angle(&img, 90.0, fill, false);
        assert_eq!(f.dimensions(), (7, 3));
        assert_eq!(f.get_pixel(3, 1).0, [40, 0, 0, 255], "centre unchanged");
        assert_eq!(
            (f.get_pixel(3, 0).0[0], f.get_pixel(3, 2).0[0]),
            (30, 50),
            "the marked row now runs top to bottom"
        );
        assert_eq!(f.get_pixel(0, 1).0, fill.0, "outside the turned picture");
        // 270 is the mirror image of 90 about the centre
        let g = rotate_angle(&img, 270.0, fill, false);
        assert_eq!(g.dimensions(), (7, 3));
        assert_eq!(g.get_pixel(3, 1).0, [40, 0, 0, 255]);
        assert_eq!(g.get_pixel(6, 1).0, fill.0);
        // a square canvas is the same either way
        let sq = RgbaImage::from_fn(5, 5, |x, y| Rgba([x as u8 * 40, y as u8 * 40, 0, 255]));
        assert_eq!(rotate_angle(&sq, 90.0, fill, false), rotate_right(&sq));
        assert_eq!(rotate_angle(&sq, 270.0, fill, false), rotate_left(&sq));
    }

    #[test]
    fn auto_crop() {
        let mut img = RgbaImage::from_pixel(10, 8, px(255));
        for y in 2..5 {
            for x in 3..7 {
                img.put_pixel(x, y, px(0));
            }
        }
        assert_eq!(auto_crop_rect(&img, 0), Some((3, 2, 4, 3)));
        img.put_pixel(0, 7, px(250)); // near the border colour
        assert_eq!(auto_crop_rect(&img, 0), Some((0, 2, 7, 6)));
        assert_eq!(
            auto_crop_rect(&img, 10),
            Some((3, 2, 4, 3)),
            "tolerance ignores the near-white pixel"
        );
        assert_eq!(auto_crop_rect(&RgbaImage::from_pixel(4, 4, px(9)), 0), None);
    }

    #[test]
    fn strips_at_the_edges_behave_the_same_in_both_directions() {
        let img = RgbaImage::from_fn(4, 3, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        let f = Rgba([9, 9, 9, 255]);
        // removing nothing, everything and past the end
        assert_eq!(remove_hstrip(&img, 1, 0), img);
        assert_eq!(remove_vstrip(&img, 1, 0), img);
        assert_eq!(
            remove_hstrip(&img, 0, 3),
            img,
            "the last rows are never all removed"
        );
        assert_eq!(remove_vstrip(&img, 0, 4), img);
        assert_eq!(remove_hstrip(&img, 2, 9).dimensions(), (4, 2));
        assert_eq!(remove_vstrip(&img, 3, 9).dimensions(), (3, 3));
        assert_eq!(remove_hstrip(&img, 99, 1), img);
        // inserting at the start, at the end and beyond it
        let top = insert_hstrip(&img, 0, 2, f);
        assert_eq!(
            (top.dimensions(), *top.get_pixel(0, 0), *top.get_pixel(1, 2)),
            ((4, 5), f, *img.get_pixel(1, 0))
        );
        let left = insert_vstrip(&img, 0, 2, f);
        assert_eq!(
            (
                left.dimensions(),
                *left.get_pixel(1, 0),
                *left.get_pixel(2, 1)
            ),
            ((6, 3), f, *img.get_pixel(0, 1))
        );
        let end = insert_vstrip(&img, 99, 1, f);
        assert_eq!(
            (end.dimensions(), *end.get_pixel(4, 2), *end.get_pixel(3, 2)),
            ((5, 3), f, *img.get_pixel(3, 2))
        );
        assert_eq!(remove_vstrip(&insert_vstrip(&img, 2, 3, f), 2, 3), img);
        assert_eq!(remove_hstrip(&insert_hstrip(&img, 1, 2, f), 1, 2), img);
    }

    #[test]
    fn strips() {
        let img = RgbaImage::from_fn(6, 6, |x, y| Rgba([x as u8, y as u8, 0, 255]));
        let r = remove_hstrip(&img, 2, 2);
        assert_eq!(r.dimensions(), (6, 4));
        assert_eq!(r.get_pixel(0, 2)[1], 4, "rows 2 and 3 are gone");
        let v = remove_vstrip(&img, 1, 3);
        assert_eq!(v.dimensions(), (3, 6));
        assert_eq!(v.get_pixel(1, 0)[0], 4);
        let ih = insert_hstrip(&img, 3, 2, px(9));
        assert_eq!(ih.dimensions(), (6, 8));
        assert_eq!(*ih.get_pixel(2, 3), px(9));
        assert_eq!(ih.get_pixel(2, 5)[1], 3);
        let iv = insert_vstrip(&img, 0, 2, px(7));
        assert_eq!(iv.dimensions(), (8, 6));
        assert_eq!(*iv.get_pixel(1, 1), px(7));
        assert_eq!(iv.get_pixel(2, 1)[0], 0);
    }

    #[test]
    fn ratios() {
        assert_eq!(max_ratio_rect(1600, 1000, 1, 1), (300, 0, 1000, 1000));
        assert_eq!(max_ratio_rect(1600, 1000, 16, 9), (0, 50, 1600, 900));
        assert_eq!(max_ratio_rect(1000, 1600, 3, 2), (0, 467, 1000, 666));
    }

    #[test]
    fn sides_and_overlays() {
        let a = RgbaImage::from_pixel(4, 3, px(10));
        let b = RgbaImage::from_pixel(2, 5, px(200));
        let r = append_side(&a, &b, Side::Right, px(0));
        assert_eq!(r.dimensions(), (6, 5));
        assert_eq!(*r.get_pixel(5, 4), px(200));
        assert_eq!(*r.get_pixel(0, 0), px(10));
        let l = append_side(&a, &b, Side::Left, px(0));
        assert_eq!(*l.get_pixel(0, 0), px(200));
        assert_eq!(*l.get_pixel(2, 0), px(10));
        let t = append_side(&a, &b, Side::Top, px(0));
        assert_eq!(t.dimensions(), (4, 8));
        assert_eq!(*t.get_pixel(0, 0), px(200));
        assert_eq!(*t.get_pixel(0, 5), px(10));
        let o = overlay_image(&a, &b, 1, 1, 0.5);
        assert_eq!(o.get_pixel(1, 1)[0], 105);
        assert_eq!(o.get_pixel(0, 0)[0], 10);
        let c = overlay_color(&a, (0, 0, 2, 2), [250, 250, 250], 0.5);
        assert_eq!(c.get_pixel(0, 0)[0], 130);
        assert_eq!(c.get_pixel(3, 2)[0], 10);
    }
}

#[cfg(test)]
mod image_menu_tests {
    use super::*;

    #[test]
    fn swap_colors_reorders_the_channels_and_keeps_alpha() {
        let img = RgbaImage::from_pixel(1, 1, Rgba([10, 20, 30, 77]));
        let got: Vec<[u8; 4]> = (0..5)
            .map(|m| swap_colors(&img, m).get_pixel(0, 0).0)
            .collect();
        assert_eq!(
            got,
            vec![
                [10, 30, 20, 77],
                [30, 20, 10, 77],
                [30, 10, 20, 77],
                [20, 10, 30, 77],
                [20, 30, 10, 77]
            ]
        );
    }

    fn px(v: u8) -> Rgba<u8> {
        Rgba([v, v, v, 255])
    }

    #[test]
    fn rotation() {
        let img = RgbaImage::from_fn(40, 20, |x, y| Rgba([x as u8 * 5, y as u8 * 10, 0, 255]));
        assert_eq!(rotate_angle(&img, 90.0, px(0), true), rotate_right(&img));
        assert_eq!(rotate_angle(&img, -90.0, px(0), true), rotate_left(&img));
        assert_eq!(rotate_angle(&img, 0.0, px(0), true), img);
        let r = rotate_angle(&img, 45.0, Rgba([9, 9, 9, 255]), true);
        assert!(
            r.width() > 40 && r.height() > 20,
            "canvas grows for 45 degrees: {:?}",
            r.dimensions()
        );
        assert_eq!(
            *r.get_pixel(0, 0),
            Rgba([9, 9, 9, 255]),
            "new corners get the fill colour"
        );
        let same = rotate_angle(&img, 10.0, px(0), false);
        assert_eq!(same.dimensions(), (40, 20));
        // clockwise: the top-left corner of the picture moves to the right
        let solid = RgbaImage::from_fn(60, 60, |x, y| {
            if x < 30 && y < 30 {
                Rgba([255, 0, 0, 255])
            } else {
                px(255)
            }
        });
        let c = rotate_angle(&solid, 90.0, px(0), false);
        assert_eq!(c.get_pixel(45, 15)[1], 0, "red corner is now top-right");
    }

    #[test]
    fn frames() {
        let img = RgbaImage::from_pixel(10, 10, px(200));
        let o = add_frame(&img, [2, 3, 4, 5], px(0), true);
        assert_eq!(o.dimensions(), (16, 18));
        assert_eq!(*o.get_pixel(1, 9), px(0));
        assert_eq!(*o.get_pixel(5, 6), px(200));
        let i = add_frame(&img, [1, 1, 1, 1], px(0), false);
        assert_eq!(i.dimensions(), (10, 10));
        assert_eq!(*i.get_pixel(0, 5), px(0));
        assert_eq!(*i.get_pixel(5, 5), px(200));
        assert_eq!(*i.get_pixel(9, 9), px(0));
    }

    #[test]
    fn shapes_and_shadow() {
        let img = RgbaImage::from_pixel(60, 60, px(200));
        let r = apply_shape(&img, ShapeKind::Rounded(20), None);
        assert_eq!(r.get_pixel(0, 0)[3], 0, "rounded corner is cut");
        assert_eq!(r.get_pixel(30, 30)[3], 255);
        assert_eq!(r.get_pixel(30, 0)[3], 255, "edge middle stays");
        let e = apply_shape(&img, ShapeKind::Ellipse, Some(px(0)));
        assert_eq!(*e.get_pixel(0, 0), px(0));
        assert_eq!(*e.get_pixel(30, 30), px(200));
        for k in [ShapeKind::Hexagon, ShapeKind::Star, ShapeKind::Heart] {
            let s = apply_shape(&img, k, None);
            assert_eq!(s.get_pixel(30, 30)[3], 255, "{k:?} contains the centre");
            assert_eq!(s.get_pixel(0, 0)[3], 0, "{k:?} leaves the corner out");
            let covered = s.pixels().filter(|p| p[3] > 128).count();
            assert!(
                covered > 600 && covered < 3400,
                "{k:?} covers a sensible share: {covered}"
            );
        }
        let sh = drop_shadow(
            &RgbaImage::from_pixel(20, 20, px(255)),
            ShadowStyle {
                offset: (6, 6),
                blur: 3,
                color: [0; 3],
                opacity: 0.7,
            },
            None,
        );
        assert!(sh.width() > 20 && sh.height() > 20);
        let (ox, oy) = (6 + 0, 6 + 0);
        let _ = (ox, oy);
        assert!(
            sh.pixels().any(|p| p[3] > 0 && p[0] < 100),
            "there is a dark shadow pixel"
        );
        assert!(
            sh.pixels().any(|p| p[3] == 255 && p[0] == 255),
            "the picture itself is on top"
        );
    }

    #[test]
    fn colours_and_alpha() {
        let img = RgbaImage::from_fn(4, 1, |x, _| Rgba([200 + x as u8, 10, 10, 255]));
        let t = set_transparent(&img, [200, 10, 10], 1);
        assert_eq!(
            (
                t.get_pixel(0, 0)[3],
                t.get_pixel(1, 0)[3],
                t.get_pixel(2, 0)[3]
            ),
            (0, 0, 255)
        );
        assert_eq!(set_opacity(&img, 50).get_pixel(0, 0)[3], 128);
        let r = replace_color(&img, [200, 10, 10], [0, 0, 255], 2, false);
        assert_eq!(*r.get_pixel(0, 0), Rgba([0, 0, 255, 255]));
        assert_eq!(r.get_pixel(3, 0)[0], 203, "outside the tolerance");
        let s = replace_color(&img, [200, 10, 10], [100, 10, 10], 5, true);
        assert_eq!(s.get_pixel(0, 0)[0], 100);
        assert!(
            s.get_pixel(2, 0)[0] > 100 && s.get_pixel(2, 0)[0] < 202,
            "shading is kept"
        );
        let ch = show_channel(&RgbaImage::from_pixel(1, 1, Rgba([10, 20, 30, 40])), 2);
        assert_eq!(*ch.get_pixel(0, 0), Rgba([30, 30, 30, 255]));
        let a = show_channel(&RgbaImage::from_pixel(1, 1, Rgba([10, 20, 30, 40])), 3);
        assert_eq!(a.get_pixel(0, 0)[0], 40);
        let n = negative_channels(
            &RgbaImage::from_pixel(1, 1, Rgba([10, 20, 30, 255])),
            [true, false, true],
        );
        assert_eq!(*n.get_pixel(0, 0), Rgba([245, 20, 225, 255]));
    }

    #[test]
    fn red_eye_and_histogram() {
        let img = RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgba([220, 40, 40, 255])
            } else {
                Rgba([120, 100, 90, 255])
            }
        });
        let r = red_eye(&img);
        assert_eq!(r.get_pixel(0, 0)[0], 40, "red pupil loses its red");
        assert_eq!(
            *r.get_pixel(1, 0),
            *img.get_pixel(1, 0),
            "skin colour is left alone"
        );
        let h = histogram(
            &RgbaImage::from_pixel(10, 10, Rgba([10, 20, 30, 255])),
            None,
        );
        assert_eq!((h[0][10], h[1][20], h[2][30]), (100, 100, 100));
        let st = hist_stats(&h[0]);
        assert_eq!((st.count, st.min, st.max, st.median), (100, 10, 10, 10));
        assert!((st.mean - 10.0).abs() < 1e-9 && st.std_dev < 1e-9);
        let mut two = [0u32; 256];
        two[0] = 50;
        two[100] = 50;
        let s2 = hist_stats(&two);
        assert!(
            (s2.mean - 50.0).abs() < 1e-9 && (s2.std_dev - 50.0).abs() < 1e-9 && s2.median == 0
        );
        let part = histogram(
            &RgbaImage::from_fn(10, 10, |x, _| if x < 5 { px(0) } else { px(255) }),
            Some((0, 0, 5, 10)),
        );
        assert_eq!(part[0][0], 50);
        assert_eq!(part[0][255], 0, "region only");
    }

    #[test]
    fn oversized_results_are_refused_before_anything_is_allocated() {
        // 1920 x 1080 tiled 100 x 100 would need about 77 GiB
        assert!(tile_size(1920, 1080, 100, 100, 0).is_err());
        assert_eq!(tile_size(1920, 1080, 2, 2, 10), Ok((3850, 2170)));
        assert!(
            tile_size(u32::MAX, u32::MAX, 100, 100, u32::MAX).is_err(),
            "no overflow"
        );
        assert_eq!(check_output_size(16384, 16384), Ok((16384, 16384)));
        assert!(check_output_size(16385, 16384).is_err());
        assert!(check_output_size(0, 5).is_err());
        // 12000 x 500 -> 4000 x 20000: 320 MB of picture, but 3.8 GB of working buffer for the filters of the image crate
        assert!(check_resize(12000, 500, 4000, 20000, FilterType::CatmullRom).is_err());
        assert!(check_resize(12000, 500, 4000, 20000, FilterType::Lanczos3).is_ok());
        assert!(check_resize(1920, 1080, 960, 540, FilterType::Triangle).is_ok());
        assert!(panorama_size(&[(u32::MAX, 5), (u32::MAX, 5)], false, 0).is_err());
        assert_eq!(
            panorama_size(&[(100, 50), (80, 60)], false, 2),
            Ok((182, 60))
        );
        assert_eq!(
            panorama_size(&[(100, 50), (80, 60)], true, 2),
            Ok((100, 112))
        );
        let big = RgbaImage::new(2000, 2000);
        assert!(tile_image(&big, 100, 100, 0, Rgba([0, 0, 0, 0])).is_err());
    }

    #[test]
    fn tiles_and_panorama() {
        let img = RgbaImage::from_pixel(4, 3, px(100));
        let t = tile_image(&img, 3, 2, 1, px(0)).unwrap();
        assert_eq!(t.dimensions(), (14, 7));
        assert_eq!(*t.get_pixel(4, 0), px(0), "space between copies");
        assert_eq!(*t.get_pixel(5, 4), px(100));
        let a = RgbaImage::from_pixel(5, 3, px(10));
        let b = RgbaImage::from_pixel(2, 6, px(200));
        let p = panorama(&[a.clone(), b.clone()], false, 2, px(0)).unwrap();
        assert_eq!(p.dimensions(), (9, 6));
        assert_eq!(*p.get_pixel(7, 5), px(200));
        assert_eq!(*p.get_pixel(5, 0), px(0));
        let v = panorama(&[a, b], true, 1, px(0)).unwrap();
        assert_eq!(v.dimensions(), (5, 10));
        assert_eq!(*v.get_pixel(1, 4), px(200));
    }
}

#[cfg(test)]
mod sepia_tests {
    use super::*;

    #[test]
    fn solarize_inverts_the_dark_half() {
        let mut i = RgbaImage::new(1, 1);
        i.put_pixel(0, 0, Rgba([0, 127, 128, 40]));
        assert_eq!(*solarize(&i).get_pixel(0, 0), Rgba([255, 128, 128, 40]));
    }

    #[test]
    fn blur_follows_the_original_formula() {
        // a single bright pixel in a dark 3x3 picture: the centre gets f * 0 + (1 - f) * 200
        let mut i = RgbaImage::from_pixel(3, 3, Rgba([0, 0, 0, 9]));
        i.put_pixel(1, 1, Rgba([200, 100, 40, 9]));
        let o = blur(&i, 33);
        assert_eq!(o.get_pixel(1, 1)[0], (200.0f64 * 0.67) as u8); // 134
        assert_eq!(o.get_pixel(1, 1)[3], 9);
        // neighbours of the centre are border pixels and stay as they were
        assert_eq!(*o.get_pixel(0, 0), Rgba([0, 0, 0, 9]));
        // a flat picture stays flat
        let flat = RgbaImage::from_pixel(5, 5, Rgba([90, 90, 90, 255]));
        assert!(blur(&flat, 50).pixels().all(|p| p[0] == 89 || p[0] == 90));
    }

    #[test]
    fn sepia_follows_the_original_formula() {
        let px = |r, g, b| {
            let mut i = RgbaImage::new(1, 1);
            i.put_pixel(0, 0, Rgba([r, g, b, 77]));
            *sepia(&i).get_pixel(0, 0)
        };
        // black: v = 0 -> (53, 30, 30); the floors lift green and blue to 30
        assert_eq!(px(0, 0, 0), Rgba([53, 30, 30, 77]));
        // white: v = 255 -> everything saturates, blue = 222
        assert_eq!(px(255, 255, 255), Rgba([255, 255, 222, 77]));
        // mid grey 128: v = 128 -> (181, 148, 95)
        assert_eq!(px(128, 128, 128), Rgba([181, 148, 95, 77]));
        // pure red: v = 0.3 * 255 + 0.5 = 77 -> (130, 97, 44)
        assert_eq!(px(255, 0, 0), Rgba([130, 97, 44, 77]));
    }
}
