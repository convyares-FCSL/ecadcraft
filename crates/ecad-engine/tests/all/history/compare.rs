//! Compare: each thing a person did is one row in their words, whatever records it changed.

use super::branches_and_versions::{TempDir, raw, saved};
use crate::common::{H, id, pts};

use ecad_electrical::releases::compare::{Kind, Outline, Row, rows};
use ecad_model::{DeviceId, PageId, Pt, WireId};
use serde_json::json;

/// A project issued as Rev 1: a relay coil wired to a second one, with a third beside them.
struct Issued {
    h: H,
    _dir: TempDir,
    page: PageId,
    coils: [DeviceId; 3],
    wire: WireId,
}

fn at(h: &mut H, page: PageId, d: DeviceId, i: usize) -> Pt {
    let doc = h.doc();
    let mut v: Vec<Pt> = ecad_model::connectivity::derive::connection_point_positions(&doc, page)
        .into_iter()
        .filter(|(t, _, _)| doc.connection_points()[t].device() == Some(d))
        .map(|x| x.2)
        .collect();
    v.sort_by(|a, b| b.y.total_cmp(&a.y));
    v[i]
}

fn issued(tag: &str, seed: u64) -> Issued {
    let dir = TempDir::new(tag);
    let (mut h, _) = saved(&dir, seed);
    let page = h.first_page();
    let coils = [200.0, 240.0, 280.0].map(|x| id::<DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [x, 200]})).unwrap(), "device"));
    let ends = [at(&mut h, page, coils[0], 0), at(&mut h, page, coils[1], 0)];
    let up = ends[0].y + 20.0;
    let points = [(ends[0].x, ends[0].y), (ends[0].x, up), (ends[1].x, up), (ends[1].x, ends[1].y)];
    let wire = id(&h.run("wire", json!({"points": pts(&points)})).unwrap(), "wire");
    h.run("revision", json!({"description": "First issue"})).unwrap();
    h.run("issuerevision", json!({"drawn": "CV"})).unwrap();
    Issued { h, _dir: dir, page, coils, wire }
}

/// A row as a person reads it.
fn say(r: &Row) -> String {
    let field = if r.field.is_empty() { String::new() } else { format!(" {}: {} > {}", r.field, r.was, r.now) };
    format!("{} {}{field}", r.thing.english(), r.kind.words())
}

/// The rows since Rev 1.
fn since(h: &mut H) -> Vec<Row> {
    raw(h, "comparerevisions", json!({"from": "1"})).unwrap();
    h.p(|p| p.compared_rows()).unwrap()
}

fn said(h: &mut H) -> Vec<String> {
    since(h).iter().map(say).collect()
}

fn tag(h: &mut H, d: DeviceId) -> String {
    ecad_electrical::devices::tags::tag_words(&h.doc(), d)
}

fn move_by(h: &mut H, page: PageId, d: DeviceId, delta: [f64; 2]) {
    let handles = h.rep_handles(page, d);
    raw(h, "move", json!({"handles": handles, "delta": delta})).unwrap();
}

#[test]
fn nothing_changed_is_no_rows() {
    let mut x = issued("compare-none", 0x0009_0001);
    assert_eq!(said(&mut x.h), Vec::<String>::new());
}

#[test]
fn a_symbol_moved_a_grid_step_is_one_row_with_none_for_its_lines() {
    let mut x = issued("compare-move", 0x0009_0002);
    move_by(&mut x.h, x.page, x.coils[0], [5.0, 0.0]);
    let t = tag(&mut x.h, x.coils[0]);
    assert_eq!(said(&mut x.h), [format!("{t} Moved")]);
    let r = since(&mut x.h).remove(0);
    assert_eq!(r.page, Some(x.page));
    assert!(matches!(r.marks[0].outline, Outline::Box(lo, hi) if lo.x < hi.x), "{:?}", r.marks);
}

#[test]
fn a_wire_put_on_another_device_says_where_it_goes_now() {
    let mut x = issued("compare-rewire", 0x0009_0003);
    let to = at(&mut x.h, x.page, x.coils[2], 0);
    // The grips of its four corners, with one between each two: the last is its end.
    let line = x.h.route_handle(x.page, x.wire);
    raw(&mut x.h, "grip.stretch", json!({"handle": line.hex(), "index": 6, "to": [to.x, to.y]})).unwrap();
    let (b, c) = (tag(&mut x.h, x.coils[1]), tag(&mut x.h, x.coils[2]));
    let rows = said(&mut x.h);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].starts_with("Wire ") && rows[0].contains(&format!("Changed Goes to: {b}:")) && rows[0].contains(&format!("> {c}:")), "{rows:?}");
}

