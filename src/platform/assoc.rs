#![cfg_attr(not(target_os = "linux"), allow(dead_code))]
//! Options > Set file associations...: make Boni the program that opens the chosen picture types.
//! Windows: per-user registry entries (HKEY_CURRENT_USER\Software\Classes). Linux: a desktop entry plus the
//! per-user mimeapps.list. macOS: not possible from inside a program (use Finder's "Open with").

use std::path::{Path, PathBuf};

/// File types offered in the dialog: extension and MIME type.
pub const EXTS: &[(&str, &str)] = &[
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("jpe", "image/jpeg"),
    ("jfif", "image/jpeg"),
    ("png", "image/png"),
    ("gif", "image/gif"),
    ("bmp", "image/bmp"),
    ("dib", "image/bmp"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("webp", "image/webp"),
    ("ico", "image/vnd.microsoft.icon"),
    ("tga", "image/x-tga"),
    ("qoi", "image/x-qoi"),
    ("pbm", "image/x-portable-bitmap"),
    ("pgm", "image/x-portable-graymap"),
    ("ppm", "image/x-portable-pixmap"),
    ("pnm", "image/x-portable-anymap"),
    ("dds", "image/vnd.ms-dds"),
    ("hdr", "image/vnd.radiance"),
    ("svg", "image/svg+xml"),
    ("svgz", "image/svg+xml"),
];

pub const DESKTOP_FILE: &str = "boni.desktop";
#[allow(dead_code)]
pub const PROG_ID: &str = "Boni.Image";

pub fn mime_for(ext: &str) -> Option<&'static str> {
    EXTS.iter()
        .find(|e| e.0.eq_ignore_ascii_case(ext))
        .map(|e| e.1)
}

/// Content of the desktop entry that lists every picture type we can open.
pub fn desktop_entry(exe: &str) -> String {
    let mut mimes: Vec<&str> = EXTS.iter().map(|e| e.1).collect();
    mimes.sort();
    mimes.dedup();

    // Both the desktop entry value and the quoted Exec argument are unescaped by the launcher.
    let mut command = String::from("Exec=\"");
    for ch in exe.chars() {
        match ch {
            '\\' => command.push_str(r"\\\\"),
            '"' | '$' | '`' => {
                command.push_str(r"\\");
                command.push(ch);
            }
            '%' => command.push_str("%%"),
            '\n' => command.push_str(r"\n"),
            '\r' => command.push_str(r"\r"),
            '\t' => command.push_str(r"\t"),
            _ => command.push(ch),
        }
    }
    command.push_str("\" %F");

    let mime_types = format!("MimeType={};", mimes.join(";"));
    let mut entry = String::new();
    for line in include_str!("../../assets/boni.desktop").lines() {
        let line = match line.split_once('=') {
            Some(("Exec", _)) => &command,
            Some(("MimeType", _)) => &mime_types,
            _ => line,
        };
        entry.push_str(line);
        entry.push('\n');
    }
    entry
}

const DEFAULT_APPLICATIONS: &str = "[Default Applications]";

fn mimeapps_lines(text: &str) -> impl Iterator<Item = (&str, bool)> {
    text.lines().scan(false, |in_defaults, line| {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            *in_defaults = trimmed == DEFAULT_APPLICATIONS;
        }
        Some((line, *in_defaults))
    })
}

fn association(line: &str) -> Option<(&str, &str)> {
    line.trim()
        .split_once('=')
        .map(|(mime, apps)| (mime.trim(), apps))
}

fn fallback_apps(apps: &str) -> impl Iterator<Item = &str> {
    apps.split(';')
        .filter(|app| !app.is_empty() && *app != DESKTOP_FILE)
}

fn enable_defaults(text: &str, mimes: &[&str]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut insert_at = None;
    let mut fallbacks = std::collections::HashMap::<&str, Vec<&str>>::new();
    for (line, in_defaults) in mimeapps_lines(text) {
        if in_defaults {
            if let Some((mime, apps)) = association(line).filter(|(mime, _)| mimes.contains(mime)) {
                fallbacks
                    .entry(mime)
                    .or_default()
                    .extend(fallback_apps(apps));
                continue;
            }
            if !line.trim().is_empty() {
                insert_at = Some(lines.len() + 1);
            }
        }
        lines.push(line.to_owned());
    }
    let at = insert_at.unwrap_or_else(|| {
        if lines.last().is_some_and(|line| !line.is_empty()) {
            lines.push(String::new());
        }
        lines.push(DEFAULT_APPLICATIONS.to_owned());
        lines.len()
    });
    let entries = mimes.iter().map(|mime| {
        let mut entry = format!("{mime}={DESKTOP_FILE};");
        for app in fallbacks.get(mime).into_iter().flatten() {
            entry.push_str(app);
            entry.push(';');
        }
        entry
    });
    lines.splice(at..at, entries);
    lines
}

