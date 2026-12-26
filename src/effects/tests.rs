//! Tests of the effects.

use super::color_filters::{ca_factor, contrast_table};
use super::smoothing::boxes_for_gauss;
use super::*;
use image::Rgba;

fn flat(w: u32, h: u32, v: u8) -> RgbaImage {
    RgbaImage::from_pixel(w, h, Rgba([v, v, v, 255]))
}

#[path = "cartoon_tests.rs"]
mod cartoon_tests;

#[test]
fn blinds_fade_each_strip_and_keep_the_size() {
    let w = RgbaImage::from_pixel(40, 40, Rgba([200, 200, 200, 255]));
    let v = blinds(&w, true, 4);
    assert_eq!(v.dimensions(), (40, 40));
    assert_eq!(v.get_pixel(0, 5)[0], 0);
    assert!(v.get_pixel(9, 5)[0] > v.get_pixel(5, 5)[0]);
    assert_eq!(v.get_pixel(10, 5)[0], 0); // the next strip starts dark again
    let hz = blinds(&w, false, 4);
    assert_eq!(hz.get_pixel(5, 39)[0], 0); // rows count from the bottom
    assert!(hz.get_pixel(5, 30)[0] > hz.get_pixel(5, 36)[0]);
}

#[test]
fn histogram_effects_widen_a_dull_picture() {
    let mut img = RgbaImage::from_pixel(32, 32, Rgba([100, 100, 100, 255]));
    for x in 0..32 {
        for y in 0..32 {
            let v = 100 + ((x + y) % 20) as u8;
            img.put_pixel(x, y, Rgba([v, v, v, 255]));
        }
    }
    for o in [
        histogram_optimization(&img, 0),
        histogram_equalization(&img, 0),
    ] {
        let (mn, mx) = o
            .pixels()
            .fold((255u8, 0u8), |(a, b), p| (a.min(p[0]), b.max(p[0])));
        assert!(mx - mn > 150, "{mn} {mx}");
    }
    let flat = RgbaImage::from_pixel(4, 4, Rgba([7, 7, 7, 255]));
    assert_eq!(histogram_optimization(&flat, 0), flat);
}

#[test]
fn every_effect_is_in_exactly_one_group_of_the_browser_list() {
    let mut seen = vec![0; NAMES.len() + 1];
    for (_, members) in CATEGORIES {
        for &n in members.iter() {
            seen[n] += 1;
        }
    }
    assert!((1..=NAMES.len()).all(|n| seen[n] == 1), "{seen:?}");
}

#[test]
fn boxes_for_gauss_known_values() {
    assert_eq!(boxes_for_gauss(1.0, 3), vec![1, 1, 3]);
    let s = boxes_for_gauss(5.0, 3);
    assert!(s.iter().all(|w| w % 2 == 1));
}

#[test]
fn blurs_keep_flat_pictures_flat() {
    let f = flat(20, 15, 90);
    assert_eq!(gaussian_blur(&f, 5), f);
    assert_eq!(fast_gaussian_blur(&f, 7), f);
    assert_eq!(oil_paint(&f, 50), f);
    assert_eq!(median(&f, 5), f);
}

#[test]
fn fast_gaussian_matches_the_triangle_formula() {
    // one bright pixel in a dark line: weights (r+1-|k|) / (r+1)^2
    let mut i = RgbaImage::from_pixel(9, 1, Rgba([0, 0, 0, 255]));
    i.put_pixel(4, 0, Rgba([180, 180, 180, 255]));
    let o = fast_gaussian_blur(&i, 2);
    // the vertical pass has a single row: it only repeats it, so the result is the horizontal one
    assert_eq!(o.get_pixel(4, 0)[0], (180 * 3 / 9) as u8);
    assert_eq!(o.get_pixel(3, 0)[0], (180 * 2 / 9) as u8);
    assert_eq!(o.get_pixel(2, 0)[0], (180 / 9) as u8);
    assert_eq!(o.get_pixel(1, 0)[0], 0);
}

#[test]
fn emboss_of_a_flat_picture_is_grey_128() {
    assert!(
        emboss(&flat(6, 6, 200), 60)
            .pixels()
            .all(|p| p[0] == 128 && p[1] == 128 && p[2] == 128)
    );
}

#[test]
fn neon_edge_of_a_flat_picture_is_black_and_finds_steps() {
    assert!(neon_edge(&flat(5, 5, 77), 1).pixels().all(|p| p[0] == 0));
    let mut i = flat(4, 1, 0);
    i.put_pixel(2, 0, Rgba([100, 100, 100, 255]));
    i.put_pixel(3, 0, Rgba([100, 100, 100, 255]));
    let o = neon_edge(&i, 0);
    assert_eq!(o.get_pixel(1, 0)[0], 100); // |0 - 100|
    assert_eq!(o.get_pixel(0, 0)[0], 0);
}

