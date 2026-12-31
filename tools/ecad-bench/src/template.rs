//! What Use as template costs: the whole of it, from **Create** until the new project is shown and in its file, and how long
//! it keeps the window's thread.

use std::path::Path;
use std::time::{Duration, Instant};

use ecad_app::shell::home::StartFrom;

use crate::measure::{ms, path_text, remove};

/// How long one project may take before the measurement is given up.
const PATIENCE: Duration = Duration::from_secs(120);
/// How often it is measured.
const RUNS: usize = 3;

/// One project made from another, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Made {
    /// From **Create** until the new project is shown and its file is whole.
    pub whole_ms: f64,
    /// The frame of **Create**.
    pub create_ms: f64,
    /// The longest frame until its lists are there too.
    pub longest_ms: f64,
}

/// Both ways of making one, each [`RUNS`] times.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ways {
    /// As the window does.
    pub beside: Vec<Made>,
    /// Waited for, as a run without a window does: what the window would stand still for.
    pub waited: Vec<Made>,
    /// The longest frame when the project itself is opened, which is read beside the window too, until its lists are there: what it costs to show one of its size.
    pub opened_ms: Vec<f64>,
}

/// Make a project from the one at `path`, each time in a window with none open. That one is only read.
///
/// # Errors
/// The project could not be made.
pub fn measure(path: &Path, scratch: &Path) -> Result<Ways, String> {
    Ok(Ways { beside: made(path, scratch, false)?, waited: made(path, scratch, true)?, opened_ms: opened(path, scratch)? })
}

fn made(path: &Path, scratch: &Path, waits: bool) -> Result<Vec<Made>, String> {
    let mut all = Vec::new();
    for run in 0..RUNS {
        let mut w = crate::window::empty(scratch)?;
        w.app.ask_new_project();
        let draft = w.app.shell.home.new.as_mut().ok_or("New project did not open")?;
        draft.name = format!("From a template {run}");
        draft.folder = path_text(scratch)?.to_string();
        draft.start = StartFrom::Template(path_text(path)?.to_string());
        w.frame();
        let file = scratch.join(format!("From a template {run}.ecadproj"));
        let start = Instant::now();
        let create_ms = w.frame_with(|app| {
            app.builds_inline = waits;
            app.create_new_project();
            app.builds_inline = false;
        });
        let mut longest_ms = create_ms;
        while !(w.app.project_open() && file.exists()) || copying(&mut w) {
            if let Some(why) = w.app.notice() {
                return Err(why.to_string());
            }
            if start.elapsed() > PATIENCE {
                return Err("the project was not made in time".into());
            }
            std::thread::sleep(Duration::from_millis(5));
            longest_ms = longest_ms.max(w.frame());
        }
        let whole_ms = ms(start);
        longest_ms = longest_ms.max(settled(&mut w)?);
        all.push(Made { whole_ms, create_ms, longest_ms });
        w.app.close_project();
        remove(&file);
    }
    Ok(all)
}

/// The longest frame until the lists of the project just shown are there.
fn settled(w: &mut crate::window::Window) -> Result<f64, String> {
    let (start, mut longest_ms, mut quiet) = (Instant::now(), 0.0_f64, 0);
    while quiet < 5 {
        longest_ms = longest_ms.max(w.frame());
        quiet = if w.app.panel.checks.building { 0 } else { quiet + 1 };
        if start.elapsed() > PATIENCE {
            return Err("the lists were not made in time".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(longest_ms)
}

/// Whether the new project's file is still being made.
fn copying(w: &mut crate::window::Window) -> bool {
    let p = w.app.project().cloned();
    p.is_some_and(|p| p.still_copying(&mut w.app.cad.session, Duration::ZERO))
}

fn opened(path: &Path, scratch: &Path) -> Result<Vec<f64>, String> {
    let copy = scratch.join("Opened.ecadproj");
    std::fs::copy(path, &copy).map_err(|e| e.to_string())?;
    let mut all = Vec::new();
    for _ in 0..RUNS {
        let mut w = crate::window::empty(scratch)?;
        let start = Instant::now();
        let mut longest_ms = w.frame_with(|app| app.open_project_in_background(path_text(&copy).unwrap_or_default()));
        while !w.app.project_open() {
            if let Some(why) = w.app.notice() {
                return Err(why.to_string());
            }
            if start.elapsed() > PATIENCE {
                return Err("the project was not opened in time".into());
            }
            std::thread::sleep(Duration::from_millis(5));
            longest_ms = longest_ms.max(w.frame());
        }
        longest_ms = longest_ms.max(settled(&mut w)?);
        all.push(longest_ms);
        w.app.close_project();
    }
    remove(&copy);
    Ok(all)
}