fn release_defaults(text: &str, mimes: &[&str]) -> Vec<String> {
    mimeapps_lines(text)
        .filter_map(|(line, in_defaults)| {
            let entry = in_defaults.then(|| association(line)).flatten();
            let Some((mime, apps)) = entry.filter(|(mime, _)| mimes.contains(mime)) else {
                return Some(line.to_owned());
            };
            if !apps.split(';').any(|app| app == DESKTOP_FILE) {
                return Some(line.to_owned());
            }
            let fallback = fallback_apps(apps).collect::<Vec<_>>().join(";");
            (!fallback.is_empty()).then(|| format!("{mime}={fallback};"))
        })
        .collect()
}

/// Add (`enable`) or remove our default-application lines for the given MIME types in mimeapps.list text.
pub fn mimeapps_edit(text: &str, mimes: &[&str], enable: bool) -> String {
    let lines = if enable {
        enable_defaults(text, mimes)
    } else {
        release_defaults(text, mimes)
    };
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Is `mime` opened by us according to the mimeapps.list text?
pub fn mimeapps_has(text: &str, mime: &str) -> bool {
    mimeapps_lines(text)
        .filter(|&(_, in_defaults)| in_defaults)
        .filter_map(|(line, _)| association(line))
        .find(|&(key, _)| key == mime)
        .is_some_and(|(_, apps)| apps.split(';').next() == Some(DESKTOP_FILE))
}

pub fn linux_dirs() -> Option<(PathBuf, PathBuf)> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.clone().map(|h| h.join(".local/share")))?;
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")))?;
    Some((data, config))
}

/// Linux: write the desktop entry and update mimeapps.list in the given folders.
pub fn apply_linux(
    data: &Path,
    config: &Path,
    exe: &str,
    exts: &[&str],
    enable: bool,
) -> Result<String, String> {
    let mut mimes: Vec<&str> = exts.iter().filter_map(|e| mime_for(e)).collect();
    mimes.sort();
    mimes.dedup();
    let apps = data.join("applications");
    std::fs::create_dir_all(&apps).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(config).map_err(|e| e.to_string())?;
    let list = config.join("mimeapps.list");
    // only a missing file counts as empty; a file that cannot be read (or is not text) is left alone
    let old = match std::fs::read_to_string(&list) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", list.display())),
    };
    if enable {
        crate::fileops::write_atomically(&apps.join(DESKTOP_FILE), true, |t| {
            std::io::Write::write_all(t, desktop_entry(exe).as_bytes()).map_err(|e| e.to_string())
        })?;
    }
    let new = mimeapps_edit(&old, &mimes, enable);
    crate::fileops::write_atomically(&list, true, |t| {
        std::io::Write::write_all(t, new.as_bytes()).map_err(|e| e.to_string())
    })?;
    // best effort: let the desktop notice the new entry
    let _ = std::process::Command::new("update-desktop-database")
        .arg(&apps)
        .status();
    Ok(if enable {
        crate::i18n::plural(
            mimes.len(),
            "{} picture type now opens with Boni",
            "{} picture types now open with Boni",
        )
    } else {
        crate::i18n::plural(
            mimes.len(),
            "{} picture type released",
            "{} picture types released",
        )
    })
}

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use winreg::RegKey;
    use winreg::enums::*;

    pub fn apply(exe: &str, exts: &[&str], enable: bool) -> Result<String, String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (classes, _) = hkcu
            .create_subkey("Software\\Classes")
            .map_err(|e| e.to_string())?;
        if enable {
            let (k, _) = classes.create_subkey(PROG_ID).map_err(|e| e.to_string())?;
            k.set_value("", &"Boni image").map_err(|e| e.to_string())?;
            let (cmd, _) = k
                .create_subkey("shell\\open\\command")
                .map_err(|e| e.to_string())?;
            cmd.set_value("", &format!("\"{exe}\" \"%1\""))
                .map_err(|e| e.to_string())?;
            let (icon, _) = k.create_subkey("DefaultIcon").map_err(|e| e.to_string())?;
            icon.set_value("", &format!("{exe},0"))
                .map_err(|e| e.to_string())?;
        }
        for e in exts {
            let name = format!(".{}", e.to_ascii_lowercase());
            if enable {
                let (k, _) = classes.create_subkey(&name).map_err(|e| e.to_string())?;
                k.set_value("", &PROG_ID).map_err(|e| e.to_string())?;
            } else if let Ok(k) = classes.open_subkey_with_flags(&name, KEY_ALL_ACCESS) {
                if k.get_value::<String, _>("")
                    .map(|v| v == PROG_ID)
                    .unwrap_or(false)
                {
                    k.delete_value("").map_err(|e| e.to_string())?;
                }
            }
        }
        notify_shell();
        Ok(if enable {
            crate::i18n::plural(
                exts.len(),
                "{} picture type now opens with Boni",
                "{} picture types now open with Boni",
            )
        } else {
            crate::i18n::plural(
                exts.len(),
                "{} picture type released",
                "{} picture types released",
            )
        })
    }

    pub fn is_associated(ext: &str) -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        hkcu.open_subkey(format!("Software\\Classes\\.{}", ext.to_ascii_lowercase()))
            .and_then(|k| k.get_value::<String, _>(""))
            .map(|v| v == PROG_ID)
            .unwrap_or(false)
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHChangeNotify(
            event: i32,
            flags: u32,
            a: *const core::ffi::c_void,
            b: *const core::ffi::c_void,
        );
    }

    /// Tell Explorer that file associations changed (SHCNE_ASSOCCHANGED).
    fn notify_shell() {
        unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()) };
    }
}