#[test]
fn median_removes_a_lonely_spike() {
    let mut i = flat(7, 7, 50);
    i.put_pixel(3, 3, Rgba([255, 255, 255, 255]));
    assert_eq!(median(&i, 3).get_pixel(3, 3)[0], 50);
}

#[test]
fn pixelize_fills_squares_with_their_centre() {
    let i = RgbaImage::from_fn(8, 8, |x, y| Rgba([(x * 10) as u8, (y * 10) as u8, 0, 255]));
    let o = pixelize(&i, 4);
    // block (0,0): centre (2,2)
    assert_eq!(*o.get_pixel(0, 0), *i.get_pixel(2, 2));
    assert_eq!(*o.get_pixel(3, 3), *i.get_pixel(2, 2));
    // block (4,0) is the last column: the original takes the centre from "width left - 1" = 3, so x = 4 + 1 = 5
    assert_eq!(*o.get_pixel(7, 1), *i.get_pixel(5, 2));
}

#[test]
fn explosion_only_moves_pixels_around() {
    let i = RgbaImage::from_fn(30, 30, |x, y| Rgba([x as u8, y as u8, 7, 255]));
    let o = explosion(&i, 3);
    let mut a: Vec<_> = i.pixels().map(|p| p.0).collect();
    let mut b: Vec<_> = o.pixels().map(|p| p.0).collect();
    a.sort();
    b.sort();
    assert_eq!(a, b);
    assert_ne!(i, o);
}

#[test]
fn unsharp_mask_keeps_flat_areas_and_raises_contrast() {
    let f = flat(9, 9, 100);
    assert_eq!(unsharp_mask(&f, 4), f);
    assert_eq!(unsharp_mask(&f, 0), f);
    let mut i = flat(9, 9, 100);
    i.put_pixel(4, 4, Rgba([150, 150, 150, 255]));
    // a = 1.0: 150 * 2 - 104 (blur = (24 * 100 + 150) / 25 = 102) -> 198
    assert_eq!(
        unsharp_mask(&i, 2).get_pixel(4, 4)[0],
        (150.0 * 2.0 - 102.0) as u8
    );
}

#[test]
fn eye_reduction_greys_only_strong_colours() {
    let mut i = flat(2, 1, 90);
    i.put_pixel(0, 0, Rgba([220, 40, 30, 255])); // red eye
    let o = eye_reduction(&i, EyeColour::Red, 20, 0);
    let g = ((220 * 11 + 40 * 16 + 30 * 5) >> 5) as u8;
    assert_eq!(*o.get_pixel(0, 0), Rgba([g, g, g, 255]));
    assert_eq!(*o.get_pixel(1, 0), *i.get_pixel(1, 0)); // grey stays
    // the green eye filter leaves a red pixel alone
    assert_eq!(eye_reduction(&i, EyeColour::Green, 20, 0), i);
    // yellow: both above 149 and close together
    let mut y = flat(1, 1, 0);
    y.put_pixel(0, 0, Rgba([200, 190, 20, 255]));
    assert_eq!(
        eye_reduction(&y, EyeColour::Yellow, 120, 0).get_pixel(0, 0)[0],
        (((200 * 11 + 190 * 16 + 20 * 5) >> 5) as u8)
    );
    assert_eq!(
        *eye_reduction(&y, EyeColour::Yellow, 20, 0).get_pixel(0, 0),
        Rgba([200, 190, 20, 255])
    );
}

#[test]
fn rain_drops_change_some_pixels_but_not_the_size() {
    let i = RgbaImage::from_fn(120, 90, |x, y| {
        Rgba([(x * 2) as u8, (y * 2) as u8, 90, 255])
    });
    let o = rain_drop(&i);
    assert_eq!(o.dimensions(), i.dimensions());
    assert_ne!(o, i);
}

#[test]
fn button_3d_lights_the_top_left_and_shades_the_bottom_right() {
    let o = button_3d(&flat(40, 40, 100), 6);
    // the middle is untouched
    assert_eq!(o.get_pixel(20, 20)[0], 100);
    // top strip (row 1 from the top): white at 120/255
    assert_eq!(
        o.get_pixel(20, 1)[0],
        ((255 * 0x78 + (255 - 0x78) * 100) >> 8) as u8
    );
    // bottom strip: black at 120/255
    assert_eq!(o.get_pixel(20, 38)[0], (((255 - 0x78) * 100) >> 8) as u8);
    // left strip: white at 65/255; right strip: black at 65/255
    assert_eq!(
        o.get_pixel(1, 20)[0],
        ((255 * 0x41 + (255 - 0x41) * 100) >> 8) as u8
    );
    assert_eq!(o.get_pixel(38, 20)[0], (((255 - 0x41) * 100) >> 8) as u8);
    // a frame wider than half the picture is dropped
    assert_eq!(button_3d(&flat(40, 40, 100), 25), flat(40, 40, 100));
}

