//! Terminal blocks placed on wires, Place Terminals, bridges,
//! cores, the terminal plan and cable schedule, the BOM per terminal type, the Checks rows, and
//! the update maps. Driven through the commands' JSON forms on fixture T.
//!
//! Acceptance checks for terminal strips, from outside. Save, reopen and replay with every property
//! (Windows path with spaces and non-ASCII letters), undo and redo of every strip write, terminal
//! numbering with fixed and provisional strip tags, the generated pages' update maps, a file without
//! strip properties, and hostile input. A probe that finds a bug is marked `#[ignore]` with the bug named, and fails until it
//! is fixed.

use crate::common::place;
use crate::common::reopen;
use crate::common::tmp_dir;
use crate::common::{H, ends_by_terminal, id, pts, sides_of, terminal_of};
use ecad_electrical::terminal_strips::strip_model::Strips;
use ecad_engine::Persistence;
use ecad_model::Document;
use ecad_model::{Author, CableId, ConnectionPointId, DeviceId, Op, PageId, RouteEnd, RouteId, WireId};
use serde_json::{Value, json};
use {ecad_electrical::checks::Fix, ecad_electrical::checks::Kind};
use {ecad_electrical::reports::Group, ecad_electrical::reports::kept::ReportModels};

/// Fixture T's objects.
struct T {
    h: H,
    page: PageId,
    k1: DeviceId,
    wires: [WireId; 4],
    cable: CableId,
    m1: DeviceId,
}

/// Fixture T: `+CP1` over the top half, `+FIELD` over the bottom half; `-K01` and `-K02` with
/// contacts in `+CP1`; four wires down to `-M01:U1`, `V1`, `W1` and `-S01:13` in `+FIELD`; `-W01`
/// (`7G1.5`) slashed across them inside `+FIELD`. Each device stores the location of the box it is
/// drawn in.
fn fixture(seed: u64) -> T {
    let mut h = H::new(seed);
    let page = h.first_page();
    h.run("locationbox", json!({"location": "+CP1", "corners": [[20, 150], [400, 280]]})).unwrap();
    h.run("locationbox", json!({"location": "+FIELD", "corners": [[20, 20], [400, 140]]})).unwrap();
    let k1: DeviceId = id(&place(&mut h, "coil", (100.0, 220.0)), "device");
    let k2: DeviceId = id(&place(&mut h, "coil", (150.0, 220.0)), "device");
    h.run("place", json!({"symbol": "no", "at": [200, 220], "device": k1.hex()})).unwrap();
    h.run("place", json!({"symbol": "no", "at": [250, 220], "device": k2.hex()})).unwrap();
    let m1: DeviceId = id(&place(&mut h, "motor3", (105.0, 50.0)), "device");
    let s1: DeviceId = id(&place(&mut h, "pbno", (250.0, 60.0)), "device");
    // The boxes only propose; the devices store their locations.
    h.run("setlocation", json!({"devices": [k1.hex(), k2.hex()], "value": "+CP1"})).unwrap();
    h.run("setlocation", json!({"devices": [m1.hex(), s1.hex()], "value": "+FIELD"})).unwrap();
    let routes = [
        vec![(100.0, 215.0), (100.0, 60.0)],
        vec![(150.0, 215.0), (150.0, 100.0), (105.0, 100.0), (105.0, 60.0)],
        vec![(200.0, 215.0), (200.0, 95.0), (110.0, 95.0), (110.0, 60.0)],
        vec![(250.0, 215.0), (250.0, 65.0)],
    ];
    let mut wires = Vec::new();
    for r in &routes {
        let v = h.wire_pp(r).unwrap();
        assert_eq!(v["attached"].as_array().unwrap().len(), 2, "{v}");
        wires.push(id::<WireId>(&v, "wire"));
    }
    let v = h.run("cableslash", json!({"from": [90, 120], "to": [260, 120], "tag": "-W01"})).unwrap();
    let cable: CableId = id(&v, "cable");
    h.run("setprop", json!({"cable": cable.hex(), "key": "type", "value": "YSLY-JZ 7G1.5"})).unwrap();
    let wires = [wires[0], wires[1], wires[2], wires[3]];
    T { h, page, k1, wires, cable, m1 }
}

/// The kept models equal a fresh build (the update map left nothing behind).
fn same_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        (kept, ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK))
    });
    assert!(kept.strips.same_as(&built.strips), "strips differ:\nkept {:#?}\nbuilt {:#?}", kept.strips.strips, built.strips.strips);
    assert_eq!(kept.cable_table(), built.cable_table());
    assert_eq!(kept.wire_table(), built.wire_table());
    assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location));
    assert_eq!(kept.bom_table(Group::Part), built.bom_table(Group::Part));
}

fn strip_plan(h: &mut H) -> Value {
    h.run("stripplan", json!({})).unwrap()
}

/// A terminal clicked on a wire splits it: two conductors on one net, one number; `u`
/// restores the single wire and no `-X01`.
#[test]
fn a_connection_point_on_a_wire_splits_it_and_undo_restores_it() {
    let mut t = fixture(0x28_01);
    t.h.cfg(|p| {
        p.reports();
    });
    let before = t.h.doc();
    let head = t.h.head();
    let v = place(&mut t.h, "terminal_block", (100.0, 170.0));
    assert_eq!(t.h.head(), head + 1, "one transaction");
    assert_eq!(v["tag"], "-X01", "{v}");
    assert!(v["message"].as_str().unwrap().starts_with("Placed -X01:1 on wire"), "{v}");
    let (kept, new): (RouteId, RouteId) = (id(&v["split"], "route"), id(&v["split"], "new"));
    let x1: DeviceId = id(&v, "device");
    let term: ConnectionPointId = id(&v["connection_points"][0], "connection_point");
    let doc = t.h.doc();
    assert_eq!(ends_by_terminal(&doc, doc.routes()[&kept].ends)[1], RouteEnd::Point(term));
    assert_eq!(ends_by_terminal(&doc, doc.routes()[&new].ends)[0], RouteEnd::Point(term));
    // One net: the wire's two points and the terminal.
    let [a, b] = before.wires()[&t.wires[0]].ends;
    // The terminal's sides are one net (its own bridge), so the wires either side of it are one net.
    let c = doc.connectivity();
    let points: Vec<ConnectionPointId> = [a, b].into_iter().chain(sides_of(&doc, term)).collect();
    let nets: std::collections::BTreeSet<_> = points.iter().flat_map(|x| doc.ends_at(*x)).map(|(w, _)| c.net_of_conductor(w)).collect();
    assert!(nets.len() == 1 && !nets.contains(&None), "one net: {nets:?}");
    // The cable keeps a member on the net.
    assert!(!doc.cables()[&t.cable].cores.is_empty());
    assert_eq!(t.h.p(|p| p.ledger.log().last().unwrap().label.clone()), "Place terminal block");
    same_as_built(&mut t.h);
    let plan = strip_plan(&mut t.h);
    let row = &plan["strips"][0]["rows"][0];
    assert_eq!(row["label"], "1");
    assert_eq!(row["clamps"][0][0]["target"], "-K01:A2", "{plan}");
    assert_eq!(row["clamps"][1][0]["cable"], "-W01", "{plan}");
    assert_eq!(row["clamps"][1][0]["target"], "-M01:U1", "{plan}");
    assert_eq!(row["clamps"][0][0]["wire_number"], row["clamps"][1][0]["wire_number"], "one wire number");
    t.h.cmdline("u");
    let after = t.h.doc();
    assert_eq!(after.wires(), before.wires());
    assert!(!after.devices().contains_key(&x1));
    same_as_built(&mut t.h);
    // Refusals with a way forward.
    let e = t.h.run("place", json!({"symbol": "terminal_block", "at": [100, 215]})).unwrap_err();
    assert!(e.contains("That is the end of the wire at -K01:A2"), "{e}");
    place(&mut t.h, "terminal_block", (100.0, 170.0));
    let e = t.h.run("place", json!({"symbol": "terminal_block", "at": [100, 170]})).unwrap_err();
    assert!(e.contains("is already there. Click elsewhere on the wire."), "{e}");
}

