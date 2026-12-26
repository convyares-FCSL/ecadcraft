//! PLC nodes and their
//! slots with one stated type and attributes, and their channels, stored and edited as fields.

use ecad_model::naming::text::Text;
use ecad_model::objects::plc::{
    AddressStyle, AnalogSignal, Coupler, Cpu, DigitalSignal, NetAddress, PlcNode, PlcSlot, PlcType, Protocol, Signal, SystemKind,
};
use ecad_model::{DeviceId, DeviceType, Document};
use serde_json::json;

use crate::common::{H, id};

fn placed(h: &mut H, symbol: &str, at: [f64; 2]) -> DeviceId {
    let v = h.run("place", json!({"symbol": symbol, "at": at})).unwrap_or_else(|e| panic!("{symbol}: {e}"));
    id::<DeviceId>(&v, "device")
}

fn placed_node(h: &mut H, symbol: &str, at: [f64; 2]) -> DeviceId {
    let c = placed(h, symbol, at);
    super::contracts::node_with(h, c)
}

fn node(doc: &Document, c: DeviceId) -> &PlcNode {
    match &doc.devices()[&c].device_type {
        DeviceType::PlcNode(r) => r,
        other => panic!("not a node: {other:?}"),
    }
}

fn slot(doc: &Document, c: DeviceId) -> &PlcSlot {
    match &doc.devices()[&c].device_type {
        DeviceType::PlcSlot(m) => m,
        other => panic!("not a slot: {other:?}"),
    }
}

/// A CPU and a bus coupler are slots like any other: each has a number, its own part and the full name of its place. The
/// node is the collection they are in and has nothing but a tag, a location and a function.
#[test]
fn a_cpu_and_a_coupler_are_slots_of_the_node_they_start() {
    let mut h = H::new(0x72_c1);
    let cpu = placed(&mut h, "plccpu", [40.0, 40.0]);
    let im = placed(&mut h, "plcim", [140.0, 40.0]);
    h.run("setprop", json!({"device": cpu.hex(), "key": "manufacturer_part_no", "value": "CPU-1"})).unwrap();
    let doc = h.doc();
    assert!(slot(&doc, cpu).plc_type.is_cpu());
    assert_eq!(slot(&doc, im).plc_type, PlcType::Coupler(Coupler { protocol: Protocol::Profinet }));
    let nodes = [cpu, im].map(|c| slot(&doc, c).node.unwrap());
    assert_eq!([cpu, im].map(|c| slot(&doc, c).slot_number), [Some(0), Some(0)]);
    assert_eq!([cpu, im].map(|c| super::contracts::tag(&mut h, c)), ["-N01S00", "-N02S00"]);
    assert_eq!(node(&doc, nodes[1]).cpu, Some(nodes[0]), "the project has one CPU");
    assert_eq!(ecad_electrical::plc::node::nodes(&doc).len(), 2);
    let n = &doc.devices()[&nodes[0]];
    assert!(n.main.is_none() && doc.connection_points_of(nodes[0]).next().is_none());
    assert!(doc.representations_of(ecad_model::Subject::Device(nodes[0])).next().is_none());
    // A CPU goes at any number of the node named, before its first slot too, and has channels of its own.
    let v = h.run("plcadd", json!({"plc_type": "CPU", "node": "-N02", "slot_number": 7})).unwrap();
    let second = id::<DeviceId>(&v, "device");
    assert_eq!(slot(&h.doc(), second).slot_number, Some(7));
    h.run("setprop", json!({"device": cpu.hex(), "key": "plc.channels", "value": "14 DI, 10 DQ"})).unwrap();
    assert_eq!(slot(&h.doc(), cpu).channel_count(), 24);
}

/// With the setting off, a node's first slot prints its node's tag alone on a page. Lists, replies and the file have it in
/// full, and the other slots print theirs.
#[test]
fn a_nodes_first_slot_can_print_without_its_number() {
    let mut h = H::new(0x72_d1);
    let cpu = placed(&mut h, "plccpu", [40.0, 40.0]);
    let di = placed(&mut h, "plcdi", [140.0, 40.0]);
    let printed = |h: &mut H| [cpu, di].map(|c| ecad_electrical::devices::tags::tag_printed_of(&h.doc(), c).unwrap());
    assert_eq!(printed(&mut h), ["-N01S00", "-N01S01"]);
    h.run("setdefault", json!({"key": "plc.slot.first.show", "value": "no"})).unwrap();
    assert_eq!(printed(&mut h), ["-N01", "-N01S01"]);
    assert_eq!(super::contracts::tag(&mut h, cpu), "-N01S00");
    assert_eq!(slot(&h.doc(), cpu).slot_number, Some(0));
    assert!(h.run("plcnodes", json!({})).unwrap().to_string().contains("-N01S00"));
}

