// The program's icon: the Boni logo (assets/Boni-icon-centered.svg), drawn as a picture of any size.
// This file is also included by build.rs (to make the Windows icon), so it must not use anything but std.
// The shapes are the paths of the SVG with its group transform (translate(3 -22)) applied, in the 980 x 980 view box.

/// Side of the SVG's view box.
#[allow(dead_code)]
pub const VIEW_BOX: f64 = 980.0;
/// The logo's outline inside the view box: left, top, right, bottom (the SVG centres it: 24.7 + 955.3 = 155.6 + 824.4 = 980).
#[allow(dead_code)]
pub const BOUNDS: [f64; 4] = [24.7, 155.6, 955.3, 824.4];
const SAMPLES_PER_AXIS: u32 = 8;

type Shape = ([(f64, f64); 4], [u8; 3]);
/// Left bar (dark blue), then the right bar in two parts with the gap between them (light blue).
#[allow(dead_code)]
pub const SHAPES: [Shape; 3] = [
    (
        [
            (259.0, 155.6),
            (564.8, 155.6),
            (330.5, 824.4),
            (24.7, 824.4),
        ],
        [0x23, 0x66, 0xda],
    ),
    (
        [
            (649.5, 155.6),
            (955.3, 155.6),
            (851.251, 452.6),
            (545.451, 452.6),
        ],
        [0x45, 0x8b, 0xf0],
    ),
    (
        [
            (519.249, 527.4),
            (825.049, 527.4),
            (721.0, 824.4),
            (415.2, 824.4),
        ],
        [0x45, 0x8b, 0xf0],
    ),
];

/// RGBA pixels (size x size, straight alpha) of the icon, anti-aliased by 8 x 8 sampling.
#[allow(dead_code)]
pub fn render(size: u32) -> Vec<u8> {
    let scale = VIEW_BOX / size as f64;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let coverage = sample_coverage((px, py), scale);
            let offset = ((py * size + px) * 4) as usize;
            out[offset..offset + 4].copy_from_slice(&covered_pixel(coverage));
        }
    }
    out
}

/// Is the point inside the (convex) four-sided shape?
fn inside(shape: &[(f64, f64); 4], x: f64, y: f64) -> bool {
    let mut sign = 0.0f64;
    for i in 0..4 {
        let (ax, ay) = shape[i];
        let (bx, by) = shape[(i + 1) % 4];
        let cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
        if cross != 0.0 {
            if sign != 0.0 && cross.signum() != sign {
                return false;
            }
            sign = cross.signum();
        }
    }
    true
}

fn sample_coverage(pixel: (u32, u32), scale: f64) -> [u32; 3] {
    let mut coverage = [0; 3];
    let at = |pixel: u32, sample: u32| {
        (pixel as f64 + (sample as f64 + 0.5) / SAMPLES_PER_AXIS as f64) * scale
    };
    for sy in 0..SAMPLES_PER_AXIS {
        let y = at(pixel.1, sy);
        for sx in 0..SAMPLES_PER_AXIS {
            let x = at(pixel.0, sx);
            for (count, (shape, _)) in coverage.iter_mut().zip(SHAPES.iter()) {
                *count += u32::from(inside(shape, x, y));
            }
        }
    }
    coverage
}

fn covered_pixel(coverage: [u32; 3]) -> [u8; 4] {
    let total: u32 = coverage.iter().sum();
    if total == 0 {
        return [0; 4];
    }
    let mut rgba = [0; 4];
    for (channel, out) in rgba[..3].iter_mut().enumerate() {
        let weighted: u32 = coverage
            .iter()
            .zip(SHAPES.iter())
            .map(|(c, (_, rgb))| u32::from(rgb[channel]) * c)
            .sum();
        *out = (weighted as f64 / total as f64).round() as u8;
    }
    rgba[3] = ((total * 255) as f64 / (SAMPLES_PER_AXIS * SAMPLES_PER_AXIS) as f64).round() as u8;
    rgba
}
