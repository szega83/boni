//! Controls for the Image menu dialogs (and the Effects menu's dialogs): all built from the shared parts of `dialog_kit`.

use super::*;
use crate::dialog_kit::{self as kit, ButtonKind, Footer, FooterAction};

/// A "W" / "H" labelled pair of number fields (not linked).
fn size_pair(ui: &mut egui::Ui, w: &mut u32, h: &mut u32, max: u32) {
    ui.label(egui::RichText::new(crate::i18n::tr("W")).color(kit::muted()));
    kit::number_field(ui, w, 1..=max, "");
    ui.label(egui::RichText::new(crate::i18n::tr("H")).color(kit::muted()));
    kit::number_field(ui, h, 1..=max, "px");
}

fn draw_side_by_side(p: &egui::Painter, r: egui::Rect, col: egui::Color32) {
    let w = (r.width() - 6.0) / 2.0;
    for k in 0..2 {
        p.rect_filled(
            egui::Rect::from_min_size(
                r.min + egui::vec2(k as f32 * (w + 6.0), 0.0),
                egui::vec2(w, r.height()),
            ),
            3.0,
            col,
        );
    }
}

fn draw_stacked(p: &egui::Painter, r: egui::Rect, col: egui::Color32) {
    let h = (r.height() - 4.0) / 2.0;
    for k in 0..2 {
        p.rect_filled(
            egui::Rect::from_min_size(
                r.min + egui::vec2(r.width() * 0.25, k as f32 * (h + 4.0)),
                egui::vec2(r.width() * 0.5, h),
            ),
            3.0,
            col,
        );
    }
}

