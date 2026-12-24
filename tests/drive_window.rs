//! Drives the real window with a script (`--script`, see src/automation/script.rs) and checks what the program reports.
//! Needs a display, so it only runs on request: `cargo test --release --test drive_window -- --ignored`.

use std::path::Path;
use std::process::Command;

fn run_script(script: &str, dir: &Path) -> Vec<String> {
    let text = script.replace("@DIR@", &dir.display().to_string());
    let file = dir.join("run.script");
    std::fs::write(&file, text).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_boni"))
        .arg("--script")
        .arg(&file)
        .output()
        .expect("the program starts");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.starts_with("STATE "))
        .map(|l| l.to_string())
        .collect()
}

fn field<'a>(line: &'a str, name: &str) -> &'a str {
    let key = format!("{name}=");
    let start = line
        .find(&key)
        .unwrap_or_else(|| panic!("no {name} in {line}"))
        + key.len();
    let rest = &line[start..];
    if let Some(q) = rest.strip_prefix('"') {
        &q[..q.find('"').unwrap()]
    } else {
        rest.split(' ').next().unwrap()
    }
}

#[test]
#[ignore = "needs a display"]
fn a_changed_picture_asks_before_it_is_replaced_and_esc_cancels_the_question() {
    let dir = std::env::temp_dir().join(format!("boni_drive_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (n, v) in [("a.png", 200u8), ("b.png", 40)] {
        image::RgbaImage::from_pixel(60, 40, image::Rgba([v, 10, 10, 255]))
            .save(dir.join(n))
            .unwrap();
    }
    let script = include_str!("scripts/unsaved_changes.script");
    let states = run_script(script, &dir);
    // (the last line comes from `quit`)
    let at = |i: usize| {
        (
            field(&states[i], "picture"),
            field(&states[i], "changed"),
            field(&states[i], "dialog"),
        )
    };
    assert_eq!(at(0), ("a.png", "false", "none"));
    assert_eq!(at(1), ("a.png", "true", "none"), "H flips the picture");
    assert_eq!(
        at(2),
        ("a.png", "true", "save-changes"),
        "Space would replace a changed picture: asked first"
    );
    assert_eq!(
        at(3),
        ("a.png", "true", "none"),
        "Esc cancels the question and nothing else happens"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
