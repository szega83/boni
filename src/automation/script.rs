//! Developer option `--script <file>`: drives the real window without the system's input devices (there is no
//! xdotool / ydotool on most systems, and Wayland refuses synthetic input). The commands become egui input events
//! (keys, pointer, text, wheel), so menus, dialogs and shortcuts run through exactly the code a person uses.
//! The program starts with default settings and keeps its settings away from the real configuration.
//!
//! One command per line, `#` starts a comment, positions are from the top left of the window (`state` tells the scale):
//! ```text
//! units px               # positions below are pixels of a `shot` picture (default: pt, points = pixels / scale)
//! size 700 250            # the window size (points)
//! wait 20                 # frames
//! sleep 300               # milliseconds (let animations finish before a shot)
//! idle 300                # milliseconds of real time also without a window (background work, e.g. thumbnails)
//! key ctrl+o              # also: key Escape, key shift+ctrl+s, key F11, key A
//! text hello              # typed text
//! move 120 80
//! click 120 80            # rclick / dblclick too
//! drag 100 100 300 200    # press, move, release
//! scroll 0 -120           # mouse wheel
//! open /path/to/picture   # same as File > Open with that file
//! action Resize           # a menu command by name (the list is in `script_host.rs`), e.g. `action Effect 20`
//! shot /tmp/after.png     # picture of the window
//! state                   # prints one line: picture, changed mark, dialog, message, folder position
//! quit
//! ```

use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Wait(u32),
    /// `action Name [number]`: runs a menu command by its name (for example `action Resize`, `action Effect 20`).
    Action(String),
    /// `size w h`: the size of the window (points).
    Size(f32, f32),
    /// `idle ms`: gives background work (thumbnails are decoded by another thread) real time, also without a window.
    Idle(u64),
    /// `sleep ms`: real time (animations of the window run on it, frames alone do not wait for them).
    Sleep(u64),
    /// `units px` / `units pt`: whether positions are read as pixels of a picture of the window or as points.
    Pixels(bool),
    Key(egui::Modifiers, egui::Key),
    Text(String),
    Move(f32, f32),
    Button(egui::PointerButton, bool),
    Scroll(f32, f32),
    Open(PathBuf),
    Shot(PathBuf),
    State,
    Quit,
}

/// What the program has to do for the script besides input events.
#[derive(Debug, PartialEq)]
pub enum Effect {
    /// (only without a window, see `Runner::headless`): the picture named `shot` is wanted now.
    Shot(PathBuf),
    Open(PathBuf),
    Action(String),
    State,
    Quit,
}

pub struct Runner {
    cmds: Vec<Cmd>,
    pc: usize,
    wait: u32,
    pos: egui::Pos2,
    pixels: bool,
    shot: Option<Arc<AtomicBool>>,
    frames: u32,
    sleep_until: Option<std::time::Instant>,
    /// No window: `shot` does not take a picture but reports the name (the tests hash what was drawn), and `sleep` is skipped.
    pub headless: bool,
    /// The window size asked for by `size` (without a window the test harness uses it as the screen).
    pub screen: Option<egui::Vec2>,
}

fn key_from(name: &str) -> Option<egui::Key> {
    let fixed = match name.to_ascii_lowercase().as_str() {
        "esc" => "Escape",
        "return" => "Enter",
        "del" => "Delete",
        "space" => "Space",
        "plus" => "Plus",
        "minus" => "Minus",
        "equals" => "Equals",
        "pgup" => "PageUp",
        "pgdn" => "PageDown",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        _ => name,
    };
    egui::Key::from_name(fixed).or_else(|| egui::Key::from_name(&name.to_ascii_uppercase()))
}

