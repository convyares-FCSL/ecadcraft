//! An I/O list as channels: put on the slots it names, slots and nodes made from what it says, and the devices it names.

use ecad_model::{DeviceId, Document};
use serde_json::{Value, json};

use super::devices::{device, import, problem, state};
use crate::common::H;

fn io(h: &mut H, text: &str, dry: bool) -> Result<Value, String> {
    import(h, text, json!({"kind": "io", "dry_run": dry}))
}

/// Field `what` of channel `i` of the slot in `slot_number` of the project's only node.
fn channel(doc: &Document, slot_number: u32, i: u32, what: &str) -> Option<String> {
    ecad_electrical::plc::channels::field(doc, slot_in(doc, slot_number), i, what)
}

fn slot_in(doc: &Document, slot_number: u32) -> DeviceId {
    let slots = doc.devices().iter().filter_map(|(id, d)| match &d.device_type {
        ecad_model::DeviceType::PlcSlot(m) if m.slot_number.map(u32::from) == Some(slot_number) => Some(*id),
        _ => None,
    });
    slots.into_iter().next().unwrap_or_else(|| panic!("no slot {slot_number}"))
}

/// A project with a CPU and a DI slot in slot 1.
fn with_a_node(seed: u64) -> H {
    let mut h = H::new(seed);
    h.run("plcadd", json!({"plc_type": "CPU"})).unwrap();
    h.run("plcadd", json!({"plc_type": "DI", "slot_number": 1})).unwrap();
    h
}

#[test]
fn an_io_list_fills_channels_makes_the_slots_it_describes_and_the_devices_it_names() {
    let mut h = with_a_node(31);
    let before = h.doc();
    let list = "Slot;Channel;Type;Tag;Description;PLC variable;Symbol\n\
                1;0;DI;B1;Tank full;Tank_Full;\n1;1;DI;B2;;;\n\
                2;0;DQ;K7;Run pump;Pump_Run;coil\n2;17;DQ;H1;Pump lamp;;lamp\n";
    let seen = io(&mut h, list, true).unwrap();
    assert_eq!(h.doc(), before);
    let head = h.head();
    let r = io(&mut h, list, false).unwrap();
    assert_eq!((&r["rows"], &r["slots"]), (&seen["rows"], &seen["slots"]));
    assert_eq!(h.head(), head + 1);
    assert_eq!(r["counts"]["new"], 4, "{r}");
    let doc = h.doc();
    assert_eq!(channel(&doc, 1, 0, "text").as_deref(), Some("Tank full"));
    assert_eq!(channel(&doc, 1, 1, "text").as_deref(), Some("-B02"), "with no words, the channel names its device");
    assert_eq!(channel(&doc, 2, 0, "plc_variable").as_deref(), Some("Pump_Run"));
    assert_eq!(channel(&doc, 2, 17, "text").as_deref(), Some("Pump lamp"), "the slot has the channels its rows need");
    assert!(device(&doc, "-K07").definition.is_some());
    assert_eq!(r["slots"][0]["slot_number"], 2);
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), before);
}

#[test]
fn a_list_makes_a_node_from_a_row_that_says_it_is_one() {
    let mut h = H::new(32);
    let list = "Node,Slot,Channel,PLC type,Tag,Description\nA5,,,CPU,,Pump PLC\nA5,1,0,DI,B1,Level\nA9,1,0,DI,B2,No such node\n";
    let r = io(&mut h, list, false).unwrap();
    assert_eq!((state(&r, 2), state(&r, 3), state(&r, 4)), ("new", "new", "new"));
    let (column, words) = problem(&r, 4);
    assert!(column == "A" && words.contains("A9") && words.contains("CPU"), "{words}");
    let doc = h.doc();
    assert_eq!(device(&doc, "-A05").description.as_ref().unwrap().to_string(), "Pump PLC");
    assert_eq!(channel(&doc, 1, 0, "text").as_deref(), Some("Level"));
    assert_eq!(doc.devices().len(), 5, "the node, its CPU, its slot and both devices");
}

#[test]
fn a_row_is_found_by_its_address_and_one_with_no_place_is_said_and_its_device_kept() {
    let mut h = with_a_node(33);
    let doc = h.doc();
    let address = h.p(|p| p.derived().detached().reports(&doc).rows.plc.address_of(slot_in(&doc, 1), 3).0.unwrap());
    let list = format!("Address,Tag,Description\n{address},B4,Door shut\n%I900.0,B5,Unknown\n,B6,Nowhere\n%I900.1,,\n");
    let r = io(&mut h, &list, false).unwrap();
    assert_eq!(r["rows"][0]["place"]["channel"], ecad_electrical::plc::channels::first_number(&doc, slot_in(&doc, 1)) + 3);
    assert_eq!((state(&r, 3), state(&r, 4), state(&r, 5)), ("new", "new", "unread"));
    assert!(problem(&r, 3).1.contains("%I900.0"));
    assert!(problem(&r, 4).1.contains("not assigned"));
    let after = h.doc();
    assert_eq!(channel(&after, 1, 3, "text").as_deref(), Some("Door shut"));
    assert_eq!(channel(&after, 1, 3, "address"), None, "the address it has anyway is not typed over it");
    assert_eq!(after.devices().len(), doc.devices().len() + 3);
}

#[test]
fn a_list_changes_no_slots_type_and_gives_no_channel_twice() {
    let mut h = with_a_node(34);
    let list = "Slot,Channel,PLC type,Signal,Description\n1,0,DI,,One\n1,0,DI,,Again\n1,2,DQ,,Two\n1,3,,AO,Three\n1,99,DI,,Beyond\n3,0,DI,,Mixed\n3,1,DQ,,Mixed\n4,0,,,No type\n";
    let r = io(&mut h, list, false).unwrap();
    assert!(problem(&r, 3).1.contains("row 2"), "{r}");
    assert_eq!((problem(&r, 4).0, problem(&r, 5).0, problem(&r, 6).0), ("C".into(), "D".into(), "B".into()));
    assert_eq!((state(&r, 7), state(&r, 8), state(&r, 9)), ("unread", "unread", "unread"));
    let doc = h.doc();
    assert_eq!(channel(&doc, 1, 0, "text").as_deref(), Some("One"));
    assert_eq!(channel(&doc, 1, 2, "kind").as_deref(), Some("DI"));
    assert_eq!(channel(&doc, 1, 2, "text").as_deref(), Some("Two"), "the rest of the row goes in");
    assert_eq!(doc.devices().len(), 3, "no slot is made from rows that do not agree");
}

#[test]
fn a_plc_variable_is_one_channels_and_two_can_change_places() {
    let mut h = with_a_node(35);
    io(&mut h, "Slot,Channel,PLC variable\n1,0,A\n1,1,B\n1,2,C\n", false).unwrap();
    io(&mut h, "Slot,Channel,PLC variable\n1,0,B\n1,1,A\n", false).unwrap();
    let doc = h.doc();
    assert_eq!((channel(&doc, 1, 0, "plc_variable").as_deref(), channel(&doc, 1, 1, "plc_variable").as_deref()), (Some("B"), Some("A")));
    // Channel 3 cannot take C, which channel 2 has; so channel 0 keeps B and channel 1 cannot have it either.
    let r = io(&mut h, "Slot,Channel,PLC variable\n1,3,c\n1,0,C\n1,1,B\n", false).unwrap();
    assert_eq!(r["written"], false, "{r}");
    assert_eq!(h.doc(), doc);
}
