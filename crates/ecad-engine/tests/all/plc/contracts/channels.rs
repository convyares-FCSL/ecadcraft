//! Channels, pins, addressing and texts.
//!
//! PLC channels (`channel-*`).

use crate::common::{H, id, pts};
use crate::plc::contracts::*;
use crate::plc::contracts::{checks_of, place, placed, prop, same_as_built};
use ecad_electrical::checks::Fix;
use ecad_electrical::devices::texts::TextOf;
use ecad_electrical::plc::PlcFix;
use ecad_electrical::reports::accessory_fix_commands;
use ecad_model::{Author, ConnectionPoint, ConnectionPointId, DeviceId, Op, Subject};
use serde_json::{Value, json};

/// Fixture P, reduced: a CPU `-N01` with DI `-N01S01` (slot 1), DI `-N01S02` (2), AI `-N01S03` (3), IOL
/// `-N01S04` (4) and DQ `-N01S05` (5), and eight vertical drops 10 mm apart.
struct P {
    h: H,
    cpu: DeviceId,
    di: DeviceId,
    di2: DeviceId,
    ai: DeviceId,
    iol: DeviceId,
    dq: DeviceId,
}

fn fixture(seed: u64) -> P {
    let mut h = H::new(seed);
    let cpu = placed_node(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    let di2 = placed(&mut h, "plcdi", 140.0, 400.0);
    let ai = placed(&mut h, "plcai", 180.0, 400.0);
    let iol = placed(&mut h, "plciol", 220.0, 400.0);
    let dq = placed(&mut h, "plcdq", 260.0, 400.0);
    // Eight drops from lamps (so each channel is used once it lands).
    for i in 0..8 {
        let x = 100.0 + 20.0 * f64::from(i);
        placed(&mut h, "lamp", x, 260.0);
        h.wire_pp(&[(x, 250.0), (x, 150.0)]).unwrap();
    }
    P { h, cpu, di, di2, ai, iol, dq }
}

fn fence(h: &mut H, slot: DeviceId) -> Value {
    h.run("plcchannels", json!({"slot": slot.hex(), "from": [95.0, 200.0], "to": [255.0, 200.0]})).unwrap()
}

/// (key, label) of slot `c`'s channel points, by key.
fn points(h: &mut H, c: DeviceId) -> Vec<(String, String)> {
    let d = h.doc();
    let mut v: Vec<(String, String)> = d
        .connection_points_of(c)
        .filter(|(_, t)| t.key.as_ref().map(ToString::to_string).as_deref().is_some_and(|k| k.starts_with('.')))
        .map(|(_, t)| (t.key.as_ref().map(ToString::to_string).unwrap_or_default(), t.label.as_ref().map(ToString::to_string).unwrap_or_default()))
        .collect();
    v.sort_by_key(|(k, _)| {
        let i: u32 = k.trim_start_matches('.').split('.').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        (i, k.clone())
    });
    v
}

fn addr(h: &mut H, c: DeviceId, i: u32) -> Option<String> {
    h.cfg(|p| p.reports().plc.address_of(c, i).0)
}

fn out_addr(h: &mut H, c: DeviceId, i: u32) -> Option<String> {
    h.cfg(|p| p.reports().plc.automatic(c, i, true))
}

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

/// The texts of `kind` on page 1 for slot `c`, (value, shown).
fn texts(h: &mut H, c: DeviceId, kind: fn(&ecad_electrical::devices::texts::DerivedText) -> bool) -> Vec<(String, bool)> {
    let d = h.doc();
    let page = d.page_order()[0];
    let reps: Vec<_> = d.representations_of(Subject::Device(c)).map(|(r, _)| r).collect();
    ecad_engine::devices::draw::all_texts_on_page(&d, page)
        .into_iter()
        .filter(|t| reps.contains(&t.text.rep) && kind(&t.text))
        .map(|t| (t.text.value, t.shown))
        .collect()
}

#[test]
fn a_fence_across_eight_wires_makes_channels_0_to_7_and_rest_draws_the_spares() {
    let P { mut h, di, .. } = fixture(4521);
    let before = h.head();
    let v = fence(&mut h, di);
    assert_eq!(h.head(), before + 1, "one transaction");
    assert_eq!(v["message"], "Placed -N01S01 channels 0–7 on 8 wires (pins 1–8).", "{v}");
    let pts = points(&mut h, di);
    assert_eq!(pts.len(), 8);
    assert_eq!(pts[0], (".0.in".to_string(), "1".to_string()));
    assert_eq!(pts[7], (".7.in".to_string(), "8".to_string()));
    // Each point is on its wire.
    let d = h.doc();
    for (t, _) in d.connection_points_of(di).filter(|(_, t)| t.key.as_ref().map(ToString::to_string).as_deref().is_some_and(|k| k.starts_with('.'))) {
        assert!(!d.ends_at(t).is_empty(), "channel point on its wire");
    }
    let v = h.run("plcchannels", json!({"slot": "-N01S01", "rest": true})).unwrap();
    assert_eq!(v["message"], "Drew -N01S01 channels 8–15 (8 spare).", "{v}");
    assert_eq!(points(&mut h, di).len(), 16);
    // Drawn spares print Spare; wired channels print no description.
    let descs = texts(&mut h, di, |t| matches!(t.of, TextOf::ChannelText));
    assert_eq!(descs.iter().filter(|(v, _)| v == "Spare").count(), 8, "{descs:?}");
    let e = h.run("plcchannels", json!({"slot": "-N01S01", "rest": true})).unwrap_err();
    assert!(e.contains("Every channel of -N01S01 is drawn (16)"), "{e}");
    same_as_built(&mut h);
    h.cmdline("u");
    assert_eq!(points(&mut h, di).len(), 8);
    h.cmdline("u");
    assert_eq!(points(&mut h, di).len(), 0);
}

/// A channel cell has one point, not a way through (the schematic cells screenshot: the half
/// below each point ran on through the cell box and its number covered the channel number). A
/// fence keeps only the half of each wire that reaches something; a wire attached at both ends
/// keeps both halves.
#[test]
fn a_cell_ends_a_loose_wire_at_its_point() {
    let mut h = H::new(4532);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    // A lamp's X2 is 5 mm below its origin, its X1 5 mm above.
    // The pack's 20 mm pitch.
    for x in [100.0, 120.0, 140.0] {
        placed(&mut h, "lamp", x, 260.0);
    }
    placed(&mut h, "lamp", 140.0, 140.0);
    // From the lamp down to a loose end; drawn the other way, loose end first; lamp to lamp.
    h.run("wire", json!({"points": pts(&[(100.0, 255.0), (100.0, 150.0)])})).unwrap();
    h.run("wire", json!({"points": pts(&[(120.0, 150.0), (120.0, 255.0)])})).unwrap();
    h.run("wire", json!({"points": pts(&[(140.0, 255.0), (140.0, 145.0)])})).unwrap();
    let wires = h.doc().wires().len();
    let v = h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [155.0, 200.0]})).unwrap();
    assert_eq!(v["message"], "Placed -A01 channels 0–2 on 3 wires (pins 1–3).", "{v}");
    let d = h.doc();
    // A loose line carries no wire until both its ends land; each cell lands one, so the two loose
    // lines get their wire (lamp to cell) and the lamp-to-lamp wire splits in two.
    assert_eq!(d.wires().len(), wires + 3, "two loose lines get their wire, the lamp-to-lamp wire splits in two");
    let page = d.page_order()[0];
    let mut cells: Vec<(String, ConnectionPointId)> =
        d.connection_points_of(di).filter_map(|(t, x)| x.key.as_ref().filter(|k| k.as_def().is_none()).map(|k| (k.to_string(), t))).collect();
    cells.sort();
    let ends: Vec<usize> = cells.iter().map(|(_, t)| d.ends_at(*t).len()).collect();
    assert_eq!(ends, [1, 1, 2], "{cells:?}");
    for (_, t) in cells.iter().take(2) {
        let (c, _) = d.ends_at(*t)[0];
        let r = ecad_electrical::wires::routes::route_of_wire_on(&d, c, page).unwrap();
        let (_, _, route) = ecad_electrical::wires::routes::route_vertices(&d, r).unwrap();
        assert!(route.iter().all(|q| q.y >= 200.0 - 1e-9), "nothing past the point, into the cell: {route:?}");
    }
    same_as_built(&mut h);
    h.cmdline("u");
    assert_eq!(h.doc().wires().len(), wires);
    same_as_built(&mut h);
}