fn parse_key(spec: &str) -> Result<Cmd, String> {
    let mut m = egui::Modifiers::NONE;
    let mut parts: Vec<&str> = spec.split('+').collect();
    let name = parts
        .pop()
        .filter(|n| !n.is_empty())
        .ok_or("key: no key name")?;
    for p in parts {
        m = m | match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => egui::Modifiers::CTRL,
            "shift" => egui::Modifiers::SHIFT,
            "alt" => egui::Modifiers::ALT,
            other => return Err(format!("key: unknown modifier {other:?}")),
        };
    }
    key_from(name)
        .map(|k| Cmd::Key(m, k))
        .ok_or_else(|| format!("key: unknown key {name:?}"))
}

fn two_numbers(args: &str, what: &str) -> Result<(f32, f32), String> {
    let v: Vec<f32> = args
        .split_whitespace()
        .filter_map(|x| x.parse().ok())
        .collect();
    match v[..] {
        [a, b] => Ok((a, b)),
        _ => Err(format!("{what}: two numbers expected")),
    }
}

pub fn parse(text: &str) -> Result<Vec<Cmd>, String> {
    let mut out = vec![];
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (word, args) = line
            .split_once(char::is_whitespace)
            .map(|(a, b)| (a, b.trim()))
            .unwrap_or((line, ""));
        let at = |e: String| format!("line {}: {e}", n + 1);
        match word.to_ascii_lowercase().as_str() {
            "units" => out.push(Cmd::Pixels(match args {
                "px" => true,
                "pt" => false,
                _ => return Err(at("units: px or pt expected".into())),
            })),
            "idle" => out.push(Cmd::Idle(
                args.parse()
                    .map_err(|_| at("idle: milliseconds expected".into()))?,
            )),
            "sleep" => out.push(Cmd::Sleep(
                args.parse()
                    .map_err(|_| at("sleep: milliseconds expected".into()))?,
            )),
            "action" if !args.is_empty() => out.push(Cmd::Action(args.to_string())),
            "size" => {
                let (w, h) = two_numbers(args, "size").map_err(at)?;
                out.push(Cmd::Size(w, h));
            }
            "wait" => out
                .push(Cmd::Wait(args.parse().map_err(|_| {
                    at("wait: a number of frames expected".into())
                })?)),
            "key" => out.push(parse_key(args).map_err(at)?),
            "text" => out.push(Cmd::Text(args.to_string())),
            "move" => {
                let (x, y) = two_numbers(args, "move").map_err(at)?;
                out.push(Cmd::Move(x, y));
            }
            "click" | "rclick" | "dblclick" => append_click(&mut out, word, args).map_err(at)?,
            "drag" => append_drag(&mut out, args).map_err(at)?,
            "scroll" => {
                let (x, y) = two_numbers(args, "scroll").map_err(at)?;
                out.push(Cmd::Scroll(x, y));
            }
            "open" => out.push(Cmd::Open(PathBuf::from(args))),
            "shot" => out.push(Cmd::Shot(PathBuf::from(args))),
            "state" => out.push(Cmd::State),
            "quit" => out.push(Cmd::Quit),
            other => return Err(at(format!("unknown command {other:?}"))),
        }
    }
    Ok(out)
}

fn append_click(out: &mut Vec<Cmd>, word: &str, args: &str) -> Result<(), String> {
    use egui::PointerButton::{Primary, Secondary};

    let (x, y) = two_numbers(args, word)?;
    let (button, count) = match word {
        "rclick" => (Secondary, 1),
        "dblclick" => (Primary, 2),
        _ => (Primary, 1),
    };
    for _ in 0..count {
        out.extend([
            Cmd::Move(x, y),
            Cmd::Wait(1),
            Cmd::Button(button, true),
            Cmd::Wait(1),
            Cmd::Button(button, false),
            Cmd::Wait(2),
        ]);
    }
    Ok(())
}

