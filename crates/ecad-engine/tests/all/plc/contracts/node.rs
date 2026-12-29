//! Nodes, slots and slots.
//!
//! PLC nodes and slots.

use crate::common::{H, id};
use crate::plc::contracts::*;
use crate::plc::contracts::{checks_of, place, placed, prop, same_as_built, tag};
use ecad_canvas::Input;
use ecad_electrical::reports::accessory_fix_commands;
use ecad_engine::{Persistence, ProjectHandle};
use ecad_model::{Author, DeviceId, Op};
use serde_json::{Value, json};
use {ecad_electrical::checks::Fix, ecad_electrical::checks::Kind};

/// A CPU and six slots: `plccm`, `plcdi`, `plcdi`, `plcai`, `plciol`, `plcdq`, each placed with
/// Enter's defaults.
struct Node {
    h: H,
    cpu: DeviceId,
    slots: Vec<DeviceId>,
}

fn node(seed: u64) -> Node {
    let mut h = H::new(seed);
    let cpu = placed_node(&mut h, "plccpu", 50.0, 200.0);
    let mut slots = Vec::new();
    for (i, key) in ["plccm", "plcdi", "plcdi", "plcai", "plciol", "plcdq"].iter().enumerate() {
        slots.push(placed(&mut h, key, 100.0 + 40.0 * i as f64, 200.0));
    }
    Node { h, cpu, slots }
}

fn slot(h: &mut H, c: DeviceId) -> Option<String> {
    prop(h, c, "plc.slot_number")
}

fn node_of(h: &mut H, c: DeviceId) -> Option<String> {
    prop(h, c, "plc.node")
}

fn hand_made(h: &mut H, ops: Vec<Op>) {
    h.cfg(|p| p.ledger.commit(Author::User, "hand-made", ops).map(|_| ()).unwrap());
}

/// The rows of `kind` a fresh build finds (hand-made files bypass the kept model's commit path).
fn built_rows(h: &mut H, kind: Kind) -> Vec<ecad_electrical::checks::Check> {
    ecad_engine::checks::all(&h.doc(), 1e-6).into_iter().filter(|c| c.kind == kind).collect()
}

/// Run fix button `i` of `fix` as the Checks drawer does.
fn run_fix(h: &mut H, fix: Fix, i: usize) -> Value {
    let (cmd, params) = h
        .cfg(|p| {
            accessory_fix_commands(p.ledger.document(), p.derived().plc(p.ledger.document()), fix)
                .into_iter()
                .nth(i)
                .map(|(_, c, v)| (c.to_string(), v))
        })
        .unwrap_or_else(|| panic!("no button {i} for {fix:?}"));
    h.run(&cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

#[test]
fn slots_take_the_next_free_slot_of_the_only_node_one_transaction_each() {
    let mut h = H::new(4501);
    let cpu = placed_node(&mut h, "plccpu", 50.0, 200.0);
    assert_eq!(tag(&mut h, cpu), "-N01");
    let mut slots = Vec::new();
    for (i, key) in ["plccm", "plcdi", "plcdi", "plcai", "plciol", "plcdq"].iter().enumerate() {
        let before = h.head();
        let v = place(&mut h, key, 100.0 + 40.0 * i as f64, 200.0, json!({})).unwrap();
        assert_eq!(h.head(), before + 1, "one transaction for {key}");
        assert_eq!(v["node"], json!(cpu.hex()), "{v}");
        assert_eq!(v["slot_number"], json!(i + 1), "{v}");
        let c: DeviceId = id(&v, "device");
        assert!(v["message"].as_str().unwrap().contains(&format!("in -N01 slot {}", i + 1)), "{v}");
        slots.push(c);
    }
    let r = h.run("plcnodes", json!({})).unwrap();
    let nodes = r["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0]["tag"], "-N01");
    let listed: Vec<Value> = nodes[0]["slots"].as_array().unwrap().iter().filter(|s| s["entry"] == "slot").cloned().collect();
    let types: Vec<&str> = listed.iter().map(|c| c["plc_type"].as_str().unwrap()).collect();
    assert_eq!(types, ["CPU", "CM", "DI", "DI", "AI", "IOL", "DQ"]);
    let slots: Vec<u64> = listed.iter().map(|c| c["slot_number"].as_u64().unwrap()).collect();
    assert_eq!(slots, [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(listed[2]["channels"], 16);
    assert_eq!(listed[4]["channels"], 4);
    assert_eq!(nodes[0]["slots"].as_array().unwrap().len(), 33, "the CPU and every slot listed, free ones too");
    assert!(r["no_node"].as_array().unwrap().is_empty());
    same_as_built(&mut h);
    // Named node and slot number, and `node: null`.
    let v = place(&mut h, "plcdi", 400.0, 200.0, json!({"node": "-N01", "slot_number": 9})).unwrap();
    assert_eq!(v["slot_number"], 9);
    let v = place(&mut h, "plcdi", 440.0, 200.0, json!({"node": null})).unwrap();
    assert!(v.get("node").is_none());
    let c: DeviceId = id(&v, "device");
    assert_eq!(node_of(&mut h, c), None);
    // A taken slot is refused with the way out.
    let e = place(&mut h, "plcdi", 480.0, 200.0, json!({"slot_number": 2})).unwrap_err();
    assert!(e.contains("Slot 2 of -N01 holds -N01S02 (DI 16)") && e.contains("next free one (7)"), "{e}");
}

#[test]
fn plcslot_refuses_a_taken_slot_swaps_takes_out_and_undoes() {
    let Node { mut h, slots, cpu } = node(4502);
    let (a03, a04) = (slots[1], slots[2]);
    assert_eq!(tag(&mut h, a04), "-N01S03");
    let before = h.head();
    let e = h.run("plcslot", json!({"slot": "-N01S03", "slot_number": 2})).unwrap_err();
    assert!(e.contains("Slot 2 of -N01 holds -N01S02") && e.contains("next free one (7)"), "{e}");
    assert_eq!(h.head(), before, "a refusal records nothing");
    let v = h.run("plcslot", json!({"slot": a04.hex(), "slot_number": 2, "swap": true})).unwrap();
    assert_eq!(h.head(), before + 1, "one transaction");
    assert_eq!((slot(&mut h, a04), slot(&mut h, a03)), (Some("2".into()), Some("3".into())), "{v}");
    assert!(v["message"].as_str().unwrap().starts_with("-N01S03: -N01 slot 3 → -N01 slot 2"), "{v}");
    same_as_built(&mut h);
    h.cmdline("u");
    assert_eq!((slot(&mut h, a04), slot(&mut h, a03)), (Some("3".into()), Some("2".into())));
    // Take out, then put back in the next free slot.
    h.run("plcslot", json!({"slot": "-N01S03", "node": null})).unwrap();
    assert_eq!((node_of(&mut h, a04), slot(&mut h, a04)), (None, None));
    h.run("plcslot", json!({"slot": a04.hex()})).unwrap();
    assert_eq!((node_of(&mut h, a04), slot(&mut h, a04)), (Some(cpu.hex()), Some("3".into())), "the lowest free slot");
    h.cmdline("u");
    h.cmdline("u");
    assert_eq!(slot(&mut h, a04), Some("3".into()));
    // A node is not a slot; a second node must be named.
    let e = h.run("plcslot", json!({"slot": "-N01", "slot_number": 2})).unwrap_err();
    assert!(e.contains("is a PLC node"), "{e}");
    placed(&mut h, "plcim", 50.0, 400.0);
    let v = h.run("plcslot", json!({"slot": "-N01S03", "node": "-N02", "slot_number": 1})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("-N02 slot 1"), "{v}");
    h.run("plcslot", json!({"slot": "-N02S01", "node": null})).unwrap();
    let e = h.run("plcslot", json!({"slot": a04.hex()})).unwrap_err();
    assert!(e.contains("Name a node: the project has 2 (-N01, -N02)"), "{e}");
    same_as_built(&mut h);
}

#[test]
fn slot_rows_appear_and_every_fix_works() {
    let Node { mut h, slots, cpu } = node(4503);
    // slot-range: a slot in slot 40 of a 32-slot node.
    h.run("setprop", json!({"device": slots[1].hex(), "key": "plc.slot_number", "value": "40"})).unwrap();
    let rows = checks_of(&mut h, "slot-range");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0]["which"].as_str().unwrap().contains("-N01S40 has slot number 40; -N01 has slots 1–32"), "{rows:?}");
    let fix = Fix::Plc(slots[1], ecad_electrical::plc::PlcFix::SlotRange { raise: true, free: true });
    run_fix(&mut h, fix, 0);
    assert_eq!(prop(&mut h, cpu, "plc.slots"), Some("40".into()), "Raise -N01 to 40 slots");
    assert!(checks_of(&mut h, "slot-range").is_empty());
    h.cmdline("u");
    run_fix(&mut h, fix, 1);
    assert_eq!(slot(&mut h, slots[1]), Some("2".into()), "Move to slot 2 (its old slot is the lowest free one)");
    assert!(checks_of(&mut h, "slot-range").is_empty());
    // slot-twice: two slots in slot 2.
    h.run("setprop", json!({"device": slots[2].hex(), "key": "plc.slot_number", "value": "4"})).unwrap();
    let rows = checks_of(&mut h, "slot-twice");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["severity"], "error");
    assert!(rows[0]["which"].as_str().unwrap().contains("-N01 slot 4 is given to -A04, -A05"), "{rows:?}");
    let c: DeviceId = DeviceId::parse(rows[0]["object"]["device"].as_str().unwrap()).unwrap();
    run_fix(&mut h, Fix::Plc(c, ecad_electrical::plc::PlcFix::NextFreeSlot), 0);
    assert!(checks_of(&mut h, "slot-twice").is_empty());
    same_as_built(&mut h);
    // no_node: a slot in no node, one count row.
    h.run("plcslot", json!({"slot": slots[5].hex(), "node": null})).unwrap();
    let rows = checks_of(&mut h, "no-node");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["which"], "1 PLC slot is in no node");
    run_fix(&mut h, Fix::Plc(DeviceId(0), ecad_electrical::plc::PlcFix::NoNode), 0);
    assert!(checks_of(&mut h, "no-node").is_empty());
    assert_eq!(node_of(&mut h, slots[5]), Some(cpu.hex()));
    same_as_built(&mut h);
}

#[test]
fn a_dangling_node_id_is_a_node_missing_row_with_two_fixes() {
    let Node { mut h, slots, .. } = node(4504);
    let a03 = slots[1];
    let op = crate::common::plc_raw(&h.doc(), a03, "plc.node", Some("0123456789abcdef0123456789abcdef"));
    hand_made(&mut h, vec![op]);
    let rows = built_rows(&mut h, Kind::NodeMissing);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].which(), "-A03 names a node that is not in the project");
    // The kept model, rebuilt from the file as a reopen would.
    h.cfg(|p| {
        let doc = p.ledger.document().clone();
        p.views_mut().rebuild(&doc);
    });
    run_fix(&mut h, Fix::Plc(a03, ecad_electrical::plc::PlcFix::NodeMissing), 0);
    assert_eq!(slot(&mut h, a03), Some("2".into()), "Put in node: the only node's lowest free slot");
    assert!(checks_of(&mut h, "node-missing").is_empty());
    h.cmdline("u");
    run_fix(&mut h, Fix::Plc(a03, ecad_electrical::plc::PlcFix::NodeMissing), 1);
    assert_eq!((node_of(&mut h, a03), slot(&mut h, a03)), (None, None), "Take out of node");
    // The node of a DI slot (a slot, not a node).
    let di = slots[2].hex();
    let op = crate::common::plc_raw(&h.doc(), a03, "plc.node", Some(&di));
    hand_made(&mut h, vec![op]);
    assert_eq!(built_rows(&mut h, Kind::NodeMissing).len(), 1);
}

