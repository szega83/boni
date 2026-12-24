//! Settings kept in a small key=value file (the original uses i_view64.ini).

use std::path::{Path, PathBuf};

/// Undo steps are clamped to 0..=20.
pub const UNDO_MAX: usize = 20;
/// "max. 15 most recently used open/save files" (resource text).
pub const RECENT_MAX: usize = 15;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FitMode {
    AllToDesktop,
    BigToDesktop,
    WindowToImage,
    AllToWindow,
    BigToWindow,
    Width,
    Height,
    SmallSide,
    None,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SortMode {
    Name,
    NaturalName,
    Date,
    Size,
    Extension,
    NoSort,
}

#[derive(Clone)]
pub struct Settings {
    pub fit: FitMode,
    pub zoom_factor: i32,
    pub zoom_option: u8,
    pub undo_levels: usize,
    pub jpeg_quality: u8,
    pub back_color: [u8; 3],
    pub wheel_browse: bool,
    /// Play animated GIFs when they are opened.
    pub animate_gifs: bool,
    /// Ask before a picture with unsaved changes is replaced or the program closes.
    pub ask_save_changes: bool,
    pub center_small: bool,
    pub resample_fit: bool,
    pub zoom_resample: bool,
    pub slideshow_secs: f32,
    pub thumb_w: u32,
    pub thumb_h: u32,
    pub sort: SortMode,
    pub sort_desc: bool,
    pub recent: Vec<PathBuf>,
    pub recent_saved: Vec<PathBuf>,
    pub autocrop_tol: u8,
    pub language: String,
    pub last_dir: Option<PathBuf>,
    pub fs_fit_small: bool,
    pub fs_hide_cursor: bool,
    pub fs_show_name: bool,
    pub fs_back: [u8; 3],
    pub auto_page_thumbs: bool,
    /// Checkerboard behind transparent pictures (like Inkscape's checkerboard background).
    pub checkerboard: bool,
    /// Background of the picture area (the new design uses a light blue-grey).
    pub view_bg: [u8; 3],
    /// 0 = system default, 1 = light, 2 = dark.
    pub theme: u8,
    /// Linux only: use the X11 window system (also under Wayland, through XWayland). Wayland compositors move a
    /// window by themselves when it changes size, X11 lets the program keep its top left corner in place.
    pub linux_x11: bool,
    /// Effects > Blur: the amount last used (1 - 99), as the original remembers it.
    pub blur_amount: i32,
    /// Effects browser: the effect (1 - 47) that was selected last.
    pub effects_filter: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            fit: FitMode::BigToDesktop, // FitWindowOption default 5 = fit only big images to desktop
            zoom_factor: 10,            // Viewing/ZoomFactor default 10
            zoom_option: 0,             // Viewing/ZoomOption default 0
            undo_levels: 5,             // Others/UndoLevels default 5, clamped 0..20
            jpeg_quality: 80,           // JPEG/Save Quality default 0x50
            back_color: [0, 0, 0],      // Viewing/BackColor default 0
            ask_save_changes: true, // estimated (the original has this option, its default is not known)
            animate_gifs: true, // estimated (the original plays them; the option name is not known)
            wheel_browse: true, // Others/MouseWheelBrowsing default 1
            center_small: true, // Viewing/Centered default 1
            resample_fit: true, // Viewing/UseResample default 1
            zoom_resample: true, // Viewing/UseZoomResample default 1
            slideshow_secs: 5.0, // estimated
            thumb_w: 160,       // estimated
            thumb_h: 120,       // estimated
            sort: SortMode::NaturalName, // estimated (FileSortOrder default 9, unmapped)
            sort_desc: false,
            recent: vec![],
            recent_saved: vec![],
            language: "en".into(),
            autocrop_tol: 0, // estimated: the original's default for 'Tolerance value for Auto crop borders' (0 - 128) was not found
            last_dir: None,
            fs_fit_small: true, // estimated (full screen options of the original were not read)
            fs_hide_cursor: true, // estimated
            fs_show_name: false, // estimated
            fs_back: [0, 0, 0], // estimated
            auto_page_thumbs: false, // estimated
            checkerboard: true, // added on request: default on
            view_bg: [212, 212, 212], // #D4D4D4 (light theme; the dark theme shows #181818 for this default)
            theme: 0,
            linux_x11: true,
            effects_filter: 1,
            blur_amount: 33, // Effects.dll: GetPrivateProfileInt("Effects","Blur",0x21)
        }
    }
}

