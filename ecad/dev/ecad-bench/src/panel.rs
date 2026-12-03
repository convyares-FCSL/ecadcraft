//! Panel layout timings, through the app's project on a copy of a version 2 file. The copy gains a location
//! `+PB` holding 21 devices with a size and rail mounting, its enclosure and panel layout page, one 700 mm rail with
//! 20 of the devices placed on it, and a trunking run under the rail. The panel layout page is open.
//!
//! # Semantics
//! - **place**: the 21st device's footprint placed on the rail (`placefootprint`), committed, the page redrawn.
//! - **railmove**: the rail moved 10 mm with its 20 devices (`panelmove {item, by}`), one transaction.
//! - **xsection**: a wire of a placed device gets another size (`setprop size`) with the panel layout page open
//!   (its fill changes).
//!
//! Each edit is undone after it is measured.

use std::path::Path;
use std::time::Instant;

use cadcraft_engine::Session;
use ecad_engine::ProjectHandle;
use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::measure::{median, path_text, remove};

const OPEN_SEED: u64 = 0x0063_0000;
/// The location the bench adds, and how many devices it places on the rail.
const LOCATION: &str = "+PB";
const ON_RAIL: usize = 20;
/// A device's width on the rail, mm.
const WIDTH: f64 = 18.0;

/// What the panel layout timings measured, in milliseconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredPanel {
    pub place_ms: f64,
    pub railmove_ms: f64,
    pub xsection_ms: f64,
}

fn run(s: &mut Session, cmd: &str, params: Value) -> Result<Value, String> {
    s.execute(cmd, &params).map_err(|e| format!("{cmd}: {e}"))
}

fn timed(s: &mut Session, cmd: &str, params: Value) -> Result<f64, String> {
    let t = Instant::now();
    run(s, cmd, params)?;
    Ok(t.elapsed().as_secs_f64() * 1e3)
}

fn text(v: &Value, key: &str) -> Result<String, String> {
    v[key].as_str().map(str::to_string).ok_or_else(|| format!("no {key} in {v}"))
}

/// Measure the panel layout rows on a copy of `path`.
///
/// # Errors
/// A copy cannot be made or opened, the project has fewer than 21 devices, or a command fails.
pub fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredPanel, String> {
    let _ = ecad_engine::install();
    let copy = scratch.join("panel.ecad");
    remove(&copy);
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let mut s = Session::empty();
    let (project, _) =
        ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none()).map_err(|e| e.to_string())?;
    if let Some(p) = project.read(&mut s, |p, _| p.ledger.document().page_order().first().copied()).map_err(|e| e.to_string())? {
        project.open_page(&mut s, p).map_err(|e| e.to_string())?;
    }
    // 21 devices with a wire each, in ID order, not terminal strips.
    let (devices, wire): (Vec<DeviceId>, Option<String>) = project
        .read(&mut s, |p, _| {
            let doc = p.ledger.document();
            let devices: Vec<DeviceId> = doc
                .devices()
                .iter()
                .filter(|(_, d)| !matches!(d.device_type, ecad_model::DeviceType::TerminalStrip(_)))
                .map(|(id, _)| *id)
                .take(ON_RAIL + 1)
                .collect();
            let wire = devices.iter().find_map(|d| {
                let points: Vec<_> = doc.connection_points_of(*d).map(|(t, _)| t).collect();
                doc.wires().iter().find(|(_, w)| w.ends.iter().any(|e| points.contains(e))).map(|(id, _)| id.hex())
            });
            (devices, wire)
        })
        .map_err(|e| e.to_string())?;
    if devices.len() < ON_RAIL + 1 {
        return Err(format!("the project has {} devices; the panel rows need {}", devices.len(), ON_RAIL + 1));
    }
    for d in &devices {
        run(&mut s, "setprop", json!({"device": d.hex(), "key": "location", "value": LOCATION}))?;
        run(&mut s, "setprop", json!({"device": d.hex(), "key": "size", "value": format!("{WIDTH}x90x60")}))?;
        run(&mut s, "setprop", json!({"device": d.hex(), "key": "mounting", "value": "rail"}))?;
    }
    let page = text(&run(&mut s, "newpage", json!({"location": LOCATION}))?, "page")?;
    let rail = text(&run(&mut s, "rail", json!({"location": LOCATION, "from": [20, 600], "length": 700}))?, "item")?;
    run(&mut s, "trunking", json!({"location": LOCATION, "from": [20, 520], "length": 700}))?;
    for (i, d) in devices.iter().take(ON_RAIL).enumerate() {
        let x = 20.0 + WIDTH / 2.0 + WIDTH * i as f64;
        run(&mut s, "placefootprint", json!({"device": d.hex(), "page": page, "face": "plate", "at": [x, 600]}))?;
    }
    let last = devices[ON_RAIL].hex();
    let (mut place, mut moved, mut size) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..runs.max(1) {
        let x = 20.0 + WIDTH / 2.0 + WIDTH * ON_RAIL as f64;
        place.push(timed(&mut s, "placefootprint", json!({"device": last, "page": page, "face": "plate", "at": [x, 600]}))?);
        run(&mut s, "undo", json!({}))?;
        moved.push(timed(&mut s, "panelmove", json!({"item": rail, "by": [0, -10]}))?);
        run(&mut s, "undo", json!({}))?;
        if let Some(w) = &wire {
            let value = if i % 2 == 0 { "2.5" } else { "1.5" };
            size.push(timed(&mut s, "setprop", json!({"wire": w, "key": "size", "value": value}))?);
            run(&mut s, "undo", json!({}))?;
        }
    }
    let out = MeasuredPanel { place_ms: median(&mut place), railmove_ms: median(&mut moved), xsection_ms: median(&mut size) };
    drop(project);
    crate::measure::release_lock_file(&copy);
    Ok(out)
}
