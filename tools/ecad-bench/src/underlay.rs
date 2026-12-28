//! Background drawing timings, through the engine's project on a copy of a version 2 file. The bench writes two DXFs into the
//! scratch folder: about 4 MB of lines (80,000, the size a CAD drawing reaches) and one of 200,000 lines (the cap).
//!
//! # Semantics
//! - **place**: `underlay {page, path}` of the 4 MB DXF on a page of its own (read, kept, drawn), undone after.
//! - **open**: `openpage` of the page with the 4 MB drawing from another page (drawn from the read copy).
//! - **open_cap**: the same for a page holding the 200,000-line drawing.
//! - **edit**: a device's tag set with both drawings in the project: the command, its commit and what it redraws.

use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use ecad_engine::ProjectHandle;
use serde_json::{Value, json};

use crate::measure::{median, path_text, remove};

const OPEN_SEED: u64 = 0x0063_0100;
/// Lines in the 4 MB drawing, and in the drawing at the cap.
const LINES: usize = 80_000;
const CAP: usize = 200_000;
/// What the background drawing timings measured, in milliseconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct MeasuredUnderlay {
    /// The large DXF's size, bytes.
    pub(crate) dxf_bytes: usize,
    pub(crate) place_ms: f64,
    pub(crate) open_ms: f64,
    pub(crate) open_cap_ms: f64,
    pub(crate) edit_ms: f64,
}

fn run(s: &mut Session, cmd: &str, params: Value) -> Result<Value, String> {
    s.execute(cmd, &params).map_err(|e| format!("{cmd}: {e}"))
}

fn timed(s: &mut Session, cmd: &str, params: Value) -> Result<(f64, Value), String> {
    let t = Instant::now();
    let v = run(s, cmd, params)?;
    Ok((t.elapsed().as_secs_f64() * 1e3, v))
}

/// A DXF of `n` lines on `VISIBLE` and `HIDDEN`, in a 400 × 280 mm sheet.
fn dxf(n: usize) -> String {
    let mut out = String::with_capacity(n * 64);
    out.push_str("0\nSECTION\n2\nENTITIES\n");
    for i in 0..n {
        let layer = if i % 5 == 0 { "HIDDEN" } else { "VISIBLE" };
        let x = (i % 400) as f64;
        let y = ((i / 400) % 280) as f64;
        let _ = write!(out, "0\nLINE\n8\n{layer}\n10\n{x}\n20\n{y}\n11\n{}\n21\n{}\n", x + 0.8, y + 0.6);
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}

fn page_of(v: &Value) -> Result<String, String> {
    v["page"].as_str().map(str::to_string).ok_or_else(|| format!("no page in {v}"))
}

/// Measure the background drawing on a copy of `path`.
///
/// # Errors
/// A copy cannot be made or opened, the project has no device, a file cannot be written, or a command fails.
pub(crate) fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredUnderlay, String> {
    let _ = ecad_engine::install();
    let copy = scratch.join("underlay.ecadproj");
    remove(&copy);
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let mut s = Session::empty();
    let (project, _) =
        ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none()).map_err(|e| e.to_string())?;
    let (first, device) = project
        .read(&mut s, |p, _| {
            let doc = p.ledger.document();
            let device = doc.devices().iter().find(|(_, d)| !matches!(d.device_type, ecad_model::DeviceType::TerminalStrip(_)));
            (doc.page_order().first().copied(), device.map(|(id, _)| id.hex()))
        })
        .map_err(|e| e.to_string())?;
    let first = first.ok_or("the project has no page")?;
    let device = device.ok_or("the project has no device")?;
    project.open_page(&mut s, first).map_err(|e| e.to_string())?;

    let big = scratch.join("background.dxf");
    let cap = scratch.join("background cap.dxf");
    let text = dxf(LINES);
    let dxf_bytes = text.len();
    std::fs::write(&big, &text).map_err(|e| format!("writing {}: {e}", big.display()))?;
    std::fs::write(&cap, dxf(CAP)).map_err(|e| format!("writing {}: {e}", cap.display()))?;
    let first_hex = first.hex();
    let page = page_of(&run(&mut s, "newpage", json!({}))?)?;
    let cap_page = page_of(&run(&mut s, "newpage", json!({}))?)?;

    let (mut place, mut open, mut open_cap, mut edit) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for _ in 0..runs.max(1) {
        place.push(timed(&mut s, "underlay", json!({"page": page, "path": path_text(&big)?}))?.0);
        run(&mut s, "undo", json!({}))?;
    }
    for (p, file) in [(&page, &big), (&cap_page, &cap)] {
        run(&mut s, "underlay", json!({"page": p, "path": path_text(file)?}))?;
    }
    for _ in 0..runs.max(1) {
        for (p, times) in [(&page, &mut open), (&cap_page, &mut open_cap)] {
            run(&mut s, "openpage", json!({"page": first_hex}))?;
            times.push(timed(&mut s, "openpage", json!({"page": p}))?.0);
        }
    }
    run(&mut s, "openpage", json!({"page": first_hex}))?;
    for i in 0..runs.max(1) {
        edit.push(timed(&mut s, "setprop", json!({"device": device, "key": "tag", "value": format!("-UL{}", i + 1)}))?.0);
    }
    let out = MeasuredUnderlay {
        dxf_bytes,
        place_ms: median(&mut place),
        open_ms: median(&mut open),
        open_cap_ms: median(&mut open_cap),
        edit_ms: median(&mut edit),
    };
    drop(project);
    crate::measure::release_lock_file(&copy);
    Ok(out)
}
