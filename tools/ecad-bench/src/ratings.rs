//! Rating timings, through the app's project on a copy of a version 2 file,
//! with the Checks list kept (as when it is shown) and every power wire rated.
//!
//! # Semantics
//! - **device_rating**: `setprop rating` on a protective device. Budget: under 2 ms of re-check
//!   (the counters say how many subjects were re-checked and re-traced: `protects[device]` only).
//! - **wire_on_net**: one wire drawn from a protective device's load-side pin. Budget: under 2 ms
//!   of re-check.
//! - **panel_default**: `setdefault rating.panel_temperature`. Budget: under **checks_build**, the
//!   whole Checks list built from scratch on the same project.
//!
//! The rating values are synthetic (made up for the bench; none is from a standard).

use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use ecad_engine::ProjectHandle;
use serde_json::json;

use crate::measure::{median, path_text, remove};

const OPEN_SEED: u64 = 0x0057_0000;

/// What the rating timings measured.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredRatings {
    pub rated: usize,
    pub device_rating_ms: f64,
    pub device_evaluated: usize,
    pub device_retraced: usize,
    pub wire_on_net_ms: f64,
    pub panel_default_ms: f64,
    pub checks_build_ms: f64,
}

fn exec(s: &mut Session, cmd: &str, params: serde_json::Value) -> Result<f64, String> {
    let t = Instant::now();
    s.execute(cmd, &params).map_err(|e| format!("{cmd}: {e}"))?;
    Ok(t.elapsed().as_secs_f64() * 1e3)
}

/// Measure the rating rows on a copy of `path`.
///
/// # Errors
/// A copy cannot be made or opened, or a command fails.
pub fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredRatings, String> {
    let _ = ecad_engine::install();
    let copy = scratch.join("ratings.ecadproj");
    remove(&copy);
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let mut out = MeasuredRatings::default();
    let mut s = Session::empty();
    let (project, _) =
        ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none()).map_err(|e| e.to_string())?;
    if let Some(p) = project.read(&mut s, |p, _| p.ledger.document().page_order().first().copied()).map_err(|e| e.to_string())? {
        project.open_page(&mut s, p).map_err(|e| e.to_string())?;
    }
    // The mains wire rated (synthetic), a bundling factor, the Checks list kept.
    let fields = json!({"amps_are": "continuous", "rated_at": "30", "max_temperature": "70"});
    exec(&mut s, "setstyle", json!({"catalogue": "wire", "id": "panel", "fields": fields}))?;
    exec(&mut s, "wiresize", json!({"wire_type": "Panel wire", "size": "2.5", "amps": 27}))?;
    exec(&mut s, "setdefault", json!({"key": "rating.bundling", "level": "project", "value": "0.8"}))?;
    // A protective device and its load-side pin.
    let found = project
        .configure(&mut s, |p| {
            let t = Instant::now();
            let _ = ecad_engine::project::engine_views().checks(p.ledger.document(), p.tolerance).len();
            let build = t.elapsed().as_secs_f64() * 1e3;
            let rated = p.rating().results.len();
            let doc = p.ledger.document();
            let dev = doc.devices().keys().copied().find(|c| ecad_electrical::circuits::trace::is_protective_component(doc, *c));
            let pin = dev.and_then(|c| {
                doc.connection_points_of(c).find_map(|(t, x)| {
                    let label = x.label.as_ref().map(ToString::to_string).unwrap_or_default();
                    let on = doc.representations_of(ecad_model::Subject::Device(c)).next().map(|(_, r)| r.page)?;
                    let at = ecad_model::connectivity::derive::connection_point_position(doc, on, t)?;
                    (label.parse::<u32>().is_ok_and(|n| n % 2 == 0)).then_some((on, at))
                })
            });
            (build, rated, dev, pin)
        })
        .map_err(|e| e.to_string())?;
    let (build, rated, dev, pin) = found;
    out.checks_build_ms = build;
    out.rated = rated;
    let (mut d, mut w, mut pd) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..runs.max(1) {
        // A project with no protective device measures only the default change.
        if let Some(dev) = dev {
            // A breaker's rating needs its curve; a fuse's does not.
            let breaker = project
                .configure(&mut s, |p| {
                    p.ledger.document().devices().get(&dev).is_some_and(|x| {
                        matches!(
                            x.device_type,
                            ecad_model::DeviceType::Protection(
                                ecad_model::objects::devices::Protection::Mcb(_) | ecad_model::objects::devices::Protection::Rcbo(_)
                            )
                        )
                    })
                })
                .map_err(|e| e.to_string())?;
            let value = match (breaker, i % 2 == 0) {
                (true, true) => "C20",
                (true, false) => "C4",
                (false, true) => "20 A",
                (false, false) => "4 A",
            };
            d.push(exec(&mut s, "setprop", json!({"device": dev.hex(), "key": "rating", "value": value}))?);
            let (e, r) = project
                .configure(&mut s, |p| {
                    let k = p.rating();
                    (k.evaluated, k.retraced)
                })
                .map_err(|e| e.to_string())?;
            out.device_evaluated = e;
            out.device_retraced = r;
        }
        let temp = if i % 2 == 0 { "45" } else { "40" };
        pd.push(exec(&mut s, "setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": temp}))?);
    }
    if let Some((page, at)) = pin {
        project.open_page(&mut s, page).map_err(|e| e.to_string())?;
        for i in 0..runs.max(1) {
            let y = at.y - 5.0 - i as f64;
            w.push(exec(&mut s, "wire", json!({"points": [[at.x, at.y], [at.x, y]]}))?);
        }
    }
    out.device_rating_ms = median(&mut d);
    out.wire_on_net_ms = median(&mut w);
    out.panel_default_ms = median(&mut pd);
    drop(project);
    crate::measure::release_lock_file(&copy);
    Ok(out)
}
