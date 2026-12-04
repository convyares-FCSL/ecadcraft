//! Drawing from 3D timings, through the engine's project on a copy of a version 2 file. The copy gains a location
//! `+UL` with one device and its panel layout page; the bench writes two DXFs into the scratch folder: about
//! 4 MB of lines (80,000, the size a 3D program's panel drawing reaches) and one of 200,000 lines (the cap).
//!
//! # Semantics
//! - **export**: `panelexport {location, path}` of `+UL` to a file.
//! - **place**: `underlay {location, path}` of the 4 MB DXF (read, kept, a page added, drawn), undone after.
//! - **reload**: `reloadunderlay {page}` after the DXF on disk changed (read again, one transaction), undone after.
//! - **open**: `openpage` of the 4 MB drawing's page from another page (drawn from the read copy).
//! - **open_cap**: the same for a page holding the 200,000-line drawing.

use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use cadcraft_engine::Session;
use ecad_engine::ProjectHandle;
use serde_json::{Value, json};

use crate::measure::{median, path_text, remove};

const OPEN_SEED: u64 = 0x0063_0100;
const LOCATION: &str = "+UL";
/// Lines in the 4 MB drawing, and in the drawing at the cap.
const LINES: usize = 80_000;
const CAP: usize = 200_000;

/// What the drawing from 3D timings measured, in milliseconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct MeasuredUnderlay {
    /// The large DXF's size, bytes.
    pub(crate) dxf_bytes: usize,
    pub(crate) export_ms: f64,
    pub(crate) place_ms: f64,
    pub(crate) reload_ms: f64,
    pub(crate) open_ms: f64,
    pub(crate) open_cap_ms: f64,
}

fn run(s: &mut Session, cmd: &str, params: Value) -> Result<Value, String> {
    s.execute(cmd, &params).map_err(|e| format!("{cmd}: {e}"))
}

fn timed(s: &mut Session, cmd: &str, params: Value) -> Result<(f64, Value), String> {
    let t = Instant::now();
    let v = run(s, cmd, params)?;
    Ok((t.elapsed().as_secs_f64() * 1e3, v))
}

/// A DXF of `n` lines on `VISIBLE` and `HIDDEN`, in a 400 × 280 mm sheet; `salt` moves one line.
fn dxf(n: usize, salt: usize) -> String {
    let mut out = String::with_capacity(n * 64);
    out.push_str("0\nSECTION\n2\nENTITIES\n");
    for i in 0..n {
        let layer = if i % 5 == 0 { "HIDDEN" } else { "VISIBLE" };
        let x = (i % 400) as f64;
        let y = ((i / 400) % 280) as f64 + if i == 0 { salt as f64 * 0.5 } else { 0.0 };
        let _ = write!(out, "0\nLINE\n8\n{layer}\n10\n{x}\n20\n{y}\n11\n{}\n21\n{}\n", x + 0.8, y + 0.6);
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}

fn page_of(v: &Value) -> Result<String, String> {
    v["page"].as_str().map(str::to_string).ok_or_else(|| format!("no page in {v}"))
}

/// Measure the drawing from 3D rows on a copy of `path`.
///
/// # Errors
/// A copy cannot be made or opened, the project has no device, a file cannot be written, or a command fails.
pub(crate) fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredUnderlay, String> {
    let _ = ecad_engine::install();
    let copy = scratch.join("underlay.ecad");
    remove(&copy);
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let mut s = Session::empty();
    let (project, _) =
        ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none()).map_err(|e| e.to_string())?;
    let (first, device) = project
        .read(&mut s, |p, _| {
            let doc = p.ledger.document();
            let device =
                doc.devices().iter().find(|(_, d)| !matches!(d.device_type, ecad_model::DeviceType::TerminalStrip(_))).map(|(id, _)| id.hex());
            (doc.page_order().first().copied(), device)
        })
        .map_err(|e| e.to_string())?;
    let first = first.ok_or("the project has no page")?;
    let device = device.ok_or("the project has no device")?;
    project.open_page(&mut s, first).map_err(|e| e.to_string())?;
    run(&mut s, "setprop", json!({"device": device, "key": "location", "value": LOCATION}))?;
    run(&mut s, "newpage", json!({"location": LOCATION}))?;

    let exchange = scratch.join("+UL.panel.json");
    let big = scratch.join("+UL.dxf");
    let cap = scratch.join("+UL cap.dxf");
    let text = dxf(LINES, 0);
    let dxf_bytes = text.len();
    std::fs::write(&big, &text).map_err(|e| format!("writing {}: {e}", big.display()))?;
    std::fs::write(&cap, dxf(CAP, 0)).map_err(|e| format!("writing {}: {e}", cap.display()))?;
    let first_hex = first.hex();

    let (mut export, mut place, mut reload, mut open) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..runs.max(1) {
        export.push(timed(&mut s, "panelexport", json!({"location": LOCATION, "path": path_text(&exchange)?}))?.0);
        let (ms, _) = timed(&mut s, "underlay", json!({"location": LOCATION, "path": path_text(&big)?}))?;
        place.push(ms);
        run(&mut s, "undo", json!({}))?;
    }
    // One drawing kept for reload and open.
    let page = page_of(&run(&mut s, "underlay", json!({"location": LOCATION, "path": path_text(&big)?}))?)?;
    for i in 0..runs.max(1) {
        std::fs::write(&big, dxf(LINES, i + 1)).map_err(|e| format!("writing {}: {e}", big.display()))?;
        reload.push(timed(&mut s, "reloadunderlay", json!({"page": page}))?.0);
        run(&mut s, "openpage", json!({"page": first_hex}))?;
        open.push(timed(&mut s, "openpage", json!({"page": page}))?.0);
    }
    let cap_page = page_of(&run(&mut s, "underlay", json!({"location": LOCATION, "path": path_text(&cap)?}))?)?;
    let mut open_cap = Vec::new();
    for _ in 0..runs.max(1) {
        run(&mut s, "openpage", json!({"page": first_hex}))?;
        open_cap.push(timed(&mut s, "openpage", json!({"page": cap_page}))?.0);
    }
    let out = MeasuredUnderlay {
        dxf_bytes,
        export_ms: median(&mut export),
        place_ms: median(&mut place),
        reload_ms: median(&mut reload),
        open_ms: median(&mut open),
        open_cap_ms: median(&mut open_cap),
    };
    drop(project);
    crate::measure::release_lock_file(&copy);
    Ok(out)
}
