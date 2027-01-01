//! Command-line entry points and native window startup.

use super::*;

pub(super) fn run() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(i) = args.iter().position(|arg| arg == "--write-icons") {
        write_icons(args.get(i + 1).map(String::as_str).unwrap_or("."));
        return Ok(());
    }
    if let Some(i) = args
        .iter()
        .position(|arg| arg == "--associate" || arg == "--unassociate")
    {
        change_associations(args.get(i + 1), args[i] == "--associate");
    }

    let LaunchArgs {
        screenshot,
        script_path,
        start,
        language,
        theme,
    } = LaunchArgs::parse(&args);
    let script = script_path.as_deref().map(load_script);
    let scripted = script.is_some();
    let options = native_options(screenshot.is_some(), scripted);
    eframe::run_native(
        "Boni",
        options,
        Box::new(move |cc| {
            #[cfg(target_os = "windows")]
            winframe::init(cc);
            let mut app = App::new(cc, if scripted { None } else { screenshot }, start);
            app.script = script;
            // a script run waits a fixed number of frames: the previews are made at once, unless asked otherwise
            app.sync_render = scripted && std::env::var_os("BONI_ASYNC_FX").is_none();
            if let Some(theme) = theme {
                app.s.theme = theme;
                cc.egui_ctx.set_theme(crate::theme::preference(theme));
            }
            if let Some(language) = language {
                app.s.language = i18n::set_language(&language);
            }
            Ok(Box::new(app))
        }),
    )
}

#[derive(Default)]
struct LaunchArgs {
    screenshot: Option<PathBuf>,
    script_path: Option<PathBuf>,
    start: Option<PathBuf>,
    language: Option<String>,
    theme: Option<u8>,
}

impl LaunchArgs {
    fn parse(args: &[String]) -> Self {
        let mut parsed = Self::default();
        let mut args = args.iter().peekable();
        while let Some(arg) = args.next() {
            if let Some(value) = args.peek() {
                let value = *value;
                match arg.as_str() {
                    "--lang" => parsed.language = Some(value.clone()),
                    "--theme" => {
                        parsed.theme = Some(match value.as_str() {
                            "dark" => 2,
                            "light" => 1,
                            _ => 0,
                        })
                    }
                    "--script" => parsed.script_path = Some(PathBuf::from(value)),
                    "--screenshot" => parsed.screenshot = Some(PathBuf::from(value)),
                    _ => {
                        parsed.set_start(arg);
                        continue;
                    }
                }
                args.next();
            } else {
                parsed.set_start(arg);
            }
        }
        parsed
    }

    fn set_start(&mut self, arg: &str) {
        if self.start.is_none() && !arg.starts_with("--") {
            self.start = Some(PathBuf::from(arg));
        }
    }
}

fn write_icons(dir: &str) {
    let dir = Path::new(dir);
    let _ = std::fs::create_dir_all(dir);
    for size in [16u32, 24, 32, 48, 64, 128, 256, 512, 1024] {
        let img = RgbaImage::from_raw(size, size, logo_raster::render(size)).unwrap();
        let _ = img.save(dir.join(format!("boni-{size}.png")));
    }
}

fn change_associations(arg: Option<&String>, enable: bool) -> ! {
    let list: Vec<&str> = arg
        .map(|s| s.split(',').filter(|e| !e.is_empty()).collect())
        .unwrap_or_default();
    let list = if list == ["all"] {
        assoc::EXTS.iter().map(|e| e.0).collect()
    } else {
        list
    };
    match assoc::apply(&list, enable) {
        Ok(msg) => {
            println!("{msg}");
            std::process::exit(0);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn load_script(path: &Path) -> script::Runner {
    let runner = script::Runner::from_file(path).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    // Scripted runs use their own configuration.
    settings::NO_CONFIG.store(true, std::sync::atomic::Ordering::Relaxed);
    runner
}

fn native_options(screenshot: bool, scripted: bool) -> eframe::NativeOptions {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1000.0, 700.0])
        .with_min_inner_size([MIN_WINDOW_W, 300.0])
        .with_title("Boni")
        .with_app_id("boni")
        .with_icon(egui::IconData {
            rgba: logo_raster::render(256),
            width: 256,
            height: 256,
        })
        .with_decorations(false)
        .with_drag_and_drop(true);
    if screenshot || scripted {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    if use_x11(screenshot || scripted) {
        use winit::platform::x11::EventLoopBuilderExtX11;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_x11();
        }));
    }
    #[cfg(target_os = "macos")]
    if screenshot {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    options
}

/// Linux: should the window system be X11 even in a Wayland session? (Wayland moves a window on its own when it
/// changes size, so the window could not stay pinned at its top left corner.) `BONI_BACKEND=wayland|x11`
/// overrides the setting. Picture-taking checks keep the system default.
#[cfg(target_os = "linux")]
fn use_x11(screenshot: bool) -> bool {
    if std::env::var_os("DISPLAY").is_none() {
        return false;
    }
    match std::env::var("BONI_BACKEND").as_deref() {
        Ok("x11") => true,
        Ok("wayland") => false,
        _ => !screenshot && Settings::load().linux_x11,
    }
}
