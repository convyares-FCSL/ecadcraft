//! A contact's reference, an arrow's and a motor's rating line are moved on their own, like a tag, and Reset puts them back.

use ecad_canvas::doc::{EntityKind, Handle};
use ecad_electrical::devices::texts::TextOf;
use ecad_model::{RepresentationId, Subject};
use serde_json::{Value, json};

use crate::common::{H, id};

fn rep_of(h: &mut H, v: &Value) -> RepresentationId {
    let c = id(v, "device");
    h.doc().representations_of(Subject::Device(c)).map(|(r, _)| r).last().unwrap()
}

/// The text drawn as `h`, where it stands.
fn at(h: &H, text: Handle) -> (f64, f64) {
    match &h.s.doc().unwrap().entity(text).unwrap().kind {
        EntityKind::Text(t) => (t.insert.x, t.insert.y),
        other => panic!("{other:?}"),
    }
}

/// The handle of `rep`'s reference, or of its rating line.
fn drawn(h: &mut H, rep: RepresentationId, of: TextOf) -> Option<Handle> {
    let all: Vec<Handle> = h.s.doc().unwrap().model.iter().map(|e| e.handle).collect();
    h.p(|p| {
        let doc = p.ledger.document();
        let map = &p.pages[&doc.representations()[&rep].page].map;
        all.into_iter().find(|x| map.reference_text_of(doc, *x).or_else(|| map.tag_text_of(*x)) == Some((rep, of)))
    })
}

fn place_of(h: &mut H, rep: RepresentationId, of: TextOf) -> Option<(f64, f64)> {
    drawn(h, rep, of).map(|t| at(h, t))
}

fn moved_alone(h: &mut H, rep: RepresentationId, of: TextOf, kind: &str) {
    let text = drawn(h, rep, of).expect("drawn");
    let before = at(h, text);
    h.run("move", json!({"handles": [text.hex()], "delta": [12, -15]})).unwrap();
    let text = drawn(h, rep, of).unwrap();
    let now = at(h, text);
    assert!((now.0 - before.0 - 12.0).abs() < 1e-6 && (now.1 - before.1 + 15.0).abs() < 1e-6, "{before:?} {now:?}");
    let v = h.run("textplace", json!({"representation": rep.hex(), "kind": kind, "reset": true})).unwrap();
    assert_eq!(v["stored"], json!(false));
    let text = drawn(h, rep, of).unwrap();
    assert_eq!(at(h, text), before);
    h.check();
}

#[test]
fn one_contacts_reference_moves_on_its_own_and_can_be_hidden() {
    let mut h = H::new(0x0002_1120);
    let coil = h.run("place", json!({"symbol": "coil", "at": [100, 200]})).unwrap();
    let mut contacts = Vec::new();
    for x in [150, 200] {
        let v = h.run("place", json!({"symbol": "no", "at": [x, 200], "device": coil["device"]})).unwrap();
        contacts.push(rep_of(&mut h, &v));
    }
    let other = place_of(&mut h, contacts[1], TextOf::Reference).unwrap();
    moved_alone(&mut h, contacts[0], TextOf::Reference, "reference");
    assert_eq!(place_of(&mut h, contacts[1], TextOf::Reference), Some(other));
    h.run("textplace", json!({"representation": contacts[0].hex(), "kind": "reference", "shown": false})).unwrap();
    assert_eq!(drawn(&mut h, contacts[0], TextOf::Reference), None);
    h.check();
    // The coil itself has a table, no reference of its own.
    let head = id::<ecad_model::DeviceId>(&coil, "device");
    let head = ecad_electrical::references::devices::classify::device(&h.doc(), head).head.unwrap();
    assert!(h.run("textplace", json!({"representation": head.hex(), "kind": "reference", "anchor": "e"})).is_err());
}

#[test]
fn an_arrows_reference_moves_on_its_own() {
    let mut h = H::new(0x0002_1121);
    for x in [100, 160] {
        h.run("place", json!({"symbol": "continuation", "at": [x, 200], "name": "24V"})).unwrap();
    }
    let doc = h.doc();
    let arrow = doc.representations().keys().copied().find(|r| ecad_electrical::continuations::arrow(&doc, *r).is_some()).unwrap();
    moved_alone(&mut h, arrow, TextOf::Reference, "tag");
}

#[test]
fn a_motors_rating_moves_on_its_own() {
    let mut h = H::new(0x0002_1122);
    let v = h.run("place", json!({"symbol": "motor3", "at": [100, 200]})).unwrap();
    let rep = rep_of(&mut h, &v);
    h.run("setprop", json!({"device": v["device"], "key": "rating.power", "value": "4 kW"})).unwrap();
    let tag = place_of(&mut h, rep, TextOf::Tag).unwrap();
    moved_alone(&mut h, rep, TextOf::Rating, "rating");
    assert_eq!(place_of(&mut h, rep, TextOf::Tag), Some(tag), "its tag stayed");
}