/// Place Terminals across the four wires, a bridge, the cores and the plan.
#[test]
fn place_terminal_blocks_bridges_cores_and_the_plan() {
    let mut t = fixture(0x28_02);
    t.h.cfg(|p| {
        p.reports();
    });
    let head = t.h.head();
    let v = t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    assert_eq!(t.h.head(), head + 1, "one transaction");
    assert_eq!(v["message"], "Placed -X01:1\u{2026}4 on 4 wires.", "{v}");
    // The strip stores the location of the box it is drawn in.
    let x1: DeviceId = id(&v, "strip");
    t.h.run("setlocation", json!({"device": x1.hex(), "value": "+CP1"})).unwrap();
    let terms: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    let labels: Vec<&str> = v["connection_points"].as_array().unwrap().iter().map(|x| x["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["1", "2", "3", "4"]);
    let doc = t.h.doc();
    // The cable's members are the field halves.
    for (i, x) in v["connection_points"].as_array().unwrap().iter().enumerate() {
        // `new` is the route from the terminal on; the wire it carries.
        let new = ecad_electrical::wires::routes::wire_of_route(&doc, id(x, "new"));
        assert!(new.is_some() && doc.cables()[&t.cable].cores.iter().any(|m| m.wire() == new), "member {i}");
    }
    same_as_built(&mut t.h);
    // A bridge between 3 and 4.
    let head = t.h.head();
    let b = t.h.run("bridge", json!({"from": terms[2].hex(), "to": terms[3].hex()})).unwrap();
    assert_eq!(t.h.head(), head + 1);
    assert_eq!(b["bridge"], true);
    let bridge: WireId = id(&b, "wire");
    let plan = strip_plan(&mut t.h);
    let rows = plan["strips"][0]["rows"].as_array().unwrap();
    assert_eq!(rows[2]["bridge_group"], json!(1), "{plan}");
    assert_eq!(rows[3]["bridge_group"], json!(1));
    assert_eq!(rows[0]["bridge_group"], Value::Null);
    let wl = t.h.run("wirelist", json!({})).unwrap();
    let row = wl["rows"].as_array().unwrap().iter().find(|r| r["wire"] == json!(bridge.hex())).unwrap().clone();
    assert_eq!(row["cable"], "Bridge -X01", "{row}");
    let conn = t.h.doc();
    let c = conn.connectivity();
    let n3 = c.net_of_conductor(bridge);
    // The terminals' wires are new since the split: their nets by point.
    assert_eq!(n3, c.net_of_connection_point(terms[2]), "bridged terminals share a net");
    assert_eq!(n3, c.net_of_connection_point(terms[3]));
    let again = t.h.run("bridge", json!({"from": terms[2].hex(), "to": terms[3].hex()})).unwrap();
    assert_eq!(again["changed"], false);
    assert_eq!(again["message"], "-X01:3 and -X01:4 are already bridged.");
    same_as_built(&mut t.h);
    // The cores.
    let cl = t.h.run("cablelist", json!({})).unwrap();
    let r = &cl["rows"][0];
    assert_eq!(r["cores"], 7, "{cl}");
    assert_eq!(r["used"], 4);
    assert_eq!(r["spare"], json!(["5", "6", "GNYE"]));
    assert_eq!(r["spare_text"], "3 (5, 6, GNYE)");
    // One end is the strip, the other the field devices; which is From is the cable's to say.
    let ends = [r["from_devices"].clone(), r["to_devices"].clone()];
    assert!(ends.contains(&json!(["-X01"])) && ends.contains(&json!(["-M01", "-S01"])), "{r}");
    // A fifth wire added to -W01 takes core 5.
    let w5 = t.h.wire_pp(&[(300.0, 200.0), (300.0, 50.0)]).unwrap();
    let w5: WireId = id(&w5, "wire");
    t.h.run("cableadd", json!({"cable": t.cable.hex(), "wires": [w5.hex()]})).unwrap();
    let doc = t.h.doc();
    assert_eq!(doc.cables()[&t.cable].cores.iter().find(|m| m.wire() == Some(w5)).unwrap().label_str(), Some("5"));
    let cores = t.h.run("cablecores", json!({"cable": t.cable.hex()})).unwrap();
    assert_eq!(cores["offer"], "7G1.5", "the type notation's size is part of the offer");
    assert_eq!(cores["source"], "type");
    assert_eq!(cores["cores"].as_array().unwrap().len(), 7);
    assert_eq!(cores["cores"][6]["state"], "spare");
    // Three more: an eighth member gives too-many-cores; nothing is refused.
    let mut more = Vec::new();
    for x in [310.0, 320.0, 330.0] {
        let w = t.h.wire_pp(&[(x, 200.0), (x, 50.0)]).unwrap();
        more.push(id::<WireId>(&w, "wire").hex());
    }
    t.h.run("cableadd", json!({"cable": t.cable.hex(), "wires": more})).unwrap();
    let checks = t.h.run("checks", json!({"kinds": ["too-many-cores"]})).unwrap();
    let rows = checks["checks"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{checks}");
    assert_eq!(rows[0]["which"], "-W01: 8 cores used, cable offers 7 (YSLY-JZ 7G1.5)");
    same_as_built(&mut t.h);
    // The plan: clamp 1 to -K0x, clamp 2 the -W01 cores to -M01/-S01.
    let plan = strip_plan(&mut t.h);
    let rows = plan["strips"][0]["rows"].as_array().unwrap().clone();
    let clamp1: Vec<&str> = rows.iter().map(|r| r["clamps"][0][0]["target"].as_str().unwrap_or("")).collect();
    assert_eq!(clamp1, ["-K01:A2", "-K02:A2", "-K01:14", "-K02:14"], "{plan}");
    let clamp2: Vec<&str> = rows.iter().map(|r| r["clamps"][1][0]["target"].as_str().unwrap_or("")).collect();
    assert_eq!(clamp2, ["-M01:U1", "-M01:V1", "-M01:W1", "-S01:13"]);
    assert!(rows.iter().all(|r| r["clamps"][1][0]["cable"] == "-W01"));
    assert_eq!(plan["strips"][0]["location"], "+CP1");
}

/// A terminal block drawn with a point on each side lists each wire under the clamp it lands on, never by the far
/// device's location: moving the device into the `+CP1` box or setting
/// it to `+CP1` changes no row.
#[test]
fn a_field_device_set_to_the_strip_location_changes_no_row() {
    let mut t = fixture(0x28_03);
    t.h.cfg(|p| {
        p.reports();
    });
    let v = t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    t.h.run("setlocation", json!({"device": x1.hex(), "value": "+CP1"})).unwrap();
    let lamp = place(&mut t.h, "lamp", (340.0, 60.0));
    let h1: DeviceId = id(&lamp, "device");
    t.h.run("setlocation", json!({"device": h1.hex(), "value": "+FIELD"})).unwrap();
    // A wire from a point in +CP1 at (330, 200) to the lamp's X1 (340, 65).
    let top = t.h.points_at(&[(330.0, 200.0)])[0];
    let top_device = t.h.doc().connection_points()[&top].device().unwrap();
    t.h.run("setlocation", json!({"device": top_device.hex(), "value": "+CP1"})).unwrap();
    let k = t.h.wire_pp(&[(330.0, 200.0), (330.0, 65.0), (340.0, 65.0)]).unwrap();
    let _w: WireId = id(&k, "wire");
    // Land -X01:5 on it inside +CP1.
    let x = t.h.run("place", json!({"symbol": "terminal_block", "at": [330, 170], "tag": "-X01"})).unwrap();
    assert_eq!(x["joined"], true, "{x}");
    same_as_built(&mut t.h);
    let plan = strip_plan(&mut t.h);
    let row5 = plan["strips"][0]["rows"][4].clone();
    assert_eq!(row5["label"], "5");
    assert_eq!(row5["clamps"][1][0]["target"], "-P01:X1", "{row5}");
    let others: Vec<Value> = plan["strips"][0]["rows"].as_array().unwrap()[..4].to_vec();
    // Move -P01 into the +CP1 box: it keeps +FIELD, so its row stays as it was.
    let item = t.h.symbol_item(h1);
    let hd = t.h.handle_of(t.page, item);
    t.h.run("move", json!({"handles": [hd.hex()], "delta": [0, 180]})).unwrap();
    same_as_built(&mut t.h);
    let plan = strip_plan(&mut t.h);
    assert_eq!(plan["strips"][0]["rows"][4]["clamps"][1][0]["target"], "-P01:X1", "a box proposes, it moves nothing: {plan}");
    // Set -P01 to +CP1: clamps come from the drawing, so its row stays as it was.
    t.h.run("setlocation", json!({"device": h1.hex(), "value": "+CP1"})).unwrap();
    let work = t.h.p(|p| p.kept_reports().unwrap().strips.last_work);
    assert_eq!(work, 1, "one strip recomputed");
    same_as_built(&mut t.h);
    let plan = strip_plan(&mut t.h);
    let row5 = plan["strips"][0]["rows"][4].clone();
    assert_eq!(row5["clamps"][1][0]["target"], "-P01:X1", "a location moves no row: {row5}");
    assert_eq!(plan["strips"][0]["rows"].as_array().unwrap()[..4].to_vec(), others, "no other row changed");
}

/// The offer, a PE terminal, spares and the BOM per terminal type.
#[test]
fn the_offer_gives_spares_and_the_bom_counts_per_terminal_block_type() {
    let mut t = fixture(0x28_04);
    t.h.cfg(|p| {
        p.reports();
    });
    let v = t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    let e = t.h.run("strip", json!({"strip": x1.hex(), "offer": "12X"})).unwrap_err();
    // The refusal names the type codes too.
    assert!(e.contains("\"12X\" is not a terminal count. Write 12, 12+2PE or 12+4x3"), "{e}");
    t.h.run("strip", json!({"strip": x1.hex(), "offer": "12 + 2pe"})).unwrap();
    assert_eq!(crate::common::strip_value(&t.h.doc(), x1, "offer").as_deref(), Some("12+2PE"));
    // Both types bought (a type with no part has no row); the PE type has a maker and no part number.
    t.h.run("strippart", json!({"strip": x1.hex(), "item": "feed-through", "part_number": "UT 2.5"})).unwrap();
    t.h.run("strippart", json!({"strip": x1.hex(), "item": "PE", "maker": "Acme"})).unwrap();
    t.h.run("place", json!({"symbol": "terminal_block_pe", "at": [360, 250], "device": x1.hex()})).unwrap();
    same_as_built(&mut t.h);
    let bom = t.h.run("bom", json!({})).unwrap();
    let x_rows: Vec<&Value> = bom["rows"].as_array().unwrap().iter().filter(|r| r["tags"] == "-X01").collect();
    assert_eq!(x_rows.len(), 2, "{bom}");
    // 12+2PE is 12 feed-through and 2 PE, 14 positions.
    assert_eq!(x_rows[0]["qty"], 12);
    assert_eq!(x_rows[1]["qty"], 2);
    assert_eq!(x_rows[1]["description"], "PE terminal");
    assert!(x_rows[1]["flags"].as_array().unwrap().contains(&json!("part_number")), "{bom}");
    let plan = strip_plan(&mut t.h);
    let s = &plan["strips"][0];
    assert_eq!(s["offered"], "12+2PE");
    assert_eq!((s["drawn"].as_u64(), s["spare"].as_u64()), (Some(5), Some(9)));
    let spare: Vec<(&str, &str)> = s["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["state"] == "spare")
        .map(|r| (r["label"].as_str().unwrap(), r["type"].as_str().unwrap()))
        .collect();
    assert_eq!(spare.len(), 9);
    assert_eq!(spare.iter().filter(|(_, t)| *t == "pe").count(), 1, "{spare:?}");
    // More drawn than offered: a Checks row with Offer n.
    t.h.run("strip", json!({"strip": x1.hex(), "offer": "2+1PE"})).unwrap();
    let rows = ecad_engine::checks::all(&t.h.doc(), 1e-6);
    let over: Vec<_> = rows.iter().filter(|c| c.kind == Kind::TooManyTerminalBlocks).collect();
    assert_eq!(over.len(), 1);
    assert_eq!(over[0].which(), "-X01: 5 terminals drawn, strip offers 3");
    assert_eq!(over[0].fix, Some(Fix::OfferDrawn(x1)));
    same_as_built(&mut t.h);
    // A stored offer naming a terminal type no library has (a file made elsewhere) is a Checks row, not a refusal.
    let doc = t.h.doc();
    let before = doc.devices()[&x1].clone();
    let mut after = before.clone();
    if let ecad_model::DeviceType::TerminalStrip(s) = &mut after.device_type {
        let unknown = ecad_model::objects::devices::TerminalTypeRef(ecad_model::naming::prefix::SymbolId {
            library: ecad_model::naming::id::LibraryId(0x5eed),
            definition: ecad_model::naming::id::DefinitionId(0x5eed),
        });
        s.offer.push(ecad_model::objects::devices::TypeCount { terminal_type: unknown, count: 2 });
    }
    crate::styles::contracts::inject(&mut t.h, vec![Op::ModifyDevice { id: x1, before, after }]);
    let rows = ecad_engine::checks::all(&t.h.doc(), 1e-6);
    let unknown: Vec<_> = rows.iter().filter(|c| c.kind == Kind::TerminalTypeUnknown).collect();
    assert_eq!(unknown.len(), 1, "{rows:?}");
    assert!(unknown[0].which().starts_with("-X01:"), "{}", unknown[0].which());
    same_as_built(&mut t.h);
    // A blank offer clears it, as no offer does.
    for blank in [json!("  "), json!(null)] {
        t.h.run("strip", json!({"strip": x1.hex(), "offer": "2+1PE"})).unwrap();
        t.h.run("strip", json!({"strip": x1.hex(), "offer": blank})).unwrap();
        assert_eq!(crate::common::strip_value(&t.h.doc(), x1, "offer"), None, "{blank}");
    }
}

/// The core-twice row and the required-blank row of a cable with no core count, and their fixes' targets.
#[test]
fn core_rows_of_the_checks_list() {
    let mut t = fixture(0x28_05);
    let rows = ecad_engine::checks::all(&t.h.doc(), 1e-6);
    let no_cores = |c: &&ecad_electrical::checks::Check| c.kind == Kind::RequiredBlank && c.which().ends_with("no Cores");
    assert!(!rows.iter().any(|c| no_cores(&c)), "-W01 has a type");
    t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "type", "value": null})).unwrap();
    let rows = ecad_engine::checks::all(&t.h.doc(), 1e-6);
    let n: Vec<_> = rows.iter().filter(no_cores).collect();
    assert_eq!(n.len(), 1);
    assert_eq!(n[0].which(), "1 cable has no Cores");
    assert_eq!(n[0].fix, Some(Fix::ShowCables));
    t.h.run("cablecore", json!({"cable": t.cable.hex(), "cores": ["1", "1", null, null]})).unwrap();
    let rows = ecad_engine::checks::all(&t.h.doc(), 1e-6);
    let twice: Vec<_> = rows.iter().filter(|c| c.kind == Kind::CoreTwice).collect();
    assert_eq!(twice.len(), 1);
    assert_eq!(twice[0].which(), "-W01: core 1 is used by two wires");
    assert_eq!(twice[0].fix, Some(Fix::NextFreeCore(t.wires[1])));
    assert_eq!(ecad_electrical::cables::cores::next_free_label(&t.h.doc(), t.cable).as_deref(), Some("2"));
    // The offer labels the two unlabelled cores 2 and 3 and stores 4 and 5 on no line; the core used
    // twice is over, so the first stored free core is 4.
    t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "5X"})).unwrap();
    assert_eq!(ecad_electrical::cables::cores::next_free_label(&t.h.doc(), t.cable).as_deref(), Some("4"));
    t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "4X"})).unwrap();
    assert_eq!(
        ecad_electrical::cables::cores::next_free_label(&t.h.doc(), t.cable).as_deref(),
        Some("4"),
        "core 5 went with the offer; 4 is still free"
    );
    let e = t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "7Q"})).unwrap_err();
    assert!(e.contains("Write 7, 7G, 5X, 4x2x0.25 (pairs), or BN,BK,GY,BU,GNYE."), "{e}");
}

