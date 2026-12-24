//! Reports: device locations and location boxes, the location
//! prefix, the reports, generated pages and Print Book. Driven through the commands' JSON forms.
//!
//! Probe of reports: device locations, location boxes, the kept report models,
//! generated pages, Print Book and the file round trip.
//!
//! The random probe (`random_edits_keep_locations_and_reports_equal_to_a_rebuild`) draws, moves,
//! reshapes, re-labels and erases boxes (nested, overlapping, crossing themselves), moves devices
//! in and out of them on two pages, sets and clears own, page and project locations, edits parts,
//! moves pages, rotates and mirrors selections holding a box and devices, and undoes and redoes.
//! After every command it checks, as an oracle:
//! - the kept report models (BOM by location and by part, wires, cables, the location Checks rows,
//!   every device's location) equal a fresh `ReportModels::build`;
//! - no command other than `setprop`, undo and redo changes a device's own `location` property,
//!   except a proposal taken by a device that had none (place, box, page, project,
//!   the move follow-up);
//! - a BOM page's sheet count from the kept models equals the rebuilt one;
//! - the harness's own project checks (projection equals the page drawing, replay, mismatches).
//!
//! Bugs are kept as tests marked `#[ignore]` with the bug named.

use crate::common::{H, id, pts};
use crate::common::{close_all, reopen};
use ecad_electrical::locations::Source;
use ecad_model::AidId;
use ecad_model::ItemId;
use ecad_model::ItemKind;
use ecad_model::Primitive;
use ecad_model::Pt;
use ecad_model::Subject;
use ecad_model::{DeviceId, Document, PageId, WireId};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use {ecad_electrical::checks::Fix, ecad_electrical::checks::Kind};
use {ecad_electrical::reports::Group, ecad_electrical::reports::kept::ReportModels};

fn place(h: &mut H, symbol: &str, at: (f64, f64)) -> DeviceId {
    let r = h.run("place", json!({"symbol": symbol, "at": [at.0, at.1]})).unwrap();
    id(&r, "device")
}

/// [`place`], and bought: a part number of its own, so it has a BOM row of its own.
fn bought(h: &mut H, symbol: &str, at: (f64, f64)) -> DeviceId {
    let c = place(h, symbol, at);
    h.run("partset", json!({"device": c.hex(), "made_by": {"part_number": format!("PN-{}", c.hex())}})).unwrap();
    c
}

fn loc(doc: &Document, c: DeviceId) -> (Option<String>, &'static str) {
    let l = ecad_electrical::locations::resolve(doc, c);
    (l.value, l.source.word())
}

/// What device `c`'s go-to symbol's context proposes: a box, the page, the project, or none.
fn ctx(doc: &Document, c: DeviceId) -> (Option<String>, &'static str) {
    let r = ecad_electrical::symbols::reps::goto(doc, c, None).unwrap();
    let l = ecad_electrical::locations::rep_context(doc, &doc.representations()[&r], &mut ecad_electrical::locations::BoxCache::default());
    (l.value, l.source.word())
}

fn s(v: &str) -> Option<String> {
    Some(v.to_string())
}

/// The kept models equal a fresh build (the update map left nothing behind).
fn same_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        (kept, ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK))
    });
    assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location));
    assert_eq!(kept.bom_table(Group::Part), built.bom_table(Group::Part));
    assert_eq!(kept.wire_table(), built.wire_table());
    assert_eq!(kept.cable_table(), built.cable_table());
    let mut a = kept.checks();
    let mut b = built.checks();
    a.sort_by_key(|c| format!("{c:?}"));
    b.sort_by_key(|c| format!("{c:?}"));
    assert_eq!(a, b);
}

/// A device's location is its own stored value; a new project location is proposed to the unset
/// devices and taken in the same transaction; a new page location never changes a stored value (it
/// is only the context); one transaction for several; clear back to none.
#[test]
fn a_device_stores_its_location_and_unset_devices_take_a_new_project_location() {
    let mut h = H::new(0x24_01);
    let k = place(&mut h, "coil", (100.0, 150.0));
    let q = place(&mut h, "coil", (150.0, 150.0));
    let doc = h.doc();
    assert_eq!(loc(&doc, k), (None, "none"));
    assert_eq!(ctx(&doc, k), (None, "none"));
    let head = h.head();
    h.run("projectprops", json!({"location": "CP1"})).unwrap();
    assert_eq!(h.head(), head + 1, "the proposal is taken in the same transaction");
    assert_eq!(loc(&h.doc(), k), (s("+CP1"), "device"), "an unset device takes the project's");
    assert_eq!(loc(&h.doc(), q), (s("+CP1"), "device"));
    assert_eq!(ctx(&h.doc(), k), (s("+CP1"), "project"));
    h.run("pageprops", json!({"location": "+FIELD"})).unwrap();
    assert_eq!(loc(&h.doc(), k), (s("+CP1"), "device"), "a stored value is never changed by a page location");
    assert_eq!(ctx(&h.doc(), k), (s("+FIELD"), "page"));
    let head = h.head();
    h.run("setprop", json!({"devices": [k.hex(), q.hex()], "key": "location", "value": "CP3"})).unwrap();
    assert_eq!(h.head(), head + 1, "several devices: one transaction");
    assert_eq!(loc(&h.doc(), k), (s("+CP3"), "device"));
    assert_eq!(loc(&h.doc(), q), (s("+CP3"), "device"));
    h.run("setprop", json!({"device": k.hex(), "key": "location", "value": null})).unwrap();
    assert_eq!(loc(&h.doc(), k), (None, "none"));
    h.cmdline("u");
    assert_eq!(loc(&h.doc(), k), (s("+CP3"), "device"));
    // `devices` reports what is shown and where it comes from.
    let v = h.run("devices", json!({})).unwrap();
    let all = v["devices"].as_array().unwrap();
    assert!(all.iter().all(|d| d["location_from"] == "device" && d["location_shown"] == "+CP3"), "{v}");
    same_as_built(&mut h);
}

/// A box is the live context of the symbols inside and, when drawn, gives its location to the unset
/// devices inside in the same transaction; moving it updates the context at once and changes no
/// stored value; nested boxes: the inner wins and a device with a value keeps it; a stored value
/// none of the symbols' contexts has is flagged.
#[test]
fn location_boxes_propose_to_unset_devices_and_the_innermost_wins() {
    let mut h = H::new(0x24_02);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let page = h.first_page();
    h.run("pageprops", json!({"location": "+FIELD"})).unwrap();
    // Keep the models from here on, so every edit goes through the update map.
    h.cfg(|p| {
        p.reports();
    });
    // Placed keeping no location (the page would propose +FIELD), so the box has unset devices.
    let m: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [100, 100], "location": "keep"})).unwrap(), "device");
    let x: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [140, 100], "location": "keep"})).unwrap(), "device");
    assert_eq!((loc(&h.doc(), m).0, loc(&h.doc(), x).0), (None, None));
    let head = h.head();
    let r = h.run("locationbox", json!({"location": "JB1", "corners": [[80, 80], [160, 130]]})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!(r["inside"], 2, "{r}");
    let boxc: ecad_model::AidId = id(&r, "aid");
    let doc = h.doc();
    assert_eq!(loc(&doc, m), (s("+JB1"), "device"), "the unset devices inside take the box's");
    assert_eq!(loc(&doc, x), (s("+JB1"), "device"));
    assert_eq!(ctx(&doc, m), (s("+JB1"), "box"));
    let rm = ecad_electrical::symbols::reps::goto(&doc, m, None).unwrap();
    let l = ecad_electrical::locations::rep_context(&doc, &doc.representations()[&rm], &mut ecad_electrical::locations::BoxCache::default());
    assert_eq!(l.source, Source::Box { aid: boxc, page });
    assert!(l.shown(&doc).contains("from box on 1"), "{}", l.shown(&doc));
    same_as_built(&mut h);
    // Move the box off them: the page's location is the context at once, the stored value stays;
    // `u` brings it back.
    let item = h.run("devices", json!({})).unwrap();
    let _ = item;
    let item: ecad_model::ItemId = id(&r, "item");
    let hd = h.handle_of(page, item);
    h.run("move", json!({"handles": [hd.hex()], "delta": [0, 200]})).unwrap();
    assert_eq!(ctx(&h.doc(), m), (s("+FIELD"), "page"));
    assert_eq!(loc(&h.doc(), m), (s("+JB1"), "device"));
    same_as_built(&mut h);
    h.cmdline("u");
    assert_eq!(ctx(&h.doc(), m), (s("+JB1"), "box"));
    same_as_built(&mut h);
    // A polyline box nested inside: the inner wins for the device inside it only.
    h.run("locationbox", json!({"location": "+JB2", "points": [[90, 90], [120, 90], [125, 105], [120, 120], [90, 120]]})).unwrap();
    let doc = h.doc();
    assert_eq!(ctx(&doc, m).0, s("+JB2"));
    assert_eq!(ctx(&doc, x).0, s("+JB1"));
    assert_eq!((loc(&doc, m).0, loc(&doc, x).0), (s("+JB1"), s("+JB1")), "a device with a value keeps it");
    same_as_built(&mut h);
    // A stored value none of its symbols' contexts has: flagged, one-click fix.
    h.run("setprop", json!({"device": x.hex(), "key": "location", "value": "+CP9"})).unwrap();
    assert_eq!(loc(&h.doc(), x), (s("+CP9"), "device"));
    let checks = ecad_engine::checks::all(&h.doc(), 1e-6);
    // `m` (+JB1, now inside +JB2) is flagged too; this is `x`'s row.
    let own: Vec<_> = checks.iter().filter(|c| c.kind == Kind::LocationUnused && c.which().contains("+CP9")).collect();
    assert_eq!(own.len(), 1, "{checks:?}");
    assert!(own[0].which().contains("is +CP9, but none of its symbols is in +CP9"), "{}", own[0].which());
    assert_eq!(own[0].fix, Some(Fix::UseContext(x, ecad_electrical::locations::designations::Aspect::Location)));
    same_as_built(&mut h);
    h.run("setprop", json!({"device": x.hex(), "key": "location", "value": null})).unwrap();
    assert_eq!(loc(&h.doc(), x), (None, "none"));
    assert_eq!(ctx(&h.doc(), x), (s("+JB1"), "box"));
    // Erasing the box deletes it with its outline.
    let hd = h.handle_of(page, item);
    h.run("erase", json!({"handles": [hd.hex()]})).unwrap();
    let doc = h.doc();
    assert!(!doc.aids().contains_key(&boxc), "the box goes with its outline");
    assert_eq!(ctx(&doc, x), (s("+FIELD"), "page"));
    same_as_built(&mut h);
}

