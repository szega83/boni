//! Regression checks for Cartoonize, Digital Paint, outlines and colour quantization.

use super::*;

#[test]
fn cartoonize_makes_flat_colours_and_dark_outlines_and_keeps_the_size() {
    // two coloured halves with a noisy texture
    let img = RgbaImage::from_fn(60, 40, |x, y| {
        let n = ((x * 7 + y * 13) % 9) as u8;
        if x < 30 {
            Rgba([200 + n, 60 + n, 50, 255])
        } else {
            Rgba([40 + n, 90 + n, 200, 255])
        }
    });
    let out = cartoonize(&img, &CartoonParams::default());
    assert_eq!(out.dimensions(), img.dimensions());
    // flat surfaces: inside a surface the texture is gone (the mean step from pixel to pixel is far smaller)
    let rough = |i: &RgbaImage| -> f32 {
        let mut sum = 0.0;
        for y in 5..35 {
            for x in 5..24 {
                sum += (i.get_pixel(x, y)[0] as f32 - i.get_pixel(x + 1, y)[0] as f32).abs();
            }
        }
        sum / (30.0 * 19.0)
    };
    assert!(
        rough(&out) < rough(&img) / 3.0,
        "{} {}",
        rough(&out),
        rough(&img)
    );
    // a dark line sits on the border between the halves, none inside the surfaces
    let none = cartoonize(
        &img,
        &CartoonParams {
            outline: 0,
            ..Default::default()
        },
    );
    let sum = |i: &RgbaImage, x: u32, y: u32| {
        i.get_pixel(x, y)[0] as i32 + i.get_pixel(x, y)[1] as i32 + i.get_pixel(x, y)[2] as i32
    };
    assert!(
        (27..33).any(|x| sum(&out, x, 20) < sum(&none, x, 20) * 2 / 3),
        "no line on the border"
    );
    assert_eq!(
        (sum(&out, 10, 20), sum(&out, 50, 20)),
        (sum(&none, 10, 20), sum(&none, 50, 20)),
        "ink inside a surface"
    );
    // more outline = more darkening; outline 0 changes nothing; a flat picture gets no lines
    let ink = |o: i32| -> i64 {
        let c = cartoonize(
            &img,
            &CartoonParams {
                outline: o,
                ..Default::default()
            },
        );
        c.pixels()
            .zip(none.pixels())
            .map(|(a, b)| {
                (b[0] as i64 + b[1] as i64 + b[2] as i64)
                    - (a[0] as i64 + a[1] as i64 + a[2] as i64)
            })
            .sum()
    };
    assert!(
        ink(100) > ink(35) && ink(35) > ink(10) && ink(10) > 0,
        "{} {} {}",
        ink(100),
        ink(35),
        ink(10)
    );
    assert_eq!(ink(0), 0);
    let flatpic = flat(20, 20, 128);
    let f = cartoonize(&flatpic, &CartoonParams::default());
    assert!(
        f.pixels().all(|q| q == f.get_pixel(0, 0)),
        "a flat picture got lines"
    );
    // the alpha channel is kept
    let mut a = flat(10, 10, 100);
    a.put_pixel(3, 3, Rgba([100, 100, 100, 40]));
    assert_eq!(
        cartoonize(&a, &CartoonParams::default()).get_pixel(3, 3)[3],
        40
    );
}

#[test]
fn xdog_ink_is_continuous_weighs_lines_by_structure_size_and_ignores_noise() {
    // a big step edge (heavy line), a 1 px dark line (thin line), and noise
    let img = RgbaImage::from_fn(240, 100, |x, y| {
        let n = (((x * 29 + y * 71) ^ (x * y)) % 7) as i32 - 3;
        let mut v = if x < 100 { 60 } else { 200 };
        if x == 170 {
            v = 90
        }
        Rgba(
            [(v + n).clamp(0, 255) as u8; 3]
                .map(|c| c)
                .into_iter()
                .chain([255])
                .collect::<Vec<u8>>()
                .try_into()
                .unwrap(),
        )
    });
    let ink = xdog_ink(&img, 50);
    let width = |x0: usize, x1: usize| -> f32 {
        (20..80)
            .map(|y| (x0..x1).map(|x| ink[y * 240 + x]).sum::<f32>())
            .sum::<f32>()
            / 60.0
    };
    let heavy = width(90, 112);
    let thin = width(162, 178);
    assert!(heavy > 1.0 && thin > 0.5, "{heavy} {thin}");
    assert!(
        heavy > thin * 1.3,
        "silhouette line {heavy} must be heavier than a thin line {thin}"
    );
    // continuous ink: values between 0 and 1 occur
    assert!(ink.iter().any(|v| *v > 0.05 && *v < 0.95));
    // flat noise: no ink
    assert!(width(10, 60) < 0.5 && width(190, 235) < 0.5);
    // setting 0 = none
    assert!(xdog_ink(&img, 0).iter().all(|v| *v == 0.0));
}