#[test]
fn analogue_pins_follow_the_role_or_channel_layout() {
    let P { mut h, ai, .. } = fixture(4522);
    for x in [300.0, 340.0] {
        place(&mut h, "chai", x, 300.0, json!({"device": ai.hex()})).unwrap();
    }
    // Sorted by key; role layout: U+ 1, 2, U- 5, 6, Uv 9, 10, I+ 13, 14.
    let want = [(".0.I+", "13"), (".0.U+", "1"), (".0.U-", "5"), (".0.Uv", "9"), (".1.I+", "14"), (".1.U+", "2"), (".1.U-", "6"), (".1.Uv", "10")];
    assert_eq!(points(&mut h, ai), want.map(|(k, l)| (k.to_string(), l.to_string())));
    let ai2 = placed(&mut h, "plcai", 400.0, 400.0);
    h.run("setprop", json!({"device": ai2.hex(), "key": "plc.pins", "value": "channel"})).unwrap();
    for x in [300.0, 340.0] {
        place(&mut h, "chai", x, 250.0, json!({"device": ai2.hex()})).unwrap();
    }
    // Channel layout: 1 to 4, then 5 to 8.
    let want = [(".0.I+", "4"), (".0.U+", "1"), (".0.U-", "2"), (".0.Uv", "3"), (".1.I+", "8"), (".1.U+", "5"), (".1.U-", "6"), (".1.Uv", "7")];
    assert_eq!(points(&mut h, ai2), want.map(|(k, l)| (k.to_string(), l.to_string())));
    // A named channel, and one already drawn.
    let v = place(&mut h, "chai", 380.0, 300.0, json!({"device": ai.hex(), "channel": 3})).unwrap();
    assert_eq!(v["channel"], 3);
    let e = place(&mut h, "chai", 420.0, 300.0, json!({"device": ai.hex(), "channel": 0})).unwrap_err();
    assert!(e.contains("Channel 0 of -N01S03 is drawn on") && e.contains("next free one (2)"), "{e}");
    place(&mut h, "chai", 420.0, 300.0, json!({"device": ai.hex()})).unwrap();
    let e = place(&mut h, "chai", 460.0, 300.0, json!({"device": ai.hex()})).unwrap_err();
    assert!(e.contains("-N01S03's 4 channels are all drawn"), "{e}");
    same_as_built(&mut h);
}

#[test]
fn a_wrong_type_is_refused_and_a_compact_di_joins_as_the_next_channel() {
    let P { mut h, di, cpu, .. } = fixture(4523);
    fence(&mut h, di);
    let e = place(&mut h, "chai", 300.0, 300.0, json!({"device": di.hex()})).unwrap_err();
    assert_eq!(e, "-N01S01 is a DI slot; pick a DI channel (chdi, di), or another slot.");
    let e = place(&mut h, "chdi", 300.0, 300.0, json!({"device": cpu.hex()})).unwrap_err();
    assert!(e.starts_with("-N01 is a PLC node; channels go on its slots."), "{e}");
    let v = place(&mut h, "di", 300.0, 300.0, json!({"device": di.hex()})).unwrap();
    assert_eq!(
        (v["channel"].clone(), v["connection_points"][0]["label"].clone(), v["connection_points"][0]["key"].clone()),
        (json!(8), json!("9"), json!(".8.in"))
    );
    // A cell on its own makes a new slot of its type, in no node.
    let v = place(&mut h, "chrtd", 300.0, 100.0, json!({})).unwrap();
    let c: DeviceId = id(&v, "device");
    assert_eq!(ecad_electrical::plc::slot_kind_of(&h.doc(), c), Some(ecad_electrical::plc::node::SlotKind::Ai));
    assert_eq!(ecad_electrical::plc::points::wiring_of(&h.doc(), c, 0), Some(ecad_electrical::plc::points::Wiring::Rtd));
    assert_eq!(v["connection_points"].as_array().map(Vec::len), Some(4));
}