/// Refusals keep the way on.
#[test]
fn a_box_needs_room_and_a_closed_polyline() {
    let mut h = H::new(0x24_03);
    let e = h.run("locationbox", json!({"location": "+A", "corners": [[0, 0], [5, 5]]})).unwrap_err();
    assert!(e.contains("at least 10 x 10 mm"), "{e}");
    let e = h.run("locationbox", json!({"location": "+A", "corners": [[0, 0], [50, 50]], "points": [[0, 0]]})).unwrap_err();
    assert!(e.contains("exactly one"), "{e}");
    // An existing closed polyline becomes a box; an open one is refused.
    let new_item =
        |h: &mut H, before: &std::collections::BTreeSet<ecad_model::ItemId>| *h.doc().items().keys().find(|i| !before.contains(i)).unwrap();
    let before: std::collections::BTreeSet<_> = h.doc().items().keys().copied().collect();
    h.run("pline", json!({"vertices": pts(&[(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)]), "closed": true})).unwrap();
    let item = new_item(&mut h, &before);
    let made = h.run("locationbox", json!({"location": "+JB9", "item": item.hex()})).unwrap();
    let doc = h.doc();
    assert_eq!(doc.items()[&item].style.linetype, ecad_model::palette::line::DASHDOT);
    assert!(doc.aids().contains_key(&id::<ecad_model::AidId>(&made, "aid")));
    // The same outline again: it belongs to a box now.
    let e = h.run("locationbox", json!({"location": "+JB8", "item": item.hex()})).unwrap_err();
    assert!(e.contains("belongs to another location box"), "{e}");
    let before: std::collections::BTreeSet<_> = h.doc().items().keys().copied().collect();
    h.run("pline", json!({"vertices": pts(&[(100.0, 0.0), (160.0, 0.0), (160.0, 40.0)])})).unwrap();
    let open = new_item(&mut h, &before);
    let e = h.run("locationbox", json!({"location": "+JB7", "item": open.hex()})).unwrap_err();
    assert!(e.contains("Pick a closed polyline"), "{e}");
}

/// A symbol drawn away from its device's location shows the prefix; the device keeps its
/// stored location.
#[test]
fn a_contact_away_from_its_coil_shows_the_location_prefix() {
    let mut h = H::new(0x24_04);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let p1 = h.first_page();
    let k = place(&mut h, "coil", (100.0, 150.0));
    h.run("setlocation", json!({"device": k.hex(), "value": "+CP1"})).unwrap();
    let r = h.run("newpage", json!({"title": "Field"})).unwrap();
    let p2: PageId = id(&r, "page");
    h.run("locationbox", json!({"location": "+JB1", "corners": [[50, 50], [200, 200]]})).unwrap();
    h.run("place", json!({"symbol": "no", "at": [100, 100], "device": k.hex()})).unwrap();
    let doc = h.doc();
    assert_eq!(loc(&doc, k), (s("+CP1"), "device"), "the stored value, wherever its symbols are");
    let tag = ecad_electrical::devices::tags::tag_of(&doc, k).unwrap().to_string();
    let texts2: Vec<String> = ecad_engine::devices::draw::texts_on_page(&doc, p2).into_iter().map(|t| t.value).collect();
    assert!(texts2.contains(&format!("+CP1{tag}")), "{texts2:?}");
    let texts1: Vec<String> = ecad_engine::devices::draw::texts_on_page(&doc, p1).into_iter().map(|t| t.value).collect();
    assert!(texts1.contains(&tag), "{texts1:?}");
    assert!(ecad_engine::checks::all(&doc, 1e-6).iter().all(|c| c.kind != Kind::LocationUnused));
}

fn wire(h: &mut H, points: &[(f64, f64)]) -> WireId {
    id(&h.run("wire", json!({"points": pts(points)})).unwrap(), "wire")
}

/// The BOM holds devices only; the wire report names both ends; flags are counted; CSV is
/// Excel-safe.
#[test]
fn the_reports_keep_wires_off_the_bom_and_flag_missing_values() {
    let tmp = tempfile::Builder::new().prefix("ecad-024-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let mut h = H::new(0x24_05);
    h.cfg(|p| {
        p.reports();
    });
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let a = h.run("place", json!({"symbol": "terminal_block", "at": [0, 0], "tag": "X1"})).unwrap();
    let b = h.run("place", json!({"symbol": "terminal_block", "at": [60, 0], "tag": "X2"})).unwrap();
    let (a, b): (DeviceId, DeviceId) = (id(&a, "device"), id(&b, "device"));
    // The project's location proposes; the devices store theirs.
    h.run("setlocation", json!({"devices": [a.hex(), b.hex()], "value": "+CP1"})).unwrap();
    let w = wire(&mut h, &[(0.0, 0.0), (60.0, 0.0)]);
    h.run("partset", json!({"device": a.hex(), "made_by": {"company": "Phoenix", "part_number": "UT 2.5"}})).unwrap();
    // X2 has a part number and no maker (with no part at all it would have no row).
    h.run("partset", json!({"device": b.hex(), "made_by": {"part_number": "UT 4"}})).unwrap();
    same_as_built(&mut h);
    let bom = h.run("bom", json!({})).unwrap();
    let rows = bom["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "two devices, no wire: {bom}");
    assert!(rows.iter().all(|r| r["location"] == "+CP1"), "{bom}");
    assert!(bom["flagged"].as_u64().unwrap() >= 1, "X2 has no maker: {bom}");
    let doc = h.doc();
    let (ta, tb) =
        (ecad_electrical::devices::tags::tag_of(&doc, a).unwrap().to_string(), ecad_electrical::devices::tags::tag_of(&doc, b).unwrap().to_string());
    let flagged_row = rows.iter().find(|r| r["tags"] == tb.as_str()).unwrap();
    assert!(flagged_row["flags"].as_array().unwrap().contains(&json!("maker")));
    let wires = h.run("wirelist", json!({})).unwrap();
    let wr = &wires["rows"][0];
    assert_eq!(wr["wire"], w.hex());
    assert!(wr["from"].as_str().unwrap().starts_with(&format!("{ta}:")), "{wires}");
    assert!(wr["to"].as_str().unwrap().starts_with(&format!("{tb}:")), "{wires}");
    assert_eq!(wr["from_location"], "+CP1");
    // A location change at an end reaches the wire row (update map).
    h.run("setprop", json!({"device": b.hex(), "key": "location", "value": "+FIELD"})).unwrap();
    let wires = h.run("wirelist", json!({})).unwrap();
    assert_eq!(wires["rows"][0]["to_location"], "+FIELD");
    same_as_built(&mut h);
    // A cable over the wire: one row, its locations.
    h.run("cableslash", json!({"from": [30, 10], "to": [30, -10]})).unwrap();
    let cables = h.run("cablelist", json!({})).unwrap();
    let c = &cables["rows"][0];
    assert_eq!(c["cores"], 1, "{cables}");
    assert_eq!(c["from_location"], "+CP1");
    assert_eq!(c["to_location"], "+FIELD");
    // Used counts the members; with no core offer, Spare is unknown.
    assert_eq!(c["used"], 1);
    assert!(c["spare"].is_null());
    assert_eq!(c["spare_text"], Value::Null, "flagged ?: {c}");
    same_as_built(&mut h);
    // CSV, Excel-safe.
    let path = dir.join("bom.csv");
    let r = h.run("bom", json!({"path": path.to_string_lossy()})).unwrap();
    assert_eq!(r["rows"], 2);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with('\u{feff}'));
    // Function before Qty (none here), then Order qty, Unit and Pack size.
    assert!(text.contains(&format!("'+CP1,,1,1,each,,'{ta},")), "{text}");
    assert!(text.contains("\r\n"));
    // Nothing recorded by reading.
    let head = h.head();
    // By part, the first column lists the locations the part is in, keyed by what it shows.
    let by_part = h.run("bom", json!({"group": "part"})).unwrap();
    let r0 = &by_part["rows"][0];
    assert!(r0["locations"].is_string() && r0.get("location").is_none(), "{by_part}");
    h.run("wirelist", json!({})).unwrap();
    assert_eq!(h.head(), head);
}

/// Generated pages are added in one transaction, refuse drawing with a way on, follow edits,
/// overflow onto more sheets and count in Total; Print Book prints them.
#[test]
fn generated_pages_follow_the_project_and_print() {
    ecad_engine::export::printbook::install_io();
    let mut h = H::new(0x24_06);
    h.run("projectprops", json!({"title": "Pump panel", "location": "+CP1"})).unwrap();
    let mut coils = vec![bought(&mut h, "coil", (100.0, 150.0))];
    let head = h.head();
    let r = h.run("newpage", json!({"generated": "bom-location"})).unwrap();
    assert_eq!(h.head(), head + 1);
    let bom_page: PageId = id(&r, "page");
    let doc = h.doc();
    assert_eq!(doc.pages()[&bom_page].title, "BOM by location");
    let e = h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap_err();
    assert!(e.contains("is generated (BOM by location)") && e.contains("add one after it with +"), "{e}");
    let e = h.run("pageprops", json!({"generated": "cover"})).unwrap_err();
    assert!(e.contains("kind is set when it is made"), "{e}");
    // The page shows the BOM; 60 devices overflow to two sheets and Total counts them.
    let first = h.first_page();
    h.activate(first);
    for i in 0..60 {
        coils.push(bought(&mut h, "coil", (20.0 + f64::from(i % 10) * 35.0, 60.0 + f64::from(i / 10) * 30.0)));
    }
    // The project's location proposes; the devices store theirs.
    let hexes: Vec<String> = coils.iter().map(|c| c.hex()).collect();
    h.run("setlocation", json!({"devices": hexes, "value": "+CP1"})).unwrap();
    let doc = h.doc();
    assert_eq!(
        ecad_electrical::pages::generated::sheets_of(&doc, bom_page, Some(&ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK))),
        2
    );
    let parts = ecad_engine::pages::generated::parts_of(&doc, bom_page, ecad_engine::project::engine_views().report_models(&doc).as_ref());
    let texts: Vec<String> = parts
        .iter()
        .filter_map(|p| match &p.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t == "BOM by location") && !texts.iter().any(|t| t.ends_with("/2)")), "each page titled by the report: {texts:?}");
    assert!(texts.iter().any(|t| t == "+CP1 (cont.)"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "3"), "Total counts sheets: {texts:?}");
    // Print Book: one PDF, every sheet, in book order.
    let v = h.run("printbook", json!({})).unwrap();
    assert_eq!(v["sheets"], 3, "{}", v["message"]);
    assert_eq!(v["generated"], 2);
    let data = v["files"][0]["data"].as_str().unwrap();
    assert!(data.starts_with("JVBER"), "a PDF");
    let v = h.run("printbook", json!({"scope": {"pages": "1, 7"}})).unwrap();
    assert_eq!(v["sheets"], 1);
    assert_eq!(v["unknown"], json!(["7"]));
}

