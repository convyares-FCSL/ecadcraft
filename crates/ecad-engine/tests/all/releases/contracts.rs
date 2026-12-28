//! Release: the pre-release check, the orphan-reference Checks kind
//! and its update map, releasing the pending revision in order (with a failure injected at each
//! step), writing an issued revision's folder again, the existing-folder choices, and Reopen
//! Revision showing the revision it opens. Driven through the commands' JSON forms.
//!
//! Release: the release sequence with real
//! (not injected) failures, the Finalise numbering choice when the release then stops, `release.json`
//! hashes checked by an independent SHA-256 (the OS tool), `checks.csv` against `prerelease`,
//! the recorded folder through undo, redo, save and reopen, the existing-folder choices repeated, and Windows
//! paths (spaces, long paths, characters a file name cannot hold). A probe that found a bug is

use crate::common::{H, id};
use ecad_canvas::Session;
use ecad_electrical::checks::Kind;
use ecad_engine::releases::release::{self, Step};
use ecad_engine::{Persistence, ProjectHandle};
use ecad_model::{CableId, DeviceId, Op, PageId};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// A fresh, empty folder of its own for one test, removed when it is dropped.
fn tmp(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(&format!("ecad-027-{name}-")).tempdir().unwrap()
}

struct F {
    h: H,
    supply: PageId,
    c1: CableId,
    dir: PathBuf,
    /// Holds `dir`; last, so it is removed after the project is closed.
    _folder: tempfile::TempDir,
}

/// The fixture: drawing number `D-1001`, three loose wires and cable `C1` with
/// one reference end on Supply (an orphan until continued), an issued Rev A, a pending Rev B
/// (`Terminals added`, drawn `CVA`), and a project file in a folder of its own.
fn fixture(name: &str) -> F {
    let mut h = H::new(0x0270);
    let supply = h.first_page();
    h.run("renamepage", json!({"page": supply.hex(), "title": "Supply"})).unwrap();
    for y in [0.0, 5.0, 10.0] {
        // A line with a free end carries no wire; the cable's cores sit on the lines.
        h.run("wire", json!({"points": [[60.0, y], [120.0, y]]})).unwrap();
    }
    let c1: CableId = id(&h.run("cableslash", json!({"from": [88, -3], "to": [92, 18], "tag": "C1"})).unwrap(), "cable");
    // The fixture's cores run over loose wires on purpose; ticked Not used, they are no open-core
    // errors, and the release gate reads only this fixture's own.
    not_used(&mut h, c1, &["1", "2", "3"]);
    h.run("addreference", json!({"cable": c1.hex(), "direction": "to", "at": [120, 5]})).unwrap();
    // Revs by letter (A, B …), as these contracts name their folders.
    h.run("projectprops", json!({"title": "Pump panel", "drawing_number": "D-1001", "rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    h.run("issuerevision", json!({"date": "2026-11-01"})).unwrap();
    h.run("revision", json!({"description": "Terminals added", "drawn": "CVA", "date": "2026-11-12"})).unwrap();
    let folder = tmp(name);
    let dir = folder.path().to_path_buf();
    let path = dir.join("demo.ecadproj").to_string_lossy().into_owned();
    h.cfg(|p| p.path = Some(path));
    F { h, supply, c1, dir, _folder: folder }
}

/// Tick cores `labels` of cable `k` Not used.
fn not_used(h: &mut H, k: CableId, labels: &[&str]) {
    for l in labels {
        h.run("setprop", json!({"cable": k.hex(), "key": format!("unused.{l}"), "value": "yes"})).unwrap();
    }
}

fn folder(f: &F, rev: &str) -> PathBuf {
    f.dir.join("release").join(format!("Rev {rev}"))
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn manifest(dir: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(dir.join("release.json")).unwrap()).unwrap()
}

/// The kept Checks equal a fresh build (the update map left nothing behind).
fn kept_is_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        p.checks();
        let doc = p.ledger.document();
        let kept: Vec<String> = p.kept_checks().unwrap().sorted(doc).iter().map(|c| format!("{c:?}")).collect();
        let built: Vec<String> = ecad_engine::project::engine_views().checks(doc, p.tolerance).sorted(doc).iter().map(|c| format!("{c:?}")).collect();
        (kept, built)
    });
    assert_eq!(kept, built);
}

fn orphans(h: &mut H) -> Vec<String> {
    h.cfg(|p| p.checks().rows().filter(|c| c.kind == Kind::OrphanReference).map(|c| c.which().clone()).collect())
}

/// An orphan reference end is a Checks row of its own, kept from each commit's ops: it comes with
/// the end, goes when the cable is continued, and comes back on undo.
#[test]
fn an_orphan_reference_is_a_check_kept_by_its_update_map() {
    let mut h = H::new(0x0271);
    let supply = h.first_page();
    for y in [0.0, 5.0] {
        h.run("wire", json!({"points": [[60.0, y], [120.0, y]]})).unwrap();
    }
    let c1: CableId = id(&h.run("cableslash", json!({"from": [88, -3], "to": [92, 12], "tag": "C1"})).unwrap(), "cable");
    // Kept from here on.
    assert!(orphans(&mut h).is_empty());
    h.run("addreference", json!({"cable": c1.hex(), "direction": "to", "at": [120, 5]})).unwrap();
    assert_eq!(orphans(&mut h), ["-C01 /?"]);
    kept_is_built(&mut h);
    let row = h.cfg(|p| p.checks().rows().find(|c| c.kind == Kind::OrphanReference).cloned()).unwrap();
    assert_eq!(row.page, Some(supply));
    assert_eq!(row.severity(), ecad_electrical::checks::Severity::Warning);
    let v = h.run("checks", json!({"kinds": ["orphan-reference"]})).unwrap();
    assert_eq!(v["total"], 1, "{v}");
    assert_eq!(v["checks"][0]["which"], "-C01 /?");
    assert!(v["checks"][0]["object"]["reference"].is_string(), "{v}");
    // Its other end on another page: the end has a partner. Written as `addreference` writes
    // it (`H::reference_end`): a continuation needs wires leaving the page through the reference,
    // which this test does not draw.
    let field: ecad_model::PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.reference_end(c1, field, (20.0, 5.0));
    assert!(orphans(&mut h).is_empty());
    kept_is_built(&mut h);
    h.cmdline("u");
    assert_eq!(orphans(&mut h), ["-C01 /?"]);
    kept_is_built(&mut h);
    // The tag is part of the row's words.
    h.run("setprop", json!({"cable": c1.hex(), "key": "tag", "value": "W01"})).unwrap();
    assert_eq!(orphans(&mut h), ["-W01 /?"]);
    kept_is_built(&mut h);
}

/// `prerelease` groups the check, says what would be written and what `release` would refuse, and
/// records nothing.
#[test]
fn prerelease_groups_the_check_and_records_nothing() {
    let mut f = fixture("pre");
    let head = f.h.head();
    let v = f.h.run("prerelease", json!({})).unwrap();
    assert_eq!(f.h.head(), head);
    assert_eq!(v["rev"], "B");
    assert_eq!(v["state"], "pending");
    assert!(v.get("refusal").is_none(), "{v}");
    let group = |g: &str| v["groups"].as_array().unwrap().iter().find(|x| x["group"] == g).cloned().unwrap_or(Value::Null);
    assert_eq!(group("orphans")["rows"][0]["kind"], "orphan-reference", "{v}");
    assert_eq!(group("orphans")["rows"][0]["which"], "-C01 /?");
    assert!(group("open-ends")["count"].as_u64().unwrap() >= 3, "three loose wires: {v}");
    assert!(group("errors").is_null());
    assert_eq!(v["writes"][0]["file"], "D-1001 Rev B.pdf");
    assert!(v["writes"].as_array().unwrap().iter().any(|w| w["file"] == "D-1001 Rev B checks.csv"));
    let left_out = json!({"slot": "terminal-block-plan", "why": ecad_electrical::releases::release::NO_STRIPS});
    assert!(v["not_included"].as_array().unwrap().contains(&left_out), "{v}");
    assert_eq!(v["folder"], json!(folder(&f, "B").to_string_lossy()));
    assert_eq!(v["exists"], false);
    // Each refusal is said up front: never saved, a needed field empty, read-only.
    f.h.cfg(|p| p.path = None);
    assert_eq!(f.h.run("prerelease", json!({})).unwrap()["refusal"], ecad_electrical::releases::release::NEEDS_FILE);
    f.h.cfg(|p| p.path = Some("x/demo.ecadproj".into()));
    f.h.run("revision", json!({"description": null})).unwrap();
    assert_eq!(f.h.run("prerelease", json!({})).unwrap()["refusal"], ecad_electrical::releases::revisions::FILL_FIRST);
}

/// The **? parts** group counts what the project buys nothing for, and a part chosen takes its row off.
#[test]
fn the_parts_group_counts_what_has_no_part() {
    let mut h = H::new(0x0272);
    h.first_page();
    let place = |h: &mut H, x: f64| h.run("place", json!({"symbol": "coil", "at": [x, 100]})).unwrap();
    let k: DeviceId = id(&place(&mut h, 50.0), "device");
    place(&mut h, 90.0);
    let parts = |h: &mut H| {
        let v = h.run("prerelease", json!({})).unwrap();
        let group = v["groups"].as_array().unwrap().iter().find(|g| g["group"] == "parts").cloned();
        group.map_or(0, |g| g["count"].as_u64().unwrap())
    };
    assert_eq!(parts(&mut h), 2);
    h.run("partset", json!({"device": k.hex(), "manufacturer": "Generic", "manufacturer_part_no": "CT-9A", "qty": "1"})).unwrap();
    assert_eq!(parts(&mut h), 1);
}