/// Each PLC starter gives its slot's type and what its channels carry, with no attribute set.
#[test]
fn each_plc_starter_gives_its_type() {
    let mut h = H::new(0x72_c2);
    placed(&mut h, "plccpu", [20.0, 20.0]);
    let dc = DigitalSignal::Dc24v;
    let ma = AnalogSignal::Current4To20;
    let cases: [(&str, fn(&PlcType) -> bool, Option<(Signal, u32)>); 9] = [
        ("plcdi", |t| *t == PlcType::DigitalIn, Some((Signal::DigitalIn(dc.clone()), 16))),
        ("plcdq", |t| *t == PlcType::DigitalOut, Some((Signal::DigitalOut(dc), 16))),
        ("plcai", |t| *t == PlcType::AnalogIn, Some((Signal::AnalogIn(ma.clone()), 4))),
        ("plcao", |t| *t == PlcType::AnalogOut, Some((Signal::AnalogOut(ma), 4))),
        ("plcrtd", |t| *t == PlcType::AnalogIn, Some((Signal::AnalogIn(AnalogSignal::Pt100), 4))),
        ("plciol", |t| *t == PlcType::IoLink, Some((Signal::IoLink, 4))),
        ("plcps", |t| *t == PlcType::System(SystemKind::PowerSupply), None),
        ("plcpm", |t| *t == PlcType::System(SystemKind::PowerFeed), None),
        ("plccm", |t| matches!(t, PlcType::Communication(_)), None),
    ];
    for (n, (symbol, ok, channels)) in cases.iter().enumerate() {
        let c = placed(&mut h, symbol, [60.0 + 40.0 * n as f64, 80.0]);
        let doc = h.doc();
        let m = slot(&doc, c);
        assert!(ok(&m.plc_type), "{symbol}: {:?}", m.plc_type);
        assert_eq!(m.signal_of(0).map(|s| (s.clone(), m.channel_count())), *channels, "{symbol}");
        assert!(m.attributes.is_none(), "{symbol}: no attribute");
        assert!(m.node.is_some(), "{symbol}: placed in the only node");
    }
}

/// A new slot's channel count is the project's for its type when it is made, and its own after.
#[test]
fn a_new_slot_takes_the_project_channel_count() {
    let mut h = H::new(0x72_c3);
    h.run("setdefault", json!({"key": "plc.di.channels", "value": "8"})).unwrap();
    let c = placed(&mut h, "plcdi", [40.0, 40.0]);
    assert_eq!(slot(&h.doc(), c).channel_count(), 8);
    h.run("setdefault", json!({"key": "plc.di.channels", "value": "32"})).unwrap();
    assert_eq!(slot(&h.doc(), c).channel_count(), 8, "a made slot keeps its own count");
}

