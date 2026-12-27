//! Fixes to PLC nodes: merging a node keeps the node's conditions,
//! the I/O list follows target changes that are not a tag or a wire property, kept-model paths
//! walk no project, and `plcslot {slot}` takes the next free slot.

use ecad_model::{DeviceId, PageId, Subject};
use serde_json::{Value, json};

use crate::common::{H, id};
use crate::plc::contracts::by_tag;
use crate::plc::contracts::{placed, placed_node, prop};

fn node_of(h: &mut H, c: DeviceId) -> Option<String> {
    prop(h, c, "plc.node")
}

/// A node `-N01` with a CPU and two DI slots in slots 1 and 2, and a node `-N02` with a bus coupler.
fn two_nodes(seed: u64) -> (H, DeviceId, Vec<DeviceId>, DeviceId) {
    let mut h = H::new(seed);
    let cpu = placed_node(&mut h, "plccpu", 50.0, 400.0);
    let slots = vec![placed(&mut h, "plcdi", 100.0, 400.0), placed(&mut h, "plcdi", 140.0, 400.0)];
    let k = placed_node(&mut h, "plcim", 300.0, 400.0);
    (h, cpu, slots, k)
}

#[test]
fn merging_a_node_by_tag_re_points_its_slots_in_the_same_transaction() {
    let (mut h, cpu, slots, k) = two_nodes(4581);
    let ktag = crate::plc::contracts::tag(&mut h, k);
    let before = h.head();
    h.run("setprop", json!({"device": cpu.hex(), "key": "tag", "value": ktag, "merge": true})).unwrap();
    assert_eq!(h.head(), before + 1, "one transaction");
    let d = h.doc();
    assert!(!d.devices().contains_key(&cpu), "the node device merged away");
    for c in &slots {
        assert_eq!(node_of(&mut h, *c), Some(k.hex()), "re-pointed to the node it went into");
    }
    assert!(crate::plc::contracts::checks_of(&mut h, "node-missing").is_empty());
    let r = h.run("plcnodes", json!({})).unwrap();
    assert_eq!(r["nodes"][0]["tag"], json!(ktag));
    crate::plc::contracts::same_as_built(&mut h);
    h.cmdline("u");
    for c in &slots {
        assert_eq!(node_of(&mut h, *c), Some(cpu.hex()), "undo puts both back");
    }
}

/// A node is only its slots: it is not made one with a device that has terminals.
#[test]
fn a_node_does_not_merge_with_a_device() {
    let (mut h, cpu, ..) = two_nodes(4583);
    let k = placed(&mut h, "no", 300.0, 300.0);
    let ktag = crate::plc::contracts::tag(&mut h, k);
    let before = h.head();
    let e = h.run("setprop", json!({"device": cpu.hex(), "key": "tag", "value": ktag, "merge": true})).unwrap_err();
    assert!(e.contains("-N01 is a PLC node"), "{e}");
    assert_eq!(h.head(), before);
}

#[test]
fn make_them_one_re_points_the_slots_too() {
    // Make them one (a branch merge's tag clash) runs `plan_merge`: the same ops.
    let (mut h, cpu, slots, k) = two_nodes(4582);
    let d = h.doc();
    let ops = h.cfg(|p| ecad_electrical::devices::merge::plan_merge(&d, &mut p.ids, cpu, k)).unwrap().ops;
    for c in &slots {
        let repointed = ops.iter().any(|op| {
            matches!(op, ecad_model::Op::ModifyDevice { id, after, .. }
                if id == c && matches!(&after.device_type, ecad_model::DeviceType::PlcSlot(m) if m.node == Some(k)))
        });
        assert!(repointed, "slot re-pointed in the merge's ops");
    }
    let mut after = d.clone();
    for op in &ops {
        op.apply(&mut after).unwrap();
    }
    assert!(ecad_engine::checks::all(&after, 1e-6).iter().all(|c| c.kind.name() != "node-missing"), "no dangling ID");
}

