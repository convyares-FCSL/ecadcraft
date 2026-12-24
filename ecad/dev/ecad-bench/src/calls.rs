//! What one command costs whoever gives it: an agent through the MCP server, headless and on the window, and a person
//! in the window. The other rows time the edit itself; this one times everything around it as well: the gate, the
//! checks the reply names, the file's write being started, and the frames the window draws after it.
//!
//! # Semantics
//! - Three commands: a `wire` in open space, `u` after it, and a `wire` refused for its input. Each is given `runs`
//!   times on a copy of the project; the times are medians.
//! - **edit**: the wire and its undo given to the drawing session itself, its page redrawn, before the Checks list or a
//!   report is built: what the edit costs on its own. A refused command has none.
//! - **first**: the first command of a headless session, which starts the Checks list in the background and waits for
//!   nothing.
//! - **agent**: from the request line to its answer, headless ([`EcadMcp::handle_line`]).
//! - **window**: the same line to a server connected to a window (`--connect`) that shows the project, until its answer.
//! - **frame**: the longest frame that window worked out from the request until [`QUIET`] frames after the answer: how
//!   long it stood still. **person**: the longest frame of a wire the person drew, the command and the [`QUIET`] frames
//!   after it, and what that wire's time went on ([`Parts`]). A frame is worked out and cut into triangles; the graphics card is not in it.
//! - What to compare with is an earlier run on the same machine (`--compare`); no frame of the window takes over
//!   [`FRAME_MS`].

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use ecad_app::shell::app::App;
use ecad_engine::cables::views::Settings;
use ecad_engine::project::Spent;
use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

use crate::measure::{median, path_text, remove};

/// The longest a frame may take, in ms: one frame at 60 a second.
pub const FRAME_MS: f64 = 16.0;
/// Frames worked out after an answer, in which the panels take in the change.
const QUIET: usize = 5;
/// How long an answer, or the window's first builds, may take before the measurement is given up.
const PATIENCE: Duration = Duration::from_secs(120);

/// One command's times, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Call {
    /// The edit alone; 0 for the refused command.
    pub edit_ms: f64,
    pub agent_ms: f64,
    pub window_ms: f64,
    pub frame_ms: f64,
}

/// What the time of a wire the person drew goes on, in ms: its own frame (the command's four parts, then the window drawn),
/// and the longest frame after it, in which Checks follows.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Parts {
    /// The transaction, with the numbering and the nets.
    pub edit_ms: f64,
    /// What each kept view noted and updated.
    pub views_ms: f64,
    pub journal_ms: f64,
    pub page_ms: f64,
    pub window_ms: f64,
    pub next_ms: f64,
    /// Checks, rating and power, within the frame after.
    pub checks_ms: f64,
}

impl Parts {
    fn median(all: &[Parts]) -> Parts {
        let of = |f: fn(&Parts) -> f64| median(&mut all.iter().map(f).collect::<Vec<_>>());
        Parts {
            edit_ms: of(|p| p.edit_ms),
            views_ms: of(|p| p.views_ms),
            journal_ms: of(|p| p.journal_ms),
            page_ms: of(|p| p.page_ms),
            window_ms: of(|p| p.window_ms),
            next_ms: of(|p| p.next_ms),
            checks_ms: of(|p| p.checks_ms),
        }
    }
}

/// What [`measure`] measured.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredCalls {
    pub first_ms: f64,
    pub wire: Call,
    pub undo: Call,
    pub refused: Call,
    pub person_frame_ms: f64,
    pub person: Parts,
}

