//! Toolbar and tool icons: flat colour artwork on a shared 24 × 24 design grid (the designer's new set; colours come
//! from the theme's icon palette, so Light and Dark each get their own tones).
//! Enabled icons are coloured, disabled icons are drawn in muted greys.

use crate::theme;
use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Clone, Copy)]
pub enum Icon {
    Open,
    Film,
    Save,
    Delete,
    Cut,
    Copy,
    Paste,
    Undo,
    Info,
    Plus,
    Minus,
    Left,
    Right,
    RotL,
    RotR,
    Tools,
    Paint,
    Effects,
    ToolSelect,
    ToolPencil,
    ToolLine,
    ToolRect,
    ToolEllipse,
    ToolFill,
    ToolEraser,
    ToolClone,
    ToolGradient,
    ToolText,
    ToolArrow,
    ToolReplace,
    ToolStraighten,
    ToolMeasure,
}

/// Toolbar button (no frame, light highlight on hover).
pub fn button(ui: &mut egui::Ui, icon: Icon, tip: &str, enabled: bool) -> bool {
    button_on(ui, icon, tip, enabled, false)
}

/// Toolbar button that can be shown pressed (a panel that is open).
pub fn button_on(ui: &mut egui::Ui, icon: Icon, tip: &str, enabled: bool, on: bool) -> bool {
    icon_button(ui, Vec2::new(36.0, 34.0), icon, tip, enabled, on)
}

/// A square toggle button for tool boxes: the selected tool is drawn pressed.
pub fn toggle(ui: &mut egui::Ui, icon: Icon, tip: &str, selected: bool) -> bool {
    icon_button(ui, Vec2::splat(38.0), icon, tip, true, selected)
}

/// What the toolbar buttons and the tool toggles share: a frame (pressed when `on`, lit under the mouse when enabled),
/// the icon in its middle, a tooltip. Click only counts when `enabled`.
fn icon_button(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: Icon,
    tip: &str,
    enabled: bool,
    on: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    paint_frame(ui, rect, on, enabled && resp.hovered());
    draw(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(22.0)),
        icon,
        enabled,
        theme::pal(),
    );
    resp.on_hover_text(crate::i18n::tr(tip)).clicked() && enabled
}

/// A thin vertical line between groups of buttons.
pub fn group_separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(9.0, 34.0), egui::Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [
            Pos2::new(x, rect.center().y - 12.0),
            Pos2::new(x, rect.center().y + 12.0),
        ],
        Stroke::new(1.0, theme::pal().sep),
    );
}

fn paint_frame(ui: &egui::Ui, rect: Rect, on: bool, hover: bool) {
    let palette = theme::pal();
    if on {
        ui.painter().rect_filled(rect, 7.0, palette.tool_fill);
        ui.painter().rect_stroke(
            rect,
            7.0,
            Stroke::new(1.0, palette.tool_border),
            egui::StrokeKind::Inside,
        );
    } else if hover {
        ui.painter().rect_filled(rect, 7.0, palette.hover);
    }
}

// ---------------------------------------------------------------- drawing

// Paint directly into the icon viewport so the artwork scales with DPI.
fn draw(painter: &egui::Painter, rect: Rect, icon: Icon, enabled: bool, palette: &theme::Palette) {
    let scale = rect.width().min(rect.height()) / 24.0;
    let canvas = IconCanvas {
        painter,
        palette,
        scale,
        origin: rect.center() - Vec2::splat(12.0 * scale),
        enabled,
    };
    canvas.draw(icon);
}

struct IconCanvas<'a> {
    painter: &'a egui::Painter,
    palette: &'a theme::Palette,
    origin: Pos2,
    scale: f32,
    enabled: bool,
}