/// A DI slot `-N01S01` whose channel 0 is wired through strip terminal `-X01` to lamp `-P01`.
fn wired_through_a_strip(seed: u64) -> (H, DeviceId, DeviceId, PageId) {
    let mut h = H::new(seed);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    placed(&mut h, "lamp", 100.0, 260.0);
    h.wire_pp(&[(100.0, 250.0), (100.0, 150.0)]).unwrap();
    let v = h.run("terminalblocks", json!({"from": [95.0, 230.0], "to": [105.0, 230.0]})).unwrap();
    let strip: DeviceId = id(&v, "strip");
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [115.0, 200.0]})).unwrap();
    let page: PageId = id(&h.run("newpage", json!({"report": "I/O list"})).unwrap(), "page");
    (h, di, strip, page)
}

fn targets(h: &mut H) -> Vec<String> {
    let v = h.run("iolist", json!({"slot": "-N01S01"})).unwrap();
    v["rows"][0]["targets"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|t| format!("{}:{}", t["device"].as_str().unwrap_or(""), t["point"].as_str().unwrap_or("")))
        .collect()
}

#[test]
fn review_2_renumbering_a_strip_shows_on_the_slots_io_rows() {
    let (mut h, _, strip, _page) = wired_through_a_strip(4583);
    let stag = crate::plc::contracts::tag(&mut h, strip);
    assert!(targets(&mut h).contains(&format!("{stag}:1")), "{:?}", targets(&mut h));
    h.run("renumber", json!({"kind": "terminal_blocks", "scope": "all", "start": 5})).unwrap();
    assert!(targets(&mut h).contains(&format!("{stag}:5")), "{:?}", targets(&mut h));
}

#[test]
fn review_2_renaming_a_continuation_shows_on_the_slots_io_rows() {
    let mut h = H::new(4584);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    // Channel 0 on a wire ending at continuation A; a lamp wired to continuation B.
    h.run("place", json!({"symbol": "continuation", "at": [100, 250], "name": "A"})).unwrap();
    h.wire_pp(&[(100.0, 250.0), (100.0, 150.0)]).unwrap();
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [115.0, 200.0]})).unwrap();
    let b = h.run("place", json!({"symbol": "continuation", "at": [300, 250], "name": "B"})).unwrap();
    let b: ecad_model::AidId = id(&b, "aid");
    placed(&mut h, "lamp", 300.0, 160.0);
    h.wire_pp(&[(300.0, 250.0), (300.0, 165.0)]).unwrap();
    h.run("newpage", json!({"report": "I/O list"})).unwrap();
    assert!(!targets(&mut h).iter().any(|t| t.ends_with(":X1")), "{:?}", targets(&mut h));
    h.run("setprop", json!({"aids": [b.hex()], "key": "name", "value": "A"})).unwrap();
    assert!(targets(&mut h).iter().any(|t| t.ends_with(":X1")), "the lamp is a target now: {:?}", targets(&mut h));
}

#[test]
fn review_3_kept_model_paths_walk_no_project() {
    let mut h = H::new(4585);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    placed(&mut h, "plcai", 140.0, 400.0);
    for i in 0..4 {
        let x = 100.0 + 20.0 * f64::from(i);
        h.wire_pp(&[(x, 250.0), (x, 150.0)]).unwrap();
    }
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [175.0, 200.0]})).unwrap();
    // A channel's text (its page with cells redrawn) and a slot's channel count (its node's pages).
    // Run straight on the session: the harness's own check projects pages without the kept model.
    h.s.execute("plcchannel", &json!({"slot": di.hex(), "channel": 0, "text": "Pump"})).unwrap();
    h.s.execute("setprop", &json!({"device": di.hex(), "key": "plc.channels", "value": "8"})).unwrap();
    // The inspector on a cell.
    let page = h.first_page();
    let d = h.doc();
    let cell = d
        .representations_of(Subject::Device(di))
        .find(|(_, r)| r.role == ecad_model::Role::Part(ecad_model::PartRole::Channel))
        .and_then(|(_, r)| r.items.first().copied())
        .expect("a cell");
    let handle = h.handle_of(page, cell);
    let v = h.pv(|p, _| ecad_engine::properties::props::view(p, Some(page), &[handle]));
    let row = v.sections.iter().flat_map(|s| s.rows.iter()).find(|r| r.label == "Address").cloned().expect("an Address row");
    assert!(row.value.starts_with("I0."), "{}", row.value);
    // A node's slots come from the index: no walk to count.
    h.check();
}

