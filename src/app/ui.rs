//! Window layout: menu bar, toolbar, status bar, image view, thumbnails.

use super::*;
use crate::winctl::chrome_frame;
use std::time::Duration;

#[path = "panel_layout.rs"]
mod panel_layout;
#[path = "status_bar.rs"]
mod status_bar;
#[path = "tool_windows.rs"]
mod tool_windows;
#[path = "toolbar.rs"]
mod toolbar;

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.script_step(ctx, raw_input);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.screenshot.is_none() && self.script.is_none() {
            self.s.save();
        }
    }
}

impl App {
    /// One frame of the window (the tests call this without a window).
    pub(crate) fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        #[cfg(target_os = "windows")]
        winframe::tick();
        self.begin_frame(&ctx);
        self.poll_preview(&ctx);
        self.animation_tick(&ctx);

        // keys
        let mut actions = self.handle_keys(&ctx);
        // slideshow timer
        if let Some(t) = self.slideshow {
            if t.elapsed()
                >= Duration::from_secs_f32(crate::settings::clean_slideshow_secs(
                    self.s.slideshow_secs,
                ))
            {
                self.slideshow = Some(Instant::now());
                actions.push(Action::Next);
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        self.update_window_title(&ctx);

        self.draw_chrome(ui, &mut actions);
        // the window has no system frame: a thin outline marks its edge
        if !self.fullscreen {
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::NULL.with("window_outline"),
            ))
            .rect_stroke(
                ctx.content_rect(),
                0.0,
                egui::Stroke::new(1.0, theme::pal().outline),
                egui::StrokeKind::Inside,
            );
        }
        self.edge_resize(&ctx);
        colorpick::set_available(&ctx, self.doc.is_some() && !self.thumbs_mode);
        if self.show_status && !self.fullscreen {
            self.status_bar(ui);
        }

        self.fit_window_to_panels(&ctx);
        // ----- paint tools (a toolbar on the right; before the central panel so that it takes its space)
        self.effects_panel(ui);
        self.paint_panel(ui);
        // ----- central
        crate::dialog_kit::set_workspace(ui.available_rect_before_wrap());
        let bg = if self.fullscreen {
            egui::Color32::from_rgb(self.s.fs_back[0], self.s.fs_back[1], self.s.fs_back[2])
        } else {
            theme::canvas_color(self.s.view_bg)
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(bg))
            .show(ui, |ui| {
                if self.thumbs_mode {
                    self.thumbs_ui(ui);
                } else {
                    self.image_ui(ui, &mut actions);
                }
            });

        self.busy_indicator(&ctx);

        // ----- dialogs
        self.page_thumbs_tick(&ctx);
        self.cursor_tick(&ctx);
        self.dialogs(&ctx);
        self.hist_window(&ctx);

        self.extra_windows(&ctx);

        // Search > Show in fullscreen: once the picture is really shown (a question about unsaved changes may come first)
        if std::mem::take(&mut self.want_fullscreen) && !self.fullscreen {
            actions.push(Action::Fullscreen);
        }
        // ----- actions
        for a in actions {
            self.record_favorite(a);
            self.do_action(&ctx, a);
        }

        self.fit_window_to_picture(&ctx);

        self.capture_screenshot(&ctx);
    }
}

