//! Stained glass rendering and the Voronoi cells behind it.

use image::{Rgba, RgbaImage};

/// Settings of Effects > Stained Glass (Effects.dll FUN_180059ba0 / StaindeGlass_W).
#[derive(Clone, Debug, PartialEq)]
pub struct StainedParams {
    /// Size of a glass piece, 2 - 999 (default 30).
    pub size: i32,
    /// Draw the lead lines (default on).
    pub lines: bool,
    pub color: [u8; 3],
    /// Line thickness 1 - 50 (default 3).
    pub thickness: i32,
    /// Start from a jittered grid of seeds (default on), else random seeds.
    pub init: bool,
    /// One relaxation step that moves every seed towards the middle of its piece (default on).
    pub relax: bool,
}

impl Default for StainedParams {
    fn default() -> Self {
        StainedParams {
            size: 30,
            lines: true,
            color: [0x20, 0x20, 0x20],
            thickness: 3,
            init: true,
            relax: true,
        }
    }
}

/// The C runtime's `rand` / `srand` (the plug-in seeds it with the sum of the colour values of a block).
pub(super) struct MsvcRand(pub(super) u32);

impl MsvcRand {
    pub(super) fn next(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(214013).wrapping_add(2531011);
        ((self.0 >> 16) & 0x7fff) as i32
    }
}

type Pt = (f64, f64);
/// A corner of a cell polygon; the number says which neighbour the edge that starts here borders (`usize::MAX` = the
/// picture's border).
pub(super) type Corner = (f64, f64, usize);

/// Clips a convex polygon to the half plane of the points that are nearer to `a` than to `b`.
fn clip_bisector(poly: &[Corner], a: Pt, b: Pt, tag: usize) -> Vec<Corner> {
    let (nx, ny) = (b.0 - a.0, b.1 - a.1);
    let c = (a.0 * a.0 + a.1 * a.1 - b.0 * b.0 - b.1 * b.1) / -2.0; // n . p <= c  <=>  nearer to a
    let side = |p: &Corner| nx * p.0 + ny * p.1 - c;
    let mut out: Vec<Corner> = Vec::with_capacity(poly.len() + 2);
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        let (sp, sq) = (side(&p), side(&q));
        let (pin, qin) = (sp <= 0.0, sq <= 0.0);
        let cross = |t_from: &Corner, t_to: &Corner, s1: f64, s2: f64| -> (f64, f64) {
            let t = s1 / (s1 - s2);
            (
                t_from.0 + (t_to.0 - t_from.0) * t,
                t_from.1 + (t_to.1 - t_from.1) * t,
            )
        };
        match (pin, qin) {
            (true, true) => out.push(p),
            (true, false) => {
                out.push(p);
                let x = cross(&p, &q, sp, sq);
                out.push((x.0, x.1, tag));
            }
            (false, true) => {
                let x = cross(&p, &q, sp, sq);
                out.push((x.0, x.1, p.2));
            }
            (false, false) => {}
        }
    }
    out
}

/// A bucket grid over the seeds, for the neighbour searches.
struct SeedGrid {
    cell: f64,
    gw: i32,
    gh: i32,
    buckets: Vec<Vec<usize>>,
}

impl SeedGrid {
    fn new(sites: &[Pt], w: f64, h: f64, cell: f64) -> Self {
        let cell = cell.max(1.0);
        let gw = ((w / cell).ceil() as i32).max(1);
        let gh = ((h / cell).ceil() as i32).max(1);
        let mut buckets = vec![Vec::new(); (gw * gh) as usize];
        for (i, s) in sites.iter().enumerate() {
            let (cx, cy) = Self::cell_of_static(*s, cell, gw, gh);
            buckets[(cy * gw + cx) as usize].push(i);
        }
        SeedGrid {
            cell,
            gw,
            gh,
            buckets,
        }
    }

    fn cell_of_static(s: Pt, cell: f64, gw: i32, gh: i32) -> (i32, i32) {
        (
            ((s.0 / cell) as i32).clamp(0, gw - 1),
            ((s.1 / cell) as i32).clamp(0, gh - 1),
        )
    }

    fn cell_of(&self, s: Pt) -> (i32, i32) {
        Self::cell_of_static(s, self.cell, self.gw, self.gh)
    }

