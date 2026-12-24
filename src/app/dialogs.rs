//! Pop-up windows: information, resize, colours, settings, save options ...

use super::*;

use crate::dialog_kit::{self as kit, ButtonKind, DialogWindow, Footer, FooterAction, MessageKind};

/// A footer result as the 0 (still open) / 1 (main action) / 2 (cancel) code the dialogs below work with.
fn code(action: FooterAction) -> i32 {
    match action {
        FooterAction::Primary => 1,
        FooterAction::Secondary => 2,
        _ => 0,
    }
}

/// The title of an error message: what kind of thing went wrong, when the text tells (`lower` is the message in lower case).
fn error_title(lower: &str) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if has(&["not supported", "unsupported", "unknown format"]) {
        "Unsupported image format"
    } else if has(&[
        "write the file",
        "cannot be saved",
        "can't save",
        "could not save",
        "saving",
    ]) {
        "Unable to save file"
    } else if has(&[
        "rename failed",
        "could not delete",
        "file operation",
        "could not move",
        "could not copy",
        "trash",
    ]) {
        "File operation failed"
    } else if has(&["too large", "resize"]) {
        "Unable to resize image"
    } else if has(&["open", "show page", "read the", "decode", "load"]) {
        "Unable to open image"
    } else {
        "Something went wrong"
    }
}

pub(crate) struct ResizeOptions {
    width: u32,
    height: u32,
    keep_aspect: bool,
    percentage: f32,
    by_percentage: bool,
    filter: usize,
}

impl ResizeOptions {
    /// (short name, explanation shown as a tooltip, filter)
    const FILTERS: [(&'static str, &'static str, image::imageops::FilterType); 4] = [
        (
            "Original style",
            "Original style (Lanczos-3 enlarge / area-average shrink)",
            image::imageops::FilterType::Lanczos3,
        ),
        (
            "Bicubic",
            "Bicubic (Catmull-Rom)",
            image::imageops::FilterType::CatmullRom,
        ),
        (
            "Bilinear",
            "Bilinear",
            image::imageops::FilterType::Triangle,
        ),
        (
            "Nearest (fast)",
            "Nearest (fast)",
            image::imageops::FilterType::Nearest,
        ),
    ];

    pub(crate) fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            keep_aspect: true,
            percentage: 100.0,
            by_percentage: false,
            filter: 0,
        }
    }

    fn selected_filter(&self) -> (&'static str, image::imageops::FilterType) {
        let (name, _, filter) = Self::FILTERS[self.filter.min(Self::FILTERS.len() - 1)];
        (name, filter)
    }

    /// The whole content of the resize dialog.
    fn ui(&mut self, ui: &mut egui::Ui, original: (u32, u32)) {
        let (ow, oh) = original;
        kit::hint(
            ui,
            &crate::i18n::tr(&format!("Original size: {} x {} pixels", ow, oh)),
        );
        let mut mode = self.by_percentage as usize;
        if kit::segmented(ui, &mut mode, &["Pixels", "Percentage"]) {
            self.by_percentage = mode == 1;
        }
        kit::form(ui, "resize", |f| {
            if self.by_percentage {
                if f.slider("Scale", &mut self.percentage, 1.0..=400.0, "%", Some(100.0)) {
                    let scale =
                        |side: u32| ((side as f32 * self.percentage / 100.0).round() as u32).max(1);
                    (self.width, self.height) = (scale(ow), scale(oh));
                }
            } else {
                let (mut w_changed, mut h_changed) = (false, false);
                f.row("Size", |ui| {
                    ui.label(egui::RichText::new(crate::i18n::tr("W")).color(kit::muted()));
                    w_changed = kit::number_field(ui, &mut self.width, 1..=30000, "");
                    kit::link_toggle(ui, &mut self.keep_aspect, "Keep the proportions");
                    ui.label(egui::RichText::new(crate::i18n::tr("H")).color(kit::muted()));
                    h_changed = kit::number_field(ui, &mut self.height, 1..=30000, "px");
                });
                if self.keep_aspect {
                    if w_changed {
                        self.height =
                            ((self.width as f64 * oh as f64 / ow as f64).round() as u32).max(1);
                    } else if h_changed {
                        self.width =
                            ((self.height as f64 * ow as f64 / oh as f64).round() as u32).max(1);
                    }
                }
            }
            f.row("Method", |ui| {
                let tip = Self::FILTERS[self.filter.min(Self::FILTERS.len() - 1)].1;
                egui::ComboBox::from_id_salt("resize_filter")
                    .width(200.0)
                    .selected_text(crate::i18n::tr(self.selected_filter().0))
                    .show_ui(ui, |ui| {
                        for (i, (name, long, _)) in Self::FILTERS.iter().enumerate() {
                            ui.selectable_value(&mut self.filter, i, crate::i18n::tr(name))
                                .on_hover_text(crate::i18n::tr(long));
                        }
                    })
                    .response
                    .on_hover_text(crate::i18n::tr(tip));
            });
        });
        ui.label(
            egui::RichText::new(crate::i18n::tr(&format!(
                "Result: {} x {} pixels",
                self.width, self.height
            )))
            .strong()
            .size(15.0)
            .color(crate::theme::pal().ink),
        );
    }
}