fn tmp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ecad t045 {tag} {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn save_and_reopen_keep_nodes_slots_and_the_node_reference() {
    let Node { mut h, cpu, slots } = node(4505);
    h.run("setprop", json!({"device": slots[1].hex(), "key": "plc.channels", "value": "32"})).unwrap();
    let path = tmp("roundtrip").join("plc.ecadproj").display().to_string();
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    let saved = h.doc();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    drop(h);
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 4505).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let d = h.doc();
    for c in &slots {
        assert_eq!(d.devices().get(c).map(|x| &x.properties), saved.devices().get(c).map(|x| &x.properties), "{c:?}");
    }
    assert_eq!(node_of(&mut h, slots[0]), Some(cpu.hex()), "plc.node round-trips as the node's ID");
    assert_eq!(prop(&mut h, slots[1], "plc.channels"), Some("32".into()));
    let r = h.run("plcnodes", json!({})).unwrap();
    assert_eq!(r["nodes"][0]["slots"][2]["channels"], 32);
    // Retag the node: no slot property changes; captions follow.
    let props: Vec<_> = slots.iter().map(|c| d.devices().get(c).map(|x| x.properties.clone())).collect();
    h.run("setdefault", json!({"key": "plc.slot.tag", "level": "project", "value": "own"})).unwrap();
    h.run("setprop", json!({"device": cpu.hex(), "key": "tag", "value": "-A10"})).unwrap();
    let d = h.doc();
    for (c, p) in slots.iter().zip(props) {
        let now = d.devices().get(c).map(|x| x.properties.clone());
        assert_eq!(now, p, "a retag changes no slot property");
    }
    let page = h.first_page();
    // Captions are in the slots' name blocks.
    let captions: Vec<String> = ecad_engine::plc::draw::slot::parts_on_page(&d, page)
        .into_iter()
        .filter_map(|p| match p.shape {
            ecad_electrical::references::devices::table::Shape::Text { value, .. } if value.contains(" slot ") => Some(value),
            _ => None,
        })
        .collect();
    assert_eq!(captions.len(), 7, "{captions:?}");
    assert!(captions.contains(&"-A10 slot 2".to_string()), "{captions:?}");
    let r = h.run("plcnodes", json!({})).unwrap();
    assert_eq!(r["nodes"][0]["slots"][0]["node"], "-A10", "lists show the tag, never the ID");
}

