//! Interface languages. English texts are the keys; a language replaces them where it knows a translation.
//! Built in: English, Deutsch, Magyar. More languages can be added without rebuilding: put a text file named
//! `<anything>.lang` into a `Languages` folder next to the program (or into the program's settings folder).
//! First line `name=Español`, then one `English text=Translated text` per line ('#' starts a comment).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::RwLock;

/// The texts of the language in use: exact texts, and texts with `{}` places (messages that contain a number, a
/// file name ...), which are matched against the English text piece by piece.
struct Table {
    exact: HashMap<String, String>,
    templates: Vec<(Vec<String>, String)>,
}

impl Table {
    fn new(map: HashMap<String, String>) -> Self {
        let templates = map
            .iter()
            .filter(|(k, _)| k.contains("{}"))
            .map(|(k, v)| (k.split("{}").map(|p| p.to_string()).collect(), v.clone()))
            .collect();
        Table {
            exact: map,
            templates,
        }
    }

    /// Translates `s`: the exact text, else a template whose pieces all appear in `s` in order.
    fn lookup(&self, s: &str) -> Option<String> {
        if let Some(v) = self.exact.get(s) {
            return Some(v.clone());
        }
        'tpl: for (pieces, translation) in &self.templates {
            let first = &pieces[0];
            let last = &pieces[pieces.len() - 1];
            if !s.starts_with(first.as_str())
                || !s.ends_with(last.as_str())
                || s.len() < first.len() + last.len()
            {
                continue;
            }
            let end = s.len() - last.len();
            let mut pos = first.len();
            let mut caps: Vec<&str> = vec![];
            for piece in &pieces[1..pieces.len() - 1] {
                let Some(i) = s[pos..end].find(piece.as_str()) else {
                    continue 'tpl;
                };
                caps.push(&s[pos..pos + i]);
                pos += i + piece.len();
            }
            caps.push(&s[pos..end]);
            if caps.len() != pieces.len() - 1 {
                continue;
            }
            // fill the places of the translation: {1}, {2} ... when it numbers them (the word order may differ), else in order
            // (a place may itself hold a translatable text, e.g. the reason of an error)
            let caps: Vec<String> = caps
                .iter()
                .map(|c| self.exact.get(*c).cloned().unwrap_or_else(|| c.to_string()))
                .collect();
            let mut out = translation.clone();
            if out.contains("{1}") {
                for (i, c) in caps.iter().enumerate() {
                    out = out.replace(&format!("{{{}}}", i + 1), c);
                }
            } else {
                for c in &caps {
                    out = out.replacen("{}", c, 1);
                }
            }
            return Some(out);
        }
        None
    }
}

static TABLE: RwLock<Option<Table>> = RwLock::new(None);

/// Tests that switch the language take this lock (the language is a global setting).
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A count with its noun in the right number: `plural(5, "{} file found", "{} files found")` (the templates are translated).
pub fn plural(n: usize, one: &str, many: &str) -> String {
    tr(if n == 1 { one } else { many }).replace("{}", &n.to_string())
}

/// Translate an English interface text (returns it unchanged when the language has no translation). Texts that
/// contain numbers or names are found through the templates of the table (`Page {} of {}`).
pub fn tr(s: &str) -> String {
    match TABLE.read().ok().as_ref().and_then(|t| t.as_ref()) {
        Some(t) => t.lookup(s).unwrap_or_else(|| s.to_string()),
        None => s.to_string(),
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Language {
    pub code: String,
    pub name: String,
    /// None for the built-in languages, the file of a loadable one.
    pub file: Option<PathBuf>,
}

pub fn builtin_languages() -> Vec<Language> {
    [("en", "English"), ("de", "Deutsch"), ("hu", "Magyar")]
        .iter()
        .map(|(c, n)| Language {
            code: c.to_string(),
            name: n.to_string(),
            file: None,
        })
        .collect()
}

fn language_dirs() -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(d) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join("Languages")))
    {
        v.push(d);
    }
    if let Some(d) = crate::settings::config_dir() {
        v.push(d.join("Languages"));
    }
    // language files of the earlier name still work; Boni's own copies come first and win
    if let Some(d) = crate::settings::legacy_config_dir() {
        v.push(d.join("Languages"));
    }
    v
}