#[test]
fn addresses_in_three_styles() {
    let P { mut h, cpu, di, di2, ai, iol, dq } = fixture(4524);
    assert_eq!(addr(&mut h, di, 0).as_deref(), Some("I0.0"));
    assert_eq!(addr(&mut h, di, 15).as_deref(), Some("I1.7"));
    assert_eq!(addr(&mut h, di2, 0).as_deref(), Some("I2.0"));
    assert_eq!(addr(&mut h, di2, 15).as_deref(), Some("I3.7"));
    let ais: Vec<Option<String>> = (0..4).map(|i| addr(&mut h, ai, i)).collect();
    assert_eq!(ais, ["IW4", "IW6", "IW8", "IW10"].map(|s| Some(s.to_string())));
    assert_eq!(addr(&mut h, iol, 0).as_deref(), Some("IW12"));
    assert_eq!(addr(&mut h, iol, 3).as_deref(), Some("IW18"));
    assert_eq!(out_addr(&mut h, iol, 0).as_deref(), Some("QW0"));
    assert_eq!(out_addr(&mut h, iol, 3).as_deref(), Some("QW6"));
    assert_eq!(addr(&mut h, dq, 0).as_deref(), Some("Q8.0"));
    assert_eq!(addr(&mut h, dq, 15).as_deref(), Some("Q9.7"));
    h.run("plcaddress", json!({"node": cpu.hex(), "style": "iec"})).unwrap();
    assert_eq!(addr(&mut h, di, 0).as_deref(), Some("%IX0.0"));
    assert_eq!(addr(&mut h, ai, 1).as_deref(), Some("%IW6"));
    h.run("plcaddress", json!({"node": "-N01", "style": "slot"})).unwrap();
    assert_eq!(addr(&mut h, di2, 4).as_deref(), Some("I:2/04"));
    assert_eq!(addr(&mut h, dq, 1).as_deref(), Some("O:5/01"));
    h.run("plcaddress", json!({"node": "-N01", "style": "none"})).unwrap();
    assert_eq!(addr(&mut h, di, 0), None);
    let e = h.run("plcaddress", json!({"node": "-N01", "style": "vendor"})).unwrap_err();
    assert!(e.contains(r#"`style` must be one of "byte.bit", "iec", "percent", "slot", "none", or null"#), "{e}");
    same_as_built(&mut h);
}

#[test]
fn a_slot_move_shifts_later_slots_until_the_node_is_fixed() {
    let P { mut h, di, di2, ai, .. } = fixture(4525);
    let v = h.run("plcslot", json!({"slot": di.hex(), "slot_number": 9})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("(addresses of 3 slots change)"), "{v}");
    assert_eq!(addr(&mut h, di2, 0).as_deref(), Some("I0.0"));
    assert_eq!(addr(&mut h, ai, 0).as_deref(), Some("IW2"));
    assert_eq!(addr(&mut h, di, 0).as_deref(), Some("I18.0"), "after the IOL inputs");
    h.cmdline("u");
    let v = h.run("plcaddress", json!({"node": "-N01", "fix": true})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("5 slots pinned at their current addresses"), "{v}");
    assert_eq!(prop(&mut h, ai, "plc.addr.start.input"), Some("4".into()));
    let v = h.run("plcslot", json!({"slot": di.hex(), "slot_number": 9})).unwrap();
    assert!(!v["message"].as_str().unwrap().contains("addresses of"), "{v}");
    assert_eq!(addr(&mut h, di2, 0).as_deref(), Some("I2.0"));
    assert_eq!(addr(&mut h, di, 0).as_deref(), Some("I0.0"), "pinned at its start");
    h.run("plcaddress", json!({"node": "-N01", "clear": true})).unwrap();
    assert_eq!(prop(&mut h, ai, "plc.addr.start.input"), None);
    same_as_built(&mut h);
}

#[test]
fn typed_address_and_description_show_on_the_cell_and_a_duplicate_is_flagged() {
    let P { mut h, di, di2, .. } = fixture(4526);
    fence(&mut h, di);
    let v = h.run("plcchannel", json!({"slot": "-N01S01", "channel": 3, "text": "Door closed", "address": "I9.9"})).unwrap();
    assert!(v["message"].as_str().unwrap().starts_with("-N01S01 channel 3: text (none) → \"Door closed\""), "{v}");
    assert_eq!(prop(&mut h, di, "plc.ch.3.text"), Some("Door closed".into()));
    let addrs = texts(&mut h, di, |t| t.of == TextOf::Address);
    assert!(addrs.contains(&("I9.9".to_string(), true)), "{addrs:?}");
    assert!(addrs.contains(&("I0.0".to_string(), true)));
    let descs = texts(&mut h, di, |t| t.of == TextOf::ChannelText && !t.rotation.is_upright());
    assert!(descs.contains(&("Door closed".to_string(), true)), "{descs:?}");
    // A typed address another channel has: address-twice, fixed by clearing the typed one.
    h.run("plcchannel", json!({"slot": di2.hex(), "channel": 0, "address": "I0.1"})).unwrap();
    let rows = checks_of(&mut h, "address-twice");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0]["which"].as_str().unwrap().starts_with("I0.1 is the address of"), "{rows:?}");
    run_fix(&mut h, Fix::Plc(di2, PlcFix::ClearTyped(0)), 0);
    assert!(checks_of(&mut h, "address-twice").is_empty());
    assert_eq!(prop(&mut h, di2, "plc.ch.0.address"), None);
    // Pins relabel; a taken pin is refused with its holder.
    h.run("plcchannel", json!({"slot": "-N01S01", "channel": 0, "pins": {"in": "X1"}})).unwrap();
    let e = h.run("plcchannel", json!({"slot": "-N01S01", "channel": 1, "pins": {"in": "X1"}})).unwrap_err();
    assert_eq!(e, "-N01S01 already has pin X1 (channel 0, in). Pick another label.");
    let e = h.run("plcchannel", json!({"slot": "-N01S01", "channel": 1, "text": "x".repeat(81)})).unwrap_err();
    assert!(e.contains("1 to 80 characters"), "{e}");
    same_as_built(&mut h);
}

#[test]
fn registry_switches_change_the_texts() {
    let P { mut h, di, .. } = fixture(4527);
    fence(&mut h, di);
    h.run("plcchannel", json!({"slot": "-N01S01", "channel": 0, "text": "Pump 1 running"})).unwrap();
    h.run("setdefault", json!({"key": "plc.text.address.show", "level": "project", "value": "off"})).unwrap();
    assert!(texts(&mut h, di, |t| t.of == TextOf::Address).iter().all(|(_, shown)| !shown));
    h.run("setdefault", json!({"key": "plc.text.channel.rotation", "level": "project", "value": "0"})).unwrap();
    assert!(texts(&mut h, di, |t| t.of == TextOf::ChannelText && t.rotation.is_upright()).contains(&("Pump 1 running".into(), true)));
    h.run("setprop", json!({"device": di.hex(), "key": "plc.channel.first", "value": "1"})).unwrap();
    let nums = texts(&mut h, di, |t| t.of == TextOf::ChannelNo);
    assert!(nums.iter().any(|(v, _)| v == "1") && !nums.iter().any(|(v, _)| v == "0"), "{nums:?}");
    same_as_built(&mut h);
}