#[test]
fn the_caption_pattern_and_show_rule_come_from_the_registry() {
    let Node { mut h, slots, .. } = node(4506);
    h.run("setdefault", json!({"key": "plc.slot.tag", "level": "project", "value": "own"})).unwrap();
    let page = h.first_page();
    // The caption is the second line of the slot's name block.
    let caption = |h: &mut H, c: DeviceId| {
        let d = h.doc();
        let rep = d.representations_of(ecad_model::Subject::Device(c)).next().map(|(r, _)| r);
        ecad_engine::plc::draw::slot::parts_on_page(&d, page)
            .into_iter()
            .filter(|p| Some(p.rep) == rep)
            .filter_map(|p| match p.shape {
                ecad_electrical::references::devices::table::Shape::Text { value, .. } if value.contains("lot") => Some((value, true)),
                _ => None,
            })
            .next()
    };
    assert_eq!(caption(&mut h, slots[1]), Some(("-N01 slot 2".into(), true)));
    h.run("setdefault", json!({"key": "plc.slot.caption", "level": "project", "value": "{node} Slot{slot_number:02}"})).unwrap();
    assert_eq!(caption(&mut h, slots[1]), Some(("-N01 Slot02".into(), true)));
    let e = h.run("setdefault", json!({"key": "plc.slot.caption", "level": "project", "value": "{node}{nope}"})).unwrap_err();
    assert!(!e.is_empty());
    let e = h.run("setdefault", json!({"key": "plc.slot.caption", "level": "project", "value": "x".repeat(10_000)})).unwrap_err();
    assert!(!e.is_empty());
    h.run("setdefault", json!({"key": "plc.text.caption.show", "level": "object", "device": slots[1].hex(), "value": "off"})).unwrap();
    // A hidden caption is not in the name block.
    assert_eq!(caption(&mut h, slots[1]), None);
    // A slot in no node has no caption.
    h.run("plcslot", json!({"slot": slots[2].hex(), "node": null})).unwrap();
    assert_eq!(caption(&mut h, slots[2]), None);
}

#[test]
fn slot_bodies_placed_before_a_node_are_slots_in_no_node() {
    let mut h = H::new(4507);
    let di = placed(&mut h, "plcdi", 100.0, 200.0);
    assert_eq!(node_of(&mut h, di), None, "no node in the project: no prompt, no slot");
    let rows = checks_of(&mut h, "no-node");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["severity"], "note");
    let cpu = placed_node(&mut h, "plccpu", 50.0, 200.0);
    run_fix(&mut h, Fix::Plc(DeviceId(0), ecad_electrical::plc::PlcFix::NoNode), 0);
    assert_eq!((node_of(&mut h, di), slot(&mut h, di)), (Some(cpu.hex()), Some("1".into())));
    assert!(checks_of(&mut h, "no-node").is_empty());
    same_as_built(&mut h);
}

#[test]
fn deleting_a_node_takes_its_slots_out_in_the_same_transaction() {
    let Node { mut h, cpu, slots } = node(4508);
    let before = h.head();
    let v = h.run("ecaddelete", json!({"device": cpu.hex()})).unwrap();
    assert_eq!(h.head(), before + 1, "one transaction");
    assert_eq!(v["message"], "Deleted -N01; 7 slots are now in no node.");
    for c in &slots {
        assert_eq!((node_of(&mut h, *c), slot(&mut h, *c)), (None, None));
    }
    assert!(checks_of(&mut h, "node-missing").is_empty(), "no dangling ID is left");
    assert_eq!(checks_of(&mut h, "no-node").len(), 1);
    same_as_built(&mut h);
    h.cmdline("u");
    assert!(h.doc().devices().contains_key(&cpu));
    for c in &slots {
        assert_eq!(node_of(&mut h, *c), Some(cpu.hex()), "undo restores both");
    }
    same_as_built(&mut h);
    // Erasing the CPU deletes that slot alone.
    let own = by_tag(&h.doc(), "-N01S00");
    let page = h.first_page();
    let handles = h.rep_handles(page, own);
    h.run("erase", json!({"handles": handles})).unwrap();
    assert!(!h.doc().devices().contains_key(&own) && h.doc().devices().contains_key(&cpu));
    for c in &slots {
        assert_eq!(node_of(&mut h, *c), Some(cpu.hex()));
    }
    same_as_built(&mut h);
}

#[test]
fn hostile_slots_channels_and_nodes_are_refused_in_words() {
    let Node { mut h, slots, .. } = node(4510);
    let c = slots[1].hex();
    for bad in ["-1", "1000", "99999999999999999999", "2.5", "x"] {
        let e = h.run("setprop", json!({"device": c, "key": "plc.slot_number", "value": bad})).unwrap_err();
        assert!(e.contains("A slot is a whole number from 0 to 999"), "{bad}: {e}");
    }
    let e = h.run("setprop", json!({"device": c, "key": "plc.channels", "value": "257"})).unwrap_err();
    assert!(e.contains("0 to 256"), "{e}");
    let e = h.run("setprop", json!({"device": c, "key": "plc.node", "value": slots[2].hex()})).unwrap_err();
    assert!(e.contains("is a slot, not a node: its node is -N01."), "{e}");
    let e = h.run("plcslot", json!({"slot": c, "slot_number": 99_999_999_999u64})).unwrap_err();
    assert!(e.contains("whole number"), "{e}");
    let e = h.run("plcslot", json!({"slot": c, "slot_number": 50})).unwrap_err();
    assert!(e.contains("has slots 1–32"), "{e}");
}

#[test]
fn merge_and_diff_words_show_the_nodes_tag_never_its_id() {
    let Node { mut h, cpu, .. } = node(4511);
    let d = h.doc();
    assert_eq!(ecad_model::merge::state::value_words(&[&d], &cpu.hex()), "-N01");
    assert_eq!(ecad_model::merge::state::value_words(&[&d], "plain text"), "plain text");
    assert_eq!(ecad_model::merge::state::value_words(&[&d], "0123456789abcdef0123456789abcdef"), "0123456789abcdef0123456789abcdef");
    // The inspector's Node row shows the tag.
    let page = h.first_page();
    let a03 = placed_slot(&mut h);
    let item = h.symbol_item(a03);
    let handle = h.handle_of(page, item);
    let v = h.pv(|p, _| ecad_engine::properties::props::view(p, Some(page), &[handle]));
    let row = v.sections.iter().flat_map(|s| s.rows.iter()).find(|r| r.key == "plc.node").cloned().expect("a Node row");
    assert_eq!(row.value, "-N01");
    assert!(row.choices.contains(&"-N01".to_string()) && row.choices.contains(&"None".to_string()));
    let line = ecad_electrical::properties::edit_line(&ecad_electrical::properties::Target::Devices(vec![a03]), "plc.node", Some("None"));
    assert!(line.starts_with("plcslot ") && line.contains("\"node\":null"), "{line}");
}

