//! What is kept of the PLC between edits: when its slots are read again, that its check rows and the rows of its test sheet
//! follow, and that all of it is as it is worked out from nothing.

use std::sync::Arc;

use ecad_electrical::plc::testsheet::Group;
use ecad_model::DeviceId;
use serde_json::json;

use super::contracts::{node_with, placed, same_as_built};
use crate::common::H;

/// Two nodes of one CPU: a CPU with two input slots and one of outputs, and a coupler with a slot of its own, a slot in no
/// node and a lamp.
struct Fixture {
    h: H,
    di: DeviceId,
    second: DeviceId,
    lamp: DeviceId,
}

fn fixture(seed: u64) -> Fixture {
    let mut h = H::numbered(seed);
    placed(&mut h, "plccpu", 40.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    let second = placed(&mut h, "plcdi", 160.0, 400.0);
    placed(&mut h, "plcdq", 220.0, 400.0);
    placed(&mut h, "plcim", 300.0, 400.0);
    let far = placed(&mut h, "plcai", 360.0, 400.0);
    h.run("plcslot", json!({"slot": far.hex(), "node": null})).unwrap();
    let lamp = placed(&mut h, "lamp", 100.0, 260.0);
    h.wire_pp(&[(100.0, 255.0), (100.0, 150.0)]).unwrap();
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [105.0, 200.0]})).unwrap();
    h.cfg(|p| p.checks().rows().count());
    Fixture { h, di, second, lamp }
}

/// The open check rows, as they are kept and as they are worked out from nothing, each as its kind and its words.
fn rows(h: &mut H) -> (Vec<String>, Vec<String>) {
    let said = |c: &ecad_electrical::checks::Check| format!("{:?} {:?} {:?} {:?}: {}", c.kind, c.page, c.object, c.fix, c.said.english());
    h.cfg(|p| {
        let mut kept: Vec<String> = p.checks().rows().map(said).collect();
        let anew = p.derived().detached().checks(p.ledger.document(), p.tolerance);
        let mut anew: Vec<String> = anew.iter().map(said).collect();
        kept.sort();
        anew.sort();
        (kept, anew)
    })
}

/// How many slots were read again to follow `edit`.
fn slots_read(h: &mut H, edit: impl FnOnce(&mut H)) -> u64 {
    let was = h.p(|p| p.derived().work());
    edit(h);
    h.cfg(|p| p.catch_up());
    h.p(|p| p.derived().work() - was).slots
}

fn slots(h: &mut H) -> u64 {
    h.p(|p| p.derived().plc(p.ledger.document()).slots.len() as u64)
}

fn has(rows: &[String], words: &str) -> bool {
    rows.iter().any(|r| r.contains(words))
}

#[test]
fn an_edit_of_a_slot_is_followed_and_one_of_another_device_reads_no_slot() {
    let Fixture { mut h, di, second, lamp } = fixture(0x41_b1);
    let node = node_with(&mut h, di);
    let all = slots(&mut h);
    assert_eq!(all, 6);
    let set = |c: DeviceId, key: &'static str, value: &'static str| {
        move |h: &mut H| drop(h.run("setprop", json!({"device": c.hex(), "key": key, "value": value})).unwrap())
    };
    assert_eq!(slots_read(&mut h, set(lamp, "description", "Ready")), 0, "a lamp is no part of the PLC");
    // Each edit makes or takes away rows of another kind.
    type Step = (&'static str, serde_json::Value, &'static str, bool);
    let steps: [Step; 6] = [
        ("setprop", json!({"device": node.hex(), "key": "plc.slots", "value": "1"}), "has slot number 2", true),
        ("setprop", json!({"device": node.hex(), "key": "plc.slots", "value": "32"}), "has slot number 2", false),
        ("plcaddress", json!({"slot": second.hex(), "input_start": 0}), "overlap", true),
        ("plcaddress", json!({"slot": second.hex(), "input_start": null}), "overlap", false),
        ("plcchannel", json!({"slot": di.hex(), "channel": 0, "address": "I0.3"}), "is the address of", true),
        ("plcchannel", json!({"slot": di.hex(), "channel": 0, "address": null}), "is the address of", false),
    ];
    for (command, params, words, there) in steps {
        let read = slots_read(&mut h, |h| drop(h.run(command, params.clone()).unwrap()));
        assert_eq!(read, all, "{command} {params}: every slot once");
        let (kept, anew) = rows(&mut h);
        assert_eq!(kept, anew, "{command} {params}");
        assert_eq!(has(&kept, words), there, "{command} {params}: {kept:#?}");
        same_as_built(&mut h);
    }
}

#[test]
fn the_check_rows_are_the_same_whoever_reads_the_plc_first() {
    let after = |plc_first: bool| {
        let Fixture { mut h, second, .. } = fixture(0x41_b2);
        h.run("plcaddress", json!({"slot": second.hex(), "input_start": 0})).unwrap();
        h.run("setdefault", json!({"key": "plc.address.style", "value": "none"})).unwrap();
        if plc_first {
            slots(&mut h);
            h.cfg(|p| p.reports().build_id);
        }
        let (kept, anew) = rows(&mut h);
        assert_eq!(kept, anew);
        assert!(has(&kept, "1 PLC slot is in no node"), "{kept:#?}");
        kept
    };
    assert_eq!(after(true), after(false));
}

#[test]
fn the_rows_of_the_test_sheet_are_made_once_until_an_edit() {
    let Fixture { mut h, di, .. } = fixture(0x41_b3);
    let groups = |h: &mut H, scale: f64| -> Arc<Vec<Group>> {
        h.cfg(|p| {
            let o = p.reports();
            o.test_sheet.groups(p.ledger.document(), &o.plc, scale)
        })
    };
    let first = groups(&mut h, 1.0);
    assert!(Arc::ptr_eq(&first, &groups(&mut h, 1.0)), "kept");
    assert!(Arc::ptr_eq(&first, &groups(&mut h, 2.0)), "no wider than on A3");
    let narrow = groups(&mut h, 0.7);
    assert!(!Arc::ptr_eq(&first, &narrow), "another width has lines of its own");
    assert!(Arc::ptr_eq(&narrow, &groups(&mut h, 0.7)));
    h.run("plcchannel", json!({"slot": di.hex(), "channel": 0, "text": "Door closed"})).unwrap();
    let after = groups(&mut h, 1.0);
    assert!(!Arc::ptr_eq(&first, &after));
    let said = |g: &[Group]| g.iter().flat_map(|g| &g.rows).any(|r| r.text.as_deref() == Some("Door closed"));
    assert!(!said(&first) && said(&after));
}
