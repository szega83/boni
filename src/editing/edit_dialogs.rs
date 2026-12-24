//! The small dialogs of the Edit menu: custom selection, paste counter, insert text, insert overlay/watermark.

use super::*;
use crate::edit::*;

use crate::dialog_kit::{self as kit, ButtonKind, DialogWindow, Footer, FooterAction};

fn code(action: FooterAction) -> i32 {
    match action {
        FooterAction::Primary => 1,
        FooterAction::Secondary => 2,
        _ => 0,
    }
}

impl App {
    pub(crate) fn edit_dialog(&mut self, ctx: &egui::Context, dlg: Dialog) {
        match dlg {
            Dialog::CustomSel { x, y, w, h } => self.edit_custom_sel(ctx, x, y, w, h),
            Dialog::PasteCounter { n } => self.edit_paste_counter(ctx, n),
            Dialog::Text { base, p } => self.edit_text(ctx, base, p),
            Dialog::Overlay { base, p } => self.edit_overlay(ctx, base, p),
            other => self.dialog = other,
        }
    }

    pub(crate) fn edit_custom_sel(
        &mut self,
        ctx: &egui::Context,
        mut x: u32,
        mut y: u32,
        mut w: u32,
        mut h: u32,
    ) {
        let (iw, ih) = self
            .image_size()
            .map(|(a, b)| (a as u32, b as u32))
            .unwrap_or((1, 1));
        let mut result = 0;
        let shown = DialogWindow::modal("Custom selection")
            .width(340.0)
            .show(ctx, |ui| {
                kit::hint(
                    ui,
                    &crate::i18n::tr(&format!("Picture size: {} x {} pixels", iw, ih)),
                );
                kit::form(ui, "csel", |f| {
                    f.row("Position", |ui| {
                        ui.label(egui::RichText::new("X").color(kit::muted()));
                        kit::number_field(ui, &mut x, 0..=iw.saturating_sub(1), "");
                        ui.label(egui::RichText::new("Y").color(kit::muted()));
                        kit::number_field(ui, &mut y, 0..=ih.saturating_sub(1), "px");
                    });
                    f.row("Size", |ui| {
                        ui.label(egui::RichText::new(crate::i18n::tr("W")).color(kit::muted()));
                        kit::number_field(ui, &mut w, 1..=iw, "");
                        ui.label(egui::RichText::new(crate::i18n::tr("H")).color(kit::muted()));
                        kit::number_field(ui, &mut h, 1..=ih, "px");
                    });
                });
                code(kit::footer(
                    ui,
                    Footer::new().primary("Select").secondary("Cancel"),
                ))
            });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => {
                let w = w.min(iw.saturating_sub(x)).max(1);
                let h = h.min(ih.saturating_sub(y)).max(1);
                self.set_selection_rect(x, y, w, h);
            }
            2 => {}
            _ => self.dialog = Dialog::CustomSel { x, y, w, h },
        }
    }

    pub(crate) fn edit_paste_counter(&mut self, ctx: &egui::Context, mut n: u32) {
        let mut result = 0;
        let shown = DialogWindow::modal("Paste counter").width(360.0).show(ctx, |ui| {
            kit::hint(ui, &crate::i18n::tr(&format!("Pictures pasted as new image are named {PASTE_NAME} (# = one digit of the counter).")));
            kit::form(ui, "pcounter", |f| {
                f.number("Next number", &mut n, 0..=99_999_999, "");
            });
            code(kit::footer(ui, Footer::new().primary("Apply").secondary("Cancel")))
        });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => self.paste_counter = n,
            2 => {}
            _ => self.dialog = Dialog::PasteCounter { n },
        }
    }

    pub(crate) fn edit_text(
        &mut self,
        ctx: &egui::Context,
        base: RgbaImage,
        mut p: edit::TextParams,
    ) {
        let before = (
            p.text.clone(),
            p.size,
            p.color,
            p.x,
            p.y,
            p.bg_on,
            p.bg,
            p.opacity,
            p.bg_opacity,
            p.bold,
            p.mono,
        );
        let mut result = 0;
        let shown = DialogWindow::tool("Insert text").show(ctx, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut p.text)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .margin(egui::Margin::symmetric(8, 6)),
            );
            kit::form(ui, "txt_type", |f| {
                f.row("Font", |ui| {
                    let mut font = p.mono as usize;
                    if kit::segmented(ui, &mut font, &["Sans", "Monospace"]) {
                        p.mono = font == 1;
                    }
                    ui.checkbox(&mut p.bold, i18n::tr("Bold"));
                });
                f.row("Size", |ui| {
                    kit::number_field(ui, &mut p.size, 6.0..=500.0, "px");
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(i18n::tr("Text colour")).color(kit::muted()));
                    crate::colorpick::color_button(ui, &mut p.color);
                });
                let mut t_tr = 100 - p.opacity;
                f.slider("Transparency", &mut t_tr, 0..=100, "%", Some(0));
                p.opacity = 100 - t_tr;
            });
            ui.checkbox(&mut p.bg_on, i18n::tr("Fill a box behind the text"));
            if p.bg_on {
                kit::form(ui, "txt_bg", |f| {
                    f.row("Colour", |ui| {
                        crate::colorpick::color_button(ui, &mut p.bg);
                    });
                    let mut b_tr = 100 - p.bg_opacity;
                    f.slider("Transparency", &mut b_tr, 0..=100, "%", Some(0));
                    p.bg_opacity = 100 - b_tr;
                });
            }
            kit::divider(ui);
            kit::form(ui, "txt_pos", |f| {
                f.row("Position", |ui| {
                    ui.label(egui::RichText::new("X").color(kit::muted()));
                    ui.add_sized(
                        egui::vec2(kit::tokens::NUMBER_W, kit::m().input_h),
                        egui::DragValue::new(&mut p.x),
                    );
                    ui.label(egui::RichText::new("Y").color(kit::muted()));
                    ui.add_sized(
                        egui::vec2(kit::tokens::NUMBER_W, kit::m().input_h),
                        egui::DragValue::new(&mut p.y),
                    );
                });
            });
            kit::hint(ui, "Click into the picture to place the text.");
            code(kit::footer(
                ui,
                Footer::new()
                    .primary("Insert")
                    .secondary("Cancel")
                    .enter_confirms(false),
            ))
        });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        let after = (
            p.text.clone(),
            p.size,
            p.color,
            p.x,
            p.y,
            p.bg_on,
            p.bg,
            p.opacity,
            p.bg_opacity,
            p.bold,
            p.mono,
        );
        if after != before {
            let img = render_text(&base, &p);
            self.set_preview(img);
        }
        match result {
            1 => self.finish_preview(base, true),
            2 => self.finish_preview(base, false),
            _ => self.dialog = Dialog::Text { base, p },
        }
    }

    pub(crate) fn edit_overlay(
        &mut self,
        ctx: &egui::Context,
        base: RgbaImage,
        mut p: edit::OverlayParams,
    ) {
        let region = self
            .sel_rect_px()
            .unwrap_or((0, 0, base.width(), base.height()));
        let before = (
            p.use_color,
            p.color,
            p.path.clone(),
            p.opacity,
            p.scale,
            p.anchor,
        );
        let applies_inside = self.sel.is_some();
        let mut result = 0;
        let shown = DialogWindow::tool("Overlay / watermark").show(ctx, |ui| {
            let mut mode = p.use_color as usize;
            if kit::segmented(ui, &mut mode, &["Image", "Colour"]) {
                p.use_color = mode == 1;
            }
            kit::form(ui, "overlay", |f| {
                if p.use_color {
                    f.row("Colour", |ui| {
                        crate::colorpick::color_button(ui, &mut p.color);
                    });
                } else {
                    f.row_tall("Image", |ui| {
                        if let Some(img) = &p.img {
                            overlay_thumbnail(ui, p.path.as_deref(), img);
                        }
                        ui.vertical(|ui| {
                            if kit::button(ui, "Choose image...", ButtonKind::Secondary, true)
                                .clicked()
                            {
                                filedlg::start(
                                    ctx,
                                    "overlay_image",
                                    filedlg::Spec::new(filedlg::Kind::File)
                                        .filter("Images", IMAGE_EXTS),
                                );
                            }
                            kit::hint(
                                ui,
                                &p.path
                                    .as_ref()
                                    .and_then(|f| f.file_name())
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_else(|| crate::i18n::tr("(no image chosen)")),
                            );
                        });
                        if let Some(Some(f)) = filedlg::poll_one("overlay_image") {
                            if let Ok((img, _, _)) = load_image(&f) {
                                p.img = Some(img);
                                p.path = Some(f);
                            }
                        }
                    });
                    f.slider("Size", &mut p.scale, 5..=400, "%", Some(100));
                    f.row_tall("Position", |ui| {
                        kit::anchor_grid(ui, &mut p.anchor);
                    });
                }
                f.slider("Opacity", &mut p.opacity, 0..=100, "%", Some(100));
            });
            kit::hint(
                ui,
                if applies_inside {
                    "Applied inside the selection."
                } else {
                    "Applied to the whole picture."
                },
            );
            code(kit::footer(
                ui,
                Footer::new().primary("Insert").secondary("Cancel"),
            ))
        });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        let after = (
            p.use_color,
            p.color,
            p.path.clone(),
            p.opacity,
            p.scale,
            p.anchor,
        );
        if after != before || result == 1 {
            let img = render_overlay(&base, region, &p);
            self.set_preview(img);
        }
        match result {
            1 => self.finish_preview(base, true),
            2 => self.finish_preview(base, false),
            _ => self.dialog = Dialog::Overlay { base, p },
        }
    }
}

/// A small picture of the overlay image next to its name (the texture is made once per file).
fn overlay_thumbnail(ui: &mut egui::Ui, path: Option<&std::path::Path>, img: &RgbaImage) {
    let id = egui::Id::NULL.with("overlay_thumb");
    let key = path.map(|p| p.to_path_buf());
    let cached: Option<(Option<PathBuf>, egui::TextureHandle)> = ui.ctx().data(|d| d.get_temp(id));
    let tex = match cached {
        Some((k, t)) if k == key => t,
        _ => {
            let t = DynamicImage::ImageRgba8(img.clone())
                .thumbnail(56, 56)
                .to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [t.width() as usize, t.height() as usize],
                t.as_raw(),
            );
            let tex = ui
                .ctx()
                .load_texture("overlay_thumb", ci, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(id, (key, tex.clone())));
            tex
        }
    };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(56.0, 56.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, kit::recess());
    let r = egui::Rect::from_center_size(rect.center(), tex.resolution_vec2());
    ui.painter().image(
        tex.id(),
        r,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}
