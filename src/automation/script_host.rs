//! `--script`, the window's side: what the script runner (`script.rs`) asks the program to do, and the `state` line.

use super::*;

impl App {
    /// Developer option `--script`: lets the script put its input into this frame.
    pub(crate) fn script_step(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let Some(mut runner) = self.script.take() else {
            return;
        };
        for effect in runner.step(ctx, raw) {
            match effect {
                script::Effect::Shot(_) => {} // (only without a window)
                script::Effect::Action(name) => match action_by_name(&name) {
                    Some(a) => self.do_action(ctx, a),
                    None => eprintln!("script: unknown action {name:?}"),
                },
                script::Effect::Open(p) => {
                    self.thumbs_mode = false;
                    self.open_path(&p);
                }
                script::Effect::State => println!("{}", self.state_line(ctx)),
                script::Effect::Quit => {
                    println!("{}", self.state_line(ctx));
                    std::process::exit(0);
                }
            }
        }
        self.script = Some(runner);
    }

    /// One line that says what the program shows (for `state` in a script).
    pub(crate) fn state_line(&self, ctx: &egui::Context) -> String {
        let dialog = match &self.dialog {
            Dialog::None => "none",
            Dialog::Message(_) => "message",
            Dialog::SaveChanges { .. } => "save-changes",
            Dialog::JpgSave { .. } => "jpeg-quality",
            Dialog::Img(_) => "image-dialog",
            _ => "other",
        };
        let doc = self
            .doc
            .as_ref()
            .map(|d| {
                format!(
                    "{}x{} page {}/{}",
                    d.img.width(),
                    d.img.height(),
                    d.page + 1,
                    d.pages
                )
            })
            .unwrap_or_else(|| "-".into());
        let name = self
            .doc
            .as_ref()
            .and_then(|d| d.shown_name())
            .unwrap_or_default();
        let message = match &self.dialog {
            Dialog::Message(m) => m.replace('\n', " / "),
            _ => String::new(),
        };
        format!(
            "STATE picture=\"{name}\" size={doc} changed={} dialog={dialog} message=\"{message}\" status=\"{}\" folder={}/{} fullscreen={} zoom={:.1} pan={:.1},{:.1} view={:.1}x{:.1} selection={} window={}x{} points, {} pixels per point",
            self.doc.as_ref().is_some_and(|d| d.modified),
            self.last_msg,
            self.index + 1,
            self.files.len(),
            self.fullscreen,
            self.zoom_shown,
            self.pan.x,
            self.pan.y,
            self.view_rect.width(),
            self.view_rect.height(),
            self.sel_rect_px()
                .map(|(x, y, w, h)| format!("{x},{y},{w},{h}"))
                .unwrap_or_else(|| "none".into()),
            ctx.content_rect().width(),
            ctx.content_rect().height(),
            ctx.pixels_per_point(),
        )
    }
}

/// The menu commands a script can run by name: `Name` or `Name number` (for the commands that take a number).
pub(crate) fn action_by_name(text: &str) -> Option<Action> {
    let mut words = text.split_whitespace();
    let name = words.next()?;
    let number: Option<u8> = words.next().and_then(|n| n.parse().ok());
    Some(match (name, number) {
        ("Effect", Some(n)) => Action::Effect(n),
        ("ShowChannel", Some(n)) => Action::ShowChannel(n),
        ("NegChannel", Some(n)) => Action::NegChannel(n),
        ("SwapColors", Some(n)) => Action::SwapColors(n),
        ("Open", _) => Action::Open,
        ("Thumbnails", _) => Action::Thumbnails,
        ("Batch", _) => Action::Batch,
        ("Associations", _) => Action::Associations,
        ("NewImage", _) => Action::NewImage,
        ("Panorama", _) => Action::Panorama,
        ("FineRotate", _) => Action::FineRotate,
        ("ShapeDlg", _) => Action::ShapeDlg,
        ("ShapeHexStar", _) => Action::ShapeHexStar,
        ("Frame", _) => Action::Frame,
        ("AlphaDlg", _) => Action::AlphaDlg,
        ("Histogram", _) => Action::Histogram,
        ("ReplaceColor", _) => Action::ReplaceColor,
        ("Tiles", _) => Action::Tiles,
        ("Paint", _) => Action::Paint,
        ("CustomSel", _) => Action::CustomSel,
        ("InsertText", _) => Action::InsertText,
        ("InsertOverlay", _) => Action::InsertOverlay,
        ("PasteCounter", _) => Action::PasteCounter,
        ("Search", _) => Action::Search,
        ("Compare", _) => Action::Compare,
        ("Save", _) => Action::Save,
        ("Rename", _) => Action::Rename,
        ("MoveFile", _) => Action::MoveFile,
        ("CopyFile", _) => Action::CopyFile,
        ("Delete", _) => Action::Delete,
        ("Info", _) => Action::Info,
        ("Resize", _) => Action::Resize,
        ("CanvasSize", _) => Action::CanvasSize,
        ("IncreaseDepth", _) => Action::IncreaseDepth,
        ("DecreaseDepth", _) => Action::DecreaseDepth,
        ("ColorCorr", _) => Action::ColorCorr,
        ("StainedGlass", _) => Action::StainedGlass,
        ("SkewShear", _) => Action::SkewShear,
        ("TiltShift", _) => Action::TiltShift,
        ("SpeechBubble", _) => Action::SpeechBubble,
        ("Blur", _) => Action::Blur,
        ("EffectsBrowser", _) => Action::EffectsBrowser,
        ("Properties", _) => Action::Properties,
        ("Next", _) => Action::Next,
        ("Prev", _) => Action::Prev,
        ("About", _) => Action::About,
        ("Help", _) => Action::Help,
        ("Shortcuts", _) => Action::Shortcuts,
        ("FullscreenOptions", _) => Action::FullscreenOptions,
        ("GotoPage", _) => Action::GotoPage,
        ("PageThumbs", _) => Action::PageThumbs,
        ("SelectAll", _) => Action::SelectAll,
        ("FlipH", _) => Action::FlipH,
        _ => return None,
    })
}
