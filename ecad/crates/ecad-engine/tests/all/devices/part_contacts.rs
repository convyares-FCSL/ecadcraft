//! The contacts a device has from its parts (docs/user/references.md, "Contacts and coils").

use ecad_electrical::references::devices::parse::offer_of;
use ecad_model::DeviceId;
use serde_json::json;

use crate::common::{H, id};

/// The numbers device `c` offers, in order.
fn numbers(h: &mut H, c: DeviceId) -> Vec<String> {
    offer_of(&h.doc(), c).map(|(_, o)| o.iter().map(|p| p.labels.join("/")).collect()).unwrap_or_default()
}

/// Contactor -K01 whose part has 3P+1NO, with an auxiliary block of 1NO+1NC.
fn contactor(seed: u64) -> (H, DeviceId) {
    let mut h = H::new(seed);
    let c = id(&h.run("place", json!({"symbol": "coil", "at": [40, 150], "tag": "K01"})).unwrap(), "device");
    h.run("partset", json!({"device": "-K01", "made_by": {"part_number": "CT-9A"}, "contacts": "3P+1NO"})).unwrap();
    h.run("partline", json!({"device": "-K01", "add": {"part_number": "AB-11", "contacts": "1NO+1NC"}})).unwrap();
    (h, c)
}

#[test]
fn a_device_has_the_contacts_of_its_part_and_of_each_block_fitted_to_it() {
    let (mut h, c) = contactor(6701);
    assert_eq!(numbers(&mut h, c), ["1/2", "3/4", "5/6", "13/14", "23/24", "31/32"]);
    // Two of a block bring theirs twice, and a spare in the drawer none.
    h.run("partline", json!({"device": "-K01", "line": 1, "set": {"qty": 2}})).unwrap();
    assert_eq!(numbers(&mut h, c).len(), 8);
    h.run("partline", json!({"device": "-K01", "line": 1, "set": {"type": "spare"}})).unwrap();
    assert_eq!(numbers(&mut h, c).len(), 4);
    // What is typed on the device wins; cleared, the parts' are back.
    h.run("setprop", json!({"device": "-K01", "key": "contacts", "value": "1NC"})).unwrap();
    assert_eq!(numbers(&mut h, c), ["11/12"]);
    h.run("setprop", json!({"device": "-K01", "key": "contacts", "value": null})).unwrap();
    assert_eq!(numbers(&mut h, c).len(), 4);
}

#[test]
fn a_block_taken_off_leaves_its_drawn_contact_beyond_the_part() {
    let (mut h, _) = contactor(6702);
    let over = |h: &mut H| h.run("checks", json!({"limit": 500})).unwrap().to_string().contains("too-many-contacts");
    for x in [100, 140] {
        h.run("place", json!({"symbol": "no", "at": [x, 150], "device": "-K01"})).unwrap();
    }
    assert!(!over(&mut h));
    h.run("partline", json!({"device": "-K01", "line": 1, "remove": true})).unwrap();
    assert!(over(&mut h), "the row is read again when a part changes");
}

#[test]
fn contacts_are_refused_where_a_part_has_none_or_a_device_has_too_many() {
    let (mut h, c) = contactor(6703);
    h.run("place", json!({"symbol": "motor3", "at": [40, 40], "tag": "M01"})).unwrap();
    let why = h.run("partset", json!({"device": "-M01", "contacts": "1NO"})).unwrap_err().to_string();
    assert!(why.contains("-M01") && why.contains("no contacts"), "{why}");
    let why = h.run("partline", json!({"device": "-K01", "line": 1, "set": {"qty": 40}})).unwrap_err().to_string();
    assert!(why.contains("-K01") && !why.contains(&c.hex()), "{why}");
    assert!(h.run("partline", json!({"device": "-K01", "line": 1, "set": {"contacts": "3X"}})).is_err());
}

#[test]
fn two_devices_made_one_have_the_contacts_of_both_their_parts() {
    let (mut h, c) = contactor(6704);
    let other: DeviceId = id(&h.run("place", json!({"symbol": "no", "at": [200, 150], "tag": "K02"})).unwrap(), "device");
    h.run("partset", json!({"device": "-K02", "made_by": {"part_number": "AB-20"}, "contacts": "2NO"})).unwrap();
    h.run("setprop", json!({"device": other.hex(), "key": "tag", "value": "-K01", "conflict": "merge"})).unwrap();
    assert_eq!(numbers(&mut h, c).len(), 8);
}