/// The generated pages: a terminal plan (all strips, or one) and the cable schedule.
#[test]
fn terminal_block_plan_and_cable_schedule_pages() {
    let mut t = fixture(0x28_06);
    let v = t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    let p = t.h.run("newpage", json!({"generated": "terminal_blocks", "strip": x1.hex()})).unwrap();
    let plan_page: PageId = id(&p, "page");
    let doc = t.h.doc();
    assert_eq!(ecad_electrical::pages::generated::kind_of(&doc, plan_page), Some(ecad_model::GenKind::TerminalBlocks));
    assert_eq!(ecad_electrical::pages::generated::strip_of(&doc, plan_page), Some(x1));
    let o = ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
    assert_eq!(ecad_electrical::pages::generated::sheets_of(&doc, plan_page, Some(&o)), 1);
    let parts = ecad_engine::pages::generated::parts_of(&doc, plan_page, Some(&o));
    assert!(parts.len() > 20, "the plan draws its table");
    let c = t.h.run("newpage", json!({"generated": "cables"})).unwrap();
    let cables_page: PageId = id(&c, "page");
    assert_eq!(ecad_electrical::pages::generated::sheets_of(&t.h.doc(), cables_page, Some(&o)), 1);
    let e = t.h.run("newpage", json!({"generated": "cables", "strip": x1.hex()})).unwrap_err();
    assert!(e.contains("terminal plan page"), "{e}");
    // Nothing is drawn on it.
    let e = t.h.run("wire", json!({"points": pts(&[(10.0, 10.0), (20.0, 10.0)])})).unwrap_err();
    assert!(e.contains("is generated (Cable schedule)"), "{e}");
    t.h.check();
}