/// The three commands, in the order they are given: the undo takes back the wire.
fn commands(run: usize) -> [(&'static str, Value, bool); 3] {
    // Right of the sheet, clear of the generated pattern.
    let x = 600.0 + run as f64 * 5.0;
    [("wire", json!({"points": [[x, 40.0], [x, 60.0]]}), true), ("u", json!({}), true), ("wire", json!({"points": []}), false)]
}

fn line(command: &str, params: &Value) -> String {
    json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": command, "params": params}}})
        .to_string()
}

/// Whether the answer is what the command should give.
fn checked(command: &str, answer: Option<&str>, works: bool) -> Result<(), String> {
    let v: Value = serde_json::from_str(answer.unwrap_or_default()).map_err(|e| format!("{command}: no answer ({e})"))?;
    let failed = v.get("error").is_some() || v.pointer("/result/isError") == Some(&Value::Bool(true));
    if failed == works { Err(format!("{command}: {v}")) } else { Ok(()) }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn options() -> Options {
    Options { write: true, agent: Some("bench".into()) }
}

/// What the headless server measured.
struct Headless {
    first: f64,
    /// Per command: the edit alone, and the agent's call.
    edit: [f64; 3],
    agent: [f64; 3],
}

/// The headless server's times: the edits alone, the first command's, then the medians of the three.
fn headless(path: &Path, runs: usize) -> Result<Headless, String> {
    let (mut server, _) = EcadMcp::open(path_text(path)?, options())?;
    let mut edits: [Vec<f64>; 3] = Default::default();
    for run in 0..runs.max(1) {
        for ((command, params, works), times) in commands(run).into_iter().zip(&mut edits) {
            if works {
                let took = server.with_session(|s, _| {
                    let t = Instant::now();
                    s.execute(command, &params).map(|_| ms(t)).map_err(|e| format!("{command} {params}: {e}"))
                });
                times.push(took??);
            }
        }
    }
    let t = Instant::now();
    let answer = server.handle_line(&line("wire", &json!({"points": []})));
    let first = ms(t);
    checked("wire", answer.as_deref(), false)?;
    let mut times: [Vec<f64>; 3] = Default::default();
    for run in 0..runs.max(1) {
        for ((command, params, works), times) in commands(run).into_iter().zip(&mut times) {
            let t = Instant::now();
            let answer = server.handle_line(&line(command, &params));
            times.push(ms(t));
            checked(command, answer.as_deref(), works)?;
        }
    }
    Ok(Headless { first, edit: edits.map(|mut v| median(&mut v)), agent: times.map(|mut v| median(&mut v)) })
}

/// A window without a screen, showing the project.
struct Window {
    app: App,
    ctx: egui::Context,
}

impl Call {
    /// What the agent's call adds to the edit, in ms.
    pub fn added_ms(&self) -> f64 {
        self.agent_ms - self.edit_ms
    }
}

impl Window {
    /// Works out one frame and returns how long it took, in ms.
    fn frame(&mut self) -> f64 {
        self.frame_with(|_| ())
    }

    /// As [`Window::frame`], with `input` done in it first, as a key or a click is.
    fn frame_with(&mut self, input: impl FnOnce(&mut App)) -> f64 {
        let t = Instant::now();
        input(&mut self.app);
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1200.0))), ..Default::default() };
        let app = &mut self.app;
        let out = self.ctx.run_ui(raw, |ui| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        });
        std::hint::black_box(self.ctx.tessellate(out.shapes, out.pixels_per_point));
        ms(t)
    }

    /// What the project's changes took so far, by part.
    fn spent(&mut self) -> Result<Spent, String> {
        let p = self.app.project().ok_or("no project is open")?.clone();
        p.read(&mut self.app.cad.session, |p, _| p.counts.spent).map_err(|e| e.to_string())
    }

    /// The longest of the next [`QUIET`] frames.
    fn quiet(&mut self) -> f64 {
        (0..QUIET).map(|_| self.frame()).fold(0.0, f64::max)
    }
}

