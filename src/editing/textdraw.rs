//! Draws text into a picture (Edit > Insert text...). Uses the fonts that ship with the window toolkit.

use ab_glyph::{Font, FontRef, OutlinedGlyph, PxScale, ScaleFont, point};
use image::{Rgba, RgbaImage};

#[derive(Clone, Copy, PartialEq)]
pub enum FontChoice {
    Sans,
    Mono,
}

fn font(choice: FontChoice) -> FontRef<'static> {
    let data = match choice {
        FontChoice::Sans => epaint_default_fonts::UBUNTU_LIGHT,
        FontChoice::Mono => epaint_default_fonts::HACK_REGULAR,
    };
    FontRef::try_from_slice(data).expect("built-in font")
}

fn blend(img: &mut RgbaImage, x: i64, y: i64, color: [u8; 3], alpha: f32) {
    if x < 0 || y < 0 {
        return;
    }
    let (x, y) = (x as u32, y as u32);
    if x >= img.width() || y >= img.height() {
        return;
    }
    if alpha <= 0.0 {
        return;
    }
    crate::ops::over(img.get_pixel_mut(x, y), color, alpha);
}

/// Size in pixels of the text block (width, height) for the given text.
pub fn measure(text: &str, size: f32, choice: FontChoice) -> (u32, u32) {
    let f = font(choice);
    let sf = f.as_scaled(PxScale::from(size));
    let line_h = sf.height() + sf.line_gap();
    let mut w = 0f32;
    let mut lines = 0;
    for line in text.lines() {
        lines += 1;
        let mut lw = 0f32;
        let mut prev = None;
        for ch in line.chars() {
            let g = sf.glyph_id(ch);
            if let Some(p) = prev {
                lw += sf.kern(p, g);
            }
            lw += sf.h_advance(g);
            prev = Some(g);
        }
        w = w.max(lw);
    }
    (
        w.ceil() as u32,
        (line_h * lines.max(1) as f32).ceil() as u32,
    )
}

pub struct TextStyle {
    pub size: f32,
    pub font: FontChoice,
    pub color: [u8; 3],
    pub opacity: f32,
    pub bold: bool,
}

impl TextStyle {
    fn draw_glyph(&self, img: &mut RgbaImage, glyph: OutlinedGlyph) {
        let bounds = glyph.px_bounds();
        let offsets: &[i64] = if self.bold { &[0, 1] } else { &[0] };
        for dx in offsets {
            glyph.draw(|gx, gy, coverage| {
                blend(
                    img,
                    bounds.min.x as i64 + gx as i64 + dx,
                    bounds.min.y as i64 + gy as i64,
                    self.color,
                    coverage * self.opacity,
                );
            });
        }
    }
}

/// Draw `text` with its top-left corner at `origin`. Bold draws every glyph twice, one pixel apart.
pub fn draw_text(img: &mut RgbaImage, text: &str, origin: (i32, i32), style: TextStyle) {
    let f = font(style.font);
    let scale = PxScale::from(style.size);
    let sf = f.as_scaled(scale);
    let line_h = sf.height() + sf.line_gap();
    let mut top = origin.1 as f32;
    for line in text.lines() {
        let mut caret = origin.0 as f32;
        let mut prev = None;
        for ch in line.chars() {
            let gid = sf.glyph_id(ch);
            caret += prev.map_or(0.0, |p| sf.kern(p, gid));
            let glyph = gid.with_scale_and_position(scale, point(caret, top + sf.ascent()));
            caret += sf.h_advance(gid);
            prev = Some(gid);
            let Some(outline) = f.outline_glyph(glyph) else {
                continue;
            };
            style.draw_glyph(img, outline);
        }
        top += line_h;
    }
}

/// Fill the background box behind a text block.
pub fn fill_box(
    img: &mut RgbaImage,
    origin: (i32, i32),
    size: (u32, u32),
    color: [u8; 3],
    opacity: f32,
) {
    let (x, y) = origin;
    let (w, h) = size;
    for yy in y..y + h as i32 {
        for xx in x..x + w as i32 {
            blend(img, xx as i64, yy as i64, color, opacity);
        }
    }
}

pub fn pixel(c: [u8; 3]) -> Rgba<u8> {
    Rgba([c[0], c[1], c[2], 255])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_marks_pixels() {
        let mut img = RgbaImage::from_pixel(120, 40, Rgba([255, 255, 255, 255]));
        draw_text(
            &mut img,
            "Hi",
            (5, 5),
            TextStyle {
                size: 24.0,
                font: FontChoice::Sans,
                color: [0, 0, 0],
                opacity: 1.0,
                bold: false,
            },
        );
        let dark = img.pixels().filter(|p| p[0] < 128).count();
        assert!(
            dark > 20,
            "text must put dark pixels into the picture, got {dark}"
        );
        let (w, h) = measure("Hi", 24.0, FontChoice::Sans);
        assert!(w > 10 && h > 15);
        // nothing is drawn far outside the text block
        assert!(img.get_pixel(100, 30)[0] == 255);
    }

    #[test]
    fn multi_line_is_taller() {
        let (_, h1) = measure("a", 20.0, FontChoice::Mono);
        let (_, h2) = measure("a\nb", 20.0, FontChoice::Mono);
        assert!(h2 > h1);
    }
}
