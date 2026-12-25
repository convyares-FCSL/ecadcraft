//! Texts written upwards beside what they name, on the demo project: a device's tag block turned a quarter with
//! `textplace`, and a location box's label giving its location's description, placed along one of its edges.

use ecad_app::shell::app::App;
use ecad_model::Document;
use serde_json::{Value, json};

fn demo_app(tag: &str) -> (tempfile::TempDir, App) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-turned-texts-{tag}-")).tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut t = App::new(None).unwrap();
    t.close_project();
    t.open_project(&path).unwrap();
    (tmp, t)
}

fn doc(t: &mut App) -> Document {
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

/// The `pagetexts` row of the tag that reads `tag` on `page`.
fn tag_row(t: &mut App, page: ecad_model::PageId, tag: &str) -> Value {
    let rows = t.cad.run("pagetexts", json!({"page": page})).unwrap();
    rows["texts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "tag" && r["value"].as_str().is_some_and(|v| v.ends_with(tag)))
        .cloned()
        .unwrap_or_else(|| panic!("{tag} on its page"))
}

/// Width and height of a `pagetexts` row's box.
fn size(row: &Value) -> (f64, f64) {
    let b = &row["box"];
    let n = |i: usize, j: usize| b[i][j].as_f64().unwrap();
    ((n(1, 0) - n(0, 0)).abs(), (n(1, 1) - n(0, 1)).abs())
}

#[test]
fn a_tag_block_turned_a_quarter_reads_upwards_beside_its_symbol() {
    let (_tmp, mut t) = demo_app("tag");
    let d = doc(&mut t);
    let k1 = d.devices().keys().copied().find(|c| ecad_electrical::devices::tags::tag_of(&d, *c) == Some("-K01")).expect("-K01");
    let (rep, r) = d.representations_of(ecad_model::Subject::Device(k1)).find(|(_, r)| r.form == ecad_model::Form::Symbol).expect("-K01's symbol");
    let page = r.page;
    let before = tag_row(&mut t, page, "K01");
    let (w, h) = size(&before);
    assert!(w > h, "the tag reads across before it is turned: {w} x {h}");
    let reply = t.cad.run("textplace", json!({"representation": rep, "rotation": 90})).unwrap();
    assert_eq!(reply["rotation"], 90, "the reply gives the turn: {reply}");
    let after = tag_row(&mut t, page, "K01");
    let (w, h) = size(&after);
    assert!(h > w, "a turned tag reads upwards: {w} x {h}");
    assert_eq!(after["rotation"], 90, "pagetexts gives the turn: {after}");
    // Back upright.
    t.cad.run("textplace", json!({"representation": rep, "rotation": 0})).unwrap();
    let (w, h) = size(&tag_row(&mut t, page, "K01"));
    assert!(w > h, "upright again: {w} x {h}");
}

#[test]
fn a_location_box_label_gives_the_description_and_goes_up_its_right_edge() {
    let (_tmp, mut t) = demo_app("box");
    t.cad.run("designationedit", json!({"aspect": "location", "code": "JB1", "description": "Junction box"})).unwrap();
    let d = doc(&mut t);
    let b = d
        .page_order()
        .iter()
        .flat_map(|p| ecad_electrical::locations::boxes_on(&d, *p))
        .find(|b| b.location.as_deref().is_some_and(|l| l.contains("JB1")))
        .expect("the demo's +JB1 box");
    let label = |d: &Document| ecad_electrical::locations::labels_on_page(d, b.page).into_iter().find(|l| l.rep == b.rep).expect("the box's label");
    let l = label(&d);
    assert!(l.text.contains("JB1") && l.text.contains("Junction box"), "the code and its description: {}", l.text);
    assert!(l.at.x < (b.lo.x + b.hi.x) / 2.0 && l.rotation.is_upright(), "by default inside the top-left corner, upright: {l:?}");
    t.cad.run("textplace", json!({"representation": b.rep, "kind": "box_label", "anchor": "e", "rotation": 90})).unwrap();
    let l = label(&doc(&mut t));
    assert!(l.at.x > (b.lo.x + b.hi.x) / 2.0 && l.at.x <= b.hi.x, "along the right edge, inside the box: {l:?} in {:?}–{:?}", b.lo, b.hi);
    assert!(!l.rotation.is_upright(), "reading upwards: {l:?}");
    // Back in its corner.
    t.cad.run("textplace", json!({"representation": b.rep, "kind": "box_label", "reset": true, "rotation": 0})).unwrap();
    let l = label(&doc(&mut t));
    assert!(l.at.x < (b.lo.x + b.hi.x) / 2.0 && l.rotation.is_upright(), "back in the top-left corner: {l:?}");
}