fn placed_slot(h: &mut H) -> DeviceId {
    placed(h, "plcdi", 600.0, 200.0)
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn typed(h: &mut H, text: &str) {
    if text.is_empty() {
        h.s.input(ecad_canvas::Input::Enter).unwrap();
    } else {
        h.s.cmdline(text).unwrap();
    }
    h.check();
}

#[test]
fn place_symbol_asks_node_and_slot_for_a_slot_and_enter_takes_both() {
    let mut h = H::new(4512);
    let cpu = placed_node(&mut h, "plccpu", 50.0, 200.0);
    h.s.start("place").unwrap();
    typed(&mut h, "plcdi");
    assert_eq!(prompt(&h), "Node or [-N01/None] <-N01>:");
    typed(&mut h, "");
    assert_eq!(prompt(&h), "Slot <1>:");
    typed(&mut h, "");
    assert!(prompt(&h).starts_with("Specify insertion point"), "{}", prompt(&h));
    typed(&mut h, "100,200");
    // The next slot goes in the same node's next free slot; Node changes it. A taken slot is
    // refused with the way out.
    assert_eq!(prompt(&h), "Specify insertion point (new device -N01S02 in -N01 slot 2, rotation 0) or [Rotate/Mirror/Device/Tag/Node]:");
    typed(&mut h, "Node");
    assert_eq!(prompt(&h), "Node or [-N01/None] <-N01>:");
    typed(&mut h, "");
    assert_eq!(prompt(&h), "Slot <2>:");
    typed(&mut h, "1");
    assert_eq!(prompt(&h), "Slot <2>:", "a taken slot keeps the prompt");
    assert!(h.s.log.iter().any(|l| l.contains("Slot 1 of -N01 holds -N01S01")), "{:?}", h.s.log.last());
    typed(&mut h, "4");
    typed(&mut h, "140,200");
    typed(&mut h, "Node");
    typed(&mut h, "None");
    typed(&mut h, "180,200");
    typed(&mut h, "");
    assert!(h.s.running.is_none());
    let d = h.doc();
    let slots: Vec<(String, Option<String>, Option<String>)> = d
        .devices()
        .iter()
        .filter(|(id, _)| ecad_electrical::devices::tags::description(&d, **id).contains("digital input slot"))
        .map(|(id, _)| {
            let v = crate::common::plc_view(&d, *id);
            (doc_tag(&d, *id), v.get("plc.node").cloned(), v.get("plc.slot_number").cloned())
        })
        .collect();
    let mut slots = slots;
    slots.sort();
    assert_eq!(
        slots,
        [
            ("-A04".to_string(), None, None),
            ("-N01S01".to_string(), Some(cpu.hex()), Some("1".to_string())),
            ("-N01S04".to_string(), Some(cpu.hex()), Some("4".to_string())),
        ]
    );
}

// ------------------------------------------------------------------------------- placing slots and nodes

/// Six slot bodies by JSON form take `-N01` and slots 1…6 by default, one transaction each;
/// `plcnodes` lists them in slot order with their types; the slot keys hold the node's ID.
#[test]
fn a_six_slots_take_the_node_and_the_next_free_slot() {
    let mut p = fixture_p(0x7045_a001);
    p.h.activate(p.cpu_page);
    let node_hex = p.node.hex();
    for (i, (sym, t, slot_number)) in SLOTS.iter().enumerate() {
        let v = step(&mut p.h, "place", json!({"symbol": sym, "at": [140.0 + 40.0 * i as f64, 200]}));
        let c: DeviceId = id(&v, "device");
        let d = p.h.doc();
        assert_eq!(doc_tag(&d, c), *t);
        assert_eq!(doc_prop(&d, c, "plc.node").as_deref(), Some(node_hex.as_str()), "the node's 32-hex ID");
        assert_eq!(doc_prop(&d, c, "plc.slot_number"), Some(slot_number.to_string()), "{t}");
        let e = echo(&p.h, 3);
        assert!(e.contains(&format!("in -N01 slot {slot_number}")), "echo names the node by tag: {e}");
        assert!(!e.contains(&node_hex), "echo never shows the hex ID: {e}");
    }
    let rows = slots(&mut p.h, "-N01");
    let got: Vec<(u64, String)> = rows.iter().filter(|r| !r["tag"].is_null()).map(|r| (num(&r["slot_number"]).unwrap_or(0), s(&r["tag"]))).collect();
    assert_eq!(
        got,
        [
            (0, "-N01S00".into()),
            (1, "-N01S01".into()),
            (2, "-N01S02".into()),
            (3, "-N01S03".into()),
            (4, "-N01S04".into()),
            (5, "-N01S05".into()),
            (6, "-N01S06".into())
        ]
    );
    let types: Vec<String> = rows.iter().filter(|r| !r["tag"].is_null()).map(|r| s(&r["plc_type"]).to_uppercase()).collect();
    assert_eq!(types, ["CPU", "CM", "DI", "DI", "AI", "IOL", "DQ"]);
    let ch: Vec<Option<u64>> = rows.iter().filter(|r| !r["tag"].is_null()).map(|r| num(&r["channels"])).collect();
    assert_eq!(ch, [Some(0), Some(0), Some(16), Some(16), Some(4), Some(4), Some(16)], "channel counts from the registry");
    p.h.check();
}

/// Placing a `plccpu` or `plcim` makes a node, no prompt; `plcim`, `plcpm`, `plccm` exist as
/// starters.
#[test]
fn a_new_bodies_exist_and_a_head_slot_is_a_node() {
    let mut h = H::new(0x7045_a002);
    for key in ["plcim", "plcpm", "plccm"] {
        let v = h.run("symbols", json!({"query": key})).unwrap();
        assert!(v["symbols"].as_array().is_some_and(|a| a.iter().any(|x| x["key"] == key)), "{key} is a starter: {v}");
    }
    let im = h.run("place", json!({"symbol": "plcim", "at": [100, 200]})).unwrap();
    let v = h.run("plcnodes", json!({})).unwrap();
    let nodes = v["nodes"].as_array().cloned().unwrap_or_default();
    assert_eq!(nodes.len(), 1, "{v}");
    assert_eq!((nodes[0]["tag"].as_str(), im["tag"].as_str()), (Some("-N01"), Some("-N01S00")), "{v}");
    h.check();
}

/// Typed at the command line, Place Symbol of a slot body asks Node (default the only node) and
/// Slot (default the next free); Enter takes both; Esc writes nothing; `None` places it out of any
/// node.
#[test]
fn a_place_prompts_node_then_slot() {
    let mut p = fixture_p(0x7045_a003);
    p.h.activate(p.cpu_page);
    let prompt = |h: &H| h.s.current_prompt().map(|p| p.display()).unwrap_or_default();
    let head = p.h.head();
    p.h.s.cmdline("place").unwrap();
    p.h.s.cmdline("plcdi").unwrap();
    let q = prompt(&p.h);
    assert!(q.starts_with("Node") && q.contains("None") && q.contains("<-N01>"), "{q}");
    p.h.s.input(Input::Cancel).unwrap();
    assert!(p.h.s.running.is_none());
    assert_eq!(p.h.head(), head, "Esc writes nothing");

    p.h.s.cmdline("place").unwrap();
    p.h.s.cmdline("plcdi").unwrap();
    p.h.s.input(Input::Enter).unwrap();
    let q = prompt(&p.h);
    assert!(q.starts_with("Slot") && q.contains("<1>"), "{q}");
    p.h.s.input(Input::Enter).unwrap();
    p.h.s.cmdline("140,200").unwrap();
    assert_eq!(p.h.head(), head + 1, "one transaction");
    let d = p.h.doc();
    let c = by_tag(&d, "-N01S01");
    assert_eq!(doc_prop(&d, c, "plc.slot_number").as_deref(), Some("1"));
    let _ = p.h.s.input(Input::Cancel);
    // Next slot: the slot default moves on.
    p.h.s.cmdline("place").unwrap();
    p.h.s.cmdline("plcdq").unwrap();
    p.h.s.input(Input::Enter).unwrap();
    assert!(prompt(&p.h).contains("<2>"), "{}", prompt(&p.h));
    p.h.s.input(Input::Cancel).unwrap();
    // `None`: out of any node, no Slot prompt.
    p.h.s.cmdline("place").unwrap();
    p.h.s.cmdline("plcdq").unwrap();
    p.h.s.cmdline("None").unwrap();
    assert!(!prompt(&p.h).starts_with("Slot"), "{}", prompt(&p.h));
    p.h.s.cmdline("220,200").unwrap();
    let _ = p.h.s.input(Input::Cancel);
    let d = p.h.doc();
    let c = by_tag(&d, "-A03");
    assert_eq!((doc_prop(&d, c, "plc.node"), doc_prop(&d, c, "plc.slot_number")), (None, None));
    p.h.check();
}

/// Placing a slot body when the project has no node asks nothing and leaves it in no node.
#[test]
fn a_no_node_no_prompt() {
    let mut h = H::new(0x7045_a004);
    let v = step(&mut h, "place", json!({"symbol": "plcdi", "at": [100, 200]}));
    let c: DeviceId = id(&v, "device");
    let d = h.doc();
    assert_eq!((doc_prop(&d, c, "plc.node"), doc_prop(&d, c, "plc.slot_number")), (None, None));
    let v = h.run("plcnodes", json!({})).unwrap();
    assert!(v["no_node"].to_string().contains("-A01"), "slots in no node in a last group: {v}");
}

// ------------------------------------------------------------------------------- slots

/// A taken slot is refused naming the holder and the next free slot; `swap: true` swaps the two
/// in one transaction; `node: null` takes a slot out; `u` undoes each.
#[test]
fn plcslot_refuses_swaps_and_takes_out() {
    let (mut p, c) = with_slots(0x7045_b001);
    let (a03, a04) = (c["-N01S02"], c["-N01S03"]);
    let e = refused(
        &mut p.h,
        "plcslot",
        json!({"slot": a04.hex(), "slot_number": 2}),
        &["Slot 2 of -N01 holds -N01S02", "Pick another slot, or Enter for the next free one (7)."],
    );
    assert!(!e.contains(&p.node.hex()), "{e}");
    step(&mut p.h, "plcslot", json!({"slot": a04.hex(), "slot_number": 2, "swap": true}));
    let d = p.h.doc();
    assert_eq!((doc_prop(&d, a04, "plc.slot_number").as_deref(), doc_prop(&d, a03, "plc.slot_number").as_deref()), (Some("2"), Some("3")), "swapped");
    // Out of the node.
    step(&mut p.h, "plcslot", json!({"slot": a03.hex(), "node": null}));
    let d = p.h.doc();
    assert_eq!((doc_prop(&d, a03, "plc.node"), doc_prop(&d, a03, "plc.slot_number")), (None, None));
    // Back in, named slot.
    step(&mut p.h, "plcslot", json!({"slot": a03.hex(), "node": p.node.hex(), "slot_number": 12}));
    assert_eq!(doc_prop(&p.h.doc(), a03, "plc.slot_number").as_deref(), Some("12"));
    p.h.check();
}

/// `plcslot {slot}` on a slot already in a slot moves it to the next free slot (7 in fixture P
/// after the swap).
#[test]
fn plcslot_without_slot_takes_the_next_free_one() {
    let (mut p, c) = with_slots(0x7045_b004);
    let a03 = c["-N01S02"];
    let v = p.h.run("plcslot", json!({"slot": a03.hex()})).unwrap();
    assert_eq!(doc_prop(&p.h.doc(), a03, "plc.slot_number").as_deref(), Some("7"), "{v}");
}

/// With two nodes, `plcslot` without `node` on a slot in no node is refused naming both.
#[test]
fn two_nodes_need_a_name() {
    let mut p = fixture_p(0x7045_b002);
    p.h.activate(p.cpu_page);
    p.h.run("place", json!({"symbol": "plcim", "at": [400, 200], "tag": "-A20"})).unwrap();
    let v = place_slot(&mut p.h, "plcdi", 140.0, json!({"node": null}));
    let slot: DeviceId = id(&v, "device");
    refused(&mut p.h, "plcslot", json!({"slot": slot.hex()}), &["Name a node: the project has 2 (-A20, -N01)."]);
}

/// The echo of a move counts the slots whose automatic addresses change.
#[test]
fn plcslot_echo_names_tags_and_counts() {
    let (mut p, c) = with_slots(0x7045_b003);
    p.h.run("plcslot", json!({"slot": c["-N01S06"].hex(), "slot_number": 9})).unwrap();
    let e = echo(&p.h, 3);
    assert!(e.contains("-N01S06: -N01 slot 6 \u{2192}") && e.contains("slot 9"), "{e}");
    // -N01S06 is the last slot: no automatic address moves, so no count (`live_addresses_fix_and_clear` checks the count).
    assert!(!e.contains(&p.node.hex()), "{e}");
}

// ------------------------------------------------------------------------------- slot and node rows

/// `slot-range`: a slot in slot 40 of a 32-slot node; **Raise -N01 to 40 slots** (object-level
/// `plc.slots`) clears it; **Move to slot 5** (`plcslot`) clears it too.
#[test]
fn slot_range_row_and_both_fixes() {
    let (mut p, c) = with_slots(0x7045_c001);
    p.h.run("setprop", json!({"device": c["-N01S03"].hex(), "key": "plc.slot_number", "value": "40"})).unwrap();
    let rows = checks_of(&mut p.h, "slot-range");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let t = rows[0].to_string();
    assert!(t.contains("-N01S40 has slot number 40; -N01 has slots 1\u{2013}32"), "{t}");
    assert!(!rows[0]["object"].to_string().contains(&p.node.hex()), "{t}");
    assert_eq!(rows[0]["severity"], "warning");
    rows_have_a_way_out(&mut p.h, "slot-range");
    step(&mut p.h, "setprop", json!({"device": p.node.hex(), "key": "plc.slots", "value": "40"}));
    assert!(checks_of(&mut p.h, "slot-range").is_empty());
    p.h.cmdline("u");
    assert_eq!(checks_of(&mut p.h, "slot-range").len(), 1);
    step(&mut p.h, "plcslot", json!({"slot": c["-N01S03"].hex(), "slot_number": 7}));
    assert!(checks_of(&mut p.h, "slot-range").is_empty());
}

/// A `plc.node` that is random hex, a deleted node's ID or a DI slot's ID is a `node-missing` row
/// (never a refusal on open, never a crash); **Put in node…** and **Take out of node** both clear
/// it.
#[test]
fn node_missing_from_a_hand_made_file() {
    let (mut p, c) = with_slots(0x7045_c002);
    raw_setprop(&mut p.h, c["-N01S02"], "plc.node", Some("0123456789abcdef0123456789abcdef"));
    raw_setprop(&mut p.h, c["-N01S03"], "plc.node", Some(&c["-N01S04"].hex())); // a slot, not a node
    // A node that is no longer one (a device retyped by hand).
    let d = p.h.doc();
    let gone = c["-N01S05"];
    let mut was = d.devices()[&gone].clone();
    was.device_type = ecad_model::DeviceType::PlcNode(ecad_model::objects::plc::PlcNode::default());
    raw(&mut p.h, vec![ecad_model::Op::ModifyDevice { id: gone, before: d.devices()[&gone].clone(), after: was }]);
    raw_setprop(&mut p.h, c["-N01S04"], "plc.node", Some(&gone.hex()));
    let d = p.h.doc();
    let mut slot = d.devices()[&gone].clone();
    slot.device_type = ecad_electrical::plc::types::of_slot(ecad_electrical::plc::node::SlotKind::Dq);
    raw(&mut p.h, vec![ecad_model::Op::ModifyDevice { id: gone, before: d.devices()[&gone].clone(), after: slot }]);
    let mut h = reload(p.h, "node missing", 0x7045_c102);
    let rows = checks_of(&mut h, "node-missing");
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows.iter().any(|r| r.to_string().contains("-A03 names a node that is not in the project")), "{rows:?}");
    rows_have_a_way_out(&mut h, "node-missing");
    read_everything(&mut h);
    let d = h.doc();
    let node = by_tag(&d, "-N01");
    let (a03, a04) = (by_tag(&d, "-A03"), by_tag(&d, "-A04"));
    step(&mut h, "plcslot", json!({"slot": a03.hex(), "node": node.hex(), "slot_number": 20}));
    step(&mut h, "plcslot", json!({"slot": a04.hex(), "node": null}));
    let d = h.doc();
    assert_eq!((doc_prop(&d, a04, "plc.node"), doc_prop(&d, a04, "plc.slot_number")), (None, None));
    assert_eq!(checks_of(&mut h, "node-missing").len(), 1, "only -A04 left");
    h.check();
}

