//! Release timings, through the app's project on a copy of the version 2
//! file, with the Checks and report models kept first (as the Release dialog keeps them).
//!
//! # Semantics
//! - **prerelease**: the Release dialog's check of the pending revision (`prerelease {}`), the
//!   kept lists warm. Target ≤ 100 ms on large. **prereleaseui**: of the dialog's view of it, what
//!   stays on the UI thread under the project lock (the rows copied, `release::prepare`, and the
//!   shown rows worded, `View::finish`); the sort and grouping run on the background pool.
//! - **orphanupd**: one cable reference end erased (its partner becomes an orphan), committed with
//!   the Checks kept, then undone; **orphanwork**: of that, the orphan rows re-derived for the
//!   cable (`checks::cables::reference_checks`), the only work the release check adds to the edit (target: under 1 ms
//!   over the same edit without it).
//! - **prerelrev**: the pending revision issued, then the Release dialog's view of that issued
//!   revision (`prerelease {rev}`): its state read and its report models and Checks built from
//!   scratch. The app builds it off the UI thread; this is the work it moves there.
//!   **prerelrevui**: of that, what stays on the UI thread under the project lock (the state read
//!   and copied, `release::prepare`).
//!
//! On the 25-page project only ([`measure_print`]):
//! - **print**: Print Book of every page, to memory, and the book's size in bytes.
//! - **release**: `release` of the pending revision: the whole book and the lists to a staging
//!   folder, the issue, the save, the manifest and the rename. Target ≤ 5 s.
//! - **rerelease**: `release {rev}` of that revision again (Keep both), its state and report models
//!   built on request; reported.

use std::path::Path;
use std::time::Instant;

use ecad_canvas::Session;
use ecad_engine::ProjectHandle;
use ecad_model::Subject;
use serde_json::json;

use crate::measure::{median, path_text, remove};

const OPEN_SEED: u64 = 0x0027_0000;
/// Rows a group the Release dialog shows (and words).
const PENDING_SHOWN: usize = 5;

/// What the release timings measured on a tier, in milliseconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredRelease {
    pub prerelease_ms: f64,
    pub prereleaseui_ms: f64,
    pub orphanupd_ms: f64,
    pub orphanwork_ms: f64,
    pub prerelrev_ms: f64,
    pub prerelrevui_ms: f64,
    /// Rows in the check.
    pub rows: usize,
}

/// Print Book and release on the 25-page project: milliseconds and seconds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuredPrint {
    pub pages: usize,
    pub print_ms: f64,
    pub print_sheets: usize,
    /// Bytes of the printed book (all its files).
    pub print_bytes: u64,
    pub release_s: f64,
    pub rerelease_s: f64,
    pub sheets: usize,
    pub files: usize,
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn run(s: &mut Session, cmd: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    s.execute(cmd, &params).map_err(|e| format!("{cmd} {params}: {e}"))
}

/// Measure the release on a copy of `path` (in `scratch`), `runs` times each (the release once).
///
/// # Errors
/// Opening, a refused command, or nothing to measure.
pub(crate) fn measure(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredRelease, String> {
    let dir = scratch.join("release-bench");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let copy = dir.join("release.ecadproj");
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let result = (|| {
        ecad_engine::install();
        let mut s = Session::empty();
        let (project, _) = ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none())
            .map_err(|e| e.to_string())?;
        let mut out = MeasuredRelease::default();
        run(&mut s, "revision", json!({"description": "Bench", "drawn": "BEN"}))?;
        // The kept lists, as on the dialog's first show.
        project
            .configure(&mut s, |p| {
                p.checks();
                p.reports();
            })
            .map_err(|e| e.to_string())?;
        let mut pre = Vec::new();
        for _ in 0..runs {
            let t = Instant::now();
            let v = run(&mut s, "prerelease", json!({}))?;
            pre.push(ms(t));
            out.rows = v["groups"].as_array().map_or(0, |g| g.iter().filter_map(|x| x["count"].as_u64()).sum::<u64>() as usize);
        }
        out.prerelease_ms = median(&mut pre);
        let mut pre_ui = Vec::new();
        for _ in 0..runs {
            pre_ui.push(
                project
                    .configure(&mut s, |p| {
                        let t = Instant::now();
                        let Ok(build) = ecad_engine::releases::release::prepare(p, None, false, PENDING_SHOWN) else { return f64::NAN };
                        let took = ms(t);
                        let v = build();
                        let t = Instant::now();
                        std::hint::black_box(v.finish(p.ledger.document()));
                        took + ms(t)
                    })
                    .map_err(|e| e.to_string())?,
            );
        }
        out.prereleaseui_ms = median(&mut pre_ui);
        // A reference end of a continued cable, on its page.
        let found = project
            .read(&mut s, |p, _| {
                let doc = p.ledger.document();
                doc.representations().values().find_map(|r| match r.subject {
                    Subject::Cable(k) if ecad_electrical::references::cables::is_reference(r) => Some((k, r.page, *r.items.first()?)),
                    _ => None,
                })
            })
            .map_err(|e| e.to_string())?;
        let (cable, page, item) = found.ok_or("the project has no cable reference end")?;
        run(&mut s, "openpage", json!({"page": page.hex()}))?;
        let mut upd = Vec::new();
        let mut work = Vec::new();
        for _ in 0..runs {
            let h = project
                .read(&mut s, |p, _| p.pages.get(&page).and_then(|v| v.map.item(item)).map(|h| h.hex()))
                .map_err(|e| e.to_string())?
                .ok_or("no handle")?;
            let t = Instant::now();
            run(&mut s, "erase", json!({"handles": [h]}))?;
            upd.push(ms(t));
            work.push(
                project
                    .read(&mut s, |p, _| {
                        let t = Instant::now();
                        std::hint::black_box(ecad_electrical::checks::cables::reference_checks(p.ledger.document(), cable));
                        ms(t)
                    })
                    .map_err(|e| e.to_string())?,
            );
            run(&mut s, "undo", json!({}))?;
        }
        out.orphanupd_ms = median(&mut upd);
        out.orphanwork_ms = median(&mut work);
        let rev = run(&mut s, "prerelease", json!({}))?["rev"].as_str().unwrap_or_default().to_string();
        run(&mut s, "issuerevision", json!({"date": "2026-11-24"}))?;
        let mut issued = Vec::new();
        for _ in 0..runs {
            let t = Instant::now();
            run(&mut s, "prerelease", json!({"rev": rev}))?;
            issued.push(ms(t));
        }
        out.prerelrev_ms = median(&mut issued);
        let mut ui = Vec::new();
        for _ in 0..runs {
            ui.push(
                project
                    .configure(&mut s, |p| {
                        let t = Instant::now();
                        let built = ecad_engine::releases::release::prepare(p, Some(&rev), false, ecad_electrical::releases::release::MAX_ROWS);
                        let took = ms(t);
                        drop(built);
                        took
                    })
                    .map_err(|e| e.to_string())?,
            );
        }
        out.prerelrevui_ms = median(&mut ui);
        drop(project);
        drop(s);
        Ok(out)
    })();
    crate::measure::release_lock_file(&copy);
    remove(&copy);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// A line of what Linux says of this program's memory (`VmRSS`, `VmHWM`), in MB; 0 elsewhere.
fn memory_mb(line: &str) -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = status.lines().find_map(|l| l.strip_prefix(line)?.trim_start_matches(':').split_whitespace().next()?.parse::<u64>().ok());
    kb.unwrap_or(0) / 1024
}

