//! Folder ordering and navigation between images.

use super::*;

pub(super) fn list_images(dir: &Path, sort: SortMode, desc: bool) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_file() && is_image(p))
                .collect()
        })
        .unwrap_or_default();
    let meta = |p: &PathBuf| std::fs::metadata(p).ok();
    let lname = |p: &PathBuf| {
        p.file_name()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    match sort {
        SortMode::Name => v.sort_by_key(|p| lname(p)),
        SortMode::NaturalName => v.sort_by(|a, b| natural_cmp(&lname(a), &lname(b))),
        SortMode::Date => v.sort_by_key(|p| meta(p).and_then(|m| m.modified().ok())),
        SortMode::Size => v.sort_by_key(|p| meta(p).map(|m| m.len())),
        SortMode::Extension => {
            v.sort_by_key(|p| p.extension().map(|s| s.to_string_lossy().to_lowercase()))
        }
        SortMode::NoSort => {}
    }
    if desc {
        v.reverse();
    }
    v
}

pub(super) fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut ia, mut ib) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(c) = ia.peek().copied().filter(|c| c.is_ascii_digit()) {
                    na.push(c);
                    ia.next();
                }
                let mut nb = String::new();
                while let Some(c) = ib.peek().copied().filter(|c| c.is_ascii_digit()) {
                    nb.push(c);
                    ib.next();
                }
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                ia.next();
                ib.next();
            }
        }
    }
}

impl App {
    pub(super) fn scan_folder(&mut self, path: &Path) {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        self.files = list_images(&dir, self.s.sort, self.s.sort_desc);
    }

    pub(super) fn resort(&mut self) {
        let cur = self.doc.as_ref().and_then(|d| d.path.clone());
        if let Some(dir) = cur
            .as_ref()
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        {
            self.files = list_images(&dir, self.s.sort, self.s.sort_desc);
            if let Some(c) = cur {
                self.index = self.files.iter().position(|f| *f == c).unwrap_or(0);
            }
        }
    }

    pub(super) fn goto_index(&mut self, i: usize) {
        if self.files.is_empty() {
            return;
        }
        let i = i.min(self.files.len() - 1);
        let p = self.files[i].clone();
        // (the position moves only with the picture: a file that cannot be read leaves both where they were)
        if self.open_path(&p) {
            self.index = i;
        }
    }

    pub(super) fn step(&mut self, delta: i64) {
        let n = self.files.len() as i64;
        if n == 0 || self.ask_save(Pending::Step(delta)) {
            return;
        }
        // an unreadable neighbour is skipped (the reason of the last failure is shown if none can be read)
        let mut at = self.index;
        let mut last_err = None;
        let shown = self.doc.as_ref().and_then(|d| d.path.clone());
        let mut tried = false;
        for _ in 0..self.files.len() {
            at = wrap_index(at, delta, self.files.len());
            let p = self.files[at].clone();
            // (the shown picture is never "the next one": reloading it would give up its changes)
            if Some(&p) == shown.as_ref() {
                continue;
            }
            tried = true;
            match self.try_open(&p) {
                Ok(()) => return,
                Err(e) => last_err = Some(e),
            }
        }
        if !tried {
            self.last_msg = "There is no other picture in the list.".into();
        }
        if let Some(e) = last_err {
            self.show_message(e);
        }
    }
}

/// Next/previous file with wrap-around.
pub(crate) fn wrap_index(index: usize, delta: i64, n: usize) -> usize {
    let n = n as i64;
    (((index as i64 + delta) % n) + n) as usize % n as usize
}