/// `setprop` on a slot's and a node's keys changes the typed fields; a value that does not
/// read is refused and changes nothing.
#[test]
fn setprop_writes_the_fields() {
    let mut h = H::new(0x72_c4);
    let cpu = placed_node(&mut h, "plccpu", [40.0, 40.0]);
    let di = placed(&mut h, "plcdi", [140.0, 40.0]);
    let set = |h: &mut H, c: DeviceId, key: &str, value: &str| h.run("setprop", json!({"device": c.hex(), "key": key, "value": value}));
    set(&mut h, di, "plc.ch.3.text", "Pump running").unwrap();
    set(&mut h, di, "plc.ch.3.plc_variable", "Pump_Run").unwrap();
    set(&mut h, di, "plc.safety_rated", "yes").unwrap();
    set(&mut h, di, "plc.ex_i", "yes").unwrap();
    set(&mut h, di, "plc.channels", "8").unwrap();
    set(&mut h, di, "plc.signal", "48 V").unwrap();
    set(&mut h, di, "plc.addr.start.input", "10").unwrap();
    set(&mut h, cpu, "plc.network", "Line 1").unwrap();
    set(&mut h, cpu, "plc.network.address", "192.168.0.10").unwrap();
    let own = h.doc().plc_slots(cpu).next().unwrap();
    set(&mut h, own, "plc.cpu.family", "S7-1500").unwrap();
    set(&mut h, cpu, "plc.address.style", "iec").unwrap();
    let doc = h.doc();
    let m = slot(&doc, di);
    let ch = m.channel(3).unwrap();
    assert_eq!(ch.text.as_ref().map(|t| t.as_str()), Some("Pump running"));
    assert_eq!(ch.plc_variable.as_ref().map(|t| t.as_str()), Some("Pump_Run"));
    assert!(m.attributes.safety_rated && m.attributes.intrinsically_safe && !m.attributes.calibration_certificate);
    assert_eq!(m.channel_count(), 8);
    assert_eq!(m.signal_of(0), Some(&Signal::DigitalIn(DigitalSignal::Dc48v)));
    assert_eq!(m.address.start.input, Some(10));
    assert_eq!(m.node, Some(cpu));
    let s = node(&doc, cpu);
    assert_eq!(s.network.as_ref().map(|t| t.as_str()), Some("Line 1"));
    assert_eq!(s.address, NetAddress::parse("192.168.0.10"));
    assert_eq!(slot(&doc, own).plc_type, PlcType::Cpu(Cpu { family: Text::new("S7-1500").ok() }));
    assert_eq!(s.address_style, Some(AddressStyle::Iec));
    // The bag holds none of them.
    assert!(
        !doc.devices()[&di].properties.keys().any(|k| k.starts_with("plc.ch.") || k == "plc.node" || k == "plc.slot_number"),
        "{:?}",
        doc.devices()[&di].properties
    );

    let head = h.head();
    for (c, key, value) in [
        (cpu, "plc.network.address", "300.1.1.1"),
        (cpu, "plc.protocol", "ethercat"),
        (di, "plc.ch.1.text", "bad\u{202e}text"),
        (di, "plc.signal", "volts"),
        (di, "plc.safety_rated", "maybe"),
        (di, "plc.protocol", "profinet"),
    ] {
        assert!(set(&mut h, c, key, value).is_err(), "{key} = {value} is refused");
    }
    assert_eq!(h.head(), head, "a refused value changes nothing");
    // Clearing a channel's data drops the channel from the stored map.
    set(&mut h, di, "plc.ch.3.text", "").unwrap();
    set(&mut h, di, "plc.ch.3.plc_variable", "").unwrap();
    assert!(slot(&h.doc(), di).channels().is_empty());
}

/// Deleting a node takes its slots out of their slots; the slot command moves a slot.
#[test]
fn deleting_a_node_releases_its_slots() {
    let mut h = H::new(0x72_c5);
    let cpu = placed_node(&mut h, "plccpu", [40.0, 40.0]);
    let di = placed(&mut h, "plcdi", [140.0, 40.0]);
    assert_eq!(slot(&h.doc(), di).node, Some(cpu));
    h.run("plcslot", json!({"slot": di.hex(), "slot_number": "5"})).unwrap();
    assert_eq!(slot(&h.doc(), di).slot_number, Some(5));
    h.run("devicedelete", json!({"device": cpu.hex()})).unwrap();
    let m = slot(&h.doc(), di).clone();
    assert_eq!((m.node, m.slot_number), (None, None));
}

/// A communication slot shows in the node overview with its protocol.
#[test]
fn a_communication_slot_shows_in_the_overview() {
    let mut h = H::new(0x72_c6);
    placed(&mut h, "plccpu", [40.0, 40.0]);
    let cm = placed(&mut h, "plccm", [140.0, 40.0]);
    h.run("setprop", json!({"device": cm.hex(), "key": "plc.protocol", "value": "modbus_tcp"})).unwrap();
    let v = h.run("plcnodes", json!({})).unwrap().to_string();
    assert!(v.contains("Modbus TCP"), "{v}");
}