/// The update map: an ordinary edit away from strips recomputes none; a terminal edit one.
#[test]
fn no_ordinary_edit_rebuilds_the_strips() {
    let mut t = fixture(0x28_07);
    t.h.cfg(|p| {
        p.reports();
    });
    t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    t.h.run("terminalblocks", json!({"from": [90, 190], "to": [260, 190]})).unwrap();
    assert_eq!(t.h.p(|p| p.kept_reports().unwrap().strips.len()), 2);
    // A coil far from any strip.
    place(&mut t.h, "coil", (350.0, 250.0));
    assert_eq!(t.h.p(|p| p.kept_reports().unwrap().strips.last_work), 0);
    // A property of -M01 (a far end of -X01's rows).
    t.h.run("setprop", json!({"device": t.m1.hex(), "key": "tag", "value": "-M07"})).unwrap();
    assert_eq!(t.h.p(|p| p.kept_reports().unwrap().strips.last_work), 1);
    let plan = strip_plan(&mut t.h);
    assert!(plan.to_string().contains("-M07:U1"));
    same_as_built(&mut t.h);
    // The model built whole equals the kept one after a page renumber (Place column).
    t.h.run("pageprops", json!({"number": "100"})).unwrap();
    same_as_built(&mut t.h);
    let plan = strip_plan(&mut t.h);
    assert!(plan["strips"][0]["rows"][0]["place"].as_str().unwrap().starts_with("100"), "{plan}");
    let _ = t.k1;
}

/// Relabelling wired terminals by `RemoveConnectionPoint` + `AddConnectionPoint` of the same ID in one
/// transaction is accepted, with or without detaching their wires first; the wires stay attached, and undo restores the labels.
/// So no `RelabelConnectionPoint` op is needed.
#[test]
fn relabelling_wired_connection_points_by_remove_and_add_needs_no_new_op() {
    let mut t = fixture(0x28_08);
    let v = t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let terms: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    let (t3, t4) = (terms[2], terms[3]);
    let doc = t.h.doc();
    let relabel = |t: ConnectionPointId, to: &str| {
        let before = doc.connection_points()[&t].clone();
        let mut after = before.clone();
        after.label = Some(to.parse().unwrap());
        [Op::RemoveConnectionPoint { id: t, connection_point: before }, Op::AddConnectionPoint { id: t, connection_point: after }]
    };
    // Bare: remove and add while still attached (3 ↔ 4, unique on the end state).
    let mut ops: Vec<Op> = relabel(t3, "4").into();
    ops.extend(relabel(t4, "3"));
    let ends_before: Vec<_> = doc.ends_at(t3).into_iter().chain(doc.ends_at(t4)).collect();
    t.h.cfg(|p| p.ledger.commit(Author::User, "swap labels", ops.clone())).unwrap();
    let d = t.h.doc();
    assert_eq!(d.connection_points()[&t3].label.as_deref(), Some("4"));
    assert_eq!(d.connection_points()[&t4].label.as_deref(), Some("3"));
    let ends_after: Vec<_> = d.ends_at(t3).into_iter().chain(d.ends_at(t4)).collect();
    assert_eq!(ends_before, ends_after, "the wires stay attached");
    let inverse: Vec<Op> = ops.iter().rev().map(Op::inverse).collect();
    t.h.cfg(|p| p.ledger.commit(Author::User, "undo swap", inverse)).unwrap();
    assert_eq!(t.h.doc().connection_points(), doc.connection_points());
    // Once more, alone: the routes landing on it stay on it.
    let ops: Vec<Op> = relabel(t3, "9").into();
    t.h.cfg(|p| p.ledger.commit(Author::User, "relabel", ops)).unwrap();
    let d = t.h.doc();
    assert_eq!(d.connection_points()[&t3].label.as_deref(), Some("9"));
    assert_eq!(d.ends_at(t3), doc.ends_at(t3));
    let built = Strips::build(&d, &ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK), &ecad_electrical::reports::PageCx::of(&d));
    assert!(built.get(id(&v, "strip")).is_some());
}

/// Hostile input: refusals with a way forward, no panic.
#[test]
fn hostile_strip_and_core_input_is_refused_with_a_way_forward() {
    let mut t = fixture(0x28_09);
    let v = t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    let terms: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    let long = "9".repeat(10_000);
    assert!(t.h.run("strip", json!({"strip": x1.hex(), "offer": long})).is_err());
    assert!(t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "1000"})).unwrap_err().contains("at most 100"));
    let e = t.h.run("bridge", json!({"from": terms[0].hex(), "to": terms[0].hex()})).unwrap_err();
    assert_eq!(e, "Pick two different terminal blocks: a bridge is a wire from one terminal block to another.");
    let e = t.h.run("terminalblocks", json!({"from": [0, 280], "to": [10, 280]})).unwrap_err();
    assert!(e.contains("The line crosses no wire. Draw it across the wires to land."), "{e}");
    let e = t.h.run("terminalblocks", json!({"from": [90, 180], "to": [260, 180], "strip": t.m1.hex()})).unwrap_err();
    assert!(e.contains("not a terminal strip"), "{e}");
    // Two terminals with one label (a hostile file): an Error row with Renumber.
    let doc = t.h.doc();
    let before = doc.connection_points()[&terms[1]].clone();
    let mut after = before.clone();
    after.label = Some("1".parse().unwrap());
    t.h.cfg(|p| {
        p.ledger.commit(
            Author::User,
            "dup",
            vec![
                Op::RemoveConnectionPoint { id: terms[1], connection_point: before },
                Op::AddConnectionPoint { id: terms[1], connection_point: after },
            ],
        )
    })
    .unwrap();
    let rows = ecad_engine::checks::all(&t.h.doc(), 1e-6);
    let twice: Vec<_> = rows.iter().filter(|c| c.kind == Kind::TerminalBlockTwice).collect();
    assert_eq!(twice.len(), 1, "{rows:?}");
    assert_eq!(twice[0].which(), "-X01:1 is drawn twice");
    assert_eq!(twice[0].fix, Some(Fix::RenumberStrip(x1)));
}

/// A fence across more than 200 wires is refused before anything is written.
#[test]
fn a_fence_across_too_many_wires_is_refused() {
    let mut h = H::new(0x28_0a);
    for i in 0..201 {
        let x = 10.0 + f64::from(i) * 1.5;
        h.run("wire", json!({"points": pts(&[(x, 0.0), (x, 50.0)])})).unwrap();
    }
    let head = h.head();
    let e = h.run("terminalblocks", json!({"from": [0, 25], "to": [400, 25]})).unwrap_err();
    assert!(e.contains("That line crosses 201 wires; at most 200 at once. Draw a shorter line."), "{e}");
    assert_eq!(h.head(), head);
}

