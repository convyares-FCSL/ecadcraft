//! The cable-type and fuse lists, revision dates and a cover drawn on, on the demo (docs/user/reports.md, "Cable types"
//! and "Fuses"; docs/user/pages.md, "The cover"): what each list holds, what a fuse supplies typed or worked out (and
//! marked so), a revision's checked date, and that a cover keeps what is drawn on it while a report page refuses it.

use ecad_model::{DeviceId, PageId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Result<Value, String> {
    let r = h.state_mut().cad.run(id, p).map_err(|e| e.to_string());
    h.run_steps(2);
    r
}

fn id(v: &Value, key: &str) -> u128 {
    let s = v[key].as_str().unwrap();
    u128::from_str_radix(s.rsplit('-').next().unwrap_or(s), 16).unwrap()
}

fn page(h: &mut H, params: Value) -> PageId {
    let p = PageId(id(&run(h, "newpage", params).unwrap(), "page"));
    h.state_mut().show_page(p).unwrap();
    h.run_steps(2);
    p
}

#[test]
fn the_cable_type_list_counts_the_demo_cable_by_its_type() {
    let (mut h, _, _) = demo("lists-types");
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"length": 12}})).unwrap();
    let rows = ecad_electrical::reports::cable_types::rows(&doc(&mut h));
    let typed = rows.iter().find(|r| r.cable_type.is_some()).expect("-W01's type has a row");
    assert_eq!(typed.cables, 1);
    assert!(typed.length > 11.0, "its typed length is summed: {typed:?}");
}

#[test]
fn a_fuse_says_what_it_supplies_typed_or_marked_as_worked_out() {
    let (mut h, _, _) = demo("lists-fuses");
    page(&mut h, json!({"title": "Fuses drawn"}));
    let bank = DeviceId(id(&run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"})).unwrap(), "device"));
    run(&mut h, "setprop", json!({"device": bank.hex(), "key": "serves.1", "value": "Control circuit"})).unwrap();
    let rows = ecad_electrical::reports::fuses::rows(&doc(&mut h));
    let mine: Vec<_> = rows.iter().filter(|r| r.device == bank).collect();
    assert_eq!(mine.len(), 4, "one row per output");
    assert!(mine[0].supplies == "Control circuit" && !mine[0].derived, "{:?}", mine[0]);
    // An output with nothing typed is never shown as typed text.
    assert!(mine[1..].iter().all(|r| r.supplies.is_empty() || (r.derived && r.supplies.starts_with("(feeds"))), "{mine:?}");
    // An output the bank lacks is refused; nothing written.
    assert!(run(&mut h, "setprop", json!({"device": bank.hex(), "key": "serves.9", "value": "x"})).is_err());
}

#[test]
fn a_revision_keeps_its_checked_date() {
    let (mut h, _, _) = demo("lists-revision");
    run(&mut h, "revision", json!({"description": "Pump starter added", "fields": {"checked_date": "2026-03-11"}})).unwrap();
    let d = doc(&mut h);
    let pending = ecad_electrical::releases::revisions::pending(&d).expect("the pending row");
    assert_eq!(pending.get("checked_date"), "2026-03-11");
    assert!(d.project().revisions.iter().any(|r| r.checked_date.is_some()), "stored as a date, not a custom field");
    assert!(run(&mut h, "revision", json!({"fields": {"approved_date": "11 March"}})).is_err(), "only YYYY-MM-DD is a date");
}

#[test]
fn a_cover_keeps_what_is_drawn_on_it_and_a_report_page_refuses_it() {
    let (mut h, _, _) = demo("lists-cover");
    let cover = page(&mut h, json!({"generated": "cover"}));
    run(&mut h, "line", json!({"points": [[50, 100], [80, 100]]})).unwrap();
    assert!(doc(&mut h).items_on(cover).count() > 0, "the line drawn on the cover is kept");
    page(&mut h, json!({"generated": "fuses"}));
    assert!(run(&mut h, "line", json!({"points": [[50, 100], [80, 100]]})).is_err(), "a report page is generated");
}

#[test]
fn a_cable_type_names_its_supplier_for_the_lists() {
    let (mut h, _, _) = demo("lists-supplier");
    // -W01's cable type gives it a supplier; a cable's own supplier wins over its type's.
    run(
        &mut h,
        "setstyle",
        json!({"catalogue": "cable", "name": "H07RN-F 4G1.5", "fields": {"supplier": "Cable Shop", "article_number": "CS-4G15"}}),
    )
    .unwrap();
    let d = doc(&mut h);
    let w01 = d.cables_tagged("-W01")[0];
    assert_eq!(ecad_electrical::cables::supplier_of(&d, w01), ("Cable Shop".into(), "CS-4G15".into()));
    let rows = ecad_electrical::reports::cable_types::rows(&d);
    assert!(rows.iter().any(|r| r.supplier == "Cable Shop" && r.supplier_part == "CS-4G15"), "{rows:?}");
    run(&mut h, "cableedit", json!({"cable": "-W01", "set": {"supplier": "Local Wholesale"}})).unwrap();
    assert_eq!(ecad_electrical::cables::supplier_of(&doc(&mut h), w01).0, "Local Wholesale");
}