#[test]
fn ink_strength_rises_with_the_setting_and_darkening_keeps_the_colour_character() {
    assert_eq!(ink_strength(0), 0.0);
    let s: Vec<f32> = [10, 15, 35, 65, 100]
        .iter()
        .map(|o| ink_strength(*o))
        .collect();
    assert!(
        s.windows(2).all(|p| p[0] < p[1]) && s[1] > 0.15 && s[2] > 0.45 && s[4] > 0.97,
        "{s:?}"
    );
    // proportional darkening: a yellow stays yellowish (hue kept), just darker
    let mut c = RgbaImage::from_pixel(2, 1, Rgba([250, 200, 20, 255]));
    darken_with_ink(&mut c, &[0.5, 0.0], 1.0);
    let (dark, same) = (c.get_pixel(0, 0), c.get_pixel(1, 0));
    assert_eq!(*same, Rgba([250, 200, 20, 255]), "no ink, no change");
    assert!(
        dark[0] < 200 && dark[0] > dark[2] && dark[1] > dark[2],
        "{dark:?}"
    );
    // full coverage at full strength is nearly black
    darken_with_ink(&mut c, &[1.0, 1.0], 1.0);
    assert!(c.get_pixel(1, 0)[0] < 30 && c.get_pixel(1, 0)[1] < 30);
}

fn fnv(img: &RgbaImage) -> u64 {
    img.as_raw().iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x100000001b3)
    })
}

fn painting_test_picture() -> RgbaImage {
    RgbaImage::from_fn(96, 72, |x, y| {
        let n = ((x * 31 + y * 17) % 13) as u8;
        let (r, g, b) = if x < 48 {
            (200u8.saturating_sub(n), 90 + n, 60)
        } else {
            (50 + n, 120, 200u8.saturating_sub(n * 2))
        };
        Rgba([
            r.saturating_add((y / 3) as u8),
            g,
            b,
            if (x + y) % 41 == 0 { 120 } else { 255 },
        ])
    })
}

/// Digital Paint must stay what it was: a fixed picture gives a fixed result (checksum recorded when the effect was made).
#[test]
fn digital_paint_result_is_pinned() {
    let img = painting_test_picture();
    assert_eq!(fnv(&digital_paint(&img, 5, 8)), 15776237197474771653);
}

/// Digital Paint never touches the outline code: its source (and the shared colour layer's) does not mention it.
#[test]
fn digital_paint_does_not_use_the_outline_branch() {
    let src = include_str!("cartoon.rs").replace("\r\n", "\n");
    let body = |name: &str| -> String {
        let i = src.find(name).unwrap_or_else(|| panic!("{name} not found"));
        let rest = &src[i..];
        rest[..rest.find("\n}\n").unwrap()].to_string()
    };
    for f in ["pub fn digital_paint(", "fn colour_layer("] {
        let b = body(f);
        for forbidden in [
            "xdog",
            "outline_strength",
            "darken_with_ink",
            "ink_strength",
            "OutlineMethod",
            "structure_edges",
        ] {
            assert!(!b.contains(forbidden), "{f} uses {forbidden}");
        }
    }
}

