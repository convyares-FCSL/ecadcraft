//! The clipboard keeps the page objects were copied from: a paste reads that copy, not the live project.

use crate::common::{H, id};
use ecad_model::{DeviceId, ItemKind, PageId, Primitive, RouteEnd, Subject};
use serde_json::json;

/// A symbol copied to the clipboard and then erased from the page still pastes as a device of the same definition, with its
/// connection points.
#[test]
fn a_symbol_erased_after_it_was_copied_still_pastes_whole() {
    let mut h = H::new(0xC11B);
    let p1 = h.first_page();
    // A second one keeps the symbol's drawing block on the page once the first is erased.
    h.run("place", json!({"at": [200, 10]})).unwrap();
    let placed: DeviceId = id(&h.run("place", json!({"at": [100, 10]})).unwrap(), "device");
    let definition = h.doc().devices()[&placed].definition;
    let item = h.symbol_item(placed);
    let sym = h.handle_of(p1, item);
    h.run("copyclip", json!({"handles": [sym.hex()]})).unwrap();
    h.run("erase", json!({"handles": [sym.hex()]})).unwrap();
    let before = h.doc();
    assert_eq!(before.representations_of(Subject::Device(placed)).count(), 0, "the symbol is erased from the page");
    let base = h.s.clipboard.as_ref().unwrap().base;
    h.run("pasteclip", json!({"at": [base.x, base.y - 60.0]})).unwrap();
    let doc = h.doc();
    let pasted: Vec<&DeviceId> = doc.devices().keys().filter(|d| !before.devices().contains_key(d)).collect();
    assert_eq!(pasted.len(), 1, "one device pasted");
    assert_eq!(doc.devices()[pasted[0]].definition, definition, "same definition");
    assert_eq!(doc.connection_points_of(*pasted[0]).count(), 2, "with its connection points");
}

/// A device drawn as several symbols on the page is one device when they are copied together, so its parts are bought once
/// more and not once for each symbol.
#[test]
fn symbols_of_one_device_copied_together_are_one_device() {
    let mut h = H::new(0xC11C);
    let page = h.first_page();
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [40, 60]})).unwrap(), "device");
    h.run("place", json!({"symbol": "no", "device": k.hex(), "at": [80, 60]})).unwrap();
    h.run("partset", json!({"device": k.hex(), "manufacturer": "Generic", "manufacturer_part_no": "CT-9A"})).unwrap();
    let handles = h.rep_handles(page, k);
    let before = h.doc();
    h.run("copy", json!({"handles": handles, "delta": [0, 80]})).unwrap();
    let doc = h.doc();
    let made: Vec<&DeviceId> = doc.devices().keys().filter(|d| !before.devices().contains_key(d)).collect();
    assert_eq!(made.len(), 1, "one device copied");
    assert_eq!(doc.representations_of(Subject::Device(*made[0])).count(), 2, "with both its symbols");
    assert_eq!(doc.connection_points_of(*made[0]).count(), before.connection_points_of(k).count(), "each connection point once");
    let bom = h.run("bom", json!({})).unwrap();
    let row = bom["rows"].as_array().unwrap().iter().find(|r| r["manufacturer_part_no"] == "CT-9A").unwrap();
    assert_eq!(row["qty"].to_string().trim_matches('"'), "2");
}

/// A symbol, the wire on it and a text pasted onto another page than theirs are new ones there: the wire lands on the copy, and
/// the copy takes the location that page is in.
#[test]
fn what_was_copied_on_one_page_pastes_onto_another() {
    let mut h = H::new(0xC11D);
    let first = h.first_page();
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [40, 60]})).unwrap(), "device");
    let foot = h.doc().connection_points_of(k).last().unwrap().0;
    let at = h.connection_point_pos(first, foot);
    h.run("wire", json!({"points": [[at.x, at.y], [at.x, at.y - 30.0]]})).unwrap();
    h.run("text", json!({"text": "Sump pump", "at": [60, 60]})).unwrap();
    let handles: Vec<String> = h.pv(|p, pg| pg.entities_of(p, first)).iter().map(|e| e.handle.hex()).collect();
    h.run("copyclip", json!({"handles": handles})).unwrap();
    // The project knows +CP1 by another device there.
    let other: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [200, 60]})).unwrap(), "device");
    h.run("setlocation", json!({"device": other.hex(), "value": "+CP1"})).unwrap();
    let second: PageId = id(&h.run("newpage", json!({"location": "+CP1"})).unwrap(), "page");
    h.activate(second);
    let before = h.doc();
    h.run("pasteclip", json!({"at": [100, 100]})).unwrap();
    let doc = h.doc();

    let made: Vec<DeviceId> = doc.devices().keys().filter(|d| !before.devices().contains_key(d)).copied().collect();
    let [copy] = made[..] else { panic!("one device, not {}", made.len()) };
    assert_eq!(doc.devices()[&copy].definition, doc.devices()[&k].definition);
    assert!(doc.representations_of(Subject::Device(copy)).all(|(_, r)| r.page == second));
    let landed: Vec<_> = doc.routes().values().filter(|r| r.page == second).flat_map(|r| r.ends).collect();
    let points: Vec<_> = doc.connection_points_of(copy).map(|(t, _)| t).collect();
    assert!(landed.iter().any(|e| matches!(e, RouteEnd::Point(t) if points.contains(t))), "{landed:?}");
    let text = |i: &ecad_model::Item| matches!(&i.kind, ItemKind::Primitive(Primitive::Text { value, .. }) if value == "Sump pump");
    assert_eq!(doc.items_on(second).filter(|(_, i)| text(i)).count(), 1);
    assert_eq!(doc.items_on(first).count(), before.items_on(first).count(), "the page copied from keeps what it had");
    assert_eq!(ecad_electrical::locations::resolve(&doc, copy).value.as_deref(), Some("+CP1"));
}
