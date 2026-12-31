//! What a wire drawn by hand costs the person drawing it: the longest frame of the window, from the command until
//! [`QUIET`] frames after it, which is how long the window stood still.
//!
//! # Semantics
//! - The window has no screen: a frame is worked out and cut into triangles; the graphics card is not in it.
//! - Its lists are built before anything is timed. Each wire lies in open space beside the sheet.
//! - [`Parts`]: what the wire's own frame went on, and the frame after it, in which Checks follows. Medians.

use std::path::Path;
use std::time::{Duration, Instant};

use ecad_app::shell::app::App;
use ecad_engine::cables::views::Settings;
use ecad_engine::project::Spent;

use crate::calls::{CALLS, Took, wire};
use crate::measure::{copied, median, ms, path_text, remove};

/// The longest a frame may take, in ms: one frame at 60 a second.
pub const FRAME_MS: f64 = 16.0;
/// Frames worked out after the command, in which the panels take in the change.
const QUIET: usize = 5;
/// How long the window's first builds may take before the measurement is given up.
const PATIENCE: Duration = Duration::from_secs(120);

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
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ByHand {
    /// The longest frame of a wire drawn by hand.
    pub frame: Took,
    pub parts: Parts,
}

/// A window without a screen.
pub(crate) struct Window {
    pub(crate) app: App,
    ctx: egui::Context,
}

impl Window {
    /// Works out one frame and returns how long it took, in ms.
    pub(crate) fn frame(&mut self) -> f64 {
        self.frame_with(|_| ())
    }

    /// As [`Window::frame`], with `input` done in it first, as a key or a click is.
    pub(crate) fn frame_with(&mut self, input: impl FnOnce(&mut App)) -> f64 {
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

/// The window with no project open.
pub(crate) fn empty(scratch: &Path) -> Result<Window, String> {
    ecad_engine::install();
    let mut app = App::new(None).map_err(|e| e.to_string())?;
    // As the program does: the lists are built beside the frames.
    app.builds_inline = false;
    app.agent.use_settings(Settings::at(scratch.join("settings")));
    if app.project_open() {
        app.close_project();
    }
    let ctx = egui::Context::default();
    ecad_app::shell::runtime::install_headless(&ctx);
    Ok(Window { app, ctx })
}

/// The window showing the project at `path`, its lists built.
fn window(path: &Path, scratch: &Path) -> Result<Window, String> {
    let mut w = empty(scratch)?;
    w.app.open_project(path_text(path)?).map_err(|e| e.to_string())?;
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

/// Draw [`CALLS`] wires in a window on a copy of the project at `path`.
///
/// # Errors
/// The copy cannot be opened, or a wire was refused.
pub fn measure(path: &Path, scratch: &Path) -> Result<ByHand, String> {
    let copy = copied(path, scratch, "window.ecadproj")?;
    let r = drawn(&copy, scratch);
    remove(&copy);
    r
}

fn drawn(path: &Path, scratch: &Path) -> Result<ByHand, String> {
    let mut w = window(path, scratch)?;
    let (mut frames, mut parts) = (Vec::new(), Vec::new());
    for run in 0..CALLS {
        let params = wire(run);
        let (mut refused, mut command_ms) = (None, 0.0);
        let before = w.spent()?;
        let first = w.frame_with(|app| {
            let t = Instant::now();
            refused = app.submit_command(&format!("wire {params}"));
            command_ms = ms(t);
        });
        if let Some(why) = refused {
            return Err(format!("the wire by hand: {why}"));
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
        frames.push(first.max(next));
    }
    Ok(ByHand { frame: Took::of(frames), parts: Parts::median(&parts) })
}