    /// Seeds in the ring `radius`, visited in row and column order.
    fn ring(&self, (cx, cy): (i32, i32), radius: i32) -> impl Iterator<Item = usize> + '_ {
        let (top, bottom) = (cy - radius, cy + radius);
        let (left, right) = (cx - radius, cx + radius);
        (top.max(0)..=bottom.min(self.gh - 1)).flat_map(move |y| {
            let stride = if y == top || y == bottom {
                1
            } else {
                2 * radius
            };
            (left..=right)
                .step_by(stride as usize)
                .filter(move |&x| (0..self.gw).contains(&x))
                .flat_map(move |x| self.buckets[(y * self.gw + x) as usize].iter().copied())
        })
    }

    fn nearest(&self, sites: &[Pt], q: Pt) -> usize {
        let cell = self.cell_of(q);
        let mut best = (f64::MAX, 0);
        for k in 0..=self.max_ring() {
            if best.0 < f64::MAX && ((k - 1) as f64 * self.cell).powi(2) > best.0 {
                break;
            }
            for i in self.ring(cell, k) {
                let d = (sites[i].0 - q.0).powi(2) + (sites[i].1 - q.1).powi(2);
                if d < best.0 {
                    best = (d, i);
                }
            }
        }
        best.1
    }

    fn max_ring(&self) -> i32 {
        self.gw.max(self.gh)
    }
}

/// The Voronoi cells of the seeds, clipped to the picture rectangle.
pub(super) fn voronoi_cells(sites: &[Pt], w: f64, h: f64, cell: f64) -> Vec<Vec<Corner>> {
    let grid = SeedGrid::new(sites, w, h, cell);
    let rect = [
        (0.0, 0.0, usize::MAX),
        (w, 0.0, usize::MAX),
        (w, h, usize::MAX),
        (0.0, h, usize::MAX),
    ];
    sites
        .iter()
        .enumerate()
        .map(|(i, _)| clip_cell(sites, i, &grid, &rect))
        .collect()
}

fn clip_cell(sites: &[Pt], i: usize, grid: &SeedGrid, rect: &[Corner]) -> Vec<Corner> {
    let site = sites[i];
    let cell = grid.cell_of(site);
    let mut poly = rect.to_vec();
    for radius in 0..=grid.max_ring() {
        let farthest = poly
            .iter()
            .map(|p| ((p.0 - site.0).powi(2) + (p.1 - site.1).powi(2)).sqrt())
            .fold(0.0, f64::max);
        if ((radius - 1) as f64) * grid.cell >= 2.0 * farthest {
            break;
        }
        for neighbor in grid.ring(cell, radius).filter(|&j| j != i) {
            poly = clip_bisector(&poly, site, sites[neighbor], neighbor);
            if poly.len() < 3 {
                break;
            }
        }
    }
    poly
}

/// Effects > Stained Glass (filter dialog 0x421, FUN_180055f30). Seeds: one per block of `size` pixels, placed at a
/// pseudo-random spot of the block (generator seeded with the block's colour sum, as the original does), one
/// relaxation step, every piece is filled with the mean colour of the `size` x `size` area around its seed, the
/// pieces are separated with anti-aliased lines. **Estimated**: the original's Voronoi routine (FUN_180057d70, which
/// also stretches the diagram's bounding box over the picture) was not ported; ours clips the cells to the picture.
pub fn stained_glass(img: &RgbaImage, p: &StainedParams) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if w < 3 || h < 3 {
        return img.clone();
    }
    let mut size = p.size.clamp(2, 999);
    size = size.min(w / 2).min(h / 2).max(2);
    let thickness = p.thickness.clamp(1, 50).min(size / 2);
    let lines = p.lines && thickness > 0;
    let (wf, hf) = (w as f64, h as f64);
    let mut sites = initial_sites(img, p, size);
    sites.sort_by(|a, b| a.partial_cmp(b).unwrap());
    sites.dedup();
    if p.relax {
        // every seed moves to the middle of its cell
        let cells = voronoi_cells(&sites, wf, hf, size as f64);
        for (s, c) in sites.iter_mut().zip(&cells) {
            let n = c.len() as f64 + 1.0;
            let sx: f64 = c.iter().map(|v| v.0).sum::<f64>() + s.0;
            let sy: f64 = c.iter().map(|v| v.1).sum::<f64>() + s.1;
            *s = (sx / n, sy / n);
        }
        sites.sort_by(|a, b| a.partial_cmp(b).unwrap());
        sites.dedup();
    }
    let cells = voronoi_cells(&sites, wf, hf, size as f64);
    let colours = piece_colours(img, &sites, size);
    let mut out = fill_nearest_seed(img, &sites, &colours, size);
    if lines {
        draw_piece_borders(&mut out, &cells, thickness as f64, p.color, h);
    }
    out
}

/// The seeds of the pieces: one per `size` x `size` square of the picture (placed by a random generator that starts from
/// the square's colours, as the original does), or purely random ones.
fn initial_sites(img: &RgbaImage, p: &StainedParams, size: i32) -> Vec<Pt> {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let n_grid = ((w / size) * (h / size)).max(1);
    if !p.init {
        let mut rng = MsvcRand(0);
        return (0..n_grid + 0x400)
            .map(|_| ((rng.next() % w) as f64, (rng.next() % h) as f64))
            .collect();
    }
    let mut sites = Vec::new();
    for y in (0..h - size).step_by(size as usize) {
        for x in (0..w - size).step_by(size as usize) {
            if sites.len() >= n_grid as usize {
                break;
            }
            let mut rng = MsvcRand(block_seed(img, (x, y), size));
            sites.push((
                (rng.next() % size + x) as f64,
                (rng.next() % size + y) as f64,
            ));
        }
    }
    // The original leaves the unused entries of its seed list at (0, 0).
    sites.push((0.0, 0.0));
    sites
}

