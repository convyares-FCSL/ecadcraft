//! The Device tab's Identity and Parts rows: electrical gives them, in the tab's order, with their
//! labels.

use std::collections::BTreeSet;

use ecad_electrical::properties::{DEVICE_TAB, DevicePlace, REP_TYPE_KEY, device_section};
use ecad_model::DeviceId;

use crate::common::{H, id};

/// Identity is tag, function, location, description and the symbol's type; Parts is maker and part
/// number; each device property is in one of them, and the tab's order names every property.
#[test]
fn identity_and_parts_rows_come_in_the_tab_order() {
    let mut h = H::new(0x00d4_0135);
    let c: DeviceId = id(&crate::common::place(&mut h, "coil", (100.0, 100.0)), "device");
    let doc = h.doc();
    let rep = ecad_electrical::symbols::reps::head(&doc, c);
    let s = device_section(&doc, &ecad_drawing_style::REGISTRY, None, &BTreeSet::from([c]), rep);
    let keys = |place: DevicePlace| s.rows.iter().filter(|r| r.place == place).map(|r| r.key.as_str()).collect::<Vec<_>>();
    assert_eq!(keys(DevicePlace::Identity), ["tag", "part_of", "function", "location", "description", REP_TYPE_KEY]);
    assert_eq!(keys(DevicePlace::Parts), ["manufacturer", "manufacturer_part_no"]);
    let labels: Vec<&str> = s.rows.iter().filter(|r| r.place == DevicePlace::Identity).map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Tag", "Part of", "Function", "Location", "Description", "Symbol type"]);
    let mut tab: Vec<&str> = DEVICE_TAB.to_vec();
    let mut all: Vec<&str> = ecad_electrical::devices::PROPERTIES.iter().map(|(k, _)| *k).collect();
    tab.sort_unstable();
    all.sort_unstable();
    assert_eq!(tab, all, "the Device tab names every device property once");
}
