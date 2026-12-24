//! The icon the program draws itself (window icon, title bar, Windows .exe icon) must match the icon files made from
//! assets/Boni-icon-centered.svg by assets/make-icons.py.
use crate::logo_raster;

fn file_pixels(size: u32) -> Vec<u8> {
    let path = format!(
        "{}/assets/icons/boni-{size}.png",
        env!("CARGO_MANIFEST_DIR")
    );
    image::open(path).unwrap().to_rgba8().into_raw()
}

/// Mean difference of two pictures, weighting colours by their alpha (invisible pixels have no colour).
fn mean_difference(a: &[u8], b: &[u8]) -> f64 {
    let mut sum = 0.0;
    for (p, q) in a.chunks(4).zip(b.chunks(4)) {
        sum += (p[3] as f64 - q[3] as f64).abs();
        let w = p[3].min(q[3]) as f64 / 255.0;
        for c in 0..3 {
            sum += w * (p[c] as f64 - q[c] as f64).abs();
        }
    }
    sum / (a.len() / 4) as f64
}

#[test]
fn the_drawn_logo_matches_the_icon_files_made_from_the_svg() {
    for size in [16, 32, 64, 256, 1024] {
        let ours = logo_raster::render(size);
        let theirs = file_pixels(size);
        assert_eq!(ours.len(), theirs.len());
        let d = mean_difference(&ours, &theirs);
        assert!(
            d < 2.5,
            "{size} px: mean difference {d:.2} (run assets/make-icons.py if the SVG changed)"
        );
    }
}

#[test]
fn the_logo_is_centred_and_has_a_gap_in_the_right_bar() {
    let size = 980;
    let px = logo_raster::render(size);
    let alpha = |x: u32, y: u32| px[((y * size + x) * 4 + 3) as usize];
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (size, 0, size, 0);
    for y in 0..size {
        for x in 0..size {
            if alpha(x, y) > 127 {
                (min_x, max_x, min_y, max_y) =
                    (min_x.min(x), max_x.max(x), min_y.min(y), max_y.max(y));
            }
        }
    }
    assert!((min_x as i32 - (size - 1 - max_x) as i32).abs() <= 2);
    assert!((min_y as i32 - (size - 1 - max_y) as i32).abs() <= 2);
    // the right bar is cut between y = 452.6 and 527.4: its centre column (x = 700 at the gap) is empty there
    assert_eq!(alpha(700, 490), 0);
    assert_eq!(alpha(700, 300), 255);
    assert_eq!(alpha(550, 700), 255);
}