/// A slot type change keeps the slot's channel data and slot and changes its type.
#[test]
fn a_slot_type_change_keeps_channel_data() {
    let mut h = H::new(0x72_c7);
    placed(&mut h, "plccpu", [40.0, 40.0]);
    let di = placed(&mut h, "plcdi", [140.0, 40.0]);
    h.run("setprop", json!({"device": di.hex(), "key": "plc.ch.1.text", "value": "Spare lamp"})).unwrap();
    let slot_number = slot(&h.doc(), di).slot_number;
    h.run("plctype", json!({"slot": di.hex(), "plc_type": "dq"})).unwrap();
    let doc = h.doc();
    let m = slot(&doc, di);
    assert_eq!(m.plc_type, PlcType::DigitalOut);
    assert_eq!(m.slot_number, slot_number);
    assert_eq!(m.channel(1).and_then(|c| c.text.as_ref()).map(|t| t.as_str()), Some("Spare lamp"));
}

/// A slot's address block is its own method and agrees with the kept model the Checks and
/// lists read; a node's slots and I/O count come from the index.
#[test]
fn address_blocks_and_node_reads_are_methods() {
    use ecad_electrical::plc::address::{Addressed, Node};
    let mut h = H::new(0x72_c8);
    let cpu = placed_node(&mut h, "plccpu", [40.0, 40.0]);
    let di = placed(&mut h, "plcdi", [140.0, 40.0]);
    let dq = placed(&mut h, "plcdq", [180.0, 40.0]);
    let ai = placed(&mut h, "plcai", [220.0, 40.0]);
    let doc = h.doc();
    let kept = ecad_electrical::reports::kept::ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
    for c in [di, dq, ai] {
        assert_eq!(slot(&doc, c).address_block(&doc, c), kept.plc.blocks.get(&c).copied(), "{c:?}");
    }
    assert!(slot(&doc, di).address_block(&doc, di).is_some_and(|b| b.input.is_some() && b.output.is_none()));
    let s = node(&doc, cpu);
    let mods: Vec<DeviceId> = s.slots(&doc, cpu).into_iter().map(|(c, _)| c).collect();
    assert_eq!(mods[1..], [di, dq, ai], "by slot");
    assert_eq!(s.io_count(&doc, cpu), (20, 16), "16 DI + 4 AI in, 16 DQ out");
}

/// The nodes of one CPU are one PLC: their addresses follow one another, a PLC variable is given once among them and an
/// overlap between two of them is found. A node that names no CPU, or whose CPU is deleted, is on its own.
#[test]
fn the_nodes_of_one_cpu_share_its_addresses_and_plc_variables() {
    use super::contracts::{checks_of, same_as_built};
    let mut h = H::new(0x72_c9);
    let cpu = placed_node(&mut h, "plccpu", [40.0, 40.0]);
    let near = placed(&mut h, "plcdi", [140.0, 40.0]);
    let im = placed_node(&mut h, "plcim", [40.0, 200.0]);
    let far = h.run("place", json!({"symbol": "plcdi", "at": [140.0, 200.0], "node": im.hex()})).unwrap();
    let far = id::<DeviceId>(&far, "device");
    let start = |h: &mut H, c: DeviceId| {
        let d = h.doc();
        ecad_electrical::plc::address::snapshot(&d, slot(&d, c).node.unwrap())[&c].input.unwrap()
    };
    let set = |h: &mut H, key: &str, v: serde_json::Value| h.run("setprop", json!({"device": im.hex(), "key": key, "value": v}));
    let (first, n) = start(&mut h, near);
    assert_eq!(start(&mut h, far).0, first + n, "after the CPU's own slot");
    h.run("plcchannel", json!({"slot": near.hex(), "channel": 0, "plc_variable": "Start"})).unwrap();
    let twice = json!({"slot": far.hex(), "channel": 0, "plc_variable": "start"});
    let e = h.run("plcchannel", twice.clone()).unwrap_err();
    assert!(e.contains("-N01S01"), "{e}");
    assert!(checks_of(&mut h, "address-overlap").is_empty());
    set(&mut h, "plc.address.start.input", json!(first.to_string())).unwrap();
    assert_eq!(checks_of(&mut h, "address-overlap").len(), 1, "both nodes now start at the same byte");
    set(&mut h, "plc.address.start.input", json!(null)).unwrap();

    // On its own it counts from the start again, and may have the same variable.
    set(&mut h, "plc.cpu", json!("none")).unwrap();
    assert_eq!(start(&mut h, far).0, first);
    h.run("plcchannel", twice).unwrap();
    same_as_built(&mut h);
    // Named again, the variable the two share is a row in Checks.
    set(&mut h, "plc.cpu", json!("-N01")).unwrap();
    assert_eq!(checks_of(&mut h, "plc-variable-twice").len(), 2);
    let e = set(&mut h, "plc.cpu", json!(im.hex())).unwrap_err();
    assert!(e.contains("no CPU"), "{e}");
    same_as_built(&mut h);

    h.run("devicedelete", json!({"device": cpu.hex()})).unwrap();
    assert_eq!(node(&h.doc(), im).cpu, None);
    assert_eq!(start(&mut h, far).0, first);
    same_as_built(&mut h);
    h.run("u", json!({})).unwrap();
    assert_eq!(node(&h.doc(), im).cpu, Some(cpu));
}