#[test]
fn contrast_curve_is_the_identity_at_zero_and_flat_at_minus_127() {
    let t0 = contrast_table(0);
    for i in [0usize, 1, 60, 127, 128, 200, 255] {
        assert!((t0[i] as i32 - i as i32).abs() <= 1, "{i} -> {}", t0[i]);
    }
    let t = contrast_table(-127);
    assert!(t[10] >= 126 && t[10] <= 128 && t[250] >= 127 && t[250] <= 129);
    // stronger contrast darkens the shadows and brightens the lights
    let t60 = contrast_table(60);
    assert!(t60[40] < 40 && t60[215] > 215);
}

#[test]
fn radial_brighten_is_brightest_in_the_middle() {
    let o = radial_brighten(&flat(41, 41, 100), 50, 0);
    assert!(o.get_pixel(20, 20)[0] > 100);
    assert!(o.get_pixel(0, 0)[0] < 100);
}

#[test]
fn fragment_averages_four_shifted_copies() {
    let mut i = flat(9, 9, 0);
    i.put_pixel(4, 4, Rgba([200, 200, 200, 255]));
    let o = fragment(&i, 2);
    // the four pixels two steps away each see the bright pixel once: 200 / 4
    assert_eq!(o.get_pixel(4, 2)[0], 50);
    assert_eq!(o.get_pixel(6, 4)[0], 50);
    assert_eq!(o.get_pixel(4, 4)[0], 0);
}

#[test]
fn twirl_and_swirl_move_pixels_but_keep_the_centre_and_flat_pictures() {
    let f = flat(30, 30, 90);
    assert_eq!(twirl(&f, 40), f);
    assert_eq!(swirl(&f, 40), f);
    let i = RgbaImage::from_fn(40, 30, |x, y| Rgba([(x * 6) as u8, (y * 8) as u8, 5, 255]));
    assert_ne!(twirl(&i, 60), i);
    assert_ne!(swirl(&i, 30), i);
    // twirl keeps the centre pixel (centre = (w / 2, h / 2) counted from the bottom)
    assert_eq!(twirl(&i, 60).get_pixel(20, 14), i.get_pixel(20, 14));
}

#[test]
fn shifts_move_rows_and_columns_and_keep_all_colours_of_a_flat_picture() {
    let f = flat(30, 20, 77);
    assert_eq!(horizontal_shift(&f, 10), f);
    assert_eq!(vertical_shift(&f, 10), f);
    // a picture whose rows differ: every output row is the same row, shifted
    let i = RgbaImage::from_fn(40, 6, |x, y| Rgba([(x * 5) as u8, y as u8 * 30, 9, 255]));
    let o = horizontal_shift(&i, 30);
    for y in 0..6u32 {
        assert_eq!(o.get_pixel(0, y)[1], i.get_pixel(0, y)[1]);
    }
    assert_ne!(o, i);
    let j = RgbaImage::from_fn(6, 40, |x, y| Rgba([x as u8 * 30, (y * 5) as u8, 9, 255]));
    let v = vertical_shift(&j, 30);
    for x in 0..6u32 {
        assert_eq!(v.get_pixel(x, 0)[0], j.get_pixel(x, 0)[0]);
    }
}

#[test]
fn chromatic_aberration_keeps_blue_and_the_centre_and_flat_pictures() {
    assert_eq!(
        chromatic_aberration(&flat(21, 21, 90), 40, 40),
        flat(21, 21, 90)
    );
    assert_eq!(
        chromatic_aberration(&flat(21, 21, 90), 0, 0),
        flat(21, 21, 90)
    );
    let i = RgbaImage::from_fn(60, 40, |x, y| {
        Rgba([(x * 4) as u8, (y * 6) as u8, (x * y % 200) as u8, 255])
    });
    let o = chromatic_aberration(&i, 100, 60);
    assert!(
        o.pixels()
            .zip(i.pixels())
            .all(|(a, b)| a[2] == b[2] && a[3] == b[3])
    );
    assert_ne!(o, i);
    assert!(ca_factor(10) < 0.0 && ca_factor(0) == 0.0);
}