#[test]
fn digital_paint_equals_cartoonize_without_outlines() {
    let img = RgbaImage::from_fn(90, 70, |x, y| {
        Rgba([
            (x * 3) as u8,
            (y * 4) as u8,
            ((x * y) % 200) as u8,
            if x == 5 && y == 5 { 77 } else { 255 },
        ])
    });
    for (s, l) in [(5, 8), (0, 4), (10, 12), (2, 6)] {
        let dp = digital_paint(&img, s, l);
        let ct = cartoonize(
            &img,
            &CartoonParams {
                smoothing: s,
                levels: l,
                outline: 0,
            },
        );
        assert_eq!(dp, ct, "s {s} cl {l}");
    }
    assert_eq!(
        digital_paint(&img, 5, 8).get_pixel(5, 5)[3],
        77,
        "alpha kept"
    );
    // the levels are limited to 4 - 12
    assert_eq!(digital_paint(&img, 3, 99), digital_paint(&img, 3, 12));
    assert_eq!(digital_paint(&img, 3, 1), digital_paint(&img, 3, 4));
    // the effect is in the list: below Oil Paint, with its two sliders
    let artistic = CATEGORIES.iter().find(|(g, _)| *g == "Artistic").unwrap().1;
    assert_eq!(artistic[0], 6);
    assert_eq!(artistic[1], 49);
    assert_eq!(
        (amount_range(49), second_range(49)),
        (Some((0, 10, 5)), Some((4, 12, 8)))
    );
    assert_eq!(slider_names(49), ("Smoothing", "Colour levels"));
}

#[test]
fn outlines_zero_leaves_the_colour_image_untouched_for_both_methods() {
    let img = RgbaImage::from_fn(50, 40, |x, y| {
        Rgba([(x * 5) as u8, (y * 6) as u8, ((x + y) * 3) as u8, 255])
    });
    let mut t = CartoonParams {
        smoothing: 3,
        levels: 8,
        outline: 0,
    }
    .tuning();
    t.method = OutlineMethod::Contour;
    let none = cartoonize_with(&img, &t);
    for method in [OutlineMethod::Xdog, OutlineMethod::Combined] {
        t.method = method;
        assert_eq!(
            none,
            cartoonize_with(&img, &t),
            "colour differs at outlines 0"
        );
    }
}

#[test]
fn combined_outlines_draw_structure_stronger_than_fine_detail_and_scale_with_the_picture() {
    // a big dark shape on a light ground (structure) with a short thin mark (fine detail)
    let build = |k: u32| {
        RgbaImage::from_fn(320 * k, 240 * k, |x, y| {
            // (coordinates of a 160 x 120 picture; the real picture is twice that, times k)
            let (fx, fy) = (x as f32 / (2 * k) as f32, y as f32 / (2 * k) as f32);
            let in_shape = (40.0..120.0).contains(&fx) && (20.0..100.0).contains(&fy);
            let thin = fx > 135.0 && fx < 135.0 + 0.8 && (53.0..55.0).contains(&fy);
            let v = if in_shape {
                70
            } else if thin {
                120
            } else {
                205
            };
            Rgba([v, v, v, 255])
        })
    };
    let peak = |m: &[f32], w: usize, x0: usize, x1: usize| {
        (0..m.len() / w)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .map(|(x, y)| m[y * w + x])
            .fold(0.0f32, f32::max)
    };
    let mut widths = Vec::new();
    for k in [2u32, 3, 4] {
        let img = build(k);
        let w = img.width() as usize;
        let kk = 2 * k as usize;
        let ink = combined_ink(&img, 60);
        let edge = peak(&ink, w, 36 * kk, 44 * kk);
        let thin = peak(&ink, w, 130 * kk, 142 * kk);
        assert!(
            edge > 0.5,
            "the silhouette is drawn clearly at scale {k}: {edge}"
        );
        assert!(
            thin <= edge * 0.6,
            "the fine detail stays lighter than the structure at scale {k}: {thin} vs {edge}"
        );
        // the line is about as wide, in proportion to the picture, at every resolution
        let width = (0..w)
            .filter(|&x| ink[60 * kk * w + x] > 0.3 && x < 80 * kk)
            .count() as f32
            / img.height() as f32;
        widths.push(width);
    }
    let (lo, hi) = (
        widths.iter().cloned().fold(f32::MAX, f32::min),
        widths.iter().cloned().fold(0.0, f32::max),
    );
    assert!(
        lo > 0.0 && hi <= lo * 1.8,
        "line widths relative to the picture differ: {widths:?}"
    );
    // the structural mask alone is not fooled by the thin line
    let s = structural_contours(&build(2), 60);
    assert!(peak(&s, 640, 520, 568) < 0.2);
}

#[test]
fn combined_outlines_follow_the_slider_as_one_strength() {
    let img = RgbaImage::from_fn(120, 90, |x, y| {
        let v = if (30..90).contains(&x) && (20..70).contains(&y) {
            60
        } else {
            200
        };
        Rgba([v, v, v, 255])
    });
    let total = |o: i32| combined_ink(&img, o).iter().sum::<f32>();
    assert_eq!(total(0), 0.0);
    let (a, b, c) = (total(15), total(50), total(100));
    assert!(a > 0.0 && a < b && b < c, "{a} {b} {c}");
}