impl IconCanvas<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x, y) * self.scale
    }

    fn bounds(&self, x: f32, y: f32, x2: f32, y2: f32) -> Rect {
        Rect::from_two_pos(self.pt(x, y), self.pt(x2, y2))
    }

    fn color(&self, paint: Color32) -> Color32 {
        if self.enabled {
            return paint;
        }
        // Compress luminance into muted grays while keeping layered details visible.
        let [red, green, blue, _] = paint.to_array();
        let luma = (54 * u32::from(red) + 183 * u32::from(green) + 19 * u32::from(blue)) / 256;
        Color32::from_gray((100 + luma * 137 / 255) as u8)
    }

    fn fill_color(&self, coords: &[(f32, f32)], color: Color32) {
        self.painter.add(Shape::convex_polygon(
            coords.iter().map(|&(x, y)| self.pt(x, y)).collect(),
            color,
            Stroke::NONE,
        ));
    }

    fn fill(&self, coords: &[(f32, f32)], color: Color32) {
        self.fill_color(coords, self.color(color));
    }

    fn block(&self, x: f32, y: f32, x2: f32, y2: f32, color: Color32) {
        self.painter
            .rect_filled(self.bounds(x, y, x2, y2), 0.0, self.color(color));
    }

    fn dot(&self, x: f32, y: f32, radius: f32, color: Color32) {
        self.painter
            .circle_filled(self.pt(x, y), radius * self.scale, self.color(color));
    }

    fn line(&self, coords: &[(f32, f32)], width: f32, color: Color32) {
        self.painter.add(Shape::line(
            coords.iter().map(|&(x, y)| self.pt(x, y)).collect(),
            Stroke::new(width * self.scale, self.color(color)),
        ));
    }

    fn ring(&self, x: f32, y: f32, radius: f32, width: f32, color: Color32) {
        // egui places a circle's stroke outside its radius.
        self.painter.circle_stroke(
            self.pt(x, y),
            (radius - width / 2.0) * self.scale,
            Stroke::new(width * self.scale, self.color(color)),
        );
    }

    fn draw(&self, icon: Icon) {
        match icon {
            Icon::Open => self.open(),
            Icon::Film => self.film(),
            Icon::Save => self.save(),
            Icon::Delete => self.delete(),
            Icon::Cut => self.cut(),
            Icon::Copy => self.copy(),
            Icon::Paste => self.paste(),
            Icon::Undo => self.undo(),
            Icon::Info => self.info(),
            Icon::Plus => self.zoom(true),
            Icon::Minus => self.zoom(false),
            Icon::Left => self.arrow(true),
            Icon::Right => self.arrow(false),
            Icon::RotL => self.rotate(false),
            Icon::RotR => self.rotate(true),
            Icon::Tools => self.tools(),
            Icon::Paint => self.paint(),
            Icon::Effects => self.effects(),
            Icon::ToolSelect => self.tool_select(),
            Icon::ToolPencil => self.tool_pencil(),
            Icon::ToolLine => self.tool_line(),
            Icon::ToolRect => self.tool_rect(),
            Icon::ToolEllipse => self.tool_ellipse(),
            Icon::ToolFill => self.tool_fill(),
            Icon::ToolEraser => self.tool_eraser(),
            Icon::ToolClone => self.tool_clone(),
            Icon::ToolGradient => self.tool_gradient(),
            Icon::ToolText => self.tool_text(),
            Icon::ToolArrow => self.tool_arrow(),
            Icon::ToolReplace => self.tool_replace(),
            Icon::ToolStraighten => self.tool_straighten(),
            Icon::ToolMeasure => self.tool_measure(),
        }
    }

    fn document(&self, x: f32, y: f32) {
        self.fill(
            &[
                (x, y),
                (x + 8.0, y),
                (x + 12.0, y + 4.0),
                (x + 12.0, y + 15.0),
                (x, y + 15.0),
            ],
            self.palette.icons.blue.base,
        );
        self.fill(
            &[
                (x + 1.0, y + 1.0),
                (x + 7.5, y + 1.0),
                (x + 11.0, y + 4.5),
                (x + 11.0, y + 14.0),
                (x + 1.0, y + 14.0),
            ],
            self.palette.icons.blue.highlight,
        );
        self.fill(
            &[(x + 7.5, y + 1.0), (x + 7.5, y + 4.5), (x + 11.0, y + 4.5)],
            Color32::WHITE,
        );
        for offset in [7.0, 9.5, 12.0] {
            self.block(
                x + 2.5,
                y + offset,
                x + 8.5,
                y + offset + 1.0,
                self.palette.icons.blue_detail,
            );
        }
    }

    fn open(&self) {
        // opened_folder.svg scaled to the 24 × 24 grid. The tab overlaps
        // the back panel so both can be drawn as convex shapes.
        let (back, front) = if self.enabled {
            (self.palette.icons.gold.shadow, self.palette.icons.gold.base)
        } else {
            (self.palette.ink_off, Color32::from_rgb(209, 213, 220))
        };
        self.fill_color(
            &[
                (2.0, 6.0),
                (19.0, 6.0),
                (20.4, 6.6),
                (21.0, 8.0),
                (21.0, 18.5),
                (20.6, 19.6),
                (19.5, 20.0),
                (4.0, 20.0),
                (2.6, 19.4),
                (2.0, 18.0),
            ],
            back,
        );
        self.fill_color(
            &[
                (2.0, 7.0),
                (2.0, 6.0),
                (2.6, 4.6),
                (4.0, 4.0),
                (9.0, 4.0),
                (12.0, 7.0),
            ],
            back,
        );
        self.fill_color(
            &[
                (7.65, 9.0),
                (21.1, 9.0),
                (22.5, 9.5),
                (23.1, 10.4),
                (23.05, 11.35),
                (21.8, 18.35),
                (21.1, 19.5),
                (19.85, 20.0),
                (4.0, 20.0),
                (5.7, 10.65),
                (6.4, 9.5),
            ],
            front,
        );
    }

    fn film(&self) {
        // film.svg: rails and bridges leave the sprocket holes transparent.
        self.block(1.5, 7.0, 22.5, 17.0, self.palette.icons.blue.base);
        for (top, bottom) in [(4.5, 5.5), (18.5, 19.5)] {
            self.block(1.5, top, 22.5, bottom, self.palette.icons.blue.base);
        }
        for (left, right) in [
            (1.5, 3.0),
            (5.0, 7.0),
            (9.0, 11.0),
            (13.0, 15.0),
            (17.0, 19.0),
            (21.0, 22.5),
        ] {
            self.block(left, 5.0, right, 7.5, self.palette.icons.blue.base);
            self.block(left, 16.5, right, 19.0, self.palette.icons.blue.base);
        }
    }

    fn save(&self) {
        self.fill(
            &[
                (3.0, 2.5),
                (17.5, 2.5),
                (21.0, 6.0),
                (21.0, 21.5),
                (3.0, 21.5),
            ],
            self.palette.icons.blue.shadow,
        );
        self.fill(
            &[
                (4.0, 3.5),
                (17.1, 3.5),
                (20.0, 6.4),
                (20.0, 20.5),
                (4.0, 20.5),
            ],
            self.palette.icons.blue.base,
        );
        self.block(6.5, 3.5, 16.5, 9.5, theme::rgb(0xd9e4ed));
        self.block(13.0, 4.0, 15.0, 8.0, theme::rgb(0x647586));
        self.block(6.5, 12.5, 17.5, 20.5, Color32::WHITE);
        self.block(6.5, 12.5, 17.5, 14.5, theme::rgb(0xd94343));
        for y in [16.0, 18.0] {
            self.block(8.0, y, 16.0, y + 0.9, theme::rgb(0xa2b4c6));
        }
    }

    fn delete(&self) {
        // delete.svg: slate body, slats, and lid.
        self.painter.rect_filled(
            self.bounds(6.0, 6.5, 18.0, 21.0),
            2.0 * self.scale,
            self.color(self.palette.icons.slate.base),
        );
        for x in [8.5, 11.5, 14.5] {
            self.block(x, 7.5, x + 1.0, 19.0, self.palette.icons.slate.shadow);
        }
        self.block(6.0, 5.0, 18.0, 7.0, self.palette.icons.slate.shadow);
        self.block(5.0, 6.5, 19.0, 8.5, self.palette.icons.slate.shadow);
        self.line(
            &[
                (10.5, 5.5),
                (10.5, 4.0),
                (11.0, 3.5),
                (13.0, 3.5),
                (13.5, 4.0),
                (13.5, 5.5),
            ],
            1.0,
            self.palette.icons.slate.shadow,
        );
    }

    fn cut(&self) {
        for x in [6.0, 18.0] {
            self.ring(x, 18.0, 3.0, 1.8, self.palette.icons.slate.base);
            self.ring(x, 17.8, 3.0, 0.8, self.palette.icons.slate.highlight);
        }
        self.fill(
            &[(7.2, 15.0), (18.9, 2.25), (19.1, 6.35), (9.1, 17.0)],
            self.palette.icons.slate.base,
        );
        self.fill(
            &[(16.8, 15.0), (5.1, 2.25), (4.9, 6.35), (14.9, 17.0)],
            self.palette.icons.slate.highlight,
        );
        self.dot(12.0, 11.6, 1.05, self.palette.icons.slate.base);
    }

    fn copy(&self) {
        self.document(2.5, 2.5);
        self.document(9.5, 6.5);
    }

    fn paste(&self) {
        self.painter.rect_filled(
            self.bounds(4.0, 4.0, 20.0, 22.0),
            2.0 * self.scale,
            self.color(theme::rgb(0x9e774f)),
        );
        self.block(5.5, 5.5, 18.5, 20.5, theme::rgb(0xd4ad79));
        self.document(6.0, 5.0);
        self.painter.rect_filled(
            self.bounds(8.0, 2.0, 16.0, 7.0),
            1.5 * self.scale,
            self.color(theme::rgb(0x697c90)),
        );
        self.block(9.0, 3.0, 15.0, 5.7, theme::rgb(0xdce5ee));
    }

    fn undo(&self) {
        // undo.svg: a broad return arrow.
        let mut shaft = vec![(8.0, 9.0)];
        shaft.extend(arc(14.0, 13.5, 4.5, -90.0, 90.0));
        shaft.push((12.5, 18.0));
        self.line(&shaft, 4.0, self.palette.icons.teal);
        self.fill(
            &[(2.5, 9.0), (9.5, 3.15), (9.5, 14.85)],
            self.palette.icons.teal,
        );
    }

    fn info(&self) {
        // info.svg
        self.dot(12.0, 12.0, 10.5, self.palette.icons.blue.base);
        let mark = self.palette.icons.info_mark;
        self.dot(12.0, 8.25, 1.25, mark);
        self.block(11.0, 11.0, 13.0, 16.5, mark);
    }

    fn zoom(&self, plus: bool) {
        self.line(
            &[(15.7, 15.7), (21.1, 21.1)],
            3.7,
            self.palette.icons.gold.shadow,
        );
        self.line(
            &[(15.7, 15.7), (21.0, 21.0)],
            1.6,
            self.palette.icons.gold.highlight,
        );
        self.dot(10.3, 10.3, 7.9, self.palette.icons.blue.base);
        self.dot(10.3, 10.3, 6.0, self.palette.icons.blue.highlight);
        self.block(6.3, 9.45, 14.3, 11.15, self.palette.icons.blue_detail);
        if plus {
            self.block(9.45, 6.3, 11.15, 14.3, self.palette.icons.blue_detail);
        }
    }

    fn arrow(&self, left: bool) {
        // arrows/left.svg and arrows/right.svg share a mirrored silhouette.
        let (tip, head, near, far) = if left {
            (2.0, 9.0, 7.5, 21.0)
        } else {
            (22.0, 15.0, 16.5, 3.0)
        };
        self.block(near, 10.0, far, 14.0, self.palette.icons.blue.base);
        self.fill(
            &[(tip, 12.0), (head, 6.15), (head, 17.85)],
            self.palette.icons.blue.base,
        );
    }

    fn rotate(&self, right: bool) {
        let direction = if right { 1.0 } else { -1.0 };
        let mirror = |x: f32| 12.0 + direction * (x - 12.0);
        let mut shaft = arc(12.0, 12.0, 7.8, 120.0, 345.0);
        for point in &mut shaft {
            point.0 = mirror(point.0);
        }
        self.line(&shaft, 3.1, self.palette.icons.blue.base);
        self.fill(
            &[
                (mirror(15.85), 8.9),
                (mirror(22.8), 8.35),
                (mirror(19.45), 15.1),
            ],
            self.palette.icons.blue.base,
        );
    }

    fn tools(&self) {
        // settings.svg: six teeth and two concentric bands with a clear bore.
        for step in 0..6 {
            let angle = (step as f32 * 60.0 - 90.0).to_radians();
            let (sin, cos) = angle.sin_cos();
            let tooth = |distance: f32, side: f32| {
                (
                    12.0 + distance * cos - side * sin,
                    12.5 + distance * sin + side * cos,
                )
            };
            self.fill(
                &[
                    tooth(6.5, -3.0),
                    tooth(10.4, -2.0),
                    tooth(10.4, 2.0),
                    tooth(6.5, 3.0),
                ],
                self.palette.icons.slate.base,
            );
        }
        self.ring(12.0, 12.5, 6.9, 2.6, self.palette.icons.slate.base);
        self.ring(12.0, 12.5, 4.25, 3.5, self.palette.icons.slate.shadow);
    }

    fn paint(&self) {
        // Overlapping convex pieces leave the thumb notch open on the right.
        self.fill(
            &[
                (11.8, 2.5),
                (13.6, 3.0),
                (13.8, 12.2),
                (12.5, 19.9),
                (11.5, 21.5),
                (8.2, 21.0),
                (4.6, 19.0),
                (2.6, 15.8),
                (2.25, 12.1),
                (3.25, 8.0),
                (6.1, 4.7),
                (9.25, 3.0),
            ],
            theme::rgb(0xe2a05d),
        );
        self.fill(
            &[
                (8.8, 5.0),
                (11.8, 2.5),
                (14.0, 2.5),
                (17.8, 3.6),
                (20.5, 5.75),
                (21.8, 8.4),
                (21.85, 11.4),
                (20.7, 13.7),
                (18.55, 14.7),
                (16.15, 14.45),
                (12.0, 13.0),
                (9.0, 10.5),
            ],
            theme::rgb(0xe2a05d),
        );
        self.fill(
            &[
                (9.7, 16.4),
                (12.95, 16.2),
                (14.4, 17.4),
                (15.2, 18.8),
                (15.1, 19.8),
                (14.25, 20.65),
                (12.5, 21.4),
                (11.5, 21.5),
                (9.7, 20.6),
            ],
            theme::rgb(0xe2a05d),
        );
        for (x, y, rgb) in [
            (7.6, 8.0, theme::rgb(0xce453c)),
            (12.5, 5.95, theme::rgb(0xffffac)),
            (17.25, 7.8, theme::rgb(0x3471c5)),
            (6.0, 12.65, theme::rgb(0x548752)),
            (8.0, 17.1, theme::rgb(0x9358a0)),
        ] {
            self.dot(x, y, 1.65, rgb);
        }
    }

    fn effects(&self) {
        self.fill(
            &[(2.4, 19.9), (11.9, 10.4), (14.25, 12.75), (4.75, 22.25)],
            self.palette.ink,
        );
        self.fill(
            &[(11.9, 10.4), (14.2, 8.1), (16.55, 10.45), (14.25, 12.75)],
            self.palette.icons.blue.highlight,
        );
        for (x, y, reach) in [(17.7, 5.6, 3.65), (20.05, 14.6, 2.35), (8.7, 5.0, 2.3)] {
            let half = reach * 0.35;
            let arm = reach * 0.75;
            self.fill(
                &[
                    (x - half, y - half),
                    (x, y - reach),
                    (x + half, y - half),
                    (x + half, y + half),
                    (x, y + reach),
                    (x - half, y + half),
                ],
                self.palette.icons.gold.base,
            );
            self.fill(
                &[(x - arm, y), (x, y - half), (x + arm, y), (x, y + half)],
                self.palette.icons.gold.base,
            );
        }
    }

    fn tool_select(&self) {
        for segment in [
            [(3.5, 7.0), (3.5, 3.5), (7.0, 3.5)],
            [(10.5, 3.5), (12.1, 3.5), (13.7, 3.5)],
            [(17.0, 3.5), (20.5, 3.5), (20.5, 7.0)],
            [(3.5, 10.5), (3.5, 12.1), (3.5, 13.7)],
            [(3.5, 17.0), (3.5, 20.5), (7.0, 20.5)],
        ] {
            self.line(&segment, 1.65, self.palette.icons.blue.base);
        }
        self.fill(
            &[(9.5, 8.0), (21.0, 14.0), (10.4, 20.25)],
            self.palette.icons.blue.shadow,
        );
        self.fill(
            &[(13.1, 15.8), (15.5, 14.35), (20.0, 20.6), (17.6, 22.0)],
            self.palette.icons.blue.shadow,
        );
        self.fill(
            &[(10.9, 10.2), (18.1, 14.0), (11.45, 17.9)],
            self.palette.icons.blue.highlight,
        );
    }

    fn tool_pencil(&self) {
        // pencil.svg with its rotated barrel and metal band resolved into vertices.
        self.fill(
            &[(2.5, 21.5), (3.45, 17.71), (6.29, 20.55)],
            self.palette.icons.gold.highlight,
        );
        self.fill(
            &[(2.5, 21.5), (2.98, 19.59), (4.41, 21.02)],
            self.palette.icons.slate.shadow,
        );
        self.fill(
            &[(3.45, 17.71), (16.18, 4.98), (19.02, 7.82), (6.29, 20.55)],
            self.palette.icons.gold.base,
        );
        self.fill(
            &[
                (17.6, 3.57),
                (18.46, 2.71),
                (19.46, 2.71),
                (21.29, 4.53),
                (21.29, 5.54),
                (20.43, 6.4),
            ],
            self.palette.icons.rose.base,
        );
        self.fill(
            &[(16.18, 4.98), (17.6, 3.57), (20.43, 6.4), (19.02, 7.82)],
            self.palette.icons.slate.highlight,
        );
    }

    fn tool_line(&self) {
        self.line(
            &[(5.0, 19.0), (19.0, 5.0)],
            2.0,
            self.palette.icons.blue.base,
        );
        for (x, y) in [(5.0, 19.0), (19.0, 5.0)] {
            self.dot(x, y, 2.65, self.palette.icons.blue.shadow);
            self.dot(x, y, 1.45, self.palette.icons.blue.highlight);
        }
    }

    fn tool_rect(&self) {
        self.painter.rect_stroke(
            self.bounds(3.0, 5.25, 21.0, 18.75),
            0.6 * self.scale,
            Stroke::new(2.0 * self.scale, self.color(self.palette.icons.blue.base)),
            egui::StrokeKind::Inside,
        );
    }

    fn tool_ellipse(&self) {
        self.painter.add(egui::epaint::EllipseShape::stroke(
            self.pt(12.0, 12.0),
            Vec2::new(8.9, 6.35) * self.scale,
            Stroke::new(2.0 * self.scale, self.color(self.palette.icons.blue.base)),
        ));
    }

    fn tool_fill(&self) {
        self.line(
            &[
                (5.0, 7.5),
                (4.6, 5.4),
                (6.55, 3.45),
                (9.15, 3.5),
                (11.4, 5.7),
            ],
            1.65,
            self.palette.icons.slate.base,
        );
        self.fill(
            &[(2.0, 11.5), (10.6, 3.25), (19.1, 11.5), (10.6, 20.0)],
            self.palette.icons.blue.shadow,
        );
        self.fill(
            &[(3.7, 11.5), (10.6, 4.9), (17.4, 11.5)],
            self.palette.icons.slate.highlight,
        );
        self.fill(
            &[(3.7, 11.5), (17.4, 11.5), (10.6, 18.25)],
            self.palette.icons.blue_mid,
        );
        self.fill(
            &[
                (19.8, 13.05),
                (22.5, 17.05),
                (23.0, 18.65),
                (22.55, 20.15),
                (21.45, 21.05),
                (19.8, 21.35),
                (18.15, 21.05),
                (17.05, 20.15),
                (16.6, 18.65),
                (17.1, 17.05),
            ],
            self.palette.icons.blue.base,
        );
        self.dot(18.65, 18.8, 0.85, self.palette.icons.blue.highlight);
    }

    fn tool_eraser(&self) {
        self.fill(
            &[(2.0, 14.3), (14.25, 2.75), (21.9, 10.65), (10.25, 21.25)],
            self.palette.icons.rose.shadow,
        );
        self.fill(
            &[(3.7, 14.2), (14.2, 4.4), (20.2, 10.6), (9.95, 19.7)],
            self.palette.icons.rose.base,
        );
        self.fill(
            &[(3.7, 14.2), (7.35, 10.8), (13.55, 16.5), (9.95, 19.7)],
            self.palette.icons.rose.highlight,
        );
    }

    fn tool_clone(&self) {
        self.block(10.0, 8.0, 14.0, 14.5, self.palette.icons.rose.shadow);
        self.dot(12.0, 6.6, 3.9, self.palette.icons.rose.shadow);
        self.dot(11.25, 5.8, 2.3, self.palette.icons.rose.base);
        self.painter.rect_filled(
            self.bounds(4.0, 13.1, 20.0, 18.25),
            1.2 * self.scale,
            self.color(self.palette.icons.slate.shadow),
        );
        self.block(5.5, 14.0, 18.5, 15.7, self.palette.icons.slate.highlight);
        self.block(3.0, 19.8, 21.0, 21.0, self.palette.icons.rose.shadow);
    }

    fn tool_gradient(&self) {
        self.block(2.5, 5.0, 21.5, 19.0, self.palette.icons.blue.shadow);
        self.block(3.7, 6.2, 9.5, 17.8, self.palette.icons.blue.highlight);
        self.block(9.4, 6.2, 14.7, 17.8, self.palette.icons.blue_mid);
        self.block(14.6, 6.2, 20.3, 17.8, self.palette.icons.blue.base);
    }

    fn tool_text(&self) {
        // Serif A built from geometry so it matches on every platform.
        self.fill(
            &[(4.0, 19.5), (11.1, 3.5), (13.25, 3.5), (6.2, 19.5)],
            self.palette.icons.blue.base,
        );
        self.fill(
            &[(11.3, 3.5), (13.25, 3.5), (20.5, 19.5), (17.0, 19.5)],
            self.palette.icons.blue.base,
        );
        self.block(7.6, 13.4, 16.1, 15.2, self.palette.icons.blue.base);
        self.block(3.0, 19.2, 8.5, 21.0, self.palette.icons.blue.base);
        self.block(15.15, 19.2, 22.0, 21.0, self.palette.icons.blue.base);
    }

    fn tool_arrow(&self) {
        self.line(
            &[(4.0, 20.0), (17.0, 7.0)],
            3.15,
            self.palette.icons.blue.base,
        );
        self.fill(
            &[(10.1, 5.0), (21.0, 3.0), (19.0, 13.9)],
            self.palette.icons.blue.base,
        );
    }

    fn tool_replace(&self) {
        self.block(2.0, 3.0, 11.6, 12.6, self.palette.icons.blue.shadow);
        self.block(3.2, 4.2, 10.4, 11.4, self.palette.icons.blue_mid);
        self.block(12.4, 11.4, 22.0, 21.0, theme::rgb(0x995931));
        self.block(13.6, 12.6, 20.8, 19.8, self.palette.icons.gold.highlight);
        self.line(
            &[(6.6, 14.15), (6.6, 17.1), (10.9, 17.1)],
            1.65,
            self.palette.icons.blue.shadow,
        );
        self.fill(
            &[(8.7, 14.3), (12.4, 17.1), (8.7, 19.9)],
            self.palette.icons.blue.shadow,
        );
    }

    fn tool_straighten(&self) {
        self.fill(
            &[(2.1, 9.6), (19.5, 3.1), (22.4, 10.9), (5.0, 17.4)],
            self.palette.icons.blue.shadow,
        );
        self.fill(
            &[(3.8, 10.4), (18.7, 4.8), (20.7, 10.1), (5.8, 15.7)],
            self.palette.icons.blue.highlight,
        );
        self.line(
            &[(6.2, 13.0), (9.9, 10.0), (12.6, 10.7), (18.0, 6.1)],
            1.1,
            self.palette.icons.blue_detail,
        );
        for (start, end) in [(2.0, 6.7), (8.5, 15.5), (17.3, 22.0)] {
            self.block(start, 18.2, end, 19.85, self.palette.icons.blue.base);
        }
    }

    fn tool_measure(&self) {
        // ruler.svg: resolve each tick's transform in the ruler's local axes.
        let ruler = |along: f32, across: f32| {
            let unit = std::f32::consts::FRAC_1_SQRT_2;
            (
                12.0 + (along + across) * unit,
                12.0 + (across - along) * unit,
            )
        };
        self.fill(
            &[
                ruler(-11.2, -3.65),
                ruler(11.2, -3.65),
                ruler(11.2, 3.65),
                ruler(-11.2, 3.65),
            ],
            self.palette.icons.gold.base,
        );
        for (index, along) in [-8.45, -5.7, -2.85, 0.0, 2.8, 5.65, 8.45]
            .into_iter()
            .enumerate()
        {
            let depth = if index % 2 == 0 { 1.85 } else { 3.3 };
            self.fill(
                &[
                    ruler(along - 0.5, -3.65),
                    ruler(along + 0.5, -3.65),
                    ruler(along + 0.5, -3.65 + depth),
                    ruler(along - 0.5, -3.65 + depth),
                ],
                self.palette.icons.gold_detail,
            );
        }
    }
}