#[test]
fn radial_and_zoom_blur_leave_flat_pictures_and_the_centre_alone() {
    let f = flat(31, 31, 120);
    assert_eq!(radial_blur(&f, 5), f);
    assert_eq!(zoom_blur(&f, 50), f);
    assert_eq!(radial_blur(&f, 0), f);
    let i = RgbaImage::from_fn(41, 41, |x, y| Rgba([(x * 6) as u8, (y * 6) as u8, 40, 255]));
    let r = radial_blur(&i, 8);
    assert_ne!(r, i);
    // the centre (distance 0) only sees itself
    assert_eq!(r.get_pixel(20, 20), i.get_pixel(20, 20));
    let z = zoom_blur(&i, 80);
    assert_ne!(z, i);
    assert_eq!(z.get_pixel(20, 20), i.get_pixel(20, 20));
}

#[test]
fn rock_relief_and_find_edges() {
    let f = flat(10, 8, 100);
    assert_eq!(rock(&f, 3), f);
    assert!(relief(&f).pixels().all(|p| p[0] == 128));
    assert!(find_edges(&f, 1).pixels().all(|p| p[0] == 255));
    // rock: the neighbour is the pixel above right
    let mut i = flat(4, 4, 100);
    i.put_pixel(2, 1, Rgba([40, 40, 40, 255])); // above right of (1, 2)
    assert_eq!(
        rock(&i, 2).get_pixel(1, 2)[0],
        (100 + (100 - 40) * 2).min(255) as u8
    );
    assert_eq!(rock(&i, 0), i);
}

#[test]
fn fish_eye_keeps_the_outside_and_the_centre() {
    let i = RgbaImage::from_fn(41, 41, |x, y| Rgba([(x * 6) as u8, (y * 6) as u8, 5, 255]));
    let o = fish_eye(&i, 100);
    assert_ne!(o, i);
    assert_eq!(o.get_pixel(0, 0), i.get_pixel(0, 0)); // the corner is outside the circle
    assert_eq!(o.get_pixel(20, 20), i.get_pixel(20, 20));
    assert_ne!(fish_eye(&i, -100), i);
    assert_eq!(fish_eye(&i, 0), i);
}

#[test]
fn stretch_histogram_stretches_each_colour() {
    let i = RgbaImage::from_fn(4, 1, |x, _| {
        Rgba([100 + x as u8 * 10, 50, 200 - x as u8 * 20, 255])
    });
    let o = stretch_histogram(&i);
    assert_eq!(o.get_pixel(0, 0)[0], 0);
    assert_eq!(o.get_pixel(3, 0)[0], 255);
    assert_eq!(o.get_pixel(1, 0)[0], ((10.0f64 * 255.0 / 30.0) + 0.5) as u8);
    assert_eq!(o.get_pixel(2, 0)[1], 50); // a flat plane stays
    assert_eq!(o.get_pixel(0, 0)[2], 255);
    assert_eq!(o.get_pixel(3, 0)[2], 0);
}

#[test]
fn noise_effects() {
    let f = flat(30, 30, 100);
    let n = noise(&f, 50);
    assert!(
        n.pixels()
            .all(|p| (p[0] == 150) as u8 + (p[1] == 150) as u8 + (p[2] == 150) as u8 == 1)
    );
    assert!(
        noise(&f, -200)
            .pixels()
            .all(|p| p.0[..3].iter().filter(|&&v| v == 0).count() == 1)
    );
    let s = white_noise(&flat(100, 100, 10), 50);
    let white = s.pixels().filter(|p| p[0] == 255).count();
    assert!(white > 0 && white < 1500, "{white}"); // about 2 / 50 of 10000 = 400
    assert_eq!(
        white_noise(&flat(10, 10, 10), 1)
            .pixels()
            .filter(|p| p[0] == 255)
            .count(),
        100
    );
}

#[test]
fn waves_polar_and_cylindrical() {
    let f = flat(40, 40, 9);
    assert_eq!(circular_waves(&f, 8), f);
    assert_eq!(cylindrical(&f, 20), f);
    assert_eq!(polar_coordinates(&f), f);
    let i = RgbaImage::from_fn(60, 60, |x, y| Rgba([(x * 4) as u8, (y * 4) as u8, 7, 255]));
    assert_ne!(circular_waves(&i, 8), i);
    assert_eq!(circular_waves(&i, 0), i);
    assert_ne!(polar_coordinates(&i), i);
    let c = cylindrical(&i, 25);
    assert_ne!(c, i);
    // rows keep their own colours (only the sideways position changes)
    assert!(
        c.pixels()
            .enumerate()
            .all(|(n, p)| p[1] == i.get_pixel(0, (n / 60) as u32)[1])
    );
    assert_eq!(cylindrical(&i, 0), i);
}