/// The cover, contents and revision list show the project and follow it.
#[test]
fn cover_contents_and_revision_list_show_the_project() {
    let mut h = H::new(0x24_07);
    h.run("projectprops", json!({"title": "Pump panel", "drawing_number": "D-100"})).unwrap();
    let r = h.run("newpage", json!({"generated": "cover"})).unwrap();
    let cover: PageId = id(&r, "page");
    let r = h.run("newpage", json!({"generated": "contents"})).unwrap();
    let contents: PageId = id(&r, "page");
    let r = h.run("newpage", json!({"generated": "revisions"})).unwrap();
    let revs: PageId = id(&r, "page");
    let doc = h.doc();
    let reports = ecad_engine::project::engine_views().report_models(&doc);
    let text = |p: PageId| -> Vec<String> {
        ecad_engine::pages::generated::parts_of(&doc, p, reports.as_ref())
            .into_iter()
            .filter_map(|p| match p.kind {
                ecad_canvas::doc::EntityKind::Text(t) => Some(t.value),
                _ => None,
            })
            .collect()
    };
    let c = text(cover);
    // The cover draws blocks; its revisions are the issued rows, and it counts no sheets.
    assert!(c.contains(&"Pump panel · Electrical documentation".to_string()) && c.contains(&"D-100".to_string()), "{c:?}");
    assert!(c.contains(&"No revisions issued yet.".to_string()), "{c:?}");
    let t = text(contents);
    assert!(t.contains(&"Cover".to_string()) && t.contains(&"Contents".to_string()) && t.contains(&"Revision history".to_string()), "{t:?}");
    let r = text(revs);
    assert!(r.contains(&"No revisions issued yet.".to_string()), "{r:?}");
}

#[allow(dead_code)]
fn _unused(_: Value) {}

/// PEDIT Open of a box outline is refused with the way out, and the box stays the context of the
/// device inside (which took +JB1 when the box was drawn).
#[test]
fn opening_a_box_outline_is_refused_with_the_way_out() {
    let mut h = H::new(0x24_08);
    let page = h.first_page();
    let k = place(&mut h, "coil", (100.0, 100.0));
    let r = h.run("locationbox", json!({"location": "+JB1", "corners": [[80, 80], [160, 140]]})).unwrap();
    let item: ecad_model::ItemId = id(&r, "item");
    let hd = h.handle_of(page, item);
    let head = h.head();
    let e = h.run("pedit", json!({"handle": hd.hex(), "option": "open"})).unwrap_err();
    assert!(e.contains("cannot be opened") && e.contains("erase the box"), "{e}");
    assert_eq!(h.head(), head, "nothing recorded");
    assert_eq!(ctx(&h.doc(), k), (s("+JB1"), "box"));
    assert_eq!(loc(&h.doc(), k), (s("+JB1"), "device"));
}

/// Project settings changes go through the update map. A potential's default reaches only its
/// wires; colour and reference style re-format, recompute nothing; the sheet reaches the wires of
/// pages using the project's sheet. The kept models always equal a fresh build.
#[test]
fn settings_changes_update_only_the_rows_they_reach() {
    let mut h = H::new(0x24_09);
    h.cfg(|p| {
        p.reports();
    });
    for i in 0..4 {
        let y = 40.0 + f64::from(i) * 20.0;
        h.run("place", json!({"symbol": "terminal_block", "at": [0, y]})).unwrap();
        h.run("place", json!({"symbol": "terminal_block", "at": [60, y]})).unwrap();
        let potential = if i == 0 { "24V" } else { "0V" };
        h.run("wire", json!({"points": pts(&[(0.0, y), (60.0, y)]), "potential": potential})).unwrap();
    }
    same_as_built(&mut h);
    let work = |h: &mut H| h.p(|p| p.kept_reports().map_or(0, |o| o.last_work));
    // The 24V wires' colour default changes: only the 24V wire.
    h.run("setstyle", json!({"catalogue": "wire", "id": "dc24", "fields": {"colours": "RD"}})).unwrap();
    assert_eq!(work(&mut h), 1, "only the one 24V wire");
    same_as_built(&mut h);
    let table = h.cfg(|p| p.reports().wire_table());
    assert!(table.rows.iter().any(|r| r[6].text == "RD"), "{table:?}");
    // Styles: nothing recomputed, the tables follow.
    h.run("wiresettings", json!({"colour_style": "code3"})).unwrap();
    h.run("projectprops", json!({"reference_style": "page-column"})).unwrap();
    same_as_built(&mut h);
    let table = h.cfg(|p| p.reports().wire_table());
    assert!(table.rows.iter().any(|r| r[6].text == "RED"), "{table:?}");
    assert!(table.rows.iter().all(|r| r[10].text.starts_with('/')), "{table:?}");
    // The sheet: the wires of pages that use it.
    h.run("projectprops", json!({"sheet": "A2"})).unwrap();
    assert_eq!(work(&mut h), 4);
    same_as_built(&mut h);
}

// ---------------------------------------------------------------- helpers

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }
    fn x(&mut self) -> f64 {
        10.0 + self.below(76) as f64 * 5.0
    }
    fn y(&mut self) -> f64 {
        60.0 + self.below(44) as f64 * 5.0
    }
    fn pick<T: Clone>(&mut self, v: &[T]) -> Option<T> {
        if v.is_empty() { None } else { v.get(self.below(v.len())).cloned() }
    }
}

const LOCS: &[&str] = &["+A", "+B", "+CP1", "+CP10", "+JB1", "+FIELD"];

fn devices(doc: &Document) -> Vec<DeviceId> {
    doc.devices().keys().copied().filter(|c| ecad_electrical::locations::is_device(doc, *c)).collect()
}

/// Every box: (component, page, outline item, vertex count).
fn boxes(doc: &Document) -> Vec<(AidId, PageId, ItemId, usize)> {
    doc.page_order().iter().flat_map(|p| ecad_electrical::locations::boxes_on(doc, *p)).map(|b| (b.aid, b.page, b.item, b.vertices.len())).collect()
}

/// Each device's own `location` property.
fn own(doc: &Document) -> BTreeMap<DeviceId, Option<String>> {
    devices(doc).into_iter().map(|c| (c, doc.devices()[&c].value("location"))).collect()
}

/// The page of a component's first representation.
fn page_of(doc: &Document, c: DeviceId) -> Option<PageId> {
    doc.representations_of(Subject::Device(c)).next().map(|(_, r)| r.page)
}

/// What device `c`'s go-to symbol's context proposes: a box, the page, the project, or none.
fn context(doc: &Document, c: DeviceId) -> ecad_electrical::locations::Located {
    let r = ecad_electrical::symbols::reps::goto(doc, c, None).unwrap();
    ecad_electrical::locations::rep_context(doc, &doc.representations()[&r], &mut ecad_electrical::locations::BoxCache::default())
}

fn keep_models(h: &mut H) {
    h.cfg(|p| {
        p.reports();
    });
}

/// The oracle: the kept models equal a rebuild; every device's kept location equals `resolve`.
fn verify(h: &mut H, what: &str) {
    let (kept, built, doc) = h.cfg(|p| {
        let kept = p.reports().clone();
        let doc = p.ledger.document().clone();
        (kept, ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK), doc)
    });
    assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location), "{what}: BOM by location");
    assert_eq!(kept.bom_table(Group::Part), built.bom_table(Group::Part), "{what}: BOM by part");
    assert_eq!(kept.wire_table(), built.wire_table(), "{what}: wire report");
    assert_eq!(kept.cable_table(), built.cable_table(), "{what}: cable report");
    let mut a: Vec<String> = kept.checks().iter().map(|c| format!("{c:?}")).collect();
    let mut b: Vec<String> = built.checks().iter().map(|c| format!("{c:?}")).collect();
    a.sort();
    b.sort();
    assert_eq!(a, b, "{what}: location checks");
    assert_eq!(kept.device_count(), built.device_count(), "{what}: device count");
    for c in devices(&doc) {
        let want = ecad_electrical::locations::resolve(&doc, c);
        assert_eq!(kept.device(c).map(|d| d.location.clone()), Some(want), "{what}: kept location of {c:?}");
        assert_eq!(kept.device(c), built.device(c), "{what}: device row {c:?}");
    }
    // Every BOM row is made of devices of the project; one with no tag is there only for a part it holds.
    for r in kept.bom(Group::Location) {
        for d in &r.devices {
            let x = doc.devices().get(d).unwrap_or_else(|| panic!("{what}: a BOM row holds {d:?}, not a device"));
            let bought = [&r.maker, &r.part_number].iter().any(|v| v.is_some()) || r.supplier.is_some() || !x.accessories.is_empty();
            if ecad_electrical::locations::is_device(&doc, *d) {
                assert!(!r.tags.is_empty() || r.line.is_some(), "{what}: {d:?} has a tag, its row none: {r:?}");
            } else {
                assert!(bought, "{what}: {d:?} has no tag and buys nothing: {r:?}");
            }
        }
    }
    for p in doc.page_order() {
        if ecad_electrical::pages::generated::kind_of(&doc, *p).is_some() {
            assert_eq!(
                ecad_electrical::pages::generated::sheets_of(&doc, *p, Some(&kept)),
                ecad_electrical::pages::generated::sheets_of(&doc, *p, Some(&built)),
                "{what}: sheets of a generated page"
            );
        }
    }
}