#[test]
fn outlines_follow_structure_and_ignore_texture() {
    // a clear vertical step edge with a noisy texture on both sides
    let noisy = RgbaImage::from_fn(120, 80, |x, y| {
        let n = (((x * 37 + y * 91) ^ (x * y)) % 23) as i32 - 11;
        let base = if x < 60 { 70 } else { 180 };
        let v = (base + n).clamp(0, 255) as u8;
        Rgba([v, v, v, 255])
    });
    let m = outline_strength(&noisy, 35);
    let on = |x0: usize, x1: usize| {
        (0..80)
            .map(|y| (x0..x1).filter(|&x| m[y * 120 + x] > 0.3).count())
            .sum::<usize>()
    };
    // a coherent line on the step (in most rows), almost nothing elsewhere
    assert!(
        (0..80)
            .filter(|&y| (56..64).any(|x| m[y * 120 + x] > 0.3))
            .count()
            > 65,
        "the step edge is not drawn"
    );
    assert!(
        on(0, 52) + on(68, 120) < 40,
        "texture was outlined: {}",
        on(0, 52) + on(68, 120)
    );
    // strokes are connected: the line pixels near the edge form (almost) one piece
    let mut flat_img = RgbaImage::from_pixel(60, 40, Rgba([100, 100, 100, 255]));
    assert!(outline_strength(&flat_img, 80).iter().all(|v| *v == 0.0));
    // outlines = 0 draws nothing, more outlines draw at least as much
    assert!(outline_strength(&noisy, 0).iter().all(|v| *v == 0.0));
    let sum = |o: i32| outline_strength(&noisy, o).iter().sum::<f32>();
    assert!(
        sum(100) >= sum(35) && sum(35) >= sum(10),
        "{} {} {}",
        sum(100),
        sum(35),
        sum(10)
    );
    flat_img.put_pixel(5, 5, Rgba([255, 255, 255, 255]));
    assert!(
        outline_strength(&flat_img, 35).iter().all(|v| *v == 0.0),
        "a single speck must not be outlined"
    );
}

#[test]
fn a_thin_bright_strand_gets_no_double_contour_but_a_dark_line_stays() {
    // moderate contrast: a 2 px bright strand and, on the other half, a 2 px dark line
    let img = RgbaImage::from_fn(160, 60, |x, _| {
        let strand = (x == 40 || x == 41) || (x == 120 || x == 121);
        let v = if x < 80 {
            if strand { 150 } else { 110 }
        } else if strand {
            25
        } else {
            110
        };
        Rgba([v, v, v, 255])
    });
    for setting in [35, 100] {
        let m = outline_strength(&img, setting);
        let lines = |x0: usize, x1: usize| {
            (0..60)
                .filter(|&y| (x0..x1).any(|x| m[y * 160 + x] > 0.3))
                .count()
        };
        assert!(
            lines(30, 52) < 20,
            "the bright strand was drawn twice at {setting}: {}",
            lines(30, 52)
        );
        assert!(
            lines(110, 132) > 40,
            "the dark line vanished at {setting}: {}",
            lines(110, 132)
        );
    }
}

#[test]
fn oklab_round_trips_and_out_of_gamut_colours_keep_their_hue() {
    for rgb in [
        [0u8, 0, 0],
        [255, 255, 255],
        [200, 70, 60],
        [40, 90, 200],
        [128, 128, 128],
        [233, 190, 160],
    ] {
        let lab = rgb_to_oklab(rgb[0], rgb[1], rgb[2]);
        let back = oklab_to_rgb(lab);
        for c in 0..3 {
            assert!(
                (back[c] as i32 - rgb[c] as i32).abs() <= 1,
                "{rgb:?} -> {back:?}"
            );
        }
    }
    // a lightness change of a saturated colour that leaves the gamut: the hue angle stays (chroma is reduced)
    let lab = rgb_to_oklab(250, 20, 20);
    let out = oklab_to_rgb([0.85, lab[1], lab[2]]);
    let lab2 = rgb_to_oklab(out[0], out[1], out[2]);
    let hue = |l: [f32; 3]| l[2].atan2(l[1]).to_degrees();
    assert!(
        (hue(lab) - hue(lab2)).abs() < 4.0,
        "{} {}",
        hue(lab),
        hue(lab2)
    );
    assert!(lab2[1].hypot(lab2[2]) <= lab[1].hypot(lab[2]) + 0.01);
}

