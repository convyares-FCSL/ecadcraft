//! Report timings, through the app's project on a copy of the version 2 file,
//! with the report models built first (as the Reports window or a BOM page does) and a BOM page
//! added. An edit does not touch them.
//!
//! # Semantics
//! - **reportfirst**: the report models built and each tab's table made, as on the window's first
//!   show (a full build is allowed there).
//! - **locset**: the location of 50 devices set in one `setprop` (one transaction).
//! - **boxmove**: a 40-vertex location box on page 1 holding about 20 symbols moved by 1 mm and
//!   back, each committed with the page refreshed; **plainmove**: the same move of a plain
//!   40-vertex polyline (the box's should cost at most about 1 ms more).
//! - **symin**: one symbol moved into the box and out again.
//! - **projloc**: the project's `location` changed (the one project-wide case: devices whose
//!   location comes from the project).
//! - **renamebench**: an entry of the project's list used by up to
//!   500 devices renamed (one `SetProperty`; its users' pages redrawn or marked stale, their rows
//!   re-keyed). **mergebench**: an entry used by as many devices merged into another (one
//!   `SetProperty` per user).
//! - **bomupd**: a part-number edit with the models built.
//! - **wireupd**: a wire added between two connection points (then undone).
//! - **wirelist**: the wire list read with nothing built, read again, and read after one wire's length was typed; and the same
//!   list opened as a page of the book after another such edit.
//!
//! Print Book is timed on the 25-page project only (`crate::release::measure_print`).

use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use ecad_engine::ProjectHandle;
use ecad_model::{PageId, Pt, Subject};
use serde_json::json;

use crate::measure::{median, path_text, remove};

const OPEN_SEED: u64 = 0x0024_0000;

/// What the report timings measured, in milliseconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredReports {
    pub reportfirst_ms: f64,
    pub locset_ms: f64,
    pub boxmove_ms: f64,
    pub plainmove_ms: f64,
    pub symin_ms: f64,
    pub projloc_ms: f64,
    /// A rename and a merge of an entry used by `designation_users`
    /// devices.
    pub renamebench_ms: f64,
    pub mergebench_ms: f64,
    pub designation_users: usize,
    pub bomupd_ms: f64,
    pub wireupd_ms: f64,
    pub wirelist: MeasuredWireList,
    pub devices: usize,
    /// Symbols inside the box.
    pub inside: usize,
    /// The BOM rows, with the same models and BOM page.
    pub bom: crate::bom::MeasuredBom,
}

/// The wire list's timings, in milliseconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredWireList {
    pub wires: usize,
    /// The first read, with nothing built.
    pub first_ms: f64,
    /// A read with nothing changed.
    pub again_ms: f64,
    /// A read after one wire's length was typed.
    pub edited_ms: f64,
    /// The length typed on its own: the list does no work in the edit.
    pub edit_ms: f64,
    /// Its page of the book opened after such an edit.
    pub page_ms: f64,
    /// The list worked out and laid out in sheets for its page, after one edit: what a page on screen waits for.
    pub laid_ms: f64,
}