#[test]
fn review_3_the_io_sheet_count_comes_from_kept_row_counts() {
    let mut h = H::new(4586);
    placed(&mut h, "plccpu", 50.0, 400.0);
    for (i, key) in ["plcdi", "plcai", "plcdq"].iter().enumerate() {
        placed(&mut h, key, 100.0 + 40.0 * i as f64, 400.0);
    }
    let di = by_tag(&h.doc(), "-N01S01");
    let page: PageId = id(&h.run("newpage", json!({"report": "I/O list"})).unwrap(), "page");
    for n in ["16", "64", "120"] {
        h.run("setprop", json!({"device": di.hex(), "key": "plc.channels", "value": n})).unwrap();
        let (kept, laid) = h.cfg(|p| {
            let d = p.ledger.document().clone();
            // The packing of the rows as made from scratch.
            let made = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
            let count = |o| ecad_electrical::pages::generated::sheets_of(&d, page, Some(o));
            (count(p.reports()), count(&made))
        });
        assert_eq!(kept, laid, "{n} channels");
    }
}

#[test]
fn plcslot_without_a_slot_moves_to_the_next_free_slot() {
    let mut h = H::new(4587);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let a = placed(&mut h, "plcdi", 100.0, 400.0);
    placed(&mut h, "plcdi", 140.0, 400.0);
    let v: Value = h.run("plcslot", json!({"slot": a.hex()})).unwrap();
    assert_eq!(v["slot_number"], 3, "{v}");
}

/// A project symbol (a box with points A and B) placed with a DI slot's tag joins the slot: the
/// slot keeps its slot symbol, and the box's points are the slot's points named A and B.
#[test]
fn a_project_symbol_joins_a_plc_slot_by_its_tag() {
    let mut h = H::new(4590);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let slot = placed(&mut h, "plcdi", 100.0, 400.0);
    let t = crate::plc::contracts::tag(&mut h, slot);
    h.run(
        "symbolnew",
        json!({"name": "Box", "key": "box2",
            "graphics": [{"kind": "polyline", "vertices": [[-20, -15], [20, -15], [20, 15], [-20, 15]], "closed": true}],
            "points": [{"key": "A", "label": "A", "at": [-10, 15]}, {"key": "B", "label": "B", "at": [0, 15]}],
            "slots": [{"text": "tag", "at": [-18, 11], "h": "left", "v": "baseline"}],
            "defaults": {"prefix": "N"}}),
    )
    .unwrap();
    let before = h.doc().devices().get(&slot).and_then(|d| d.definition);
    let head = h.head();
    h.run("place", json!({"symbol": "box2", "at": [300, 400], "tag": t})).unwrap_or_else(|e| panic!("join {t}: {e}"));
    assert_eq!(h.head(), head + 1, "one transaction");
    let d = h.doc();
    assert_eq!(d.devices().get(&slot).and_then(|d| d.definition), before, "the slot keeps its slot symbol");
    let keys: Vec<String> =
        d.connection_points().values().filter(|p| p.device() == Some(slot)).filter_map(|p| p.key.as_ref().map(ToString::to_string)).collect();
    assert!(keys.iter().any(|k| k == "A") && keys.iter().any(|k| k == "B"), "the box's points: {keys:?}");
    d.check().unwrap_or_else(|e| panic!("the document holds: {e}"));
}
