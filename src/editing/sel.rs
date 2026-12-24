//! Selection model: shapes (rectangle / round / freehand), the mask used by effects, grids.

use image::RgbaImage;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SelShape {
    Rect,
    Round,
    Free,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grid {
    None,
    Golden,
    Thirds,
    Fourths,
}

/// Fixed grid cell size.
pub const GRID_SIZE: u32 = 64;
/// "Use inverted selection" starts off.
pub const DEFAULT_INVERT_SEL: bool = false;

#[derive(Clone)]
pub struct SelMask {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub shape: SelShape,
    pub poly: Vec<(f32, f32)>,
    pub invert: bool,
}

impl SelMask {
    /// Is the pixel inside the selection shape?
    pub fn inside(&self, px: u32, py: u32) -> bool {
        if px < self.x || py < self.y || px >= self.x + self.w || py >= self.y + self.h {
            return false;
        }
        match self.shape {
            SelShape::Rect => true,
            SelShape::Round => {
                let (rx, ry) = (self.w as f32 / 2.0, self.h as f32 / 2.0);
                let (cx, cy) = (self.x as f32 + rx, self.y as f32 + ry);
                let (dx, dy) = ((px as f32 + 0.5 - cx) / rx, (py as f32 + 0.5 - cy) / ry);
                dx * dx + dy * dy <= 1.0
            }
            SelShape::Free => point_in_poly(&self.poly, px as f32 + 0.5, py as f32 + 0.5),
        }
    }

    /// Should an effect (Image menu) change this pixel? Inside, or outside when the selection is inverted.
    pub fn applies(&self, px: u32, py: u32) -> bool {
        self.inside(px, py) != self.invert
    }
}

fn point_in_poly(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Keep the effect's result only where the mask says so.
pub fn blend_masked(orig: &RgbaImage, new: &RgbaImage, m: &SelMask) -> RgbaImage {
    if orig.dimensions() != new.dimensions() {
        return new.clone();
    }
    let mut out = orig.clone();
    for (x, y, p) in out.enumerate_pixels_mut() {
        if m.applies(x, y) {
            *p = *new.get_pixel(x, y);
        }
    }
    out
}

/// Grid lines for a selection box (image coordinates): ((x0,y0),(x1,y1)).
pub fn grid_lines(grid: Grid, x: f32, y: f32, w: f32, h: f32) -> Vec<((f32, f32), (f32, f32))> {
    let fr: &[f32] = match grid {
        Grid::None => &[],
        Grid::Golden => &[0.381966, 0.618034],
        Grid::Thirds => &[1.0 / 3.0, 2.0 / 3.0],
        Grid::Fourths => &[0.25, 0.5, 0.75],
    };
    let mut v = vec![];
    for f in fr {
        v.push(((x + w * f, y), (x + w * f, y + h)));
        v.push(((x, y + h * f), (x + w, y + h * f)));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks() {
        let rect = SelMask {
            x: 2,
            y: 2,
            w: 4,
            h: 4,
            shape: SelShape::Rect,
            poly: vec![],
            invert: false,
        };
        assert!(rect.inside(2, 2) && rect.inside(5, 5) && !rect.inside(6, 5) && !rect.inside(1, 3));
        let round = SelMask {
            shape: SelShape::Round,
            ..rect.clone()
        };
        assert!(
            round.inside(3, 3) && !round.inside(2, 2),
            "corner of the box is outside the ellipse"
        );
        let free = SelMask {
            shape: SelShape::Free,
            poly: vec![(0.0, 0.0), (8.0, 0.0), (0.0, 8.0)],
            x: 0,
            y: 0,
            w: 8,
            h: 8,
            invert: false,
        };
        assert!(free.inside(1, 1) && !free.inside(6, 6));
        let inv = SelMask {
            invert: true,
            ..rect
        };
        assert!(inv.applies(0, 0) && !inv.applies(3, 3));
    }

    #[test]
    fn grids() {
        assert_eq!(grid_lines(Grid::Thirds, 0.0, 0.0, 90.0, 60.0).len(), 4);
        assert_eq!(grid_lines(Grid::Fourths, 0.0, 0.0, 80.0, 40.0).len(), 6);
        let g = grid_lines(Grid::Golden, 0.0, 0.0, 100.0, 100.0);
        assert!((g[0].0.0 - 38.1966).abs() < 0.01);
        assert!(grid_lines(Grid::None, 0.0, 0.0, 1.0, 1.0).is_empty());
    }
}