impl App {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        let dlg = std::mem::replace(&mut self.dialog, Dialog::None);
        match dlg {
            Dialog::None => {}
            Dialog::Img(d) => self.img_dialog(ctx, d),
            d @ (Dialog::FullscreenOpts | Dialog::GotoPage { .. } | Dialog::PageThumbs { .. }) => {
                self.view_dialog(ctx, d)
            }
            Dialog::Associations { checked, msg } => self.dialog_associations(ctx, checked, msg),
            d @ (Dialog::Text { .. }
            | Dialog::Overlay { .. }
            | Dialog::CustomSel { .. }
            | Dialog::PasteCounter { .. }) => self.edit_dialog(ctx, d),
            Dialog::Message(m) => self.dialog_message(ctx, m),
            Dialog::Help => self.help_dialog(ctx, false),
            Dialog::Shortcuts => self.help_dialog(ctx, true),
            Dialog::About => self.dialog_about(ctx),
            Dialog::Info { colors } => self.dialog_info(ctx, colors),
            Dialog::Properties => self.dialog_properties(ctx),
            Dialog::JpgSave { path, quality, doc } => self.dialog_jpg_save(ctx, path, quality, doc),
            Dialog::SaveChanges { then } => self.dialog_save_changes(ctx, then),
            Dialog::Rename { text } => self.dialog_rename(ctx, text),
            Dialog::ConfirmDelete => self.dialog_confirm_delete(ctx),
            Dialog::Resize(options) => self.dialog_resize(ctx, options),
            Dialog::Canvas {
                w,
                h,
                anchor,
                color,
            } => self.dialog_canvas(ctx, w, h, anchor, color),
            Dialog::Increase { target } => self.dialog_increase(ctx, target),
            Dialog::Decrease {
                mode,
                custom,
                dither,
                gray,
            } => self.dialog_decrease(ctx, mode, custom, dither, gray),
            Dialog::Color { base, cp } => self.dialog_color(ctx, base, cp),
        }
    }

    fn dialog_associations(
        &mut self,
        ctx: &egui::Context,
        mut checked: Vec<bool>,
        mut msg: String,
    ) {
        let mut result = 0;
        let shown = DialogWindow::modal("File associations").width(400.0).show(ctx, |ui| {
            kit::hint(ui, "Open these picture types with Boni:");
            egui::Grid::new("assoc").num_columns(5).spacing([14.0, 8.0]).show(ui, |ui| {
                for (i, e) in assoc::EXTS.iter().enumerate() {
                    ui.checkbox(&mut checked[i], format!(".{}", e.0));
                    if i % 5 == 4 {
                        ui.end_row();
                    }
                }
            });
            ui.horizontal(|ui| {
                if kit::button(ui, "Select all", ButtonKind::Secondary, true).clicked() {
                    checked.iter_mut().for_each(|c| *c = true);
                }
                if kit::button(ui, "Select none", ButtonKind::Secondary, true).clicked() {
                    checked.iter_mut().for_each(|c| *c = false);
                }
            });
            kit::hint(ui, "Checked types are opened by Boni; unchecked types that were set by it are released.");
            if !msg.is_empty() {
                kit::message(ui, MessageKind::Info, &msg);
            }
            code(kit::footer(ui, Footer::new().primary("Apply").secondary("Close")))
        });
        result = shown.inner.unwrap_or(result);
        if result == 2 || shown.closed {
            return;
        }
        if result == 1 {
            msg = Self::apply_association_selection(&checked);
        }
        self.dialog = Dialog::Associations { checked, msg };
    }

    fn apply_association_selection(checked: &[bool]) -> String {
        let types = assoc::EXTS.iter().zip(checked);
        let on: Vec<&str> = types
            .clone()
            .filter(|(_, c)| **c)
            .map(|(entry, _)| entry.0)
            .collect();
        let off: Vec<&str> = types
            .filter(|(entry, c)| !**c && assoc::is_associated(entry.0))
            .map(|(entry, _)| entry.0)
            .collect();
        let mut messages = Vec::new();
        for (exts, enable) in [(on, true), (off, false)] {
            if !exts.is_empty() {
                let message = assoc::apply(&exts, enable).unwrap_or_else(|e| e);
                messages.push(crate::i18n::tr(&message));
            }
        }
        if messages.is_empty() {
            return crate::i18n::tr("Nothing to change");
        }
        messages.join(". ")
    }

    fn dialog_message(&mut self, ctx: &egui::Context, m: String) {
        // the first paragraph says what happened; what follows (system messages, paths) is the technical detail
        let (head, details) = match m.split_once("\n\n") {
            Some((h, d)) => (h.trim().to_string(), d.trim().to_string()),
            None => match m.split_once(":\n") {
                Some((h, d)) => (format!("{h}:"), d.trim().to_string()),
                None => (m.clone(), String::new()),
            },
        };
        let lower = m.to_lowercase();
        let is_error = [
            "can't",
            "cannot",
            "could not",
            "failed",
            "not supported",
            "too large",
            "error",
        ]
        .iter()
        .any(|k| lower.contains(k));
        let (title, kind) = if is_error {
            (error_title(&lower), MessageKind::Error)
        } else {
            ("Notice", MessageKind::Info)
        };
        let mut close = false;
        let shown = DialogWindow::modal(title).width(420.0).show(ctx, |ui| {
            kit::message(ui, kind, &head);
            if !details.is_empty() {
                kit::collapsible(ui, "Technical details", false, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(150.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&details)
                                        .monospace()
                                        .size(kit::tokens::SMALL_SIZE),
                                )
                                .wrap()
                                .selectable(true),
                            );
                        });
                });
            }
            let action = kit::footer(ui, {
                let f = Footer::new().primary("Close");
                if details.is_empty() {
                    f
                } else {
                    f.utility("Copy details")
                }
            });
            if action == FooterAction::Utility {
                ui.ctx().copy_text(format!("{head}\n\n{details}"));
            }
            action
        });
        if let Some(FooterAction::Primary | FooterAction::Secondary) = shown.inner {
            close = true;
        }
        if shown.closed {
            close = true;
        }
        if !close {
            self.dialog = Dialog::Message(m);
        }
    }

    fn dialog_about(&mut self, ctx: &egui::Context) {
        let mut keep = true;
        DialogWindow::modal("About Boni")
            .width(380.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(crate::i18n::tr("Boni"))
                        .size(22.0)
                        .strong(),
                );
                // the expansion of the name is a name, not a sentence: it is not translated
                kit::hint(
                    ui,
                    &format!(
                        "BONI Opens Numerous Images \u{b7} {} {}",
                        crate::i18n::tr("Version"),
                        env!("CARGO_PKG_VERSION")
                    ),
                );
                ui.add_space(4.0);
                ui.label(crate::i18n::tr(
                    "Boni is an independent image viewer and editor inspired by IrfanView.",
                ));
                ui.label(crate::i18n::tr(
                    "A cross-platform rebuild of the basic features of a classic image viewer.",
                ));
                kit::hint(
                    ui,
                    "Built with Rust and egui. Works on Linux, Windows and macOS.",
                );
                ui.add_space(4.0);
                ui.label(crate::i18n::tr(
                    "Open images, browse a folder, zoom, rotate, flip, resize, crop,",
                ));
                ui.label(crate::i18n::tr(
                    "adjust colours, view thumbnails, run a slideshow, and save.",
                ));
                if kit::footer(ui, Footer::new().primary("Close")) != FooterAction::None {
                    keep = false;
                }
            });
        if keep {
            self.dialog = Dialog::About;
        }
    }

    fn dialog_info(&mut self, ctx: &egui::Context, colors: usize) {
        let mut keep = true;
        let info = self.info_rows(colors);
        let path = self.doc.as_ref().and_then(|d| d.path.clone());
        let file_keys = [
            "Current file",
            "File name",
            "Directory",
            "Disk size",
            "File date/time",
        ];
        let (file_rows, image_rows): (Vec<_>, Vec<_>) = info
            .into_iter()
            .map(|(k, v)| (k, crate::i18n::tr(&v)))
            .partition(|(k, _)| file_keys.contains(&k.as_str()));
        let shown = DialogWindow::modal("Image information")
            .width(420.0)
            .show(ctx, |ui| {
                kit::section(ui, "File");
                kit::properties(ui, "info_file", &file_rows);
                kit::section(ui, "Image");
                kit::properties(ui, "info_image", &image_rows);
                let mut f = Footer::new().primary("Close");
                if path.is_some() {
                    f = f.utility("Copy path");
                }
                let action = kit::footer(ui, f);
                if action == FooterAction::Utility {
                    if let Some(p) = &path {
                        ui.ctx().copy_text(p.display().to_string());
                    }
                }
                action
            });
        if matches!(
            shown.inner,
            Some(FooterAction::Primary | FooterAction::Secondary)
        ) || shown.closed
        {
            keep = false;
        }
        if keep {
            self.dialog = Dialog::Info { colors };
        }
    }

    fn dialog_properties(&mut self, ctx: &egui::Context) {
        let mut keep = true;
        let tab_id = egui::Id::NULL.with("properties_tab");
        let mut tab: usize = ctx.data(|d| d.get_temp(tab_id)).unwrap_or(0);
        let shown = DialogWindow::workspace("Properties / Settings").width(470.0).scroll(true).show(ctx, |ui| {
            kit::segmented(ui, &mut tab, &["Viewing", "Navigation", "Editing and saving"]);
            ui.add_space(4.0);
            let s = &mut self.s;
            match tab {
                0 => {
                    kit::form(ui, "props_view", |f| {
                        f.number("Zoom step", &mut s.zoom_factor, 1..=1000, "%");
                        f.row("Zoom mode", |ui| {
                            let names = ["Multiply by factor", "Add factor", "Use zoom table"];
                            egui::ComboBox::from_id_salt("zm").selected_text(crate::i18n::tr(names[s.zoom_option.min(2) as usize])).show_ui(ui, |ui| {
                                for (i, n) in names.iter().enumerate() {
                                    ui.selectable_value(&mut s.zoom_option, i as u8, crate::i18n::tr(*n));
                                }
                            });
                        });
                        f.row("Background colour", |ui| {
                            crate::colorpick::color_button(ui, &mut s.view_bg);
                        });
                    });
                    ui.checkbox(&mut s.zoom_resample, crate::i18n::tr("Use smooth resampling when zooming in"));
                    ui.checkbox(&mut s.resample_fit, crate::i18n::tr("Use resample for fitting (better quality)"));
                    ui.checkbox(&mut s.center_small, crate::i18n::tr("Centre (smaller) images in the window"));
                    ui.checkbox(&mut s.checkerboard, crate::i18n::tr("Checkerboard background behind transparent images"));
                }
                1 => {
                    ui.checkbox(&mut s.wheel_browse, crate::i18n::tr("Mouse wheel browses files (Ctrl+wheel zooms)"));
                    ui.checkbox(&mut s.animate_gifs, crate::i18n::tr("Play animated GIFs"));
                    kit::form(ui, "props_nav", |f| {
                        f.number("Slideshow interval", &mut s.slideshow_secs, crate::settings::SLIDESHOW_RANGE, "s");
                    });
                }
                _ => {
                    kit::form(ui, "props_edit", |f| {
                        f.number("Undo levels", &mut s.undo_levels, 0..=20, "");
                        f.number("Auto crop tolerance", &mut s.autocrop_tol, 0..=128, "");
                        f.slider("JPEG quality", &mut s.jpeg_quality, 1..=100, "", Some(80));
                    });
                    ui.checkbox(&mut s.ask_save_changes, crate::i18n::tr("Ask to save changes before the picture is replaced or the program closes"));
                }
            }
            kit::footer(ui, Footer::new().primary("Done"))
        });
        ctx.data_mut(|d| d.insert_temp(tab_id, tab));
        if matches!(
            shown.inner,
            Some(FooterAction::Primary | FooterAction::Secondary)
        ) || shown.closed
        {
            keep = false;
            self.s.save();
        }
        if keep {
            self.dialog = Dialog::Properties;
        }
    }

    fn dialog_jpg_save(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        mut quality: u8,
        doc: Option<DocToken>,
    ) {
        let mut result = 0; // 1 = save, 2 = cancel
        let shown = DialogWindow::modal("JPEG quality")
            .width(380.0)
            .show(ctx, |ui| {
                kit::hint(ui, &path.display().to_string());
                kit::form(ui, "jpg", |f| {
                    f.slider("Quality", &mut quality, 1..=100, "", Some(80));
                });
                kit::hint(
                    ui,
                    "Lower values make smaller files with more visible compression.",
                );
                code(kit::footer(
                    ui,
                    Footer::new().primary("Save").secondary("Cancel"),
                ))
            });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => {
                self.s.jpeg_quality = quality;
                let now = self.doc_token();
                if doc.is_some()
                    && doc.as_ref().map(|d| (d.id, d.page)) == now.as_ref().map(|d| (d.id, d.page))
                {
                    self.save_to(&path, quality);
                } else {
                    self.show_message("Another picture was shown meanwhile, so nothing was saved.");
                }
            }
            2 => {}
            _ => self.dialog = Dialog::JpgSave { path, quality, doc },
        }
    }

    fn dialog_save_changes(&mut self, ctx: &egui::Context, then: Pending) {
        let can_save = self.can_save_in_place();
        let name = self
            .doc
            .as_ref()
            .and_then(|d| d.shown_name())
            .unwrap_or_default();
        let mut result = 0;
        let shown = DialogWindow::modal("Save changes?").width(380.0).show(ctx, |ui| {
            ui.label(crate::i18n::tr("Do you want to save the changes to this picture?"));
            ui.add(egui::Label::new(egui::RichText::new(&name).strong().color(crate::theme::pal().ink)).truncate()).on_hover_text(&name);
            if !can_save {
                kit::message(ui, MessageKind::Warning, "It cannot be saved under its own name here: use Save As, or give up the changes.");
            }
            let action = kit::footer(ui, Footer::new().primary("Save").secondary("Cancel").utility("Don't save").primary_enabled(can_save));
            match action {
                FooterAction::Primary => 1,
                FooterAction::Utility => 2,
                FooterAction::Secondary => 3,
                FooterAction::None => 0,
            }
        });
        if let Some(r) = shown.inner {
            result = r;
        }
        if shown.closed {
            result = 3;
        }
        match result {
            1 => {
                if let Some(p) = self.doc.as_ref().and_then(|d| d.path.clone()) {
                    let q = self.s.jpeg_quality;
                    self.save_to(&p, q);
                    // only a successful save goes on (a failure has shown its message)
                    if self.doc.as_ref().is_some_and(|d| !d.modified) {
                        self.resume(ctx, then);
                    }
                }
            }
            2 => self.resume(ctx, then),
            3 => {}
            _ => self.dialog = Dialog::SaveChanges { then },
        }
    }

    fn dialog_rename(&mut self, ctx: &egui::Context, mut text: String) {
        let mut result = 0;
        let shown = DialogWindow::modal("Rename file")
            .width(380.0)
            .show(ctx, |ui| {
                kit::hint(ui, "New name:");
                let r = kit::text_input(ui, &mut text, ui.available_width(), "");
                r.request_focus();
                code(kit::footer(
                    ui,
                    Footer::new()
                        .primary("Rename")
                        .secondary("Cancel")
                        .primary_enabled(!text.trim().is_empty()),
                ))
            });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => {
                if let Some(p) = self.doc.as_ref().and_then(|d| d.path.clone()) {
                    match fileops::rename(&p, &text) {
                        Ok(Some(dest)) => {
                            if let Some(d) = self.doc.as_mut() {
                                d.path = Some(dest);
                            }
                            self.resort();
                        }
                        Ok(None) => {}
                        Err(e) => self.show_message(format!("Rename failed:\n{e}")),
                    }
                }
            }
            2 => {}
            _ => self.dialog = Dialog::Rename { text },
        }
    }

    fn dialog_confirm_delete(&mut self, ctx: &egui::Context) {
        let mut result = 0;
        let path = self.doc.as_ref().and_then(|d| d.path.clone());
        let name = path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let dir = path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let shown = DialogWindow::modal("Move to trash?")
            .width(380.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(&name).strong());
                kit::hint(ui, &dir);
                ui.add_space(2.0);
                ui.label(crate::i18n::tr(
                    "The file is moved to the trash. You can restore it from there.",
                ));
                code(kit::footer(
                    ui,
                    Footer::new()
                        .primary("Move to trash")
                        .secondary("Cancel")
                        .destructive(),
                ))
            });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => {
                if let Some(p) = path {
                    match trash::delete(&p) {
                        Ok(()) => self.after_file_removed(&p),
                        Err(e) => self.show_message(format!("Could not delete the file:\n{e}")),
                    }
                }
            }
            2 => {}
            _ => self.dialog = Dialog::ConfirmDelete,
        }
    }

    fn dialog_resize(&mut self, ctx: &egui::Context, mut options: ResizeOptions) {
        let (ow, oh) = self
            .image_size()
            .map(|(a, b)| (a as u32, b as u32))
            .unwrap_or((1, 1));
        let mut result = 0;
        let shown = DialogWindow::modal("Resize image")
            .width(390.0)
            .density(kit::Density::Compact)
            .show(ctx, |ui| {
                options.ui(ui, (ow, oh));
                code(kit::footer(
                    ui,
                    Footer::new().primary("Resize").secondary("Cancel"),
                ))
            });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => {
                let (w, h) = (options.width, options.height);
                let (_, filter) = options.selected_filter();
                if let Err(e) = ops::check_resize(ow, oh, w, h, filter) {
                    self.show_message(e);
                } else {
                    self.modify(|i| ops::resize(i, w, h, filter));
                    self.manual_zoom = None;
                }
            }
            2 => {}
            _ => self.dialog = Dialog::Resize(options),
        }
    }

    fn dialog_canvas(
        &mut self,
        ctx: &egui::Context,
        mut w: u32,
        mut h: u32,
        mut anchor: usize,
        mut color: [u8; 3],
    ) {
        let (ow, oh) = self
            .image_size()
            .map(|(a, b)| (a as u32, b as u32))
            .unwrap_or((1, 1));
        let mut result = 0;
        let shown = DialogWindow::modal("Canvas size")
            .width(380.0)
            .show(ctx, |ui| {
                kit::hint(
                    ui,
                    &crate::i18n::tr(&format!("Current size: {} x {} pixels", ow, oh)),
                );
                kit::form(ui, "canvas", |f| {
                    f.row("Size", |ui| {
                        ui.label(egui::RichText::new(crate::i18n::tr("W")).color(kit::muted()));
                        kit::number_field(ui, &mut w, 1..=30000, "");
                        ui.label(egui::RichText::new(crate::i18n::tr("H")).color(kit::muted()));
                        kit::number_field(ui, &mut h, 1..=30000, "px");
                    });
                    f.row_tall("Place the image", |ui| {
                        kit::anchor_grid(ui, &mut anchor);
                    });
                    f.row("Canvas colour", |ui| {
                        crate::colorpick::color_button(ui, &mut color);
                    });
                });
                code(kit::footer(
                    ui,
                    Footer::new().primary("Apply").secondary("Cancel"),
                ))
            });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => {
                let fill = image::Rgba([color[0], color[1], color[2], 255]);
                self.modify(|i| ops::change_canvas(i, w, h, anchor, fill));
                self.manual_zoom = None;
            }
            2 => {}
            _ => {
                self.dialog = Dialog::Canvas {
                    w,
                    h,
                    anchor,
                    color,
                }
            }
        }
    }

    fn dialog_increase(&mut self, ctx: &egui::Context, mut target: u32) {
        let cur = self.doc.as_ref().map(|d| d.bpp).unwrap_or(24);
        let mut result = 0;
        let shown = DialogWindow::modal("Increase colour depth")
            .width(400.0)
            .show(ctx, |ui| {
                kit::hint(
                    ui,
                    &crate::i18n::tr(&format!("Current colour depth: {} BPP", cur)),
                );
                for (b, name) in [
                    (4u32, "16 colours (4 BPP)"),
                    (8, "256 colours (8 BPP)"),
                    (24, "16.7 million colours (24 BPP)"),
                    (32, "16.7 million colours (32 BPP, with alpha layer)"),
                ] {
                    ui.add_enabled_ui(b > cur, |ui| {
                        ui.radio_value(&mut target, b, crate::i18n::tr(name));
                    });
                }
                code(kit::footer(
                    ui,
                    Footer::new()
                        .primary("Apply")
                        .secondary("Cancel")
                        .primary_enabled(target > cur),
                ))
            });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => {
                // the picture is kept as 32-bit RGBA inside the program, so only the depth changes
                if let Some(d) = self.doc.as_mut() {
                    d.bpp = target;
                    d.modified = true;
                }
            }
            2 => {}
            _ => self.dialog = Dialog::Increase { target },
        }
    }

    fn dialog_decrease(
        &mut self,
        ctx: &egui::Context,
        mut mode: usize,
        mut custom: u32,
        mut dither: bool,
        mut gray: bool,
    ) {
        let mut result = 0;
        let shown = DialogWindow::modal("Decrease colour depth").width(500.0).show(ctx, |ui| {
            ui.radio_value(&mut mode, 0, crate::i18n::tr("16.7 million colours (24 BPP, alpha merged into the window colour)"));
            // (the colours are rounded to 5-6-5 bits per channel, the picture itself stays a 24 bit one)
            ui.radio_value(&mut mode, 1, crate::i18n::tr("65,536 colours (RGB 5-6-5, stored as 24 BPP)")).on_hover_text(crate::i18n::tr("Each colour channel keeps only 5, 6 and 5 bits of precision (65,536 different colours). The picture is still stored with 24 bits per pixel."));
            ui.radio_value(&mut mode, 2, crate::i18n::tr("256 colours (8 BPP)"));
            ui.radio_value(&mut mode, 3, crate::i18n::tr("16 colours (4 BPP)"));
            ui.radio_value(&mut mode, 4, crate::i18n::tr("2 colours (black and white, 1 BPP)"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut mode, 5, crate::i18n::tr("Custom colours:"));
                kit::number_field(ui, &mut custom, 2..=256, "(2 - 256)");
            });
            kit::section(ui, "Options");
            ui.checkbox(&mut dither, crate::i18n::tr("Use Floyd-Steinberg dithering (up to 256 colours)"));
            ui.checkbox(&mut gray, crate::i18n::tr("Make greyscale palette"));
            code(kit::footer(ui, Footer::new().primary("Apply").secondary("Cancel")))
        });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        match result {
            1 => {
                let (dm, bpp) = match mode {
                    0 => (ops::DepthMode::TrueColor, 24),
                    1 => (ops::DepthMode::Rgb565, 24),
                    2 => (ops::DepthMode::Colors(256), 8),
                    3 => (ops::DepthMode::Colors(16), 4),
                    4 => (ops::DepthMode::Colors(2), 1),
                    _ => (
                        ops::DepthMode::Colors(custom),
                        if custom <= 2 {
                            1
                        } else if custom <= 16 {
                            4
                        } else {
                            8
                        },
                    ),
                };
                let win_col = self.s.view_bg;
                self.modify(|i| ops::reduce_colors(i, dm, dither, gray, win_col));
                if let Some(d) = self.doc.as_mut() {
                    d.bpp = bpp;
                }
            }
            2 => {}
            _ => {
                self.dialog = Dialog::Decrease {
                    mode,
                    custom,
                    dither,
                    gray,
                }
            }
        }
    }

    fn dialog_color(&mut self, ctx: &egui::Context, base: RgbaImage, mut cp: ops::ColorParams) {
        let before = cp;
        let mask = self.sel_mask(true);
        let mut result = 0;
        // "Hold to compare" shows the picture as it was; the state is kept between frames in the context
        let cmp_id = egui::Id::NULL.with("color_compare");
        let was_comparing: bool = ctx.data(|d| d.get_temp(cmp_id)).unwrap_or(false);
        let mut comparing = false;
        let shown = DialogWindow::tool("Colour corrections").show(ctx, |ui| {
            kit::form(ui, "color", |f| {
                f.slider(
                    "Brightness",
                    &mut cp.brightness,
                    -255.0..=255.0,
                    "",
                    Some(0.0),
                );
                f.slider("Contrast", &mut cp.contrast, -100.0..=100.0, "", Some(0.0));
                f.slider("Gamma", &mut cp.gamma, 0.1..=5.0, "", Some(1.0));
                f.slider(
                    "Saturation",
                    &mut cp.saturation,
                    -100.0..=100.0,
                    "",
                    Some(0.0),
                );
            });
            comparing = kit::button(
                ui,
                "Hold to compare with the original",
                ButtonKind::Secondary,
                true,
            )
            .is_pointer_button_down_on();
            let action = kit::footer(
                ui,
                Footer::new()
                    .primary("Apply")
                    .secondary("Cancel")
                    .utility("Reset")
                    .utility_enabled(cp != ops::ColorParams::default()),
            );
            if action == FooterAction::Utility {
                cp = ops::ColorParams::default();
            }
            code(action)
        });
        result = shown.inner.unwrap_or(result);
        if shown.closed {
            result = 2;
        }
        ctx.data_mut(|d| d.insert_temp(cmp_id, comparing));
        if cp != before || comparing != was_comparing {
            let v = self.next_version();
            if let Some(d) = self.doc.as_mut() {
                let shown_img = if comparing {
                    base.clone()
                } else {
                    let corrected = ops::color_correct(&base, cp);
                    match &mask {
                        Some(m) => sel::blend_masked(&base, &corrected, m),
                        None => corrected,
                    }
                };
                d.show_preview(shown_img, v);
            }
        }
        match result {
            1 => {
                // commit: put the unchanged picture on the undo stack
                let v = self.next_version();
                let levels = self.s.undo_levels;
                if let Some(d) = self.doc.as_mut() {
                    d.commit_preview(base, levels, cp != ops::ColorParams::default(), v);
                }
            }
            2 => {
                let v = self.next_version();
                if let Some(d) = self.doc.as_mut() {
                    d.cancel_preview(base, v);
                }
            }
            _ => self.dialog = Dialog::Color { base, cp },
        }
    }

    fn info_rows(&self, colors: usize) -> Vec<(String, String)> {
        let Some(d) = &self.doc else { return vec![] };
        let (disk, date) = (d.disk, d.date.clone());
        let name = d
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "(no name)".into());
        let dir = d
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|s| s.display().to_string())
            .unwrap_or_default();
        let (w, h) = (d.img.width(), d.img.height());
        let mem = w as u64 * h as u64 * (d.bpp as u64 / 8).max(1);
        let color_depth = if d.bpp < 24 {
            format!(
                "{} {} ({} {})",
                1u64 << d.bpp,
                crate::i18n::tr("colours"),
                d.bpp,
                crate::i18n::tr("bits per pixel")
            )
        } else {
            format!(
                "{} ({} {})",
                crate::i18n::tr("16.7 million colours"),
                d.bpp,
                crate::i18n::tr("bits per pixel")
            )
        };
        let print_in = (w as f32 / 96.0, h as f32 / 96.0);
        let mut rows = vec![
            ("File name".to_string(), name),
            ("Directory".to_string(), dir),
            ("Compression".to_string(), d.format.clone()),
            (
                "Image dimensions".to_string(),
                format!("{} x {}  pixels", w, h),
            ),
            (
                "Print size".to_string(),
                format!(
                    "{:.2} x {:.2} inches   ({:.2} x {:.2} cm)",
                    print_in.0,
                    print_in.1,
                    print_in.0 * 2.54,
                    print_in.1 * 2.54
                ),
            ),
            ("Colour depth".to_string(), color_depth),
            ("Number of unique colours".to_string(), colors.to_string()),
            (
                "Disk size".to_string(),
                if disk > 0 {
                    fmt_size(disk)
                } else {
                    "unknown".into()
                },
            ),
            ("Current memory size".to_string(), fmt_size(mem)),
            ("File date/time".to_string(), date),
        ];
        if self.files.len() > 1 {
            rows.insert(
                0,
                (
                    "Current file".to_string(),
                    format!("{}  /  {}", self.index + 1, self.files.len()),
                ),
            );
        }
        rows
    }
}