/// `slot-twice` (two slots in one slot, as a merge leaves it): an Error with the second slot's
/// go-to; **Move -N01S06 to slot n** (next free) clears it.
#[test]
fn slot_twice_row_and_fix() {
    let (mut p, c) = with_slots(0x7045_7e001);
    raw_setprop(&mut p.h, c["-N01S06"], "plc.slot_number", Some("3"));
    let mut h = reload(p.h, "slot twice", 0x7045_7e101);
    let rows = checks_of(&mut h, "slot-twice");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let t = rows[0].to_string();
    assert!(t.contains("-N01 slot 3 is given to -A04, -A07"), "{t}");
    assert_eq!(rows[0]["severity"], "error");
    rows_have_a_way_out(&mut h, "slot-twice");
    let a07 = c["-N01S06"];
    step(&mut h, "plcslot", json!({"slot": a07.hex()}));
    assert!(checks_of(&mut h, "slot-twice").is_empty());
}

/// A second CPU put in a node by command is done and the reply says so, however it comes there. It is one row of the node
/// until it is taken out. Placed with no node named, a CPU starts a node of its own.
#[test]
fn a_second_cpu_in_a_node_is_said_by_the_reply_and_is_a_row() {
    let Node { mut h, cpu: r, .. } = node(0x7045_cb01);
    let alone = h.run("place", json!({"symbol": "plccpu", "at": [200, 100]})).unwrap();
    assert!(!alone["message"].as_str().unwrap_or_default().contains("CPUs"), "{alone}");
    assert!(checks_of(&mut h, "second-cpu").is_empty());
    let placed = h.run("place", json!({"symbol": "plccpu", "at": [100, 100], "node": r.hex()})).unwrap();
    assert!(placed["message"].as_str().unwrap().contains("-N01 has 2 CPUs now: -N01S00, "), "{placed}");
    let added = h.run("plcadd", json!({"plc_type": "CPU", "node": r.hex()})).unwrap();
    assert!(added["message"].as_str().unwrap().contains("-N01 has 3 CPUs now: "), "{added}");
    let rows = checks_of(&mut h, "second-cpu");
    assert_eq!(rows.len(), 1, "one row a node: {rows:?}");
    assert!(rows[0].to_string().contains("-N01 has 3 CPUs: -N01S00, "), "{rows:?}");
    assert_eq!(rows[0]["severity"], "warning");
    for v in [&placed, &added] {
        h.run("plcslot", json!({"slot": v["device"], "node": null})).unwrap();
    }
    assert!(checks_of(&mut h, "second-cpu").is_empty());
    let back = h.run("plcslot", json!({"slot": added["device"], "node": r.hex()})).unwrap();
    assert!(back["message"].as_str().unwrap().contains("-N01 has 2 CPUs now: "), "{back}");
    // Any other slot says nothing of it.
    let di = h.run("plcadd", json!({"plc_type": "DI", "node": r.hex()})).unwrap();
    assert!(!di["message"].as_str().unwrap().contains("CPUs"), "{di}");
    h.check();
}