/// Renumber `{kind: "terminal_blocks"}` labels each strip's terminals 1…n in drawing order; a preview
/// lists the rows; one transaction, one `u`; the wires stay attached.
#[test]
fn renumbering_terminal_blocks_follows_drawing_order() {
    let mut t = fixture(0x28_0b);
    t.h.cfg(|p| {
        p.reports();
    });
    let v = t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    let terms: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    // Move terminal 4's symbol left of terminal 1 (its wires follow).
    let doc = t.h.doc();
    let rep4 = doc
        .representations_of(ecad_model::Subject::Device(x1))
        .find(|(_, r)| r.connection_points.contains_key(&terms[3]))
        .map(|(_, r)| r.items[0])
        .unwrap();
    let hd = t.h.handle_of(t.page, rep4);
    t.h.run("move", json!({"handles": [hd.hex()], "delta": [-170, 0]})).unwrap();
    let sides = |d: &Document| -> Vec<_> { terms.iter().map(|x| sides_of(d, *x).into_iter().map(|s| d.ends_at(s)).collect::<Vec<_>>()).collect() };
    let ends = sides(&t.h.doc());
    // The preview lists every terminal, -X01:4 → -X01:1 first in drawing order.
    let pv = t.h.run("renumber", json!({"kind": "terminal_blocks", "preview": true})).unwrap();
    let rows = pv["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 4, "{pv}");
    assert!(rows.iter().any(|r| r["old"] == "-X01:4" && r["new"] == "-X01:1" && r["kind"] == "terminal_blocks"), "{pv}");
    let head = t.h.head();
    let r = t.h.run("renumber", json!({"kind": "terminal_blocks"})).unwrap();
    assert_eq!(t.h.head(), head + 1, "one transaction");
    assert_eq!(r["terminal_blocks"], 4, "{r}");
    let d = t.h.doc();
    let label = |x: ConnectionPointId| d.connection_points()[&x].label.clone().unwrap();
    assert_eq!([label(terms[3]), label(terms[0]), label(terms[1]), label(terms[2])], ["1", "2", "3", "4"]);
    assert_eq!(ends, sides(&d), "the wires stay attached");
    let ops = t.h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(ops.iter().all(|o| !matches!(o, Op::ModifyRoute { .. } | Op::DeleteWire { .. })), "Remove + Add of the same ID, no detaching");
    same_as_built(&mut t.h);
    let plan = strip_plan(&mut t.h);
    // The first row is -X01:4's: its cable core to -S01:13 lands on clamp 2.
    let out = plan["strips"][0]["rows"][0]["clamps"][1].as_array().cloned().unwrap_or_default();
    assert!(out.iter().any(|c| c["target"] == "-S01:13" && c["cable"] == "-W01"), "{plan}");
    t.h.cmdline("u");
    assert_eq!(t.h.doc().connection_points()[&terms[3]].label.as_deref(), Some("4"));
    same_as_built(&mut t.h);
    // The Checks fix's form: one strip by `strips`.
    let r = t.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "selection", "strips": [terms[0].hex()], "start": 11})).unwrap();
    assert_eq!(r["terminal_blocks"], 4, "{r}");
    let e = t.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "selection", "strips": [t.m1.hex()]})).unwrap_err();
    assert!(e.contains("not a terminal strip"), "{e}");
}

/// With a cable schedule page and an all-strips terminal plan page in the project (shown or not), an
/// edit that touches neither makes no sorted list and rebuilds no frame; the kept sheet counts equal a build.
#[test]
fn generated_page_counts_need_no_walk_on_an_unrelated_edit() {
    let mut t = fixture(0x28_0c);
    t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let far: DeviceId = id(&place(&mut t.h, "coil", (370.0, 260.0)), "device");
    let cables_page: PageId = id(&t.h.run("newpage", json!({"generated": "cables"})).unwrap(), "page");
    let plan_page: PageId = id(&t.h.run("newpage", json!({"generated": "terminal_blocks"})).unwrap(), "page");
    t.h.cfg(|p| {
        p.reports();
    });
    for shown in [plan_page, cables_page, t.page] {
        t.h.activate(shown);
        let sorts = t.h.p(|p| p.kept_reports().unwrap().sorts.load(std::sync::atomic::Ordering::Relaxed));
        let builds = t.h.p(|p| p.counts.frame_builds);
        t.h.run("partset", json!({"device": far.hex(), "made_by": {"company": "Maker", "part_number": format!("K-{}", shown.hex())}})).unwrap();
        t.h.activate(shown);
        assert_eq!(t.h.p(|p| p.kept_reports().unwrap().sorts.load(std::sync::atomic::Ordering::Relaxed)), sorts, "no sort");
        assert_eq!(t.h.p(|p| p.counts.frame_builds), builds, "no frame rebuilt");
    }
    let (kept, doc) = t.h.cfg(|p| (p.reports().clone(), p.ledger.document().clone()));
    let built = ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
    for page in [plan_page, cables_page] {
        let s = |o: &ReportModels| ecad_electrical::pages::generated::sheets_of(&doc, page, Some(o));
        assert_eq!(s(&kept), s(&built));
    }
    assert_eq!(kept.generated_pages(), built.generated_pages());
    same_as_built(&mut t.h);
}

/// `stripplan` pages by rows inside one strip and leaves absent keys out; a spare core has no `from`;
/// `connection_points` on a device that is not a strip is free text.
#[test]
fn json_forms_leave_absent_keys_out_and_page_inside_a_strip() {
    let mut t = fixture(0x28_0d);
    let v = t.h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    t.h.run("strip", json!({"strip": x1.hex(), "offer": "10"})).unwrap();
    let a = t.h.run("stripplan", json!({"limit": 4})).unwrap();
    assert_eq!(a["total"], 10, "{a}");
    assert_eq!(a["next"], 4);
    assert_eq!(a["strips"][0]["rows"].as_array().unwrap().len(), 4);
    let b = t.h.run("stripplan", json!({"limit": 4, "after": 4})).unwrap();
    assert_eq!(b["strips"][0]["first_row"], 4, "{b}");
    assert_eq!(b["strips"][0]["rows"][0]["label"], "5");
    assert!(b["strips"][0]["rows"][0].get("connection_point").is_none(), "a spare row has no terminal key");
    assert!(b["strips"][0]["rows"][0].get("place").is_none());
    let c = t.h.run("stripplan", json!({"strip": x1.hex(), "limit": 5000, "after": 8})).unwrap();
    assert_eq!(c["strips"][0]["rows"].as_array().unwrap().len(), 2);
    assert!(c.get("next").is_none(), "{c}");
    let row0 = &a["strips"][0]["rows"][0];
    assert!(row0.get("bridge_group").is_none(), "{row0}");
    assert!(row0["clamps"][0][0].get("cable").is_none(), "a wire in no cable has no cable key");
    let cores = t.h.run("cablecores", json!({"cable": t.cable.hex()})).unwrap();
    let spare = cores["cores"].as_array().unwrap().iter().find(|c| c["state"] == "spare").unwrap().clone();
    assert!(spare.get("from").is_none() && spare.get("wire").is_none(), "{spare}");
    t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "type", "value": null})).unwrap();
    let cl = t.h.run("cablelist", json!({})).unwrap();
    assert!(cl["rows"][0].get("spare").is_none(), "unknown offer: no spare key: {cl}");
    let cores = t.h.run("cablecores", json!({"cable": t.cable.hex()})).unwrap();
    assert!(cores.get("offer").is_none() && cores.get("spare").is_none(), "{cores}");
    // A coil offers no terminals; the old free-text key is refused in words, on any device.
    let e = t.h.run("strip", json!({"strip": t.k1.hex(), "offer": "4"})).unwrap_err();
    assert!(e.contains("is not a terminal strip"), "{e}");
    let e = t.h.run("setprop", json!({"device": t.k1.hex(), "key": "terminal_blocks", "value": "see sheet 4"})).unwrap_err();
    assert!(e.contains("`strip {strip, offer}`"), "{e}");
    let e = t.h.run("strip", json!({"strip": x1.hex(), "offer": "see sheet 4"})).unwrap_err();
    assert!(e.contains("is not a terminal count"), "{e}");
}

struct TStrips {
    h: H,
    page: PageId,
    k2: DeviceId,
    wires: [WireId; 4],
    cable: CableId,
}

/// Fixture TStrips (the same geometry as fixture T, built here independently).
fn fixture_strips(seed: u64) -> TStrips {
    let mut h = H::new(seed);
    let page = h.first_page();
    h.run("locationbox", json!({"location": "+CP1", "corners": [[20, 150], [400, 280]]})).unwrap();
    h.run("locationbox", json!({"location": "+FIELD", "corners": [[20, 20], [400, 140]]})).unwrap();
    let k1: DeviceId = id(&place(&mut h, "coil", (100.0, 220.0)), "device");
    let k2: DeviceId = id(&place(&mut h, "coil", (150.0, 220.0)), "device");
    h.run("place", json!({"symbol": "no", "at": [200, 220], "device": k1.hex()})).unwrap();
    h.run("place", json!({"symbol": "no", "at": [250, 220], "device": k2.hex()})).unwrap();
    place(&mut h, "motor3", (105.0, 50.0));
    place(&mut h, "pbno", (250.0, 60.0));
    let routes = [
        vec![(100.0, 215.0), (100.0, 60.0)],
        vec![(150.0, 215.0), (150.0, 100.0), (105.0, 100.0), (105.0, 60.0)],
        vec![(200.0, 215.0), (200.0, 95.0), (110.0, 95.0), (110.0, 60.0)],
        vec![(250.0, 215.0), (250.0, 65.0)],
    ];
    let mut wires = Vec::new();
    for r in &routes {
        let v = h.wire_pp(r).unwrap();
        wires.push(id::<WireId>(&v, "wire"));
    }
    let v = h.run("cableslash", json!({"from": [90, 120], "to": [260, 120], "tag": "-W01"})).unwrap();
    let cable: CableId = id(&v, "cable");
    h.run("setprop", json!({"cable": cable.hex(), "key": "type", "value": "YSLY-JZ 7G1.5"})).unwrap();
    TStrips { h, page, k2, wires: [wires[0], wires[1], wires[2], wires[3]], cable }
}

