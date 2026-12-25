//! Sub-parts drawn on another page than their device (docs/user/devices.md, "Sub-parts"), and checks of sub-parts the
//! commands never make but a merge or an import can leave (docs/user/checks.md): a sub-part whose device is gone or
//! belongs to it in turn, and one name used twice on one device.

use crate::common::{H, id};
use ecad_model::objects::sub_part::{PartOf, sub_name};
use ecad_model::{Author, Device, DeviceId, Op, PageId};
use serde_json::{Value, json};

fn rows(h: &mut H, kind: &str) -> Vec<Value> {
    h.run("checks", json!({"kinds": [kind], "limit": 100})).unwrap()["checks"].as_array().cloned().unwrap_or_default()
}

/// The texts drawn on `page`, as the kept drawing holds them.
fn drawn(h: &mut H, page: PageId) -> Vec<String> {
    h.pv(|p, pg| pg.entities_of(p, page))
        .into_iter()
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

/// `-B01` on the first page, and its plug `-B01 X01` drawn on a page of its own (returned).
fn plug_elsewhere(h: &mut H) -> PageId {
    h.run("place", json!({"symbol": "coil", "at": [100, 100], "tag": "B01"})).unwrap();
    let page = PageId::parse(h.run("newpage", json!({"title": "Field"})).unwrap()["page"].as_str().unwrap()).unwrap();
    h.activate(page);
    h.run("place", json!({"symbol": "coil", "at": [100, 100], "tag": "X09"})).unwrap();
    h.run("subpart", json!({"device": "-X09", "of": "-B01", "name": "X01"})).unwrap();
    page
}

/// The plug's printed name follows its device's place on the page it is drawn on, with that page never touched: a new
/// location, and the location's own rename.
#[test]
fn a_sub_part_drawn_elsewhere_shows_its_devices_new_location_at_once() {
    let mut h = H::new(4902);
    let page = plug_elsewhere(&mut h);
    let shows = |h: &mut H, t: &str| drawn(h, page).iter().any(|x| x == t);
    assert!(shows(&mut h, "-B01 X01"), "{:?}", drawn(&mut h, page));
    h.run("setlocation", json!({"device": "-B01", "value": "+SUMP"})).unwrap();
    assert!(shows(&mut h, "+SUMP-B01 X01"), "{:?}", drawn(&mut h, page));
    h.run("setlocation", json!({"device": "-B01", "value": "+PUMP"})).unwrap();
    assert!(shows(&mut h, "+PUMP-B01 X01"), "{:?}", drawn(&mut h, page));
    h.run("u", json!({})).unwrap();
    assert!(shows(&mut h, "+SUMP-B01 X01"), "{:?}", drawn(&mut h, page));
}

/// A device with no symbol, a sub-part of `of` named `name`, made by a raw op.
fn raw_sub_part(h: &mut H, of: DeviceId, name: &str) -> DeviceId {
    h.cfg(|p| {
        let s: DeviceId = p.ids.fresh();
        let device = Device { part_of: Some(Box::new(PartOf { device: of, name: sub_name(name).unwrap() })), ..Device::default() };
        p.ledger.commit(Author::User, "raw", vec![Op::CreateDevice { id: s, device }]).unwrap();
        s
    })
}

#[test]
fn a_sub_part_without_its_device_or_named_twice_is_an_error() {
    let mut h = H::new(5101);
    let b: DeviceId = id(&h.run("place", json!({"symbol": "prox3", "at": [100, 200], "tag": "B07"})).unwrap(), "device");
    let x = raw_sub_part(&mut h, b, "X01");
    assert!(rows(&mut h, "subpart-twice").is_empty() && rows(&mut h, "subpart-orphan").is_empty(), "a well-formed sub-part is clean");
    // Two sub-parts named X01 (ignoring case).
    let y = raw_sub_part(&mut h, b, "x01");
    let twice = rows(&mut h, "subpart-twice");
    assert_eq!(twice.len(), 2, "both carry the row: {twice:?}");
    // Under a sub-part: well formed, until its device belongs to it in turn.
    let z = raw_sub_part(&mut h, y, "P1");
    assert!(rows(&mut h, "subpart-orphan").is_empty(), "a sub-part may have its own");
    h.cfg(|p| {
        let before = p.ledger.document().devices()[&y].clone();
        let after = Device { part_of: Some(Box::new(PartOf { device: z, name: sub_name("X01").unwrap() })), ..before.clone() };
        p.ledger.commit(Author::User, "raw", vec![Op::ModifyDevice { id: y, before, after }]).unwrap();
    });
    let orphan = rows(&mut h, "subpart-orphan");
    assert_eq!(orphan.iter().filter(|r| r.to_string().contains("which belongs to it")).count(), 2, "{orphan:?}");
    // Its device gone (a raw delete of a device with no symbol leaves its sub-part): an orphan.
    let gone: DeviceId = h.cfg(|p| {
        let g: DeviceId = p.ids.fresh();
        p.ledger.commit(Author::User, "raw", vec![Op::CreateDevice { id: g, device: Device::default() }]).unwrap();
        g
    });
    raw_sub_part(&mut h, gone, "X01");
    h.cfg(|p| p.ledger.commit(Author::User, "raw", vec![Op::DeleteDevice { id: gone, device: Device::default() }]).unwrap());
    let orphan = rows(&mut h, "subpart-orphan");
    assert!(orphan.iter().any(|r| r.to_string().contains("no longer exists")), "{orphan:?}");
    let _ = x;
}

/// A plug on a sensor and a module in that plug: each prints under its device, has the sensor's function and location until
/// one is typed on it, is copied and deleted with it.
#[test]
fn sub_parts_nest_and_take_their_devices_function_and_location() {
    let mut h = H::new(5102);
    let page = plug_elsewhere(&mut h);
    let a: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [160, 100], "tag": "A09"})).unwrap(), "device");
    h.run("subpart", json!({"device": "-A09", "of": "-B01 X01", "name": "A1"})).unwrap();
    assert!(drawn(&mut h, page).iter().any(|t| t == "-B01 X01 A1"), "{:?}", drawn(&mut h, page));
    let place = |h: &mut H| {
        let d = h.doc();
        (ecad_electrical::locations::resolve_function(&d, a).value, ecad_electrical::locations::resolve(&d, a).value)
    };
    h.run("setlocation", json!({"device": "-B01", "value": "+SUMP"})).unwrap();
    h.run("setfunction", json!({"device": "-B01", "value": "=F1"})).unwrap();
    assert_eq!(place(&mut h), (Some("=F1".into()), Some("+SUMP".into())));
    assert!(drawn(&mut h, page).iter().any(|t| t == "=F1+SUMP-B01 X01 A1"), "{:?}", drawn(&mut h, page));
    // Typed on the plug, it is the plug's and the module's, and not the sensor's.
    h.run("setfunction", json!({"device": "-B01 X01", "value": "=F2"})).unwrap();
    assert_eq!(place(&mut h).0, Some("=F2".into()));

    let before = h.doc().devices().len();
    h.run("ecadduplicate", json!({"device": "-B01"})).unwrap();
    let copies: Vec<String> = h.doc().devices().keys().filter_map(|c| ecad_electrical::devices::tags::tag_shown_of(&h.doc(), *c)).collect();
    assert_eq!(copies.len(), before + 3);
    assert_eq!(copies.iter().filter(|t| t.ends_with(" X01 A1")).count(), 2, "{copies:?}");
    // Picked with its device, the module is copied and deleted once, with it.
    let both = json!({"devices": ["-B01", a.hex()]});
    h.run("ecadduplicate", both.clone()).unwrap();
    assert_eq!(h.doc().devices().len(), before + 6);
    h.run("ecaddelete", both).unwrap();
    assert_eq!(h.doc().devices().len(), before + 3, "a device takes every sub-part below it");
}