/// The program's settings folder (also searched for a `Languages` folder).
pub fn config_dir() -> Option<PathBuf> {
    config_path().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

/// Set by the tests that run the window without a display: nothing is written to (or read from) the real configuration.
pub static NO_CONFIG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn config_path() -> Option<PathBuf> {
    config_base().map(|b| b.join("Boni").join("settings.ini"))
}

/// The settings folder of the program's earlier name (read when Boni has no settings of its own yet, never written).
pub fn legacy_config_dir() -> Option<PathBuf> {
    config_base().map(|b| b.join("IrfanViewNG"))
}

fn config_base() -> Option<PathBuf> {
    if NO_CONFIG.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
}

/// Boni's own settings file wins; only when it does not exist, the file of the earlier name is read (never written).
fn read_with_legacy(
    own: &std::path::Path,
    legacy: Option<&std::path::Path>,
) -> std::io::Result<String> {
    std::fs::read_to_string(own).or_else(|e| match legacy {
        Some(l) if e.kind() == std::io::ErrorKind::NotFound => std::fs::read_to_string(l),
        _ => Err(e),
    })
}

fn fit_to_n(f: FitMode) -> i32 {
    match f {
        FitMode::WindowToImage => 0,
        FitMode::AllToWindow => 1,
        FitMode::BigToWindow => 2,
        FitMode::Width => 3,
        FitMode::Height => 4,
        FitMode::SmallSide => 5,
        FitMode::None => 6,
        FitMode::AllToDesktop => 7,
        FitMode::BigToDesktop => 8,
    }
}

fn n_to_fit(n: i32) -> FitMode {
    match n {
        0 => FitMode::WindowToImage,
        1 => FitMode::AllToWindow,
        3 => FitMode::Width,
        4 => FitMode::Height,
        5 => FitMode::SmallSide,
        6 => FitMode::None,
        7 => FitMode::AllToDesktop,
        2 => FitMode::BigToWindow,
        _ => FitMode::BigToDesktop,
    }
}

fn sort_to_n(s: SortMode) -> i32 {
    match s {
        SortMode::Name => 0,
        SortMode::NaturalName => 1,
        SortMode::Date => 2,
        SortMode::Size => 3,
        SortMode::Extension => 4,
        SortMode::NoSort => 5,
    }
}

fn n_to_sort(n: i32) -> SortMode {
    match n {
        0 => SortMode::Name,
        2 => SortMode::Date,
        3 => SortMode::Size,
        4 => SortMode::Extension,
        5 => SortMode::NoSort,
        _ => SortMode::NaturalName,
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut s = Settings::default();
        let Some(p) = config_path() else { return s };
        let text = read_with_legacy(
            &p,
            legacy_config_dir()
                .map(|d| d.join("settings.ini"))
                .as_deref(),
        );
        let Ok(text) = text else {
            return s;
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim() {
                "fit" => s.fit = n_to_fit(v.parse().unwrap_or(8)),
                "zoom_factor" => s.zoom_factor = v.parse().unwrap_or(10).clamp(1, 1000),
                "zoom_option" => s.zoom_option = v.parse().unwrap_or(0),
                "undo_levels" => s.undo_levels = v.parse::<usize>().unwrap_or(5).min(UNDO_MAX),
                "jpeg_quality" => s.jpeg_quality = v.parse().unwrap_or(80),
                "back_color" => {
                    let c: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if c.len() == 3 {
                        s.back_color = [c[0], c[1], c[2]];
                    }
                }
                "wheel_browse" => s.wheel_browse = v == "1",
                "animate_gifs" => s.animate_gifs = v == "1",
                "ask_save_changes" => s.ask_save_changes = v == "1",
                "center_small" => s.center_small = v == "1",
                "resample_fit" => s.resample_fit = v == "1",
                "zoom_resample" => s.zoom_resample = v == "1",
                "slideshow_secs" => {
                    s.slideshow_secs = clean_slideshow_secs(v.parse().unwrap_or(5.0))
                }
                "sort" => s.sort = n_to_sort(v.parse().unwrap_or(1)),
                "sort_desc" => s.sort_desc = v == "1",
                "recent" => s.recent.push(PathBuf::from(v)),
                "saved" => s.recent_saved.push(PathBuf::from(v)),
                "language" => s.language = v.to_string(),
                "autocrop_tol" => s.autocrop_tol = v.parse::<u8>().unwrap_or(0).min(128),
                "fs_fit_small" => s.fs_fit_small = v == "1",
                "fs_hide_cursor" => s.fs_hide_cursor = v == "1",
                "fs_show_name" => s.fs_show_name = v == "1",
                "auto_page_thumbs" => s.auto_page_thumbs = v == "1",
                "checkerboard" => s.checkerboard = v == "1",
                "effects_filter" => s.effects_filter = v.parse::<usize>().unwrap_or(1).clamp(1, 47),
                "blur_amount" => s.blur_amount = v.parse::<i32>().unwrap_or(33).clamp(1, 99),
                "linux_x11" => s.linux_x11 = v == "1",
                "theme" => s.theme = v.parse::<u8>().unwrap_or(0).min(2),
                "view_bg" => {
                    let c: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if c.len() == 3 {
                        s.view_bg = [c[0], c[1], c[2]];
                    }
                }
                "fs_back" => {
                    let c: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                    if c.len() == 3 {
                        s.fs_back = [c[0], c[1], c[2]];
                    }
                }
                "last_dir" => s.last_dir = Some(PathBuf::from(v)),
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let Some(p) = config_path() else { return };
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let b = |x: bool| if x { "1" } else { "0" };
        let mut t = String::new();
        t.push_str(&format!("fit={}\n", fit_to_n(self.fit)));
        t.push_str(&format!("zoom_factor={}\n", self.zoom_factor));
        t.push_str(&format!("zoom_option={}\n", self.zoom_option));
        t.push_str(&format!("undo_levels={}\n", self.undo_levels));
        t.push_str(&format!("jpeg_quality={}\n", self.jpeg_quality));
        t.push_str(&format!(
            "back_color={},{},{}\n",
            self.back_color[0], self.back_color[1], self.back_color[2]
        ));
        t.push_str(&format!("wheel_browse={}\n", b(self.wheel_browse)));
        t.push_str(&format!("animate_gifs={}\n", b(self.animate_gifs)));
        t.push_str(&format!("ask_save_changes={}\n", b(self.ask_save_changes)));
        t.push_str(&format!("center_small={}\n", b(self.center_small)));
        t.push_str(&format!("resample_fit={}\n", b(self.resample_fit)));
        t.push_str(&format!("zoom_resample={}\n", b(self.zoom_resample)));
        t.push_str(&format!("slideshow_secs={}\n", self.slideshow_secs));
        t.push_str(&format!("sort={}\n", sort_to_n(self.sort)));
        t.push_str(&format!("sort_desc={}\n", b(self.sort_desc)));
        if let Some(d) = &self.last_dir {
            t.push_str(&format!("last_dir={}\n", d.display()));
        }
        t.push_str(&format!("fs_fit_small={}\n", b(self.fs_fit_small)));
        t.push_str(&format!("fs_hide_cursor={}\n", b(self.fs_hide_cursor)));
        t.push_str(&format!("fs_show_name={}\n", b(self.fs_show_name)));
        t.push_str(&format!("auto_page_thumbs={}\n", b(self.auto_page_thumbs)));
        t.push_str(&format!("checkerboard={}\n", b(self.checkerboard)));
        t.push_str(&format!("theme={}\n", self.theme));
        t.push_str(&format!("linux_x11={}\n", b(self.linux_x11)));
        t.push_str(&format!("blur_amount={}\n", self.blur_amount));
        t.push_str(&format!("effects_filter={}\n", self.effects_filter));
        t.push_str(&format!(
            "view_bg={},{},{}\n",
            self.view_bg[0], self.view_bg[1], self.view_bg[2]
        ));
        t.push_str(&format!(
            "fs_back={},{},{}\n",
            self.fs_back[0], self.fs_back[1], self.fs_back[2]
        ));
        t.push_str(&format!("autocrop_tol={}\n", self.autocrop_tol));
        t.push_str(&format!("language={}\n", self.language));
        for r in &self.recent_saved {
            t.push_str(&format!("saved={}\n", r.display()));
        }
        for r in &self.recent {
            t.push_str(&format!("recent={}\n", r.display()));
        }
        let _ = std::fs::write(p, t);
    }

    /// "Show Recent files in File menu (max. 15 most recently used)" (resource text in the original).
    pub fn add_recent_saved(&mut self, p: &Path) {
        self.recent_saved.retain(|r| r != p);
        self.recent_saved.insert(0, p.to_path_buf());
        self.recent_saved.truncate(RECENT_MAX);
    }

    pub fn add_recent(&mut self, p: &Path) {
        self.recent.retain(|r| r != p);
        self.recent.insert(0, p.to_path_buf());
        self.recent.truncate(RECENT_MAX);
    }
}
/// Shortest and longest slideshow interval the preferences dialog offers (seconds).
pub const SLIDESHOW_RANGE: std::ops::RangeInclusive<f32> = 0.5..=600.0;

/// A saved interval that is not a usable number (NaN, infinite, negative, outside the dialog's range) would make the
/// slideshow timer panic or run wild, so it is pulled into the range; unusable values fall back to the default 5 s.
pub fn clean_slideshow_secs(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(*SLIDESHOW_RANGE.start(), *SLIDESHOW_RANGE.end())
    } else {
        5.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slideshow_interval_is_always_usable() {
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(clean_slideshow_secs(v), 5.0);
        }
        assert_eq!(clean_slideshow_secs(-3.0), 0.5);
        assert_eq!(clean_slideshow_secs(0.0), 0.5);
        assert_eq!(clean_slideshow_secs(9999.0), 600.0);
        assert_eq!(clean_slideshow_secs(2.5), 2.5);
        assert!(std::time::Duration::try_from_secs_f32(clean_slideshow_secs(f32::NAN)).is_ok());
    }

    #[test]
    fn boni_settings_win_and_the_earlier_names_settings_are_the_fallback() {
        let d = std::env::temp_dir().join(format!("boni_legacy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Boni")).unwrap();
        std::fs::create_dir_all(d.join("IrfanViewNG")).unwrap();
        let (own, old) = (
            d.join("Boni/settings.ini"),
            d.join("IrfanViewNG/settings.ini"),
        );
        // clean install: nothing to read
        assert!(read_with_legacy(&own, Some(&old)).is_err());
        // upgrade: only the legacy file exists
        std::fs::write(&old, "jpeg_quality=91\n").unwrap();
        assert_eq!(
            read_with_legacy(&own, Some(&old)).unwrap(),
            "jpeg_quality=91\n"
        );
        // Boni's file takes over, the legacy file is left alone
        std::fs::write(&own, "jpeg_quality=70\n").unwrap();
        assert_eq!(
            read_with_legacy(&own, Some(&old)).unwrap(),
            "jpeg_quality=70\n"
        );
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "jpeg_quality=91\n");
        let _ = std::fs::remove_dir_all(&d);
    }
}