fn texts(doc: &Document, page: PageId) -> Vec<String> {
    ecad_engine::pages::generated::parts_of(doc, page, ecad_engine::project::engine_views().report_models(doc).as_ref())
        .into_iter()
        .filter_map(|p| match p.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------- 1, 3: the random oracle

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Act {
    BoxRect,
    BoxPoly,
    BoxMove,
    BoxGrip,
    BoxVertex,
    BoxErase,
    BoxRelabel,
    DevMove,
    DevPlace,
    DevJoin,
    DevErase,
    OwnLoc,
    PageLoc,
    ProjLoc,
    Part,
    Group,
    MovePage,
    Undo,
    Redo,
}

const ACTS: &[Act] = &[
    Act::BoxRect,
    Act::BoxRect,
    Act::BoxPoly,
    Act::BoxMove,
    Act::BoxMove,
    Act::BoxGrip,
    Act::BoxVertex,
    Act::BoxErase,
    Act::BoxRelabel,
    Act::DevMove,
    Act::DevMove,
    Act::DevMove,
    Act::DevPlace,
    Act::DevJoin,
    Act::DevErase,
    Act::OwnLoc,
    Act::OwnLoc,
    Act::PageLoc,
    Act::ProjLoc,
    Act::Part,
    Act::Group,
    Act::MovePage,
    Act::Undo,
    Act::Undo,
    Act::Redo,
];

struct Fx {
    h: H,
    pages: Vec<PageId>,
}

/// Two pages; devices on both; two terminals wired with a cable over the wire; a BOM page.
fn fixture(seed: u64) -> Fx {
    let mut h = H::new(seed);
    keep_models(&mut h);
    h.run("projectprops", json!({"location": "+PROJ"})).unwrap();
    let p1 = h.first_page();
    for (x, y) in [(40.0, 100.0), (90.0, 120.0), (150.0, 180.0), (220.0, 90.0)] {
        place(&mut h, "coil", (x, y));
    }
    let a = place(&mut h, "terminal_block", (60.0, 220.0));
    let b = place(&mut h, "terminal_block", (160.0, 220.0));
    h.run("wire", json!({"points": pts(&[(60.0, 220.0), (160.0, 220.0)])})).unwrap();
    h.run("cableslash", json!({"from": [110, 230], "to": [110, 210]})).unwrap();
    h.run("partset", json!({"device": a.hex(), "made_by": {"company": "Maker", "part_number": "UT 2.5"}})).unwrap();
    h.run("partset", json!({"device": b.hex(), "made_by": {"company": "Maker", "part_number": "UT 2.5"}})).unwrap();
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    for (x, y) in [(50.0, 80.0), (120.0, 150.0), (300.0, 200.0)] {
        place(&mut h, "coil", (x, y));
    }
    h.run("newpage", json!({"generated": "bom-location"})).unwrap();
    h.activate(p1);
    verify(&mut h, "fixture");
    Fx { h, pages: vec![p1, p2] }
}

fn step(f: &mut Fx, r: &mut Rng, act: Act) -> Result<Value, String> {
    let doc = f.h.doc();
    let page = r.pick(&f.pages).unwrap_or(f.pages[0]);
    match act {
        Act::BoxRect => {
            f.h.activate(page);
            let (x, y) = (r.x(), r.y());
            let (w, hh) = (15.0 + r.below(30) as f64 * 5.0, 15.0 + r.below(20) as f64 * 5.0);
            f.h.run("locationbox", json!({"location": r.pick(LOCS), "corners": [[x, y], [x + w, y + hh]]}))
        }
        Act::BoxPoly => {
            f.h.activate(page);
            let n = 3 + r.below(4);
            let v: Vec<(f64, f64)> = (0..n).map(|_| (r.x(), r.y())).collect();
            f.h.run("locationbox", json!({"location": r.pick(LOCS), "points": pts(&v)}))
        }
        Act::BoxMove | Act::BoxGrip | Act::BoxVertex | Act::BoxErase => {
            let Some((_, p, item, n)) = r.pick(&boxes(&doc)) else { return Err("no box".into()) };
            f.h.activate(p);
            let hd = f.h.handle_of(p, item).hex();
            match act {
                Act::BoxMove => {
                    let d = [(r.below(21) as f64 - 10.0) * 5.0, (r.below(21) as f64 - 10.0) * 5.0];
                    f.h.run("move", json!({"handles": [hd], "delta": d}))
                }
                Act::BoxGrip => f.h.run("grip.stretch", json!({"handle": hd, "index": r.below(n), "to": [r.x(), r.y()]})),
                Act::BoxVertex => f.h.run("grip.option", json!({"handle": hd, "index": n + r.below(n), "option": "addVertex", "to": [r.x(), r.y()]})),
                _ => f.h.run("erase", json!({"handles": [hd]})),
            }
        }
        Act::BoxRelabel => {
            let Some((c, ..)) = r.pick(&boxes(&doc)) else { return Err("no box".into()) };
            f.h.run("setprop", json!({"aids": [c.hex()], "key": "location", "value": r.pick(LOCS)}))
        }
        Act::DevMove => {
            let Some(c) = r.pick(&devices(&doc)) else { return Err("no device".into()) };
            let reps: Vec<PageId> = doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page).collect();
            let Some(p) = r.pick(&reps) else { return Err("no rep".into()) };
            f.h.activate(p);
            let handles = f.h.rep_handles(p, c);
            let d = [(r.below(41) as f64 - 20.0) * 5.0, (r.below(41) as f64 - 20.0) * 5.0];
            f.h.run("move", json!({"handles": handles, "delta": d}))
        }
        Act::DevPlace => {
            f.h.activate(page);
            f.h.run("place", json!({"symbol": "coil", "at": [r.x(), r.y()]}))
        }
        Act::DevJoin => {
            // A contact of an existing device, on any page: a device with symbols in different
            // locations (main-symbol rule).
            let Some(c) = r.pick(&devices(&doc)) else { return Err("no device".into()) };
            f.h.activate(page);
            f.h.run("place", json!({"symbol": "no", "at": [r.x(), r.y()], "device": c.hex()}))
        }
        Act::DevErase => {
            let Some(c) = r.pick(&devices(&doc)) else { return Err("no device".into()) };
            let Some(p) = page_of(&doc, c) else { return Err("no rep".into()) };
            f.h.activate(p);
            let handles = f.h.rep_handles(p, c);
            f.h.run("erase", json!({"handles": handles}))
        }
        Act::OwnLoc => {
            let all = devices(&doc);
            let v = if r.below(3) == 0 { Value::Null } else { json!(r.pick(LOCS)) };
            if r.below(2) == 0 {
                let Some(c) = r.pick(&all) else { return Err("no device".into()) };
                f.h.run("setprop", json!({"device": c.hex(), "key": "location", "value": v}))
            } else {
                let some: Vec<String> = all.iter().filter(|_| r.below(2) == 0).map(|c| c.hex()).collect();
                f.h.run("setprop", json!({"devices": some, "key": "location", "value": v}))
            }
        }
        Act::PageLoc => {
            let v = if r.below(3) == 0 { Value::Null } else { json!(r.pick(LOCS)) };
            f.h.run("pageprops", json!({"page": page.hex(), "location": v}))
        }
        Act::ProjLoc => {
            // Never cleared: a device with no location at all hits the bug kept in
            // `setting_the_project_location_reaches_devices_that_had_none`.
            f.h.run("projectprops", json!({"location": r.pick(LOCS)}))
        }
        Act::Part => {
            let Some(c) = r.pick(&devices(&doc)) else { return Err("no device".into()) };
            let key = ["part_number", "maker", "description", "tag"][r.below(4)];
            let v = match key {
                "tag" => json!(format!("K{}", 50 + r.below(50))),
                _ if r.below(4) == 0 => Value::Null,
                _ => json!(["UT 2.5", "ut 2.5", "CT-9A, 24 V", "=SUM(A1)", "Say \"hi\""][r.below(5)]),
            };
            f.h.run("setprop", json!({"device": c.hex(), "key": key, "value": v}))
        }
        Act::Group => {
            // Move, rotate or mirror a box together with some devices on its page.
            let Some((bc, p, item, _)) = r.pick(&boxes(&doc)) else { return Err("no box".into()) };
            let _ = bc;
            f.h.activate(p);
            let mut handles = vec![f.h.handle_of(p, item).hex()];
            for c in devices(&doc) {
                if doc.representations_of(Subject::Device(c)).any(|(_, x)| x.page == p) && r.below(2) == 0 {
                    handles.extend(f.h.rep_handles(p, c));
                }
            }
            let base = [r.x(), r.y()];
            match r.below(3) {
                0 => f.h.run("move", json!({"handles": handles, "delta": [(r.below(9) as f64 - 4.0) * 10.0, (r.below(9) as f64 - 4.0) * 10.0]})),
                1 => {
                    let angle = [90.0, 180.0, 270.0, 30.0][r.below(4)];
                    f.h.run("rotate", json!({"handles": handles, "base": base, "angle": angle}))
                }
                _ => f.h.run("mirror", json!({"handles": handles, "p1": base, "p2": [base[0], base[1] + 10.0], "erase": true})),
            }
        }
        Act::MovePage => {
            let n = doc.page_order().len();
            f.h.run("movepage", json!({"page": page.hex(), "index": 1 + r.below(n)}))
        }
        Act::Undo => f.h.run("u", Value::Null),
        Act::Redo => f.h.run("redo", Value::Null),
    }
}

fn run_random(seed: u64, steps: usize) {
    let mut f = fixture(seed);
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut ok: BTreeMap<Act, usize> = BTreeMap::new();
    for i in 0..steps {
        let act = ACTS[r.below(ACTS.len())];
        let before = own(&f.h.doc());
        let res = step(&mut f, &mut r, act);
        if res.is_ok() {
            *ok.entry(act).or_default() += 1;
        }
        let what = format!("seed {seed:#x} step {i} {act:?} -> {}", res.as_ref().map_or_else(|e| format!("Err({e})"), |_| "ok".into()));
        verify(&mut f.h, &what);
        // Outside setprop, undo and redo, a device's own location changes only from none to a value
        // (a proposal taken: place, box, page, project, the move follow-up); a device that had a
        // value keeps it.
        if !matches!(act, Act::OwnLoc | Act::Undo | Act::Redo) {
            let after = own(&f.h.doc());
            for (c, v) in &before {
                if v.is_some()
                    && let Some(w) = after.get(c)
                {
                    assert_eq!(v, w, "{what}: a device's stored location changed without setprop");
                }
            }
        }
    }
    // The probe exercised what it says it does.
    for a in [Act::BoxRect, Act::BoxMove, Act::DevMove, Act::OwnLoc, Act::Undo] {
        assert!(ok.get(&a).copied().unwrap_or(0) > 0, "seed {seed:#x}: no successful {a:?}: {ok:?}");
    }
}

#[test]
fn random_edits_keep_locations_and_reports_equal_to_a_rebuild() {
    run_random(0x24_7E57, 60);
}

#[test]
#[ignore = "slow: 3 x 250 random edits, each checked against a full rebuild and a fresh projection"]
fn random_edits_keep_locations_and_reports_equal_to_a_rebuild_long() {
    for seed in [0x24_0001, 0x24_0002, 0x24_0003] {
        run_random(seed, 250);
    }
}

// ---------------------------------------------------------------- targeted update-map probes

/// Setting the project's location reaches a device that had none: the device, whose symbol's
/// context is the project, takes it in the same transaction; clearing the project's location
/// changes no stored value. The kept models stay equal to a rebuild.
#[test]
fn setting_the_project_location_gives_it_to_devices_that_had_none() {
    let mut h = H::new(0x24_7101);
    keep_models(&mut h);
    let k = place(&mut h, "coil", (100.0, 100.0));
    assert_eq!(ecad_electrical::locations::resolve(&h.doc(), k).source, Source::None);
    let head = h.head();
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let doc = h.doc();
    assert_eq!(
        (ecad_electrical::locations::resolve(&doc, k).value, ecad_electrical::locations::resolve(&doc, k).source),
        (s("+CP1"), Source::Device),
        "taken"
    );
    assert_eq!((context(&doc, k).value, context(&doc, k).source), (s("+CP1"), Source::Project));
    verify(&mut h, "project location set");
    h.run("projectprops", json!({"location": null})).unwrap();
    assert_eq!(ecad_electrical::locations::resolve(&h.doc(), k).value, s("+CP1"), "a stored value is never cleared by the project's");
    verify(&mut h, "project location cleared");
    h.run("u", Value::Null).unwrap();
    verify(&mut h, "undo of the clear");
}

/// The same for a device with no symbol left (its source is the project, or none).
#[test]
fn a_page_location_set_reaches_devices_on_that_page_with_none() {
    let mut h = H::new(0x24_7102);
    keep_models(&mut h);
    place(&mut h, "coil", (100.0, 100.0));
    h.run("pageprops", json!({"location": "+FIELD"})).unwrap();
    verify(&mut h, "page location set");
    h.run("u", Value::Null).unwrap();
    verify(&mut h, "undo");
}

// ------------------------------------------------- located tags on a device's other pages
//
// A device's location comes from its main symbol's context, and its symbols on other pages show it
// as a tag prefix. The shown page is redrawn only when a commit touches it, so each route that
// changes a device's location must touch the device's other pages too
// (`project::located_tag_pages`). The harness compares the shown page with a fresh projection after
// each command; a page not shown is projected again when it is shown. So the routes that can leave
// a stale tag are those made while another page is shown (a page's location, a box relabelled by
// `setprop`); the tests of the others guard the same rule.

/// A coil on page 1 (its main symbol) and its contact on page 2: (harness, page 1, page 2, coil).
fn two_page_device(seed: u64) -> (H, PageId, PageId, DeviceId) {
    let mut h = H::new(seed);
    let p1 = h.first_page();
    let k = place(&mut h, "coil", (100.0, 100.0));
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(p2);
    h.run("place", json!({"symbol": "no", "at": [100.0, 100.0], "device": k.hex()})).unwrap();
    (h, p1, p2, k)
}

/// The case the long random probe found (seed 0x240002, step 179): a device drawn on two pages with
/// no main symbol goes to its first symbol in page order, so moving the second page first moves its
/// go-to there.
#[test]
fn moving_a_page_moves_the_go_to_of_the_devices_drawn_on_it() {
    let mut h = H::new(0x24_7108);
    let p1 = h.first_page();
    let k: DeviceId = id(&h.run("place", json!({"symbol": "no", "at": [100.0, 100.0]})).unwrap(), "device");
    let p2: PageId = id(&h.run("newpage", json!({"title": "Field"})).unwrap(), "page");
    h.activate(p2);
    h.run("place", json!({"symbol": "no", "at": [100.0, 100.0], "device": k.hex()})).unwrap();
    let goto_page = |h: &mut H| h.cfg(|p| p.reports().device(k).and_then(|d| d.goto).map(|(_, page, _)| page));
    assert_eq!(goto_page(&mut h), Some(p1), "first in page order");
    h.run("movepage", json!({"page": p2.hex(), "index": 1})).unwrap();
    verify(&mut h, "page 2 moved first");
    assert_eq!(goto_page(&mut h), Some(p2), "page 2 is first now");
    h.run("u", Value::Null).unwrap();
    verify(&mut h, "undo");
}

/// The long probe's failing steps (seed 0x240002, steps 20 to 22): a property, a contact joined on
/// another page, then page 1's location, with page 2 shown: page 2 reads `+CP1-K01`.
#[test]
fn a_page_location_redraws_the_device_tags_on_its_other_pages() {
    let (mut h, p1, _, k) = two_page_device(0x24_7104);
    h.run("setprop", json!({"device": k.hex(), "key": "description", "value": "Pump"})).unwrap();
    h.run("pageprops", json!({"page": p1.hex(), "location": "+CP1"})).unwrap();
    verify(&mut h, "page 1's location set, page 2 shown");
    h.run("u", Value::Null).unwrap();
    verify(&mut h, "undo");
}

/// The project's location reaches a device that falls back to it, shown on a page of its own.
#[test]
fn a_project_location_redraws_the_device_tags_on_its_other_pages() {
    let (mut h, _, p2, _) = two_page_device(0x24_7105);
    h.run("pageprops", json!({"page": p2.hex(), "location": "+FIELD"})).unwrap();
    h.run("projectprops", json!({"location": "+PROJ"})).unwrap();
    verify(&mut h, "project location set, page 2 shown");
    h.run("u", Value::Null).unwrap();
    verify(&mut h, "undo");
}

/// The device's own location: its symbols' pages.
#[test]
fn a_device_location_redraws_its_tags_on_every_page() {
    let (mut h, p1, _, k) = two_page_device(0x24_7106);
    h.activate(p1);
    h.run("setprop", json!({"device": k.hex(), "key": "location", "value": "+JB1"})).unwrap();
    verify(&mut h, "own location set");
}

/// A location box round the main symbol relabelled while page 2 is shown (the long probe's step
/// 155): page 2 reads `+JB1-K01`. Then moved off the coil and erased, on page 1.
#[test]
fn a_location_box_redraws_the_device_tags_on_its_other_pages() {
    let (mut h, p1, p2, _) = two_page_device(0x24_7107);
    h.activate(p1);
    h.run("locationbox", json!({"location": "+CP1", "corners": [[80.0, 80.0], [130.0, 130.0]]})).unwrap();
    verify(&mut h, "box drawn round the coil");
    let (c, _, item, _) = boxes(&h.doc())[0];
    h.activate(p2);
    h.run("setprop", json!({"aids": [c.hex()], "key": "location", "value": "+JB1"})).unwrap();
    verify(&mut h, "box relabelled, page 2 shown");
    h.activate(p1);
    let hd = h.handle_of(p1, item).hex();
    h.run("move", json!({"handles": [hd], "delta": [100.0, 0.0]})).unwrap();
    verify(&mut h, "box moved off the coil");
    h.run("u", Value::Null).unwrap();
    let hd = h.handle_of(p1, item).hex();
    h.run("erase", json!({"handles": [hd]})).unwrap();
    verify(&mut h, "box erased");
}

/// The main symbol moved into a location box: the device's location changes, and with it its tag
/// on page 2.
#[test]
fn moving_the_main_symbol_into_a_box_redraws_its_tags_on_other_pages() {
    let (mut h, p1, _, k) = two_page_device(0x24_7108);
    h.activate(p1);
    h.run("locationbox", json!({"location": "+CP1", "corners": [[180.0, 80.0], [230.0, 130.0]]})).unwrap();
    let handles = h.rep_handles(p1, k);
    h.run("move", json!({"handles": handles, "delta": [100.0, 0.0]})).unwrap();
    verify(&mut h, "coil moved into the box");
    h.run("u", Value::Null).unwrap();
    verify(&mut h, "undo");
}

/// Moving a page in the book changes nothing in the kept models that a rebuild would not.
#[test]
fn moving_pages_and_folders_keeps_the_models_equal_to_a_rebuild() {
    let mut h = H::new(0x24_7103);
    keep_models(&mut h);
    let p1 = h.first_page();
    place(&mut h, "coil", (100.0, 100.0));
    let f1: String = h.run("newfolder", json!({"name": "A"})).unwrap()["folder"].as_str().unwrap_or_default().to_string();
    let f2: String = h.run("newfolder", json!({"name": "B"})).unwrap()["folder"].as_str().unwrap_or_default().to_string();
    let p2: PageId = id(&h.run("newpage", json!({"title": "two", "folder": f1})).unwrap(), "page");
    place(&mut h, "coil", (100.0, 100.0));
    let p3: PageId = id(&h.run("newpage", json!({"title": "three", "folder": f2})).unwrap(), "page");
    place(&mut h, "coil", (100.0, 100.0));
    h.run("newpage", json!({"generated": "contents"})).unwrap();
    verify(&mut h, "set up");
    h.run("movepage", json!({"page": p1.hex(), "index": 3})).unwrap();
    verify(&mut h, "movepage");
    let _ = h.run("movefolder", json!({"folder": f2, "parent": null, "index": 1}));
    verify(&mut h, "movefolder");
    h.run("pageprops", json!({"page": p3.hex(), "number": null})).ok();
    verify(&mut h, "page number cleared");
    h.run("pageprops", json!({"page": p2.hex(), "number": "77"})).unwrap();
    verify(&mut h, "page renumbered");
    h.run("u", Value::Null).unwrap();
    verify(&mut h, "undo");
}

// ---------------------------------------------------------------- 2: translate and movement

fn outline(doc: &Document, item: ItemId) -> (Vec<Pt>, bool) {
    match &doc.items()[&item].kind {
        ItemKind::Primitive(Primitive::Polyline { vertices, closed, .. }) => (vertices.clone(), *closed),
        k => panic!("not a polyline: {k:?}"),
    }
}

/// Rotating, mirroring and scaling a box together with the devices inside keeps it a box, keeps
/// them inside (the box is still their context), and changes no stored location (the context does
/// not change, so no move proposal).
#[test]
fn rotating_mirroring_and_scaling_a_box_with_its_devices_keeps_them_inside() {
    let mut h = H::new(0x24_7201);
    keep_models(&mut h);
    let page = h.first_page();
    h.run("pageprops", json!({"location": "+PAGE"})).unwrap();
    let k1 = place(&mut h, "coil", (100.0, 100.0));
    let k2 = place(&mut h, "coil", (130.0, 110.0));
    let out = place(&mut h, "coil", (300.0, 200.0));
    let r = h.run("locationbox", json!({"location": "+JB1", "corners": [[80, 80], [160, 140]]})).unwrap();
    let (bc, item): (AidId, ItemId) = (id(&r, "aid"), id(&r, "item"));
    let stored = own(&h.doc());
    let sel = |h: &mut H| {
        let mut v = vec![h.handle_of(page, item).hex()];
        v.extend(h.rep_handles(page, k1));
        v.extend(h.rep_handles(page, k2));
        v
    };
    let cases: Vec<(&str, Value)> = vec![
        ("rotate", json!({"base": [120, 110], "angle": 90})),
        ("rotate", json!({"base": [0, 0], "angle": 33})),
        ("mirror", json!({"p1": [120, 0], "p2": [120, 10], "erase": true})),
        ("move", json!({"delta": [55, -15]})),
        ("scale", json!({"base": [120, 110], "factor": 1.5})),
    ];
    for (cmd, mut params) in cases {
        params["handles"] = json!(sel(&mut h));
        let res = h.run(cmd, params.clone());
        let doc = h.doc();
        assert!(ecad_electrical::locations::box_values(&doc, bc).is_some(), "{cmd}: the box is still a box");
        let (v, closed) = outline(&doc, item);
        assert!(closed && v.len() >= 4, "{cmd}: still a closed outline: {v:?}");
        assert_eq!(doc.items()[&item].style.linetype, ecad_model::palette::line::DASHDOT, "{cmd}");
        if res.is_ok() {
            for c in [k1, k2] {
                assert_eq!(context(&doc, c).value, s("+JB1"), "{cmd} {params}: {c:?} still inside");
            }
        }
        assert_eq!(context(&doc, out).value, s("+PAGE"), "{cmd}");
        assert_eq!(own(&doc), stored, "{cmd}: no stored location changed");
        verify(&mut h, cmd);
    }
}

/// Erasing a box together with the devices inside, then undoing, brings all back as it was.
#[test]
fn erasing_a_box_with_its_devices_and_undoing() {
    let mut h = H::new(0x24_7202);
    keep_models(&mut h);
    let page = h.first_page();
    let k1 = place(&mut h, "coil", (100.0, 100.0));
    let r = h.run("locationbox", json!({"location": "+JB1", "corners": [[80, 80], [160, 140]]})).unwrap();
    let (bc, item): (AidId, ItemId) = (id(&r, "aid"), id(&r, "item"));
    let before = h.doc();
    let mut handles = vec![h.handle_of(page, item).hex()];
    handles.extend(h.rep_handles(page, k1));
    h.run("erase", json!({"handles": handles})).unwrap();
    let doc = h.doc();
    assert!(!doc.aids().contains_key(&bc) && !doc.devices().contains_key(&k1));
    assert!(!doc.items().contains_key(&item), "the outline goes with the box");
    verify(&mut h, "erase both");
    h.run("u", Value::Null).unwrap();
    assert_eq!(h.doc(), before);
    verify(&mut h, "undo");
}

/// The box label is derived: erasing it alone deletes the box (it selects the box) or is refused;
/// either way nothing is left half done.
#[test]
fn erasing_the_box_label_alone_leaves_no_half_box() {
    let mut h = H::new(0x24_7203);
    keep_models(&mut h);
    let page = h.first_page();
    let k1 = place(&mut h, "coil", (100.0, 100.0));
    let r = h.run("locationbox", json!({"location": "+JB1", "corners": [[80, 80], [160, 140]]})).unwrap();
    let (bc, item): (AidId, ItemId) = (id(&r, "aid"), id(&r, "item"));
    let label = h
        .pv(|p, pg| pg.entities_of(p, page))
        .into_iter()
        .find(|e| matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if t.value == "+JB1"))
        .map(|e| e.handle);
    let Some(label) = label else { panic!("no +JB1 label drawn") };
    let res = h.run("erase", json!({"handles": [label.hex()]}));
    let doc = h.doc();
    let gone = !doc.aids().contains_key(&bc);
    assert_eq!(gone, !doc.items().contains_key(&item), "box and outline go together: {res:?}");
    if !gone {
        assert_eq!(ecad_electrical::locations::resolve(&doc, k1).value, s("+JB1"), "{res:?}");
    }
    verify(&mut h, "erase label");
}