/// Make Boni (`enable`) or not the opener of the given extensions. Returns a message for the user.
pub fn apply(exts: &[&str], enable: bool) -> Result<String, String> {
    let exe = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .display()
        .to_string();
    #[cfg(target_os = "windows")]
    {
        return win::apply(&exe, exts, enable);
    }
    #[cfg(target_os = "linux")]
    {
        let (data, config) = linux_dirs().ok_or("cannot find the user's settings folders")?;
        return apply_linux(&data, &config, &exe, exts, enable);
    }
    #[allow(unreachable_code)]
    {
        let _ = (exe, exts, enable);
        Err("Setting file associations is not possible from inside the program on this system. Use the file manager's \"Open with\" / \"Get Info\" instead.".into())
    }
}

/// Is Boni currently the opener of this extension?
pub fn is_associated(ext: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        return win::is_associated(ext);
    }
    #[cfg(target_os = "linux")]
    {
        let Some((_, config)) = linux_dirs() else {
            return false;
        };
        let Some(mime) = mime_for(ext) else {
            return false;
        };
        return mimeapps_has(
            &std::fs::read_to_string(config.join("mimeapps.list")).unwrap_or_default(),
            mime,
        );
    }
    #[allow(unreachable_code)]
    {
        let _ = ext;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_lists_the_types() {
        let d = desktop_entry(r#"/opt/Boni & "friends"/boni"#);
        assert!(
            d.lines()
                .any(|line| line == r#"Exec="/opt/Boni & \\"friends\\"/boni" %F"#)
        );
        assert!(d.lines().any(|line| line == "Icon=boni"));
        assert!(d.lines().any(|line| line == "StartupWMClass=boni"));
        assert!(d.contains("image/jpeg") && d.contains("image/png") && d.contains("image/webp"));
        assert_eq!(d.matches("image/jpeg").count(), 1, "each type once");
    }

    #[test]
    fn mimeapps_add_and_remove() {
        let start = "[Default Applications]\nimage/png=gwenview.desktop;\ntext/plain=kate.desktop;\n\n[Added Associations]\nimage/gif=feh.desktop;\n";
        let on = mimeapps_edit(start, &["image/png", "image/jpeg"], true);
        assert!(mimeapps_has(&on, "image/png") && mimeapps_has(&on, "image/jpeg"));
        assert!(
            on.contains("image/png=boni.desktop;gwenview.desktop;"),
            "ours comes first, the old default stays behind it"
        );
        assert!(
            on.contains("text/plain=kate.desktop;")
                && on.contains("[Added Associations]\nimage/gif=feh.desktop;")
        );
        let off = mimeapps_edit(&on, &["image/png"], false);
        assert!(!mimeapps_has(&off, "image/png") && mimeapps_has(&off, "image/jpeg"));
        assert!(
            off.contains("image/png=gwenview.desktop;"),
            "releasing gives the type back to the old default"
        );
        // a file without the section gets one
        let fresh = mimeapps_edit("", &["image/bmp"], true);
        assert_eq!(fresh, "[Default Applications]\nimage/bmp=boni.desktop;\n");
        // removing keeps other applications of the same line
        let shared = "[Default Applications]\nimage/gif=boni.desktop;feh.desktop;\n";
        let r = mimeapps_edit(shared, &["image/gif"], false);
        assert!(r.contains("image/gif=feh.desktop;") && !mimeapps_has(&r, "image/gif"));
    }

    #[test]
    fn mimeapps_keeps_fallback_order_across_default_sections() {
        let before = concat!(
            "[Default Applications]\nimage/png=one.desktop;\n\n",
            "[Added Associations]\nimage/png=other.desktop;\n\n",
            "[Default Applications]\nimage/png=two.desktop;boni.desktop;\n# last default\n\n",
        );
        let enabled = mimeapps_edit(before, &["image/png"], true);
        assert_eq!(
            enabled,
            concat!(
                "[Default Applications]\n\n",
                "[Added Associations]\nimage/png=other.desktop;\n\n",
                "[Default Applications]\n# last default\nimage/png=boni.desktop;one.desktop;two.desktop;\n\n",
            )
        );
        let released = mimeapps_edit(&enabled, &["image/png"], false);
        assert_eq!(released, enabled.replace("boni.desktop;", ""));
    }

    #[test]
    fn linux_files_are_written_to_the_given_folders() {
        let base = std::env::temp_dir().join("boni_assoc_test");
        let _ = std::fs::remove_dir_all(&base);
        let (data, config) = (base.join("data"), base.join("config"));
        let msg = apply_linux(&data, &config, "/x/iv", &["jpg", "png", "jpeg"], true).unwrap();
        assert!(msg.contains("2 picture type"), "{msg}");
        assert!(data.join("applications").join(DESKTOP_FILE).exists());
        let list = std::fs::read_to_string(config.join("mimeapps.list")).unwrap();
        assert!(
            mimeapps_has(&list, "image/jpeg")
                && mimeapps_has(&list, "image/png")
                && !mimeapps_has(&list, "image/gif")
        );
        apply_linux(&data, &config, "/x/iv", &["png"], false).unwrap();
        let list = std::fs::read_to_string(config.join("mimeapps.list")).unwrap();
        assert!(!mimeapps_has(&list, "image/png") && mimeapps_has(&list, "image/jpeg"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn enabling_and_releasing_keeps_the_other_applications() {
        let before = "[Default Applications]\nimage/png=gimp.desktop;eog.desktop;\ntext/plain=gedit.desktop;\n";
        let on = mimeapps_edit(before, &["image/png", "image/jpeg"], true);
        assert!(
            on.contains(&format!(
                "image/png={DESKTOP_FILE};gimp.desktop;eog.desktop;"
            )),
            "{on}"
        );
        assert!(
            on.contains(&format!("image/jpeg={DESKTOP_FILE};"))
                && on.contains("text/plain=gedit.desktop;")
        );
        assert!(mimeapps_has(&on, "image/png"));
        // enabling twice does not stack our entry
        assert_eq!(mimeapps_edit(&on, &["image/png", "image/jpeg"], true), on);
        let off = mimeapps_edit(&on, &["image/png", "image/jpeg"], false);
        assert!(
            off.contains("image/png=gimp.desktop;eog.desktop;")
                && !off.contains(DESKTOP_FILE)
                && !off.contains("image/jpeg")
        );
        assert!(!mimeapps_has(&off, "image/png"));
    }

    #[test]
    fn an_unreadable_mimeapps_list_is_not_overwritten() {
        let d = std::env::temp_dir().join(format!("boni_assoc_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (data, config) = (d.join("data"), d.join("config"));
        std::fs::create_dir_all(&config).unwrap();
        let list = config.join("mimeapps.list");
        std::fs::write(&list, [0xff, 0xfe, 0x00, 0x41]).unwrap();
        assert!(apply_linux(&data, &config, "/x/iv", &["png"], true).is_err());
        assert_eq!(std::fs::read(&list).unwrap(), vec![0xff, 0xfe, 0x00, 0x41]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