#[test]
fn channel_and_address_rows_have_working_fixes() {
    let P { mut h, di, ai, .. } = fixture(4528);
    fence(&mut h, di);
    // channel-over: 8 drawn on a slot of 4.
    raw_setprop(&mut h, di, "plc.channels", Some("4"));
    let mut h = crate::plc::contracts::reload(h, "smaller part", 0x4529);
    let rows = checks_of(&mut h, "channel-over");
    assert_eq!(rows[0]["which"], "-N01S01 has channel 7 drawn; it has 4 channels");
    run_fix(&mut h, Fix::Plc(di, PlcFix::ChannelOver(7)), 0);
    assert_eq!(prop(&mut h, di, "plc.channels"), Some("8".into()));
    assert!(checks_of(&mut h, "channel-over").is_empty());
    // address-overlap: the AI pinned onto the DI's bytes.
    h.run("plcaddress", json!({"slot": ai.hex(), "input_start": 0})).unwrap();
    let rows = checks_of(&mut h, "address-overlap");
    assert_eq!(rows.len(), 1, "{rows:?}");
    run_fix(&mut h, Fix::Plc(ai, PlcFix::Overlap { output: false, free: 0 }), 1);
    assert!(checks_of(&mut h, "address-overlap").is_empty(), "Unpin");
    // address-overflow: a block past byte 65535.
    h.run("plcaddress", json!({"slot": ai.hex(), "input_start": 65535, "size": 4096})).unwrap();
    assert_eq!(checks_of(&mut h, "address-overflow").len(), 1);
    run_fix(&mut h, Fix::Plc(ai, PlcFix::Unpin), 0);
    assert!(checks_of(&mut h, "address-overflow").is_empty());
    // no-address: used channels with style none.
    h.run("plcaddress", json!({"node": "-N01", "style": "none"})).unwrap();
    let rows = checks_of(&mut h, "no-address");
    assert_eq!(rows.len(), 1, "{rows:?}");
    // channel-twice: a hand-made second copy of channel 0's key.
    let d = h.doc();
    let (t1, _) = d.connection_points_of(di).find(|(_, t)| t.key.as_ref().map(ToString::to_string).as_deref() == Some(".1.in")).unwrap();
    let term = d.connection_points().get(&t1).cloned().unwrap();
    let after = ConnectionPoint { key: Some(".0.in".parse().unwrap()), ..term.clone() };
    h.cfg(|p| {
        p.ledger
            .commit(
                Author::User,
                "hand-made",
                vec![Op::RemoveConnectionPoint { id: t1, connection_point: term }, Op::AddConnectionPoint { id: t1, connection_point: after }],
            )
            .map(|_| ())
            .unwrap()
    });
    let mut h = reload(h, 4528);
    let rows = checks_of(&mut h, "channel-twice");
    assert_eq!(rows.len(), 1, "{rows:?}");
    run_fix(&mut h, Fix::Plc(di, PlcFix::ChannelTwice(0)), 0);
    assert!(checks_of(&mut h, "channel-twice").is_empty());
    same_as_built(&mut h);
}

#[test]
fn hostile_keys_counts_and_values_never_panic() {
    let P { mut h, di, .. } = fixture(4529);
    fence(&mut h, di);
    // Commands refuse in words.
    let e = h.run("plcchannels", json!({"slot": "-N01S01", "from": [0.0, 0.0], "to": [1e12, 0.0]})).unwrap_err();
    assert!(!e.is_empty());
    let e = h.run("plcchannel", json!({"slot": "-N01S01", "channel": 99_999})).unwrap_err();
    assert!(e.contains("whole number"), "{e}");
    let e = h.run("setprop", json!({"device": di.hex(), "key": "plc.addr.start.input", "value": "70000"})).unwrap_err();
    assert!(e.contains("0 to 65535"), "{e}");
    let d = h.doc();
    let ts: Vec<(ConnectionPointId, ConnectionPoint)> = d
        .connection_points_of(di)
        .filter(|(_, t)| t.key.as_ref().map(ToString::to_string).as_deref().is_some_and(|k| k.starts_with('.')))
        .map(|(i, t)| (i, t.clone()))
        .take(4)
        .collect();
    let mut ops = Vec::new();
    for ((t, term), k) in ts.into_iter().zip([".999.in", ".-1.in", ".3.nope", ".3"]) {
        ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
        ops.push(Op::AddConnectionPoint { id: t, connection_point: ConnectionPoint { key: k.parse().ok(), ..term } });
    }
    // The longest values the slot's fields hold.
    let mut d2 = d.clone();
    for (k, v) in [("plc.ch.0.text", "x".repeat(80)), ("plc.addr.start.input", "65535".into()), ("plc.addr.size", "4096".into())] {
        let op = crate::common::plc_raw(&d2, di, k, Some(&v));
        op.apply(&mut d2).unwrap();
        ops.push(op);
    }
    h.cfg(|p| p.ledger.commit(Author::User, "hand-made", ops).map(|_| ()).unwrap());
    let d = h.doc();
    let _ = ecad_engine::checks::all(&d, 1e-6);
    let _ = ecad_engine::devices::draw::all_texts_on_page(&d, d.page_order()[0]);
}

#[test]
#[ignore = "slow: draws 260 wires through commands"]
fn a_fence_across_too_many_wires_is_refused() {
    let mut h = H::new(4530);
    for i in 0..260 {
        let x = 10.0 + 1.0 * f64::from(i);
        h.wire_pp(&[(x, 250.0), (x, 150.0)]).unwrap();
    }
    let e = h.run("plcchannels", json!({"plc_type": "DI", "from": [5.0, 200.0], "to": [300.0, 200.0]})).unwrap_err();
    assert!(e.contains("crosses 260 wires; at most 256"), "{e}");
}