#[test]
fn soft_levels_sit_on_the_shades_and_step_smoothly_between_them() {
    let n = 5;
    // on a shade
    for k in 0..n {
        assert!(
            (soft_level(k as f32 / (n - 1) as f32, n) - k as f32 / (n - 1) as f32).abs() < 1e-6
        );
    }
    // a plateau: values a little off a shade stay on it
    assert!((soft_level(0.25 + 0.04, n) - 0.25).abs() < 1e-6);
    // between two shades it passes the middle at the middle and is monotonic without jumps
    assert!((soft_level(0.125, n) - 0.125).abs() < 1e-6);
    let mut prev = 0.0;
    for i in 0..=1000 {
        let v = soft_level(i as f32 / 1000.0, n);
        assert!(v >= prev - 1e-6 && v - prev < 0.01, "jump at {i}");
        prev = v;
    }
    assert_eq!(soft_level(1.0, n), 1.0);
    assert_eq!(soft_level(0.0, n), 0.0);
}

#[test]
fn lightness_quantizing_keeps_colours_natural() {
    // a skin-tone gradient: the hue (OKLab angle) and chroma stay, only the lightness is put on shades
    let img = RgbaImage::from_fn(64, 1, |x, _| {
        Rgba([
            (150 + x) as u8,
            (110 + x / 2) as u8,
            (90 + x / 3) as u8,
            255,
        ])
    });
    let q = quantize_lightness(&img, 6, 1.0);
    for x in 0..64 {
        let (a, b) = (img.get_pixel(x, 0), q.get_pixel(x, 0));
        let (la, lb) = (
            rgb_to_oklab(a[0], a[1], a[2]),
            rgb_to_oklab(b[0], b[1], b[2]),
        );
        let hue = |l: [f32; 3]| l[2].atan2(l[1]).to_degrees();
        assert!(
            (hue(la) - hue(lb)).abs() < 3.0,
            "x {x}: {} {}",
            hue(la),
            hue(lb)
        );
        assert!((la[1].hypot(la[2]) - lb[1].hypot(lb[2])).abs() < 0.02);
    }
    // few distinct lightness values remain, the more levels the more of them
    // (the shades are the plateaus: grey values that many pixels of a ramp share)
    let plateaus = |n: i32| {
        let q = quantize_lightness(
            &RgbaImage::from_fn(256, 1, |x, _| Rgba([x as u8, x as u8, x as u8, 255])),
            n,
            1.0,
        );
        let mut count = std::collections::HashMap::new();
        for p in q.pixels() {
            *count.entry(p[0]).or_insert(0) += 1;
        }
        count.values().filter(|c| **c >= 3).count()
    };
    assert!(
        (3..=5).contains(&plateaus(4)) && (7..=9).contains(&plateaus(8)) && plateaus(32) > 20,
        "{} {} {}",
        plateaus(4),
        plateaus(8),
        plateaus(32)
    );
    // black and white stay black and white
    let bw = quantize_lightness(
        &RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        }),
        3,
        1.0,
    );
    assert_eq!((bw.get_pixel(0, 0)[0], bw.get_pixel(1, 0)[0]), (0, 255));
}

#[test]
fn smoothing_zero_skips_the_smoothing() {
    let img = RgbaImage::from_fn(30, 30, |x, y| {
        Rgba([(x * 8) as u8, (y * 8) as u8, ((x + y) * 4) as u8, 255])
    });
    let mut none = CartoonParams {
        smoothing: 0,
        levels: 32,
        outline: 0,
    }
    .tuning();
    assert_eq!(none.smooth_iterations, 0);
    none.chroma_gain = 1.0;
    let out = cartoonize_with(&img, &none);
    // with 32 shades and no smoothing, the colours stay close to the original (no blur, no big steps)
    let worst = out
        .pixels()
        .zip(img.pixels())
        .map(|(a, b)| {
            (0..3)
                .map(|c| (a[c] as i32 - b[c] as i32).abs())
                .max()
                .unwrap()
        })
        .max()
        .unwrap();
    assert!(worst < 60, "{worst}");
    assert_eq!(
        CartoonParams {
            smoothing: 5,
            levels: 99,
            outline: 0
        }
        .tuning()
        .levels,
        32
    );
}