/// Print every page of `path` once, to a file: how long it took, what it wrote and the program's memory, in words.
///
/// # Errors
/// Opening, or a refused print.
pub(crate) fn whole_book(path: &Path, scratch: &Path) -> Result<String, String> {
    let copy = crate::measure::copied(path, scratch, "whole-book.ecadproj")?;
    ecad_engine::install();
    let mut s = Session::empty();
    let (_project, _) =
        ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none()).map_err(|e| e.to_string())?;
    let open = memory_mb("VmRSS");
    let pdf = scratch.join("book.pdf");
    let t = Instant::now();
    let v = run(&mut s, "printbook", json!({"path": path_text(&pdf)?}))?;
    let took = ms(t);
    crate::measure::release_lock_file(&copy);
    let files = v["files"].as_array().cloned().unwrap_or_default();
    let bytes: u64 = files.iter().filter_map(|f| f["bytes"].as_u64()).sum();
    let (sheets, files, most) = (&v["sheets"], files.len(), memory_mb("VmHWM"));
    Ok(format!("{sheets} sheets in {files} files, {bytes} bytes, {took:.0} ms; memory {open} MB with the project open, {most} MB at most"))
}

/// Measure Print Book, release and re-release on `path` (the 25-page project), `runs` times each:
/// every run releases the next pending revision.
///
/// # Errors
/// Opening, or a refused command.
pub(crate) fn measure_print(path: &Path, runs: usize, scratch: &Path) -> Result<MeasuredPrint, String> {
    let dir = scratch.join("print-bench");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let copy = dir.join("print.ecadproj");
    std::fs::copy(path, &copy).map_err(|e| format!("copying {} to {}: {e}", path.display(), copy.display()))?;
    let result = (|| {
        ecad_engine::install();
        let mut s = Session::empty();
        let (project, _) = ProjectHandle::open_file_in(&mut s, path_text(&copy)?, OPEN_SEED, ecad_engine::cables::views::Settings::none())
            .map_err(|e| e.to_string())?;
        let mut out = MeasuredPrint {
            pages: project.read(&mut s, |p, _| p.ledger.document().page_order().len()).map_err(|e| e.to_string())?,
            ..MeasuredPrint::default()
        };
        let mut print = Vec::new();
        for _ in 0..runs {
            let t = Instant::now();
            let v = run(&mut s, "printbook", json!({}))?;
            print.push(ms(t));
            out.print_sheets = v["sheets"].as_u64().unwrap_or(0) as usize;
            out.print_bytes = v["files"].as_array().map_or(0, |f| f.iter().filter_map(|f| f["bytes"].as_u64()).sum());
        }
        out.print_ms = median(&mut print);
        let (mut rel, mut again) = (Vec::new(), Vec::new());
        for _ in 0..runs {
            run(&mut s, "revision", json!({"description": "Bench", "drawn": "BEN"}))?;
            let t = Instant::now();
            let v = run(&mut s, "release", json!({"accept": "errors", "provisional": "issue"}))?;
            rel.push(t.elapsed().as_secs_f64());
            let files = v["files"].as_array().cloned().unwrap_or_default();
            out.files = files.len();
            out.sheets = files.iter().filter_map(|f| f["sheets"].as_u64()).sum::<u64>() as usize;
            let rev = v["rev"].as_str().unwrap_or("1").to_string();
            let t = Instant::now();
            run(&mut s, "release", json!({"rev": rev, "existing": "keep-both"}))?;
            again.push(t.elapsed().as_secs_f64());
        }
        out.release_s = median(&mut rel);
        out.rerelease_s = median(&mut again);
        drop(project);
        drop(s);
        Ok(out)
    })();
    crate::measure::release_lock_file(&copy);
    remove(&copy);
    let _ = std::fs::remove_dir_all(&dir);
    result
}