/// Save the project as it is (after a hand-made commit) and open it as a user would.
fn reload(mut h: H, seed: u64) -> H {
    let dir = std::env::temp_dir().join(format!("ecad t045 hand made {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("hand made.ecadproj").display().to_string();
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    h.s.execute("saveas", &json!({"path": path})).unwrap();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    drop(h);
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &path, seed).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let d = h.doc();
    h.trail.push(d);
    h
}

// ------------------------------------------------------------------------------- fences and remaining channels

/// A fence across the eight input drops makes `-N01S02` channels 0–7, pins 1–8, keys `.<i>.in`, in
/// one transaction; `u`/redo exact; the echo names slot, channels, wires and pins.
#[test]
fn fence_makes_channels_0_to_7_in_one_transaction() {
    let (mut p, c) = with_slots(0x7045_f101);
    let a03 = c["-N01S02"];
    p.h.activate(p.inputs);
    step(&mut p.h, "plcchannels", json!({"slot": a03.hex(), "from": [90, 200], "to": [260, 200]}));
    let d = p.h.doc();
    let pts = channel_points(&d, a03);
    let got: Vec<(String, String)> = pts.iter().map(|(k, (l, _))| (k.clone(), l.clone())).collect();
    let want: Vec<(String, String)> = (0..8).map(|i| (format!(".{i}.in"), format!("{}", i + 1))).collect();
    let mut got_sorted = got.clone();
    got_sorted.sort_by_key(|(k, _)| k.split('.').nth(1).and_then(|x| x.parse::<u32>().ok()));
    assert_eq!(got_sorted, want, "key .<i>.in, label = pin (role layout)");
    let e = echo(&p.h, 3);
    assert!(e.contains("Placed -N01S02 channels 0\u{2013}7 on 8 wires (pins 1\u{2013}8)."), "{e}");
    // Each channel point sits on its own drop, left to right.
    let mut xs: Vec<(u32, f64)> = Vec::new();
    for i in 0..8 {
        let (_, t) = pts[&format!(".{i}.in")].clone();
        xs.push((i, p.h.connection_point_pos(p.inputs, t).x));
    }
    for (i, x) in &xs {
        assert!((x - IN_XS[*i as usize]).abs() < 1e-6, "channel {i} at x {x}");
    }
    p.h.check();
}

/// Draw remaining channels (`rest`) draws 8–15 to the right as `Spare` cells, no wires, one
/// transaction; `u` undoes it alone.
#[test]
fn rest_draws_the_remaining_channels_as_spare() {
    let (mut p, c) = with_slots(0x7045_f102);
    let a03 = c["-N01S02"];
    fence_inputs(&mut p, a03);
    let wires = p.h.doc().wires().len();
    step(&mut p.h, "plcchannels", json!({"slot": a03.hex(), "rest": true}));
    let d = p.h.doc();
    assert_eq!(drawn_channels(&d, a03), (0..16).collect::<Vec<_>>());
    assert_eq!(d.wires().len(), wires, "rest draws no wires");
    assert_eq!(pin(&d, a03, 15, "in").as_deref(), Some("16"));
    let e = echo(&p.h, 3);
    assert!(e.contains("Drew -N01S02 channels 8\u{2013}15 (8 spare)."), "{e}");
    let spares = text_values(&mut p.h, p.inputs).iter().filter(|t| *t == "Spare").count();
    assert_eq!(spares, 8, "a drawn spare cell shows plc.spare.text");
    // The rest cells continue to the right of the last fenced cell.
    let x15 = p.h.connection_point_pos(p.inputs, channel_points(&d, a03)[".15.in"].1).x;
    assert!(x15 > IN_XS[7], "{x15}");
    // Nothing left: rest is refused or a no-op, never a second set.
    let head = p.h.head();
    let _ = p.h.run("plcchannels", json!({"slot": a03.hex(), "rest": true}));
    assert!(p.h.head() <= head + 1);
    assert_eq!(channel_points(&p.h.doc(), a03).len(), 16);
    // Counts: 8 used (wired to the strip), 8 spare.
    let row = slot_row(&mut p.h, "-N01S02").expect("-N01S02 in plcnodes");
    assert_eq!((num(&row["used"]), num(&row["spare"]), num(&row["reserved"])), (Some(8), Some(8), Some(0)), "{row}");
    p.h.check();
}

/// `rest` with `at`: the cells go where asked, on another page too.
#[test]
fn rest_at_a_point() {
    let (mut p, c) = with_slots(0x7045_f103);
    p.h.activate(p.outputs);
    step(&mut p.h, "plcchannels", json!({"slot": c["-N01S06"].hex(), "rest": true, "at": [300, 100]}));
    assert_eq!(drawn_channels(&p.h.doc(), c["-N01S06"]).len(), 16);
}

/// A fence with Slot New and a type makes a new slot (prefix A), no node.
#[test]
fn fence_new_slot() {
    let mut p = fixture_p(0x7045_f104);
    p.h.activate(p.inputs);
    let v = step(&mut p.h, "plcchannels", json!({"slot": null, "plc_type": "DI", "from": [90, 200], "to": [260, 200]}));
    let slot: DeviceId = id(&v, "slot");
    let d = p.h.doc();
    assert!(doc_tag(&d, slot).starts_with("-A"));
    assert_eq!(drawn_channels(&d, slot), (0..8).collect::<Vec<_>>());
    assert_eq!(doc_prop(&d, slot, "plc.node"), None);
}

// ------------------------------------------------------------------------------- analogue pins and roles

/// `chai` twice with Device `-N01S04`: channels 0 and 1, pins `U+` 1, 2 and `U-` 5, 6 (role layout).
#[test]
fn ai_pins_role_layout() {
    let (mut p, c) = with_slots(0x7045_1e001);
    let a05 = c["-N01S04"];
    p.h.activate(p.analogue);
    step(&mut p.h, "place", json!({"symbol": "chai", "at": [100, 200], "device": a05.hex()}));
    step(&mut p.h, "place", json!({"symbol": "chai", "at": [140, 200], "device": a05.hex()}));
    let d = p.h.doc();
    assert_eq!(
        [pin(&d, a05, 0, "U+"), pin(&d, a05, 0, "U-"), pin(&d, a05, 1, "U+"), pin(&d, a05, 1, "U-")],
        [Some("1".to_string()), Some("5".to_string()), Some("2".to_string()), Some("6".to_string())]
    );
    p.h.check();
}

/// With `plc.pins channel` on `-N01S04` first: `U+` and `U-` 1, 2 / 5, 6. A drawn pin is never recomputed when
/// the layout changes afterwards.
#[test]
fn ai_pins_channel_layout_and_never_rewritten() {
    let (mut p, c) = with_slots(0x7045_1e002);
    let a05 = c["-N01S04"];
    p.h.run("setprop", json!({"device": a05.hex(), "key": "plc.pins", "value": "channel"})).unwrap();
    p.h.activate(p.analogue);
    p.h.run("place", json!({"symbol": "chai", "at": [100, 200], "device": a05.hex()})).unwrap();
    p.h.run("place", json!({"symbol": "chai", "at": [140, 200], "device": a05.hex()})).unwrap();
    let d = p.h.doc();
    assert_eq!(
        [pin(&d, a05, 0, "U+"), pin(&d, a05, 0, "U-"), pin(&d, a05, 1, "U+"), pin(&d, a05, 1, "U-")],
        [Some("1".to_string()), Some("2".to_string()), Some("5".to_string()), Some("6".to_string())]
    );
    let before = channel_points(&d, a05);
    p.h.run("setprop", json!({"device": a05.hex(), "key": "plc.pins", "value": "role"})).unwrap();
    p.h.run("setprop", json!({"device": a05.hex(), "key": "plc.channels", "value": "8"})).unwrap();
    assert_eq!(channel_points(&p.h.doc(), a05), before, "drawn pins stay");
}

/// RTD and IO-Link cells carry their four roles each, role layout pins.
#[test]
fn rtd_and_iolink_roles() {
    let (mut p, c) = with_slots(0x7045_1e003);
    p.h.activate(p.iolink);
    p.h.run("place", json!({"symbol": "chiol", "at": [100, 200], "device": c["-N01S05"].hex()})).unwrap();
    let d = p.h.doc();
    let keys: Vec<String> = channel_points(&d, c["-N01S05"]).keys().cloned().collect();
    assert_eq!(keys.len(), 4, "{keys:?}");
    for k in [".0.C", ".0.RES", ".0.US", ".0.M"] {
        assert!(keys.iter().any(|x| x == k), "{k}: {keys:?}");
    }
    assert_eq!(
        [pin(&d, c["-N01S05"], 0, "C"), pin(&d, c["-N01S05"], 0, "RES"), pin(&d, c["-N01S05"], 0, "US"), pin(&d, c["-N01S05"], 0, "M")],
        [Some("1".to_string()), Some("5".to_string()), Some("9".to_string()), Some("13".to_string())]
    );
    // An RTD slot in no node, placed by its first cell.
    let v = p.h.run("place", json!({"symbol": "chrtd", "at": [200, 200]})).unwrap();
    let rtd: DeviceId = id(&v, "device");
    let keys: Vec<String> = channel_points(&p.h.doc(), rtd).keys().cloned().collect();
    assert_eq!(keys.len(), 4, "{keys:?}");
    for k in [".0.I+", ".0.S+", ".0.S-", ".0.I-"] {
        assert!(keys.iter().any(|x| x == k), "{k}: {keys:?}");
    }
}

// ------------------------------------------------------------------------------- refusals and compact symbols

/// Wrong type, a taken channel, a full slot and a node are each refused with their sentence; a
/// compact `di` on `-N01S02` (0–7 drawn) joins as channel 8 with pin 9.
#[test]
fn refusals_and_compact_di_joins_as_next_channel() {
    let (mut p, c) = with_slots(0x7045_2e001);
    let a03 = c["-N01S02"];
    fence_inputs(&mut p, a03);
    p.h.activate(p.analogue);
    refused(
        &mut p.h,
        "place",
        json!({"symbol": "chai", "at": [100, 100], "device": a03.hex()}),
        &["-N01S02 is a DI slot; pick a DI channel (chdi, di), or another slot."],
    );
    refused(
        &mut p.h,
        "place",
        json!({"symbol": "chdi", "at": [100, 100], "device": p.node.hex()}),
        &["-N01 is a PLC node; channels go on its slots."],
    );
    refused(
        &mut p.h,
        "place",
        json!({"symbol": "chdi", "at": [100, 100], "device": c["-N01S01"].hex()}),
        &["-N01S01 is a communication slot, which has no channels"],
    );
    refused(
        &mut p.h,
        "place",
        json!({"symbol": "chdi", "at": [100, 100], "device": a03.hex(), "channel": 3}),
        &["Channel 3 of -N01S02 is drawn on", "Enter for the next free one (8)."],
    );
    let v = step(&mut p.h, "place", json!({"symbol": "di", "at": [100, 100], "device": a03.hex()}));
    let d = p.h.doc();
    assert_eq!(pin(&d, a03, 8, "in").as_deref(), Some("9"), "compact di joins as channel 8: {v}");
    // A named channel.
    step(&mut p.h, "place", json!({"symbol": "chdi", "at": [140, 100], "device": a03.hex(), "channel": 12}));
    assert!(drawn_channels(&p.h.doc(), a03).contains(&12));
    // Full slot.
    p.h.run("plcchannels", json!({"slot": a03.hex(), "rest": true})).unwrap();
    refused(
        &mut p.h,
        "place",
        json!({"symbol": "di", "at": [160, 100], "device": a03.hex()}),
        &["-N01S02's 16 channels are all drawn. Raise its channel count in Properties, or pick another slot."],
    );
    p.h.check();
}

/// A compact `do` on a DQ slot joins as its next channel, role `out`; a lone `di` makes a new
/// DI slot (`-A` prefix) with channel 0, pin 1, key `.0.in`.
#[test]
fn compact_channel_symbols_join_their_slot_or_make_one() {
    let (mut p, c) = with_slots(0x7045_2e002);
    p.h.activate(p.outputs);
    p.h.run("place", json!({"symbol": "do", "at": [100, 200], "device": c["-N01S06"].hex()})).unwrap();
    assert_eq!(pin(&p.h.doc(), c["-N01S06"], 0, "out").as_deref(), Some("1"));
    let v = p.h.run("place", json!({"symbol": "di", "at": [300, 100]})).unwrap();
    let slot: DeviceId = id(&v, "device");
    let d = p.h.doc();
    assert!(doc_tag(&d, slot).starts_with("-A"));
    assert_eq!(channel_points(&d, slot).keys().cloned().collect::<Vec<_>>(), [".0.in"]);
    assert_eq!(pin(&d, slot, 0, "in").as_deref(), Some("1"));
}

// ------------------------------------------------------------------------------- di and do

/// `di` and `do` key their point by role (`.in`, `.out`) and join a slot as channels (`.0.in`). An
/// `I1.3` key on a slot is unknown, so writing one is refused (ecad-model's
/// `objects::plc::an_old_channel_key_on_a_slot_is_a_read_error` shows a file holding one opens
/// read-only).
#[test]
fn di_and_do_are_channels_and_an_old_key_is_refused() {
    let (mut p, c) = with_slots(0x7045_5e001);
    let a04 = c["-N01S03"];
    p.h.activate(p.analogue);
    p.h.run("place", json!({"symbol": "di", "at": [100, 200], "device": a04.hex()})).unwrap();
    p.h.run("place", json!({"symbol": "di", "at": [120, 200], "device": a04.hex()})).unwrap();
    let pts = channel_points(&p.h.doc(), a04);
    assert!(pts.contains_key(".0.in") && pts.contains_key(".1.in"), "{:?}", pts.keys().collect::<Vec<_>>());
    let d = p.h.doc();
    let t = pts[".1.in"].1;
    let before = d.connection_points()[&t].clone();
    let mut after = before.clone();
    after.key = Some("I1.3".parse().unwrap());
    let head = p.h.head();
    let e = p.h.cfg(|x| {
        x.ledger.commit(
            Author::User,
            "hand-made",
            vec![Op::RemoveConnectionPoint { id: t, connection_point: before }, Op::AddConnectionPoint { id: t, connection_point: after }],
        )
    });
    assert!(e.is_err_and(|e| e.to_string().contains("keyed I1.3")), "the old key is refused");
    assert_eq!(p.h.head(), head);
    let old_do = p.h.run("place", json!({"symbol": "do", "at": [180, 200], "device": c["-N01S06"].hex()})).unwrap();
    assert!(old_do["connection_points"].to_string().contains(".0.out"), "{old_do}");
    p.h.check();
}

// ------------------------------------------------------------------------------- channel text, typed address and pins

/// `plcchannel` text and typed address: one transaction each, both shown on the cell; the
/// description reads upwards (rotation 90) by default; `null` clears; the texts are keyed on the slot (`plc.ch.<i>.text`).
#[test]
fn plcchannel_text_and_typed_address() {
    let (mut p, c) = with_slots(0x7045_5e003);
    let a03 = c["-N01S02"];
    fence_inputs(&mut p, a03);
    step(&mut p.h, "plcchannel", json!({"slot": a03.hex(), "channel": 3, "text": "Door closed", "address": "I9.9"}));
    let d = p.h.doc();
    assert_eq!(doc_prop(&d, a03, "plc.ch.3.text").as_deref(), Some("Door closed"));
    assert_eq!(doc_prop(&d, a03, "plc.ch.3.address").as_deref(), Some("I9.9"));
    let texts = text_values(&mut p.h, p.inputs);
    assert!(texts.iter().any(|t| t == "I9.9"), "the typed address on the cell: {texts:?}");
    assert!(!texts.iter().any(|t| t == "I0.3"), "the typed address replaces the automatic one: {texts:?}");
    assert!(text_row(&mut p.h, p.inputs, "Door closed").is_some(), "the description on the cell");
    let r = drawn_rotation(&mut p.h, p.inputs, "Door closed").expect("drawn");
    assert!((r.abs() - std::f64::consts::FRAC_PI_2).abs() < 1e-6 || (r.abs() - 90.0).abs() < 1e-6, "rotated 90 by default: {r}");
    let e = echo(&p.h, 3);
    assert!(e.contains("-N01S02 channel 3"), "{e}");
    step(&mut p.h, "plcchannel", json!({"slot": a03.hex(), "channel": 3, "address": null}));
    assert_eq!(doc_prop(&p.h.doc(), a03, "plc.ch.3.address"), None);
    assert!(text_values(&mut p.h, p.inputs).iter().any(|t| t == "I0.3"), "automatic again");
    // `setprop` goes through the same rule.
    step(&mut p.h, "setprop", json!({"device": a03.hex(), "key": "plc.ch.4.text", "value": "Pump 1 running"}));
    refused(&mut p.h, "setprop", json!({"device": a03.hex(), "key": "plc.ch.4.text", "value": "x".repeat(81)}), &[]);
    refused(&mut p.h, "plcchannel", json!({"slot": a03.hex(), "channel": 4, "address": "x".repeat(33)}), &[]);
    p.h.check();
}

/// `plcchannel {pins}` relabels a channel point (a Remove and an Add of the same ID and key); a
/// duplicate, a space or 17 characters is refused with its sentence.
#[test]
fn plcchannel_relabels_pins() {
    let (mut p, c) = with_slots(0x7045_5e004);
    let a05 = c["-N01S04"];
    p.h.activate(p.analogue);
    p.h.run("place", json!({"symbol": "chai", "at": [100, 200], "device": a05.hex()})).unwrap();
    let before = channel_points(&p.h.doc(), a05);
    step(&mut p.h, "plcchannel", json!({"slot": a05.hex(), "channel": 0, "pins": {"U+": "17"}}));
    let after = channel_points(&p.h.doc(), a05);
    assert_eq!(after[".0.U+"].0, "17");
    assert_eq!(after[".0.U+"].1, before[".0.U+"].1, "same terminal ID");
    let ops = p.h.p(|p| p.ledger.log().last().map(|t| t.ops.clone())).unwrap_or_default();
    assert!(
        ops.iter().any(|o| matches!(o, ecad_model::Op::RemoveConnectionPoint { .. }))
            && ops.iter().any(|o| matches!(o, ecad_model::Op::AddConnectionPoint { .. })),
        "{ops:?}"
    );
    refused(
        &mut p.h,
        "plcchannel",
        json!({"slot": a05.hex(), "channel": 0, "pins": {"U-": "17"}}),
        &["-N01S04 already has pin 17 (channel 0, U+). Pick another label."],
    );
    refused(&mut p.h, "plcchannel", json!({"slot": a05.hex(), "channel": 0, "pins": {"U-": "1 3"}}), &[]);
    refused(&mut p.h, "plcchannel", json!({"slot": a05.hex(), "channel": 0, "pins": {"U-": "x".repeat(17)}}), &[]);
    refused(&mut p.h, "plcchannel", json!({"slot": a05.hex(), "channel": 0, "pins": {"nope": "20"}}), &[]);
}

// ------------------------------------------------------------------------------- spare and reserved

/// State is derived: a fenced channel on a net with the strip is `used`; an undrawn or bare
/// channel is `spare`; one with a description and no wire is `reserved` and shows its description,
/// not `Spare`.
#[test]
fn spare_and_reserved_are_derived() {
    let (mut p, c) = with_slots(0x7045_9e001);
    let a03 = c["-N01S02"];
    fence_inputs(&mut p, a03);
    p.h.run("plcchannels", json!({"slot": a03.hex(), "rest": true})).unwrap();
    p.h.run("plcchannel", json!({"slot": a03.hex(), "channel": 9, "text": "Spare sensor"})).unwrap();
    let row = slot_row(&mut p.h, "-N01S02").unwrap();
    assert_eq!((num(&row["used"]), num(&row["reserved"]), num(&row["spare"])), (Some(8), Some(1), Some(7)), "{row}");
    let texts = text_values(&mut p.h, p.inputs);
    assert_eq!(texts.iter().filter(|t| *t == "Spare").count(), 7);
    assert!(texts.iter().any(|t| t == "Spare sensor"));
    // An undrawn slot's channels count too.
    let row = slot_row(&mut p.h, "-N01S03").unwrap();
    assert_eq!((num(&row["used"]), num(&row["spare"])), (Some(0), Some(16)), "{row}");
    // No stored state: no `plc.ch.*.state` or similar key appears.
    let d = p.h.doc();
    assert!(d.devices()[&a03].properties.keys().all(|k| !k.contains("state") && !k.contains("spare")), "{:?}", d.devices()[&a03].properties);
    // `plc.spare.text`.
    p.h.run("setdefault", json!({"key": "plc.spare.text", "level": "project", "value": "Reserve"})).unwrap();
    assert_eq!(text_values(&mut p.h, p.inputs).iter().filter(|t| *t == "Reserve").count(), 7);
}

// ------------------------------------------------------------------------------- channel rows

/// `channel-over`: channels drawn beyond `plc.channels`; **Raise to n** (`setprop`) clears it.
#[test]
fn channel_over_and_raise() {
    let (mut p, c) = with_slots(0x7045_7e201);
    let a03 = c["-N01S02"];
    fence_inputs(&mut p, a03);
    raw_setprop(&mut p.h, a03, "plc.channels", Some("6"));
    p.h = crate::plc::contracts::reload(p.h, "smaller part", 0x7045_7e2f1);
    let rows = checks_of(&mut p.h, "channel-over");
    assert!(!rows.is_empty(), "drawing beyond the count is a row, never silent");
    assert!(rows.iter().any(|r| r.to_string().contains("-N01S02 has channel 7 drawn; it has 6 channels")), "{rows:?}");
    rows_have_a_way_out(&mut p.h, "channel-over");
    step(&mut p.h, "setprop", json!({"device": a03.hex(), "key": "plc.channels", "value": "8"}));
    assert!(checks_of(&mut p.h, "channel-over").is_empty());
}

/// `channel-twice` (a merge or a hand-made file draws channel 3 twice): an Error naming both
/// places; go-to on the second cell; moving one to a free channel clears it.
#[test]
fn channel_twice_from_a_hand_made_file() {
    let (mut p, c) = with_slots(0x7045_7e202);
    let a03 = c["-N01S02"];
    fence_inputs(&mut p, a03);
    let t4 = channel_points(&p.h.doc(), a03)[".4.in"].1;
    rekey_raw(&mut p.h, t4, None, Some(".3.in"));
    let mut h = crate::plc::contracts::reload(p.h, "channel twice", 0x7045_7e302);
    let rows = checks_of(&mut h, "channel-twice");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].to_string().contains("-N01S02 channel 3 is drawn twice"), "{}", rows[0]);
    assert_eq!(rows[0]["severity"], "error");
    rows_have_a_way_out(&mut h, "channel-twice");
    read_everything(&mut h);
}