/// Time the wire list: read first, again, after an edit, and as a page.
fn wire_list(s: &mut Session, project: &ProjectHandle, runs: usize) -> Result<MeasuredWireList, String> {
    let read = json!({"limit": 1});
    let mut out = MeasuredWireList { first_ms: timed(s, "wirelist", read.clone())?, ..Default::default() };
    let (home, wire) = project
        .read(s, |p, _| {
            let doc = p.ledger.document();
            (doc.page_order().first().copied(), doc.wires().iter().find(|(_, w)| w.busbar.is_none()).map(|(w, _)| *w))
        })
        .map_err(|e| e.to_string())?;
    let (home, wire) = (home.ok_or("the project has no pages")?, wire.ok_or("the project has no wires")?);
    let (mut again, mut edited, mut edits, mut pages, mut laid) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..runs {
        again.push(timed(s, "wirelist", read.clone())?);
        edits.push(timed(s, "setprop", json!({"wire": wire.hex(), "key": "length", "value": format!("{}", i + 1)}))?);
        edited.push(timed(s, "wirelist", read.clone())?);
    }
    let made = run(s, "newpage", json!({"report": "Wire list"}))?["page"].clone();
    for i in 0..runs {
        run(s, "openpage", json!({"page": home.hex()}))?;
        run(s, "setprop", json!({"wire": wire.hex(), "key": "length", "value": format!("{}.5", i + 1)}))?;
        pages.push(timed(s, "openpage", json!({"page": made}))?);
    }
    let page = made.as_str().and_then(ecad_model::PageId::parse).ok_or("no page made")?;
    for i in 0..runs {
        run(s, "setprop", json!({"wire": wire.hex(), "key": "length", "value": format!("{}.7", i + 1)}))?;
        let t = Instant::now();
        project
            .read(s, |p, _| {
                let doc = p.ledger.document();
                ecad_electrical::pages::generated::sheets_of(doc, page, Some(p.derived().reports(doc)))
            })
            .map_err(|e| e.to_string())?;
        laid.push(ms(t));
    }
    run(s, "deletepage", json!({"page": made}))?;
    run(s, "openpage", json!({"page": home.hex()}))?;
    out.wires = project.read(s, |p, _| p.reports().wire_count()).map_err(|e| e.to_string())?;
    (out.again_ms, out.edited_ms, out.edit_ms, out.page_ms) = (median(&mut again), median(&mut edited), median(&mut edits), median(&mut pages));
    out.laid_ms = median(&mut laid);
    Ok(out)
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn run(s: &mut Session, cmd: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    s.execute(cmd, &params).map_err(|e| format!("{cmd} {params}: {e}"))
}

fn timed(s: &mut Session, cmd: &str, params: serde_json::Value) -> Result<f64, String> {
    let t = Instant::now();
    run(s, cmd, params)?;
    Ok(ms(t))
}

/// A 40-vertex polygon round the box `lo`–`hi` (an ellipse through its corners' margin).
fn ring(lo: Pt, hi: Pt) -> Vec<[f64; 2]> {
    let (cx, cy) = ((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
    let (rx, ry) = ((hi.x - lo.x).max(20.0) * 0.75, (hi.y - lo.y).max(20.0) * 0.75);
    (0..40)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 40.0;
            [cx + rx * a.cos(), cy + ry * a.sin()]
        })
        .collect()
}

/// Measure the reports on a copy of `path` (in `scratch`), `runs` times each.
///
/// # Errors
/// Opening, a refused command, or a missing page or device.
pub(crate) fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredReports, String> {
    let copy = scratch.join("reports.ecad");
    remove(&copy);
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let result = (|| {
        ecad_engine::install();
        let mut s = Session::empty();
        let (project, _) = ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none())
            .map_err(|e| e.to_string())?;
        let mut out = MeasuredReports { wirelist: wire_list(&mut s, &project, runs)?, ..Default::default() };
        // First show of the reports (built whole, every table made).
        let mut first = Vec::new();
        for _ in 0..runs {
            first.push(
                project
                    .configure(&mut s, |p| {
                        let t = Instant::now();
                        let o = ecad_electrical::reports::kept::ReportModels::build_with(p.ledger.document(), &*p.derived().look());
                        std::hint::black_box((o.bom_table(ecad_electrical::reports::Group::Location), o.wire_table(), o.cable_table()));
                        ms(t)
                    })
                    .map_err(|e| e.to_string())?,
            );
        }
        out.reportfirst_ms = median(&mut first);
        out.devices = project.read(&mut s, |p, _| p.reports().device_count()).map_err(|e| e.to_string())?;
        // A BOM page, so its sheets and Total follow the models too.
        let bom_page = run(&mut s, "newpage", json!({"generated": "bom-location"}))?;
        let bom_page: Option<PageId> = bom_page["page"].as_str().and_then(|t| u128::from_str_radix(t, 16).ok()).map(PageId::from);
        let (page1, devices) = project
            .read(&mut s, |p, _| {
                let doc = p.ledger.document();
                (doc.page_order().first().copied(), ecad_electrical::devices::json::devices(doc, None))
            })
            .map_err(|e| e.to_string())?;
        let page1: PageId = page1.ok_or("the project has no pages")?;
        run(&mut s, "openpage", json!({"page": page1.hex()}))?;
        let fifty: Vec<String> = devices.iter().take(50).map(|c| c.hex()).collect();
        let mut locset = Vec::new();
        for i in 0..runs {
            locset.push(timed(&mut s, "setprop", json!({"devices": fifty, "key": "location", "value": format!("+B{i}")}))?);
        }
        out.locset_ms = median(&mut locset);
        // The page's symbol anchors: the box goes round them.
        let anchors: Vec<Pt> = project
            .read(&mut s, |p, _| {
                let doc = p.ledger.document();
                doc.representations_on(page1)
                    .filter(|(_, r)| matches!(r.subject, Subject::Device(c) if ecad_electrical::locations::is_device(doc, c)))
                    .filter_map(|(_, r)| ecad_electrical::locations::anchor(doc, r))
                    .collect()
            })
            .map_err(|e| e.to_string())?;
        let (lo, hi) = ecad_electrical::locations::bounds(&anchors);
        let (lo, hi) = if anchors.is_empty() { (Pt::new(50.0, 80.0), Pt::new(150.0, 180.0)) } else { (lo, hi) };
        let outline = ring(lo, hi);
        let b = run(&mut s, "locationbox", json!({"location": "+BENCH", "points": outline}))?;
        out.inside = b["inside"].as_u64().unwrap_or(0) as usize;
        let box_item: ecad_model::ItemId =
            b["item"].as_str().and_then(|t| u128::from_str_radix(t, 16).ok()).map(ecad_model::ItemId::from).ok_or("no box item")?;
        // A plain polyline of the same shape, off to the side.
        let plain: Vec<[f64; 2]> = outline.iter().map(|[x, y]| [x + 2000.0, *y]).collect();
        let before: std::collections::BTreeSet<ecad_model::ItemId> =
            project.read(&mut s, |p, _| p.ledger.document().items().keys().copied().collect()).map_err(|e| e.to_string())?;
        run(&mut s, "pline", json!({"vertices": plain, "closed": true}))?;
        let handle_of =
            |s: &mut Session, item: ecad_model::ItemId| project.read(s, |p, _| p.pages.get(&page1).and_then(|v| v.map.item(item)).map(|h| h.hex()));
        let plain_item = project
            .read(&mut s, |p, _| p.ledger.document().items().keys().copied().find(|i| !before.contains(i)))
            .map_err(|e| e.to_string())?
            .ok_or("no plain item")?;
        let mut boxmove = Vec::new();
        let mut plainmove = Vec::new();
        for _ in 0..runs {
            for (item, into) in [(box_item, &mut boxmove), (plain_item, &mut plainmove)] {
                let h = handle_of(&mut s, item).map_err(|e| e.to_string())?.ok_or("no handle")?;
                let t = Instant::now();
                run(&mut s, "move", json!({"handles": [h], "delta": [0, 1]}))?;
                let h = handle_of(&mut s, item).map_err(|e| e.to_string())?.ok_or("no handle")?;
                run(&mut s, "move", json!({"handles": [h], "delta": [0, -1]}))?;
                into.push(ms(t) / 2.0);
            }
        }
        out.boxmove_ms = median(&mut boxmove);
        out.plainmove_ms = median(&mut plainmove);
        // One symbol moved into the box and out again: one outside it on page 1, else any.
        let sym = project
            .read(&mut s, |p, _| {
                let doc = p.ledger.document();
                doc.representations_on(page1).find_map(|(_, r)| {
                    let Subject::Device(c) = r.subject else { return None };
                    if !ecad_electrical::locations::is_device(doc, c) {
                        return None;
                    }
                    let item = *r.items.first()?;
                    Some((item, ecad_electrical::locations::anchor(doc, r)?))
                })
            })
            .map_err(|e| e.to_string())?;
        if let Some((item, at)) = sym {
            let centre = Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
            let (dx, dy) = (centre.x - at.x + 1.0, centre.y - at.y + 1.0);
            let mut symin = Vec::new();
            for _ in 0..runs {
                let h = handle_of(&mut s, item).map_err(|e| e.to_string())?.ok_or("no handle")?;
                let t = Instant::now();
                run(&mut s, "move", json!({"handles": [h], "delta": [dx, dy]}))?;
                symin.push(ms(t));
                let h = handle_of(&mut s, item).map_err(|e| e.to_string())?.ok_or("no handle")?;
                run(&mut s, "move", json!({"handles": [h], "delta": [-dx, -dy]}))?;
            }
            out.symin_ms = median(&mut symin);
        }
        let mut projloc = Vec::new();
        let mut bomupd = Vec::new();
        for i in 0..runs {
            projloc.push(timed(&mut s, "projectprops", json!({"location": format!("+P{i}")}))?);
            if let Some(c) = devices.get(100).or(devices.first()) {
                bomupd.push(timed(&mut s, "setprop", json!({"device": c.hex(), "key": "manufacturer_part_no", "value": format!("PN-{i}")}))?);
            }
        }
        out.projloc_ms = median(&mut projloc);
        out.bomupd_ms = median(&mut bomupd);
        // Rename and merge an entry used by up to 500 devices.
        let users: Vec<String> = devices.iter().take(500).map(|c| c.hex()).collect();
        out.designation_users = users.len();
        run(&mut s, "setlocation", json!({"devices": users, "value": "+R0"}))?;
        let mut renamebench = Vec::new();
        let mut mergebench = Vec::new();
        for i in 0..runs {
            renamebench.push(timed(
                &mut s,
                "designationedit",
                json!({"aspect": "location", "code": format!("+R{i}"), "to": format!("+R{}", i + 1)}),
            )?);
            run(&mut s, "setlocation", json!({"devices": users, "value": format!("+M{i}")}))?;
            mergebench.push(timed(
                &mut s,
                "designationmerge",
                json!({"aspect": "location", "from": format!("+M{i}"), "into": format!("+R{}", i + 1)}),
            )?);
        }
        out.renamebench_ms = median(&mut renamebench);
        out.mergebench_ms = median(&mut mergebench);
        // A wire between two free points (then undone).
        let mut wireupd = Vec::new();
        for _ in 0..runs {
            let t = Instant::now();
            run(&mut s, "wire", json!({"points": [[3000, 3000], [3050, 3000]]}))?;
            wireupd.push(ms(t));
            run(&mut s, "undo", json!({}))?;
        }
        out.wireupd_ms = median(&mut wireupd);
        // The BOM, with the BOM page on screen for its column toggle.
        if let Some(bom_page) = bom_page {
            out.bom = crate::bom::measure(&mut s, &project, &devices, bom_page, runs)?;
        }
        drop(project);
        drop(s);
        Ok(out)
    })();
    remove(&copy);
    result
}