/// Slot bodies with no node keys open as slots in no node: one `no_node` Note count row;
/// **Put in node…** (`plcslot`) works.
#[test]
fn slot_bodies_with_no_node_keys_open_as_slots_in_no_node() {
    let (mut p, c) = with_slots(0x7045_e001);
    for t in ["-N01S02", "-N01S03", "-N01S04"] {
        raw_setprop(&mut p.h, c[t], "plc.node", None);
        raw_setprop(&mut p.h, c[t], "plc.slot_number", None);
    }
    let mut h = reload(p.h, "034 era", 0x7045_e101);
    let rows = checks_of(&mut h, "no-node");
    assert_eq!(rows.len(), 1, "one count row: {rows:?}");
    assert!(rows[0].to_string().contains("3 PLC slots are in no node"), "{}", rows[0]);
    assert_eq!(rows[0]["severity"], "note");
    let v = h.run("plcnodes", json!({})).unwrap();
    assert!(v["no_node"].as_array().is_some_and(|a| a.len() == 3), "{v}");
    let d = h.doc();
    step(&mut h, "plcslot", json!({"slot": by_tag(&d, "-A03").hex(), "node": by_tag(&d, "-N01").hex()}));
    assert!(checks_of(&mut h, "no-node")[0].to_string().contains("2 PLC slots"));
}

// ------------------------------------------------------------------------------- save, reopen and deleting a node

/// Save, reopen, compare: nodes, slots, channel counts and `plc.node` survive exactly; retagging
/// the node changes no slot property and every caption follows.
#[test]
fn round_trip_and_retag() {
    let (mut p, c) = with_slots(0x7045_d001);
    p.h.run("setprop", json!({"device": c["-N01S03"].hex(), "key": "plc.channels", "value": "32"})).unwrap();
    let before = p.h.doc();
    let rows_before = slots(&mut p.h, "-N01");
    let cpu_page = p.cpu_page;
    let mut h = reload(p.h, "round trip", 0x7045_d101);
    let after = h.doc();
    assert_eq!(after.devices(), before.devices(), "every property, plc.node included, round-trips");
    assert_eq!(slots(&mut h, "-N01"), rows_before);
    let node = by_tag(&after, "-N01");
    let props_before: Vec<_> = c.values().map(|x| after.devices()[x].properties.clone()).collect();
    h.run("setdefault", json!({"key": "plc.slot.tag", "level": "project", "value": "own"})).unwrap();
    h.activate(cpu_page);
    let caps: Vec<String> = text_values(&mut h, cpu_page).into_iter().filter(|t| t.starts_with("-N01 slot ")).collect();
    assert_eq!(caps.len(), 7, "a caption per slot in a node: {caps:?}");
    step(&mut h, "setprop", json!({"device": node.hex(), "key": "tag", "value": "-A10"}));
    let d = h.doc();
    let props_after: Vec<_> = c.values().map(|x| d.devices()[x].properties.clone()).collect();
    assert_eq!(props_before, props_after, "retagging the node touches no slot");
    assert_eq!(slots(&mut h, "-A10").len(), rows_before.len());
    let texts = text_values(&mut h, cpu_page);
    assert!(texts.iter().any(|t| t == "-A10 slot 2"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.starts_with("-N01 slot")), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains(&node.hex())), "{texts:?}");
    h.check();
}