/// `channel-type` is a known kind (constructing a case needs a hand-made file with ops no command
/// writes).
#[test]
fn channel_type_kind_is_known() {
    let (mut p, _) = with_slots(0x7045_7e203);
    assert!(p.h.run("checks", json!({"kinds": ["channel-type"]})).is_ok());
    assert!(checks_of(&mut p.h, "channel-type").is_empty());
}

// ------------------------------------------------------------------------------- texts

/// `plc.text.address.show off` on the project hides every address; a slot with its own `on`
/// keeps them; `plc.text.channel.rotation 0` lays descriptions flat; the caption pattern
/// `{node} Slot{slot_number:02}` gives `-N01 Slot02`; `plc.text.caption.show off` on a slot hides its
/// caption only. A caption is for a slot tagged by its own tag.
#[test]
fn registry_switches_change_only_inheriting_slots() {
    let (mut p, c) = with_slots(0x7045_6e001);
    p.h.run("setdefault", json!({"key": "plc.slot.tag", "level": "project", "value": "own"})).unwrap();
    fence_inputs(&mut p, c["-N01S02"]);
    p.h.run("plcchannels", json!({"slot": c["-N01S03"].hex(), "rest": true, "at": [300, 100]})).unwrap();
    p.h.run("plcchannel", json!({"slot": c["-N01S02"].hex(), "channel": 0, "text": "Door closed"})).unwrap();
    let t = text_values(&mut p.h, p.inputs);
    assert!(t.iter().any(|x| x == "I0.0") && t.iter().any(|x| x == "I2.0"), "{t:?}");
    p.h.run("setdefault", json!({"key": "plc.text.address.show", "level": "object", "device": c["-N01S03"].hex(), "value": "on"})).unwrap();
    step(&mut p.h, "setdefault", json!({"key": "plc.text.address.show", "level": "project", "value": "off"}));
    let t = text_values(&mut p.h, p.inputs);
    assert!(!t.iter().any(|x| x == "I0.0"), "inheriting -N01S02 hides: {t:?}");
    assert!(t.iter().any(|x| x == "I2.0"), "-N01S03's own on stays: {t:?}");
    step(&mut p.h, "setdefault", json!({"key": "plc.text.channel.rotation", "level": "project", "value": "0"}));
    let r = drawn_rotation(&mut p.h, p.inputs, "Door closed").expect("description");
    assert!(r.abs() < 1e-9, "flat at 0: {r}");
    step(&mut p.h, "setdefault", json!({"key": "plc.slot.caption", "level": "project", "value": "{node} Slot{slot_number:02}"}));
    let cap = text_values(&mut p.h, p.cpu_page);
    assert!(cap.iter().any(|x| x == "-N01 Slot02"), "{cap:?}");
    step(&mut p.h, "setdefault", json!({"key": "plc.text.caption.show", "level": "object", "device": c["-N01S02"].hex(), "value": "off"}));
    let cap = text_values(&mut p.h, p.cpu_page);
    assert!(!cap.iter().any(|x| x == "-N01 Slot02") && cap.iter().any(|x| x == "-N01 Slot03"), "{cap:?}");
    p.h.check();
}