fn arc(x: f32, y: f32, radius: f32, start: f32, end: f32) -> Vec<(f32, f32)> {
    (0..=24)
        .map(|step| {
            let angle = start + (end - start) * step as f32 / 24.0;
            let (sin, cos) = angle.to_radians().sin_cos();
            (x + radius * cos, y + radius * sin)
        })
        .collect::<Vec<_>>()
}

/// The program's logo (the same shapes as the application icon, see `logo_raster.rs`).
pub fn logo(ui: &mut egui::Ui, height: f32) {
    use crate::logo_raster::{BOUNDS, SHAPES};
    let aspect = ((BOUNDS[2] - BOUNDS[0]) / (BOUNDS[3] - BOUNDS[1])) as f32;
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(height * aspect, height), egui::Sense::hover());
    let p = ui.painter();
    let k = rect.height() / (BOUNDS[3] - BOUNDS[1]) as f32;
    for (points, [r, g, b]) in SHAPES {
        p.add(Shape::convex_polygon(
            points
                .iter()
                .map(|&(x, y)| {
                    Pos2::new(
                        rect.min.x + (x - BOUNDS[0]) as f32 * k,
                        rect.min.y + (y - BOUNDS[1]) as f32 * k,
                    )
                })
                .collect(),
            Color32::from_rgb(r, g, b),
            Stroke::NONE,
        ));
    }
}
