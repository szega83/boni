//! The window without a display: the scripts of `tests/scripts/golden/` (see `script.rs`) are run frame by frame through
//! egui, and a fingerprint of everything that was drawn at each `shot` is compared with `tests/scripts/golden/scenes.txt`.
//! Linux compares exact fingerprints without a display. After an intended visual change, record again:
//! `UPDATE_SCENES=1 cargo test --release scene`.

use super::*;
use std::hash::{Hash, Hasher};
use std::time::Duration;

const SIZE: egui::Vec2 = egui::vec2(1000.0, 700.0);

fn pictures(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let a = RgbaImage::from_fn(640, 420, |x, y| {
        image::Rgba([
            (x * 255 / 640) as u8,
            (y * 255 / 420) as u8,
            if (x / 40 + y / 40) % 2 == 1 { 128 } else { 40 },
            255,
        ])
    });
    let b = RgbaImage::from_fn(640, 420, |x, y| {
        image::Rgba([255 - (x * 255 / 640) as u8, 90, (y * 255 / 420) as u8, 255])
    });
    for (name, img) in [("a.png", a), ("b.png", b)] {
        let p = dir.join(name);
        img.save(&p).unwrap();
        // a fixed date, so that the status bar says the same every time
        let f = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
        f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000))
            .unwrap();
    }
}

/// Runs a script; returns (name of each shot, fingerprint) and the `state` lines.
/// The texts that are fully visible (inside the screen and inside their clip rectangle) in a frame.
fn visible_texts(shapes: &[egui::epaint::ClippedShape], screen: egui::Rect) -> Vec<String> {
    fn walk(shape: &egui::Shape, clip: egui::Rect, screen: egui::Rect, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, screen, out)),
            egui::Shape::Text(t) => {
                let r = t.visual_bounding_rect();
                if r.is_positive()
                    && screen.contains_rect(r.shrink(0.5))
                    && clip.contains_rect(r.shrink(0.5))
                {
                    out.push(t.galley.text().to_string());
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    for s in shapes {
        walk(&s.shape, s.clip_rect, screen, &mut out);
    }
    out
}

fn run_scene(text: &str, lang: Option<&str>) -> (Vec<(String, u64)>, Vec<String>) {
    let (shots, states, _) = run_scene_texts(text, lang);
    (shots, states)
}

/// `run_scene`, and for every shot also the texts that were fully visible.
fn run_scene_texts(
    text: &str,
    lang: Option<&str>,
) -> (Vec<(String, u64)>, Vec<String>, Vec<Vec<String>>) {
    // (the language is global: no other test may change it meanwhile)
    let _lock = i18n::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    settings::NO_CONFIG.store(true, std::sync::atomic::Ordering::Relaxed);
    let ctx = egui::Context::default();
    ctx.set_visuals_of(egui::Theme::Light, theme::visuals(false));
    ctx.set_visuals_of(egui::Theme::Dark, theme::visuals(true));
    let s = Settings::default();
    ctx.set_theme(theme::preference(s.theme));
    i18n::set_language(lang.unwrap_or(&s.language));
    let mut app = App::with_settings(ctx.clone(), s, None, None);
    let mut runner = script::Runner::from_text(text).expect("the script reads");
    runner.headless = true;
    let (mut shots, mut states, mut texts) = (vec![], vec![], vec![]);
    let mut want_shot: Option<String> = None;
    'frames: for frame in 0..4000u32 {
        let batch_was_uninitialized = app.batch.is_none();
        let mut raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                runner.screen.unwrap_or(SIZE),
            )),
            time: Some(frame as f64 / 60.0),
            ..Default::default()
        };
        for effect in runner.step(&ctx, &mut raw) {
            match effect {
                script::Effect::Shot(p) => {
                    want_shot = Some(p.file_stem().unwrap().to_string_lossy().to_string())
                }
                script::Effect::Open(p) => {
                    app.thumbs_mode = false;
                    app.open_path(&p);
                    // (the date is shown in the local time zone: pinned, so that the fingerprints are the same everywhere)
                    if let Some(d) = app.doc.as_mut() {
                        d.date = "2023-11-14 22:13:20".into();
                    }
                }
                script::Effect::Action(name) => {
                    if let Some(a) = script_host::action_by_name(&name) {
                        app.do_action(&ctx, a);
                    }
                }
                script::Effect::State => states.push(app.state_line(&ctx)),
                script::Effect::Quit => break 'frames,
            }
        }
        let mut out = ctx.run_ui(raw, |ui| app.frame(ui));
        if batch_was_uninitialized && let Some(batch) = app.batch.as_mut() {
            batch.set_scene_thread_count();
        }
        out.textures_delta.clear(); // (nothing paints here; egui panics if a texture change is dropped unapplied)
        if let Some(name) = want_shot.take() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{:?}", out.shapes).hash(&mut h);
            shots.push((name, h.finish()));
            texts.push(visible_texts(
                &out.shapes,
                egui::Rect::from_min_size(egui::Pos2::ZERO, runner.screen.unwrap_or(SIZE)),
            ));
        }
    }
    i18n::set_language("en");
    (shots, states, texts)
}

