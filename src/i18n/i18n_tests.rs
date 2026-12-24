//! Tests of `i18n.rs`.

use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_switch_and_fall_back() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(set_language("de"), "de");
        assert_eq!(tr("File"), "Datei");
        assert_eq!(tr("Something unknown"), "Something unknown");
        assert_eq!(set_language("hu"), "hu");
        assert_eq!(tr("Edit"), "Szerkesztés");
        assert_eq!(
            set_language("xx"),
            "en",
            "unknown language falls back to English"
        );
        assert_eq!(tr("File"), "File");
    }

    #[test]
    fn language_files_are_read() {
        let (name, map) = parse_lang_file(
            "# comment\nname=Español\nFile=Archivo\nOpen...=Abrir=...\n\nEdit = Editar\n",
        );
        assert_eq!(name.as_deref(), Some("Español"));
        assert_eq!(map["File"], "Archivo");
        assert_eq!(map["Open..."], "Abrir=...");
        assert_eq!(map["Edit"], "Editar");
    }

    fn all_pairs(code: &str) -> Vec<(&'static str, &'static str)> {
        match code {
            "de" => DE
                .iter()
                .chain(crate::i18n_more::DE_MORE.iter())
                .copied()
                .collect(),
            _ => HU
                .iter()
                .chain(crate::i18n_more::HU_MORE.iter())
                .copied()
                .collect(),
        }
    }

    #[test]
    fn built_in_tables_have_no_duplicates_and_cover_the_same_texts() {
        for code in ["de", "hu"] {
            let mut seen = std::collections::HashSet::new();
            for (k, v) in all_pairs(code) {
                assert!(seen.insert(k), "duplicate key {k} in {code}");
                assert!(!v.is_empty());
                // a translation keeps the places of the English text
                assert_eq!(
                    k.matches("{}").count(),
                    if v.contains("{1}") {
                        v.matches("{1}").count()
                            + v.matches("{2}").count()
                            + v.matches("{3}").count()
                            + v.matches("{4}").count()
                    } else {
                        v.matches("{}").count()
                    },
                    "places differ: {k} / {v}"
                );
            }
        }
        let de: std::collections::HashSet<&str> = all_pairs("de").iter().map(|p| p.0).collect();
        let hu: std::collections::HashSet<&str> = all_pairs("hu").iter().map(|p| p.0).collect();
        assert_eq!(de, hu, "German and Hungarian translate the same texts");
    }

    /// The text of a Rust string literal as the program sees it.
    fn unescape(s: &str) -> String {
        let mut out = String::new();
        let mut it = s.chars().peekable();
        while let Some(c) = it.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match it.next() {
                Some('n') => out.push('\n'),
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('\\') => out.push('\\'),
                Some('u') => {
                    let hex: String = it.by_ref().skip(1).take_while(|c| *c != '}').collect();
                    out.push(
                        u32::from_str_radix(&hex, 16)
                            .ok()
                            .and_then(char::from_u32)
                            .unwrap_or('?'),
                    );
                }
                Some(o) => out.push(o),
                None => {}
            }
        }
        out
    }

    /// The texts that sit in tables and arrays of the program (effect names, tool hints, help ...) are translated too.
    #[test]
    fn the_texts_in_the_programs_tables_are_translated() {
        let tables: Vec<std::collections::HashSet<String>> = ["de", "hu"]
            .iter()
            .map(|c| all_pairs(c).iter().map(|p| unescape(p.0)).collect())
            .collect();
        let mut wanted: Vec<String> = vec![];
        wanted.extend(crate::effects::NAMES.iter().map(|s| s.to_string()));
        for (g, _) in crate::effects::CATEGORIES {
            wanted.push(g.to_string());
        }
        for nr in 1..=crate::effects::NAMES.len() {
            let (a, b) = crate::effects::slider_names(nr);
            wanted.extend(
                [a, b]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string()),
            );
        }
        wanted.extend(crate::imgmenu::SHAPE_NAMES.iter().map(|s| s.to_string()));
        wanted.extend(crate::effects_dlg::TILT_MODES.iter().map(|s| s.to_string()));
        wanted.extend(
            crate::effects_dlg::BUBBLE_SHAPES
                .iter()
                .map(|s| s.to_string()),
        );
        wanted.extend(
            crate::effects_dlg::BUBBLE_TAILS
                .iter()
                .map(|t| t.1.to_string()),
        );
        for (h, lines) in crate::help::HELP {
            wanted.push(h.to_string());
            wanted.extend(lines.iter().map(|s| s.to_string()));
        }
        for (h, rows) in crate::help::SHORTCUTS {
            wanted.push(h.to_string());
            wanted.extend(rows.iter().map(|r| r.1.to_string()));
        }
        use crate::paint::Tool::*;
        for t in [
            Select, Pencil, Line, Rect, Ellipse, Fill, Eraser, Clone, Gradient, Text, Arrow,
            Replace, Straighten, Measure,
        ] {
            let h = t.options().hint;
            if !h.is_empty() {
                wanted.push(h.to_string());
            }
        }
        let missing: Vec<String> = wanted
            .iter()
            .flat_map(|w| {
                tables
                    .iter()
                    .zip(["de", "hu"])
                    .filter(|(t, _)| !t.contains(w))
                    .map(move |(_, c)| format!("{c}: {w:?}"))
            })
            .collect();
        assert!(
            missing.is_empty(),
            "texts without a translation:\n{}",
            missing.join("\n")
        );
    }

    /// Every text the program passes to `tr("...")` has a German and a Hungarian translation.
    #[test]
    fn every_translated_text_of_the_program_is_in_both_tables() {
        let tables: Vec<std::collections::HashSet<String>> = ["de", "hu"]
            .iter()
            .map(|c| all_pairs(c).iter().map(|p| unescape(p.0)).collect())
            .collect();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = vec![];
        // (the sources lie in sub-folders by feature: all of them are looked at)
        fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    rust_files(&path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut files = vec![];
        rust_files(&dir, &mut files);
        assert!(files.len() > 30, "the program's sources were found");
        for path in files {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            // (test files are skipped: they may call `tr` with texts of their own)
            if !name.ends_with(".rs")
                || name.ends_with("tests.rs")
                || name.starts_with("i18n")
                || name == "filedlg.rs"
            {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let body = match text.find("#[cfg(test)]\nmod ") {
                Some(i) => &text[..i],
                None => &text,
            };
            let mut rest = body;
            while let Some(i) = rest.find("tr(\"") {
                let start = i + 4;
                let tail = &rest[start..];
                let mut end = 0;
                let b = tail.as_bytes();
                while end < b.len() && b[end] != b'"' {
                    end += if b[end] == b'\\' { 2 } else { 1 };
                }
                let lit = unescape(&tail[..end.min(tail.len())]);
                let is_call = i == 0
                    || !rest.as_bytes()[i - 1].is_ascii_alphanumeric()
                    || rest[..i].ends_with("i18n::");
                if is_call
                    && lit.chars().filter(|c| c.is_alphabetic()).count() >= 2
                    && lit != "Boni"
                {
                    for (t, code) in tables.iter().zip(["de", "hu"]) {
                        if !t.contains(&lit) {
                            missing.push(format!("{name}: {code}: {lit:?}"));
                        }
                    }
                }
                rest = &tail[end.min(tail.len())..];
            }
        }
        assert!(
            missing.is_empty(),
            "texts without a translation:\n{}",
            missing.join("\n")
        );
    }
}
