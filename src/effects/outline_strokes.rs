//! Connected strokes, edge cleanup and widening for the outline filters.

use super::outlines::EdgeField;

fn pixel_index((x, y): (isize, isize), (width, height): (usize, usize)) -> Option<usize> {
    let (x, y) = (x as usize, y as usize);
    if x < width && y < height {
        Some(y * width + x)
    } else {
        None
    }
}

fn neighbors(
    i: usize,
    dims: (usize, usize),
    offsets: &[(isize, isize)],
) -> impl Iterator<Item = usize> + '_ {
    let (x, y) = ((i % dims.0) as isize, (i / dims.0) as isize);
    offsets
        .iter()
        .filter_map(move |&(dx, dy)| pixel_index((x + dx, y + dy), dims))
}

/// A stroke of `len` pixels with the strongest edge `peak` is dropped when it is shorter than `min_len`, unless it has a
/// strong edge and at least `small` pixels.
fn is_dropped_stroke(len: usize, peak: f32, min_len: usize, small: usize, strong: f32) -> bool {
    len < min_len && !(peak >= strong && len >= small)
}

pub(crate) const NEIGHBOURS: [(isize, isize); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// Hysteresis: strokes start at pixels that are at least `hi` and run on through pixels that are at least `lo`.
pub(crate) fn hysteresis(mag: &[f32], w: usize, h: usize, lo: f32, hi: f32) -> Vec<bool> {
    let mut keep = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w * h).filter(|&i| mag[i] >= hi).collect();
    for &i in &stack {
        keep[i] = true;
    }
    while let Some(i) = stack.pop() {
        for j in neighbors(i, (w, h), &NEIGHBOURS) {
            if !keep[j] && mag[j] >= lo {
                keep[j] = true;
                stack.push(j);
            }
        }
    }
    keep
}

/// Drops the connected strokes that are shorter than `min_len` pixels, unless they are strong (the corner of an
/// eye, a nostril, the edge of a tiny object): those stay down to a few pixels.
pub(crate) fn drop_short_strokes(
    keep: &mut [bool],
    mag: &[f32],
    w: usize,
    h: usize,
    min_len: usize,
    strong: f32,
) {
    let small = (min_len / 2).max(10);
    for comp in connected_strokes(keep, w, h) {
        let peak = comp.iter().fold(0f32, |p, &i| p.max(mag[i]));
        if is_dropped_stroke(comp.len(), peak, min_len, small, strong) {
            for i in comp {
                keep[i] = false;
            }
        }
    }
}

/// The strokes (8-connected groups of kept pixels), each as the list of its pixels in the order they were reached,
/// found by scanning the picture row by row.
fn connected_strokes(keep: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; w * h];
    let mut strokes = vec![];
    for start in 0..w * h {
        if !keep[start] || seen[start] {
            continue;
        }
        let comp = collect_stroke(keep, &mut seen, (w, h), start);
        strokes.push(comp);
    }
    strokes
}

fn collect_stroke(
    keep: &[bool],
    seen: &mut [bool],
    dims: (usize, usize),
    start: usize,
) -> Vec<usize> {
    let mut comp = vec![start];
    seen[start] = true;
    let mut next = 0;
    while let Some(&i) = comp.get(next) {
        next += 1;
        for j in neighbors(i, dims, &NEIGHBOURS) {
            if keep[j] && !seen[j] {
                seen[j] = true;
                comp.push(j);
            }
        }
    }
    comp
}

/// For every pixel of a stroke the number of pixels of the connected stroke it belongs to (0 elsewhere).
pub(crate) fn stroke_sizes(keep: &[bool], w: usize, h: usize) -> Vec<u32> {
    let mut size = vec![0u32; w * h];
    for comp in connected_strokes(keep, w, h) {
        for &i in &comp {
            size[i] = comp.len() as u32;
        }
    }
    size
}

/// Removes weak edge pairs that face each other closely across a bright ridge: the two sides of a thin bright strand
/// or glint (they would be drawn as a double contour).
pub(crate) fn drop_edge_pairs(
    keep: &mut [bool],
    f: &EdgeField,
    w: usize,
    h: usize,
    width: f32,
    strong: f32,
) {
    let mut remove = vec![false; w * h];
    let steps = width.ceil() as i32;
    for i in 0..w * h {
        if !keep[i] || f.mag[i] >= strong {
            continue;
        }
        if let Some(j) = facing_edge(keep, f, w, h, i, steps, strong) {
            remove[i] = true;
            remove[j] = true;
        }
    }
    for i in 0..w * h {
        if remove[i] {
            keep[i] = false;
        }
    }
}

/// For the weak edge pixel `i`: a weak edge pixel within `steps` pixels across the edge, towards the side the lightness
/// rises, where the lightness gradient points the other way (a bright thin ridge: strand, glint). Thin dark lines
/// (lashes, lids) are valleys, are not looked for, and stay.
pub(crate) fn facing_edge(
    keep: &[bool],
    f: &EdgeField,
    w: usize,
    h: usize,
    i: usize,
    steps: i32,
    strong: f32,
) -> Option<usize> {
    let (x, y) = ((i % w) as f32, (i / w) as f32);
    let (gx, gy) = f.gl[i];
    let gm = (gx * gx + gy * gy).sqrt();
    if gm < 1e-4 {
        return None;
    }
    let (ux, uy) = (gx / gm, gy / gm);
    for t in 2..=steps {
        let q = (
            (x + ux * t as f32).round() as isize,
            (y + uy * t as f32).round() as isize,
        );
        let Some(i) = pixel_index(q, (w, h)) else {
            break;
        };
        for j in neighbors(i, (w, h), &[(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)]) {
            if !keep[j] || !(f.mag[j] < strong) {
                continue;
            }
            let (hx, hy) = f.gl[j];
            // Opposing lightness gradients mark a ridge.
            if gx * hx + gy * hy < -0.5 * gm * (hx * hx + hy * hy).sqrt() {
                return Some(j);
            }
        }
    }
    None
}

/// Grows lines by `steps` pixels (strongest value wins), alternating a 3 x 3 square and a cross.
pub(crate) fn grow_lines(m: &[f32], w: usize, h: usize, steps: i32) -> Vec<f32> {
    let mut cur = m.to_vec();
    let mut next = cur.clone();
    const CROSS: [(isize, isize); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];
    for step in 0..steps.max(0) {
        let offsets: &[_] = if step % 2 == 1 { &CROSS } else { &NEIGHBOURS };
        for i in 0..w * h {
            next[i] = neighbors(i, (w, h), offsets).fold(cur[i], |value, j| value.max(cur[j]));
        }
        std::mem::swap(&mut cur, &mut next);
    }
    cur
}