#[cfg(target_os = "linux")]
fn golden_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scripts/golden/scenes.txt")
}

#[cfg(target_os = "linux")]
#[test]
fn the_window_looks_the_same_in_every_scene() {
    let dir = std::env::temp_dir().join("boni_scenes_golden");
    let _ = std::fs::remove_dir_all(&dir);
    pictures(&dir);
    let mut scripts: Vec<PathBuf> =
        std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scripts/golden"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "script"))
            .collect();
    scripts.sort();
    let mut lines = vec![];
    for path in &scripts {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let text = std::fs::read_to_string(path).unwrap();
        let lang = text
            .lines()
            .find_map(|l| l.strip_prefix("# args: --lang "))
            .map(|l| l.trim().to_string());
        let text = text
            .replace("@DIR@", &dir.display().to_string())
            .replace("@OUT@", "out");
        let (shots, states) = run_scene(&text, lang.as_deref());
        for (shot, h) in shots {
            lines.push(format!("{name} {shot} {h:016x}"));
        }
        for s in states {
            // (the date of the picture's file is fixed, the folder of the pictures is not)
            lines.push(format!(
                "{name} state {}",
                s.replace(&dir.display().to_string(), "DIR")
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    let got = lines.join("\n") + "\n";
    if std::env::var_os("UPDATE_SCENES").is_some() {
        std::fs::write(golden_file(), &got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(golden_file())
        .expect("tests/scripts/golden/scenes.txt (record it with UPDATE_SCENES=1)");
    if got != want {
        let (g, w): (Vec<&str>, Vec<&str>) = (got.lines().collect(), want.lines().collect());
        let changed: Vec<String> = g
            .iter()
            .filter(|l| !w.contains(l))
            .map(|l| l.to_string())
            .collect();
        let missing: Vec<String> = w
            .iter()
            .filter(|l| !g.contains(l))
            .map(|l| l.to_string())
            .collect();
        panic!(
            "the window looks different in these scenes (record again with UPDATE_SCENES=1 if that was intended):\nnow:\n{}\nbefore:\n{}",
            changed.join("\n"),
            missing.join("\n")
        );
    }
}

#[test]
fn a_scene_is_drawn_the_same_every_time() {
    let dir = std::env::temp_dir().join("boni_scenes_twice");
    pictures(&dir);
    let text = format!(
        "open {}/a.png\nwait 10\nkey ctrl+e\nwait 20\nshot x\nclick 20 45\nwait 5\nshot y\nstate\nquit\n",
        dir.display()
    );
    let (a, _) = run_scene(&text, None);
    let (b, _) = run_scene(&text, None);
    assert_eq!(a.len(), 2);
    assert_eq!(a, b);
    assert_ne!(a[0].1, a[1].1, "a menu was opened between the two shots");
    let _ = std::fs::remove_dir_all(&dir);
}

/// All the texts a menu shows, found by scrolling it in steps (window `size`), minus what the window shows without it.
fn menu_texts(
    dir: &Path,
    x: f32,
    size: (f32, f32),
    scrolling: bool,
) -> std::collections::BTreeSet<String> {
    let base = format!(
        "open {}/a.png\nsize {} {}\nwait 10\nshot base\nquit\n",
        dir.display(),
        size.0,
        size.1
    );
    let (_, _, t) = run_scene_texts(&base, None);
    let base: std::collections::BTreeSet<String> = t[0].iter().cloned().collect();
    let mut script = format!(
        "open {}/a.png\nsize {} {}\nwait 10\nclick {x} 45.6\nwait 10\nshot s0\nmove {} 120\n",
        dir.display(),
        size.0,
        size.1,
        x + 40.0
    );
    if scrolling {
        for i in 1..=40 {
            script += &format!("scroll 0 -40\nwait 3\nshot s{i}\n");
        }
    }
    script += "quit\n";
    let (_, _, texts) = run_scene_texts(&script, None);
    texts
        .into_iter()
        .flatten()
        .filter(|t| !base.contains(t))
        .collect()
}

#[test]
fn every_menu_can_be_scrolled_to_all_its_items_in_a_small_window() {
    let dir = std::env::temp_dir().join("boni_scenes_menus");
    pictures(&dir);
    // File, Edit, Image, Effects, Options, View, Help (x of the title in points)
    for (name, x) in [
        ("File", 20.0),
        ("Edit", 53.0),
        ("Image", 94.0),
        ("Effects", 145.0),
        ("Options", 200.0),
        ("View", 250.0),
        ("Help", 289.0),
    ] {
        let all = menu_texts(&dir, x, (900.0, 900.0), false);
        assert!(all.len() > 3, "{name}: the menu opened ({all:?})");
        let seen = menu_texts(&dir, x, (700.0, 200.0), true);
        let missing: Vec<&String> = all.iter().filter(|t| !seen.contains(*t)).collect();
        assert!(
            missing.is_empty(),
            "{name}: items that cannot be reached in a small window: {missing:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_menu_that_does_not_fit_has_its_items_cut_off_without_scrolling() {
    // (the first screen of a tall menu in a small window really does not show everything: the test above is meaningful)
    let dir = std::env::temp_dir().join("boni_scenes_menus_cut");
    pictures(&dir);
    let all = menu_texts(&dir, 20.0, (900.0, 900.0), false);
    let first_screen = menu_texts(&dir, 20.0, (700.0, 200.0), false);
    assert!(
        first_screen.len() < all.len(),
        "{} vs {}",
        first_screen.len(),
        all.len()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn state_field(line: &str, name: &str) -> String {
    let key = format!("{name}=");
    let start = line
        .find(&key)
        .unwrap_or_else(|| panic!("no {name} in {line}"))
        + key.len();
    line[start..].split(' ').next().unwrap().to_string()
}

#[test]
fn a_click_on_the_selection_zooms_to_the_selection_and_centres_it() {
    let dir = std::env::temp_dir().join("boni_scenes_selzoom");
    pictures(&dir);
    // a 640 x 420 picture in a small window: drag a selection in the lower right part, then click inside it
    let text = format!(
        "open {}/a.png\nsize 500 400\nwait 10\ndrag 330 250 430 320\nwait 10\nstate\nclick 380 285\nwait 10\nstate\nquit\n",
        dir.display()
    );
    let (_, states) = run_scene(&text, None);
    let (before, after) = (&states[0], &states[1]);
    let sel: Vec<f32> = state_field(after, "selection")
        .split(',')
        .map(|v| v.parse().unwrap())
        .collect();
    let (x, y, w, h) = (sel[0], sel[1], sel[2], sel[3]);
    assert!(w > 20.0 && h > 20.0, "a selection was made: {before}");
    let zoom: f32 = state_field(after, "zoom").parse().unwrap();
    assert!(zoom > 150.0, "zoomed in on the selection: {after}");
    let pan: Vec<f32> = state_field(after, "pan")
        .split(',')
        .map(|v| v.parse().unwrap())
        .collect();
    let view: Vec<f32> = state_field(after, "view")
        .split('x')
        .map(|v| v.parse().unwrap())
        .collect();
    // the middle of the selection is in the middle of the picture area
    let (cx, cy) = (
        pan[0] + (x + w / 2.0) * zoom / 100.0,
        pan[1] + (y + h / 2.0) * zoom / 100.0,
    );
    assert!(
        (cx - view[0] / 2.0).abs() < 3.0 && (cy - view[1] / 2.0).abs() < 3.0,
        "the selection is centred: ({cx}, {cy}) in {view:?}; {after}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// "Fit only big images to desktop": a big picture is shown at its final zoom at once. The zoom used to jump for a frame
/// or two while the window was resized (the surroundings of the picture were measured from two different frames).
#[test]
fn a_big_picture_does_not_change_its_zoom_while_the_window_is_resized() {
    let dir = std::env::temp_dir().join("boni_scenes_fit_big");
    let _ = std::fs::remove_dir_all(&dir);
    pictures(&dir);
    RgbaImage::from_pixel(4000, 3000, image::Rgba([60, 110, 160, 255]))
        .save(dir.join("c_big.png"))
        .unwrap();
    let _lock = i18n::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    settings::NO_CONFIG.store(true, std::sync::atomic::Ordering::Relaxed);
    let ctx = egui::Context::default();
    let mut app = App::with_settings(ctx.clone(), Settings::default(), None, None);
    app.open_path(&dir.join("c_big.png"));
    let mut zooms = vec![];
    // the window changes its size the way "fit window" does: bigger, smaller, bigger again; a zoom after every frame
    let mut frame = 0;
    for (w, h) in [
        (1000, 700),
        (1500, 850),
        (820, 380),
        (1350, 830),
        (900, 600),
    ] {
        for _ in 0..8 {
            frame += 1;
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w as f32, h as f32),
                )),
                time: Some(frame as f64 / 60.0),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| app.frame(ui));
            out.textures_delta.clear();
            if frame > 4 {
                zooms.push(format!("{:.1}", app.zoom_shown));
            }
        }
    }
    assert!(
        zooms.iter().all(|z| *z == zooms[0]),
        "the zoom jumped while the window was resized: {zooms:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_buttons_of_a_dialog_stay_in_view_in_a_small_window() {
    let dir = std::env::temp_dir().join("boni_scenes_dialog_small");
    pictures(&dir);
    // (action, the text of its main button): a tall tool panel keeps its footer outside the scrolling part
    let dialogs = [
        ("SpeechBubble", "Insert"),
        ("InsertText", "Insert"),
        ("ColorCorr", "Apply"),
        ("Resize", "Resize"),
        ("CanvasSize", "Apply"),
        ("Frame", "Apply"),
        ("Properties", "Done"),
        ("InsertOverlay", "Insert"),
        ("FineRotate", "Apply"),
        ("Panorama", "Create"),
        ("DecreaseDepth", "Apply"),
    ];
    // window sizes in points: a very small one, and what 800x600 .. 1920x1080 pixels give at 100 %, 125 %, 150 % and 200 % scaling
    for (w, h) in [
        (900, 260),
        (800, 600),
        (819, 614),
        (911, 512),
        (960, 540),
        (1280, 720),
    ] {
        for (action, main) in dialogs {
            let text = format!(
                "open {}/a.png\nsize {w} {h}\nwait 10\naction {action}\nwait 20\nshot d\nquit\n",
                dir.display()
            );
            let (_, _, texts) = run_scene_texts(&text, None);
            let seen = &texts[0];
            assert!(
                seen.iter().any(|t| t == main),
                "{action} at {w}x{h}: the button \"{main}\" is not fully visible ({seen:?})"
            );
            assert!(
                seen.iter()
                    .any(|t| t == "Cancel" || t == "Close" || t == "Done" || t == "Resize"),
                "{action} at {w}x{h}: no way out is visible"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// An effect preview is made by a worker thread: the window shows that it is busy, keeps running, takes the result when
/// it is ready, and an OK pressed meanwhile is carried out once the picture is there.
#[test]
fn an_effect_preview_is_made_in_the_background_and_ok_waits_for_it() {
    let dir = std::env::temp_dir().join("boni_scenes_async_fx");
    let _ = std::fs::remove_dir_all(&dir);
    pictures(&dir);
    let _lock = i18n::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    settings::NO_CONFIG.store(true, std::sync::atomic::Ordering::Relaxed);
    let ctx = egui::Context::default();
    let mut app = App::with_settings(ctx.clone(), Settings::default(), None, None);
    app.sync_render = false;
    app.open_path(&dir.join("a.png"));
    let frame = |app: &mut App, n: u32| {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            time: Some(n as f64 / 60.0),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| app.frame(ui));
        out.textures_delta.clear();
    };
    for n in 0..5 {
        frame(&mut app, n);
    }
    let original = app.doc.as_ref().unwrap().img.clone();
    // open the Effects bar with Cartoonize: the preview is requested, not made in the frame
    app.do_action(&ctx, script_host::action_by_name("EffectsBrowser").unwrap());
    app.do_action(&ctx, script_host::action_by_name("Effect 48").unwrap());
    assert!(app.preview_busy(), "the effect is being calculated");
    // OK while it is being calculated
    if let Dialog::Img(d) = std::mem::replace(&mut app.dialog, Dialog::None) {
        let key = d.key();
        app.img_dialog_after(d, key, 1);
    }
    assert!(
        matches!(app.dialog, Dialog::Img(_)),
        "the dialog waits for the picture"
    );
    let mut n = 5;
    while (app.preview_busy() || matches!(app.dialog, Dialog::Img(_))) && n < 2000 {
        frame(&mut app, n);
        std::thread::sleep(std::time::Duration::from_millis(5));
        n += 1;
    }
    assert!(
        !app.preview_busy() && matches!(app.dialog, Dialog::None),
        "finished after {n} frames"
    );
    let doc = app.doc.as_ref().unwrap();
    assert!(doc.modified, "the effect was applied");
    assert_ne!(doc.img, original, "the picture changed");
    assert_eq!(
        doc.img,
        effects::cartoonize(&original, &effects::CartoonParams::default())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn with_pending_cartoon_preview(
    fixture: &str,
    check: impl FnOnce(&mut App, &egui::Context, &Path),
) {
    let dir = std::env::temp_dir().join(fixture);
    let _ = std::fs::remove_dir_all(&dir);
    pictures(&dir);
    let _lock = i18n::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    settings::NO_CONFIG.store(true, std::sync::atomic::Ordering::Relaxed);
    let ctx = egui::Context::default();
    let mut app = App::with_settings(
        ctx.clone(),
        Settings::default(),
        None,
        Some(dir.join("a.png")),
    );
    app.sync_render = false;
    app.do_action(&ctx, Action::Effect(48));
    let Dialog::Img(d) = std::mem::replace(&mut app.dialog, Dialog::None) else {
        panic!("the Effects bar should be open");
    };
    let key = d.key();
    app.img_dialog_after(d, key, 1);
    assert!(app.render_ok_pending);

    check(&mut app, &ctx, &dir);
    let _ = std::fs::remove_dir_all(&dir);
}

fn wait_for_effect_preview(app: &mut App, ctx: &egui::Context) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.preview_busy() && Instant::now() < deadline {
        app.poll_preview(ctx);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!app.preview_busy(), "the worker should finish");
}

#[test]
fn a_pending_effect_confirmation_does_not_follow_the_next_picture() {
    with_pending_cartoon_preview("boni_scenes_async_fx_navigation", |app, ctx, dir| {
        let next = dir.join("b.png");
        let original = image::open(&next).unwrap().to_rgba8();
        app.do_action(ctx, Action::Next);
        wait_for_effect_preview(app, ctx);
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(doc.path.as_deref(), Some(next.as_path()));
        assert!(!doc.modified, "OK for a.png applied the effect to b.png");
        assert!(app.fx_open(), "the Effects bar should stay open");
        assert_eq!(
            doc.img,
            effects::cartoonize(&original, &effects::CartoonParams::default())
        );
    });
}

#[test]
fn clearing_the_display_discards_the_pending_effect_confirmation() {
    with_pending_cartoon_preview("boni_scenes_async_fx_clear", |app, ctx, dir| {
        let next = dir.join("b.png");
        let original = image::open(&next).unwrap().to_rgba8();
        app.do_action(ctx, Action::ClearDisplay);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| app.frame(ui));
        out.textures_delta.clear();
        assert!(app.doc.is_none());
        assert!(matches!(app.dialog, Dialog::None));
        assert!(!app.render_ok_pending);

        app.do_action(ctx, Action::Next);
        wait_for_effect_preview(app, ctx);
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(doc.path.as_deref(), Some(next.as_path()));
        assert!(!doc.modified);
        assert_eq!(doc.img, original);
    });
}

#[test]
fn choosing_another_effect_from_the_menu_requires_a_new_confirmation() {
    with_pending_cartoon_preview("boni_scenes_async_fx_menu", |app, ctx, _| {
        let original = app.doc.as_ref().unwrap().img.clone();
        app.do_action(ctx, Action::Effect(48));
        assert!(app.render_ok_pending, "choosing the same effect keeps OK");
        app.do_action(ctx, Action::Effect(49));
        assert!(!app.render_ok_pending);
        wait_for_effect_preview(app, ctx);
        let doc = app.doc.as_ref().unwrap();
        assert!(!doc.modified);
        assert!(app.fx_open());
        assert_eq!(doc.img, effects::digital_paint(&original, 5, 8));
    });
}

#[test]
fn closing_the_effects_bar_after_next_keeps_the_new_picture() {
    with_pending_cartoon_preview("boni_scenes_async_fx_close", |app, ctx, dir| {
        let next = dir.join("b.png");
        let original = image::open(&next).unwrap().to_rgba8();
        app.do_action(ctx, Action::Next);
        app.do_action(ctx, Action::EffectsBrowser);
        wait_for_effect_preview(app, ctx);
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(doc.path.as_deref(), Some(next.as_path()));
        assert!(!doc.modified);
        assert_eq!(doc.img, original);
        assert!(matches!(app.dialog, Dialog::None));
    });
}

#[test]
fn saving_and_cancelling_a_preview_after_next_keep_the_new_picture() {
    with_pending_cartoon_preview("boni_scenes_async_fx_save", |app, ctx, dir| {
        let next = dir.join("b.png");
        let original = image::open(&next).unwrap().to_rgba8();
        app.do_action(ctx, Action::Next);
        app.save_to(&next, 80);
        assert_eq!(image::open(&next).unwrap().to_rgba8(), original);

        app.open_path(&dir.join("a.png"));
        app.do_action(ctx, Action::Next);
        app.show_message("A message replaces the open Effects bar");
        wait_for_effect_preview(app, ctx);
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(doc.path.as_deref(), Some(next.as_path()));
        assert!(!doc.modified);
        assert_eq!(doc.img, original);
        assert!(matches!(app.dialog, Dialog::Message(_)));
    });
}

#[test]
fn opening_a_recent_picture_closes_the_old_floating_effect_immediately() {
    with_pending_cartoon_preview("boni_scenes_async_fx_recent", |app, ctx, dir| {
        let next = dir.join("b.png");
        let original = image::open(&next).unwrap().to_rgba8();
        app.do_action(ctx, Action::StainedGlass);
        assert!(matches!(app.dialog, Dialog::Img(_)));

        // The Recent menu opens the file during drawing, before floating dialogs are drawn.
        assert!(app.open_path(&next));
        assert!(matches!(app.dialog, Dialog::None));
        wait_for_effect_preview(app, ctx);
        let doc = app.doc.as_ref().unwrap();
        assert_eq!(doc.path.as_deref(), Some(next.as_path()));
        assert!(!doc.modified);
        assert_eq!(doc.img, original);
    });
}