fn same_as_built_strips(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        (kept, ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK))
    });
    assert!(kept.strips.same_as(&built.strips), "strips differ from a rebuild");
    assert_eq!(kept.cable_table(), built.cable_table());
    assert_eq!(kept.wire_table(), built.wire_table());
    assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location));
}

fn fence(h: &mut H, y: f64) -> (DeviceId, Vec<ConnectionPointId>) {
    let v = h.run("terminalblocks", json!({"from": [90, y], "to": [260, y]})).unwrap();
    let terms = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    (id(&v, "strip"), terms)
}

/// Every strip read, as one JSON value (the same before and after a reopen).
fn reads(h: &mut H, cable: CableId) -> Value {
    let mut checks = h.run("checks", json!({})).unwrap();
    // Checks rows carry no per-session IDs we compare on; keep them whole.
    if let Some(o) = checks.as_object_mut() {
        o.remove("revision");
    }
    json!({
        "stripplan": h.run("stripplan", json!({})).unwrap(),
        "cablelist": h.run("cablelist", json!({})).unwrap(),
        "cablecores": h.run("cablecores", json!({"cable": cable.hex()})).unwrap(),
        "bom": h.run("bom", json!({})).unwrap(),
        "wirelist": h.run("wirelist", json!({})).unwrap(),
        "checks": checks,
    })
}

fn model_parts(d: &Document) -> impl PartialEq + std::fmt::Debug + '_ {
    (d.devices(), d.connection_points(), d.wires(), d.cables(), d.pages(), d.page_order(), d.representations(), d.items())
}

/// Every strip property (`connection_points`, `cores`, `part_number.terminal_block_pe`, `maker.terminal_block_pe`, page
/// `generated: terminals|cables` and `strip`), a bridge, a PE terminal and renumbered labels survive
/// save, close and reopen at a Windows-style path; every read is the same; replay equals live.
#[test]
fn save_reopen_and_replay_keep_every_new_property() {
    let dir = tmp_dir("k");
    let mut t = fixture_strips(0x7028_0001);
    let (x1, terms) = fence(&mut t.h, 170.0);
    t.h.run("bridge", json!({"from": terms[2].hex(), "to": terms[3].hex()})).unwrap();
    t.h.run("strip", json!({"strip": x1.hex(), "offer": "12+2PE"})).unwrap();
    t.h.run("place", json!({"symbol": "terminal_block_pe", "at": [360, 250], "device": x1.hex()})).unwrap();
    t.h.run("partset", json!({"device": x1.hex(), "made_by": {"company": "Acme", "part_number": "FT-2.5"}})).unwrap();
    t.h.run("strippart", json!({"strip": x1.hex(), "item": "PE", "part_number": "PE-2.5", "maker": "Acme PE"})).unwrap();
    t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "BN,BK,GY,BU,GNYE"})).unwrap();
    t.h.run("renumber", json!({"kind": "terminal_blocks", "start": 3})).unwrap();
    let plan_page: PageId = id(&t.h.run("newpage", json!({"generated": "terminal_blocks", "strip": x1.hex()})).unwrap(), "page");
    let cables_page: PageId = id(&t.h.run("newpage", json!({"generated": "cables"})).unwrap(), "page");
    t.h.check();
    let before_reads = reads(&mut t.h, t.cable);
    let before_doc = t.h.doc();
    let before_head = t.h.head();
    // Sanity on what is being kept.
    let plan = &before_reads["stripplan"]["strips"][0];
    assert_eq!(plan["offered"], "12+2PE", "{plan}");
    assert!(plan["rows"].as_array().unwrap().iter().any(|r| r["bridge_group"].is_number()), "{plan}");
    let pe_row = before_reads["bom"]["rows"].as_array().unwrap().iter().find(|r| r["tags"] == "-X01" && r["qty"] == 2).cloned();
    assert!(pe_row.as_ref().is_some_and(|r| r.to_string().contains("PE-2.5")), "PE BOM row carries part_number.terminal_block_pe: {pe_row:?}");
    assert_eq!(before_reads["cablecores"]["source"], "cores");

    t.h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("Plan -X01 (Rev A).ecad").display().to_string();
    t.h.run("saveas", json!({"path": path})).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    t.h.close_all();
    drop(t.h);

    let mut h2 = reopen(&path, 0x7028_0002);
    assert_eq!(h2.head(), before_head, "open adds no transaction");
    let after_doc = h2.doc();
    assert_eq!(model_parts(&after_doc), model_parts(&before_doc));
    assert_eq!(ecad_electrical::pages::generated::strip_of(&after_doc, plan_page), Some(x1));
    assert_eq!(ecad_electrical::pages::generated::kind_of(&after_doc, cables_page), Some(ecad_model::GenKind::Cables));
    let after_reads = reads(&mut h2, t.cable);
    assert_eq!(after_reads, before_reads, "reads after reopen");
    same_as_built_strips(&mut h2);
    h2.check();
    h2.close_all();
    drop(h2);
    // A second open shows the same log (the redb store rewrites its own pages on open, so the
    // bytes are not compared; the records are).
    let _ = bytes;
    let mut h3 = reopen(&path, 0x7028_0003);
    assert_eq!(h3.head(), before_head);
    assert_eq!(model_parts(&h3.doc()), model_parts(&before_doc));
    h3.close_all();
    drop(h3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every strip write is one transaction; `u` gives back the document before it exactly and `redo`
/// the one after it, and the kept strips and schedule equal a rebuild after each step.
#[test]
fn undo_and_redo_of_every_strip_write_are_exact() {
    let mut t = fixture_strips(0x7028_0003);
    t.h.cfg(|p| {
        p.reports();
    });
    let x1: DeviceId = id(&place(&mut t.h, "terminal_block", (100.0, 170.0)), "device");
    let steps: Vec<(&str, Value)> = vec![
        ("terminalblocks", json!({"strip": x1.hex(), "from": [140, 170], "to": [260, 170]})),
        ("terminalblocks", json!({"strip": x1.hex(), "pe": true, "from": [90, 190], "to": [160, 190]})),
        ("strip", json!({"strip": x1.hex(), "offer": "8+2PE"})),
        ("strippart", json!({"strip": x1.hex(), "item": "terminal_block_pe", "part_number": "PE-1"})),
        ("strippart", json!({"strip": x1.hex(), "item": "terminal_block_pe", "maker": "Acme"})),
        ("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "5X"})),
        ("renumber", json!({"kind": "terminal_blocks", "start": 7})),
        ("newpage", json!({"generated": "terminal_blocks"})),
        ("newpage", json!({"generated": "cables"})),
        ("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": null})),
        ("strip", json!({"strip": x1.hex(), "offer": null})),
    ];
    for (cmd, params) in steps {
        let before = t.h.doc();
        let head = t.h.head();
        let v = t.h.run(cmd, params.clone()).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
        assert_eq!(t.h.head(), head + 1, "{cmd} {params}: one transaction ({v})");
        let after = t.h.doc();
        same_as_built_strips(&mut t.h);
        t.h.cmdline("u");
        assert_eq!(model_parts(&t.h.doc()), model_parts(&before), "{cmd} {params}: undo");
        same_as_built_strips(&mut t.h);
        t.h.run("redo", Value::Null).unwrap();
        assert_eq!(model_parts(&t.h.doc()), model_parts(&after), "{cmd} {params}: redo");
        same_as_built_strips(&mut t.h);
    }
    // The bridge, the last write before a terminal is removed by undo.
    let plan = t.h.run("stripplan", json!({})).unwrap();
    let ids: Vec<ConnectionPointId> = plan["strips"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["state"] == "drawn" && r["type"] != "pe")
        .map(|r| id(r, "connection_point"))
        .collect();
    t.h.activate(t.page);
    let before = t.h.doc();
    t.h.run("bridge", json!({"from": ids[0].hex(), "to": ids[1].hex()})).unwrap();
    t.h.cmdline("u");
    assert_eq!(model_parts(&t.h.doc()), model_parts(&before), "bridge undo");
    same_as_built_strips(&mut t.h);
    t.h.check();
}