impl ImgDlg {
    /// The label of the main button.
    pub(super) fn action_label(&self) -> &'static str {
        match self {
            ImgDlg::New { .. } | ImgDlg::Pano { .. } | ImgDlg::Tiles { .. } => "Create",
            ImgDlg::Replace { .. } => "Replace",
            ImgDlg::Bubble { .. } => "Insert",
            _ => "Apply",
        }
    }

    fn ui_new(
        ui: &mut egui::Ui,
        w: &mut u32,
        h: &mut u32,
        bpp: &mut u32,
        color: &mut [u8; 3],
        transparent: &mut bool,
        gray: &mut bool,
    ) {
        kit::form(ui, "newimg", |f| {
            f.row("Size", |ui| size_pair(ui, w, h, 20000));
            f.row("Colours", |ui| {
                egui::ComboBox::from_id_salt("newbpp")
                    .width(250.0)
                    .selected_text(crate::i18n::tr(match *bpp {
                        4 => "16 colours (4 BPP)",
                        8 => "256 colours (8 BPP)",
                        32 => "16.7 million colours (32 BPP, with alpha layer)",
                        _ => "16.7 million colours (24 BPP)",
                    }))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(bpp, 4, crate::i18n::tr("16 colours (4 BPP)"));
                        ui.selectable_value(bpp, 8, crate::i18n::tr("256 colours (8 BPP)"));
                        ui.selectable_value(
                            bpp,
                            24,
                            crate::i18n::tr("16.7 million colours (24 BPP)"),
                        );
                        ui.selectable_value(
                            bpp,
                            32,
                            crate::i18n::tr("16.7 million colours (32 BPP, with alpha layer)"),
                        );
                    });
            });
            f.row("Background", |ui| {
                crate::colorpick::color_button(ui, color);
                ui.add_enabled(
                    *bpp == 32,
                    egui::Checkbox::new(transparent, crate::i18n::tr("Transparent")),
                );
            });
        });
        ui.checkbox(gray, crate::i18n::tr("Make greyscale image"));
    }

    fn ui_pano(
        ui: &mut egui::Ui,
        files: &mut Vec<PathBuf>,
        vertical: &mut bool,
        space: &mut u32,
        color: &mut [u8; 3],
        names: &mut bool,
    ) {
        kit::section(ui, "Input images");
        let mut remove = None;
        let mut swap = None;
        egui::Frame::new()
            .fill(kit::recess())
            .stroke(egui::Stroke::new(1.0, crate::theme::pal().outline))
            .corner_radius(egui::CornerRadius::same(kit::tokens::CONTROL_RADIUS))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if files.is_empty() {
                    kit::empty_state(ui, "No images yet. Use Add images.", 110.0);
                }
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (i, f) in files.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(
                                    f.file_name()
                                        .map(|s| s.to_string_lossy().to_string())
                                        .unwrap_or_default(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("\u{2715}").clicked() {
                                            remove = Some(i);
                                        }
                                        if ui.small_button("\u{2193}").clicked()
                                            && i + 1 < files.len()
                                        {
                                            swap = Some((i, i + 1));
                                        }
                                        if ui.small_button("\u{2191}").clicked() && i > 0 {
                                            swap = Some((i, i - 1));
                                        }
                                    },
                                );
                            });
                        }
                    });
            });
        if let Some((a, b)) = swap {
            files.swap(a, b);
        }
        if let Some(i) = remove {
            files.remove(i);
        }
        ui.horizontal(|ui| {
            if kit::button(ui, "Add images", ButtonKind::Secondary, true).clicked() {
                crate::filedlg::start(
                    ui.ctx(),
                    "pano_add",
                    crate::filedlg::Spec::new(crate::filedlg::Kind::Files)
                        .filter("Images", IMAGE_EXTS),
                );
            }
            if let Some(list) = crate::filedlg::poll("pano_add") {
                files.extend(list);
            }
            if kit::button(ui, "Sort images", ButtonKind::Secondary, true).clicked() {
                files.sort_by(|a, b| {
                    natural_cmp(
                        &a.to_string_lossy().to_lowercase(),
                        &b.to_string_lossy().to_lowercase(),
                    )
                });
            }
            if kit::button(ui, "Remove images", ButtonKind::Tertiary, true).clicked() {
                files.clear();
            }
        });
        kit::section(ui, "Arrangement");
        let mut dir = *vertical as usize;
        if kit::choice_tiles(
            ui,
            &mut dir,
            &[
                ("Side by side", draw_side_by_side),
                ("One under the other", draw_stacked),
            ],
        ) {
            *vertical = dir == 1;
        }
        kit::form(ui, "pano", |f| {
            f.number("Spacing", space, 0..=1000, "px");
            f.row("Space colour", |ui| {
                crate::colorpick::color_button(ui, color);
            });
        });
        ui.checkbox(names, crate::i18n::tr("Insert file name into image"));
    }

    fn ui_rotate(
        ui: &mut egui::Ui,
        deg: &mut f32,
        fill: &mut [u8; 3],
        transparent: &mut bool,
        expand: &mut bool,
    ) {
        kit::form(ui, "rotate", |f| {
            f.row("Angle", |ui| {
                let mut s = crate::theme::Slider::new(deg, -180.0..=180.0)
                    .step_by(0.1)
                    .suffix(" \u{b0}")
                    .mark(0.0);
                s = s.text("");
                let resp = crate::theme::slider(ui, s);
                if resp.double_clicked() {
                    *deg = 0.0;
                }
            });
            f.row("Presets", |ui| {
                let presets = [-90.0, 0.0, 90.0, 180.0];
                // (no segment is lit while the angle is not one of the presets)
                let mut at = presets
                    .iter()
                    .position(|v| (*deg - v).abs() < 0.05)
                    .unwrap_or(usize::MAX);
                if kit::segmented(
                    ui,
                    &mut at,
                    &["-90\u{b0}", "0\u{b0}", "+90\u{b0}", "180\u{b0}"],
                ) {
                    *deg = presets[at];
                }
            });
            f.row("Background", |ui| {
                ui.add_enabled_ui(!*transparent, |ui| crate::colorpick::color_button(ui, fill));
                ui.checkbox(transparent, crate::i18n::tr("Transparent"));
            });
        });
        ui.checkbox(
            expand,
            crate::i18n::tr("Enlarge the canvas so nothing is cut off"),
        );
    }

    fn ui_shape(
        ui: &mut egui::Ui,
        kind: &mut usize,
        radius: &mut u32,
        shadow: &mut bool,
        dx: &mut i32,
        dy: &mut i32,
        blur: &mut u32,
        scolor: &mut [u8; 3],
        sopacity: &mut u8,
        bg: &mut [u8; 3],
        transparent: &mut bool,
    ) {
        kit::form(ui, "shape", |f| {
            f.row("Shape", |ui| {
                egui::ComboBox::from_id_salt("shapekind")
                    .width(180.0)
                    .selected_text(crate::i18n::tr(SHAPE_NAMES[(*kind).min(5)]))
                    .show_ui(ui, |ui| {
                        for (i, n) in SHAPE_NAMES.iter().enumerate() {
                            ui.selectable_value(kind, i, crate::i18n::tr(n));
                        }
                    });
            });
            if *kind == 1 {
                f.slider("Corner radius", radius, 0..=1000, "px", Some(0));
            }
            f.row("Background", |ui| {
                ui.add_enabled_ui(!*transparent, |ui| crate::colorpick::color_button(ui, bg));
                ui.checkbox(transparent, crate::i18n::tr("Transparent"));
            });
        });
        ui.checkbox(shadow, crate::i18n::tr("Drop shadow"));
        if *shadow {
            kit::form(ui, "shadow", |f| {
                f.row("Offset", |ui| {
                    ui.label(egui::RichText::new("X").color(kit::muted()));
                    kit::number_field(ui, dx, -200..=200, "");
                    ui.label(egui::RichText::new("Y").color(kit::muted()));
                    kit::number_field(ui, dy, -200..=200, "px");
                });
                f.number("Blur", blur, 0..=100, "px");
                f.row("Colour", |ui| {
                    crate::colorpick::color_button(ui, scolor);
                });
                f.slider("Strength", sopacity, 0..=100, "%", Some(60));
            });
        }
    }

    fn ui_stained(ui: &mut egui::Ui, p: &mut effects_dlg::StainedParams) {
        kit::form(ui, "stained", |f| {
            f.row("Piece size", |ui| {
                crate::theme::slider(
                    ui,
                    crate::theme::Slider::new(&mut p.size, 2..=999).logarithmic(true),
                );
            });
            f.row("Lines", |ui| {
                ui.checkbox(&mut p.lines, crate::i18n::tr("Draw lines"));
            });
            f.row_enabled(p.lines, "Line colour", |ui| {
                crate::colorpick::color_button(ui, &mut p.color);
            });
            f.slider_enabled(
                p.lines,
                "Line thickness",
                &mut p.thickness,
                1..=50,
                "px",
                Some(3),
            );
        });
        ui.checkbox(
            &mut p.init,
            crate::i18n::tr("Start from a regular grid of pieces"),
        );
        ui.checkbox(
            &mut p.relax,
            crate::i18n::tr("Relax (make the pieces more even)"),
        );
    }

    fn ui_skew(ui: &mut egui::Ui, p: &mut effects_dlg::SkewParams) {
        kit::form(ui, "skew", |f| {
            f.slider("Horizontal", &mut p.x, -256..=256, "", Some(0));
            f.slider("Vertical", &mut p.y, -256..=256, "", Some(0));
            f.row("Background", |ui| {
                crate::colorpick::color_button(ui, &mut p.color);
            });
        });
        ui.checkbox(
            &mut p.old_canvas,
            crate::i18n::tr("Keep the old canvas size"),
        );
        ui.checkbox(
            &mut p.old_image,
            crate::i18n::tr("Show the old image behind the skewed one"),
        );
    }

    fn ui_tilt(ui: &mut egui::Ui, p: &mut effects_dlg::TiltParams) {
        kit::form(ui, "tilt", |f| {
            f.row("Mode", |ui| {
                egui::ComboBox::from_id_salt("tiltmode")
                    .width(180.0)
                    .selected_text(crate::i18n::tr(
                        effects_dlg::TILT_MODES[p.mode.clamp(0, 2) as usize],
                    ))
                    .show_ui(ui, |ui| {
                        for (i, n) in effects_dlg::TILT_MODES.iter().enumerate() {
                            ui.selectable_value(&mut p.mode, i as i32, crate::i18n::tr(n));
                        }
                    });
            });
            f.slider("Focus area", &mut p.focus, 1..=99, "%", None);
            f.slider("Blur", &mut p.blur, 1..=200, "", None);
            f.slider("Contrast", &mut p.contrast, -100..=100, "", Some(0));
            f.slider("Saturation", &mut p.saturation, -100..=200, "", Some(0));
        });
    }

    fn ui_bubble(
        ui: &mut egui::Ui,
        p: &mut effects_dlg::BubbleParams,
        region: &mut Option<(u32, u32, u32, u32)>,
    ) {
        let free = region.is_none();
        kit::form(ui, "bubble_shape", |f| {
            f.row("Shape", |ui| {
                let mut shape = p.shape.clamp(0, 1) as usize;
                if kit::segmented(ui, &mut shape, &effects_dlg::BUBBLE_SHAPES) {
                    p.shape = shape as i32;
                }
            });
            if p.shape == 1 {
                f.slider("Corner radius", &mut p.corner, 0..=200, "", None);
            }
            if free {
                f.row("Size", |ui| {
                    ui.label(egui::RichText::new(crate::i18n::tr("W")).color(kit::muted()));
                    kit::number_field(ui, &mut p.width, 20..=4000, "");
                    ui.label(egui::RichText::new(crate::i18n::tr("H")).color(kit::muted()));
                    kit::number_field(ui, &mut p.height, 20..=4000, "px");
                });
                f.slider("Position X", &mut p.pos_x, 0..=100, "%", Some(50));
                f.slider("Position Y", &mut p.pos_y, 0..=100, "%", Some(50));
            }
        });
        if !free {
            kit::hint(ui, "The bubble takes the selection's rectangle.");
        }
        kit::divider(ui);
        kit::form(ui, "bubble_look", |f| {
            f.row("Colours", |ui| {
                ui.label(egui::RichText::new(crate::i18n::tr("Fill")).color(kit::muted()));
                crate::colorpick::color_button(ui, &mut p.fill);
                ui.add_space(8.0);
                ui.label(egui::RichText::new(crate::i18n::tr("Border")).color(kit::muted()));
                crate::colorpick::color_button(ui, &mut p.border_color);
            });
            f.slider("Border thickness", &mut p.border, 0..=30, "px", Some(3));
        });
        kit::divider(ui);
        kit::form(ui, "bubble_tail", |f| {
            f.row_tall("Tail", |ui| {
                let values = [2, 21, 1, 23, 0, 14, 3, 34, 4];
                kit::code_grid(ui, &mut p.tail_pos, values, true);
            });
            if p.tail_pos != 0 {
                f.slider("Width", &mut p.tail_width, 4..=300, "", None);
                f.slider("Length", &mut p.tail_length, 4..=400, "", None);
            }
        });
        if p.tail_pos != 0 {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut p.curved, crate::i18n::tr("Curved tail"));
                ui.checkbox(
                    &mut p.think,
                    crate::i18n::tr("Thought bubble (circles instead of a tail)"),
                );
            });
        }
    }

    fn ui_blur(ui: &mut egui::Ui, amount: &mut i32) {
        kit::form(ui, "blur", |f| {
            f.slider("Amount", amount, 1..=99, "", None);
        });
    }

    fn ui_frame(
        ui: &mut egui::Ui,
        uniform: &mut bool,
        w: &mut [u32; 4],
        color: &mut [u8; 3],
        outside: &mut bool,
    ) {
        // the four widths around a small picture (with linked sides one number does for all); beside it the link and the colour
        ui.horizontal_top(|ui| {
            let (fw, fh) = (kit::tokens::NUMBER_W, kit::m().input_h);
            let size = if *uniform {
                egui::vec2(fw + 24.0, fh + 46.0)
            } else {
                egui::vec2(fw * 2.0 + 96.0, fh * 2.0 + 44.0)
            };
            let (area, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let pic_h = 36.0;
            let pic = if *uniform {
                egui::Rect::from_center_size(
                    egui::pos2(area.center().x, area.bottom() - pic_h / 2.0 - 8.0),
                    egui::vec2(fw - 8.0, pic_h),
                )
            } else {
                egui::Rect::from_center_size(area.center(), egui::vec2(72.0, pic_h))
            };
            ui.painter().rect_filled(
                pic.expand(7.0),
                3.0,
                crate::theme::pal().sel_border.gamma_multiply(0.55),
            );
            ui.painter()
                .rect_filled(pic, 2.0, kit::muted().gamma_multiply(0.45));
            let put = |ui: &mut egui::Ui, centre: egui::Pos2, v: &mut u32| {
                let r = egui::Rect::from_center_size(centre, egui::vec2(fw, fh));
                // (a child ui does not move the cursor of the dialog)
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
                kit::number_field(&mut child, v, 0..=2000, "");
            };
            if *uniform {
                put(
                    ui,
                    egui::pos2(area.center().x, area.top() + fh / 2.0),
                    &mut w[0],
                );
            } else {
                put(
                    ui,
                    egui::pos2(area.center().x, area.top() + fh / 2.0),
                    &mut w[1],
                );
                put(
                    ui,
                    egui::pos2(area.left() + fw / 2.0, area.center().y),
                    &mut w[0],
                );
                put(
                    ui,
                    egui::pos2(area.right() - fw / 2.0, area.center().y),
                    &mut w[2],
                );
                put(
                    ui,
                    egui::pos2(area.center().x, area.bottom() - fh / 2.0),
                    &mut w[3],
                );
            }
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let mut linked = *uniform;
                    if kit::link_toggle(ui, &mut linked, "Same width on all sides") {
                        *uniform = linked;
                        if linked {
                            *w = [w[0]; 4];
                        }
                    }
                    ui.label(egui::RichText::new(crate::i18n::tr("Linked")).color(kit::muted()));
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Colour"));
                    crate::colorpick::color_button(ui, color);
                });
                kit::hint(ui, "in pixels");
            });
        });
        kit::divider(ui);
        ui.radio_value(
            outside,
            true,
            crate::i18n::tr("Add the frame around the image (image gets bigger)"),
        );
        ui.radio_value(
            outside,
            false,
            crate::i18n::tr("Paint the frame over the image edges"),
        );
    }

    fn ui_alpha(
        ui: &mut egui::Ui,
        mode: &mut usize,
        color: &mut [u8; 3],
        tol: &mut u8,
        level: &mut u8,
    ) {
        ui.radio_value(mode, 0, crate::i18n::tr("Set new colour as transparent:"));
        if *mode == 0 {
            kit::form(ui, "alpha0", |f| {
                f.row("Colour", |ui| {
                    crate::colorpick::color_button(ui, color);
                });
                f.slider("Tolerance", tol, 0..=TRANSPARENT_TOL_MAX, "", Some(0));
            });
            kit::hint(ui, "Click in the picture to choose the colour.");
        }
        ui.radio_value(
            mode,
            1,
            crate::i18n::tr("Alpha layer/colour to window colour"),
        );
        ui.radio_value(mode, 2, crate::i18n::tr("Alpha layer/colour to colour:"));
        if *mode == 2 {
            kit::form(ui, "alpha2", |f| {
                f.row("Colour", |ui| {
                    crate::colorpick::color_button(ui, color);
                });
            });
        }
        ui.radio_value(
            mode,
            3,
            crate::i18n::tr("Opacity/Intensity level of the whole image:"),
        );
        if *mode == 3 {
            kit::form(ui, "alpha3", |f| {
                f.slider("Opacity", level, 0..=100, "%", Some(100));
            });
        }
    }

    fn ui_replace(
        ui: &mut egui::Ui,
        from: &mut [u8; 3],
        to: &mut [u8; 3],
        tol: &mut u8,
        keep_shading: &mut bool,
    ) {
        kit::form(ui, "repl", |f| {
            f.row("Replace", |ui| {
                crate::colorpick::color_button(ui, from);
            });
            f.row("With", |ui| {
                crate::colorpick::color_button(ui, to);
            });
            f.slider("Tolerance", tol, 0..=255, "", Some(0));
        });
        ui.checkbox(
            keep_shading,
            crate::i18n::tr("Keep shading (move nearby colours by the same difference)"),
        );
        kit::hint(ui, "Click in the picture to choose the colour to replace.");
    }

    fn ui_tiles(
        ui: &mut egui::Ui,
        cols: &mut u32,
        rows: &mut u32,
        space: &mut u32,
        color: &mut [u8; 3],
    ) {
        kit::form(ui, "tiles", |f| {
            f.row("Copies", |ui| {
                ui.label(egui::RichText::new(crate::i18n::tr("Columns")).color(kit::muted()));
                kit::number_field(ui, cols, 1..=100, "");
                ui.label(egui::RichText::new(crate::i18n::tr("Rows")).color(kit::muted()));
                kit::number_field(ui, rows, 1..=100, "");
            });
            f.number("Space between", space, 0..=1000, "px");
            f.row("Space colour", |ui| {
                crate::colorpick::color_button(ui, color);
            });
        });
    }

    /// Draws the dialog's controls and its footer; returns 0 = still open, 1 = the main action, 2 = cancel.
    pub(super) fn ui(&mut self, ui: &mut egui::Ui) -> i32 {
        match self {
            ImgDlg::New {
                w,
                h,
                bpp,
                color,
                transparent,
                gray,
            } => Self::ui_new(ui, w, h, bpp, color, transparent, gray),
            ImgDlg::Pano {
                files,
                vertical,
                space,
                color,
                names,
            } => Self::ui_pano(ui, files, vertical, space, color, names),
            ImgDlg::Rotate {
                deg,
                fill,
                transparent,
                expand,
                ..
            } => Self::ui_rotate(ui, deg, fill, transparent, expand),
            ImgDlg::Shape {
                kind,
                radius,
                shadow,
                dx,
                dy,
                blur,
                scolor,
                sopacity,
                bg,
                transparent,
                ..
            } => Self::ui_shape(
                ui,
                kind,
                radius,
                shadow,
                dx,
                dy,
                blur,
                scolor,
                sopacity,
                bg,
                transparent,
            ),
            ImgDlg::Browser { .. } => {} // drawn in the side bar, see `browser_ui`
            ImgDlg::Stained { p, .. } => Self::ui_stained(ui, p),
            ImgDlg::Skew { p, .. } => Self::ui_skew(ui, p),
            ImgDlg::Tilt { p, .. } => Self::ui_tilt(ui, p),
            ImgDlg::Bubble { p, region, .. } => Self::ui_bubble(ui, p, region),
            ImgDlg::Blur { amount, .. } => Self::ui_blur(ui, amount),
            ImgDlg::Frame {
                uniform,
                w,
                color,
                outside,
                ..
            } => Self::ui_frame(ui, uniform, w, color, outside),
            ImgDlg::Alpha {
                mode,
                color,
                tol,
                level,
                ..
            } => Self::ui_alpha(ui, mode, color, tol, level),
            ImgDlg::Replace {
                from,
                to,
                tol,
                keep_shading,
                ..
            } => Self::ui_replace(ui, from, to, tol, keep_shading),
            ImgDlg::Tiles {
                cols,
                rows,
                space,
                color,
            } => Self::ui_tiles(ui, cols, rows, space, color),
        }
        let ok = match self {
            ImgDlg::Pano { files, .. } => !files.is_empty(),
            _ => true,
        };
        match kit::footer(
            ui,
            Footer::new()
                .primary(self.action_label())
                .secondary("Cancel")
                .primary_enabled(ok),
        ) {
            FooterAction::Primary => 1,
            FooterAction::Secondary => 2,
            _ => 0,
        }
    }
}
