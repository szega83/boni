//! Tests of `effects_dlg.rs`.

use super::stained_glass::{Corner, MsvcRand, voronoi_cells};
use super::tilt_shift::{contrast_table, tilt_mask, triangle_blur};
use super::*;
use image::{Rgba, RgbaImage};

#[cfg(test)]
mod tests {
    const PINNED_STAINED: (u64, u64, u64) = (
        13621324855961369614,
        12792334970173563306,
        4990240442117838919,
    );
    use super::*;

    fn gradient(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| {
            Rgba([
                (x * 255 / w.max(1)) as u8,
                (y * 255 / h.max(1)) as u8,
                90,
                255,
            ])
        })
    }

    #[test]
    fn msvc_rand_matches_the_c_runtime() {
        // srand(1): the first values of the Microsoft C runtime are 41, 18467, 6334
        let mut r = MsvcRand(1);
        assert_eq!((r.next(), r.next(), r.next()), (41, 18467, 6334));
    }

    #[test]
    fn stained_glass_makes_flat_pieces_and_lines() {
        let img = gradient(120, 90);
        let p = StainedParams {
            size: 20,
            ..Default::default()
        };
        let out = stained_glass(&img, &p);
        assert_eq!(out.dimensions(), img.dimensions());
        // without lines every piece is one flat colour: only a few dozen colours remain
        let nl = stained_glass(
            &img,
            &StainedParams {
                lines: false,
                size: 20,
                ..Default::default()
            },
        );
        let mut colours = std::collections::HashSet::new();
        for q in nl.pixels() {
            colours.insert([q[0], q[1], q[2]]);
        }
        assert!(colours.len() < 60, "{}", colours.len());
        // lines of the line colour exist
        let dark = out
            .pixels()
            .filter(|q| q[0] < 0x30 && q[1] < 0x30 && q[2] < 0x30)
            .count();
        assert!(dark > 50, "{dark}");
        // without lines there is nothing as dark as the lines
        assert!(
            nl.pixels()
                .filter(|q| q[0] < 0x30 && q[1] < 0x30 && q[2] < 0x30)
                .count()
                < dark
        );
        // deterministic
        assert_eq!(out, stained_glass(&img, &p));
    }

    fn checksum(img: &RgbaImage) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        img.as_raw().hash(&mut h);
        h.finish()
    }

    /// Pins the exact pixels (so that a restructuring of the routine can be seen to change nothing).
    #[test]
    fn stained_glass_pixels_are_pinned() {
        let img = gradient(120, 90);
        let with_lines = stained_glass(
            &img,
            &StainedParams {
                size: 20,
                ..Default::default()
            },
        );
        let relaxed = stained_glass(
            &img,
            &StainedParams {
                size: 12,
                relax: true,
                lines: false,
                ..Default::default()
            },
        );
        let random = stained_glass(
            &img,
            &StainedParams {
                size: 15,
                init: false,
                ..Default::default()
            },
        );
        assert_eq!(
            (checksum(&with_lines), checksum(&relaxed), checksum(&random)),
            PINNED_STAINED
        );
    }

    #[test]
    fn voronoi_cells_cover_the_picture() {
        let sites = vec![(10.0, 10.0), (60.0, 20.0), (30.0, 70.0), (80.0, 80.0)];
        let cells = voronoi_cells(&sites, 100.0, 100.0, 30.0);
        let area = |c: &Vec<Corner>| {
            let mut a = 0.0;
            for i in 0..c.len() {
                let (p, q) = (c[i], c[(i + 1) % c.len()]);
                a += p.0 * q.1 - q.0 * p.1;
            }
            a.abs() / 2.0
        };
        let total: f64 = cells.iter().map(area).sum();
        assert!((total - 10000.0).abs() < 1e-6, "{total}");
    }

    #[test]
    fn skew_grows_the_canvas_like_the_plug_in() {
        let img = gradient(100, 50);
        let out = skew_shear(
            &img,
            &SkewParams {
                x: 100,
                y: 0,
                ..Default::default()
            },
        );
        assert_eq!(out.dimensions(), (150, 50)); // + height * 1.0
        let out = skew_shear(
            &img,
            &SkewParams {
                x: 0,
                y: -50,
                ..Default::default()
            },
        );
        assert_eq!(out.dimensions(), (100, 100)); // + width * 0.5
        let out = skew_shear(
            &img,
            &SkewParams {
                x: 100,
                y: 0,
                old_canvas: true,
                ..Default::default()
            },
        );
        assert_eq!(out.dimensions(), (100, 50));
        // the default colour is black: the corner that the shear opens up
        let sk = skew_shear(
            &img,
            &SkewParams {
                x: 100,
                y: 0,
                ..Default::default()
            },
        );
        assert_eq!(*sk.get_pixel(149, 0), Rgba([0, 0, 0, 255]));
        assert_ne!(*sk.get_pixel(75, 25), Rgba([0, 0, 0, 255]));
        // zero shear = the picture itself
        let same = skew_shear(
            &img,
            &SkewParams {
                x: 0,
                y: 0,
                ..Default::default()
            },
        );
        assert_eq!(same.dimensions(), img.dimensions());
        let d: i32 = (0..50)
            .map(|y| (same.get_pixel(40, y)[0] as i32 - img.get_pixel(40, y)[0] as i32).abs())
            .sum();
        assert!(d < 100, "{d}");
    }

    #[test]
    fn triangle_blur_keeps_flat_and_smooths_an_edge() {
        let flat = RgbaImage::from_pixel(30, 20, Rgba([100, 150, 200, 255]));
        let b = triangle_blur(&flat, 4);
        assert!(b.pixels().all(|p| p[0] >= 99 && p[0] <= 100 && p[2] >= 199));
        let mut edge = RgbaImage::from_pixel(40, 10, Rgba([0, 0, 0, 255]));
        for y in 0..10 {
            for x in 20..40 {
                edge.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        let b = triangle_blur(&edge, 5);
        assert!(b.get_pixel(19, 5)[0] > 0 && b.get_pixel(20, 5)[0] < 255);
    }

    #[test]
    fn tilt_shift_keeps_the_focus_band_sharper_than_the_edges() {
        let mut img = RgbaImage::new(60, 60);
        for (x, y, p) in img.enumerate_pixels_mut() {
            let v = if (x / 2 + y / 2) % 2 == 0 { 40 } else { 220 };
            *p = Rgba([v, v, v, 255]);
        }
        let p = TiltParams {
            contrast: 0,
            saturation: 0,
            ..Default::default()
        };
        let out = tilt_shift(&img, &p);
        let contrast_at = |y0: u32| -> i32 {
            let vals: Vec<i32> = (0..60).map(|x| out.get_pixel(x, y0)[0] as i32).collect();
            vals.iter().max().unwrap() - vals.iter().min().unwrap()
        };
        assert!(
            contrast_at(30) > contrast_at(3),
            "{} {}",
            contrast_at(30),
            contrast_at(3)
        );
        // the plug-in's weight formula: the mask value 0 still mixes in 38/256 of the blurred picture
        assert_eq!(tilt_mask(60, 60, 0, 25, 5, 30), 0.0);
        assert_eq!(tilt_mask(60, 60, 0, 25, 5, 0), 255.0);
        // zero contrast and saturation change nothing but the weighting
        let t = contrast_table(0);
        assert!((0..256).all(|i| t[i] as usize == i));
    }

    #[test]
    fn speech_bubble_draws_fill_border_and_tail() {
        let img = RgbaImage::from_pixel(400, 300, Rgba([10, 20, 30, 255]));
        let p = BubbleParams::default();
        let out = speech_bubble(&img, &p, None);
        assert_eq!(out.dimensions(), (400, 300));
        let white = out
            .pixels()
            .filter(|q| q[0] == 255 && q[1] == 255 && q[2] == 255)
            .count();
        let black = out
            .pixels()
            .filter(|q| q[0] == 0 && q[1] == 0 && q[2] == 0)
            .count();
        assert!(white > 10000 && black > 500, "{white} {black}");
        // no tail: fewer changed pixels
        let nt = speech_bubble(
            &img,
            &BubbleParams {
                tail_pos: 0,
                ..p.clone()
            },
            None,
        );
        let changed = |o: &RgbaImage| o.pixels().zip(img.pixels()).filter(|(a, b)| a != b).count();
        assert!(changed(&out) > changed(&nt));
        // with a selection the body takes the selection's rectangle
        let sel = speech_bubble(
            &img,
            &BubbleParams {
                tail_pos: 0,
                shape: 1,
                ..p
            },
            Some((50, 50, 100, 80)),
        );
        assert_eq!(*sel.get_pixel(100, 90), Rgba([255, 255, 255, 255]));
        assert_eq!(*sel.get_pixel(10, 10), Rgba([10, 20, 30, 255]));
    }
}