fn block_seed(img: &RgbaImage, (x, y): (i32, i32), size: i32) -> u32 {
    let h = img.height() as i32;
    let mut sum = 0i64;
    for yy in y..y + size {
        for xx in x..x + size {
            let c = img.get_pixel(xx as u32, (h - 1 - yy) as u32);
            sum += i64::from(c[0]) + i64::from(c[1]) + i64::from(c[2]);
        }
    }
    sum as u32
}

/// Colour of a piece: the mean of the `size` x `size` area around its seed.
fn piece_colours(img: &RgbaImage, sites: &[Pt], size: i32) -> Vec<[u8; 3]> {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let px = |x: i32, yd: i32| img.get_pixel(x as u32, (h - 1 - yd) as u32);
    let half = size / 2;
    sites
        .iter()
        .map(|s| {
            let (x0, x1) = (((s.0 as i32) - half).max(0), ((s.0 as i32) + half).min(w));
            let (y0, y1) = (((s.1 as i32) - half).max(0), ((s.1 as i32) + half).min(h));
            let mut sum = [0u64; 3];
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let c = px(xx, yy);
                    for k in 0..3 {
                        sum[k] += c[k] as u64;
                    }
                }
            }
            let area = (((y1 - y0) * (x1 - x0)).max(1)) as u64;
            [
                (sum[0] / area) as u8,
                (sum[1] / area) as u8,
                (sum[2] / area) as u8,
            ]
        })
        .collect()
}

/// Fill: every (opaque) pixel takes the colour of the nearest seed.
fn fill_nearest_seed(img: &RgbaImage, sites: &[Pt], colours: &[[u8; 3]], size: i32) -> RgbaImage {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let grid = SeedGrid::new(sites, w as f64, h as f64, size as f64);
    let mut out = img.clone();
    for yd in 0..h {
        for xd in 0..w {
            let pixel = out.get_pixel_mut(xd as u32, (h - 1 - yd) as u32);
            if pixel[3] != 255 {
                continue;
            }
            let q = (xd as f64 + 0.5, yd as f64 + 0.5);
            let [r, g, b] = colours[grid.nearest(sites, q)];
            *pixel = Rgba([r, g, b, 255]);
        }
    }
    out
}

/// The lines between the pieces: every shared edge once (the picture's border gets none).
fn draw_piece_borders(
    out: &mut RgbaImage,
    cells: &[Vec<(f64, f64, usize)>],
    thickness: f64,
    col: [u8; 3],
    h: i32,
) {
    for (i, cell) in cells.iter().enumerate() {
        for k in 0..cell.len() {
            let a = cell[k];
            let b = cell[(k + 1) % cell.len()];
            if a.2 == usize::MAX || a.2 < i {
                continue;
            }
            if (a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001 {
                continue;
            }
            draw_line_aa(out, (a.0, a.1), (b.0, b.1), thickness, col, h);
        }
    }
}

/// Anti-aliased line of the given thickness in the picture whose rows are counted from the bottom.
fn draw_line_aa(img: &mut RgbaImage, a: Pt, b: Pt, thickness: f64, col: [u8; 3], h: i32) {
    let w = img.width() as i32;
    let r = thickness / 2.0 + 0.5;
    let (x0, x1) = (
        (a.0.min(b.0) - r - 1.0).floor().max(0.0) as i32,
        (a.0.max(b.0) + r + 1.0).ceil().min(w as f64) as i32,
    );
    let (y0, y1) = (
        (a.1.min(b.1) - r - 1.0).floor().max(0.0) as i32,
        (a.1.max(b.1) + r + 1.0).ceil().min(h as f64) as i32,
    );
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = (dx * dx + dy * dy).max(1e-9);
    for yd in y0..y1 {
        for xd in x0..x1 {
            let (qx, qy) = (xd as f64 + 0.5, yd as f64 + 0.5);
            let t = (((qx - a.0) * dx + (qy - a.1) * dy) / len2).clamp(0.0, 1.0);
            let d = ((qx - (a.0 + t * dx)).powi(2) + (qy - (a.1 + t * dy)).powi(2)).sqrt();
            let cov = (r - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let o = img.get_pixel_mut(xd as u32, (h - 1 - yd) as u32);
            if o[3] != 255 {
                continue;
            }
            for k in 0..3 {
                o[k] = (o[k] as f64 * (1.0 - cov) + col[k] as f64 * cov).round() as u8;
            }
        }
    }
}