fn labels(h: &mut H, terms: &[ConnectionPointId]) -> Vec<String> {
    let d = h.doc();
    terms.iter().map(|x| d.connection_points()[x].label.as_ref().map(ToString::to_string).unwrap_or_default()).collect()
}

/// Terminal numbering with strip tags: a fixed strip tag stays and its terminals are still renumbered; a
/// provisional strip's terminals renumber and Finalise leaves the labels alone; a renumber of
/// devices or `all` never relabels terminals; one strip by selection leaves the other alone; a
/// renumber that changes nothing records nothing.
#[test]
fn terminal_block_renumber_with_fixed_and_provisional_strip_tags() {
    let mut t = fixture_strips(0x7028_0004);
    let (x1, a) = fence(&mut t.h, 170.0);
    let (x2, b) = fence(&mut t.h, 190.0);
    assert_eq!(labels(&mut t.h, &a), ["1", "2", "3", "4"]);
    // Already in order: nothing recorded.
    let head = t.h.head();
    t.h.run("renumber", json!({"kind": "terminal_blocks"})).unwrap();
    assert_eq!(t.h.head(), head, "a renumber that changes nothing records nothing");
    // Fixed strip tag.
    crate::common::set_tag_state(&mut t.h, &x1.hex(), "fixed").unwrap();
    t.h.run("renumber", json!({"kind": "terminal_blocks", "start": 21})).unwrap();
    assert_eq!(labels(&mut t.h, &a), ["21", "22", "23", "24"]);
    assert_eq!(labels(&mut t.h, &b), ["21", "22", "23", "24"]);
    let d = t.h.doc();
    assert_eq!(d.devices()[&x1].tag(), Some("-X01"));
    assert!(d.devices()[&x1].is_fixed());
    // One strip by selection; the other keeps its labels.
    t.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "selection", "strips": [x2.hex()]})).unwrap();
    assert_eq!(labels(&mut t.h, &a), ["21", "22", "23", "24"]);
    assert_eq!(labels(&mut t.h, &b), ["1", "2", "3", "4"]);
    // Devices and `all` leave terminal labels alone.
    for kind in ["devices", "all"] {
        t.h.run("renumber", json!({"kind": kind})).unwrap();
        assert_eq!(labels(&mut t.h, &a), ["21", "22", "23", "24"], "{kind}");
    }
    same_as_built_strips(&mut t.h);
    t.h.check();
}

/// With provisional tags on, a new strip from Place Terminals
/// gets a provisional tag like any new device (Place on a wire does); its terminals renumber;
/// Finalise gives the strip a final tag and leaves the labels alone; undo and redo of both.
#[test]
fn provisional_strip_tags_from_place_terminal_blocks_and_finalise() {
    let mut t = fixture_strips(0x7028_000c);
    fence(&mut t.h, 170.0);
    t.h.run("numbering", json!({"provisional": true})).unwrap();
    // Control: Place on a wire makes a provisional strip.
    let v = place(&mut t.h, "terminal_block", (100.0, 190.0));
    let p_tag = v["tag"].as_str().unwrap_or_default().to_string();
    assert!(p_tag.contains('?'), "Place terminal on a wire in provisional mode: {v}");
    for x in [320.0, 330.0, 340.0] {
        t.h.wire_pp(&[(x, 270.0), (x, 160.0)]).unwrap();
    }
    let v = t.h.run("terminalblocks", json!({"from": [310, 200], "to": [350, 200]})).unwrap();
    let x3: DeviceId = id(&v, "strip");
    let c: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    let tag3 = t.h.doc().devices()[&x3].tag_shown().unwrap_or_default();
    assert!(t.h.doc().devices()[&x3].is_provisional(), "a strip placed in provisional mode: {tag3}");
    t.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "selection", "strips": [c[0].hex()], "start": 5})).unwrap();
    assert_eq!(labels(&mut t.h, &c), ["5", "6", "7"]);
    t.h.run("finalise", json!({})).unwrap();
    assert_eq!(labels(&mut t.h, &c), ["5", "6", "7"], "Finalise does not touch terminal labels");
    let tag3 = t.h.doc().devices()[&x3].tag_shown().unwrap_or_default();
    assert!(!t.h.doc().devices()[&x3].is_provisional(), "{tag3}");
    // Undo the finalise and the renumber, redo both.
    t.h.cmdline("u");
    t.h.cmdline("u");
    assert_eq!(labels(&mut t.h, &c), ["1", "2", "3"]);
    t.h.run("redo", Value::Null).unwrap();
    t.h.run("redo", Value::Null).unwrap();
    assert_eq!(labels(&mut t.h, &c), ["5", "6", "7"]);
    same_as_built_strips(&mut t.h);
    t.h.check();
}

/// Swapping two terminals in drawing order (3 ↔ 4 by moving), renumber exchanges their
/// labels; wires and cable cores stay with their conductors; the plan's rows follow.
#[test]
fn a_swap_by_renumber_keeps_wires_and_cores() {
    let mut t = fixture_strips(0x7028_0005);
    let (x1, terms) = fence(&mut t.h, 170.0);
    let doc = t.h.doc();
    let item_of = |d: &Document, term: ConnectionPointId| {
        d.representations_of(ecad_model::Subject::Device(x1)).find(|(_, r)| r.connection_points.contains_key(&term)).map(|(_, r)| r.items[0]).unwrap()
    };
    let (i3, i4) = (item_of(&doc, terms[2]), item_of(&doc, terms[3]));
    let (h3, h4) = (t.h.handle_of(t.page, i3), t.h.handle_of(t.page, i4));
    // Exchange their places: 3 right by 50, 4 left by 50 (wires follow).
    t.h.run("move", json!({"handles": [h3.hex()], "delta": [60, 0]})).unwrap();
    t.h.run("move", json!({"handles": [h4.hex()], "delta": [-60, 0]})).unwrap();
    let members_before = t.h.doc().cables()[&t.cable].cores.clone();
    let sides = |d: &Document| -> Vec<_> { terms.iter().map(|x| sides_of(d, *x).into_iter().map(|s| d.ends_at(s)).collect::<Vec<_>>()).collect() };
    let ends = sides(&t.h.doc());
    t.h.run("renumber", json!({"kind": "terminal_blocks"})).unwrap();
    assert_eq!(labels(&mut t.h, &terms), ["1", "2", "4", "3"]);
    let d = t.h.doc();
    assert_eq!(sides(&d), ends, "wires stay attached");
    assert_eq!(d.cables()[&t.cable].cores, members_before, "cores unchanged");
    let plan = t.h.run("stripplan", json!({})).unwrap();
    let rows = plan["strips"][0]["rows"].as_array().unwrap();
    let row3: ConnectionPointId = id(&rows[2], "connection_point");
    assert_eq!(terminal_of(&d, row3), terms[3], "row 3 is the moved connection_point: {plan}");
    same_as_built_strips(&mut t.h);
    t.h.check();
}

