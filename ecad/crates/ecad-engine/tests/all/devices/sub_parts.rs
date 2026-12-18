//! Checks of sub-parts the commands never make but a merge or an import can leave (docs/user/checks.md): a sub-part
//! whose device is gone or is itself a sub-part, and one name used twice on one device.

use crate::common::{H, id};
use ecad_model::objects::sub_part::{PartOf, sub_name};
use ecad_model::{Author, Device, DeviceId, Op};
use serde_json::{Value, json};

fn rows(h: &mut H, kind: &str) -> Vec<Value> {
    h.run("checks", json!({"kinds": [kind], "limit": 100})).unwrap()["checks"].as_array().cloned().unwrap_or_default()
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
    // Under a sub-part: an orphan.
    let z = raw_sub_part(&mut h, x, "P1");
    let orphan = rows(&mut h, "subpart-orphan");
    assert!(orphan.iter().any(|r| r.to_string().contains("itself a sub-part")), "{orphan:?}");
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
    let _ = (y, z);
}