/// A release says what its checks left out, and keeps it on the revision, in the manifest and in `checks.csv`.
#[test]
fn a_release_says_how_many_rows_are_ignored_and_which_checks_are_off() {
    let mut f = fixture("left-out");
    let rows = f.h.run("checks", json!({"kinds": ["orphan-reference"]})).unwrap();
    f.h.run("ignorecheck", json!({"finding": rows["checks"][0]["finding"], "reason": "Continues in the next book"})).unwrap();
    f.h.run("checkrule", json!({"check": "loose-wire", "on": "no"})).unwrap();
    f.h.run("wiresettings", json!({"potentials": [{"name": "L1", "prefix": ""}, {"name": "L2", "prefix": "", "checked": false}]})).unwrap();
    let pre = f.h.run("prerelease", json!({})).unwrap();
    assert_eq!((&pre["ignored"], &pre["checks_off"]), (&json!(1), &json!(["loose-wire"])), "{pre}");
    let v = f.h.run("release", json!({})).unwrap();
    let said = v["message"].as_str().unwrap();
    assert!(said.contains("1 row ignored") && said.contains("1 check off: Loose wire") && said.contains("1 potential not checked: L2"), "{said}");
    let out = folder(&f, "B");
    let m = manifest(&out);
    assert_eq!((&m["checks"]["ignored"], &m["checks"]["off"]), (&json!(1), &json!(["loose-wire"])));
    assert_eq!(m["checks"]["potentials_not_checked"], json!(["L2"]));
    let csv = std::fs::read_to_string(out.join("D-1001 Rev B checks.csv")).unwrap();
    let line = |word: &str| csv.lines().find(|l| l.contains(word)).unwrap_or_else(|| panic!("{word}: {csv}")).to_string();
    assert!(line("-C01 /?").contains("Continues in the next book"), "{csv}");
    assert!(line("Loose wire").contains("off"), "{csv}");
    assert!(line("Potential not checked").contains("L2"), "{csv}");
    let row = f.h.p(|p| ecad_electrical::releases::revisions::issued(p.ledger.document()).into_iter().next().unwrap());
    let left = row.left_out.expect("on the revision");
    assert_eq!((left.ignored, left.off.iter().map(|k| k.name()).collect::<Vec<_>>()), (1, vec!["loose-wire"]));
    assert_eq!(left.potentials.iter().map(|p| p.as_str()).collect::<Vec<_>>(), ["L2"]);
}

/// Released beside a folder that is there already, the revision names the folder it was written to.
#[test]
fn keep_both_records_the_folder_written() {
    let mut f = fixture("keep-both-record");
    f.h.run("release", json!({"rev": "A"})).unwrap();
    std::fs::rename(folder(&f, "A"), folder(&f, "B")).unwrap();
    let v = f.h.run("release", json!({"existing": "keep-both"})).unwrap();
    let row = f.h.p(|p| ecad_electrical::releases::revisions::issued(p.ledger.document()).into_iter().next().unwrap());
    let recorded = row.released.unwrap();
    assert!(std::path::Path::new(v["folder"].as_str().unwrap()).ends_with(&recorded), "{recorded}: {v}");
}

/// A release writes the output sets that ask for it beside the whole book, each with its own pages, and names them in the
/// check before and in the manifest; the others it leaves alone.
#[test]
fn a_release_writes_the_output_sets_that_ask_for_it() {
    let mut f = fixture("sets");
    f.h.run("newpage", json!({"title": "Second"})).unwrap();
    let out = json!([{"page": f.supply.hex()}]);
    f.h.run("outputset", json!({"name": "Customer", "release": true, "left_out": out})).unwrap();
    f.h.run("outputset", json!({"name": "Site", "release": true, "format": "dxf"})).unwrap();
    f.h.run("outputset", json!({"name": "Workshop"})).unwrap();
    let before = f.h.run("prerelease", json!({})).unwrap().to_string();
    assert!(before.contains("D-1001 Rev B Customer.pdf") && !before.contains("Workshop"), "{before}");
    f.h.run("release", json!({"accept": "errors"})).unwrap();
    let dir = folder(&f, "B");
    let files = names(&dir);
    assert!(files.contains(&"D-1001 Rev B Customer.pdf".to_string()), "{files:?}");
    assert_eq!(files.iter().filter(|n| n.starts_with("D-1001 Rev B Site ") && n.ends_with(".dxf")).count(), 2, "{files:?}");
    assert!(!files.iter().any(|n| n.contains("Workshop")), "{files:?}");
    let written = manifest(&dir).to_string();
    assert!(files.iter().filter(|n| *n != "release.json").all(|n| written.contains(n.as_str())), "{written}");
    let sheets = |name: &str| manifest(&dir)["files"].as_array().unwrap().iter().find(|w| w["name"] == name).unwrap()["sheets"].clone();
    assert_eq!((sheets("D-1001 Rev B.pdf"), sheets("D-1001 Rev B Customer.pdf")), (json!(2), json!(1)), "the book is whole");
}

/// A release writes the reports that are ticked: those it always wrote until their tick is taken off, and any other once it is
/// ticked. A report of the project's own that is called as another file is does not take its place.
#[test]
fn a_release_writes_the_reports_that_are_ticked() {
    let mut f = fixture("ticks");
    f.h.run("report", json!({"name": "Wires", "copy": "Wire list", "release": true})).unwrap();
    f.h.run("report", json!({"name": "Workshop", "copy": "Wire list"})).unwrap();
    f.h.run("report", json!({"report": "Purchase list", "release": true})).unwrap();
    f.h.run("report", json!({"report": "Cable schedule", "release": false})).unwrap();
    let before = f.h.run("prerelease", json!({})).unwrap();
    let v = f.h.run("release", json!({"accept": "errors"})).unwrap();
    let files = names(&folder(&f, "B"));
    for (name, there) in [
        ("BOM", true),
        ("wires", true),
        ("Wires 2", true),
        ("Purchase list", true),
        ("Workshop", false),
        ("Fuses", false),
        ("cables", false),
        ("cable schedule", true),
    ] {
        let file = format!("D-1001 Rev B {name}.csv");
        assert_eq!(files.contains(&file), there, "{file}: {files:?}");
        assert_eq!(before["writes"].to_string().contains(&format!("{file:?}")), there, "said before: {file}: {before}");
    }
    assert!(v["not_included"].to_string().contains("Not ticked."), "{v}");
    // Taking a tick off and putting it on again leaves no record of a ready-made report.
    f.h.run("report", json!({"report": "Cable schedule", "release": true})).unwrap();
    f.h.run("report", json!({"report": "Purchase list", "release": false})).unwrap();
    assert_eq!(f.h.p(|p| p.ledger.document().reports().len()), 2, "only the project's own");
    // A list named is written whatever its tick says, and only those named are.
    f.h.run("report", json!({"report": "Wire list", "release": false})).unwrap();
    f.h.run("release", json!({"rev": "A", "reports": ["wires"]})).unwrap();
    let files = names(&folder(&f, "A"));
    assert!(files.contains(&"D-1001 Rev A wires.csv".to_string()) && !files.iter().any(|n| n.contains("BOM")), "{files:?}");
}