/// `plc.channel.first 1` on a slot shifts the shown channel number, never a terminal key.
#[test]
fn channel_first_changes_no_connection_point() {
    let (mut p, c) = with_slots(0x7045_6e002);
    fence_inputs(&mut p, c["-N01S02"]);
    let before = channel_points(&p.h.doc(), c["-N01S02"]);
    p.h.run("setprop", json!({"device": c["-N01S02"].hex(), "key": "plc.channel.first", "value": "1"})).unwrap();
    assert_eq!(channel_points(&p.h.doc(), c["-N01S02"]), before, "keys are 0-based for good");
    // The shown number at the named-channel prompt follows: `channel: 1` is index 0 (taken).
    refused(
        &mut p.h,
        "place",
        json!({"symbol": "chdi", "at": [300, 100], "device": c["-N01S02"].hex(), "channel": 1}),
        &["Channel 1 of -N01S02 is drawn on"],
    );
}

// ------------------------------------------------------------------------------- hostile input

/// Hostile channel keys in a hand-made file, hostile counts and texts, a fence across 300
/// wires (more than 256 crossings): a refusal in words or a Checks row, never a panic.
#[test]
fn hostile_channel_keys_and_texts() {
    let (mut p, c) = with_slots(0x7045_ae201);
    let a03 = c["-N01S02"];
    fence_inputs(&mut p, a03);
    let pts = channel_points(&p.h.doc(), a03);
    for (i, k) in [".999.in", ".-1.in", ".3.nope", ".3", ".", ".99999999999999999999.in", ".1x.in"].iter().enumerate() {
        if let Some((_, t)) = pts.get(&format!(".{i}.in")) {
            rekey_raw(&mut p.h, *t, None, Some(k));
        }
    }
    // The longest text a channel holds, on the highest channel index there is.
    raw_setprop(&mut p.h, a03, "plc.ch.0.text", Some(&"x".repeat(80)));
    raw_setprop(&mut p.h, a03, "plc.ch.65535.text", Some("far"));
    let mut h = crate::plc::contracts::reload(p.h, "hostile b", 0x7045_ae301);
    read_everything(&mut h);
    let a03 = by_tag(&h.doc(), "-N01S02");
    for v in [json!(-1), json!(256), json!(1e300), json!("3"), json!(null)] {
        survives(&mut h, "plcchannel", json!({"slot": a03.hex(), "channel": v, "text": "x"}));
    }
    survives(&mut h, "plcchannel", json!({"slot": a03.hex(), "channel": 0, "text": "x".repeat(10_000)}));
    survives(&mut h, "plcchannel", json!({"slot": a03.hex(), "channel": 0, "pins": "not an object"}));
    survives(&mut h, "plcchannels", json!({"slot": a03.hex(), "from": [f64::MAX, 0], "to": [0, 0]}));
    survives(&mut h, "plcchannels", json!({"slot": "zz", "rest": true}));
    survives(&mut h, "plcchannels", json!({"slot": null, "plc_type": "XX", "from": [0, 0], "to": [10, 0]}));
    h.check();
}

/// A fence across 300 wires is refused like Place Terminals (at most 256 crossings) and writes
/// nothing.
#[test]
fn fence_across_300_wires_is_refused() {
    let mut p = fixture_p(0x7045_ae202);
    let page = p.h.doc().page_order()[0];
    let wires: Vec<(f64, f64)> = (0..300).map(|i| (1000.0 + 2.0 * f64::from(i), 0.0)).collect();
    p.h.activate(page);
    for (x, _) in &wires {
        p.h.s.execute("wire", &json!({"points": [[x, 50.0], [x, -50.0]]})).unwrap();
    }
    let head = p.h.head();
    let r = p.h.s.execute("plcchannels", &json!({"slot": null, "plc_type": "DI", "from": [990, 0], "to": [1700, 0]}));
    assert!(r.is_err(), "more than 256 crossings is refused");
    assert_eq!(p.h.head(), head);
}
