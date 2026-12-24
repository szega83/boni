//! File and folder dialogs that do not freeze the window.
//!
//! The dialogs of the `rfd` crate stop the calling thread until they are closed. When that is the thread that runs
//! the window's event loop, the window stops answering the window manager's "are you alive" pings, and GNOME
//! (Ubuntu) puts up an "application is not responding" message while the dialog is open. So the dialog runs on a
//! thread of its own and the program keeps drawing; the answer is picked up with [`poll`] in a later frame.
//!
//! Only one dialog is open at a time. A caller starts it with an id of its own and polls for that id every frame.

use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// One file to open.
    File,
    /// Several files to open.
    Files,
    /// A file name to save to.
    Save,
    /// A folder.
    Folder,
}

/// What to ask: the kind of dialog, the file type filters (name, extensions), the folder to start in and the
/// suggested file name.
#[derive(Clone, Debug)]
pub struct Spec {
    pub kind: Kind,
    pub filters: Vec<(String, Vec<String>)>,
    pub dir: Option<PathBuf>,
    pub name: Option<String>,
}

impl Spec {
    pub fn new(kind: Kind) -> Self {
        Spec {
            kind,
            filters: vec![],
            dir: None,
            name: None,
        }
    }

    pub fn filter(mut self, name: &str, exts: &[&str]) -> Self {
        self.filters.push((
            name.to_string(),
            exts.iter().map(|e| e.to_string()).collect(),
        ));
        self
    }

    pub fn dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.dir = Some(dir.into());
        self
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

struct Slot {
    id: &'static str,
    /// `None` while the dialog is open, then the chosen paths (empty = cancelled).
    result: Option<Vec<PathBuf>>,
}

static SLOT: Mutex<Option<Slot>> = Mutex::new(None);

fn show(spec: &Spec) -> Vec<PathBuf> {
    let mut dlg = rfd::FileDialog::new();
    for (name, exts) in &spec.filters {
        let e: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
        dlg = dlg.add_filter(crate::i18n::tr(name), &e);
    }
    if let Some(d) = &spec.dir {
        dlg = dlg.set_directory(d);
    }
    if let Some(n) = &spec.name {
        dlg = dlg.set_file_name(n);
    }
    match spec.kind {
        Kind::File => dlg.pick_file().into_iter().collect(),
        Kind::Files => dlg.pick_files().unwrap_or_default(),
        Kind::Save => dlg.save_file().into_iter().collect(),
        Kind::Folder => dlg.pick_folder().into_iter().collect(),
    }
}

/// Is a dialog open right now?
pub fn busy() -> bool {
    matches!(&*SLOT.lock().unwrap(), Some(s) if s.result.is_none())
}

/// Opens a dialog for `id` (nothing happens while another one is open). `ctx` is woken up when it is closed.
pub fn start(ctx: &eframe::egui::Context, id: &'static str, spec: Spec) -> bool {
    {
        let mut slot = SLOT.lock().unwrap();
        if matches!(&*slot, Some(s) if s.result.is_none()) {
            return false;
        }
        // an answer nobody picked up (its window was closed) is dropped
        *slot = Some(Slot { id, result: None });
    }
    let ctx = ctx.clone();
    let run = move || {
        let paths = show(&spec);
        if let Some(s) = SLOT.lock().unwrap().as_mut() {
            if s.id == id {
                s.result = Some(paths);
            }
        }
        ctx.request_repaint();
    };
    // macOS wants its dialogs on the main thread
    #[cfg(target_os = "macos")]
    run();
    #[cfg(not(target_os = "macos"))]
    {
        if std::thread::Builder::new()
            .name("file-dialog".into())
            .spawn(run.clone())
            .is_err()
        {
            run();
        }
    }
    true
}

/// The answer to the dialog `id`, once it was closed: the chosen paths (empty = cancelled). Taken only once.
pub fn poll(id: &'static str) -> Option<Vec<PathBuf>> {
    let mut slot = SLOT.lock().unwrap();
    match slot.as_ref() {
        Some(s) if s.id == id && s.result.is_some() => slot.take().and_then(|s| s.result),
        _ => None,
    }
}

/// Like [`poll`] for dialogs that ask for one path.
pub fn poll_one(id: &'static str) -> Option<Option<PathBuf>> {
    poll(id).map(|v| v.into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialog_that_is_open_blocks_a_second_one_and_its_answer_is_taken_once() {
        // simulate a dialog in flight without opening a real one
        *SLOT.lock().unwrap() = Some(Slot {
            id: "a",
            result: None,
        });
        assert!(busy());
        assert_eq!(poll("a"), None);
        start(
            &eframe::egui::Context::default(),
            "b",
            Spec::new(Kind::File),
        );
        assert!(
            matches!(&*SLOT.lock().unwrap(), Some(s) if s.id == "a"),
            "the open dialog stays"
        );
        SLOT.lock().unwrap().as_mut().unwrap().result = Some(vec![PathBuf::from("/x/y.png")]);
        assert!(!busy());
        assert_eq!(poll("b"), None, "another id gets nothing");
        assert_eq!(poll_one("a"), Some(Some(PathBuf::from("/x/y.png"))));
        assert_eq!(poll("a"), None, "taken only once");
        *SLOT.lock().unwrap() = Some(Slot {
            id: "c",
            result: Some(vec![]),
        });
        assert_eq!(poll_one("c"), Some(None), "cancelled");
    }
}