/// A tag table is of one CPU with all its nodes. An address two CPUs both have is never filled on a guess.
#[test]
fn a_tag_table_goes_in_and_out_per_cpu() {
    let mut h = H::new(0x72_ca);
    let mut slots = Vec::new();
    for y in [40.0, 200.0] {
        let cpu = placed_node(&mut h, "plccpu", [40.0, y]);
        let v = h.run("place", json!({"symbol": "plcdi", "at": [140.0, y], "node": cpu.hex()})).unwrap();
        slots.push(id::<DeviceId>(&v, "device"));
    }
    let table = "name,address,comment\r\nPump,%I0.0,Pump runs\r\n";
    let e = h.run("plcimport", json!({"text": table})).unwrap_err();
    assert!(e.contains("-N01") && e.contains("-N02"), "{e}");
    h.run("plcimport", json!({"text": table, "cpu": "-N02"})).unwrap();
    let tag = |h: &mut H, c| slot(&h.doc(), c).channel(0).and_then(|x| x.plc_variable.as_ref()).map(ToString::to_string);
    assert_eq!((tag(&mut h, slots[0]), tag(&mut h, slots[1])), (None, Some("Pump".into())));
    // A node with a coupler goes out with its CPU, whichever of the two is named.
    let im = placed_node(&mut h, "plcim", [40.0, 360.0]);
    h.run("setprop", json!({"device": im.hex(), "key": "plc.cpu", "value": "-N02"})).unwrap();
    let rows = |h: &mut H, cpu: &str| h.run("plcexport", json!({"cpu": cpu})).unwrap()["rows"].as_u64();
    let im = super::contracts::tag(&mut h, im);
    assert_eq!([rows(&mut h, "-N01"), rows(&mut h, "-N02"), rows(&mut h, &im)], [Some(0), Some(1), Some(1)]);
}

/// A node copied together with the CPU it names names the copy of that CPU.
#[test]
fn a_cpu_copied_with_its_nodes_keeps_them_together() {
    let mut h = H::new(0x72_cb);
    let cpu = placed_node(&mut h, "plccpu", [40.0, 40.0]);
    let im = placed_node(&mut h, "plcim", [40.0, 200.0]);
    h.run("ecadduplicate", json!({"devices": [im.hex(), cpu.hex()]})).unwrap();
    let d = h.doc();
    let new: Vec<DeviceId> = ecad_electrical::plc::node::nodes(&d).into_iter().filter(|r| ![cpu, im].contains(r)).collect();
    let (heads, others): (Vec<DeviceId>, Vec<DeviceId>) = new.into_iter().partition(|r| ecad_electrical::plc::node::has_cpu(&d, *r));
    assert_eq!(node(&d, others[0]).cpu, Some(heads[0]));
}

/// The channel `i` of slot `c` as its addresses say it: the input's, and the output's of a port.
fn addressed(h: &mut H, c: DeviceId, i: u32) -> [Option<String>; 2] {
    [false, true].map(|output| h.cfg(|p| p.reports().plc.automatic(c, i, output)))
}

