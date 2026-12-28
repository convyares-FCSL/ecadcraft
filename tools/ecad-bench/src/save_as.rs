//! What Save As costs: the whole of it, and how long it keeps the window's thread.

use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use ecad_engine::ProjectHandle;
use serde_json::json;

use crate::measure::{median, remove};

/// The median times of Save As, in ms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SaveAs {
    /// From the choice of the name until the new file is the project's.
    pub whole_ms: f64,
    /// The longest the window's thread was kept meanwhile.
    pub window_ms: f64,
}

/// Measure on a copy of `path` in `scratch`, `runs` times, each with one change that the file does not have yet.
///
/// # Errors
/// The copy not opened, or a Save As that failed.
pub fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<SaveAs, String> {
    let (from, to) = (scratch.join("from.ecadproj"), scratch.join("to.ecadproj"));
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
    ecad_engine::install();
    let (mut whole, mut window) = (Vec::new(), Vec::new());
    for run in 0..runs {
        remove(&from);
        remove(&to);
        std::fs::copy(path, &from).map_err(|e| format!("copying {} to {}: {e}", path.display(), from.display()))?;
        let mut s = Session::empty();
        let settings = ecad_engine::cables::views::Settings::at(scratch.join("settings"));
        let (p, summary) = ProjectHandle::open_file_in(&mut s, &from.display().to_string(), run as u64 + 1, settings).map_err(|e| e.to_string())?;
        if run == 0 {
            println!("{summary}");
        }
        s.execute("wire", &json!({"points": [[0, 50], [30, 50]], "join": false})).map_err(|e| e.to_string())?;
        let t = Instant::now();
        p.start_save_as(&mut s, &to.display().to_string()).map_err(|e| e.to_string())?;
        let mut longest = ms(t);
        // The window's frames, until the project is in the new file.
        let ended = loop {
            std::thread::sleep(std::time::Duration::from_millis(5));
            let frame = Instant::now();
            p.autosave(&mut s, frame);
            longest = longest.max(ms(frame));
            if let Some(ended) = p.take_save_as(&mut s) {
                break ended;
            }
        };
        ended.map_err(|e| e.to_string())?;
        whole.push(ms(t));
        window.push(longest);
        drop(p);
    }
    Ok(SaveAs { whole_ms: median(&mut whole), window_ms: median(&mut window) })
}