/// The update maps: with a terminal plan page on screen, an edit that touches no strip (a coil's part
/// number far away) neither recomputes a strip nor rebuilds the page; an
/// edit to the strip (its offer) does both, once. A cable change touches only the strips its
/// members land on.
#[test]
fn generated_pages_and_strips_follow_only_related_edits() {
    let mut t = fixture_strips(0x7028_0006);
    let (x1, _) = fence(&mut t.h, 170.0);
    // A second strip on wires no cable crosses.
    for x in [320.0, 330.0] {
        t.h.wire_pp(&[(x, 270.0), (x, 160.0)]).unwrap();
    }
    let v = t.h.run("terminalblocks", json!({"from": [310, 200], "to": [340, 200]})).unwrap();
    let x2: DeviceId = id(&v, "strip");
    let far: DeviceId = id(&place(&mut t.h, "coil", (370.0, 260.0)), "device");
    t.h.cfg(|p| {
        p.reports();
    });
    let plan_page: PageId = id(&t.h.run("newpage", json!({"generated": "terminal_blocks"})).unwrap(), "page");
    t.h.activate(plan_page);
    let builds = t.h.p(|p| p.counts.frame_builds);
    t.h.activate(plan_page);
    assert_eq!(t.h.p(|p| p.counts.frame_builds), builds, "control: showing the page again with no edit rebuilds nothing");
    let x2_plan = |h: &mut H| h.run("stripplan", json!({"strip": x2.hex()})).unwrap();
    let x2_before = x2_plan(&mut t.h);

    // Unrelated: a part number of a coil that no strip touches.
    t.h.run("partset", json!({"device": far.hex(), "made_by": {"company": "Maker", "part_number": "K-99"}})).unwrap();
    let strips_work = t.h.p(|p| p.kept_reports().unwrap().strips.last_work);
    assert_eq!(strips_work, 0, "an unrelated edit recomputes no strip");
    t.h.activate(plan_page);
    let unrelated = t.h.p(|p| p.counts.frame_builds) - builds;

    // Related: the strip's offer adds spare rows on the page.
    let builds = t.h.p(|p| p.counts.frame_builds);
    t.h.run("strip", json!({"strip": x1.hex(), "offer": "10"})).unwrap();
    assert_eq!(t.h.p(|p| p.kept_reports().unwrap().strips.last_work), 1, "only -X01");
    t.h.activate(plan_page);
    assert_eq!(t.h.p(|p| p.counts.frame_builds) - builds, 1, "the plan page rebuilds once for its strip");

    // A cable change: only -X01 (on -W01's wires), never -X02.
    t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "4G"})).unwrap();
    assert_eq!(t.h.p(|p| p.kept_reports().unwrap().strips.last_work), 1, "only the strip on the cable's members");
    assert_eq!(x2_plan(&mut t.h), x2_before, "-X02's rows unchanged");
    same_as_built_strips(&mut t.h);
    t.h.check();
    assert_eq!(unrelated, 0, "an unrelated edit rebuilt the terminal plan page {unrelated} time(s)");
}

/// The same for the cable schedule page: an edit away from cables leaves it; a core change on
/// `-W01` rebuilds it once.
#[test]
fn the_cable_schedule_page_follows_only_cable_edits() {
    let mut t = fixture_strips(0x7028_0007);
    let far: DeviceId = id(&place(&mut t.h, "coil", (370.0, 260.0)), "device");
    t.h.cfg(|p| {
        p.reports();
    });
    let page: PageId = id(&t.h.run("newpage", json!({"generated": "cables"})).unwrap(), "page");
    t.h.activate(page);
    let builds = t.h.p(|p| p.counts.frame_builds);
    t.h.activate(page);
    assert_eq!(t.h.p(|p| p.counts.frame_builds), builds, "control: no edit, no rebuild");
    t.h.run("partset", json!({"device": far.hex(), "made_by": {"company": "Maker", "part_number": "K-99"}})).unwrap();
    t.h.activate(page);
    let unrelated = t.h.p(|p| p.counts.frame_builds) - builds;
    let builds = t.h.p(|p| p.counts.frame_builds);
    t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "4G"})).unwrap();
    t.h.activate(page);
    assert_eq!(t.h.p(|p| p.counts.frame_builds) - builds, 1, "a core change rebuilds the schedule page once");
    t.h.check();
    assert_eq!(unrelated, 0, "an unrelated edit rebuilt the cable schedule page {unrelated} time(s)");
}

/// A project written without any strip property (a strip joined by clicking, no offer, no cores, no
/// generated page) opens with no transaction, shows its strip in
/// the plan with no spares, and leaves its log as it was.
#[test]
fn an_old_project_opens_unchanged_and_shows_its_strips() {
    let dir = tmp_dir("old");
    let mut h = H::new(0x7028_0008);
    let x1: DeviceId = id(&place(&mut h, "terminal_block", (300.0, 250.0)), "device");
    h.run("place", json!({"symbol": "terminal_block", "at": [310, 250], "device": x1.hex()})).unwrap();
    let k: DeviceId = id(&place(&mut h, "coil", (300.0, 200.0)), "device");
    let _ = k;
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("old 018.ecad").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    let d = h.doc();
    for key in ["cores", "terminal_blocks", "part_number.terminal_block_pe", "maker.terminal_block_pe", "strip", "generated"] {
        assert!(d.devices().values().all(|c| !c.properties.contains_key(key)), "an 018-style project stores no {key}");
        assert!(d.pages().values().all(|p| !p.display.contains_key(key)), "an 018-style project stores no page {key}");
    }
    let bytes = std::fs::read(&path).unwrap();
    let head = h.head();
    h.close_all();
    drop(h);
    let mut h2 = reopen(&path, 0x7028_0009);
    assert_eq!(h2.head(), head);
    let plan = h2.run("stripplan", json!({})).unwrap();
    let s = &plan["strips"][0];
    assert_eq!(s["tag"], "-X01", "{plan}");
    assert_eq!(s["rows"].as_array().unwrap().len(), 2, "{plan}");
    assert_eq!(s["spare"], 0, "{plan}");
    assert_eq!(h2.head(), head, "reads record nothing");
    h2.check();
    h2.close_all();
    drop(h2);
    let _ = bytes;
    let mut again = reopen(&path, 0x7028_000d);
    assert_eq!(again.head(), head, "the log is unchanged by open, read and close");
    again.close_all();
    drop(again);
    let _ = std::fs::remove_dir_all(&dir);
}

/// More hostile input: refusals with a way forward, never a panic, nothing written.
#[test]
fn hostile_strip_input_is_refused_or_checked_without_panic() {
    let mut t = fixture_strips(0x7028_000b);
    let (x1, terms) = fence(&mut t.h, 170.0);
    let head = t.h.head();
    let refused: Vec<(&str, Value)> = vec![
        ("strip", json!({"strip": x1.hex(), "offer": "1000"})),
        ("strip", json!({"strip": x1.hex(), "offer": "-1"})),
        ("strip", json!({"strip": x1.hex(), "offer": "18446744073709551616"})),
        // `2PE+3` is an offer (items in any order); an unknown code is not.
        ("strip", json!({"strip": x1.hex(), "offer": "2PE+3Q"})),
        ("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "101"})),
        ("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "0"})),
        ("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "99999999999999999999G"})),
        ("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": ",".repeat(5000)})),
        ("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "A,".repeat(200)})),
        ("renumber", json!({"kind": "terminal_blocks", "start": u64::MAX})),
        ("bridge", json!({"from": terms[0].hex(), "to": "ffffffffffffffffffffffffffffffff"})),
        ("bridge", json!({"from": "zz", "to": terms[1].hex()})),
        ("terminalblocks", json!({"from": [90, 170], "to": [f64::MAX, 170]})),
        ("terminalblocks", json!({"from": [90, 170]})),
        ("stripplan", json!({"strip": "nothex"})),
        ("cablecores", json!({"cable": x1.hex()})),
    ];
    for (cmd, params) in refused {
        let r = t.h.run(cmd, params.clone());
        assert!(r.is_err(), "{cmd} {params}: expected a refusal, got {r:?}");
        assert!(!r.unwrap_err().is_empty());
        assert_eq!(t.h.head(), head, "{cmd} {params}: nothing written");
    }
    // Accepted at the edge: 999 positions, 100 cores; reads with odd limits.
    t.h.run("strip", json!({"strip": x1.hex(), "offer": "999"})).unwrap();
    let p = t.h.run("stripplan", json!({"limit": 5000})).unwrap();
    assert_eq!(p["strips"][0]["rows"].as_array().map(Vec::len), Some(999), "{}", p["strips"][0]["spare"]);
    let p = t.h.run("stripplan", json!({"limit": 0})).unwrap_or_else(|e| json!({"err": e}));
    let _ = p;
    let r = t.h.run("stripplan", json!({"limit": 9_999_999}));
    if let Ok(v) = r {
        let n: usize = v["strips"].as_array().unwrap().iter().map(|s| s["rows"].as_array().map_or(0, Vec::len)).sum();
        assert!(n <= 5000, "limit is capped at 5000, got {n} rows");
    }
    t.h.run("setprop", json!({"cable": t.cable.hex(), "key": "cores", "value": "100"})).unwrap();
    let cc = t.h.run("cablecores", json!({"cable": t.cable.hex()})).unwrap();
    assert_eq!(cc["cores"].as_array().unwrap().len(), 100);
    // A bridge from a terminal to a coil's connection point: a plain wire, not a bridge.
    let k2_terms: Vec<ConnectionPointId> = t.h.doc().connection_points_of(t.k2).map(|(x, _)| x).collect();
    let r = t.h.run("bridge", json!({"from": terms[0].hex(), "to": k2_terms[0].hex()}));
    if let Ok(v) = &r {
        assert_eq!(v["bridge"], false, "{v}");
    }
    same_as_built_strips(&mut t.h);
    t.h.check();
    let _ = t.wires;
}
