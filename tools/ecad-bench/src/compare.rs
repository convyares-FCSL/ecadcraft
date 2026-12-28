//! Compare revisions, on a copy of a written project: Rev 1 issued, then 500 steps, 20 of them a device's description.
//!
//! # Semantics
//! - **first**: `comparerevisions` with nothing held: Rev 1 read (its nearest snapshot and the steps after it) and compared.
//! - **again**: the same with Rev 1 held, as after an edit.

use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use serde_json::json;

use crate::measure::{median, path_text, release_lock_file, remove};

const OPEN_SEED: u64 = 0x0020_A001;

/// What comparing took, in milliseconds.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredCompare {
    pub first_ms: f64,
    pub again_ms: f64,
    /// Changes listed.
    pub changes: u64,
}

fn run(s: &mut Session, cmd: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    s.execute(cmd, &params).map_err(|e| format!("{cmd} {params}: {e}"))
}

/// Measure on a copy of `path`, `runs` times each.
///
/// # Errors
/// The copy cannot be made or opened, or a step fails.
pub(crate) fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredCompare, String> {
    let copy = scratch.join("compare.ecadproj");
    remove(&copy);
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let r = measure_on(&copy, runs.max(3));
    release_lock_file(&copy);
    remove(&copy);
    r
}

fn measure_on(copy: &Path, runs: usize) -> Result<MeasuredCompare, String> {
    ecad_engine::install();
    let mut s = Session::empty();
    let (p, _) = ecad_engine::ProjectHandle::open_file_in(&mut s, path_text(copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none())
        .map_err(|e| e.to_string())?;
    run(&mut s, "revision", json!({"description": "Bench issue", "drawn": "BN"}))?;
    run(&mut s, "issuerevision", json!({"date": "2026-11-08"}))?;
    let devices: Vec<String> =
        p.read(&mut s, |p, _| p.ledger.document().devices().keys().take(20).map(|c| c.hex()).collect()).map_err(|e| e.to_string())?;
    for (i, d) in devices.iter().enumerate() {
        run(&mut s, "setprop", json!({"device": d, "key": "description", "value": format!("Bench device {i}")}))?;
    }
    for n in 0..480 {
        run(&mut s, "projectprops", json!({"props": {"bench_compare": format!("{n}")}}))?;
    }
    ecad_engine::write_project(&mut s).map_err(|e| e.to_string())?;
    let (mut first, mut again, mut changes) = (Vec::with_capacity(runs), Vec::with_capacity(runs), 0);
    for _ in 0..runs {
        run(&mut s, "closecompare", json!({}))?;
        for out in [&mut first, &mut again] {
            let t = Instant::now();
            let v = run(&mut s, "comparerevisions", json!({"from": "1"}))?;
            out.push(t.elapsed().as_secs_f64() * 1000.0);
            changes = v["total"].as_u64().unwrap_or_default();
        }
    }
    Ok(MeasuredCompare { first_ms: median(&mut first), again_ms: median(&mut again), changes })
}