/// Opening a box outline (PEDIT Open) leaves an open polyline. A location box is a closed
/// polyline: an open one must either be refused or stop giving its location.
#[test]
fn opening_a_box_outline_is_refused_or_ends_the_box() {
    let mut h = H::new(0x24_7204);
    keep_models(&mut h);
    let page = h.first_page();
    let k1 = place(&mut h, "coil", (100.0, 100.0));
    let r = h.run("locationbox", json!({"location": "+JB1", "corners": [[80, 80], [160, 140]]})).unwrap();
    let item: ItemId = id(&r, "item");
    let hd = h.handle_of(page, item).hex();
    let res = h.run("pedit", json!({"handle": hd, "option": "open"}));
    let doc = h.doc();
    let (_, closed) = outline(&doc, item);
    if !closed {
        assert_ne!(ecad_electrical::locations::resolve(&doc, k1).value, s("+JB1"), "an open outline still gives its location ({res:?})");
    }
    verify(&mut h, "pedit open");
}

/// Removing vertices of a box down to a line (grip removeVertex) never panics and never leaves a
/// box with fewer than 3 vertices giving a location.
#[test]
fn removing_box_vertices_down_to_a_line() {
    let mut h = H::new(0x24_7205);
    keep_models(&mut h);
    let page = h.first_page();
    let k1 = place(&mut h, "coil", (100.0, 100.0));
    let r = h.run("locationbox", json!({"location": "+JB1", "points": [[80, 80], [160, 80], [160, 140], [80, 140]]})).unwrap();
    let item: ItemId = id(&r, "item");
    for _ in 0..3 {
        let hd = h.handle_of(page, item).hex();
        let _ = h.run("grip.option", json!({"handle": hd, "index": 0, "option": "removeVertex"}));
        verify(&mut h, "removeVertex");
        let doc = h.doc();
        if let Some(i) = doc.items().get(&item)
            && let ItemKind::Primitive(Primitive::Polyline { vertices, .. }) = &i.kind
            && vertices.len() < 3
        {
            assert_ne!(ecad_electrical::locations::resolve(&doc, k1).value, s("+JB1"));
        }
    }
}

