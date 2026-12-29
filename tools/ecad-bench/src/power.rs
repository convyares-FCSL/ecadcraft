//! Power timings, through the app's project on a copy of a version 2 file, with the Checks list kept
//! (as when it is shown).
//!
//! # Semantics
//! - **tree**: the whole load tree built from scratch (every source's walk).
//! - **budget**: the sums over a built tree (running, peak, diversity, capacity).
//! - **heat**: every enclosure's heat budget.
//! - **rows**: the Power and Heat Checks rows from scratch (tree, sums and heat together).
//! - **load_current**: `setprop heat loss` on a device (a datasheet value), Checks kept: the commit with
//!   the rows worked out again from the kept load tree (no source walked again).
//! - **net**: `pointrole` on a point of the first source, set and cleared, Checks kept: the commit with
//!   that source and the sources that walked the point's net walked again, and the rows worked out again.
//! - **location**: `setprop location` on a load, switching between two of the project's locations (two
//!   new ones when it has fewer), Checks kept (no source walked again).
//! - **placed**, **changed**: `place` of a symbol on a free place of the first page, and `setprop heat loss` on the device it
//!   makes, Checks kept, each with what follows it: a lamp, which draws current, and a push button, which feeds and draws nothing.
//!
//! The tiers' own projects have no source; [`crate::supplied`] makes one that has.
//!
//! Each full build is the evidence for whether a piece keeps an update map: one is kept only where it
//! costs more than about 5 ms per edit on the large project.

use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use ecad_engine::ProjectHandle;
use serde_json::json;

use crate::measure::{median, path_text, remove};

const OPEN_SEED: u64 = 0x0255_0000;

/// What the power timings measured.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredPower {
    pub sources: usize,
    pub loads: usize,
    pub tree_ms: f64,
    pub budget_ms: f64,
    pub heat_ms: f64,
    pub rows_ms: f64,
    pub load_current_ms: f64,
    pub net_ms: f64,
    pub location_ms: f64,
    pub lamp: PlacedAndChanged,
    pub button: PlacedAndChanged,
}

/// One device placed, and one of its values changed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlacedAndChanged {
    pub place_ms: f64,
    pub change_ms: f64,
}

/// Place a device of `symbol` and change it, `runs` times, each taken back after it (not timed).
fn placed(project: &ProjectHandle, s: &mut Session, symbol: &str, runs: usize) -> Result<PlacedAndChanged, String> {
    let (mut place, mut change) = (Vec::new(), Vec::new());
    let follow = |s: &mut Session| project.configure(s, |p| p.catch_up()).map_err(|e| e.to_string());
    for _ in 0..runs.max(1) {
        let t = Instant::now();
        let made = s.execute("place", &json!({"symbol": symbol, "at": [600, 60]})).map_err(|e| format!("place {symbol}: {e}"))?;
        follow(s)?;
        place.push(ms(t));
        let device = made.get("device").and_then(serde_json::Value::as_str).ok_or("place gave no device")?;
        let t = Instant::now();
        s.execute("setprop", &json!({"device": device, "key": "heat_loss", "value": "12"})).map_err(|e| format!("setprop: {e}"))?;
        follow(s)?;
        change.push(ms(t));
        for _ in 0..2 {
            s.execute("undo", &json!({})).map_err(|e| format!("undo: {e}"))?;
        }
        follow(s)?;
    }
    Ok(PlacedAndChanged { place_ms: median(&mut place), change_ms: median(&mut change) })
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// Measure the power pieces on a copy of `path`.
///
/// # Errors
/// A copy cannot be made or opened, or a command fails.
pub fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredPower, String> {
    let _ = ecad_engine::install();
    let copy = scratch.join("power.ecadproj");
    remove(&copy);
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let mut out = MeasuredPower::default();
    let mut s = Session::empty();
    let (project, _) =
        ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none()).map_err(|e| e.to_string())?;
    if let Some(p) = project.read(&mut s, |p, _| p.ledger.document().page_order().first().copied()).map_err(|e| e.to_string())? {
        project.open_page(&mut s, p).map_err(|e| e.to_string())?;
    }
    let (mut tree, mut budget, mut heat, mut rows) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let device = project
        .configure(&mut s, |p| {
            let doc = p.ledger.document();
            for _ in 0..runs.max(1) {
                let t = Instant::now();
                let lt = ecad_electrical::circuits::load_tree::tree(doc);
                tree.push(ms(t));
                let t = Instant::now();
                let b = ecad_electrical::circuits::budget::budget(doc, &lt, Default::default(), &|_| None);
                budget.push(ms(t));
                let t = Instant::now();
                let _ = ecad_electrical::panel::heat::budgets(doc);
                heat.push(ms(t));
                let t = Instant::now();
                let _ = ecad_electrical::circuits::power_checks::checks(doc);
                rows.push(ms(t));
                out.sources = b.sources.len();
                out.loads = b.sources.values().map(|x| x.loads.len()).sum();
            }
            let load = doc.devices().keys().copied().find(|c| ecad_electrical::circuits::load_tree::is_load(doc, *c));
            // A point of the first source: a role set and cleared walks that source again.
            let point = ecad_electrical::circuits::load_tree::sources(doc)
                .first()
                .and_then(|(k, _)| doc.connection_points_of(k.device).find_map(|(_, x)| x.label.as_ref().map(|l| (k.device, l.to_string(), x.role))));
            let mut tags: Vec<String> = doc.project().locations.iter().take(2).filter_map(|l| doc.project().location_designation(l.id)).collect();
            if tags.len() < 2 {
                tags = vec!["BENCH1".into(), "BENCH2".into()];
            }
            // The Checks list kept, as when it is shown.
            let _ = p.checks().rows().count();
            (load, point, tags)
        })
        .map_err(|e| e.to_string())?;
    let (device, point, tags) = device;
    out.tree_ms = median(&mut tree);
    out.budget_ms = median(&mut budget);
    out.heat_ms = median(&mut heat);
    out.rows_ms = median(&mut rows);
    let mut edits = Vec::new();
    if let Some(c) = device {
        for i in 0..runs.max(1) {
            let value = if i % 2 == 0 { "12" } else { "8" };
            let t = Instant::now();
            s.execute("setprop", &json!({"device": c.hex(), "key": "heat_loss", "value": value})).map_err(|e| format!("setprop: {e}"))?;
            edits.push(ms(t));
        }
    }
    out.load_current_ms = median(&mut edits);
    let mut edits = Vec::new();
    if let Some((g, label, role)) = &point {
        for i in 0..runs.max(1) {
            let mut params = json!({"device": g.hex(), "point": label});
            if i % 2 == 0 {
                params["role"] = json!("supply");
            } else if let Some(r) = role {
                params["role"] = json!(r);
            }
            let t = Instant::now();
            s.execute("pointrole", &params).map_err(|e| format!("pointrole: {e}"))?;
            edits.push(ms(t));
        }
    }
    out.net_ms = median(&mut edits);
    let mut edits = Vec::new();
    if let (Some(c), [a, b]) = (device, tags.as_slice()) {
        for i in 0..runs.max(1) {
            let value = if i % 2 == 0 { a } else { b };
            let t = Instant::now();
            s.execute("setprop", &json!({"device": c.hex(), "key": "location", "value": value})).map_err(|e| format!("setprop location: {e}"))?;
            edits.push(ms(t));
        }
    }
    out.location_ms = median(&mut edits);
    out.lamp = placed(&project, &mut s, "lamp", runs)?;
    out.button = placed(&project, &mut s, "pbno", runs)?;
    drop(project);
    crate::measure::release_lock_file(&copy);
    Ok(out)
}