/// Built-in languages plus the `.lang` files found in the language folders.
pub fn available_languages() -> Vec<Language> {
    let mut all = builtin_languages();
    for dir in language_dirs() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|e| e == "lang").unwrap_or(false))
            .collect();
        files.sort();
        for f in files {
            let (name, _) = parse_lang_file(&std::fs::read_to_string(&f).unwrap_or_default());
            let code = format!(
                "file:{}",
                f.file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default()
            );
            let name = name.unwrap_or_else(|| {
                f.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default()
            });
            if !all.iter().any(|l| l.code == code) {
                all.push(Language {
                    code,
                    name,
                    file: Some(f),
                });
            }
        }
    }
    all
}

pub fn parse_lang_file(text: &str) -> (Option<String>, HashMap<String, String>) {
    let mut name = None;
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        // the translation may contain '=' itself, the English key may not
        if let Some((k, v)) = line.split_once('=') {
            if k.trim().eq_ignore_ascii_case("name") && name.is_none() && map.is_empty() {
                name = Some(v.trim().to_string());
            } else {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    (name, map)
}

fn table_for(code: &str) -> Option<HashMap<String, String>> {
    let (a, b): (&[(&str, &str)], &[(&str, &str)]) = match code {
        "de" => (DE, crate::i18n_more::DE_MORE),
        "hu" => (HU, crate::i18n_more::HU_MORE),
        _ => return None,
    };
    Some(
        a.iter()
            .chain(b.iter())
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    )
}

/// Switch the interface language. Unknown codes fall back to English; returns the code in use.
pub fn set_language(code: &str) -> String {
    let (map, used) = if let Some(f) = code.strip_prefix("file:") {
        let found = language_dirs()
            .into_iter()
            .map(|d| d.join(f))
            .find(|p| p.is_file());
        match found {
            Some(p) => (
                Some(parse_lang_file(&std::fs::read_to_string(p).unwrap_or_default()).1),
                code.to_string(),
            ),
            None => (None, "en".to_string()),
        }
    } else {
        match table_for(code) {
            Some(t) => (Some(t), code.to_string()),
            None => (None, "en".to_string()),
        }
    };
    if let Ok(mut t) = TABLE.write() {
        *t = map.map(Table::new);
    }
    used
}

const DE: &[(&str, &str)] = &[
    ("File", "Datei"),
    ("Edit", "Bearbeiten"),
    ("Image", "Bild"),
    ("Options", "Optionen"),
    ("View", "Ansicht"),
    ("Help", "Hilfe"),
    ("Open...", "Öffnen..."),
    ("Reopen", "Neu laden"),
    ("Open Recent files", "Zuletzt geöffnete Dateien"),
    ("Clear Recent files", "Liste leeren"),
    ("Open Recent saved files", "Zuletzt gespeicherte Dateien"),
    ("Thumbnails", "Vorschaubilder"),
    ("Slideshow", "Diashow"),
    (
        "Batch Conversion/Rename...",
        "Stapelverarbeitung/Umbenennen...",
    ),
    ("Search files...", "Dateien suchen..."),
    ("Rename File...", "Datei umbenennen..."),
    ("Move File...", "Datei verschieben..."),
    ("Copy File...", "Datei kopieren..."),
    ("Delete File", "Datei löschen"),
    ("Save (original folder)", "Speichern (Originalordner)"),
    ("Save as...", "Speichern unter..."),
    ("Compare images...", "Bilder vergleichen..."),
    ("Exit", "Beenden"),
    ("Favorite menus", "Favoriten-Menüs"),
    ("Clear Favorite menus", "Favoriten-Menüs leeren"),
    ("Undo", "Rückgängig"),
    ("Redo", "Wiederholen"),
    ("Show Paint dialog   (F12)", "Mal-Dialog anzeigen   (F12)"),
    ("Create custom selection...", "Eigene Auswahl erstellen..."),
    (
        "Create maximized selection (ratio:)",
        "Maximale Auswahl erstellen (Seitenverhältnis:)",
    ),
    ("Current custom selection", "Aktuelle eigene Auswahl"),
    ("Restore last selection", "Letzte Auswahl wiederherstellen"),
    (
        "Maximise and centre selection",
        "Auswahl maximieren und zentrieren",
    ),
    (
        "Use inverted selection (for effects in Image menu)",
        "Invertierte Auswahl verwenden (für Effekte im Bild-Menü)",
    ),
    (
        "Set selection shape and grid",
        "Auswahlform und Raster festlegen",
    ),
    (
        "Rectangle selection (default)",
        "Rechteckige Auswahl (Standard)",
    ),
    ("Round selection", "Runde Auswahl"),
    ("Freehand selection", "Freihand-Auswahl"),
    ("No grid", "Kein Raster"),
    ("Golden Ratio grid", "Raster Goldener Schnitt"),
    ("Thirds grid", "Drittel-Raster"),
    ("Fourths grid", "Viertel-Raster"),
    ("Show fixed grid", "Festes Raster anzeigen"),
    ("Select all", "Alles auswählen"),
    ("Insert text...", "Text einfügen..."),
    (
        "Insert overlay/watermark colour/image...",
        "Überlagerung/Wasserzeichen einfügen...",
    ),
    ("Cut - selection", "Ausschneiden - Auswahl"),
    (
        "Cut - area outside of the selection",
        "Ausschneiden - Bereich außerhalb der Auswahl",
    ),
    (
        "Remove/Insert Strip (uses selection)",
        "Streifen entfernen/einfügen (nutzt Auswahl)",
    ),
    (
        "Remove horizontal strip (sel. height)",
        "Horizontalen Streifen entfernen (Auswahlhöhe)",
    ),
    (
        "Remove vertical strip (sel. width)",
        "Vertikalen Streifen entfernen (Auswahlbreite)",
    ),
    (
        "Insert horizontal strip (sel. height)",
        "Horizontalen Streifen einfügen (Auswahlhöhe)",
    ),
    (
        "Insert vertical strip (sel. width)",
        "Vertikalen Streifen einfügen (Auswahlbreite)",
    ),
    ("Crop selection (Cut out)", "Auswahl zuschneiden"),
    ("Auto-crop borders", "Ränder automatisch beschneiden"),
    (
        "Auto-crop borders - Show selection",
        "Ränder automatisch beschneiden - Auswahl zeigen",
    ),
    (
        "Crop visible image area (if scrollbars visible)",
        "Sichtbaren Bildbereich zuschneiden",
    ),
    (
        "Capture visible window area (incl. zoom)",
        "Sichtbaren Fensterbereich übernehmen (mit Zoom)",
    ),
    ("Copy", "Kopieren"),
    ("Paste", "Einfügen"),
    (
        "Paste Special (add on side)",
        "Einfügen Spezial (seitlich anfügen)",
    ),
    ("to Right", "nach rechts"),
    ("to Left", "nach links"),
    ("to Bottom", "nach unten"),
    ("to Top", "nach oben"),
    ("Change paste counter", "Einfüge-Zähler ändern"),
    ("Delete (Clear display)", "Löschen (Anzeige leeren)"),
    ("Clear Clipboard", "Zwischenablage leeren"),
    ("Information...", "Informationen..."),
    (
        "Rotate Left (counter-clockwise)",
        "Nach links drehen (gegen den Uhrzeigersinn)",
    ),
    (
        "Rotate Right (clockwise)",
        "Nach rechts drehen (im Uhrzeigersinn)",
    ),
    ("Vertical Flip", "Vertikal spiegeln"),
    ("Horizontal Flip", "Horizontal spiegeln"),
    ("Resize/Resample...", "Größe ändern/Neu berechnen..."),
    ("Change canvas size...", "Leinwandgröße ändern..."),
    ("Increase colour depth...", "Farbtiefe erhöhen..."),
    ("Decrease colour depth...", "Farbtiefe verringern..."),
    ("Convert to greyscale", "In Graustufen umwandeln"),
    ("Negative (invert image)", "Negativ (Bild invertieren)"),
    ("Colour corrections...", "Farbkorrekturen..."),
    ("Auto-adjust colours", "Farben automatisch anpassen"),
    ("Sharpen", "Schärfen"),
    ("Properties/Settings...", "Eigenschaften/Einstellungen..."),
    ("Change language...", "Sprache ändern..."),
    ("Set file associations...", "Dateizuordnungen festlegen..."),
    ("Sort file list", "Dateiliste sortieren"),
    ("by Name", "nach Name"),
    (
        "by Name (natural/logic order)",
        "nach Name (natürliche Reihenfolge)",
    ),
    ("by Date", "nach Datum"),
    ("by Size", "nach Größe"),
    ("by Extension (file type)", "nach Endung (Dateityp)"),
    ("No sort", "Nicht sortieren"),
    ("Descending", "Absteigend"),
    ("Show/hide status bar", "Statusleiste ein-/ausblenden"),
    ("Show/hide toolbar", "Werkzeugleiste ein-/ausblenden"),
    ("Show/hide menu bar", "Menüleiste ein-/ausblenden"),
    (
        "Display options (window mode)",
        "Anzeigeoptionen (Fenstermodus)",
    ),
    (
        "Fit window to image (1:1, recommended)",
        "Fenster an Bild anpassen (1:1, empfohlen)",
    ),
    ("Fit images to window", "Bilder an Fenster anpassen"),
    (
        "Fit only big images to window",
        "Nur große Bilder an Fenster anpassen",
    ),
    (
        "Fit images to window width",
        "Bilder an Fensterbreite anpassen",
    ),
    (
        "Fit images to window height",
        "Bilder an Fensterhöhe anpassen",
    ),
    (
        "Fit small image side to window",
        "Kleine Bildseite an Fenster anpassen",
    ),
    ("Fit images to desktop", "Bilder an Desktop anpassen"),
    (
        "Fit only big images to desktop",
        "Nur große Bilder an Desktop anpassen",
    ),
    ("Do not fit anything", "Nichts anpassen"),
    (
        "Use Resample for fitting (better quality)",
        "Beim Anpassen neu berechnen (bessere Qualität)",
    ),
    (
        "Centre (smaller) images in the window",
        "(Kleinere) Bilder im Fenster zentrieren",
    ),
    ("Full screen", "Vollbild"),
    (
        "Next File in Folder/List",
        "Nächste Datei im Ordner/in der Liste",
    ),
    (
        "Previous File in Folder/List",
        "Vorherige Datei im Ordner/in der Liste",
    ),
    (
        "First File in Folder/List",
        "Erste Datei im Ordner/in der Liste",
    ),
    (
        "Last File in Folder/List",
        "Letzte Datei im Ordner/in der Liste",
    ),
    (
        "Random File in Folder/List",
        "Zufällige Datei im Ordner/in der Liste",
    ),
    ("Refresh", "Aktualisieren"),
    ("Zoom In", "Vergrößern"),
    ("Zoom Out", "Verkleinern"),
    ("Lock Zoom  (Shift+L)", "Zoom sperren  (Shift+L)"),
    ("Original size", "Originalgröße"),
    ("About Boni...", "Über Boni..."),
    ("Open (O)", "Öffnen (O)"),
    ("Thumbnails (T)", "Vorschaubilder (T)"),
    ("Save as... (S)", "Speichern unter... (S)"),
    ("Delete file (Del)", "Datei löschen (Entf)"),
    ("Cut selection (Ctrl+X)", "Auswahl ausschneiden (Strg+X)"),
    ("Copy (Ctrl+C)", "Kopieren (Strg+C)"),
    ("Paste (Ctrl+V)", "Einfügen (Strg+V)"),
    ("Undo (Ctrl+Z)", "Rückgängig (Strg+Z)"),
    ("Image information (I)", "Bildinformationen (I)"),
    ("Zoom in (+)", "Vergrößern (+)"),
    ("Zoom out (-)", "Verkleinern (-)"),
    ("Previous file (Backspace)", "Vorherige Datei (Rücktaste)"),
    ("Next file (Space)", "Nächste Datei (Leertaste)"),
    ("Rotate left (L)", "Nach links drehen (L)"),
    ("Rotate right (R)", "Nach rechts drehen (R)"),
    (
        "Properties / Settings (P)",
        "Eigenschaften / Einstellungen (P)",
    ),
    (
        "No file loaded (use File->Open menu)",
        "Keine Datei geladen (Menü Datei->Öffnen benutzen)",
    ),
    ("OK", "OK"),
    ("Cancel", "Abbrechen"),
    ("Bold", "Fett"),
    ("Colour", "Farbe"),
];

const HU: &[(&str, &str)] = &[
    ("File", "Fájl"),
    ("Edit", "Szerkesztés"),
    ("Image", "Kép"),
    ("Options", "Beállítások"),
    ("View", "Nézet"),
    ("Help", "Súgó"),
    ("Open...", "Megnyitás..."),
    ("Reopen", "Újranyitás"),
    ("Open Recent files", "Legutóbbi fájlok megnyitása"),
    ("Clear Recent files", "Lista törlése"),
    (
        "Open Recent saved files",
        "Legutóbb mentett fájlok megnyitása",
    ),
    ("Thumbnails", "Bélyegképek"),
    ("Slideshow", "Diavetítés"),
    (
        "Batch Conversion/Rename...",
        "Kötegelt átalakítás/átnevezés...",
    ),
    ("Search files...", "Fájlok keresése..."),
    ("Rename File...", "Fájl átnevezése..."),
    ("Move File...", "Fájl áthelyezése..."),
    ("Copy File...", "Fájl másolása..."),
    ("Delete File", "Fájl törlése"),
    ("Save (original folder)", "Mentés (eredeti mappába)"),
    ("Save as...", "Mentés másként..."),
    ("Compare images...", "Képek összehasonlítása..."),
    ("Exit", "Kilépés"),
    ("Favorite menus", "Kedvenc menük"),
    ("Clear Favorite menus", "Kedvenc menük törlése"),
    ("Undo", "Visszavonás"),
    ("Redo", "Újra"),
    (
        "Show Paint dialog   (F12)",
        "Rajzeszközök megjelenítése   (F12)",
    ),
    (
        "Create custom selection...",
        "Egyéni kijelölés létrehozása...",
    ),
    (
        "Create maximized selection (ratio:)",
        "Legnagyobb kijelölés (arány:)",
    ),
    ("Current custom selection", "Jelenlegi egyéni kijelölés"),
    ("Restore last selection", "Utolsó kijelölés visszaállítása"),
    (
        "Maximise and centre selection",
        "Kijelölés maximalizálása és középre helyezése",
    ),
    (
        "Use inverted selection (for effects in Image menu)",
        "Fordított kijelölés (a Kép menü hatásaihoz)",
    ),
    ("Set selection shape and grid", "Kijelölés alakja és rács"),
    (
        "Rectangle selection (default)",
        "Téglalap kijelölés (alapértelmezett)",
    ),
    ("Round selection", "Kerek kijelölés"),
    ("Freehand selection", "Szabadkézi kijelölés"),
    ("No grid", "Nincs rács"),
    ("Golden Ratio grid", "Aranymetszés rács"),
    ("Thirds grid", "Harmadolás rács"),
    ("Fourths grid", "Negyedelés rács"),
    ("Show fixed grid", "Fix rács megjelenítése"),
    ("Select all", "Összes kijelölése"),
    ("Insert text...", "Szöveg beszúrása..."),
    (
        "Insert overlay/watermark colour/image...",
        "Fedőréteg/vízjel beszúrása...",
    ),
    ("Cut - selection", "Kivágás - kijelölés"),
    (
        "Cut - area outside of the selection",
        "Kivágás - a kijelölésen kívüli rész",
    ),
    (
        "Remove/Insert Strip (uses selection)",
        "Sáv eltávolítása/beszúrása (a kijelölést használja)",
    ),
    (
        "Remove horizontal strip (sel. height)",
        "Vízszintes sáv eltávolítása (kijelölés magassága)",
    ),
    (
        "Remove vertical strip (sel. width)",
        "Függőleges sáv eltávolítása (kijelölés szélessége)",
    ),
    (
        "Insert horizontal strip (sel. height)",
        "Vízszintes sáv beszúrása (kijelölés magassága)",
    ),
    (
        "Insert vertical strip (sel. width)",
        "Függőleges sáv beszúrása (kijelölés szélessége)",
    ),
    ("Crop selection (Cut out)", "Kijelölés körbevágása"),
    ("Auto-crop borders", "Szegélyek automatikus levágása"),
    (
        "Auto-crop borders - Show selection",
        "Szegélyek automatikus levágása - kijelölés mutatása",
    ),
    (
        "Crop visible image area (if scrollbars visible)",
        "Látható képrész körbevágása",
    ),
    (
        "Capture visible window area (incl. zoom)",
        "Látható ablakrész rögzítése (nagyítással)",
    ),
    ("Copy", "Másolás"),
    ("Paste", "Beillesztés"),
    (
        "Paste Special (add on side)",
        "Beillesztés külön (oldalra fűzve)",
    ),
    ("to Right", "jobbra"),
    ("to Left", "balra"),
    ("to Bottom", "lefelé"),
    ("to Top", "felfelé"),
    ("Change paste counter", "Beillesztési számláló módosítása"),
    ("Delete (Clear display)", "Törlés (kijelző törlése)"),
    ("Clear Clipboard", "Vágólap törlése"),
    ("Information...", "Információ..."),
    (
        "Rotate Left (counter-clockwise)",
        "Forgatás balra (óramutatóval ellentétesen)",
    ),
    (
        "Rotate Right (clockwise)",
        "Forgatás jobbra (óramutató irányában)",
    ),
    ("Vertical Flip", "Függőleges tükrözés"),
    ("Horizontal Flip", "Vízszintes tükrözés"),
    ("Resize/Resample...", "Átméretezés/Újramintavételezés..."),
    ("Change canvas size...", "Vászonméret módosítása..."),
    ("Increase colour depth...", "Színmélység növelése..."),
    ("Decrease colour depth...", "Színmélység csökkentése..."),
    ("Convert to greyscale", "Átalakítás szürkeárnyalatossá"),
    ("Negative (invert image)", "Negatív (kép invertálása)"),
    ("Colour corrections...", "Színkorrekciók..."),
    ("Auto-adjust colours", "Színek automatikus beállítása"),
    ("Sharpen", "Élesítés"),
    ("Properties/Settings...", "Tulajdonságok/Beállítások..."),
    ("Change language...", "Nyelv módosítása..."),
    ("Set file associations...", "Fájltársítások beállítása..."),
    ("Sort file list", "Fájllista rendezése"),
    ("by Name", "név szerint"),
    (
        "by Name (natural/logic order)",
        "név szerint (természetes sorrend)",
    ),
    ("by Date", "dátum szerint"),
    ("by Size", "méret szerint"),
    (
        "by Extension (file type)",
        "kiterjesztés szerint (fájltípus)",
    ),
    ("No sort", "Nincs rendezés"),
    ("Descending", "Csökkenő"),
    ("Show/hide status bar", "Állapotsor megjelenítése/elrejtése"),
    ("Show/hide toolbar", "Eszköztár megjelenítése/elrejtése"),
    ("Show/hide menu bar", "Menüsor megjelenítése/elrejtése"),
    (
        "Display options (window mode)",
        "Megjelenítési beállítások (ablakmód)",
    ),
    (
        "Fit window to image (1:1, recommended)",
        "Ablak igazítása a képhez (1:1, ajánlott)",
    ),
    ("Fit images to window", "Képek igazítása az ablakhoz"),
    (
        "Fit only big images to window",
        "Csak a nagy képek igazítása az ablakhoz",
    ),
    (
        "Fit images to window width",
        "Képek igazítása az ablak szélességéhez",
    ),
    (
        "Fit images to window height",
        "Képek igazítása az ablak magasságához",
    ),
    (
        "Fit small image side to window",
        "A kis képoldal igazítása az ablakhoz",
    ),
    ("Fit images to desktop", "Képek igazítása az asztalhoz"),
    (
        "Fit only big images to desktop",
        "Csak a nagy képek igazítása az asztalhoz",
    ),
    ("Do not fit anything", "Ne igazítson semmit"),
    (
        "Use Resample for fitting (better quality)",
        "Újramintavételezés igazításkor (jobb minőség)",
    ),
    (
        "Centre (smaller) images in the window",
        "(Kisebb) képek középre igazítása",
    ),
    ("Full screen", "Teljes képernyő"),
    (
        "Next File in Folder/List",
        "Következő fájl a mappában/listában",
    ),
    (
        "Previous File in Folder/List",
        "Előző fájl a mappában/listában",
    ),
    ("First File in Folder/List", "Első fájl a mappában/listában"),
    (
        "Last File in Folder/List",
        "Utolsó fájl a mappában/listában",
    ),
    (
        "Random File in Folder/List",
        "Véletlen fájl a mappában/listában",
    ),
    ("Refresh", "Frissítés"),
    ("Zoom In", "Nagyítás"),
    ("Zoom Out", "Kicsinyítés"),
    ("Lock Zoom  (Shift+L)", "Nagyítás zárolása  (Shift+L)"),
    ("Original size", "Eredeti méret"),
    ("About Boni...", "A Boni névjegye..."),
    ("Open (O)", "Megnyitás (O)"),
    ("Thumbnails (T)", "Bélyegképek (T)"),
    ("Save as... (S)", "Mentés másként... (S)"),
    ("Delete file (Del)", "Fájl törlése (Del)"),
    ("Cut selection (Ctrl+X)", "Kijelölés kivágása (Ctrl+X)"),
    ("Copy (Ctrl+C)", "Másolás (Ctrl+C)"),
    ("Paste (Ctrl+V)", "Beillesztés (Ctrl+V)"),
    ("Undo (Ctrl+Z)", "Visszavonás (Ctrl+Z)"),
    ("Image information (I)", "Kép információi (I)"),
    ("Zoom in (+)", "Nagyítás (+)"),
    ("Zoom out (-)", "Kicsinyítés (-)"),
    ("Previous file (Backspace)", "Előző fájl (Backspace)"),
    ("Next file (Space)", "Következő fájl (Szóköz)"),
    ("Rotate left (L)", "Forgatás balra (L)"),
    ("Rotate right (R)", "Forgatás jobbra (R)"),
    (
        "Properties / Settings (P)",
        "Tulajdonságok / Beállítások (P)",
    ),
    (
        "No file loaded (use File->Open menu)",
        "Nincs betöltött fájl (használja a Fájl->Megnyitás menüt)",
    ),
    ("OK", "OK"),
    ("Cancel", "Mégse"),
    ("Bold", "Félkövér"),
    ("Colour", "Szín"),
];

#[cfg(test)]
#[path = "i18n_tests.rs"]
mod i18n_tests;