/// A slot's inputs and outputs are pinned each on its own, and keeping a node's addresses moves none of them.
#[test]
fn a_slot_has_an_input_start_and_an_output_start() {
    let mut h = H::new(0x72_cc);
    let cpu = placed_node(&mut h, "plccpu", [40.0, 40.0]);
    let mut slot = |symbol: &str, x: f64| {
        let v = h.run("place", json!({"symbol": symbol, "at": [x, 40.0], "node": cpu.hex()})).unwrap();
        id::<DeviceId>(&v, "device")
    };
    let (_, iol) = (slot("plcdi", 140.0), slot("plciol", 240.0));
    let before = addressed(&mut h, iol, 0);
    assert_ne!(before[0].as_deref().map(|a| &a[1..]), before[1].as_deref().map(|a| &a[1..]), "its inputs come after the DI's");
    let v = h.run("plcaddress", json!({"node": cpu.hex(), "fix": true})).unwrap();
    assert_eq!(v["moved"], 0, "{v}");
    assert_eq!(addressed(&mut h, iol, 0), before);
    h.run("plcaddress", json!({"slot": iol.hex(), "input_start": 100})).unwrap();
    let after = addressed(&mut h, iol, 0);
    assert_eq!((after[0].as_deref(), &after[1]), (Some("IW100"), &before[1]), "the outputs stay");
    h.run("setprop", json!({"device": iol.hex(), "key": "plc.addr.start.output", "value": "200"})).unwrap();
    assert_eq!(addressed(&mut h, iol, 0), [Some("IW100".into()), Some("QW200".into())]);
    super::contracts::same_as_built(&mut h);
}

/// A value's letter and data type are of its width, and a table that went out fills the same project the same: a port's
/// two rows too.
#[test]
fn a_tag_table_of_wide_values_and_ports_comes_back_the_same() {
    let build = || {
        let mut h = H::new(0x72_cd);
        let cpu = placed_node(&mut h, "plccpu", [40.0, 40.0]);
        let slots = [("plcai", "4"), ("plciol", "1"), ("plciol", "2"), ("plciol", "4"), ("plciol", "8")].map(|(symbol, bytes)| {
            let v = h.run("plcadd", json!({"symbol": symbol, "node": cpu.hex()})).unwrap();
            let c = id::<DeviceId>(&v, "device");
            let key = if symbol == "plcai" { "plc.address.analog.bytes" } else { "plc.address.iol.bytes" };
            h.run("setprop", json!({"device": c.hex(), "key": key, "value": bytes})).unwrap();
            c
        });
        (h, slots)
    };
    let export = |h: &mut H| h.run("plcexport", json!({})).unwrap()["text"].as_str().unwrap().to_string();
    let (mut h, slots) = build();
    for (n, c) in slots.iter().enumerate() {
        h.run("plcchannel", json!({"slot": c.hex(), "channel": 1, "plc_variable": format!("Value_{n}"), "text": format!("Value {n}")})).unwrap();
    }
    let table = export(&mut h);
    let said: Vec<(char, char, &str)> = table
        .lines()
        .skip(1)
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            let a: Vec<char> = f[1].chars().collect();
            (a[1], a[2], f[2])
        })
        .collect();
    let port = |w: char, t: &'static str| [('I', w, t), ('Q', w, t)];
    let want = [
        vec![('I', 'D', "DInt")],
        port('B', "Byte").into(),
        port('W', "Word").into(),
        port('D', "DWord").into(),
        port('B', "Array[0..7] of Byte").into(),
    ];
    assert_eq!(said, want.concat(), "{table}");

    let (mut again, _) = build();
    let v = again.run("plcimport", json!({"text": table})).unwrap();
    assert!(!v["message"].as_str().unwrap().contains("no slot"), "{v}");
    assert_eq!(export(&mut again), table);

    // Only the output's row: it fills the port. Another name at the output than at the input: said, and the input's counts.
    let (mut one, slots) = build();
    let port = addressed(&mut one, slots[2], 0).map(Option::unwrap);
    one.run("plcimport", json!({"text": format!("name,address\nOut,%{}\n", port[1])})).unwrap();
    let tag = |h: &mut H| slot(&h.doc(), slots[2]).channel(0).and_then(|x| x.plc_variable.as_ref()).map(ToString::to_string);
    assert_eq!(tag(&mut one).as_deref(), Some("Out"));
    let v = one.run("plcimport", json!({"text": format!("name,address\nOut,%{}\nIn,%{}\n", port[1], port[0])})).unwrap();
    assert_eq!(tag(&mut one).as_deref(), Some("In"));
    assert!(v["message"].as_str().unwrap().contains("another name"), "{v}");
}