/// Deleting a node clears `plc.node` and `plc.slot_number` on its slots in the same transaction, says so,
/// and `u` restores both.
#[test]
fn deleting_a_node_takes_its_slots_out_in_one_transaction() {
    let (mut p, c) = with_slots(0x7045_f001);
    let before = p.h.doc();
    let head = p.h.head();
    p.h.run("devicedelete", json!({"device": p.node.hex()})).unwrap();
    assert_eq!(p.h.head(), head + 1, "one transaction");
    let d = p.h.doc();
    assert!(!d.devices().contains_key(&p.node));
    for x in c.values() {
        assert!(d.devices().contains_key(x), "slots stay");
        assert_eq!((doc_prop(&d, *x, "plc.node"), doc_prop(&d, *x, "plc.slot_number")), (None, None), "{}", doc_tag(&d, *x));
    }
    let ops = p.h.p(|p| p.ledger.log().last().map(|t| t.ops.clone())).unwrap_or_default();
    let cleared = ops
        .iter()
        .filter(
            |o| matches!(o, Op::ModifyDevice { after, .. } if matches!(&after.device_type, ecad_model::DeviceType::PlcSlot(m) if m.node.is_none())),
        )
        .count();
    assert_eq!(cleared, 7, "the same transaction clears each slot's key");
    let e = echo(&p.h, 3);
    assert!(e.contains("Deleted -N01; 7 slots are now in no node."), "{e}");
    assert!(checks_of(&mut p.h, "node-missing").is_empty(), "no dangling ID is left behind");
    p.h.cmdline("u");
    assert_eq!(model_parts(&p.h.doc()), model_parts(&before), "u restores the node and the keys");
    p.h.check();
}

/// Erasing the CPU's symbol deletes that slot; the node and its other slots stay as they were.
#[test]
fn erasing_the_cpu_leaves_the_node_and_its_other_slots() {
    let (mut p, c) = with_slots(0x7045_f002);
    let cpu = by_tag(&p.h.doc(), "-N01S00");
    let item = p.h.symbol_item(cpu);
    let handle = p.h.handle_of(p.cpu_page, item);
    let head = p.h.head();
    p.h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    assert_eq!(p.h.head(), head + 1);
    let d = p.h.doc();
    assert!(!d.devices().contains_key(&cpu) && d.devices().contains_key(&p.node));
    for x in c.values() {
        assert_eq!(doc_prop(&d, *x, "plc.node"), Some(p.node.hex()), "{}", doc_tag(&d, *x));
    }
    assert!(checks_of(&mut p.h, "node-missing").is_empty());
}

/// Properties on a slot body shows the node's tag, never the hex ID; a node has its
/// own rows.
#[test]
fn inspector_shows_the_node_tag() {
    let (mut p, c) = with_slots(0x7045_f003);
    let hex = p.node.hex();
    let item = p.h.symbol_item(c["-N01S03"]);
    let handle = p.h.handle_of(p.cpu_page, item);
    let page = p.cpu_page;
    let view = p.h.p(|pr| ecad_engine::properties::props::view(pr, Some(page), &[handle]));
    let rows: Vec<_> = view.sections.iter().flat_map(|s| s.rows.iter().map(move |r| (s.title.clone(), r.clone()))).collect();
    for (_, r) in &rows {
        assert!(!r.value.to_lowercase().contains(&hex.to_lowercase()), "the inspector shows hex: {r:?}");
        assert!(r.choices.iter().all(|c| !c.to_lowercase().contains(&hex.to_lowercase())), "choices show hex: {r:?}");
    }
    // As built the Slot rows join the device's section.
    let slot: Vec<_> = rows.iter().filter(|(_, r)| r.key.starts_with("plc.")).map(|(_, r)| r).collect();
    let node_row = slot.iter().find(|r| r.label == "Node").unwrap_or_else(|| panic!("Properties: Node row: {rows:?}"));
    assert_eq!(node_row.value, "-N01");
    assert!(node_row.choices.iter().any(|c| c == "None") && node_row.choices.iter().any(|c| c == "-N01"), "{node_row:?}");
    assert!(slot.iter().any(|r| r.label == "Slot" && r.value == "3"), "{slot:?}");
    assert!(slot.iter().any(|r| r.label == "Channels"), "{slot:?}");
}

/// Each `plcslot` transaction's label never holds the hex ID.
#[test]
fn history_labels_name_the_tag() {
    let (mut p, c) = with_slots(0x7045_f004);
    p.h.run("plcslot", json!({"slot": c["-N01S03"].hex(), "slot_number": 9})).unwrap();
    p.h.run("plcslot", json!({"slot": c["-N01S04"].hex(), "node": null})).unwrap();
    let hex = p.node.hex();
    let labels: Vec<String> = p.h.p(|p| p.ledger.log().iter().map(|t| t.label.to_string()).collect());
    for l in &labels {
        assert!(!l.contains(&hex), "{l}");
    }
}

// ------------------------------------------------------------------------------- registry

/// `defaults {group: "PLC"}` lists the a-entries; a node's own `plc.slots` and `plc.slot.first` (`setprop`)
/// change `plcnodes` and the next free slot; a `plc.di.channels` project value changes the
/// count of slots with no own value only.
#[test]
fn registry_a_entries() {
    let (mut p, c) = with_slots(0x7045_8e001);
    let d = p.h.run("defaults", json!({"group": "PLC"})).unwrap();
    let keys: Vec<String> = d["defaults"].as_array().map(|a| a.iter().map(|r| s(&r["key"])).collect()).unwrap_or_default();
    for k in [
        "plc.slots",
        "plc.slot.first",
        "plc.di.channels",
        "plc.dq.channels",
        "plc.ai.channels",
        "plc.ao.channels",
        "plc.iol.channels",
        "plc.slot.caption",
        "plc.text.caption.show",
    ] {
        assert!(keys.iter().any(|x| x == k), "{k} missing from {keys:?}");
    }
    p.h.run("setprop", json!({"device": c["-N01S03"].hex(), "key": "plc.channels", "value": "8"})).unwrap();
    step(&mut p.h, "setdefault", json!({"key": "plc.di.channels", "level": "project", "value": 32}));
    // A placed slot keeps its count; a new one takes the project's.
    assert_eq!(slot_row(&mut p.h, "-N01S02").and_then(|r| num(&r["channels"])), Some(16));
    let v = place_slot(&mut p.h, "plcdi", 460.0, json!({}));
    assert_eq!(doc_prop(&p.h.doc(), id(&v, "device"), "plc.channels").as_deref(), Some("32"));
    assert_eq!(slot_row(&mut p.h, "-N01S03").and_then(|r| num(&r["channels"])), Some(8), "own value kept");
    step(&mut p.h, "setprop", json!({"device": p.node.hex(), "key": "plc.slot.first", "value": "0"}));
    step(&mut p.h, "plcslot", json!({"slot": "-N01S00", "node": null}));
    let v = place_slot(&mut p.h, "plcdq", 500.0, json!({}));
    assert_eq!(doc_prop(&p.h.doc(), id(&v, "device"), "plc.slot_number").as_deref(), Some("0"), "slot 0 is free once slots start at 0");
}