/// The window showing the project at `path`, its lists built, with agent access on at `port`.
fn window(path: &Path, port: u16, scratch: &Path) -> Result<Window, String> {
    ecad_engine::install();
    let mut app = App::new(None).map_err(|e| e.to_string())?;
    // As the program does: the lists are built beside the frames.
    app.builds_inline = false;
    app.agent.use_settings(Settings::at(scratch.join("settings")));
    app.agent.control_flag(port);
    if app.project_open() {
        app.close_project();
    }
    app.open_project(path_text(path)?).map_err(|e| e.to_string())?;
    let ctx = egui::Context::default();
    ecad_app::shell::runtime::install_headless(&ctx);
    let mut w = Window { app, ctx };
    let start = Instant::now();
    loop {
        w.frame();
        if !w.app.panel.checks.building {
            break;
        }
        if start.elapsed() > PATIENCE {
            return Err("the window did not finish building its lists".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    w.quiet();
    Ok(w)
}

/// A server connected to the window on `port`, on a thread of its own: a line in, its answer out.
fn connected(port: u16) -> (Sender<String>, Receiver<Result<Option<String>, String>>) {
    let (ask, asked) = channel::<String>();
    let (answer, answered) = channel();
    std::thread::spawn(move || {
        let mut server = match EcadMcp::connect(port, false, ecad_mcp::opener(None, false, true), options()) {
            Ok(s) => s,
            Err(e) => {
                let _ = answer.send(Err(e));
                return;
            }
        };
        for line in asked {
            if answer.send(Ok(server.handle_line(&line))).is_err() {
                return;
            }
        }
    });
    (ask, answered)
}

/// The times on a window: per command the answer's and the longest frame's, then the person's wire and its parts.
fn windowed(path: &Path, runs: usize, scratch: &Path) -> Result<([(f64, f64); 3], f64, Parts), String> {
    let port = std::net::TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).map_err(|e| e.to_string())?.port();
    let mut w = window(path, port, scratch)?;
    let (ask, answered) = connected(port);
    let give = |w: &mut Window, command: &str, params: &Value, works: bool| -> Result<(f64, f64), String> {
        let t = Instant::now();
        ask.send(line(command, params)).map_err(|e| e.to_string())?;
        let mut longest = 0.0_f64;
        let answer = loop {
            longest = longest.max(w.frame());
            match answered.recv_timeout(Duration::from_millis(1)) {
                Ok(a) => break a?,
                Err(_) if t.elapsed() > PATIENCE => return Err(format!("{command}: the window did not answer")),
                Err(_) => {}
            }
        };
        let took = ms(t);
        checked(command, answer.as_deref(), works)?;
        Ok((took, longest.max(w.quiet())))
    };
    // The first request says hello as well.
    give(&mut w, "wire", &json!({"points": []}), false)?;
    let mut times: [(Vec<f64>, Vec<f64>); 3] = Default::default();
    for run in 0..runs.max(1) {
        for ((command, params, works), (window, frame)) in commands(run).into_iter().zip(&mut times) {
            let (took, longest) = give(&mut w, command, &params, works)?;
            window.push(took);
            frame.push(longest);
        }
    }
    let (mut person, mut parts) = (Vec::new(), Vec::new());
    for run in 0..runs.max(1) {
        let [(command, params, _), ..] = commands(runs + run);
        let (mut refused, mut command_ms) = (None, 0.0);
        let before = w.spent()?;
        let first = w.frame_with(|app| {
            let t = Instant::now();
            refused = app.submit_command(&format!("{command} {params}"));
            command_ms = ms(t);
        });
        if let Some(why) = refused {
            return Err(format!("the person's {command}: {why}"));
        }
        let next = w.quiet();
        let after = w.spent()?;
        let part = |f: fn(&Spent) -> Duration| (f(&after) - f(&before)).as_secs_f64() * 1000.0;
        let (views_ms, journal_ms, page_ms) = (part(|s| s.views), part(|s| s.journal), part(|s| s.page));
        parts.push(Parts {
            edit_ms: command_ms - views_ms - journal_ms - page_ms,
            views_ms,
            journal_ms,
            page_ms,
            window_ms: first - command_ms,
            next_ms: next,
            checks_ms: part(|s| s.checks),
        });
        person.push(first.max(next));
    }
    Ok((times.map(|(mut window, mut frame)| (median(&mut window), median(&mut frame))), median(&mut person), Parts::median(&parts)))
}

/// Measure on copies of the project at `path`.
///
/// # Errors
/// The copy cannot be opened, or a command did not answer as it should.
pub fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredCalls, String> {
    // A file for each: the window would take what the headless session left beside its file for unsaved work.
    let copy = |name: &str| -> Result<PathBuf, String> {
        let to = scratch.join(name);
        remove(&to);
        std::fs::copy(path, &to).map_err(|e| format!("copying {} to {}: {e}", path.display(), to.display()))?;
        Ok(to)
    };
    let (alone, shown) = (copy("calls-headless.ecad")?, copy("calls-window.ecad")?);
    let headless = headless(&alone, runs);
    let windowed = windowed(&shown, runs, scratch);
    remove(&alone);
    remove(&shown);
    let (Headless { first, edit, agent }, (window, person_frame_ms, person)) = (headless?, windowed?);
    let call = |i: usize| Call { edit_ms: edit[i], agent_ms: agent[i], window_ms: window[i].0, frame_ms: window[i].1 };
    Ok(MeasuredCalls { first_ms: first, wire: call(0), undo: call(1), refused: call(2), person_frame_ms, person })
}