#[test]
fn colour_effects_39_to_43() {
    // shift colors
    let mut i = flat(2, 1, 0);
    i.put_pixel(0, 0, Rgba([10, 200, 40, 255]));
    assert_eq!(shift_colors(&i, 0), i);
    let full = shift_colors(&i, 255);
    assert_eq!(
        (full.get_pixel(0, 0)[1], full.get_pixel(0, 0)[2]),
        (200, 200)
    );
    let half = shift_colors(&i, 128);
    let nb = ((200 * 128 + 127 * 40) >> 8) as u8;
    let ng = ((200 * 127 + nb as u32 * 128) >> 8) as u8;
    assert_eq!((half.get_pixel(0, 0)[1], half.get_pixel(0, 0)[2]), (ng, nb));
    // metallic: grey out, curve rises over the first band
    let t = metallic_curve(0);
    assert_eq!(t[0], 0);
    assert!(t[30] > t[10] && t[63] > 240);
    assert!(t[100] < t[70]); // second band falls
    assert_eq!(t[255], 0);
    let shifted = metallic_curve(10);
    assert_eq!(shifted[40], t[30]);
    let m = metallic(&flat(3, 3, 30), 0, 1);
    assert!(m.pixels().all(|p| p[0] == p[1] && p[1] == p[2]));
    // gold and ice give coloured results from grey
    let g = metallic(&flat(3, 3, 30), 15, 2);
    let c = g.get_pixel(0, 0);
    assert!(c[0] > c[2], "{c:?}");
    let ice = metallic(&flat(3, 3, 30), 15, 3);
    let d = ice.get_pixel(0, 0);
    assert!(d[2] >= d[0], "{d:?}");
    // colour temperature
    let w = color_temperature(&flat(2, 2, 255), 3000);
    assert_eq!(*w.get_pixel(0, 0), Rgba([255, 180, 107, 255]));
    assert_eq!(
        *color_temperature(&flat(2, 2, 255), 3249).get_pixel(0, 0),
        Rgba([255, 180, 107, 255])
    );
    assert_eq!(
        *color_temperature(&flat(2, 2, 255), 99999).get_pixel(0, 0),
        Rgba([204, 219, 255, 255])
    );
    assert_eq!(
        *color_temperature(&flat(2, 2, 100), 1).get_pixel(0, 0),
        Rgba([100, 21, 0, 255])
    );
}

#[test]
fn tv_blur_smooths_noise_but_keeps_flat_areas() {
    assert_eq!(blur_tv(&flat(10, 10, 120), 2, 20), flat(10, 10, 120));
    let mut i = flat(10, 10, 100);
    i.put_pixel(5, 5, Rgba([200, 200, 200, 255]));
    assert!(blur_tv(&i, 3, 20).get_pixel(5, 5)[0] < 200);
}

/// The effects are spread over all cores; what they make must not depend on how many there are.
#[test]
fn the_result_does_not_depend_on_the_number_of_threads() {
    let img = RgbaImage::from_fn(300, 170, |x, y| {
        let n = (x.wrapping_mul(2654435761) ^ y.wrapping_mul(40503)) >> 7;
        image::Rgba([
            (x / 3) as u8 ^ n as u8,
            (y / 2) as u8,
            ((x + y) / 5) as u8 ^ (n >> 3) as u8,
            if x % 50 == 0 { 0 } else { 255 },
        ])
    });
    let all = |img: &RgbaImage| -> Vec<RgbaImage> {
        let mut out: Vec<RgbaImage> = (1..=49usize)
            .map(|nr| {
                let (a, b) = match (super::amount_range(nr), super::second_range(nr)) {
                    (Some((_, _, a)), Some((_, _, b))) => (a, b),
                    (Some((_, _, a)), None) => (a, 0),
                    _ => (0, 0),
                };
                super::apply(img, nr, a, b).unwrap()
            })
            .collect();
        for outline in [0, 35, 90] {
            out.push(super::cartoonize(
                img,
                &super::CartoonParams {
                    smoothing: 3,
                    levels: 6,
                    outline,
                },
            ));
        }
        out
    };
    let one = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap()
        .install(|| all(&img));
    let many = rayon::ThreadPoolBuilder::new()
        .num_threads(7)
        .build()
        .unwrap()
        .install(|| all(&img));
    for (i, (a, b)) in one.iter().zip(&many).enumerate() {
        assert!(a == b, "effect index {i} differs between 1 and 7 threads");
    }
}