// ------------------------------------------------------------------------------- hostile input

/// Hostile slots, counts, nodes and captions: a refusal in words or a Checks row, never a
/// panic; every read still works.
#[test]
fn hostile_slots_nodes_and_captions() {
    let (mut p, c) = with_slots(0x7045_ae001);
    let a03 = c["-N01S02"].hex();
    for v in ["-1", "1000", "99999999999999999999", "", " 3", "3.5", "NaN", "\u{0663}"] {
        survives(&mut p.h, "setprop", json!({"device": a03, "key": "plc.slot_number", "value": v}));
        survives(&mut p.h, "plcslot", json!({"slot": a03, "slot_number": v}));
    }
    for v in [json!(-1), json!(1000), json!(1e300), json!(u64::MAX), json!("x"), json!([1])] {
        survives(&mut p.h, "plcslot", json!({"slot": a03, "slot_number": v}));
    }
    for v in ["257", "-1", "99999999999999999999", "1e9"] {
        survives(&mut p.h, "setprop", json!({"device": a03, "key": "plc.channels", "value": v}));
    }
    for v in [json!("{node}{nope}"), json!("x".repeat(10_000)), json!("{slot_number:99}"), json!("{")] {
        survives(&mut p.h, "setdefault", json!({"key": "plc.slot.caption", "level": "project", "value": v}));
    }
    for v in [json!(0), json!(1000), json!(-5), json!("many")] {
        survives(&mut p.h, "setprop", json!({"device": p.node.hex(), "key": "plc.slots", "value": v}));
    }
    // A slot naming itself; the largest slot and count the module holds.
    raw_setprop(&mut p.h, c["-N01S02"], "plc.node", Some(&c["-N01S02"].hex()));
    raw_setprop(&mut p.h, c["-N01S03"], "plc.slot_number", Some("999"));
    raw_setprop(&mut p.h, c["-N01S04"], "plc.channels", Some("256"));
    let mut h = reload(p.h, "hostile a", 0x7045_ae101);
    read_everything(&mut h);
    survives(&mut h, "plcslot", json!({"slot": "zz", "slot_number": 1}));
    survives(&mut h, "plcslot", json!({"slot": null}));
    survives(&mut h, "plcnodes", json!({"node": "0123"}));
    h.check();
}

/// Swap, take-out and delete all keep undo/redo/replay exact (the harness checks replay and the
/// projection after every step).
#[test]
fn a_undo_redo_replay_across_node_edits() {
    let (mut p, c) = with_slots(0x7045_be001);
    let start = p.h.doc();
    p.h.run("plcslot", json!({"slot": c["-N01S02"].hex(), "slot_number": 4, "swap": true})).unwrap();
    p.h.run("plcslot", json!({"slot": c["-N01S05"].hex(), "node": null})).unwrap();
    p.h.run("devicedelete", json!({"device": p.node.hex()})).unwrap();
    for _ in 0..3 {
        p.h.cmdline("u");
    }
    assert_eq!(model_parts(&p.h.doc()), model_parts(&start));
    p.h.check();
}

/// A node, one of its slots and a wire deleted together: the slot goes, it is not left on no node, and the others are.
#[test]
fn a_node_and_a_slot_of_it_are_deleted_in_one_edit() {
    let mut h = H::new(0x0360_0c03);
    h.first_page();
    let add = |h: &mut H, p: Value| -> DeviceId { id(&h.run("plcadd", p).unwrap(), "device") };
    let cpu = add(&mut h, json!({"plc_type": "CPU"}));
    let node = node_with(&mut h, cpu);
    let slots: Vec<DeviceId> = (0..3).map(|_| add(&mut h, json!({"plc_type": "DI", "node": node.hex()}))).collect();
    let copy = h.run("ecadduplicate", json!({"devices": [slots[0].hex(), slots[1].hex(), node.hex()]})).unwrap();
    assert_eq!(copy["made"].as_array().unwrap().len(), 1, "a slot given with its node is copied once, with it: {copy}");
    h.run("undo", json!({})).unwrap();
    let wire: ecad_model::WireId = id(&h.wire_pp(&[(0.0, 0.0), (0.0, 40.0)]).unwrap(), "wire");
    let (before, steps) = (h.doc(), h.cfg(|p| p.ledger.log().len()));
    h.run("ecaddelete", json!({"devices": [slots[0].hex(), node.hex()], "wires": [wire.hex()]})).unwrap();
    assert_eq!(h.cfg(|p| p.ledger.log().len()), steps + 1, "one undo step");
    let d = h.doc();
    assert!(!d.wires().contains_key(&wire) && [node, slots[0]].iter().all(|c| !d.devices().contains_key(c)));
    for s in &slots[1..] {
        assert_eq!(ecad_electrical::plc::node::node_ref(&d, *s), ecad_electrical::plc::node::NodeRef::None);
    }
    h.run("undo", json!({})).unwrap();
    assert_eq!((h.doc().devices(), h.doc().wires()), (before.devices(), before.wires()));
}

/// A new project names a slot by its node and number, the node lettered N, wherever its name is said; a slot in no node by
/// its own tag. The project can name them all by their own tags.
#[test]
fn a_new_project_tags_a_slot_by_its_node_and_number() {
    let mut h = H::new(4517);
    let cpu = placed_node(&mut h, "plccpu", 50.0, 200.0);
    let coupler = placed_node(&mut h, "plcim", 50.0, 400.0);
    let put = |h: &mut H, x: f64, node: Value| -> DeviceId { id(&place(h, "plcdi", x, 200.0, node).unwrap(), "device") };
    let five = put(&mut h, 100.0, json!({"node": cpu.hex(), "slot_number": 5}));
    let other = put(&mut h, 140.0, json!({"node": coupler.hex(), "slot_number": 12}));
    let loose = put(&mut h, 180.0, json!({"node": null}));
    let shown = |h: &mut H, c| ecad_electrical::devices::tags::tag_shown_of(&h.doc(), c).unwrap();
    assert_eq!([cpu, coupler, five, other].map(|c| shown(&mut h, c)), ["-N01", "-N02", "-N01S05", "-N02S12"]);
    let own = |h: &mut H, c| prop(h, c, "tag").unwrap();
    assert_eq!(shown(&mut h, loose), own(&mut h, loose), "in no node: its own");
    // Found by that name, and listed by it.
    let v = h.run("plcslot", json!({"slot": "N01S05", "slot_number": 6})).unwrap();
    assert_eq!(shown(&mut h, five), "-N01S06", "it follows its number: {v}");
    assert!(h.run("plcnodes", json!({})).unwrap().to_string().contains("\"-N01S06\""));
    h.run("setdefault", json!({"key": "plc.slot.tag", "value": "own"})).unwrap();
    assert_eq!(shown(&mut h, five), own(&mut h, five));
}