impl App {
    /// While an effect is being calculated (it can take seconds on a large picture): a small notice with a spinner on
    /// the picture area, and the "busy" mouse pointer, so that it is clear that the program is working, not frozen.
    fn busy_indicator(&self, ctx: &egui::Context) {
        if !self.preview_busy() || self.thumbs_mode {
            return;
        }
        ctx.set_cursor_icon(egui::CursorIcon::Progress);
        let pal = theme::pal();
        egui::Area::new(egui::Id::NULL.with("effect_busy"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(self.view_rect.center_top() + egui::vec2(0.0, 14.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(pal.chrome)
                    .stroke(egui::Stroke::new(1.0, pal.outline))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add(egui::Spinner::new().size(16.0).color(pal.ink));
                            ui.label(
                                egui::RichText::new(i18n::tr("Calculating..."))
                                    .color(pal.ink)
                                    .size(13.5),
                            );
                        });
                    });
            });
    }

    fn draw_chrome(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let hide_chrome = self.fullscreen;

        // ----- title bar (our own: logo, program name, file name and the window buttons)
        let own = self.own_caption();
        let title_bar = own && self.show_caption;
        // without the title bar the window buttons live in the menu bar, else in the toolbar, else in a thin strip
        let controls_in_menu = own && !title_bar && self.show_menu;
        let controls_in_toolbar = own && !title_bar && !self.show_menu && self.show_toolbar;
        if title_bar {
            self.title_bar(ui);
        } else if own && !self.show_menu && !self.show_toolbar {
            egui::Panel::top("capstrip").show(ui, |ui| {
                ui.horizontal(|ui| self.window_controls(ui, false));
            });
        }
        // ----- menu bar
        if self.show_menu && !hide_chrome {
            egui::Panel::top("menubar")
                .frame(chrome_frame(egui::Margin::symmetric(8, 3)))
                .show(ui, |ui| {
                    egui::MenuBar::new().ui(ui, |ui| {
                        self.menus(ui, actions);
                        if controls_in_menu {
                            self.window_controls(ui, false);
                        }
                    });
                });
        }
        if self.show_toolbar && !hide_chrome {
            self.toolbar(ui, actions, controls_in_toolbar);
        }
    }

    fn capture_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else {
            return;
        };
        ctx.request_repaint();
        if self.frames >= 120 && !self.shot_requested {
            self.shot_requested = true;
            ctx.request_screenshot(move |img| {
                let (w, h) = (img.resolution()[0] as u32, img.resolution()[1] as u32);
                let ok =
                    image::RgbaImage::from_raw(w, h, img.as_raw().to_vec()).is_some_and(|rgba| {
                        if let Some(parent) = path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        rgba.save(&path).is_ok()
                    });
                std::process::exit(if ok { 0 } else { 2 });
            });
        }
        if self.frames > 900 {
            std::process::exit(3);
        }
    }

    /// Start of a frame: counters, dropped files, answers of file dialogs, the question before closing with unsaved changes.
    fn begin_frame(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        self.ppp = ctx.pixels_per_point();
        theme::set_dark(ctx.theme() == egui::Theme::Dark);
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
            self.desktop = m;
        }

        // dropped files
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(p) = dropped.first() {
            self.thumbs_mode = false;
            self.open_path(p);
        }

        // remember the selection so "Restore last selection" can bring it back
        if let Some((a, b)) = self.sel {
            self.last_sel = Some((a, b, self.sel_shape, self.sel_poly.clone()));
        }

        self.poll_file_dialogs();
        // closing the window (the system's close button, Alt+F4) with unsaved changes: ask first
        if ctx.input(|i| i.viewport().close_requested())
            && !self.close_ok
            && self.needs_save_prompt()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.ask_save(Pending::Exit);
        }
        self.sync_dialog_with_picture();
        if filedlg::busy() {
            ctx.set_cursor_icon(egui::CursorIcon::Progress); // a file dialog is open: the window keeps running beside it
        }
    }

    /// The window title: file name, changed mark, position in the folder, page.
    fn update_window_title(&mut self, ctx: &egui::Context) {
        // window title
        let title = match &self.doc {
            Some(d) => {
                let name = d.shown_name().unwrap_or_else(|| i18n::tr("Untitled"));
                let idx = if self.files.len() > 1 {
                    format!(" [{}/{}]", self.index + 1, self.files.len())
                } else {
                    String::new()
                };
                let pg = if d.pages > 1 {
                    i18n::tr(&format!(" (page {}/{})", d.page + 1, d.pages))
                } else {
                    String::new()
                };
                format!(
                    "{}{}{}{} - Boni",
                    name,
                    if d.modified { " *" } else { "" },
                    idx,
                    pg
                )
            }
            None => "Boni".to_string(),
        };
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }
}
