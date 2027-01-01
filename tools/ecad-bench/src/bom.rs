//! BOM timings, run inside [`crate::reports::measure`] with the report
//! models kept and a BOM-by-location page in the book, so every edit goes through the BOM's
//! update map.
//!
//! # Semantics
//! - **bomline**: `partline add` on one device (then the line removed, untimed).
//! - **bomkit**: the same aux-block line on 50 devices in one transaction (then undone).
//! - **bomitem**: an item added (then undone).
//! - **bomart**: `partfield` on a part used by 200 entries.
//! - **bomcols**: the parts list's Supplier Part No column toggled with its page on screen.

use std::time::Instant;

use ecad_canvas::Session;
use ecad_engine::ProjectHandle;
use ecad_model::{DeviceId, PageId};
use serde_json::json;

use crate::measure::median;

/// What the BOM timings measured, in milliseconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredBom {
    pub bomline_ms: f64,
    pub bomkit_ms: f64,
    pub bomitem_ms: f64,
    pub bomart_ms: f64,
    pub bomcols_ms: f64,
    /// Entries `partfield` set, and the BOM page's sheets.
    pub art_entries: usize,
    pub sheets: usize,
}

fn run(s: &mut Session, cmd: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    s.execute(cmd, &params).map_err(|e| format!("{cmd} {params}: {e}"))
}

fn timed(s: &mut Session, cmd: &str, params: serde_json::Value) -> Result<f64, String> {
    let t = Instant::now();
    run(s, cmd, params)?;
    Ok(t.elapsed().as_secs_f64() * 1000.0)
}

/// Measure the BOM on the open `project` (models kept), `devices` its devices, `bom_page` its
/// BOM page, `runs` times each.
///
/// # Errors
/// A refused command, or too few devices.
pub(crate) fn measure(s: &mut Session, project: &ProjectHandle, devices: &[DeviceId], bom_page: PageId, runs: usize) -> Result<MeasuredBom, String> {
    let mut out = MeasuredBom::default();
    let one = devices.get(100).or(devices.first()).ok_or("no device")?.hex();
    let fifty: Vec<String> = devices.iter().take(50).map(|c| c.hex()).collect();
    let line = json!({"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic", "description": "Aux block 1NO"});
    let mut v = Vec::new();
    for _ in 0..runs {
        v.push(timed(s, "partline", json!({"device": one, "add": line}))?);
        run(s, "undo", json!({}))?;
    }
    out.bomline_ms = median(&mut v);
    let mut v = Vec::new();
    for _ in 0..runs {
        v.push(timed(s, "partline", json!({"devices": fifty, "add": line}))?);
        run(s, "undo", json!({}))?;
    }
    out.bomkit_ms = median(&mut v);
    let mut v = Vec::new();
    for i in 0..runs {
        v.push(timed(s, "bomitem", json!({"description": "Slotted trunking 50x75", "qty": format!("{}.5", i + 1), "unit": "m"}))?);
        run(s, "undo", json!({}))?;
    }
    out.bomitem_ms = median(&mut v);
    // A part used by 200 entries: the line on 200 devices (in batches), then `partfield`.
    for chunk in devices.iter().take(200).collect::<Vec<_>>().chunks(50) {
        let cs: Vec<String> = chunk.iter().map(|c| c.hex()).collect();
        run(s, "partline", json!({"devices": cs, "add": line}))?;
    }
    let mut v = Vec::new();
    for i in 0..runs {
        let t = Instant::now();
        let r = run(s, "partfield", json!({"manufacturer_part_no": "AB-1NO", "field": "supplier_part_no", "value": format!("A-{i:04}")}))?;
        v.push(t.elapsed().as_secs_f64() * 1000.0);
        out.art_entries = usize::try_from(r["parts"].as_u64().unwrap_or(0)).unwrap_or(0);
    }
    out.bomart_ms = median(&mut v);
    run(s, "openpage", json!({"page": bom_page.hex()}))?;
    out.sheets = project
        .read(s, |p, _| ecad_electrical::pages::generated::sheets_of(p.ledger.document(), bom_page, Some(p.reports_with_pages())))
        .map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    for i in 0..runs {
        let mut columns = vec!["item", "tags", "description", "qty", "order_qty", "manufacturer", "manufacturer_part_no"];
        columns.extend((i % 2 == 0).then_some("supplier_part_no"));
        let columns: Vec<_> = columns.into_iter().map(|c| json!({"field": c})).collect();
        v.push(timed(s, "report", json!({"report": "Parts list", "columns": columns}))?);
    }
    out.bomcols_ms = median(&mut v);
    Ok(out)
}