/// Releasing writes the folder from the state as issued, issues with the revision's `released`
/// folder, saves, and the manifest's hashes match the files.
#[test]
fn release_issues_saves_and_writes_a_stamped_folder() {
    let mut f = fixture("go");
    let head = f.h.head();
    let v = f.h.run("release", json!({})).unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction: {v}");
    assert_eq!(v["transactions"], json!([head + 1]));
    assert_eq!(v["saved"], true);
    assert_eq!(v["finished"], true);
    let out = folder(&f, "B");
    assert_eq!(v["folder"], json!(out.to_string_lossy()));
    assert!(v["message"].as_str().unwrap().starts_with(&format!("Rev B released to {}: 1 sheet, 4 lists, ", out.to_string_lossy())), "{v}");
    assert_eq!(
        names(&out),
        [
            "D-1001 Rev B BOM.csv",
            "D-1001 Rev B cable schedule.csv",
            "D-1001 Rev B cables.csv",
            "D-1001 Rev B checks.csv",
            "D-1001 Rev B lists.xlsx",
            "D-1001 Rev B wires.csv",
            "D-1001 Rev B.pdf",
            "release.json"
        ]
    );
    assert!(!release::partial_of(&out).exists());
    // The issue transaction carries the `released` folder.
    let (label, ops) = f.h.p(|p| {
        let t = p.ledger.log().last().unwrap();
        (t.label.clone(), t.ops.clone())
    });
    assert_eq!(label, "Issue Rev B");
    assert!(
        ops.iter().any(|o| matches!(o, Op::ModifyProject { after, .. }
        if ecad_electrical::releases::revisions::field_of(after, 2, "released").as_deref() == Some("release/Rev B"))),
        "{ops:?}"
    );
    assert!(f.h.p(|p| !p.unsaved()), "saved");
    // The manifest.
    let m = manifest(&out);
    assert_eq!(m["ecad_release"], 1);
    assert_eq!(m["rev"], "B");
    assert_eq!(m["drawing_number"], "D-1001");
    assert_eq!(m["description"], "Terminals added");
    assert_eq!(m["issued"]["transaction"], head + 1);
    assert_eq!(m["issued"]["point"], head);
    assert_eq!(m["checks"]["accepted_errors"], false);
    assert!(m["written"].as_str().unwrap().ends_with('Z'));
    // No devices: no device list; no strips: no terminal list or plan; only cable cores: no wire types; no connectors: no connector plan; no PLC slots: no PLC nodes, I/O list
    // or I/O test sheet.
    assert_eq!(m["not_included"].as_array().unwrap().len(), 8, "no devices, no strips, no loose wire, no connectors, no PLC slots: {m}");
    for file in m["files"].as_array().unwrap() {
        let bytes = std::fs::read(out.join(file["name"].as_str().unwrap())).unwrap();
        assert_eq!(file["sha256"], release::sha256_hex(&bytes), "{file}");
        assert_eq!(file["bytes"], bytes.len());
    }
    let pdf = std::fs::read(out.join("D-1001 Rev B.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let checks = std::fs::read_to_string(out.join("D-1001 Rev B checks.csv")).unwrap();
    assert!(checks.starts_with("\u{feff}Severity,Group,Kind,Where,What,Accepted,Ignored,Reason\r\n"), "{checks}");
    assert!(checks.contains("warning,Orphans,Cable reference with no other end,"), "{checks}");
    assert!(checks.contains("-C01 /?"), "{checks}");
    // What was printed is the state as issued: its title block and revision list read Rev B.
    let issued = f.h.p(|p| ecad_engine::history::points::issued_state(p, ecad_model::Rev { stage: 0, n: 2 }).unwrap().2);
    assert_eq!(ecad_electrical::releases::revisions::issued(&issued).first().map(|r| r.rev().to_string()).as_deref(), Some("B"));
    // The Revisions table knows where it went.
    let row = f.h.p(|p| ecad_electrical::releases::revisions::issued(p.ledger.document()).into_iter().next().unwrap());
    assert_eq!(row.released.as_deref(), Some("release/Rev B"));
    // Undo asks first, saying the folder stays; it removes the issue with its `released` key, not the folder.
    let e = f.h.run("u", Value::Null).unwrap_err();
    assert!(e.contains("Undo the issue? This removes the release mark. Its release folder stays on disk."), "{e}");
    f.h.run("undoissue", json!({})).unwrap();
    assert!(!ecad_electrical::releases::revisions::field_of(f.h.doc().project(), 2, "released").is_some());
    assert!(out.join("release.json").exists());
}

/// Drawn, checked and approved, each with a date, belong to the revision: a title block prints the newest one's, a
/// revision written again its own, and a blank one stops nothing.
#[test]
fn each_revision_prints_who_drew_checked_and_approved_it() {
    let mut f = fixture("signed");
    let id = f.h.run("titleblock", json!({"new": {"from": "sheet", "sheet": "A3"}})).unwrap()["id"].as_str().unwrap().to_string();
    let mut body = f.h.run("titleblock", json!({"id": id})).unwrap()["body"].clone();
    let fields = ["drawn", "drawn_date", "checked", "checked_date", "approved", "approved_date"];
    body["items"] = (0..)
        .zip(fields)
        .map(|(i, k)| json!({"kind": "field", "at": {"x": 28 * i, "y": 2, "w": 26, "h": 8}, "bind": format!("revision:{k}"), "draw": {"size": 2.5}}))
        .collect();
    f.h.run("titleblock", json!({"id": id, "body": body})).unwrap();
    f.h.run("setdefault", json!({"key": "print.frame.style", "level": "project", "value": id})).unwrap();
    f.h.run("setdefault", json!({"key": "print.date_format", "level": "project", "value": "dmy"})).unwrap();
    // The block's texts, from left to right (the zones' names are one character).
    let shown = |doc: &ecad_model::Document, page| {
        let input = ecad_engine::pages::frame::FrameInput::of(doc, page, &ecad_model::document::book::Book::of(doc));
        let mut texts: Vec<(f64, String)> = ecad_engine::pages::frame::parts(&input)
            .into_iter()
            .filter_map(|p| match p.kind {
                ecad_canvas::doc::EntityKind::Text(t) if t.value.chars().count() > 1 => Some((t.align_pt.unwrap_or(t.insert).x, t.value)),
                _ => None,
            })
            .collect();
        texts.sort_by(|a, b| a.0.total_cmp(&b.0));
        texts.into_iter().map(|t| t.1).collect::<Vec<_>>()
    };
    let signed = json!({"drawn": "CVA", "checked": "JB", "fields": {"drawn_date": "2026-11-10", "checked_date": "2026-11-11"}});
    f.h.run("revision", signed).unwrap();
    f.h.run("release", json!({"accept": "errors", "provisional": "issue"})).unwrap();
    let b = ["CVA", "10/11/2026", "JB", "11/11/2026"];
    assert_eq!(shown(&f.h.doc(), f.supply), b, "a name and a date left blank print nothing");
    let v = manifest(&folder(&f, "B"));
    assert_eq!((&v["checked_date"], &v["approved"]), (&json!("2026-11-11"), &json!("")));
    // The next one with nobody named.
    f.h.run("revision", json!({"description": "Lamp added"})).unwrap();
    f.h.run("release", json!({"accept": "errors", "provisional": "issue"})).unwrap();
    assert!(shown(&f.h.doc(), f.supply).is_empty(), "nobody named, and nothing stopped it");
    let then = f.h.p(|p| ecad_engine::history::points::issued_state(p, ecad_model::Rev { stage: 0, n: 2 }).unwrap().2);
    assert_eq!(shown(&then, f.supply), b, "Rev B written again prints its own");
}

/// Errors stop a release until accepted, with the way out; accepted, the manifest and `checks.csv`
/// say so.
#[test]
fn errors_need_release_anyway() {
    let mut f = fixture("err");
    f.h.run("place", json!({"symbol": "continuation", "at": [300, 100], "name": "24V"})).unwrap();
    f.h.run("place", json!({"symbol": "continuation", "at": [300, 140], "rotation": 180, "name": "0V"})).unwrap();
    f.h.run("wire", json!({"points": [[300, 100], [300, 140]]})).unwrap();
    let head = f.h.head();
    let v = f.h.run("prerelease", json!({})).unwrap();
    assert_eq!(v["errors"], 1, "{v}");
    let e = f.h.run("release", json!({})).unwrap_err();
    assert!(e.starts_with("1 error is open (Net joins two potentials, "), "{e}");
    assert!(e.ends_with("Fix it, or give accept: \"errors\" to release with it; checks.csv lists it."), "{e}");
    assert_eq!(f.h.head(), head, "nothing issued");
    assert!(!f.dir.join("release").exists(), "nothing written");
    let v = f.h.run("release", json!({"accept": "errors"})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("1 error and "), "{v}");
    let out = folder(&f, "B");
    assert_eq!(manifest(&out)["checks"]["accepted_errors"], true);
    let checks = std::fs::read_to_string(out.join("D-1001 Rev B checks.csv")).unwrap();
    assert!(checks.contains("error,Errors,Net joins two potentials,") && checks.contains(",yes,,\r\n"), "{checks}");
}

/// Provisional items refuse a release without a choice, with both ways forward;
/// `"finalise"` records Finalise numbering, then the issue; `"issue"` only the issue.
#[test]
fn provisional_items_need_a_release_choice() {
    for way in ["finalise", "issue"] {
        let mut f = fixture(&format!("prov-{way}"));
        f.h.run("numbering", json!({"provisional": true})).unwrap();
        f.h.run("place", json!({"symbol": "coil", "at": [250, 150]})).unwrap();
        let pre = f.h.run("prerelease", json!({})).unwrap();
        assert!(pre["provisional"].as_u64().unwrap() >= 1, "{pre}");
        let refusal = pre["refusal"].as_str().unwrap().to_string();
        assert!(refusal.contains("Give provisional: \"finalise\""), "{refusal}");
        let head = f.h.head();
        let e = f.h.run("release", json!({})).unwrap_err();
        assert_eq!(e, refusal);
        assert_eq!(f.h.head(), head, "nothing recorded");
        // `"finalise"` records Finalise and the issue as one transaction.
        let v = f.h.s.execute("release", &json!({"provisional": way})).unwrap();
        let log: Vec<String> = f.h.p(|p| p.ledger.log().iter().skip(head as usize).map(|t| t.label.to_string()).collect());
        match way {
            "finalise" => {
                assert_eq!(log, ["Issue Rev B"], "{v}");
                assert_eq!(v["transactions"], json!([head + 1]));
            }
            _ => {
                assert_eq!(log, ["Issue Rev B"], "{v}");
                assert!(v["message"].as_str().unwrap().contains("issued)"), "{v}");
            }
        }
    }
}

/// A failure injected at each step. Before the issue (staging, the issue itself): nothing recorded,
/// nothing on disk. After it (save, manifest, rename): the issue stays, the
/// message says how to finish, and releasing the issued revision again finishes the folder.
#[test]
fn a_failure_at_each_step_leaves_nothing_half_done() {
    for step in [Step::Partial, Step::Issue, Step::Save, Step::Manifest, Step::Rename] {
        let mut f = fixture(&format!("fail-{step:?}"));
        let out = folder(&f, "B");
        let head = f.h.head();
        f.h.cfg(|p| p.faults.fail_release_at = Some(step));
        let r = f.h.run("release", json!({}));
        match step {
            Step::Partial | Step::Issue => {
                let e = r.unwrap_err();
                assert!(e.contains("injected failure"), "{step:?}: {e}");
                if step == Step::Partial {
                    assert!(e.starts_with("Release stopped: ") && e.contains("Nothing was issued or written."), "{e}");
                }
                assert_eq!(f.h.head(), head, "{step:?}: nothing issued");
                assert!(!out.exists() && !release::partial_of(&out).exists(), "{step:?}: nothing on disk");
            }
            Step::Save => {
                let v = r.unwrap();
                assert_eq!(f.h.head(), head + 1, "issued");
                assert_eq!(v["saved"], false);
                assert_eq!(v["finished"], true, "the folder is still finished");
                assert!(v["message"].as_str().unwrap().contains("The project's file could not be written: "), "{v}");
                assert!(v["message"].as_str().unwrap().contains("Rev B is kept in the recovery journal until it can."), "{v}");
                assert!(f.h.p(|p| p.unsaved()));
                assert!(out.join("release.json").exists());
            }
            // Only an existing folder's Add missing copies; `a_failure_while_landing_says_what_was_copied_or_moved` covers it.
            Step::Copy => unreachable!("not in this list"),
            Step::Manifest | Step::Rename => {
                let v = r.unwrap();
                assert_eq!(f.h.head(), head + 1, "{step:?}: the issue stays");
                assert_eq!(v["saved"], true);
                assert_eq!(v["finished"], false);
                let m = v["message"].as_str().unwrap();
                assert!(m.contains("Rev B is issued, but its folder could not be finished (injected failure"), "{m}");
                assert!(m.contains("release Rev B again to write the folder."), "{m}");
                assert!(!out.exists());
                assert!(release::partial_of(&out).exists(), "the staged files are kept");
                // Releasing Rev B again writes it from its issued state, recording nothing.
                let head = f.h.head();
                let v = f.h.run("release", json!({"rev": "B"})).unwrap();
                assert_eq!(f.h.head(), head);
                assert_eq!(v["transactions"], json!([]));
                assert!(out.join("release.json").exists() && !release::partial_of(&out).exists());
            }
        }
    }
}

/// A folder named like the staging folder but not made by a release is never cleared: the
/// release stops before the issue and says what to do.
#[test]
fn a_foreign_partial_folder_is_never_deleted() {
    let mut f = fixture("foreign");
    let partial = release::partial_of(&folder(&f, "B"));
    std::fs::create_dir_all(&partial).unwrap();
    std::fs::write(partial.join("mine.txt"), "keep me").unwrap();
    let head = f.h.head();
    let e = f.h.run("release", json!({})).unwrap_err();
    assert!(e.contains("exists and was not made by a release; move it, or choose another folder"), "{e}");
    assert!(e.contains("Nothing was issued or written."), "{e}");
    assert_eq!(f.h.head(), head);
    assert_eq!(std::fs::read_to_string(partial.join("mine.txt")).unwrap(), "keep me");
}

/// Writing an issued revision's folder records nothing and gives the same files; an existing folder
/// is never overwritten silently.
#[test]
fn an_issued_revision_is_written_again_and_existing_folders_are_kept() {
    let mut f = fixture("again");
    // Rev A was issued without a folder: write it now, read-only.
    f.h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::Unavailable);
    let e = f.h.run("release", json!({})).unwrap_err();
    assert!(e.starts_with("The project is read-only") && e.contains("give rev"), "{e}");
    let head = f.h.head();
    let v = f.h.run("release", json!({"rev": "A"})).unwrap();
    assert_eq!(f.h.head(), head, "nothing recorded");
    let a = folder(&f, "A");
    assert_eq!(v["folder"], json!(a.to_string_lossy()));
    assert!(v["message"].as_str().unwrap().ends_with("(written again; nothing recorded)."), "{v}");
    let before: Vec<(String, Vec<u8>)> =
        names(&a).into_iter().filter(|n| n != "release.json").map(|n| (n.clone(), std::fs::read(a.join(&n)).unwrap())).collect();
    assert!(before.iter().any(|(n, _)| n == "D-1001 Rev A.pdf"));
    // The same again: refused before anything is written, with the compare and the ways on.
    let e = f.h.run("release", json!({"rev": "A"})).unwrap_err();
    assert!(e.contains("exists (7 files the same)"), "{e}");
    assert!(e.contains("Give existing: \"add-missing\", \"replace\""), "{e}");
    assert!(!release::partial_of(&a).exists());
    // Keep both: `Rev A (2)`, byte-equal (the PDF too: the writer embeds no time).
    let v = f.h.run("release", json!({"rev": "A", "existing": "keep-both"})).unwrap();
    let a2 = f.dir.join("release").join("Rev A (2)");
    assert_eq!(v["folder"], json!(a2.to_string_lossy()));
    assert_eq!(v["compare"]["same"].as_array().unwrap().len(), 7, "{v}");
    for (n, bytes) in &before {
        assert_eq!(&std::fs::read(a2.join(n)).unwrap(), bytes, "{n}");
    }
    // Replace: the old folder is moved to release/replaced, nothing deleted.
    let v = f.h.run("release", json!({"rev": "A", "existing": "replace"})).unwrap();
    assert_eq!(v["folder"], json!(a.to_string_lossy()));
    let replaced = names(&f.dir.join("release").join("replaced"));
    assert_eq!(replaced.len(), 1);
    assert!(replaced[0].starts_with("Rev A 20"), "{replaced:?}");
    // Add missing: a file lost from the folder (and its manifest row) is put back.
    let lost = "D-1001 Rev A wires.csv";
    std::fs::remove_file(a.join(lost)).unwrap();
    let mut m = manifest(&a);
    m["files"].as_array_mut().unwrap().retain(|x| x["name"] != lost);
    std::fs::write(a.join("release.json"), serde_json::to_vec(&m).unwrap()).unwrap();
    let v = f.h.run("release", json!({"rev": "A", "existing": "add-missing"})).unwrap();
    assert_eq!(v["compare"]["new"], json!([lost]), "{v}");
    assert!(a.join(lost).exists());
    assert!(manifest(&a)["files"].as_array().unwrap().iter().any(|x| x["name"] == lost));
    // The pending revision cannot be named as `rev`.
    let e = f.h.run("release", json!({"rev": "B"})).unwrap_err();
    assert_eq!(e, "Rev B is not issued yet; release without `rev` to issue it and write its folder.");
    assert_eq!(f.h.head(), head, "nothing recorded by any of it");
}

/// Nothing changed since the last issue is a warning, never a refusal.
#[test]
fn nothing_changed_since_the_last_issue_is_a_warning() {
    let mut f = fixture("same");
    let v = f.h.run("prerelease", json!({})).unwrap();
    assert_eq!(v["warning"], "Nothing has changed since Rev A.");
    f.h.run("wire", json!({"points": [[60, 40], [120, 40]]})).unwrap();
    assert!(f.h.run("prerelease", json!({})).unwrap().get("warning").is_none());
}

/// Reopen Revision and the History point of a revision show it as issued:
/// the title block's Rev box reads that revision, not the one before.
#[test]
fn reopening_a_revision_shows_it_in_its_title_block() {
    let mut f = fixture("reopen");
    f.h.run("issuerevision", json!({})).unwrap();
    f.h.wire_pp(&[(60.0, 40.0), (120.0, 40.0)]).unwrap();
    for (cmd, params) in [("openrevision", json!({"rev": "B"})), ("showpoint", json!({"revision": "B"}))] {
        f.h.run(cmd, params).unwrap();
        let doc = f.h.p(|p| p.display.revision_view.as_ref().unwrap().doc.clone());
        let shown = ecad_electrical::releases::revisions::issued(&doc);
        assert_eq!(shown.iter().map(|r| r.rev().to_string()).collect::<Vec<_>>(), ["B", "A"], "{cmd}");
        assert_eq!(doc.wires().len() + 1, f.h.doc().wires().len(), "{cmd}: as it was");
        let frame = ecad_engine::pages::frame::FrameInput::of(&doc, f.supply, &ecad_model::document::book::Book::of(&doc));
        assert_eq!(frame.rev, "B", "{cmd}");
        assert_eq!(frame.revisions.first().map(|r| r[0].as_str()), Some("B"), "{cmd}");
        f.h.run("closerevision", json!({})).unwrap();
    }
    let _ = f.c1;
}

/// A hostile or odd `released` value (`""`, `"."`, `"release"`, `".."`, an absolute folder
/// that no release wrote) is never used as the folder: re-writing falls back to
/// `release/Rev A`, so Replace and Keep both can never move or write beside the project's own
/// folder or a foreign one. A `folder` that is the project's folder, holds it or lies above it is
/// refused before anything is written.
#[test]
fn a_release_never_lands_on_the_project_or_a_foreign_folder() {
    let mut f = fixture("land");
    let foreign_folder = tmp("land-foreign");
    let foreign = foreign_folder.path();
    std::fs::write(foreign.join("keep.txt"), "mine").unwrap();
    let project_file = f.dir.join("demo.ecadproj");
    std::fs::write(&project_file, "stands in for the project file").unwrap();
    let foreign_text = foreign.to_string_lossy().into_owned();
    let head = f.h.head();
    for (i, v) in ["", ".", "release", "..", "release/replaced", foreign_text.as_str()].into_iter().enumerate() {
        // Write `released` past the commands, as a hostile file could hold it.
        f.h.cfg(|p| {
            let doc = p.ledger.document();
            let after = ecad_electrical::releases::revisions::with_field(doc.project(), 1, "released", Some(v)).unwrap();
            let ops: Vec<Op> = ecad_electrical::releases::revisions::modify(doc.project(), after).into_iter().collect();
            if !ops.is_empty() {
                p.ledger.commit(ecad_model::Author::User, "hostile", ops).unwrap();
            }
        });
        let pre = f.h.run("prerelease", json!({"rev": "A"})).unwrap();
        assert_eq!(pre["folder"], json!(folder(&f, "A").to_string_lossy()), "{v:?}");
        let r = f.h.run("release", json!({"rev": "A", "existing": if i == 0 { "keep-both" } else { "replace" }}));
        let r = r.unwrap_or_else(|e| panic!("{v:?}: {e}"));
        assert_eq!(r["folder"].as_str().map(|s| s.contains("Rev A")), Some(true), "{v:?}: {r}");
        assert_eq!(std::fs::read_to_string(&project_file).unwrap(), "stands in for the project file", "{v:?}");
        assert_eq!(std::fs::read_to_string(foreign.join("keep.txt")).unwrap(), "mine", "{v:?}");
        assert!(!foreign.join("release.json").exists(), "{v:?}");
    }
    // `folder` naming the project's folder, a folder above it, or release/ itself: refused.
    let above = f.dir.parent().unwrap().to_string_lossy().into_owned();
    for (folder_arg, existing) in
        [(".", "replace"), ("", "replace"), (above.as_str(), "replace"), ("release", "keep-both"), ("release/replaced", "replace")]
    {
        if folder_arg.is_empty() {
            continue; // empty means the default folder
        }
        for rev in [Some("A"), None] {
            let mut params = json!({"folder": folder_arg, "existing": existing});
            if let Some(r) = rev {
                params["rev"] = json!(r);
            }
            let heads = f.h.head();
            let e = f.h.run("release", params).unwrap_err();
            assert!(e.contains("cannot be a release folder"), "{folder_arg:?}: {e}");
            assert_eq!(f.h.head(), heads, "nothing recorded");
        }
        assert_eq!(std::fs::read_to_string(&project_file).unwrap(), "stands in for the project file");
    }
    assert!(f.h.head() >= head);
}

/// With Finalise chosen, the Release anyway gate looks at the rows the folder ships,
/// those after Finalise. Two cables holding one provisional tag are an error before
/// Finalise and none after: the release goes on without `accept`, and `checks.csv` has no error.
#[test]
fn with_finalise_the_errors_gate_reads_the_finalised_rows() {
    let mut f = fixture("gate");
    for y in [30.0, 35.0] {
        f.h.run("wire", json!({"points": [[60.0, y], [120.0, y]]})).unwrap();
    }
    let c2: CableId = id(&f.h.run("cableslash", json!({"from": [88, 27], "to": [92, 38]})).unwrap(), "cable");
    not_used(&mut f.h, c2, &["1", "2"]);
    let c1 = f.c1;
    // Both hold the provisional `-W?1`, as a hostile file could.
    f.h.cfg(|p| {
        let doc = p.ledger.document();
        let ops: Vec<Op> = [c1, c2]
            .iter()
            .map(|k| {
                let before = doc.cables()[k].clone();
                let mut after = before.clone();
                after.tag = ecad_model::naming::tag::TagSlot::of_text(Some("-W1"), ecad_model::naming::tag::TagState::Provisional);
                Op::ModifyCable { id: *k, before, after }
            })
            .collect();
        p.ledger.commit(ecad_model::Author::User, "shared provisional tag", ops).unwrap();
    });
    // The shortcut drew nothing: undo and redo it so the page shows the cables' tags as they now are.
    f.h.run("undo", json!({})).unwrap();
    f.h.run("redo", json!({})).unwrap();
    let pre = f.h.run("prerelease", json!({})).unwrap();
    assert!(pre["errors"].as_u64().unwrap() >= 1, "an error before Finalise: {pre}");
    let head = f.h.head();
    let v = f.h.s.execute("release", &json!({"provisional": "finalise"})).unwrap();
    assert_eq!(v["transactions"], json!([head + 1]), "{v}");
    let checks = std::fs::read_to_string(folder(&f, "B").join("D-1001 Rev B checks.csv")).unwrap();
    assert!(!checks.contains("\r\nerror,"), "{checks}");
    assert_eq!(manifest(&folder(&f, "B"))["checks"]["errors"], 0);
}

/// The badge's counts are kept by the update map, never recounted: after each edit
/// they equal a count of the rows; an edit that changes no row (a page renamed, the
/// project's title) moves neither `Checks::changed`, the report models' check key nor the
/// Release dialog's key, so nothing is recounted or rebuilt.
#[test]
fn the_badge_counts_are_kept_and_an_unrelated_edit_changes_none() {
    let mut f = fixture("badge");
    let counted = |h: &mut H| {
        h.cfg(|p| {
            p.checks();
            let tally = |rows: &[ecad_electrical::checks::Check]| {
                let n = |s| rows.iter().filter(|c| c.severity() == s).count();
                use ecad_electrical::checks::Severity::*;
                (n(Error), n(Warning), n(Note))
            };
            let rows: Vec<_> = p.kept_checks().unwrap().rows().cloned().collect();
            (p.kept_checks().unwrap().counts(), tally(&rows))
        })
    };
    let edits = [
        ("wire", json!({"points": [[60, 60], [120, 60]]})),
        ("place", json!({"symbol": "coil", "at": [250, 150]})),
        ("place", json!({"symbol": "continuation", "at": [300, 100], "name": "24V"})),
        ("place", json!({"symbol": "continuation", "at": [300, 140], "rotation": 180, "name": "0V"})),
        ("wire", json!({"points": [[300, 100], [300, 140]]})),
        ("projectprops", json!({"location": "+CP1"})),
    ];
    for (cmd, params) in edits {
        f.h.run(cmd, params.clone()).unwrap();
        let (kept, rows) = counted(&mut f.h);
        assert_eq!(kept, rows, "{cmd} {params}");
    }
    f.h.cmdline("u");
    let (kept, rows) = counted(&mut f.h);
    assert_eq!(kept, rows, "after undo");
    assert!(kept.0 + kept.1 > 0, "something to count: {kept:?}");
    // Unrelated edits: nothing changes in the rows, so nothing is recounted or rebuilt.
    let key = |h: &mut H| {
        h.cfg(|p| {
            p.checks();
            (p.kept_checks().unwrap().changed, release::dialog_key(p, false))
        })
    };
    let before = key(&mut f.h);
    let page = f.supply;
    f.h.run("renamepage", json!({"page": page.hex(), "title": "Supply renamed"})).unwrap();
    f.h.run("projectprops", json!({"title": "Another title"})).unwrap();
    assert_eq!(key(&mut f.h), before, "an unrelated edit");
    // A related one does.
    f.h.run("wire", json!({"points": [[60, 80], [120, 80]]})).unwrap();
    assert_ne!(key(&mut f.h).0, before.0, "a loose wire is a new row");
}

/// With a terminal strip and a cable, the folder holds the terminal plan and the cable schedule,
/// their columns named by their JSON keys; a spare core has no `from`.
#[test]
fn a_release_writes_the_terminal_block_plan_and_cable_schedule() {
    let mut f = fixture("strips");
    f.h.run("terminalblocks", json!({"from": [70, -2], "to": [70, 12]})).unwrap();
    f.h.run("setprop", json!({"cable": f.c1.hex(), "key": "cores", "value": "4G"})).unwrap();
    // The spare core is a spare by tick.
    not_used(&mut f.h, f.c1, &["GNYE"]);
    let pre = f.h.run("prerelease", json!({})).unwrap();
    // Left out: the connector plan (no connectors), the PLC lists (no PLC slots) and the wire types (every wire is a cable's core).
    let left_out: Vec<&str> = pre["not_included"].as_array().unwrap().iter().map(|x| x["slot"].as_str().unwrap()).collect();
    assert_eq!(left_out, ["wire-types", "connector-plan", "plc-nodes", "io-list", "io-test"], "{pre}");
    let v = f.h.run("release", json!({})).unwrap();
    let out = folder(&f, "B");
    assert!(v["message"].as_str().unwrap().contains("7 lists"), "{v}");
    let read = |name: &str| std::fs::read_to_string(out.join(format!("D-1001 Rev B {name}.csv"))).unwrap();
    let plan = read("terminal plan");
    let mut lines = plan.lines();
    assert_eq!(
        lines.next().unwrap().trim_start_matches('\u{feff}'),
        "Strip,Location,Offer,Terminal,Terminal type,State,Clamp 1 target,Clamp 1 cable,Clamp 1 core,Clamp 1 wire,Bridges,Clamp 2 wire,Clamp 2 cable,Clamp 2 core,Clamp 2 target,Place,Row,Accessory,Accessory at,Manufacturer,Manufacturer Part No,Marker,Jumper bars"
    );
    assert_eq!(lines.count(), 3, "{plan}");
    let schedule = read("cable schedule");
    let rows: Vec<&str> = schedule.lines().collect();
    assert_eq!(rows[0].trim_start_matches('\u{feff}'), "Cable,Cable type,Cores offered,Core,State,Wire number,From,To");
    assert_eq!(rows.len(), 1 + 4, "{schedule}");
    let spare = rows.iter().find(|r| r.contains(",spare,")).unwrap();
    assert!(spare.ends_with("spare,,,"), "a spare core: no wire, from or to: {spare}");
}

/// With a connector, the folder holds the connector plan with a line for each pin, as its page lists them.
#[test]
fn a_release_writes_the_connector_plan() {
    let mut f = fixture("connectors");
    let v = f.h.run("connector", json!({"halves": "both", "family": "plain", "pins": 4, "names": "numbers", "layout": "row", "at": [250, 150]}));
    let device = v.unwrap()["device"].clone();
    f.h.run("setprop", json!({"device": device, "key": "tag", "value": "X10"})).unwrap();
    f.h.run("release", json!({})).unwrap();
    let plan = std::fs::read_to_string(folder(&f, "B").join("D-1001 Rev B connector plan.csv")).unwrap();
    let rows: Vec<&str> = plan.lines().collect();
    assert!(rows[0].contains("Socket: from") && rows[0].contains(",Pin,") && rows[0].contains("Plug: to"), "{plan}");
    for pin in 1..=4 {
        assert_eq!(rows.iter().filter(|r| r.contains(&format!("-X10:{pin}"))).count(), 1, "{plan}");
    }
}

/// A landing that stops part way says what it already copied or moved, and where; "Nothing was
/// written" only when nothing was.
#[test]
fn a_failure_while_landing_says_what_was_copied_or_moved() {
    let mut f = fixture("landing");
    let a = folder(&f, "A");
    // Before anything lands (the manifest, or the rename into a new folder): nothing written.
    for step in [Step::Manifest, Step::Rename] {
        f.h.cfg(|p| p.faults.fail_release_at = Some(step));
        let e = f.h.run("release", json!({"rev": "A"})).unwrap_err();
        assert!(e.starts_with("Rev A's folder was not written: injected failure"), "{step:?}: {e}");
        assert!(e.contains("Nothing was written."), "{step:?}: {e}");
        assert!(!a.exists() && !release::partial_of(&a).exists(), "{step:?}");
    }
    f.h.run("release", json!({"rev": "A"})).unwrap();
    // Replace, stopped after the old folder is moved aside: says where it went.
    f.h.cfg(|p| p.faults.fail_release_at = Some(Step::Rename));
    let e = f.h.run("release", json!({"rev": "A", "existing": "replace"})).unwrap_err();
    let replaced = names(&f.dir.join("release").join("replaced"));
    assert_eq!(replaced.len(), 1);
    let to = f.dir.join("release").join("replaced").join(&replaced[0]);
    assert!(e.starts_with("Rev A's folder was not finished: injected failure"), "{e}");
    assert!(e.contains(&format!("The old folder {} was moved to {}.", a.display(), to.display())), "{e}");
    assert!(!e.contains("Nothing was written"), "{e}");
    assert!(!a.exists() && to.join("release.json").exists());
    // Add missing, stopped after the copy: names the file, the folder and the manifest.
    f.h.run("release", json!({"rev": "A"})).unwrap();
    let lost = "D-1001 Rev A wires.csv";
    std::fs::remove_file(a.join(lost)).unwrap();
    let mut m = manifest(&a);
    m["files"].as_array_mut().unwrap().retain(|x| x["name"] != lost);
    std::fs::write(a.join("release.json"), serde_json::to_vec(&m).unwrap()).unwrap();
    f.h.cfg(|p| p.faults.fail_release_at = Some(Step::Copy));
    let e = f.h.run("release", json!({"rev": "A", "existing": "add-missing"})).unwrap_err();
    assert!(e.starts_with("Rev A's folder was not finished: injected failure"), "{e}");
    assert!(e.contains(&format!("The missing file was copied into {} ({lost}), and its release.json does not list it yet.", a.display())), "{e}");
    assert!(!e.contains("Nothing was written"), "{e}");
    assert!(a.join(lost).exists() && !manifest(&a)["files"].as_array().unwrap().iter().any(|x| x["name"] == lost));
    // Add missing again finishes it.
    f.h.run("release", json!({"rev": "A", "existing": "add-missing"})).unwrap();
    assert!(manifest(&a)["files"].as_array().unwrap().iter().any(|x| x["name"] == lost));
    // The pending revision, replacing a folder: the issue stays, and the message says where the
    // old folder went as well as where the staged files are.
    let b = folder(&f, "B");
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(b.join("old.txt"), "old").unwrap();
    f.h.cfg(|p| p.faults.fail_release_at = Some(Step::Rename));
    let v = f.h.run("release", json!({"existing": "replace"})).unwrap();
    assert_eq!(v["finished"], false);
    let m = v["message"].as_str().unwrap();
    let moved: Vec<String> = names(&f.dir.join("release").join("replaced")).into_iter().filter(|n| n.starts_with("Rev B")).collect();
    assert_eq!(moved.len(), 1, "{moved:?}");
    let to = f.dir.join("release").join("replaced").join(&moved[0]);
    assert!(m.contains("Rev B is issued, but its folder could not be finished (injected failure at Rename)."), "{m}");
    assert!(m.contains(&format!("The old folder {} was moved to {}.", b.display(), to.display())), "{m}");
    assert!(m.contains(&format!("The files are in {}", release::partial_of(&b).display())), "{m}");
    assert!(to.join("old.txt").exists() && release::partial_of(&b).exists());
}

fn tmp_json(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ecad-t027-{name}-{}", ecad_store::disk::unique()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The release fixture, saved for real (`Persistence::File`) as `<dir>/demo.ecadproj`: three loose wires,
/// cable C1 with an orphan reference end, drawing number `D-1001`, Rev A issued,
/// Rev B pending.
fn project_in(dir: &Path, drawing_number: &str) -> (H, String) {
    let mut h = H::new(0x0E27_0001);
    for y in [0.0, 5.0, 10.0] {
        h.run("wire", json!({"points": [[60.0, y], [120.0, y]]})).unwrap();
    }
    let c1 = h.run("cableslash", json!({"from": [88, -3], "to": [92, 18], "tag": "C1"})).unwrap()["cable"].clone();
    // The fixture's cores run over loose wires on purpose; ticked Not used, they are no open-core
    // errors, and the release gate reads only this fixture's own.
    for l in ["1", "2", "3"] {
        h.run("setprop", json!({"cable": c1, "key": format!("unused.{l}"), "value": "yes"})).unwrap();
    }
    h.run("addreference", json!({"cable": c1, "direction": "to", "at": [120, 5]})).unwrap();
    h.run("projectprops", json!({"title": "Pump panel", "drawing_number": drawing_number, "rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    h.run("issuerevision", json!({"date": "2026-11-01"})).unwrap();
    h.run("revision", json!({"description": "Terminals added", "drawn": "CVA", "date": "2026-11-12"})).unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("demo.ecadproj").to_string_lossy().into_owned();
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    (h, path)
}

fn rel(dir: &Path, rev: &str) -> PathBuf {
    dir.join("release").join(format!("Rev {rev}"))
}

/// SHA-256 of a file by the operating system's own tool, not the crate's code. The tool gets a
/// copy at a short path (certutil cannot open paths past 260 characters).
fn os_sha256(long: &Path) -> String {
    let short = std::env::temp_dir().join(format!("ecad-t027-hash-{}", ecad_store::disk::unique()));
    std::fs::copy(long, &short).unwrap();
    let file = short.as_path();
    #[cfg(windows)]
    let out = std::process::Command::new("certutil").arg("-hashfile").arg(file).arg("SHA256").output().unwrap();
    #[cfg(not(windows))]
    let out = std::process::Command::new("sha256sum").arg(file).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let hex: Vec<String> = text
        .lines()
        .flat_map(|l| l.split_whitespace())
        .map(|w| w.to_ascii_lowercase())
        .filter(|w| w.len() == 64 && w.chars().all(|c| c.is_ascii_hexdigit()))
        .collect();
    let _ = std::fs::remove_file(&short);
    assert_eq!(hex.len(), 1, "{text}");
    hex[0].clone()
}

/// Every file of the manifest is in the folder with the OS tool's hash and its size, and every
/// file in the folder (bar the manifest) is in the manifest.
fn hashes_match(out: &Path) {
    let m = manifest(out);
    let listed: Vec<String> = m["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_string()).collect();
    let mut on_disk = names(out);
    on_disk.retain(|n| n != "release.json");
    let mut l = listed.clone();
    l.sort();
    assert_eq!(l, on_disk, "manifest lists exactly the folder's files");
    for f in m["files"].as_array().unwrap() {
        let p = out.join(f["name"].as_str().unwrap());
        assert_eq!(f["sha256"].as_str().unwrap(), os_sha256(&p), "{f}");
        assert_eq!(f["bytes"].as_u64().unwrap(), std::fs::metadata(&p).unwrap().len(), "{f}");
    }
}

fn provisional(h: &mut H) {
    h.run("numbering", json!({"provisional": true})).unwrap();
    for x in [250, 300] {
        let c = h.run("place", json!({"symbol": "coil", "at": [x, 150]})).unwrap();
        // Bought, so the BOM lists it.
        h.run("partset", json!({"device": c["device"], "manufacturer_part_no": "CT-1"})).unwrap();
    }
}

fn labels_since(h: &mut H, head: u64) -> Vec<String> {
    h.p(|p| p.ledger.log().iter().skip(head as usize).map(|t| t.label.to_string()).collect())
}

// ---------------------------------------------------------------- folder, hashes, checks.csv

/// The six files, every hash equal to the OS tool's; `checks.csv` has one row per
/// pre-release check row (all groups, no row limit) and the manifest's counts agree.
#[test]
fn hashes_match_an_independent_sha256_and_checks_csv_matches_prerelease() {
    let dir = tmp_json("hash");
    let (mut h, _) = project_in(&dir, "D-1001");
    let pre = h.run("prerelease", json!({"limit": 2000})).unwrap();
    let total: u64 = pre["groups"].as_array().unwrap().iter().map(|g| g["count"].as_u64().unwrap()).sum();
    let sum = pre["errors"].as_u64().unwrap() + pre["warnings"].as_u64().unwrap() + pre["notes"].as_u64().unwrap();
    assert_eq!(total, sum, "{pre}");
    let rows_shown: usize = pre["groups"].as_array().unwrap().iter().map(|g| g["rows"].as_array().unwrap().len()).sum();
    assert_eq!(rows_shown as u64, total, "limit 2000 shows every row: {pre}");
    h.run("release", json!({})).unwrap();
    let out = rel(&dir, "B");
    assert_eq!(
        names(&out),
        [
            "D-1001 Rev B BOM.csv",
            "D-1001 Rev B cable schedule.csv",
            "D-1001 Rev B cables.csv",
            "D-1001 Rev B checks.csv",
            "D-1001 Rev B lists.xlsx",
            "D-1001 Rev B wires.csv",
            "D-1001 Rev B.pdf",
            "release.json"
        ]
    );
    hashes_match(&out);
    let csv = std::fs::read_to_string(out.join("D-1001 Rev B checks.csv")).unwrap();
    assert!(csv.starts_with('\u{feff}') && csv.contains("\r\n"), "UTF-8 BOM, CRLF");
    let lines = csv.trim_end_matches("\r\n").split("\r\n").count() as u64 - 1;
    assert_eq!(lines, total, "{csv}");
    let m = manifest(&out);
    assert_eq!(m["checks"]["errors"], pre["errors"]);
    assert_eq!(m["checks"]["warnings"], pre["warnings"]);
    assert_eq!(m["checks"]["notes"], pre["notes"]);
    let checks_file = m["files"].as_array().unwrap().iter().find(|f| f["kind"] == "checks").unwrap().clone();
    assert_eq!(checks_file["rows"].as_u64(), Some(total), "{checks_file}");
    // A saved v2 file: the manifest carries the issue's chain value.
    assert!(m["issued"]["chain"].as_str().is_some_and(|c| c.len() == 64), "{m}");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- real failures

/// Folder not writable: `release` sits where a file is, so the folder cannot
/// be made. Refused before the issue; the project and the disk are as before.
#[test]
fn an_unwritable_folder_refuses_before_the_issue() {
    let dir = tmp_json("nowrite");
    let (mut h, _) = project_in(&dir, "D-1001");
    std::fs::write(dir.join("release"), b"a file, not a folder").unwrap();
    let head = h.head();
    let e = h.run("release", json!({})).unwrap_err();
    assert!(e.starts_with("Release stopped: ") && e.contains("Nothing was issued or written."), "{e}");
    assert_eq!(h.head(), head);
    assert!(!h.p(|p| p.unsaved()));
    let mut left = names(&dir);
    left.retain(|n| !n.ends_with(".lock"));
    assert_eq!(left, ["demo.ecadproj", "release"]);
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `.partial` left by a crashed release (it carries the staging mark) is cleared by the
/// next release; nothing of it reaches the folder.
#[test]
fn a_partial_left_by_a_crash_is_cleared_by_the_next_release() {
    let dir = tmp_json("crash");
    let (mut h, _) = project_in(&dir, "D-1001");
    let out = rel(&dir, "B");
    let partial = release::partial_of(&out);
    std::fs::create_dir_all(&partial).unwrap();
    std::fs::write(partial.join(release::STAGING_MARK), b"").unwrap();
    std::fs::write(partial.join("D-1001 Rev B.pdf"), b"half a pdf").unwrap();
    std::fs::write(partial.join("stray.tmp"), b"x").unwrap();
    h.run("release", json!({})).unwrap();
    assert!(!partial.exists());
    assert!(!out.join("stray.tmp").exists());
    assert!(!out.join(release::STAGING_MARK).exists(), "the staging mark does not reach the folder");
    hashes_match(&out);
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A save failure with a real file: the project file has the read-only attribute. Either the
/// release is refused up front with nothing recorded, or (as on Windows, where the save still
/// succeeds) the folder is finished; a failed write keeps the issue and says so.
#[test]
// Clears the attribute this test set on its own temporary file, so the folder can be removed.
#[allow(clippy::permissions_set_readonly_false)]
fn a_real_save_failure_keeps_the_issue_and_finishes_the_folder() {
    let dir = tmp_json("ro");
    let (mut h, path) = project_in(&dir, "D-1001");
    let mut perm = std::fs::metadata(&path).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&path, perm.clone()).unwrap();
    let head = h.head();
    let r = h.run("release", json!({}));
    perm.set_readonly(false);
    std::fs::set_permissions(&path, perm).unwrap();
    let v = match r {
        Ok(v) => v,
        // A refusal up front (the file is read-only) is a way out too, if nothing was recorded.
        Err(e) => {
            eprintln!("read-only file: refused up front: {e}");
            assert_eq!(h.head(), head, "{e}");
            assert!(!dir.join("release").exists(), "{e}");
            drop(h);
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
    };
    eprintln!("read-only file: saved {} finished {}: {}", v["saved"], v["finished"], v["message"]);
    assert_eq!(h.head(), head + 1, "{v}");
    if v["saved"] == false {
        assert!(v["message"].as_str().unwrap().contains("Rev B is kept in the recovery journal until it can."), "{v}");
        assert!(h.p(|p| p.unsaved()));
    }
    assert_eq!(v["finished"], true, "{v}");
    hashes_match(&rel(&dir, "B"));
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- the provisional-items choice

/// `release` with Finalise records Finalise and the issue as ONE transaction (one history
/// entry), and one undo takes back both: the revision, its point, and the numbering. A release
/// refused for its fields writes nothing.
#[test]
fn release_with_finalise_is_one_transaction_and_one_undo_takes_back_both() {
    let dir = tmp_json("fin-undo");
    let (mut h, _) = project_in(&dir, "D-1001");
    provisional(&mut h);
    let before = h.doc();
    let head = h.head();
    let v = h.s.execute("release", &json!({"provisional": "finalise"})).unwrap();
    assert_eq!(h.head(), head + 1, "{v}");
    let after = h.doc();
    assert_ne!(after.devices(), before.devices(), "Finalise numbered the provisional tags");
    assert_eq!(after.versions().len(), before.versions().len() + 1, "the revision point");
    assert!(after.project().revisions.iter().any(|r| r.issued));
    h.s.execute("undoissue", &json!({})).unwrap();
    let undone = h.doc();
    assert_eq!(undone.devices(), before.devices(), "one undo took the numbering back too");
    assert_eq!(undone.versions(), before.versions(), "and the revision point");
    assert_eq!(undone.project().revisions, before.project().revisions, "and the issued row");
}

/// With provisional items, no choice is refused before anything is recorded; `"finalise"`
/// records Finalise then the issue, and the folder is built from the finalised state (no
/// provisional row in `checks.csv`, no `?` tag in the BOM).
#[test]
fn finalise_then_issue_and_the_folder_shows_the_finalised_tags() {
    let dir = tmp_json("fin");
    let (mut h, _) = project_in(&dir, "D-1001");
    provisional(&mut h);
    let head = h.head();
    let e = h.run("release", json!({})).unwrap_err();
    assert!(e.contains("provisional"), "{e}");
    assert_eq!(h.head(), head);
    assert!(!dir.join("release").exists());
    let v = h.s.execute("release", &json!({"provisional": "finalise"})).unwrap();
    assert_eq!(labels_since(&mut h, head), ["Issue Rev B"], "Finalise and the issue are one transaction: {v}");
    let out = rel(&dir, "B");
    let checks = std::fs::read_to_string(out.join("D-1001 Rev B checks.csv")).unwrap();
    assert!(!checks.contains("Provisional"), "{checks}");
    let bom = std::fs::read_to_string(out.join("D-1001 Rev B BOM.csv")).unwrap();
    assert!(!bom.contains("-K?"), "{bom}");
    assert!(bom.contains("-K01"), "{bom}");
    hashes_match(&out);
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A failure before the issue leaves the project and disk unchanged. With
/// `provisional: "finalise"`, a failure while staging must not leave `Finalise numbering`
/// recorded either.
#[test]
fn a_staging_failure_after_finalise_leaves_the_project_unchanged() {
    let dir = tmp_json("finfail");
    let (mut h, _) = project_in(&dir, "D-1001");
    provisional(&mut h);
    let head = h.head();
    h.cfg(|p| p.faults.fail_release_at = Some(Step::Partial));
    let e = h.s.execute("release", &json!({"provisional": "finalise"})).unwrap_err().to_string();
    assert!(e.contains("Nothing was issued or written."), "{e}");
    assert_eq!(labels_since(&mut h, head), Vec::<String>::new(), "{e}");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Same rule with a real failure: the folder cannot be made (`release` is a file).
#[test]
fn an_unwritable_folder_after_finalise_leaves_the_project_unchanged() {
    let dir = tmp_json("finnowrite");
    let (mut h, _) = project_in(&dir, "D-1001");
    provisional(&mut h);
    std::fs::write(dir.join("release"), b"file").unwrap();
    let head = h.head();
    let e = h.s.execute("release", &json!({"provisional": "finalise"})).unwrap_err().to_string();
    assert!(e.contains("Nothing was issued or written."), "{e}");
    assert_eq!(labels_since(&mut h, head), Vec::<String>::new(), "{e}");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An existing folder without `existing` refuses before any transaction, also with
/// `provisional: "finalise"`.
#[test]
fn an_existing_folder_with_finalise_refuses_before_any_transaction() {
    let dir = tmp_json("finexists");
    let (mut h, _) = project_in(&dir, "D-1001");
    provisional(&mut h);
    std::fs::create_dir_all(rel(&dir, "B")).unwrap();
    let head = h.head();
    let e = h.s.execute("release", &json!({"provisional": "finalise"})).unwrap_err().to_string();
    assert!(e.contains("Give existing:"), "{e}");
    assert_eq!(labels_since(&mut h, head), Vec::<String>::new(), "{e}");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- the released folder: undo, redo, reopen

/// Undo of a release removes the `released` folder with the issue, redo brings it back, the
/// folder stays on disk throughout; save and reopen keep it; releasing the pending revision
/// again after the undo asks about the existing folder before recording anything.
#[test]
fn follows_undo_redo_and_survives_save_and_reopen() {
    let dir = tmp_json("fp1");
    let (mut h, path) = project_in(&dir, "D-1001");
    h.run("release", json!({})).unwrap();
    let out = rel(&dir, "B");
    let released = |h: &mut H| ecad_electrical::releases::revisions::field_of(h.doc().project(), 2, "released");
    assert_eq!(released(&mut h).as_deref(), Some("release/Rev B"));
    h.run("undoissue", json!({})).unwrap();
    assert!(released(&mut h).is_none());
    assert!(!h.doc().versions().contains_key(&ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 2 })));
    assert!(out.join("release.json").exists(), "undo never deletes files");
    // Released again while the folder is there: asked first, nothing recorded.
    let head = h.head();
    let e = h.run("release", json!({})).unwrap_err();
    assert!(e.contains("exists (") && e.contains("Give existing:"), "{e}");
    assert_eq!(h.head(), head);
    h.run("redo", Value::Null).unwrap();
    assert_eq!(released(&mut h).as_deref(), Some("release/Rev B"));
    h.write().unwrap();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    drop(h);
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 271).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    let doc = h2.doc();
    assert_eq!(ecad_electrical::releases::revisions::field_of(doc.project(), 2, "released").as_deref(), Some("release/Rev B"));
    let row = ecad_electrical::releases::revisions::issued(&doc).into_iter().next().unwrap();
    assert_eq!((row.rev().to_string(), row.released.as_deref()), ("B".to_string(), Some("release/Rev B")));
    // Reopened: the issued revision's check reads its folder, and it is written again with
    // nothing recorded.
    let pre = h2.run("prerelease", json!({"rev": "B"})).unwrap();
    assert_eq!(pre["state"], "issued");
    assert_eq!(pre["exists"], true, "{pre}");
    let head = h2.head();
    let v = h2.run("release", json!({"rev": "B", "existing": "keep-both"})).unwrap();
    assert_eq!(h2.head(), head);
    assert!(v["folder"].as_str().unwrap().ends_with("Rev B (2)"), "{v}");
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- re-release

/// An issued revision is written from its issued state, whatever was drawn since; the
/// CSVs are byte-equal; Replace twice and Keep both twice never lose a folder.
#[test]
fn rewriting_ignores_later_edits_and_repeated_choices_lose_nothing() {
    let dir = tmp_json("again");
    let (mut h, _) = project_in(&dir, "D-1001");
    h.run("release", json!({})).unwrap();
    let out = rel(&dir, "B");
    let csvs = |d: &Path| -> Vec<(String, Vec<u8>)> {
        names(d).into_iter().filter(|n| n.ends_with(".csv")).map(|n| (n.clone(), std::fs::read(d.join(&n)).unwrap())).collect()
    };
    let first = csvs(&out);
    // Drawn since: another wire and a device. Rev B's folder is unchanged by them.
    h.run("wire", json!({"points": [[60, 40], [120, 40]]})).unwrap();
    h.run("place", json!({"symbol": "coil", "at": [250, 150]})).unwrap();
    let head = h.head();
    for i in 0..3 {
        let v = h.run("release", json!({"rev": "B", "existing": "replace"})).unwrap();
        assert_eq!(v["compare"]["different"], json!([]), "replace {i}: {v}");
        assert_eq!(csvs(&out), first, "replace {i}");
    }
    let replaced = names(&dir.join("release").join("replaced"));
    assert_eq!(replaced.len(), 3, "{replaced:?}");
    for r in &replaced {
        assert!(dir.join("release").join("replaced").join(r).join("release.json").exists(), "{r}");
    }
    for i in 2..=3 {
        let v = h.run("release", json!({"rev": "B", "existing": "keep-both"})).unwrap();
        let d = dir.join("release").join(format!("Rev B ({i})"));
        assert_eq!(v["folder"], json!(d.to_string_lossy()), "{v}");
        assert_eq!(csvs(&d), first);
        hashes_match(&d);
    }
    // A folder there that no release wrote: Replace moves it aside, its file kept.
    let c = rel(&dir, "A");
    std::fs::create_dir_all(&c).unwrap();
    std::fs::write(c.join("notes.txt"), "mine").unwrap();
    let e = h.run("release", json!({"rev": "A"})).unwrap_err();
    assert!(e.contains("This folder was not written by a release"), "{e}");
    let e = h.run("release", json!({"rev": "A", "existing": "add-missing"})).unwrap_err();
    assert!(e.contains("cannot only be completed"), "{e}");
    assert_eq!(names(&c), ["notes.txt"]);
    h.run("release", json!({"rev": "A", "existing": "replace"})).unwrap();
    let kept: Vec<PathBuf> = names(&dir.join("release").join("replaced"))
        .into_iter()
        .filter(|n| n.starts_with("Rev A"))
        .map(|n| dir.join("release").join("replaced").join(n))
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(std::fs::read_to_string(kept[0].join("notes.txt")).unwrap(), "mine");
    assert_eq!(h.head(), head, "re-writing records nothing");
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- Windows paths

/// A project folder with spaces, nested deep enough that the files' full paths pass 260
/// characters (Windows' old MAX_PATH): the release, its hashes and a re-write all work.
#[test]
fn spaces_and_long_paths() {
    let root = tmp_json("long path");
    let mut dir = root.clone();
    while dir.to_string_lossy().len() < 220 {
        dir = dir.join("a folder with spaces");
    }
    let (mut h, _) = project_in(&dir, "D-1001 long drawing number with spaces for the stem");
    let v = h.run("release", json!({})).unwrap();
    let out = rel(&dir, "B");
    assert_eq!(v["folder"], json!(out.to_string_lossy()), "{v}");
    let longest = names(&out).iter().map(|n| out.join(n).to_string_lossy().len()).max().unwrap();
    assert!(longest > 260, "{longest}");
    hashes_match(&out);
    assert_eq!(ecad_electrical::releases::revisions::field_of(h.doc().project(), 2, "released").as_deref(), Some("release/Rev B"));
    let v = h.run("release", json!({"rev": "B", "existing": "keep-both"})).unwrap();
    assert!(v["folder"].as_str().unwrap().ends_with("Rev B (2)"), "{v}");
    drop(h);
    let _ = std::fs::remove_dir_all(&root);
}

/// Characters a Windows file name cannot hold become `-`; trailing dots go.
#[test]
fn a_drawing_number_with_reserved_characters_gives_clean_names() {
    let dir = tmp_json("chars");
    let (mut h, _) = project_in(&dir, "A/B\\C:D*E?F\"G<H>I|J.");
    h.run("release", json!({})).unwrap();
    let out = rel(&dir, "B");
    assert!(out.join("A-B-C-D-E-F-G-H-I-J Rev B.pdf").exists(), "{:?}", names(&out));
    hashes_match(&out);
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Rev typed with a path separator or a reserved character: the release either refuses with
/// nothing recorded and nothing on disk, or writes one folder directly under `release/`.
#[test]
fn a_rev_with_a_separator_or_reserved_character_never_escapes_the_release_folder() {
    for rev in ["B/1", "B\\1", "B:1", "..", "B?"] {
        let dir = tmp_json("revchars");
        let (mut h, _) = project_in(&dir, "D-1001");
        if h.run("revision", json!({"rev": rev})).is_err() {
            // Refused where it is typed: nothing for the release to do.
            eprintln!("rev {rev:?}: refused by revision");
            drop(h);
            let _ = std::fs::remove_dir_all(&dir);
            continue;
        }
        let head = h.head();
        match h.run("release", json!({})) {
            Err(e) => {
                eprintln!("rev {rev:?}: release refused: {e}");
                assert_eq!(h.head(), head, "{rev}: {e}");
                let left: Vec<String> = if dir.join("release").exists() { names(&dir.join("release")) } else { vec![] };
                assert!(left.is_empty(), "{rev}: {e}: left {left:?}");
            }
            Ok(v) => {
                eprintln!("rev {rev:?}: released to {}", v["folder"]);
                let folder = PathBuf::from(v["folder"].as_str().unwrap());
                assert_eq!(folder.parent(), Some(dir.join("release").as_path()), "{rev}: {v}");
                hashes_match(&folder);
            }
        }
        assert_eq!(names(&dir).iter().filter(|n| *n != "release" && *n != "demo.ecadproj").count(), 0, "{rev}: {:?}", names(&dir));
        drop(h);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
