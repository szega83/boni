//! Independent viewports for search, image comparison and batch conversion.

use super::*;

impl App {
    /// The search, compare and batch windows (windows of their own).
    pub(super) fn extra_windows(&mut self, ctx: &egui::Context) {
        // ----- search window and compare window (windows of their own)
        if let Some(mut sr) = self.search.take() {
            if sr.open {
                let mut close = false;
                let mut cmd = None;
                let title = i18n::tr("Search files");
                let builder = egui::ViewportBuilder::default()
                    .with_title(title.clone())
                    .with_inner_size([
                        720.0_f32.min(self.desktop.x - 40.0),
                        700.0_f32.min(self.desktop.y - 80.0),
                    ])
                    .with_min_inner_size([560.0, 420.0]);
                window_of_its_own(
                    ctx,
                    "search_window",
                    &title,
                    builder,
                    |ui| {
                        let (c, k) = sr.ui(ui);
                        if k.is_some() {
                            cmd = k;
                        }
                        c
                    },
                    &mut close,
                );
                if close {
                    sr.open = false;
                }
                if let Some(c) = cmd {
                    self.apply_search_cmd(&ctx, c);
                }
            }
            self.search = Some(sr);
        }
        if let Some(mut cp) = self.compare.take() {
            if cp.open {
                let mut close = false;
                let title = i18n::tr("Compare images");
                let builder = egui::ViewportBuilder::default()
                    .with_title(title.clone())
                    .with_inner_size([
                        1000.0_f32.min(self.desktop.x - 40.0),
                        640.0_f32.min(self.desktop.y - 80.0),
                    ])
                    .with_min_inner_size([640.0, 360.0]);
                window_of_its_own(
                    ctx,
                    "compare_window",
                    &title,
                    builder,
                    |ui| cp.ui(ui),
                    &mut close,
                );
                if close {
                    cp.open = false;
                }
            }
            self.compare = Some(cp);
        }

        // ----- batch conversion / rename window (a window of its own)
        if let Some(mut b) = self.batch.take() {
            if b.open {
                let mut close = false;
                let mut quality = self.s.jpeg_quality;
                let title = i18n::tr("Batch conversion/rename");
                let builder = egui::ViewportBuilder::default()
                    .with_title(title.clone())
                    .with_inner_size([
                        850.0_f32.min(self.desktop.x - 40.0),
                        780.0_f32.min(self.desktop.y - 80.0),
                    ])
                    .with_min_inner_size([780.0, 520.0]);
                window_of_its_own(
                    ctx,
                    "batch_window",
                    &title,
                    builder,
                    |ui| b.ui(ui, &mut quality),
                    &mut close,
                );
                self.s.jpeg_quality = quality;
                if close {
                    b.open = false;
                }
            }
            self.batch = Some(b);
        }
    }
}

/// Shows one of the windows of their own. With a system window the title bar is the system's; when the window is drawn inside the
/// main window (no second system window possible) it gets the header of the dialogs instead of egui's title bar.
fn window_of_its_own(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    builder: egui::ViewportBuilder,
    mut content: impl FnMut(&mut egui::Ui) -> bool,
    close: &mut bool,
) {
    let embedded = ctx.embed_viewports();
    let builder = if embedded {
        builder.with_decorations(false)
    } else {
        builder
    };
    let saved = embedded.then(|| ctx.global_style().spacing.window_margin);
    if embedded {
        ctx.global_style_mut(|s| s.spacing.window_margin = egui::Margin::ZERO);
    }
    ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(id), builder, |ui, class| {
        if class == egui::ViewportClass::EmbeddedWindow
            && crate::dialog_kit::embedded_header(ui, title)
        {
            *close = true;
        }
        if content(ui) {
            *close = true;
        }
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            *close = true;
        }
    });
    if let Some(m) = saved {
        ctx.global_style_mut(|s| s.spacing.window_margin = m);
    }
}