fn append_drag(out: &mut Vec<Cmd>, args: &str) -> Result<(), String> {
    use egui::PointerButton::Primary;

    let coords: Vec<f32> = args
        .split_whitespace()
        .filter_map(|x| x.parse().ok())
        .collect();
    let [x1, y1, x2, y2] = coords[..] else {
        return Err("drag: four numbers expected".into());
    };
    out.extend([
        Cmd::Move(x1, y1),
        Cmd::Wait(1),
        Cmd::Button(Primary, true),
        Cmd::Wait(1),
    ]);
    for k in 1..=4 {
        let t = k as f32 / 4.0;
        out.extend([
            Cmd::Move(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t),
            Cmd::Wait(1),
        ]);
    }
    out.extend([Cmd::Button(Primary, false), Cmd::Wait(2)]);
    Ok(())
}

impl Runner {
    pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_text(&text)
    }

    pub fn from_text(text: &str) -> Result<Self, String> {
        Ok(Runner {
            cmds: parse(text)?,
            pc: 0,
            wait: 10,
            pos: egui::Pos2::ZERO,
            pixels: false,
            shot: None,
            frames: 0,
            sleep_until: None,
            headless: false,
            screen: None,
        })
    }

    /// Called at the start of every frame: puts the input of the next command(s) into `raw` and returns what the
    /// program has to do besides.
    pub fn step(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) -> Vec<Effect> {
        let mut effects = vec![];
        ctx.request_repaint(); // the script goes on without any input
        self.frames += 1;
        if self.frames > 20_000 {
            eprintln!("script: too long, stopped");
            std::process::exit(4);
        }
        if self.wait > 0 {
            self.wait -= 1;
            return effects;
        }
        while let Some(cmd) = self.cmds.get(self.pc).cloned() {
            if self.run(cmd, ctx, raw, &mut effects) == Flow::EndOfFrame {
                return effects;
            }
        }
        effects.push(Effect::Quit); // end of the script
        effects
    }

    /// Does one command. `Flow::Continue`: the next command may follow in the same frame.
    fn run(
        &mut self,
        cmd: Cmd,
        ctx: &egui::Context,
        raw: &mut egui::RawInput,
        effects: &mut Vec<Effect>,
    ) -> Flow {
        match cmd {
            Cmd::Wait(n) => self.done_then_wait(n),
            Cmd::Size(w, h) => {
                self.screen = Some(egui::vec2(w, h));
                if !self.headless {
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(w, h)));
                }
                self.done_then_wait(5)
            }
            Cmd::Key(modifiers, key) => {
                for pressed in [true, false] {
                    raw.events.push(egui::Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers,
                    });
                }
                self.done_then_wait(2)
            }
            Cmd::Text(t) => {
                raw.events.push(egui::Event::Text(t));
                self.done_then_wait(2)
            }
            Cmd::Move(x, y) => {
                let k = if self.pixels {
                    1.0 / ctx.pixels_per_point()
                } else {
                    1.0
                };
                self.pos = egui::pos2(x * k, y * k);
                raw.events.push(egui::Event::PointerMoved(self.pos));
                self.done_then_wait(1)
            }
            Cmd::Button(button, pressed) => {
                raw.events.push(egui::Event::PointerButton {
                    pos: self.pos,
                    button,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
                self.done_then_wait(0)
            }
            Cmd::Scroll(dx, dy) => {
                raw.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(dx, dy),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                });
                self.done_then_wait(2)
            }
            Cmd::Action(name) => {
                effects.push(Effect::Action(name));
                self.done_then_wait(8)
            }
            Cmd::Open(p) => {
                effects.push(Effect::Open(p));
                self.done_then_wait(5)
            }
            Cmd::State => {
                effects.push(Effect::State);
                self.done()
            }
            Cmd::Pixels(px) => {
                self.pixels = px;
                self.done()
            }
            Cmd::Quit => {
                effects.push(Effect::Quit);
                Flow::EndOfFrame
            }
            // without a window: no waiting for animations; background work gets its real time
            Cmd::Sleep(_) if self.headless => self.done(),
            Cmd::Idle(ms) if self.headless => {
                std::thread::sleep(std::time::Duration::from_millis(ms));
                self.done()
            }
            Cmd::Idle(ms) => self.sleep(ms),
            Cmd::Sleep(ms) => self.sleep(ms),
            Cmd::Shot(path) if self.headless => {
                effects.push(Effect::Shot(path));
                self.done_then_wait(0) // (the picture is of the frame that is drawn after this input)
            }
            Cmd::Shot(path) => self.take_picture(ctx, path),
        }
    }

    /// The command is done; the frame ends and `frames` more frames pass before the next one.
    fn done_then_wait(&mut self, frames: u32) -> Flow {
        self.pc += 1;
        self.wait = frames;
        Flow::EndOfFrame
    }

    /// The command is done; the next one follows in the same frame.
    fn done(&mut self) -> Flow {
        self.pc += 1;
        Flow::Continue
    }

    /// Real time passes (frames go on, so that animations run).
    fn sleep(&mut self, ms: u64) -> Flow {
        let until = *self.sleep_until.get_or_insert_with(|| {
            std::time::Instant::now() + std::time::Duration::from_millis(ms)
        });
        if std::time::Instant::now() < until {
            return Flow::EndOfFrame;
        }
        self.sleep_until = None;
        self.done()
    }

    /// Asks for a picture of the window and waits until it is written.
    fn take_picture(&mut self, ctx: &egui::Context, path: PathBuf) -> Flow {
        match &self.shot {
            None => {
                let done = Arc::new(AtomicBool::new(false));
                let flag = done.clone();
                ctx.request_screenshot(move |img| {
                    let (w, h) = (img.resolution()[0] as u32, img.resolution()[1] as u32);
                    if let Some(rgba) = image::RgbaImage::from_raw(w, h, img.as_raw().to_vec()) {
                        if let Some(parent) = path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        if rgba.save(&path).is_err() {
                            eprintln!("script: cannot write {}", path.display());
                        }
                    }
                    flag.store(true, Ordering::SeqCst);
                });
                self.shot = Some(done);
                Flow::EndOfFrame
            }
            Some(done) if done.load(Ordering::SeqCst) => {
                self.shot = None;
                self.done()
            }
            Some(_) => Flow::EndOfFrame,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Flow {
    Continue,
    EndOfFrame,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_read_and_mistakes_name_their_line() {
        let cmds = parse("# open the dialog\nkey ctrl+o\nwait 5\nclick 10 20\ntext hi there\nshot /tmp/a.png\nstate\nquit\n").unwrap();
        assert_eq!(cmds[0], Cmd::Key(egui::Modifiers::CTRL, egui::Key::O));
        assert_eq!(cmds[1], Cmd::Wait(5));
        assert!(
            cmds.contains(&Cmd::Button(egui::PointerButton::Primary, true))
                && cmds.contains(&Cmd::Button(egui::PointerButton::Primary, false))
        );
        assert!(cmds.contains(&Cmd::Text("hi there".into())));
        assert_eq!(cmds.last(), Some(&Cmd::Quit));
        assert_eq!(
            parse("key Escape").unwrap(),
            vec![Cmd::Key(egui::Modifiers::NONE, egui::Key::Escape)]
        );
        assert_eq!(parse("key esc\nkey shift+ctrl+s").unwrap().len(), 2);
        assert_eq!(
            parse("dblclick 1 2")
                .unwrap()
                .iter()
                .filter(|c| matches!(c, Cmd::Button(_, true)))
                .count(),
            2
        );
        for (bad, line) in [
            ("wait x", 1),
            ("ok\nkey", 1),
            ("quit\nkey hyper+a", 2),
            ("click 1", 1),
            ("jump", 1),
        ] {
            let e = parse(bad).unwrap_err();
            assert!(
                e.contains(&format!("line {line}")) || bad == "ok\nkey",
                "{bad:?}: {e}"
            );
        }
    }
}