#[test]
fn devices_and_wires_added_and_removed_are_one_row_each() {
    let mut x = issued("compare-add", 0x0009_0004);
    let new = id::<DeviceId>(&raw(&mut x.h, "place", json!({"symbol": "coil", "at": [340, 200]})).unwrap(), "device");
    let (added, gone) = (tag(&mut x.h, new), tag(&mut x.h, x.coils[2]));
    let handles = x.h.rep_handles(x.page, x.coils[2]);
    raw(&mut x.h, "erase", json!({"handles": handles})).unwrap();
    let rows = since(&mut x.h);
    let mut words: Vec<String> = rows.iter().map(say).collect();
    words.sort();
    let mut want = vec![format!("{added} Added"), format!("{gone} Removed")];
    want.sort();
    assert_eq!(words, want);
    assert!(rows.iter().all(|r| r.page == Some(x.page) && r.marks.len() == 1), "{rows:?}");
}

#[test]
fn a_field_says_what_it_was_and_what_it_is() {
    let mut x = issued("compare-field", 0x0009_0005);
    let d = x.coils[0].hex();
    raw(&mut x.h, "setprop", json!({"device": d, "key": "description", "value": "Pump on"})).unwrap();
    raw(&mut x.h, "setprop", json!({"device": d, "key": "manufacturer_part_no", "value": "LC1D09"})).unwrap();
    let t = tag(&mut x.h, x.coils[0]);
    let rows = said(&mut x.h);
    assert!(rows.contains(&format!("{t} Changed Description:  > Pump on")), "{rows:?}");
    assert!(rows.contains(&format!("{t} Changed Manufacturer Part No:  > LC1D09")), "{rows:?}");
}

#[test]
fn two_issued_revisions_are_compared_and_the_command_answers_in_words() {
    let mut x = issued("compare-two", 0x0009_0006);
    move_by(&mut x.h, x.page, x.coils[0], [5.0, 0.0]);
    raw(&mut x.h, "revision", json!({"description": "Second"})).unwrap();
    raw(&mut x.h, "issuerevision", json!({"drawn": "CV"})).unwrap();
    move_by(&mut x.h, x.page, x.coils[1], [5.0, 0.0]);
    let (a, b) = (tag(&mut x.h, x.coils[0]), tag(&mut x.h, x.coils[1]));
    let head = x.h.head();
    let v = raw(&mut x.h, "comparerevisions", json!({"from": "1", "to": "2"})).unwrap();
    assert_eq!((&v["from"], &v["to"], &v["total"]), (&json!("1"), &json!("2"), &json!(1)), "{v}");
    assert_eq!((&v["changes"][0]["thing"], &v["changes"][0]["change"]), (&json!(a), &json!("moved")), "{v}");
    let v = raw(&mut x.h, "comparerevisions", json!({"from": "2"})).unwrap();
    assert_eq!((&v["total"], &v["changes"][0]["thing"]), (&json!(1), &json!(b)), "{v}");
    let v = raw(&mut x.h, "comparerevisions", json!({"from": "1", "limit": 1})).unwrap();
    assert_eq!((v["total"].clone(), v["changes"].as_array().unwrap().len()), (json!(2), 1), "{v}");
    assert_eq!(x.h.head(), head, "nothing is recorded");
    let e = raw(&mut x.h, "comparerevisions", json!({"from": "9"})).unwrap_err();
    assert_eq!(e, "Rev 9 has not been issued.");
    assert_eq!(raw(&mut x.h, "closecompare", json!({})).unwrap(), json!({"closed": "1"}));
    assert_eq!(x.h.p(|p| p.compared_rows()), None);
}

/// Whichever way round two states are compared, what is added one way is removed the other.
#[test]
fn the_other_way_round_added_and_removed_change_places() {
    let mut x = issued("compare-back", 0x0009_0007);
    let from = x.h.doc();
    raw(&mut x.h, "place", json!({"symbol": "coil", "at": [340, 200]})).unwrap();
    raw(&mut x.h, "newpage", json!({"title": "More"})).unwrap();
    let to = x.h.doc();
    let kinds = |v: Vec<Row>| v.into_iter().map(|r| (r.thing.english(), r.kind)).collect::<Vec<_>>();
    let (there, back) = (kinds(rows(&from, &to)), kinds(rows(&to, &from)));
    assert_eq!(there.len(), 2, "{there:?}");
    assert!(there.iter().all(|r| r.1 == Kind::Added) && back.iter().all(|r| r.1 == Kind::Removed), "{there:?} {back:?}");
}