// ---------------------------------------------------------------- 3: CSV

/// End to end: hostile descriptions through `setprop` and `bom {path}` come out quoted and safe,
/// and parse back to the same cells.
#[test]
fn bom_csv_survives_hostile_values_end_to_end() {
    let tmp = tempfile::Builder::new().prefix("ecad-t024-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let mut h = H::new(0x24_7301);
    keep_models(&mut h);
    let k = place(&mut h, "coil", (100.0, 100.0));
    let nasty = "=HYPERLINK(\"x\",\"y\"), \"quoted\"\nnext";
    h.run("setprop", json!({"device": k.hex(), "key": "description", "value": nasty})).ok();
    h.run("partset", json!({"device": k.hex(), "made_by": {"company": "@evil", "part_number": "-1+2"}})).unwrap();
    let path = dir.join("bom.csv");
    h.run("bom", json!({"path": path.to_string_lossy()})).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let rows = parse_csv(text.trim_start_matches('\u{feff}'));
    assert_eq!(rows.len(), 2, "{text:?}");
    for cell in &rows[1] {
        assert!(!cell.starts_with(['=', '+', '-', '@']), "unsafe cell {cell:?} in {text:?}");
    }
    let stored = h.doc().devices()[&k].get("description").map(str::to_string);
    if let Some(d) = stored {
        assert!(rows[1].iter().any(|c| c.trim_start_matches('\'') == d.trim()), "{rows:?}");
    }
}

/// A minimal RFC 4180 reader for the probe.
fn parse_csv(t: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut q = false;
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match (q, c) {
            (true, '"') if it.peek() == Some(&'"') => {
                it.next();
                cell.push('"');
            }
            (true, '"') => q = false,
            (true, c) => cell.push(c),
            (false, '"') => q = true,
            (false, ',') => row.push(std::mem::take(&mut cell)),
            (false, '\r') if it.peek() == Some(&'\n') => {
                it.next();
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            (false, c) => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

// ---------------------------------------------------------------- 4: generated pages

/// The BOM page overflows by 44 rows a sheet; Total counts the sheets; adding devices adds a
/// sheet; every device is printed on some sheet (nothing cut off).
#[test]
fn bom_page_overflow_counts_sheets_and_loses_no_row() {
    let mut h = H::new(0x24_7401);
    keep_models(&mut h);
    let first = h.first_page();
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let bom: PageId = id(&h.run("newpage", json!({"generated": "bom-location"})).unwrap(), "page");
    h.activate(first);
    // 43 rows + 1 heading = 44: one sheet; one more device: two sheets.
    for i in 0..43 {
        bought(&mut h, "coil", (20.0 + f64::from(i % 10) * 35.0, 60.0 + f64::from(i / 10) * 30.0));
    }
    let n = |h: &mut H| {
        let doc = h.doc();
        let o = h.cfg(|p| p.reports().clone());
        (ecad_electrical::pages::generated::sheets_of(&doc, bom, Some(&o)), ecad_electrical::pages::generated::book_sheets_of(&doc, Some(&o)))
    };
    assert_eq!(n(&mut h), (1, 2));
    bought(&mut h, "coil", (20.0, 250.0));
    assert_eq!(n(&mut h), (2, 3));
    verify(&mut h, "overflow");
    // A second location adds a heading row.
    let doc = h.doc();
    let some = devices(&doc)[0];
    h.run("setprop", json!({"device": some.hex(), "key": "location", "value": "+CP2"})).unwrap();
    verify(&mut h, "second block");
    let doc = h.doc();
    let t = texts(&doc, bom);
    for c in devices(&doc) {
        let tag = ecad_electrical::devices::tags::tag_of(&doc, c).unwrap().to_string();
        assert!(t.iter().any(|x| x.split(", ").any(|y| y == tag)), "{tag} is on no sheet: {t:?}");
    }
    // The Total in the title block of an ordinary page counts the sheets.
    let total = ecad_electrical::pages::generated::book_sheets_of(&doc, Some(&ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK)));
    assert!(texts(&doc, first).contains(&total.to_string()), "{total}: {:?}", texts(&doc, first));
    // Undo back to one sheet.
    h.run("u", Value::Null).unwrap();
    h.run("u", Value::Null).unwrap();
    assert_eq!(n(&mut h), (2, 3), "the last coil has no part again: it is listed at the BOM's end");
    h.run("u", Value::Null).unwrap();
    assert_eq!(n(&mut h), (1, 2));
    verify(&mut h, "undo");
}

/// A BOM sheet that starts inside a location block repeats the block as `+CP1 (cont.)` and
/// then still takes 44 rows: 45 rows plus the header need 232 mm of the 230 mm drawing area, so
/// the last row hangs out of it, onto the title block.
#[test]
fn a_continued_bom_sheet_keeps_its_rows_inside_the_drawing_area() {
    let mut h = H::new(0x24_7405);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let first = h.first_page();
    let bom: PageId = id(&h.run("newpage", json!({"generated": "bom-location"})).unwrap(), "page");
    h.activate(first);
    // 1 heading + 88 rows: sheet 2 starts inside +CP1.
    for i in 0..88 {
        let at = json!([10.0 + f64::from(i % 12) * 30.0, 40.0 + f64::from(i / 12) * 30.0]);
        let c = h.s.execute("place", &json!({"symbol": "coil", "at": at})).unwrap();
        h.s.execute("partset", &json!({"device": c["device"], "made_by": {"part_number": format!("CT-{i}")}})).unwrap();
    }
    let doc = h.doc();
    let o = ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
    assert_eq!(ecad_electrical::pages::generated::sheets_of(&doc, bom, Some(&o)), 3);
    // Sheet 2 (x from 470 to 890 mm): the lowest content text's row must end inside the area.
    let bottom = ecad_engine::pages::generated::parts_of(&doc, bom, Some(&o))
        .into_iter()
        .filter(|p| p.layer == ecad_electrical::pages::generated::LAYER)
        .filter_map(|p| match p.kind {
            ecad_canvas::doc::EntityKind::Text(t) if t.insert.x > 470.0 && t.insert.x < 890.0 => Some(t.insert.y - 2.5),
            _ => None,
        })
        .fold(f64::INFINITY, f64::min);
    assert!(bottom >= 55.0 - 1e-6, "the last row of sheet 2 ends at y = {bottom} mm, below the drawing area (55 mm)");
}

/// The contents follow pages added, moved, renamed and removed (undo), and overflow onto a second
/// sheet past 44 pages, counted in Total.
#[test]
fn contents_follow_pages_and_overflow() {
    let mut h = H::new(0x24_7403);
    let first = h.first_page();
    h.run("renamepage", json!({"page": first.hex(), "title": "First"})).unwrap();
    let c: PageId = id(&h.run("newpage", json!({"generated": "contents"})).unwrap(), "page");
    let cover: PageId = id(&h.run("newpage", json!({"generated": "cover"})).unwrap(), "page");
    let p: PageId = id(&h.run("newpage", json!({"title": "Motors"})).unwrap(), "page");
    let t = texts(&h.doc(), c);
    assert!(t.contains(&"Motors".to_string()), "{t:?}");
    h.run("renamepage", json!({"page": p.hex(), "title": "Pumps"})).unwrap();
    let t = texts(&h.doc(), c);
    assert!(t.contains(&"Pumps".to_string()) && !t.contains(&"Motors".to_string()), "{t:?}");
    h.run("movepage", json!({"page": p.hex(), "index": 1})).unwrap();
    let doc = h.doc();
    let t = texts(&doc, c);
    let order: Vec<String> = ecad_model::document::book::Book::of(&doc).order.iter().map(|x| doc.pages()[x].title.to_string()).collect();
    let table = t.iter().position(|x| x == "Folder").map_or(&t[..], |i| &t[i..]);
    let shown: Vec<String> = table.iter().filter(|x| order.contains(x)).cloned().collect();
    assert_eq!(shown, order, "contents order vs book order");
    h.run("u", Value::Null).unwrap();
    h.run("u", Value::Null).unwrap();
    h.run("u", Value::Null).unwrap();
    let t = texts(&h.doc(), c);
    assert!(!t.contains(&"Pumps".to_string()) && !t.contains(&"Motors".to_string()), "page removed by undo: {t:?}");
    // 46 pages: two contents sheets; Total and the cover count 47 sheets.
    for i in 0..43 {
        h.run("newpage", json!({"title": format!("P{i}")})).unwrap();
    }
    let doc = h.doc();
    assert_eq!(doc.page_order().len(), 46);
    assert_eq!(ecad_electrical::pages::generated::sheets_of(&doc, c, None), 2);
    assert_eq!(ecad_electrical::pages::generated::book_sheets_of(&doc, None), 47);
    let t = texts(&doc, c);
    assert!(t.iter().any(|x| x == "Contents") && !t.iter().any(|x| x.ends_with("/2)")), "each page titled by the report: {t:?}");
    assert!(t.iter().any(|x| x == "P42"), "the last page is listed: {t:?}");
    // The cover draws blocks; its revisions are the issued rows, and it counts no sheets.
    let t = texts(&doc, cover);
    assert!(t.contains(&"Symbol legend".to_string()), "{t:?}");
}

/// The revision list shows every issued revision, newest first, and follows `undoissue`.
#[test]
fn revision_list_follows_issuerevision_and_undo() {
    let mut h = H::new(0x24_7404);
    let r: PageId = id(&h.run("newpage", json!({"generated": "revisions"})).unwrap(), "page");
    let cover: PageId = id(&h.run("newpage", json!({"generated": "cover"})).unwrap(), "page");
    h.run("issuerevision", json!({"rev": "1", "date": "2026-11-01", "description": "First, \"issue\"", "drawn": "CV"})).unwrap();
    h.run("projectprops", json!({"title": "x"})).unwrap();
    h.run("issuerevision", json!({"rev": "2", "date": "2026-11-12", "description": "Second", "drawn": "CV"})).unwrap();
    let doc = h.doc();
    let t = texts(&doc, r);
    let a = t.iter().position(|x| x == "2026-11-01");
    let b = t.iter().position(|x| x == "2026-11-12");
    assert!(a.is_some() && b.is_some() && b < a, "newest first: {t:?}");
    assert!(t.iter().any(|x| x.starts_with("First, \"issue\"")), "{t:?}");
    // The cover draws blocks; its revisions are the issued rows, and it counts no sheets.
    assert!(texts(&doc, cover).contains(&"2026-11-12".to_string()), "{:?}", texts(&doc, cover));
    h.run("undoissue", json!({})).unwrap();
    let doc = h.doc();
    let t = texts(&doc, r);
    assert!(!t.contains(&"Second".to_string()) && t.contains(&"2026-11-01".to_string()), "{t:?}");
    assert!(!texts(&doc, cover).contains(&"2026-11-12".to_string()), "the cover drops the undone issue");
    // 45 issued revisions: two sheets.
    for i in 0..45 {
        h.run("projectprops", json!({"title": format!("t{i}")})).unwrap();
        // Letters from CV on: ones the earlier issues in this test did not use.
        let rev = ecad_model::RevScheme::default().show(ecad_model::Rev { stage: 0, n: 100 + i });
        h.run("issuerevision", json!({"rev": rev, "description": "d", "drawn": "CV"})).unwrap();
    }
    let doc = h.doc();
    assert_eq!(ecad_electrical::pages::generated::sheets_of(&doc, r, None), 2);
}

// ---------------------------------------------------------------- 5: files and branches

struct TempDir(std::path::PathBuf);
impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-t024-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Run a command without the harness's one-transaction check (switching branches replaces the
/// ledger), then the project checks.
fn raw(h: &mut H, cmd: &str, params: Value) -> Result<Value, String> {
    let r = h.s.execute(cmd, &params).map_err(|e| e.to_string());
    h.check();
    r
}

/// Boxes, own locations, page and project locations and generated pages survive save and reopen;
/// the reports are the same after reopening. k1 took the project's +CP1 when placed and keeps it
/// inside the +JB1 box drawn later (its context).
#[test]
fn save_and_reopen_keep_boxes_locations_and_generated_pages() {
    let d = TempDir::new("reopen");
    let mut h = H::new(0x24_7501);
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let k1 = place(&mut h, "coil", (100.0, 100.0));
    let k2 = place(&mut h, "coil", (300.0, 200.0));
    h.run("locationbox", json!({"location": "+JB1", "points": [[80, 80], [160, 80], [170, 120], [80, 140]]})).unwrap();
    h.run("setprop", json!({"device": k2.hex(), "key": "location", "value": "+CP9"})).unwrap();
    for g in ["cover", "contents", "revisions", "bom-location"] {
        h.run("newpage", json!({"generated": g})).unwrap();
    }
    let path = d.path("t.ecad");
    h.run("saveas", json!({"path": path})).unwrap();
    let doc = h.doc();
    let bom = h.run("bom", json!({})).unwrap()["rows"].clone();
    let wires = h.run("wirelist", json!({})).unwrap()["rows"].clone();
    close_all(&mut h.s);
    let mut h2 = reopen(&path, 0x24_7502);
    assert_eq!(h2.doc(), doc);
    assert!(!h2.p(|p| p.unsaved()));
    let d2 = h2.doc();
    assert_eq!(context(&d2, k1).value, s("+JB1"));
    assert_eq!(
        (ecad_electrical::locations::resolve(&d2, k1).value, ecad_electrical::locations::resolve(&d2, k1).source),
        (s("+CP1"), Source::Device)
    );
    assert_eq!(ecad_electrical::locations::resolve(&d2, k2).source, Source::Device);
    assert_eq!(ecad_electrical::locations::resolve(&d2, k2).value, s("+CP9"));
    assert_eq!(h2.run("bom", json!({})).unwrap()["rows"], bom);
    assert_eq!(h2.run("wirelist", json!({})).unwrap()["rows"], wires);
    h2.check();
    // Editing after reopening still goes through the update map.
    keep_models(&mut h2);
    let item = boxes(&d2)[0].2;
    let p = d2.page_order()[0];
    h2.activate(p);
    let hd = h2.handle_of(p, item).hex();
    h2.run("move", json!({"handles": [hd], "delta": [0, 200]})).unwrap();
    verify(&mut h2, "move after reopen");
    assert_eq!(context(&h2.doc(), k1).value, s("+CP1"), "the project's location proposes once the box has gone");
}

/// A project with no location data opens with no change: nothing written, no unsaved mark, no
/// warning rows; devices show inherited locations only.
#[test]
fn a_project_without_location_data_opens_unchanged() {
    let d = TempDir::new("old");
    let mut h = H::new(0x24_7503);
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    place(&mut h, "coil", (100.0, 100.0));
    h.run("pageprops", json!({"location": "+OLD"})).unwrap();
    h.run("pline", json!({"vertices": pts(&[(0.0, 0.0), (60.0, 0.0), (60.0, 40.0), (0.0, 40.0)]), "closed": true})).unwrap();
    let path = d.path("old.ecad");
    h.run("saveas", json!({"path": path})).unwrap();
    let doc = h.doc();
    let head = h.head();
    close_all(&mut h.s);
    let mut h2 = reopen(&path, 0x24_7504);
    assert_eq!(h2.doc(), doc);
    assert_eq!(h2.head(), head);
    assert!(!h2.p(|p| p.unsaved()));
    // A plain closed polyline is not a box.
    assert!(boxes(&h2.doc()).is_empty());
    let checks = ecad_engine::checks::all(&h2.doc(), 1e-6);
    assert!(
        checks.iter().all(|c| !matches!(
            c.kind,
            ecad_electrical::checks::Kind::LocationUnused | ecad_electrical::checks::Kind::BoxCrosses | ecad_electrical::checks::Kind::BoxesOverlap
        )),
        "{checks:?}"
    );
    keep_models(&mut h2);
    verify(&mut h2, "old project");
    assert!(!h2.p(|p| p.unsaved()), "showing the reports writes nothing");
}

/// The golden project file (no location records) opens and its reports build without error.
#[test]
fn the_golden_project_opens_and_reports_build() {
    let d = TempDir::new("golden");
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ecad-file/tests/golden/project.ecad");
    let path = d.path("golden.ecad");
    std::fs::copy(&src, &path).unwrap();
    let mut h = reopen(&path, 0x24_7505);
    let head = h.head();
    keep_models(&mut h);
    verify(&mut h, "golden");
    for cmd in ["bom", "wirelist", "cablelist"] {
        h.run(cmd, json!({})).unwrap();
    }
    assert_eq!(h.head(), head, "reading records nothing");
}

/// A box edited on a branch and on main: merging gives a valid box, consistent models and the
/// devices' contexts from the merged outline (a device's stored value, if any, is one a box proposed
/// on one side).
#[test]
fn merging_a_branch_with_a_box_edited_on_both_sides() {
    let d = TempDir::new("merge");
    let mut h = H::new(0x24_7506);
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    let page = h.first_page();
    let k1 = place(&mut h, "coil", (100.0, 100.0));
    let k2 = place(&mut h, "coil", (250.0, 100.0));
    let r = h.run("locationbox", json!({"location": "+JB1", "corners": [[80, 80], [160, 140]]})).unwrap();
    let (bc, item): (AidId, ItemId) = (id(&r, "aid"), id(&r, "item"));
    h.run("saveas", json!({"path": d.path("m.ecad")})).unwrap();
    // Branch: move the box over k2 and relabel it.
    raw(&mut h, "branch", json!({"name": "B", "switch": true})).unwrap();
    h.activate(page);
    let hd = h.handle_of(page, item).hex();
    h.run("move", json!({"handles": [hd], "delta": [150, 0]})).unwrap();
    h.run("setprop", json!({"aids": [bc.hex()], "key": "location", "value": "+JB2"})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "main", "save": true})).unwrap();
    // Main: stretch the same box and give it another label.
    h.activate(page);
    let hd = h.handle_of(page, item).hex();
    h.run("grip.stretch", json!({"handle": hd, "index": 2, "to": [200, 160]})).unwrap();
    h.run("setprop", json!({"aids": [bc.hex()], "key": "location", "value": "+JB3"})).unwrap();
    h.run("qsave", Value::Null).unwrap();
    keep_models(&mut h);
    let v = raw(&mut h, "merge", json!({"from": "B", "preview": true})).unwrap();
    let mut choices = serde_json::Map::new();
    for c in v["conflicts"].as_array().cloned().unwrap_or_default() {
        if let Some(i) = c["id"].as_str() {
            choices.insert(i.to_string(), json!("branch"));
        }
    }
    raw(&mut h, "merge", json!({"from": "B", "choices": choices, "close": false})).unwrap();
    let doc = h.doc();
    assert!(ecad_electrical::locations::box_values(&doc, bc).is_some());
    let b = ecad_electrical::locations::boxes_on(&doc, page);
    assert_eq!(b.len(), 1, "one box after the merge");
    assert!(b[0].vertices.len() >= 3);
    for c in [k1, k2] {
        let want = ecad_electrical::locations::innermost(
            &b,
            ecad_electrical::locations::anchor(&doc, &doc.representations()[&ecad_electrical::symbols::reps::goto(&doc, c, None).unwrap()]).unwrap(),
        )
        .and_then(|x| x.location.clone());
        assert_eq!(context(&doc, c).value, want, "{c:?}");
        let stored = ecad_electrical::locations::resolve(&doc, c).value;
        assert!(stored.is_none() || ["+JB1", "+JB2", "+JB3"].contains(&stored.as_deref().unwrap_or_default()), "{c:?}: {stored:?}");
    }
    verify(&mut h, "after merge");
    raw(&mut h, "undomerge", json!({})).unwrap();
    verify(&mut h, "after undomerge");
    // Update the branch from main (the other direction), with the same edits.
    raw(&mut h, "switchbranch", json!({"branch": "B", "save": true})).unwrap();
    keep_models(&mut h);
    let v = raw(&mut h, "merge", json!({"from": "main", "into": "B", "preview": true}));
    if let Ok(v) = v {
        let mut choices = serde_json::Map::new();
        for c in v["conflicts"].as_array().cloned().unwrap_or_default() {
            if let Some(i) = c["id"].as_str() {
                choices.insert(i.to_string(), json!("main"));
            }
        }
        let _ = raw(&mut h, "merge", json!({"from": "main", "into": "B", "choices": choices, "close": false}));
        verify(&mut h, "after update from main");
        let doc = h.doc();
        assert_eq!(ecad_electrical::locations::boxes_on(&doc, page).len(), 1);
    }
}

// ---------------------------------------------------------------- 6: Print Book

/// Print Book of a project of more than 10 pages, every kind of generated page included, returns
/// one base64 PDF with one page per sheet.
#[test]
fn printbook_of_more_than_ten_pages_returns_one_pdf_with_every_sheet() {
    ecad_engine::export::printbook::install_io();
    let mut h = H::new(0x24_7601);
    h.run("projectprops", json!({"title": "Big", "location": "+CP1"})).unwrap();
    for g in ["cover", "contents", "revisions", "bom-location"] {
        h.run("newpage", json!({"generated": g})).unwrap();
    }
    for i in 0..9 {
        h.run("newpage", json!({"title": format!("P{i}")})).unwrap();
        place(&mut h, "coil", (100.0, 100.0));
    }
    let v = h.run("printbook", json!({})).unwrap();
    assert_eq!(v["sheets"], 14, "{v}");
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 1, "{v}");
    let data = files[0]["data"].as_str().unwrap();
    let bytes = b64(data);
    assert!(bytes.starts_with(b"%PDF"), "a PDF");
    assert_eq!(files[0]["bytes"].as_u64(), Some(bytes.len() as u64), "bytes counts the decoded PDF");
    let text = String::from_utf8_lossy(&bytes);
    let pages = text.matches("/Type /Page\n").count()
        + text.matches("/Type /Page ").count()
        + text.matches("/Type/Page/").count()
        + text.matches("/Type /Page>").count();
    assert!(pages == 14 || text.contains("/Count 14"), "14 pages in the PDF ({pages})");
    // A page list in book order and an unknown number.
    let v = h.run("printbook", json!({"scope": {"pages": "6-8, 99"}})).unwrap();
    assert_eq!(v["sheets"], 3, "{v}");
    assert_eq!(v["unknown"], json!(["99"]));
    let e = h.run("printbook", json!({"scope": {"pages": "99"}})).unwrap_err();
    assert!(e.to_lowercase().contains("no page"), "{e}");
}

fn b64(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let Some(v) = val(c) else { continue };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}
