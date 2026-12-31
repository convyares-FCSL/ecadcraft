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
    /// From **Create** until the new project is shown and its file is there.
    pub whole_ms: f64,
    /// The frame of **Create**.
    pub create_ms: f64,
    /// The longest frame until then.
    pub longest_ms: f64,
}

/// Both ways of making one, each [`RUNS`] times.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ways {
    /// As the window does.
    pub beside: Vec<Made>,
    /// Waited for, as a run without a window does: what the window would stand still for.
    pub waited: Vec<Made>,
    /// The longest frame when the project itself is opened, which is read beside the window too: what it costs to show one of its size.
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
        while !(w.app.project_open() && file.exists()) {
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
        // The frames after it, in which the panels take it in.
        for _ in 0..5 {
            longest_ms = longest_ms.max(w.frame());
        }
        all.push(Made { whole_ms, create_ms, longest_ms });
        w.app.close_project();
        remove(&file);
    }
    Ok(all)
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
        for _ in 0..5 {
            longest_ms = longest_ms.max(w.frame());
        }
        all.push(longest_ms);
        w.app.close_project();
    }
    remove(&copy);
    Ok(all)
}
