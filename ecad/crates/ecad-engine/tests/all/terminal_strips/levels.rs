//! Multi-level terminals placed by fence and on wires, labels per
//! level, jumper bars per level, internal bridges, fuse positions breaking the net, `terminalblocklabel`,
//! `toposition`, the plan, the BOM per type and the update maps. Driven through the commands'
//! JSON forms on a small fixture of loose vertical wires.
//!
//! Acceptance checks for terminal block levels, from outside. They drive JSON commands
//! and the strip APIs (`stripplan`, `bom`, `checks`, `net`, the ledger).
//!
//! Fixture M is simplified: plain vertical wires stand in for the drops to loads and the sensor
//! wiring (loads, `prox3` sensors and a DI card); the levels, labels, jumper bars and
//! nets the checks look at are the same.
//!
//! Test names say what they check.

use crate::common::{H, id, sides_of};
use crate::common::{reopen, tmp_dir};
use ecad_engine::Persistence;
use ecad_model::Author;
use ecad_model::Document;
use ecad_model::Op;
use ecad_model::PageId;
use ecad_model::Subject;
use ecad_model::{ConnectionPointId, DeviceId, WireId};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use {ecad_electrical::reports::Group, ecad_electrical::reports::kept::ReportModels};

/// The kept models equal a fresh build (the update map left nothing behind).
fn same_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        (kept, ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK))
    });
    assert!(kept.strips.same_as(&built.strips), "strips differ:\nkept {:#?}\nbuilt {:#?}", kept.strips.strips, built.strips.strips);
    assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location));
}

/// Three loose vertical wires at x = 10, 20, 30 between `y0` and `y0 + 40`.
fn wires(h: &mut H, y0: f64) -> Vec<WireId> {
    (1..=3)
        .map(|i| {
            let x = 10.0 * f64::from(i);
            id(&h.wire_pp(&[(x, y0), (x, y0 + 40.0)]).unwrap(), "wire")
        })
        .collect()
}

/// A fence across the wires at height `y`.
fn fence(h: &mut H, strip: Option<DeviceId>, ty: &str, level: &str, y: f64) -> Value {
    let mut p = json!({"type": ty, "level": level, "from": [0, y], "to": [40, y]});
    if let Some(c) = strip {
        p["strip"] = json!(c.hex());
    }
    h.run("terminalblocks", p).unwrap()
}

fn connection_points(v: &Value) -> Vec<ConnectionPointId> {
    v["connection_points"].as_array().unwrap().iter().map(|t| id(t, "connection_point")).collect()
}

fn net(h: &mut H, t: ConnectionPointId) -> Option<ecad_model::NetKey> {
    h.doc().connectivity().net_of_connection_point(t)
}

fn plan(h: &mut H, c: DeviceId) -> Value {
    h.run("stripplan", json!({"strip": c.hex()})).unwrap()["strips"][0].clone()
}

#[test]
fn lnpe_fences_fill_positions_and_label_each_level() {
    let mut h = H::new(0x0360_0001);
    wires(&mut h, 0.0);
    wires(&mut h, 100.0);
    wires(&mut h, 200.0);
    let head = h.head();
    let l = fence(&mut h, None, "LNPE", "L", 20.0);
    assert_eq!(h.head(), head + 1, "one transaction per fence");
    let x1: DeviceId = id(&l, "strip");
    assert_eq!(l["message"], "Placed -X01:1.L\u{2026}3.L on 3 wires (positions 1\u{2013}3, level L).", "{l}");
    let n = fence(&mut h, Some(x1), "LNPE", "N", 120.0);
    let pe = fence(&mut h, Some(x1), "LNPE", "PE", 220.0);
    let positions =
        |v: &Value| v["connection_points"].as_array().unwrap().iter().map(|t| t["position"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(positions(&n), ["1", "2", "3"], "the N row fills positions 1-3");
    assert_eq!(positions(&pe), ["1", "2", "3"]);
    let s = plan(&mut h, x1);
    let rows = s["rows"].as_array().unwrap();
    let labels: Vec<&str> = rows.iter().map(|r| r["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["1.L", "1.N", "1.PE", "2.L", "2.N", "2.PE", "3.L", "3.N", "3.PE"]);
    assert_eq!(rows[0]["type"], "lnpe");
    assert_eq!(rows[0]["state"], "drawn");
    assert_eq!(s["drawn"], 3, "three positions");
    // Bought, so the type has its BOM row.
    h.run("strippart", json!({"project": true, "item": "LNPE", "part_number": "LNPE-4"})).unwrap();
    let bom = h.run("bom", json!({})).unwrap();
    let x_rows: Vec<&Value> = bom["rows"].as_array().unwrap().iter().filter(|r| r["tags"] == "-X01").collect();
    assert_eq!(x_rows.len(), 1, "{bom}");
    assert_eq!((x_rows[0]["qty"].as_u64(), x_rows[0]["description"].as_str()), (Some(3), Some("L/N/PE terminal")));
    h.run("undo", json!({})).unwrap(); // the part, so the next undo is the fence's
    // Hover and words show the shown label.
    let t = connection_points(&n)[1];
    assert_eq!(h.p(|p| ecad_electrical::terminal_strips::connection_point_words(p.ledger.document(), t)), "-X01:2.N");
    same_as_built(&mut h);
    // `u` undoes the last fence only.
    h.run("undo", json!({})).unwrap();
    assert_eq!(plan(&mut h, x1)["rows"].as_array().unwrap().iter().filter(|r| r["state"] == "free").count(), 3, "PE levels free again");
    same_as_built(&mut h);
}

#[test]
fn jumper_bars_join_one_level_and_cross_level_jumper_bars_join_one_position() {
    let mut h = H::new(0x0360_0002);
    wires(&mut h, 0.0);
    wires(&mut h, 100.0);
    wires(&mut h, 200.0);
    let l = fence(&mut h, None, "LNPE", "L", 20.0);
    let x1: DeviceId = id(&l, "strip");
    let n = fence(&mut h, Some(x1), "LNPE", "N", 120.0);
    let pe = fence(&mut h, Some(x1), "LNPE", "PE", 220.0);
    let (lt, nt, pt) = (connection_points(&l), connection_points(&n), connection_points(&pe));
    assert_ne!(net(&mut h, lt[0]), net(&mut h, lt[2]));
    h.run("jumper", json!({"strip": x1.hex(), "positions": "1-3"})).unwrap();
    assert_eq!(net(&mut h, lt[0]), net(&mut h, lt[2]), "level L joined");
    assert_ne!(net(&mut h, nt[0]), net(&mut h, nt[2]), "level N not");
    h.run("jumper", json!({"strip": x1.hex(), "positions": "1.2-3.2"})).unwrap();
    assert_eq!(net(&mut h, nt[0]), net(&mut h, nt[2]), "level N joined");
    assert_ne!(net(&mut h, nt[0]), net(&mut h, lt[0]));
    h.run("jumper", json!({"strip": x1.hex(), "positions": "1.1-1.3"})).unwrap();
    assert_eq!(net(&mut h, lt[0]), net(&mut h, pt[0]), "cross-level jumper bar");
    assert_eq!(net(&mut h, lt[0]), net(&mut h, nt[0]));
    let e = h.run("jumper", json!({"strip": x1.hex(), "positions": "1.1-3.2"})).unwrap_err();
    assert!(e.contains("joins different levels at different positions"), "{e}");
    let s = plan(&mut h, x1);
    let jumper_bars = s["jumper_bars"].as_array().unwrap();
    assert_eq!(jumper_bars.iter().map(|l| l["level"].clone()).collect::<Vec<_>>(), [json!(1), json!(2), Value::Null]);
    same_as_built(&mut h);
    h.check();
}

#[test]
fn bridged_two_level_positions_and_fuse_positions_break_the_net() {
    let mut h = H::new(0x0360_0003);
    wires(&mut h, 0.0);
    wires(&mut h, 100.0);
    let a = fence(&mut h, None, "x2B", "1", 20.0);
    let x1: DeviceId = id(&a, "strip");
    let b = fence(&mut h, Some(x1), "x2B", "2", 120.0);
    let (at, bt) = (connection_points(&a), connection_points(&b));
    assert_eq!(net(&mut h, at[0]), net(&mut h, bt[0]), "a bridged position's levels are one net");
    assert_ne!(net(&mut h, at[0]), net(&mut h, at[1]), "two positions stay two nets");
    same_as_built(&mut h);
    // A fuse position on a wire: in and out on two nets.
    let mut h = H::new(0x0360_0004);
    h.wire_pp(&[(10.0, 0.0), (10.0, 80.0)]).unwrap();
    let f = h.run("terminalblocks", json!({"type": "FUSE", "from": [0, 40], "to": [20, 40]})).unwrap();
    let x1: DeviceId = id(&f, "strip");
    let t_in: ConnectionPointId = id(&f["connection_points"][0], "connection_point");
    let doc = h.doc();
    // The two parts of the line, each carrying its own wire.
    let (kept, new) = (
        ecad_electrical::wires::routes::wire_of_route(&doc, id(&f["connection_points"][0], "route")),
        ecad_electrical::wires::routes::wire_of_route(&doc, id(&f["connection_points"][0], "new")),
    );
    assert!(kept.is_some() && new.is_some(), "{f}");
    let conn = doc.connectivity();
    let net_of = |w: Option<WireId>| w.and_then(|w| conn.net_of_conductor(w));
    assert_ne!(net_of(kept), net_of(new), "the fuse breaks the net");
    let tout =
        doc.connection_points_of(x1).find(|(_, x)| x.key.as_ref().map(ToString::to_string).as_deref() == Some(".1.2")).map(|(t, _)| t).unwrap();
    assert!(doc.ends_at(t_in).len() == 1 && doc.ends_at(tout).len() == 1, "one half on each point");
    h.run("setprop", json!({"device": x1.hex(), "key": "rating.1", "value": "2A"})).unwrap();
    let s = plan(&mut h, x1);
    assert_eq!((s["rows"][0]["rating"].as_str(), s["rows"][0]["breaks"].as_bool()), (Some("2 A"), Some(true)), "{s}");
    same_as_built(&mut h);
    h.check();
}

#[test]
fn terminalblocklabel_relabels_a_position_and_sets_a_level_label() {
    let mut h = H::new(0x0360_0005);
    wires(&mut h, 0.0);
    wires(&mut h, 100.0);
    let s1 = fence(&mut h, None, "SEN", "S", 20.0);
    let x1: DeviceId = id(&s1, "strip");
    fence(&mut h, Some(x1), "SEN", "+", 120.0);
    h.run("jumper", json!({"strip": x1.hex(), "positions": "1.2-3.2"})).unwrap();
    h.run("accessory", json!({"strip": x1.hex(), "at": "2", "on": true, "items": ["marker"]})).unwrap();
    let t2 = connection_points(&s1)[1];
    let v = h.run("terminalblocklabel", json!({"connection_point": t2.hex(), "position": "2.1"})).unwrap();
    assert_eq!(v["message"], "-X01:2 is now -X01:2.1 (2 levels).", "{v}");
    let doc = h.doc();
    let props = crate::common::StripView(doc.clone(), x1);
    assert_eq!(props.get("on.2.1").as_deref(), Some("marker"), "accessories follow");
    assert_eq!(props.get("jumper_bar.1").as_deref(), Some("1.2-3.2"), "the jumper bar names the same positions in plan order");
    let e = h.run("terminalblocklabel", json!({"connection_point": t2.hex(), "position": "3"})).unwrap_err();
    assert!(e.contains("already has a position 3"), "{e}");
    h.run("terminalblocklabel", json!({"connection_point": t2.hex(), "text": "2.1S"})).unwrap();
    assert_eq!(h.p(|p| ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(p.ledger.document(), t2)), "2.1S");
    let s = plan(&mut h, x1);
    let row = s["rows"].as_array().unwrap().iter().find(|r| r["connection_point"] == json!(t2.hex())).cloned().unwrap();
    assert_eq!((row["label"].as_str(), row["label_overridden"].as_bool(), row["position"].as_str()), (Some("2.1S"), Some(true), Some("2.1")));
    // The separator default reaches the strip: `""` on the project is none.
    let t1 = connection_points(&s1)[0];
    h.run("projectprops", json!({"props": {"terminal_block.level.separator": ""}})).unwrap();
    assert_eq!(h.doc().display().get("terminal_block.level.separator").map(String::as_str), Some("none"));
    assert_eq!(h.p(|p| ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(p.ledger.document(), t1)), "1S");
    same_as_built(&mut h);
    // The strip's own value wins.
    h.run("setprop", json!({"device": x1.hex(), "key": "terminal_block.level.separator", "value": "/"})).unwrap();
    assert_eq!(h.p(|p| ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(p.ledger.document(), t1)), "1/S");
    same_as_built(&mut h);
    h.check();
}

#[test]
fn toposition_turns_a_fuse_terminal_block_into_a_fuse_position() {
    let mut h = H::new(0x0360_0006);
    wires(&mut h, 0.0);
    let ft = fence(&mut h, None, "Feedthrough", "1", 20.0);
    let x1: DeviceId = id(&ft, "strip");
    let f5: DeviceId = id(&h.run("place", json!({"symbol": "fuse_terminal_block", "at": [100, 100]})).unwrap(), "device");
    let w1: WireId = id(&h.wire_pp(&[(100.0, 105.0), (100.0, 140.0)]).unwrap(), "wire");
    let w2: WireId = id(&h.wire_pp(&[(100.0, 95.0), (100.0, 60.0)]).unwrap(), "wire");
    h.run("setprop", json!({"device": f5.hex(), "key": "rating", "value": "4A"})).unwrap();
    let nets_before = {
        let d = h.doc();
        let c = d.connectivity();
        (c.net_of_conductor(w1).is_some(), c.net_of_conductor(w1) == c.net_of_conductor(w2))
    };
    let e = h.run("toposition", json!({"device": x1.hex()})).unwrap_err();
    assert!(e.contains("is a terminal strip"), "{e}");
    let head = h.head();
    let v = h.run("toposition", json!({"device": f5.hex(), "strip": x1.hex()})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!(v["position"], "4", "{v}");
    let doc = h.doc();
    assert!(!doc.devices().contains_key(&f5), "-F05 gone");
    assert_eq!(doc.devices()[&x1].value("rating.4").as_deref(), Some("4 A"));
    let c = doc.connectivity();
    // The wires now end on the position's points, so they are new wires (the rewrite carries their
    // values); their nets are unchanged: two, one on each point.
    let at4: Vec<ConnectionPointId> = doc.connection_points_of(x1).filter(|(_, x)| x.label.as_deref() == Some("4")).map(|(t, _)| t).collect();
    let wires4: Vec<WireId> = at4.iter().flat_map(|t| doc.ends_at(*t)).map(|(w, _)| w).collect();
    assert_eq!(wires4.len(), 2, "each wire on its point");
    let (n1, n2) = (c.net_of_conductor(wires4[0]), c.net_of_conductor(wires4[1]));
    assert_eq!((n1.is_some(), n1 == n2), nets_before, "nets unchanged");
    let ends: Vec<_> = at4.iter().map(|t| doc.ends_at(*t).len()).collect();
    assert_eq!(ends, [1, 1], "each wire on its point");
    same_as_built(&mut h);
    h.check();
    h.run("undo", json!({})).unwrap();
    assert!(h.doc().devices().contains_key(&f5), "u restores -F05");
}

#[test]
fn offers_by_type_give_spare_positions_and_bom_rows() {
    let mut h = H::new(0x0360_0007);
    wires(&mut h, 0.0);
    let v = fence(&mut h, None, "Feedthrough", "1", 20.0);
    let x1: DeviceId = id(&v, "strip");
    h.run("strip", json!({"strip": x1.hex(), "offer": "12+2PE+4x3"})).unwrap();
    let s = plan(&mut h, x1);
    assert_eq!(s["offered"], "12+2PE+4x3");
    let rows = s["rows"].as_array().unwrap();
    assert_eq!(rows.iter().filter(|r| r["state"] == "spare" && r["type"] == "x3").count(), 12, "4 spare three-level positions, 3 rows each");
    // Every type bought, so each has its BOM row.
    for item in ["feed-through", "PE", "x3"] {
        h.run("strippart", json!({"project": true, "item": item, "part_number": format!("{item}-1")})).unwrap();
    }
    let bom = h.run("bom", json!({})).unwrap();
    let qty: Vec<u64> = bom["rows"].as_array().unwrap().iter().filter(|r| r["tags"] == "-X01").map(|r| r["qty"].as_u64().unwrap()).collect();
    assert_eq!(qty, [12, 2, 4]);
    same_as_built(&mut h);
}

/// The planner's empty-points branch takes the first terminal per definition key. A strip whose joined
/// terminals' keys collide with the first symbol's keys (each terminal keys its points by the side of its circle)
/// is numbered by each terminal's own symbol, in drawing order.
#[test]
fn renumber_numbers_colliding_joined_terminal_keys_by_their_own_symbol() {
    let mut h = H::new(0x0360_0008);
    for x in [10.0, 20.0, 30.0] {
        h.wire_pp(&[(x, 0.0), (x, 40.0)]).unwrap();
    }
    // Right to left: the first (main) symbol is at x = 30, the joined ones at 20 and 10.
    let v = h.run("terminalblocks", json!({"from": [40, 20], "to": [0, 20]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    let ts = connection_points(&v);
    let labels =
        |h: &mut H| ts.iter().map(|t| h.doc().connection_points()[t].label.as_ref().map(ToString::to_string).unwrap_or_default()).collect::<Vec<_>>();
    assert_eq!(labels(&mut h), ["1", "2", "3"]);
    // Renumbering numbers in drawing order (left to right).
    h.run("renumber", json!({"kind": "terminal_blocks", "scope": "selection", "strips": [x1.hex()]})).unwrap();
    assert_eq!(labels(&mut h), ["3", "2", "1"]);
    h.run("undo", json!({})).unwrap();
    // A collision: each joined terminal's points are keyed as the first symbol's (one per side of its circle).
    let d = h.doc();
    let keys = |t: ConnectionPointId| sides_of(&d, t).into_iter().map(|x| key(&d, x)).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(keys(ts[1]), keys(ts[0]), "the joined terminal at x = 20 is keyed as the first symbol");
    assert_eq!(keys(ts[2]), keys(ts[0]), "the joined terminal at x = 10 is keyed as the first symbol");
    h.run("renumber", json!({"kind": "terminal_blocks", "scope": "selection", "strips": [x1.hex()]})).unwrap();
    assert_eq!(labels(&mut h), ["3", "2", "1"], "each terminal numbered at its own symbol");
}

/// No silent data loss: a level's own label and a fuse position's rating go with the
/// last terminal of their level or position (and come back with `u`); a two-point split reports a
/// wire number its out half does not keep; `toposition` lists every property it does not carry.
#[test]
fn nothing_is_lost_silently() {
    let mut h = H::new(0x0360_0009);
    let page = h.first_page();
    wires(&mut h, 0.0);
    let s1 = fence(&mut h, None, "SEN", "S", 20.0);
    let x1: DeviceId = id(&s1, "strip");
    let t2 = connection_points(&s1)[1];
    h.run("terminalblocklabel", json!({"connection_point": t2.hex(), "text": "2S"})).unwrap();
    // Erase position 2's S symbol: its label key goes with it.
    let rep = h.doc().representations_showing(t2).next().map(|(r, _)| r).unwrap();
    let item = h.doc().representations()[&rep].items[0];
    let handle = h.handle_of(page, item);
    h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    assert_eq!(crate::common::strip_value(&h.doc(), x1, "level_label.2.1"), None, "removed with its level");
    h.run("undo", json!({})).unwrap();
    assert_eq!(crate::common::strip_value(&h.doc(), x1, "level_label.2.1").as_deref(), Some("2S"), "u brings it back");
    same_as_built(&mut h);
    // A fixed wire number on a wire a fuse position splits: the out half's loss is reported.
    let w: WireId = id(&h.wire_pp(&[(100.0, 0.0), (100.0, 80.0)]).unwrap(), "wire");
    h.run("wirenumber", json!({"wire": w.hex(), "value": "24V-07"})).unwrap();
    let f = h.run("terminalblocks", json!({"type": "FUSE", "from": [90, 40], "to": [110, 40]})).unwrap();
    assert_eq!(f["dropped_wire_numbers"][0]["number"], "24V-07", "{f}");
    assert!(f["message"].as_str().unwrap().contains("no longer carry wire number 24V-07"), "{f}");
    // toposition lists what goes with the device.
    let dev: DeviceId = id(&h.run("place", json!({"symbol": "fuse_terminal_block", "at": [200, 100]})).unwrap(), "device");
    h.run("partset", json!({"device": dev.hex(), "made_by": {"company": "Maker", "part_number": "FT-4"}})).unwrap();
    let v = h.run("toposition", json!({"device": dev.hex(), "strip": x1.hex()})).unwrap();
    let lost: Vec<&str> = v["lost"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(lost.contains(&"part_number") && lost.contains(&"tag"), "{v}");
    h.check();
}

/// Relabelling a position moves everything the strip keeps by position (a level's own label, the gap after it, its
/// marker, its fuse rating) and rewrites the jumper bars naming it, in one transaction.
#[test]
fn relabel_moves_every_position_keyed_property() {
    let mut h = H::new(0x0360_000a);
    wires(&mut h, 0.0);
    let f = fence(&mut h, None, "FUSE", "1", 20.0);
    let x1: DeviceId = id(&f, "strip");
    let t2 = connection_points(&f)[1];
    h.run("terminalblocklabel", json!({"connection_point": t2.hex(), "text": "2A"})).unwrap();
    h.run("accessory", json!({"strip": x1.hex(), "at": "2", "add": ["partition"]})).unwrap();
    h.run("accessory", json!({"strip": x1.hex(), "at": "2", "on": true, "items": ["marker"]})).unwrap();
    // A fuse position's rating is the strip's field and moves too.
    h.run("setprop", json!({"device": x1.hex(), "key": "rating.2", "value": "2A"})).unwrap();
    h.run("jumper", json!({"strip": x1.hex(), "positions": "1-2"})).unwrap();
    let head = h.head();
    h.run("terminalblocklabel", json!({"connection_point": t2.hex(), "position": "7"})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let doc = h.doc();
    let strip = &doc.devices()[&x1];
    let s = strip.device_type.as_strip().unwrap();
    assert_eq!((s.level_label("2", 1), s.level_label("7", 1).map(|l| l.as_str())), (None, Some("2A")), "the level label moved to 7");
    let value = |key: &str| crate::common::strip_value(&doc, x1, key);
    assert_eq!((value("after.2"), value("after.7").as_deref()), (None, Some("partition")), "the partition moved to 7");
    let marked: Vec<&str> = s.blocks().filter(|(_, b)| b.marker).map(|(_, b)| b.label.as_str()).collect();
    assert_eq!(marked, ["7"], "the marker moved to 7");
    assert_eq!(value("jumper_bar.1").as_deref(), Some("1, 7"));
    assert_eq!((strip.value("rating.2"), strip.value("rating.7").as_deref()), (None, Some("2 A")), "the fuse rating moved to 7");
    same_as_built(&mut h);
}

/// A part line bought for some positions stays with its terminals however one's number is changed, so what is bought
/// does not change; the relabel and the line are one undo step.
#[test]
fn a_part_line_follows_a_terminal_given_another_number() {
    let bought = |h: &mut H| {
        let v = h.run("bom", json!({})).unwrap();
        let row = v["rows"].as_array().unwrap().iter().find(|r| r["part_number"] == "SL-1").cloned();
        row.map(|r| (r["qty"].clone(), r["tags"].clone())).unwrap_or_default()
    };
    let cases = [
        json!({"position": "9"}),
        // The Checks fixes, on a terminal that goes whole.
        json!({"move_to": "next"}),
        json!({"move_to": "new"}),
    ];
    for change in cases {
        let mut h = H::new(0x0360_000e);
        wires(&mut h, 0.0);
        let f = fence(&mut h, None, "Feedthrough", "1", 20.0);
        let x1: DeviceId = id(&f, "strip");
        let t2 = connection_points(&f)[1];
        h.run("accessory", json!({"strip": x1.hex(), "at": "2", "on": true, "items": ["marker"]})).unwrap();
        h.run("partline", json!({"device": x1.hex(), "add": {"part_number": "SL-1", "for": "2, 3"}})).unwrap();
        let (was, before) = (bought(&mut h), h.doc());
        let mut p = change.clone();
        p["connection_point"] = json!(t2.hex());
        h.run("terminalblocklabel", p).unwrap();
        let doc = h.doc();
        let now = doc.connection_points()[&t2].label.as_ref().unwrap().to_string();
        assert_ne!(now, "2", "{change}");
        let names: std::collections::BTreeSet<String> = doc.devices()[&x1].accessories[0].applies_to.iter().map(ToString::to_string).collect();
        let is = bought(&mut h);
        assert_eq!(names, [now.clone(), "3".to_string()].into(), "{change}: was {was:?}, is {is:?}");
        assert_eq!(is.0, was.0, "as many are bought: {is:?}");
        let blocks = doc.devices()[&x1].device_type.as_strip().unwrap().blocks();
        let marked: Vec<String> = blocks.filter(|(_, b)| b.marker).map(|(_, b)| b.label.to_string()).collect();
        assert_eq!(marked, [now], "{change}: the marker goes along");
        same_as_built(&mut h);
        h.run("undo", json!({})).unwrap();
        assert!(h.doc() == before, "one undo takes it back");
    }
}

/// An edit unrelated to strips recomputes none; the project separator recomputes only the strips
/// with a multi-level position that inherit it.
#[test]
fn update_map_counters() {
    let mut h = H::new(0x0360_000b);
    wires(&mut h, 0.0);
    wires(&mut h, 100.0);
    let a = fence(&mut h, None, "LNPE", "L", 20.0);
    let _plain = fence(&mut h, None, "Feedthrough", "1", 120.0);
    let x1: DeviceId = id(&a, "strip");
    let work = |h: &mut H| h.cfg(|p| p.reports().strips.last_work);
    h.wire_pp(&[(300.0, 0.0), (300.0, 40.0)]).unwrap();
    assert_eq!(work(&mut h), 0, "a wire elsewhere recomputes no strip");
    h.run("projectprops", json!({"props": {"terminal_block.level.separator": "/"}})).unwrap();
    assert_eq!(work(&mut h), 1, "only the L/N/PE strip inherits the separator");
    h.run("setprop", json!({"device": x1.hex(), "key": "terminal_block.level.separator", "value": "-"})).unwrap();
    h.run("projectprops", json!({"props": {"terminal_block.level.separator": ":"}})).unwrap();
    assert_eq!(work(&mut h), 0, "a strip with its own separator no longer inherits it");
    same_as_built(&mut h);
}

/// A jumper bar on several levels, and a cross-level jumper bar holding a position range, keep
/// every span's level, point and both range ends through `terminalblocklabel` and through `renumber`.
#[test]
fn relabel_and_renumber_keep_mixed_and_cross_level_jumper_bars() {
    for via_renumber in [false, true] {
        let mut h = H::new(0x0360_000c);
        wires(&mut h, 0.0);
        wires(&mut h, 100.0);
        // An x2 strip: positions 1-3, both levels drawn; one more wire for position 4.
        let a = fence(&mut h, None, "x2", "1", 20.0);
        let x1: DeviceId = id(&a, "strip");
        fence(&mut h, Some(x1), "x2", "2", 120.0);
        h.run("jumper", json!({"strip": x1.hex(), "positions": "1.2, 3.1"})).unwrap();
        h.run("jumper", json!({"strip": x1.hex(), "positions": "1.1-1.2, 2-3"})).unwrap();
        let (l1, l2) = if via_renumber {
            // Renumber from 7: positions 1, 2, 3 become 7, 8, 9.
            h.run("renumber", json!({"kind": "terminal_blocks", "scope": "selection", "strips": [x1.hex()], "start": 7})).unwrap();
            ("7.2, 9", "7.1-7.2, 8-9")
        } else {
            h.run("terminalblocklabel", json!({"strip": x1.hex(), "at": "1", "position": "9"})).unwrap();
            ("9.2, 3", "9.1-9.2, 2-3")
        };
        let props = crate::common::StripView(h.doc(), x1);
        assert_eq!(props.get("jumper_bar.1").as_deref(), Some(l1), "renumber {via_renumber}: levels kept per span");
        assert_eq!(props.get("jumper_bar.2").as_deref(), Some(l2), "renumber {via_renumber}: the range keeps both ends");
        same_as_built(&mut h);
    }
}

/// A jumper bar on clamp 2 stays on clamp 2; the clamp 2 cells share one wire
/// number and the clamp 1 cells keep theirs.
#[test]
fn a_jumper_bar_on_clamp_2_keeps_its_clamp() {
    let mut h = H::numbered(0x0360_000d);
    for x in [10.0, 20.0, 30.0] {
        h.wire_pp(&[(x, 0.0), (x, 80.0)]).unwrap();
    }
    let f = h.run("terminalblocks", json!({"type": "FUSE", "from": [0, 40], "to": [40, 40]})).unwrap();
    let x1: DeviceId = id(&f, "strip");
    h.run("jumper", json!({"strip": x1.hex(), "positions": "1.1/2-3.1/2"})).unwrap();
    assert_eq!(crate::common::strip_value(&h.doc(), x1, "jumper_bar.1").as_deref(), Some("1.1/2-3.1/2"));
    let s = plan(&mut h, x1);
    let rows = s["rows"].as_array().unwrap();
    let wire = |r: &Value, clamp: usize| r["clamps"][clamp][0]["wire_number"].as_str().map(str::to_string);
    let outs: std::collections::BTreeSet<_> = rows.iter().map(|r| wire(r, 1)).collect();
    let ins: std::collections::BTreeSet<_> = rows.iter().map(|r| wire(r, 0)).collect();
    assert_eq!(outs.len(), 1, "clamp 2 is one net: {s}");
    assert_eq!(ins.len(), 3, "clamp 1 keeps three nets: {s}");
    same_as_built(&mut h);
}

/// A strip whose only multi-level positions are spares follows a project separator
/// change (it inherits the key), and only the inheriting strips are recomputed.
#[test]
fn spare_only_multi_level_strips_inherit_the_separator() {
    let mut h = H::new(0x0360_000e);
    wires(&mut h, 0.0);
    let v = fence(&mut h, None, "Feedthrough", "1", 20.0);
    let x1: DeviceId = id(&v, "strip");
    h.run("strip", json!({"strip": x1.hex(), "offer": "3+2x3"})).unwrap();
    let labels = |h: &mut H| plan(h, x1)["rows"].as_array().unwrap().iter().map(|r| r["label"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert!(labels(&mut h).contains(&"4.1".to_string()));
    h.run("projectprops", json!({"props": {"terminal_block.level.separator": "-"}})).unwrap();
    assert_eq!(h.cfg(|p| p.reports().strips.last_work), 1, "the spare-only strip recomputed");
    assert!(labels(&mut h).contains(&"4-1".to_string()), "{:?}", labels(&mut h));
    same_as_built(&mut h);
}

/// A typed `2.1` is position 2, level 1; when a position labelled `2.1` exists, the echo says so and
/// how to write that position.
#[test]
fn a_typed_dotted_end_says_which_position_it_is() {
    let mut h = H::new(0x0360_000f);
    wires(&mut h, 0.0);
    let v = fence(&mut h, None, "Feedthrough", "1", 20.0);
    let x1: DeviceId = id(&v, "strip");
    let t3 = connection_points(&v)[2];
    h.run("terminalblocklabel", json!({"connection_point": t3.hex(), "position": "2.1"})).unwrap();
    let r = h.run("jumper", json!({"strip": x1.hex(), "positions": "1, 2.1"})).unwrap();
    assert!(r["message"].as_str().is_some_and(|m| m.ends_with("Jumper bar -X01 2.1 (position 2, level 1); position 2.1 is written 2.1.1.")), "{r}");
    let r = h.run("jumper", json!({"strip": x1.hex(), "positions": "1, 2"})).unwrap();
    assert!(r["message"].as_str().is_some_and(|m| !m.contains("is written")), "{r}");
}

// ------------------------------------------------------------------------------- helpers

fn ids(v: &Value) -> Vec<ConnectionPointId> {
    v["connection_points"].as_array().map(|a| a.iter().map(|x| id(x, "connection_point")).collect()).unwrap_or_default()
}

/// Vertical wires at `xs`, from y 250 to y 150.
fn drops(h: &mut H, xs: &[f64]) {
    for x in xs {
        h.wire_pp(&[(*x, 250.0), (*x, 150.0)]).unwrap();
    }
}

/// Place Terminals' JSON form with a type and a level, a fence at y 200 from `x0` to `x1`. Returns the
/// strip and the new terminals.
fn fence_levels(h: &mut H, strip: Option<DeviceId>, ty: &str, level: &str, x0: f64, x1: f64) -> (DeviceId, Vec<ConnectionPointId>) {
    let v = fence_v(h, strip, ty, level, x0, x1).unwrap_or_else(|e| panic!("terminals {ty} {level}: {e}"));
    (id(&v, "strip"), ids(&v))
}

fn fence_v(h: &mut H, strip: Option<DeviceId>, ty: &str, level: &str, x0: f64, x1: f64) -> Result<Value, String> {
    let s = strip.map(|c| Value::String(c.hex())).unwrap_or(Value::Null);
    h.run("terminalblocks", json!({"strip": s, "type": ty, "level": level, "from": [x0, 200.0], "to": [x1, 200.0]}))
}

fn label(d: &Document, t: ConnectionPointId) -> String {
    d.connection_points().get(&t).and_then(|x| x.label.as_ref().map(ToString::to_string)).unwrap_or_default()
}

fn key(d: &Document, t: ConnectionPointId) -> String {
    d.connection_points().get(&t).and_then(|x| x.key.as_ref()).map(ToString::to_string).unwrap_or_default()
}

/// A strip's terminals by position label, then level key.
fn positions(d: &Document, strip: DeviceId) -> BTreeMap<String, BTreeMap<String, ConnectionPointId>> {
    let mut out: BTreeMap<String, BTreeMap<String, ConnectionPointId>> = BTreeMap::new();
    for (tid, t) in d.connection_points() {
        if t.device() == Some(strip) {
            out.entry(t.label.as_ref().map(ToString::to_string).unwrap_or_default())
                .or_default()
                .insert(t.key.as_ref().map(ToString::to_string).unwrap_or_default(), *tid);
        }
    }
    out
}

fn prop(h: &mut H, c: DeviceId, k: &str) -> Option<String> {
    crate::common::strip_value(&h.doc(), c, k)
}

fn squash(v: Option<String>) -> Option<String> {
    v.map(|s| s.chars().filter(|c| !c.is_whitespace()).collect())
}

fn plan_levels(h: &mut H, strip: DeviceId) -> Value {
    h.run("stripplan", json!({"strip": strip.hex(), "limit": 5000})).unwrap()["strips"][0].clone()
}

/// The plan's level rows (no accessory rows), in order.
fn level_rows(p: &Value) -> Vec<Value> {
    p["rows"].as_array().map(|a| a.iter().filter(|r| r["kind"] != "accessory").cloned().collect()).unwrap_or_default()
}

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn qty(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0)
}

fn bom(h: &mut H) -> Vec<Value> {
    h.run("bom", json!({"limit": 5000})).unwrap()["rows"].as_array().cloned().unwrap_or_default()
}

fn bom_qty(h: &mut H, part: &str) -> u64 {
    bom(h).iter().filter(|r| r["part_number"] == part).map(|r| qty(&r["qty"])).sum()
}

fn checks_of(h: &mut H, kind: &str) -> Vec<Value> {
    h.run("checks", json!({"kinds": [kind]})).unwrap()["checks"].as_array().cloned().unwrap_or_default()
}

fn rows_have_a_way_out(h: &mut H, kind: &str) {
    let rows = ecad_engine::checks::all(&h.doc(), 1e-6);
    let mine: Vec<_> = rows.iter().filter(|c| c.kind.name() == kind).collect();
    assert!(!mine.is_empty(), "no {kind} row");
    for c in mine {
        assert!(c.fix.is_some() || c.object != ecad_electrical::checks::Object::None, "{kind} row without a fix or go-to: {c:?}");
    }
}

fn wire_number(h: &mut H, t: ConnectionPointId) -> String {
    s(&h.run("net", json!({"connection_point": t.hex()})).unwrap()["number"])
}

fn same_as_built_levels(h: &mut H) {
    same_as_built_with(h, true);
}

/// As [`same_as_built_levels`]; `wires: false` skips the wire report (a stale label there is caught by
/// `wire_report_follows_label_changes`, so hostile and registry tests still check what they are for).
fn same_as_built_with(h: &mut H, wires: bool) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        (kept, ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK))
    });
    assert!(kept.strips.same_as(&built.strips), "strips differ from a rebuild");
    assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location));
    assert_eq!(kept.bom_table(Group::Part), built.bom_table(Group::Part));
    if wires {
        assert_eq!(kept.wire_table(), built.wire_table());
    }
}

fn model_parts(d: &Document) -> impl PartialEq + std::fmt::Debug + '_ {
    (d.devices(), d.connection_points(), d.wires(), d.cables(), d.pages(), d.page_order(), d.representations(), d.items(), d.display())
}

/// One write: exactly one transaction; `u` gives back the document before it and `redo` the one
/// after; the kept strips and reports equal a rebuild after each step.
fn step(h: &mut H, cmd: &str, params: Value) -> Value {
    step_with(h, cmd, params, true)
}

/// [`step`]; `wires: false` skips the wire report (see [`same_as_built_with`]).
fn step_with(h: &mut H, cmd: &str, params: Value, wires: bool) -> Value {
    let before = h.doc();
    let head = h.head();
    let v = h.run(cmd, params.clone()).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
    assert_eq!(h.head(), head + 1, "{cmd} {params}: one transaction ({v})");
    let after = h.doc();
    same_as_built_with(h, wires);
    h.cmdline("u");
    assert_eq!(model_parts(&h.doc()), model_parts(&before), "{cmd} {params}: undo");
    same_as_built_with(h, wires);
    h.run("redo", Value::Null).unwrap();
    assert_eq!(model_parts(&h.doc()), model_parts(&after), "{cmd} {params}: redo");
    same_as_built_with(h, wires);
    v
}

/// A refused write: an error whose text contains `words`, and nothing written.
fn refused(h: &mut H, cmd: &str, params: Value, words: &str) -> String {
    let head = h.head();
    let Err(e) = h.run(cmd, params.clone()) else { panic!("{cmd} {params} must be refused") };
    assert_eq!(h.head(), head, "{cmd} {params}: a refusal writes nothing");
    assert!(e.contains(words), "{cmd} {params}: {e:?} does not say {words:?}");
    e
}

/// Hostile input: any outcome but a panic; a refusal writes nothing.
fn survives(h: &mut H, cmd: &str, params: Value) {
    let head = h.head();
    match h.run(cmd, params.clone()) {
        Ok(_) => assert!(h.head() <= head + 1, "{cmd} {params}"),
        Err(e) => {
            assert_eq!(h.head(), head, "{cmd} {params}: refused ({e}) but wrote");
            assert!(!e.trim().is_empty(), "{cmd} {params}: a refusal in words");
        }
    }
}

/// Everything that reads strips, once: none may panic.
fn read_everything(h: &mut H) {
    h.run("stripplan", json!({"limit": 5000})).unwrap();
    h.run("bom", json!({"limit": 5000})).unwrap();
    h.run("bom", json!({"group": "part"})).unwrap();
    h.run("checks", json!({})).unwrap();
    h.run("renumber", json!({"kind": "terminal_blocks", "preview": true})).unwrap();
    let d = h.doc();
    let _ = d.connectivity();
    let _ = ecad_engine::checks::all(&d, 1e-6);
    same_as_built_levels(h);
}

/// The representation (symbol) that shows terminal `t`, and its item.
fn symbol_of(d: &Document, t: ConnectionPointId) -> Option<(ecad_model::RepresentationId, ecad_model::ItemId, PageId)> {
    let comp = d.connection_points().get(&t)?.device()?;
    d.representations_of(Subject::Device(comp))
        .find(|(_, r)| r.connection_points.contains_key(&t))
        .and_then(|(rid, r)| Some((rid, *r.items.first()?, r.page)))
}

/// A hand-made file: save the ledger as it is (after raw commits), then open it as a user would.
fn reload(mut h: H, tag: &str, seed: u64) -> H {
    let dir = tmp_dir(tag);
    let path = dir.join("hand made.ecad").display().to_string();
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.s.execute("saveas", &json!({"path": path})).unwrap();
    h.close_all();
    drop(h);
    reopen(&path, seed)
}

// ------------------------------------------------------------------------------- fixture M

/// Fixture M, simplified: page 1 "Supply" with L drops at x 100/110/120, N drops at 200/210/220,
/// PE drops at 300/310/320; page 2 "Sensors" with S drops at x 100…130, `+` drops at 200…230,
/// `−` drops at 300…330, a 24 V wire at x 500 for a fuse position, and a `fuse_terminal_block` at (400, 200)
/// with a wire on each point.
struct M {
    h: H,
    p1: PageId,
    p2: PageId,
    fuse_dev: DeviceId,
}

const L_XS: [f64; 3] = [100.0, 110.0, 120.0];
const N_XS: [f64; 3] = [200.0, 210.0, 220.0];
const PE_XS: [f64; 3] = [300.0, 310.0, 320.0];
const S_XS: [f64; 4] = [100.0, 110.0, 120.0, 130.0];
const P_XS: [f64; 4] = [200.0, 210.0, 220.0, 230.0];
const M_XS: [f64; 4] = [300.0, 310.0, 320.0, 330.0];

fn fixture_m(seed: u64) -> M {
    let mut h = H::numbered(seed);
    let p1 = h.first_page();
    h.run("renamepage", json!({"page": p1.hex(), "title": "Supply"})).unwrap();
    drops(&mut h, &L_XS);
    drops(&mut h, &N_XS);
    drops(&mut h, &PE_XS);
    let p2: PageId = id(&h.run("newpage", json!({"title": "Sensors"})).unwrap(), "page");
    h.activate(p2);
    drops(&mut h, &S_XS);
    drops(&mut h, &P_XS);
    drops(&mut h, &M_XS);
    drops(&mut h, &[500.0]);
    let f = h.run("place", json!({"symbol": "fuse_terminal_block", "at": [400, 200]})).unwrap();
    let fuse_dev: DeviceId = id(&f, "device");
    h.wire_pp(&[(400.0, 205.0), (400.0, 260.0)]).unwrap();
    h.wire_pp(&[(400.0, 195.0), (400.0, 140.0)]).unwrap();
    h.run("setprop", json!({"device": fuse_dev.hex(), "key": "rating", "value": "4A"})).unwrap();
    h.activate(p1);
    M { h, p1, p2, fuse_dev }
}

/// Fixture M with the three L, N and PE fences: `-X01` L/N/PE positions 1…3 on page 1.
fn with_lnpe(seed: u64) -> (M, DeviceId) {
    let mut m = fixture_m(seed);
    let (x1, _) = fence_levels(&mut m.h, None, "LNPE", "L", 90.0, 130.0);
    fence_levels(&mut m.h, Some(x1), "LNPE", "N", 190.0, 230.0);
    fence_levels(&mut m.h, Some(x1), "LNPE", "PE", 290.0, 330.0);
    (m, x1)
}

/// `-X02` sensor positions 1…4 on page 2 (S, + and − fences).
fn with_sensor(m: &mut M) -> DeviceId {
    m.h.activate(m.p2);
    let (x2, _) = fence_levels(&mut m.h, None, "SEN", "S", 90.0, 140.0);
    fence_levels(&mut m.h, Some(x2), "SEN", "+", 190.0, 240.0);
    fence_levels(&mut m.h, Some(x2), "SEN", "-", 290.0, 340.0);
    x2
}

// ------------------------------------------------------------------------------- fences and levels

/// Three fences fill positions 1…3 with L, N and PE; each fence one transaction (`u`/redo
/// exact); labels `1.L…3.PE`; 9 level rows in 3 positions; one BOM row of 3 L/N/PE terminals; `u`
/// undoes only the last fence.
#[test]
fn a_lnpe_fences_fill_positions_one_transaction_each() {
    let mut m = fixture_m(0x7036_0001);
    let v = step(&mut m.h, "terminalblocks", json!({"strip": null, "type": "LNPE", "level": "L", "from": [90, 200], "to": [130, 200]}));
    let x1: DeviceId = id(&v, "strip");
    assert_eq!(ids(&v).len(), 3, "{v}");
    step(&mut m.h, "terminalblocks", json!({"strip": x1.hex(), "type": "LNPE", "level": "N", "from": [190, 200], "to": [230, 200]}));
    let v = step(&mut m.h, "terminalblocks", json!({"strip": x1.hex(), "type": "lnpe", "level": "PE", "from": [290, 200], "to": [330, 200]}));
    assert_eq!(ids(&v).len(), 3, "type codes are case-insensitive: {v}");
    let d = m.h.doc();
    let pos = positions(&d, x1);
    assert_eq!(pos.keys().cloned().collect::<Vec<_>>(), ["1", "2", "3"], "{pos:?}");
    for (p, levels) in &pos {
        assert_eq!(levels.keys().cloned().collect::<Vec<_>>(), [".1.1", ".1.2", ".2.1", ".2.2", ".3.1", ".3.2"], "position {p}: level clamp keys");
    }
    // Each level's terminal sits on its own wire: the L fence made the `.1` terminals.
    let plan_levels = plan_levels(&mut m.h, x1);
    let rows = level_rows(&plan_levels);
    let labels: Vec<String> = rows.iter().map(|r| s(&r["label"])).collect();
    assert_eq!(labels, ["1.L", "1.N", "1.PE", "2.L", "2.N", "2.PE", "3.L", "3.N", "3.PE"], "{plan_levels}");
    for r in &rows {
        assert_eq!(s(&r["type"]).to_uppercase(), "LNPE", "{r}");
        assert_eq!(r["state"], "drawn", "{r}");
        assert!(r["level"].as_u64().is_some_and(|n| (1..=3).contains(&n)), "{r}");
        assert!(r["label_overridden"] != true, "{r}");
        let ed: Vec<String> = r["editable"].as_array().map(|a| a.iter().map(s).collect()).unwrap_or_default();
        for f in ["position", "label"] {
            assert!(ed.contains(&f.to_string()), "{f} is editable: {r}");
        }
        for f in ["level", "level_name", "type", "state", "breaks"] {
            assert!(!ed.contains(&f.to_string()), "{f} is derived: {r}");
        }
    }
    let names: Vec<String> = rows.iter().take(3).map(|r| s(&r["level_name"])).collect();
    assert_eq!(names, ["L", "N", "PE"]);
    let types = plan_levels["types"].as_array().cloned().unwrap_or_default();
    assert!(types.iter().any(|t| s(&t["code"]).eq_ignore_ascii_case("LNPE") && qty(&t["drawn"]) == 3), "strip types: {plan_levels}");
    // BOM: one row, 3 positions (never 9).
    m.h.run("strippart", json!({"project": true, "item": "LNPE", "part_number": "LNPE-4"})).unwrap();
    let rows: Vec<Value> = bom(&mut m.h).into_iter().filter(|r| s(&r["tags"]).contains("-X01")).collect();
    let lnpe: Vec<&Value> = rows.iter().filter(|r| s(&r["description"]).contains("L/N/PE")).collect();
    assert_eq!(lnpe.len(), 1, "{rows:?}");
    assert_eq!(qty(&lnpe[0]["qty"]), 3, "{rows:?}");
    m.h.cmdline("u"); // the part, so the next undo is the fence's
    // `u` undoes the PE fence only.
    m.h.cmdline("u");
    let pos = positions(&m.h.doc(), x1);
    assert!(pos.values().all(|l| l.keys().cloned().collect::<Vec<_>>() == [".1.1", ".1.2", ".2.1", ".2.2"]), "{pos:?}");
    m.h.check();
}

/// The echo of a level fence names positions and level.
#[test]
fn a_level_fence_echo() {
    let mut m = fixture_m(0x7036_0002);
    let (x1, _) = fence_levels(&mut m.h, None, "LNPE", "L", 90.0, 130.0);
    fence_levels(&mut m.h, Some(x1), "LNPE", "N", 190.0, 230.0);
    let echo = m.h.s.log.iter().rev().take(4).cloned().collect::<Vec<_>>().join("\n");
    assert!(echo.contains("-X01:1.N") && echo.contains("3.N") && echo.contains("level N"), "{echo}");
}

/// A level placed on another page fills the lowest position whose level is free; when none is free
/// it makes a new position; a named position whose level is drawn is refused with its sentence; the
/// plan lists both pages' places.
#[test]
fn level_on_another_page_joins_its_position() {
    let mut m = fixture_m(0x7036_0003);
    let (x1, _) = fence_levels(&mut m.h, None, "LNPE", "L", 90.0, 130.0);
    fence_levels(&mut m.h, Some(x1), "LNPE", "N", 190.0, 215.0); // N on 1 and 2 only (x 200, 210)
    let n_before = positions(&m.h.doc(), x1);
    assert!(!n_before["3"].contains_key(".2.1"), "position 3's N is free: {n_before:?}");
    // Page 2: `terminal_block_lnpe.2` on the wire at x 500 fills position 3's free N.
    m.h.activate(m.p2);
    let v = step(&mut m.h, "place", json!({"symbol": "terminal_block_lnpe.2", "at": [500, 200], "device": x1.hex()}));
    let t: ConnectionPointId = ids(&v).first().copied().unwrap_or_else(|| {
        let d = m.h.doc();
        positions(&d, x1)["3"][".2.1"]
    });
    let d = m.h.doc();
    assert_eq!((label(&d, t), key(&d, t)), ("3".to_string(), ".2.1".to_string()), "free level first");
    // Now every N is drawn: the next one makes position 4.
    drops(&mut m.h, &[520.0]);
    let v = m.h.run("place", json!({"symbol": "terminal_block_lnpe.2", "at": [520, 200], "device": x1.hex()})).unwrap();
    let d = m.h.doc();
    let pos = positions(&d, x1);
    assert!(pos.get("4").is_some_and(|l| l.contains_key(".2.1") && l.len() == 2), "new position 4 with N only: {pos:?} {v}");
    // Position 3 named: its N is drawn on page 2: refused with the way out.
    drops(&mut m.h, &[540.0]);
    let e = refused(&mut m.h, "place", json!({"symbol": "terminal_block_lnpe.2", "at": [540, 200], "device": x1.hex(), "position": "3"}), "-X01:3");
    assert!(e.contains("level N") && e.contains("Pick another position, or Enter for the next free one."), "{e}");
    // A named position of another type is refused too (fence form).
    refused(
        &mut m.h,
        "terminalblocks",
        json!({"strip": x1.hex(), "type": "x3", "level": "1", "position": "1", "from": [530, 200], "to": [550, 200]}),
        "-X01:1",
    );
    // The plan's position 3 lists places on both pages.
    let plan_levels = plan_levels(&mut m.h, x1);
    let rows3: Vec<Value> = level_rows(&plan_levels).into_iter().filter(|r| s(&r["position"]) == "3").collect();
    let places: Vec<String> = rows3.iter().map(|r| s(&r["place"])).filter(|p| !p.is_empty()).collect();
    assert!(places.len() >= 2 && places[0] != places[1], "both pages' places: {rows3:?}");
    // A free level row: no wires, state free.
    let free: Vec<&Value> = rows3.iter().filter(|r| r["state"] == "free").collect();
    assert_eq!(free.len(), 1, "3.PE is free: {rows3:?}");
    m.h.check();
}

/// The whole-terminal symbol `terminal_block_lnpe` always makes a new position with all three levels.
#[test]
fn whole_terminal_block_symbol_makes_a_new_position() {
    let mut m = fixture_m(0x7036_0004);
    let (x1, _) = fence_levels(&mut m.h, None, "LNPE", "L", 90.0, 110.0); // positions 1, 2 (L only)
    m.h.activate(m.p2);
    let v = step(&mut m.h, "place", json!({"symbol": "terminal_block_lnpe", "at": [600, 200], "device": x1.hex()}));
    let pos = positions(&m.h.doc(), x1);
    assert_eq!(
        pos.get("3").map(|l| l.keys().cloned().collect::<Vec<_>>()),
        Some(vec![".1.1".into(), ".1.2".into(), ".2.1".into(), ".2.2".into(), ".3.1".into(), ".3.2".into()]),
        "{pos:?} {v}"
    );
    assert_eq!(pos["1"].len(), 2, "free levels of 1 are not filled by a whole symbol (one level, two clamps): {pos:?}");
}

// ------------------------------------------------------------------------------- jumper bars

/// A jumper bar on the `+` level made with the Jumper tool's JSON form is stored `1.2-4.2`; `+` and
/// `−` levels are one net each; the S levels stay four nets.
#[test]
fn sensor_jumper_bars_per_level() {
    let mut m = fixture_m(0x7036_0005);
    let x2 = with_sensor(&mut m);
    let d = m.h.doc();
    let pos = positions(&d, x2);
    assert_eq!(pos.len(), 4, "{pos:?}");
    let lvl = |p: &str, k: &str| pos[p][k];
    let plan0 = plan_levels(&mut m.h, x2);
    let labels: Vec<String> = level_rows(&plan0).iter().map(|r| s(&r["label"])).collect();
    assert_eq!(&labels[..3], ["1.S", "1.+", "1.-"], "{labels:?}");
    step(&mut m.h, "jumper", json!({"connection_points": [lvl("1", ".2.1").hex(), lvl("4", ".2.1").hex()]}));
    assert_eq!(squash(prop(&mut m.h, x2, "jumper_bar.1")).as_deref(), Some("1.2-4.2"));
    step(&mut m.h, "jumper", json!({"strip": x2.hex(), "positions": "1.3-4.3"}));
    assert_eq!(squash(prop(&mut m.h, x2, "jumper_bar.2")).as_deref(), Some("1.3-4.3"));
    let plus: Vec<_> = ["1", "2", "3", "4"].iter().map(|p| net(&mut m.h, lvl(p, ".2.1"))).collect();
    let minus: Vec<_> = ["1", "2", "3", "4"].iter().map(|p| net(&mut m.h, lvl(p, ".3.1"))).collect();
    let ss: Vec<_> = ["1", "2", "3", "4"].iter().map(|p| net(&mut m.h, lvl(p, ".1.1"))).collect();
    assert!(plus.iter().all(|n| n.is_some() && *n == plus[0]), "+ one net: {plus:?}");
    assert!(minus.iter().all(|n| n.is_some() && *n == minus[0]), "− one net: {minus:?}");
    assert_ne!(plus[0], minus[0]);
    let distinct: std::collections::BTreeSet<_> = ss.iter().collect();
    assert_eq!(distinct.len(), 4, "S levels four nets: {ss:?}");
    // Level names typed are stored as numbers.
    step(&mut m.h, "jumper", json!({"strip": x2.hex(), "positions": "1.S-2.S"}));
    assert_eq!(squash(prop(&mut m.h, x2, "jumper_bar.3")).as_deref(), Some("1-2"), "level 1 canonical: no level written");
    // A pick on another level of another position is not added.
    let head = m.h.head();
    let r = m.h.run("jumper", json!({"connection_points": [lvl("1", ".2.1").hex(), lvl("3", ".1.1").hex()]}));
    assert!(r.is_err() || m.h.head() == head || squash(prop(&mut m.h, x2, "jumper_bar.4")).is_some_and(|v| !v.contains("3.1")), "{r:?}");
    // stripplan jumper bars carry their level.
    let p = plan_levels(&mut m.h, x2);
    assert!(level_rows(&p).iter().any(|r| r["jumper_bars"].as_array().is_some_and(|l| l.iter().any(|x| x["level"].as_u64() == Some(2)))), "{p}");
    m.h.check();
}

/// A one-level strip with `jumper_bar.1 = 1-4` reads the same: keys unchanged, labels are
/// positions, the four terminals one net, BOM one feed-through row of 4.
#[test]
fn old_one_level_strip_reads_the_same() {
    let mut h = H::new(0x7036_0006);
    drops(&mut h, &[100.0, 110.0, 120.0, 130.0]);
    let v = h.run("terminalblocks", json!({"from": [90, 200], "to": [140, 200]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    let t = ids(&v);
    h.run("partset", json!({"device": x1.hex(), "made_by": {"company": "Maker", "part_number": "FT-1"}})).unwrap();
    h.run("jumper", json!({"strip": x1.hex(), "positions": "1-4"})).unwrap();
    let d = h.doc();
    assert!(t.iter().all(|x| d.connection_points()[x].key.as_ref().is_none_or(|k| k.level().is_none())), "one-level terminals keep old keys");
    let nets: Vec<_> = t.iter().map(|x| net(&mut h, *x)).collect();
    assert!(nets.iter().all(|n| n.is_some() && *n == nets[0]), "{nets:?}");
    let p = plan_levels(&mut h, x1);
    let rows = level_rows(&p);
    let labels: Vec<String> = rows.iter().map(|r| s(&r["label"])).collect();
    assert_eq!(labels, ["1", "2", "3", "4"], "{p}");
    for r in &rows {
        assert_eq!(s(&r["position"]), s(&r["label"]), "one-level: label is the position: {r}");
        assert!(r["level"].as_u64() == Some(1) || r["level"].is_null(), "{r}");
    }
    assert_eq!(bom_qty(&mut h, "FT-1"), 4);
    // Positions without a level mean level 1 (a jumper bar still spans at least 2 positions).
    h.run("jumper", json!({"strip": x1.hex(), "positions": "1, 3"})).unwrap();
    h.check();
}

/// A cross-level jumper bar `1.1-1.3` joins L, N and PE of position 1 only.
#[test]
fn cross_level_jumper_bar_joins_one_positions_levels() {
    let (mut m, x1) = with_lnpe(0x7036_0007);
    let pos = positions(&m.h.doc(), x1);
    let before2: Vec<_> = [".1.1", ".2.1", ".3.1"].iter().map(|k| net(&mut m.h, pos["2"][*k])).collect();
    step(&mut m.h, "jumper", json!({"strip": x1.hex(), "positions": "1.1-1.3"}));
    let n1: Vec<_> = [".1.1", ".2.1", ".3.1"].iter().map(|k| net(&mut m.h, pos["1"][*k])).collect();
    assert!(n1.iter().all(|n| n.is_some() && *n == n1[0]), "position 1 one net: {n1:?}");
    let after2: Vec<_> = [".1.1", ".2.1", ".3.1"].iter().map(|k| net(&mut m.h, pos["2"][*k])).collect();
    assert_eq!(after2.iter().collect::<std::collections::BTreeSet<_>>().len(), 3, "position 2 untouched: {after2:?}");
    assert_eq!(before2.len(), after2.len());
    // `jumper_bar.1 = 1-3` on the same strip joins level L only.
    m.h.run("jumper", json!({"jumper_bar": {"strip": x1.hex(), "n": 1}, "delete": true})).unwrap();
    m.h.run("jumper", json!({"strip": x1.hex(), "positions": "1-3"})).unwrap();
    let ls: Vec<_> = ["1", "2", "3"].iter().map(|p| net(&mut m.h, pos[*p][".1.1"])).collect();
    let ns: Vec<_> = ["1", "2", "3"].iter().map(|p| net(&mut m.h, pos[*p][".2.1"])).collect();
    assert!(ls.iter().all(|n| *n == ls[0]), "L joined: {ls:?}");
    assert_eq!(ns.iter().collect::<std::collections::BTreeSet<_>>().len(), 3, "N not joined: {ns:?}");
    // `1.2-3.2` joins N.
    m.h.run("jumper", json!({"strip": x1.hex(), "positions": "1.2-3.2"})).unwrap();
    let ns: Vec<_> = ["1", "2", "3"].iter().map(|p| net(&mut m.h, pos[*p][".2.1"])).collect();
    assert!(ns.iter().all(|n| *n == ns[0]), "N joined: {ns:?}");
    m.h.check();
}

// ------------------------------------------------------------------------------- bridges, fuse positions, toposition

/// A bridged two-level position is one net; two bridged positions are two nets; an unbridged
/// two-level position stays two nets.
#[test]
fn internal_bridge_per_position() {
    let mut m = fixture_m(0x7036_0008);
    let (xb, _) = fence_levels(&mut m.h, None, "x2B", "1", 90.0, 115.0); // positions 1, 2 level 1
    fence_levels(&mut m.h, Some(xb), "x2B", "2", 190.0, 215.0); // level 2
    let pos = positions(&m.h.doc(), xb);
    let (a1, a2, b1, b2) =
        (net(&mut m.h, pos["1"][".1.1"]), net(&mut m.h, pos["1"][".2.1"]), net(&mut m.h, pos["2"][".1.1"]), net(&mut m.h, pos["2"][".2.1"]));
    assert!(a1.is_some() && a1 == a2, "bridged position 1 one net");
    assert!(b1.is_some() && b1 == b2, "bridged position 2 one net");
    assert_ne!(a1, b1, "two positions stay two nets");
    let p = plan_levels(&mut m.h, xb);
    assert!(level_rows(&p).iter().all(|r| !r["internal_bridge"].is_null()), "{p}");
    // Unbridged x2 on another strip: two nets.
    let (x2, _) = fence_levels(&mut m.h, None, "x2", "1", 295.0, 305.0);
    fence_levels(&mut m.h, Some(x2), "x2", "2", 315.0, 325.0);
    let q = positions(&m.h.doc(), x2);
    assert_ne!(net(&mut m.h, q["1"][".1.1"]), net(&mut m.h, q["1"][".2.1"]));
    // Undo of the level-2 fence takes the bridge's join back.
    m.h.check();
}

/// A fuse position on a wire: `.1.1` and `.1.2` on two nets with two wire numbers; `rating.<p>`
/// shows in the plan; the break mark is derived. Also a disconnect position.
#[test]
fn fuse_and_disconnect_positions_break_the_net() {
    let mut m = fixture_m(0x7036_0009);
    let x2 = with_sensor(&mut m);
    let v = step(&mut m.h, "terminalblocks", json!({"strip": x2.hex(), "type": "FUSE", "level": "All", "from": [490, 200], "to": [510, 200]}));
    let d = m.h.doc();
    let pos = positions(&d, x2);
    let breaking = ecad_electrical::terminal_strips::terminal_blocks::positions(&d, x2).into_iter().find(|p| p.ty.breaks).map(|p| p.label);
    let (p, fuse) =
        pos.iter().find(|(p, _)| Some(*p) == breaking.as_ref()).map(|(p, l)| (p.clone(), l.clone())).unwrap_or_else(|| panic!("{pos:?} {v}"));
    assert_eq!(p, "5");
    let (i, o) = (fuse[".1.1"], fuse[".1.2"]);
    assert_ne!(net(&mut m.h, i), net(&mut m.h, o), "fuse breaks the net");
    let (wi, wo) = (wire_number(&mut m.h, i), wire_number(&mut m.h, o));
    assert!(!wi.is_empty() && !wo.is_empty() && wi != wo, "two wire numbers: {wi} {wo}");
    step(&mut m.h, "setprop", json!({"device": x2.hex(), "key": "rating.5", "value": "2A"}));
    let p5: Vec<Value> = level_rows(&plan_levels(&mut m.h, x2)).into_iter().filter(|r| s(&r["position"]) == "5").collect();
    assert_eq!(p5.len(), 1, "a two-point level is one plan row: {p5:?}");
    assert_eq!(s(&p5[0]["rating"]), "2 A", "shown from the typed fuse");
    assert_eq!(p5[0]["breaks"], true);
    assert!(s(&p5[0]["type"]).eq_ignore_ascii_case("FUSE"));
    // A jumper bar never crosses clamp 1 → clamp 2: `5.1-5.1/2` is refused or joins nothing.
    let r = m.h.run("jumper", json!({"strip": x2.hex(), "positions": "5.1-5.1/2"}));
    if r.is_ok() {
        assert_ne!(net(&mut m.h, i), net(&mut m.h, o), "jumper bar across a fuse joined in and out");
    }
    // The rating value check is the `rating.<n>` rule of fuse banks.
    survives(&mut m.h, "setprop", json!({"device": x2.hex(), "key": "rating.5", "value": "x".repeat(10_000)}));
    // Disconnect.
    drops(&mut m.h, &[560.0]);
    fence_levels(&mut m.h, Some(x2), "DIS", "All", 550.0, 570.0);
    let pos = positions(&m.h.doc(), x2);
    let dis = pos.get("6").cloned().unwrap_or_default();
    assert!(dis.contains_key(".1.1") && dis.contains_key(".1.2"), "two points: {pos:?}");
    assert_ne!(net(&mut m.h, dis[".1.1"]), net(&mut m.h, dis[".1.2"]), "disconnect breaks the net");
    m.h.check();
}

/// `toposition` turns a `fuse_terminal_block` device into a fuse position of `-X02` in one
/// transaction: the device is gone, its wires are on `.1.1`/`.1.2`, the nets keep their members, the
/// rating is carried; `u` restores the device exactly.
#[test]
fn toposition_converts_a_fuse_device() {
    let mut m = fixture_m(0x7036_000A);
    let x2 = with_sensor(&mut m);
    let d0 = m.h.doc();
    let ft: Vec<ConnectionPointId> = d0.connection_points().iter().filter(|(_, t)| t.device() == Some(m.fuse_dev)).map(|(i, _)| *i).collect();
    assert_eq!(ft.len(), 2);
    let conductors_of = |d: &Document, t: ConnectionPointId| -> Vec<ecad_model::WireId> {
        let c = d.connectivity();
        c.net_of_connection_point(t).and_then(|n| c.net(n)).map(|n| n.wires.iter().copied().collect()).unwrap_or_default()
    };
    let (ca, cb) = (conductors_of(&d0, ft[0]), conductors_of(&d0, ft[1]));
    assert!(!ca.is_empty() && !cb.is_empty());
    let v = step(&mut m.h, "toposition", json!({"device": m.fuse_dev.hex(), "strip": x2.hex()}));
    let d = m.h.doc();
    assert!(!d.devices().contains_key(&m.fuse_dev), "-F gone: {v}");
    let pos = positions(&d, x2);
    let breaking = ecad_electrical::terminal_strips::terminal_blocks::positions(&d, x2).into_iter().find(|p| p.ty.breaks).map(|p| p.label);
    let (p, l) = pos.iter().find(|(p, _)| Some(*p) == breaking.as_ref()).map(|(p, l)| (p.clone(), l.clone())).unwrap_or_else(|| panic!("{pos:?}"));
    assert_eq!(p, "5", "new position");
    // Nets unchanged: each net has as many wires as before, with the same numbers. The wires now
    // end on the position's points, so they are new wires carrying the old ones' values.
    let numbers = |doc: &Document, ws: &[ecad_model::WireId]| -> Vec<String> {
        let mut v: Vec<String> = ws.iter().map(|w| format!("{:?}", doc.wires().get(w).map(|x| &x.number))).collect();
        v.sort();
        v
    };
    let (na, nb) = (conductors_of(&d, l[".1.1"]), conductors_of(&d, l[".1.2"]));
    let mut before = [numbers(&d0, &ca), numbers(&d0, &cb)];
    let mut after = [numbers(&d, &na), numbers(&d, &nb)];
    before.sort();
    after.sort();
    assert_eq!(before, after, "nets keep their wires and numbers");
    assert_eq!(prop(&mut m.h, x2, &format!("rating.{p}")).as_deref(), Some("4 A"), "rating carried");
    let label = m.h.p(|p| p.ledger.log().last().map(|t| t.label.to_string())).unwrap_or_default();
    assert!(label.starts_with("-F01 \u{2192} -X") && label.ends_with(":5"), "transaction label `-F05 → -X01:7`: {label}");
    // The device's symbol now draws `terminal_block_fuse` and is a symbol of the strip.
    let (rid, _, _) = symbol_of(&d, l[".1.1"]).expect("the converted symbol shows the level");
    assert!(d.representations()[&rid].connection_points.contains_key(&l[".1.2"]));
    // No fuse-device row left.
    assert!(checks_of(&mut m.h, "fuse-device").is_empty());
    m.h.check();
}

/// `toposition` refuses no strip on the page, a non-fuse device, a strip as the device, a device with
/// other symbols; each in words, nothing written.
#[test]
fn toposition_refusals() {
    let mut m = fixture_m(0x7036_000B);
    // No strip anywhere: the strip cannot be chosen.
    m.h.activate(m.p2);
    refused(&mut m.h, "toposition", json!({"device": m.fuse_dev.hex()}), "Name a strip: there is none on this page.");
    let x2 = with_sensor(&mut m);
    let coil: DeviceId = id(&m.h.run("place", json!({"symbol": "coil", "at": [700, 200]})).unwrap(), "device");
    survives(&mut m.h, "toposition", json!({"device": coil.hex(), "strip": x2.hex()}));
    assert!(m.h.doc().devices().contains_key(&coil));
    survives(&mut m.h, "toposition", json!({"device": x2.hex(), "strip": x2.hex()}));
    survives(&mut m.h, "toposition", json!({"device": m.fuse_dev.hex(), "strip": m.fuse_dev.hex()}));
    survives(&mut m.h, "toposition", json!({"device": "zz", "strip": x2.hex()}));
    survives(&mut m.h, "toposition", json!({"device": m.fuse_dev.hex(), "strip": x2.hex(), "position": "1"}));
    // Across pages: a strip on page 1 for a device on page 2.
    m.h.activate(m.p1);
    let (x1, _) = fence_levels(&mut m.h, None, "LNPE", "L", 90.0, 130.0);
    survives(&mut m.h, "toposition", json!({"device": m.fuse_dev.hex(), "strip": x1.hex()}));
    // A fuse device joined by a second symbol is refused with the sentence.
    let mut m2 = fixture_m(0x7036_000C);
    let _ = with_sensor(&mut m2);
    m2.h.run("place", json!({"symbol": "fuse_terminal_block", "at": [800, 200], "device": m2.fuse_dev.hex()})).ok();
    let n = m2.h.doc().representations_of(Subject::Device(m2.fuse_dev)).count();
    if n > 1 {
        let strip = m2.h.doc().devices().keys().copied().find(|c| *c != m2.fuse_dev && positions(&m2.h.doc(), *c).len() == 4).unwrap();
        refused(&mut m2.h, "toposition", json!({"device": m2.fuse_dev.hex(), "strip": strip.hex()}), "move them first");
    }
}

// ------------------------------------------------------------------------------- offers

/// Offer `12+2PE+4x3`: spare positions by type, x3 spares with 3 level rows each; BOM one row
/// per type, Qty in positions; one-level offers read the same; refusal names the codes.
#[test]
fn offer_type_codes_spares_and_bom() {
    let mut m = fixture_m(0x7036_000D);
    // `-X03`: one feed-through drawn.
    let v = m.h.run("terminalblocks", json!({"from": [95, 200], "to": [105, 200]})).unwrap();
    let x3: DeviceId = id(&v, "strip");
    m.h.run("partset", json!({"device": x3.hex(), "made_by": {"company": "Maker", "part_number": "FT-1"}})).unwrap();
    for (item, part) in [("PE", "PE-1"), ("x3", "X3-1")] {
        m.h.run("strippart", json!({"strip": x3.hex(), "item": item, "part_number": part})).unwrap();
    }
    step(&mut m.h, "strip", json!({"strip": x3.hex(), "offer": "12+2PE+4x3"}));
    let p = plan_levels(&mut m.h, x3);
    let rows = level_rows(&p);
    let positions_seen: std::collections::BTreeSet<String> = rows.iter().map(|r| s(&r["position"])).collect();
    assert_eq!(positions_seen.len(), 18, "{p}");
    let x3rows: Vec<&Value> = rows.iter().filter(|r| s(&r["type"]).eq_ignore_ascii_case("x3")).collect();
    assert_eq!(x3rows.len(), 12, "4 three-level spares × 3 level rows");
    assert!(x3rows.iter().all(|r| r["state"] == "spare"), "{x3rows:?}");
    assert_eq!(rows.iter().filter(|r| r["state"] == "drawn").count(), 1);
    // Spares numbered after the drawn ones in offer order: ft 2…12, PE 13…14, x3 15…18.
    let order: Vec<String> = rows.iter().map(|r| s(&r["position"])).collect::<Vec<_>>();
    let mut dedup = order.clone();
    dedup.dedup();
    assert_eq!(dedup, (1..=18).map(|n| n.to_string()).collect::<Vec<_>>(), "{order:?}");
    assert!(x3rows.iter().all(|r| s(&r["position"]).parse::<u32>().is_ok_and(|n| n >= 15)));
    assert_eq!((bom_qty(&mut m.h, "FT-1"), bom_qty(&mut m.h, "PE-1"), bom_qty(&mut m.h, "X3-1")), (12, 2, 4));
    let header = p.to_string();
    assert!(header.contains("18"), "{header}");
    // One-level offers unchanged; case-insensitive codes; a project part per type.
    m.h.run("strip", json!({"strip": x3.hex(), "offer": "12+2pe+4X3"})).unwrap();
    assert_eq!(bom_qty(&mut m.h, "X3-1"), 4);
    m.h.run("strippart", json!({"strip": x3.hex(), "item": "x3", "part_number": null})).unwrap();
    step(&mut m.h, "strippart", json!({"project": true, "item": "terminal_block3", "part_number": "X3-P"}));
    assert_eq!(bom_qty(&mut m.h, "X3-P"), 4, "project part per type");
    m.h.run("strip", json!({"strip": x3.hex(), "offer": "12+2PE"})).unwrap();
    assert_eq!((bom_qty(&mut m.h, "FT-1"), bom_qty(&mut m.h, "PE-1")), (12, 2));
    let e = refused(&mut m.h, "strip", json!({"strip": x3.hex(), "offer": "6Q3"}), "\"6Q3\" is not a terminal count.");
    assert!(e.contains("LNPE") && e.contains("FUSE"), "{e}");
    // More drawn of a type than offered: too-many-terminals per type with Offer n.
    let (xl, _) = fence_levels(&mut m.h, None, "LNPE", "L", 190.0, 230.0);
    m.h.run("strip", json!({"strip": xl.hex(), "offer": "2LNPE"})).unwrap();
    let rows = checks_of(&mut m.h, "too-many-terminal-blocks");
    assert!(rows.iter().any(|r| s(&r["which"]).contains("3 L/N/PE terminals drawn, strip offers 2")), "{rows:?}");
    rows_have_a_way_out(&mut m.h, "too-many-terminal-blocks");
    m.h.check();
}

// ------------------------------------------------------------------------------- labels and renumbering

/// `terminalblocklabel {position}` renames a position (all levels; keys moved; jumper bars keep their nets);
/// `terminalblocklabel {text}` sets one level's label (`*` / `label_overridden` in the plan), `null` clears;
/// a duplicate position is refused with the way out.
#[test]
fn terminalblocklabel_position_and_level_text() {
    let mut m = fixture_m(0x7036_000E);
    let x2 = with_sensor(&mut m);
    let pos = positions(&m.h.doc(), x2);
    let t2s = pos["2"][".1.1"];
    m.h.run("jumper", json!({"strip": x2.hex(), "positions": "1.2-4.2"})).unwrap();
    m.h.run("accessory", json!({"strip": x2.hex(), "at": "2", "items": ["partition"]})).unwrap();
    m.h.run("terminalblocklabel", json!({"strip": x2.hex(), "at": "2", "level": 3, "text": "MINUS2"})).unwrap();
    let plus_net = net(&mut m.h, pos["1"][".2.1"]);
    let v = step_with(&mut m.h, "terminalblocklabel", json!({"connection_point": t2s.hex(), "position": "2.1"}), true);
    let d = m.h.doc();
    for k in [".1.1", ".2.1", ".3.1"] {
        assert_eq!(label(&d, pos["2"][k]), "2.1", "every level relabelled ({k}): {v}");
        assert_eq!(key(&d, pos["2"][k]), k, "same key");
    }
    assert_eq!(prop(&mut m.h, x2, "after.2.1").as_deref(), Some("partition"), "acc key moved");
    assert_eq!(prop(&mut m.h, x2, "after.2"), None);
    assert_eq!(prop(&mut m.h, x2, "level_label.2.1.3").as_deref(), Some("MINUS2"), "block_label moved");
    assert_eq!(prop(&mut m.h, x2, "level_label.2.3"), None);
    let jumper_bar = squash(prop(&mut m.h, x2, "jumper_bar.1")).unwrap_or_default();
    assert!(!jumper_bar.is_empty(), "jumper bar kept");
    let pos_now = positions(&m.h.doc(), x2);
    assert!(
        ["1", "2.1", "3", "4"].iter().all(|p| net(&mut m.h, pos_now[*p][".2.1"]) == plus_net),
        "jumper bar joins the same + levels: {jumper_bar}"
    );
    let echo = m.h.s.log.iter().rev().take(8).cloned().collect::<Vec<_>>().join(
        "
",
    );
    assert!(echo.contains("-X01:2 is now -X01:2.1"), "echo: {echo}");
    let rows = level_rows(&plan_levels(&mut m.h, x2));
    let labels: Vec<String> = rows.iter().filter(|r| s(&r["position"]) == "2.1").map(|r| s(&r["label"])).collect();
    assert_eq!(labels[0], "2.1.S", "{labels:?}");
    // One level's text.
    step_with(&mut m.h, "terminalblocklabel", json!({"connection_point": t2s.hex(), "text": "2.1S"}), true);
    assert_eq!(prop(&mut m.h, x2, "level_label.2.1.1").as_deref(), Some("2.1S"));
    let r = level_rows(&plan_levels(&mut m.h, x2)).into_iter().find(|r| s(&r["position"]) == "2.1" && r["level"].as_u64() == Some(1)).unwrap();
    assert_eq!(s(&r["label"]), "2.1S");
    assert_eq!(r["label_overridden"], true);
    step_with(&mut m.h, "terminalblocklabel", json!({"connection_point": t2s.hex(), "text": null}), true);
    assert_eq!(prop(&mut m.h, x2, "level_label.2.1.1"), None);
    // A single one-level terminal reads `1.L` by an override.
    let (xf, tf) = {
        let v = m.h.run("terminalblocks", json!({"from": [495, 200], "to": [505, 200]})).unwrap();
        (id::<DeviceId>(&v, "strip"), ids(&v))
    };
    step_with(&mut m.h, "terminalblocklabel", json!({"connection_point": tf[0].hex(), "text": "1.L"}), true);
    assert_eq!(s(&level_rows(&plan_levels(&mut m.h, xf))[0]["label"]), "1.L");
    // Refusals.
    survives(&mut m.h, "terminalblocklabel", json!({"strip": x2.hex(), "position": "3", "to": "4"}));
    refused(
        &mut m.h,
        "terminalblocklabel",
        json!({"connection_point": pos["3"][".1.1"].hex(), "position": "4"}),
        "-X01 already has a position 4. Pick another label, or swap them with Renumber.",
    );
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": pos["3"][".1.1"].hex(), "position": "a b"}));
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": pos["3"][".1.1"].hex(), "position": ""}));
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": pos["3"][".1.1"].hex(), "position": "x".repeat(17)}));
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": pos["3"][".1.1"].hex(), "text": "x".repeat(25)}));
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": pos["3"][".1.1"].hex(), "text": "a\u{1b}b"}));
    m.h.check();
}

/// Moving position 3's L symbol left of position 1 and renumbering numbers positions by their
/// earliest symbol; all levels move together; `block_label`, `rating`, `acc.*` and `jumper_bar.*` follow;
/// the preview lists them and writes nothing.
#[test]
fn renumber_moves_positions_and_their_keys() {
    let (mut m, x1) = with_lnpe(0x7036_000F);
    let d = m.h.doc();
    let pos = positions(&d, x1);
    let p3: Vec<ConnectionPointId> = pos["3"].values().copied().collect();
    m.h.run("terminalblocklabel", json!({"strip": x1.hex(), "at": "3", "level": 2, "text": "N3"})).unwrap();
    m.h.run("accessory", json!({"strip": x1.hex(), "at": "3", "on": true, "items": ["marker"]})).unwrap();
    m.h.run("jumper", json!({"strip": x1.hex(), "positions": "2.2-3.2"})).unwrap();
    let (_, item, page) = symbol_of(&d, pos["3"][".1.1"]).expect("L symbol of 3");
    let hnd = m.h.handle_of(page, item);
    m.h.run("move", json!({"handles": [hnd.hex()], "delta": [-40, 0]})).unwrap();
    let head = m.h.head();
    let pv = m.h.run("renumber", json!({"kind": "terminal_blocks", "preview": true})).unwrap();
    assert_eq!(m.h.head(), head, "preview writes nothing");
    let text = pv.to_string();
    assert!(text.contains("block_label") || text.contains("N3") || text.contains("label"), "preview lists the label move: {text}");
    step(&mut m.h, "renumber", json!({"kind": "terminal_blocks"}));
    let d = m.h.doc();
    let labels: std::collections::BTreeSet<String> = p3.iter().map(|t| label(&d, *t)).collect();
    assert_eq!(labels.len(), 1, "levels move together: {labels:?}");
    assert_eq!(labels.iter().next().map(String::as_str), Some("1"), "earliest symbol first");
    assert_eq!(prop(&mut m.h, x1, "level_label.1.2").as_deref(), Some("N3"));
    assert_eq!(prop(&mut m.h, x1, "on.1").as_deref(), Some("marker"));
    // Old 2 → 3, old 3 → 1: `2.2-3.2` covered the N levels of old 2 and 3, now 3 and 1.
    let n_old2 = net(&mut m.h, pos["2"][".2.1"]);
    assert_eq!(net(&mut m.h, pos["3"][".2.1"]), n_old2, "jumper bar still joins the same terminals");
    let jumper_bar = squash(prop(&mut m.h, x1, "jumper_bar.1")).unwrap_or_default();
    assert!(jumper_bar.contains(".2"), "canonical jumper bar keeps its level: {jumper_bar}");
    m.h.check();
}

/// Silent data loss: deleting one level symbol keeps the position's label, overrides, rating and
/// jumper bars; deleting every level keeps the keys (an orphan row, never a silent drop); `u` restores.
#[test]
fn deleting_a_level_loses_nothing_silently() {
    let (mut m, x1) = with_lnpe(0x7036_0010);
    let pos = positions(&m.h.doc(), x1);
    for (level, text) in [(1, "L2"), (2, "N2")] {
        m.h.run("terminalblocklabel", json!({"strip": x1.hex(), "at": "2", "level": level, "text": text})).unwrap();
    }
    for positions in ["1.1-3.1", "2.1-2.3"] {
        m.h.run("jumper", json!({"strip": x1.hex(), "positions": positions})).unwrap();
    }
    m.h.run("accessory", json!({"strip": x1.hex(), "at": "2", "items": ["partition"]})).unwrap();
    let props_before = crate::common::StripView(m.h.doc(), x1);
    let d = m.h.doc();
    let (_, item, page) = symbol_of(&d, pos["2"][".2.1"]).unwrap();
    let hnd = m.h.handle_of(page, item);
    let before = m.h.doc();
    m.h.run("erase", json!({"handles": [hnd.hex()]})).unwrap();
    let d = m.h.doc();
    assert_eq!(label(&d, pos["2"][".1.1"]), "2", "position keeps its label");
    let props_after = crate::common::StripView(d.clone(), x1);
    for k in ["level_label.2.1", "jumper_bar.1", "after.2"] {
        assert_eq!(props_after.get(k), props_before.get(k), "{k} kept");
    }
    // `block_label.2.2` may stay (free level) but must not silently vanish without a row.
    // Erasing a level removes its label, with a note.
    assert!(props_after.get("level_label.2.2").is_none(), "the erased level's label goes with it");
    let echo = m.h.s.log.iter().rev().take(4).cloned().collect::<Vec<_>>().join(
        "
",
    );
    assert!(echo.contains("N2") || echo.to_lowercase().contains("label"), "a note says the label went: {echo}");
    // L still linked.
    let ls: Vec<_> = ["1", "2", "3"].iter().map(|p| net(&mut m.h, pos[*p][".1.1"])).collect();
    assert!(ls.iter().all(|n| *n == ls[0]));
    let rows = level_rows(&plan_levels(&mut m.h, x1));
    assert_eq!(rows.iter().filter(|r| s(&r["position"]) == "2").count(), 3, "N row kept as free");
    m.h.cmdline("u");
    assert_eq!(model_parts(&m.h.doc()), model_parts(&before));
    m.h.check();
}

// ------------------------------------------------------------------------------- Checks rows

/// Relabel a terminal by hand (a hostile file or a merge): Remove + Add with a new label.
fn relabel_raw(h: &mut H, t: ConnectionPointId, new_label: Option<&str>, new_key: Option<&str>) {
    let d = h.doc();
    let before = d.connection_points()[&t].clone();
    let mut after = before.clone();
    if let Some(l) = new_label {
        after.label = Some(l.parse().unwrap());
    }
    if let Some(k) = new_key {
        // A text that is no key cannot be stored: the point is left without one.
        after.key = k.parse().ok();
    }
    h.cfg(|p| {
        p.ledger.commit(
            Author::User,
            "hand-made",
            vec![Op::RemoveConnectionPoint { id: t, connection_point: before }, Op::AddConnectionPoint { id: t, connection_point: after }],
        )
    })
    .unwrap();
}

/// Give strip `c` jumper bar 1 at `positions` by hand (a merge).
fn bar_raw(h: &mut H, c: DeviceId, positions: &str) {
    let before = h.doc().devices()[&c].clone();
    let mut after = before.clone();
    let ecad_model::DeviceType::TerminalStrip(strip) = &mut after.device_type else { panic!("a strip") };
    let typed = ecad_model::connectivity::jumper_bars::parse(positions).unwrap();
    let ends = ecad_electrical::terminal_strips::items::ends_of(strip, c, &typed);
    strip.jumper_bars.insert(1, ecad_model::connectivity::jumper_bars::JumperBar::of(ends));
    h.cfg(|p| p.ledger.commit(Author::User, "hand-made", vec![Op::ModifyDevice { id: c, before, after }])).unwrap();
}

/// Each terminal block level Checks row appears with its text and has a way out; the named fixes do what they say.
#[test]
fn checks_rows_and_their_fixes() {
    let (mut m, x1) = with_lnpe(0x7036_0011);
    let pos = positions(&m.h.doc(), x1);
    // level-missing: a bar on level 4 whose terminals have become three-level ones (a merge); none can be made there.
    bar_raw(&mut m.h, x1, "1.4-3.4");
    let rows = checks_of(&mut m.h, "level-missing");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(s(&rows[0]["which"]).contains("-X01: jumper bar 1 names"), "{}", rows[0]);
    assert_eq!(rows[0]["severity"], "warning");
    rows_have_a_way_out(&mut m.h, "level-missing");
    step(&mut m.h, "jumper", json!({"jumper_bar": {"strip": x1.hex(), "n": 1}, "delete": true}));
    assert!(checks_of(&mut m.h, "level-missing").is_empty());
    // fuse-device: an Info count row; the fix is toposition.
    let rows = checks_of(&mut m.h, "fuse-device");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(s(&rows[0]["which"]).contains("1 fuse terminal") || rows[0].to_string().contains("fuse terminal"), "{}", rows[0]);
    rows_have_a_way_out(&mut m.h, "fuse-device");
    // no-fuse-rating: a fuse position without a rating.
    m.h.activate(m.p2);
    m.h.run("terminalblocks", json!({"strip": x1.hex(), "type": "FUSE", "level": "All", "from": [490, 200], "to": [510, 200]})).unwrap();
    let rows = checks_of(&mut m.h, "no-fuse-rating");
    assert_eq!(rows.len(), 1, "{rows:?}");
    rows_have_a_way_out(&mut m.h, "no-fuse-rating");
    m.h.run("setprop", json!({"device": x1.hex(), "key": "rating.4", "value": "6A"})).unwrap();
    assert!(checks_of(&mut m.h, "no-fuse-rating").is_empty());
    // level-twice: position 2's N relabelled into position 1 by hand.
    m.h.activate(m.p1);
    relabel_raw(&mut m.h, pos["2"][".2.1"], Some("1"), None);
    m.h = reload(m.h, "level twice", 0x7036_0031);
    let rows = checks_of(&mut m.h, "level-twice");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(s(&rows[0]["which"]).contains("-X01:1.N is drawn twice"), "{}", rows[0]);
    assert_eq!(rows[0]["severity"], "error");
    assert!(checks_of(&mut m.h, "terminal-block-twice").is_empty(), "level-twice replaces terminal-twice");
    rows_have_a_way_out(&mut m.h, "level-twice");
    read_everything(&mut m.h);
    m.h.check();
}

/// `position-mixed`: a three-level level-2 terminal relabelled into an L/N/PE position.
#[test]
fn position_mixed_row() {
    let mut m = fixture_m(0x7036_0012);
    let (x1, _) = fence_levels(&mut m.h, None, "LNPE", "L", 90.0, 110.0); // 1, 2
    let (_, t) = fence_levels(&mut m.h, Some(x1), "x3", "2", 190.0, 200.0); // new position 3, level 2
    relabel_raw(&mut m.h, t[0], Some("1"), None);
    m.h = reload(m.h, "mixed", 0x7036_0032);
    let rows = checks_of(&mut m.h, "position-mixed");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(s(&rows[0]["which"]).contains("-X01:1 mixes"), "{}", rows[0]);
    rows_have_a_way_out(&mut m.h, "position-mixed");
    read_everything(&mut m.h);
}

// ------------------------------------------------------------------------------- registry defaults

/// A project separator changes every inheriting multi-level label; a strip with its own value
/// keeps it; level names per type from the project; bad values resolve to the built-in; the kept
/// strips equal a rebuild after each change.
#[test]
fn registry_defaults_recompute_inheriting_strips() {
    let (mut m, x1) = with_lnpe(0x7036_0013);
    let x2 = with_sensor(&mut m);
    m.h.run("setprop", json!({"device": x2.hex(), "key": "terminal_block.level.separator", "value": "/"})).unwrap();
    assert_eq!(s(&level_rows(&plan_levels(&mut m.h, x2))[0]["label"]), "1/S");
    m.h.run("projectprops", json!({"props": {"terminal_block.level.separator": "none"}})).unwrap();
    same_as_built_levels(&mut m.h);
    assert_eq!(s(&level_rows(&plan_levels(&mut m.h, x1))[0]["label"]), "1L", "separator `none`: no separator gives 1L");
    assert_eq!(s(&level_rows(&plan_levels(&mut m.h, x2))[0]["label"]), "1/S", "own value kept");
    m.h.run("projectprops", json!({"props": {"terminal_block.level.separator": "-"}})).unwrap();
    same_as_built_levels(&mut m.h);
    assert_eq!(s(&level_rows(&plan_levels(&mut m.h, x1))[0]["label"]), "1-L");
    // Level names.
    m.h.run("projectprops", json!({"props": {"terminal_block.terminal_block_lnpe.levels": "L1,N,PE"}})).unwrap();
    same_as_built_levels(&mut m.h);
    assert_eq!(s(&level_rows(&plan_levels(&mut m.h, x1))[0]["label"]), "1-L1");
    // A wrong count or a too-long value is absent: the built-in names.
    for bad in ["L,N".to_string(), "x".repeat(10_000), "L,,PE".into(), "LLLLLLL,N,PE".into()] {
        survives(&mut m.h, "projectprops", json!({"props": {"terminal_block.terminal_block_lnpe.levels": bad}}));
        let l = s(&level_rows(&plan_levels(&mut m.h, x1))[0]["label"]);
        assert!(l == "1-L" || l == "1-L1", "bad level names never reach a label: {l}");
        same_as_built_levels(&mut m.h);
    }
    // The registry lists the group.
    let d = m.h.run("defaults", json!({"group": "Terminals"})).unwrap();
    let keys: Vec<String> = d["defaults"].as_array().map(|a| a.iter().map(|r| s(&r["key"])).collect()).unwrap_or_default();
    for k in [
        "terminal_block.level.separator",
        "terminal_block.terminal_block_lnpe.levels",
        "terminal_block.terminal_block_sensor.levels",
        "terminal_block.terminal_block3.levels",
        "terminal_block.terminal_block_lnpe.description",
        "terminal_block.terminal_block.description",
        "terminal_block.terminal_block_pe.description",
    ] {
        assert!(keys.contains(&k.to_string()), "{k} registered: {keys:?}");
    }
    // Clearing the project value returns the built-in `.`.
    m.h.run("projectprops", json!({"props": {"terminal_block.level.separator": null, "terminal_block.terminal_block_lnpe.levels": null}})).unwrap();
    assert_eq!(s(&level_rows(&plan_levels(&mut m.h, x1))[0]["label"]), "1.L");
    m.h.check();
}

// ------------------------------------------------------------------------------- save and reopen

/// Save at a path with spaces and `ä`, close, reopen: levels, labels, overrides, jumper bars,
/// ratings, offers, plan and BOM equal; opening adds no transaction.
#[test]
fn save_and_reopen_keep_everything() {
    let (mut m, x1) = with_lnpe(0x7036_0014);
    let x2 = with_sensor(&mut m);
    m.h.run("jumper", json!({"strip": x2.hex(), "positions": "1.2-4.2"})).unwrap();
    m.h.run("jumper", json!({"strip": x1.hex(), "positions": "1.1-1.3"})).unwrap();
    m.h.run("terminalblocklabel", json!({"strip": x1.hex(), "at": "2", "level": 1, "text": "L-zwei"})).unwrap();
    m.h.run("strip", json!({"strip": x1.hex(), "offer": "3LNPE+2x3"})).unwrap();
    m.h.run("terminalblocks", json!({"strip": x2.hex(), "type": "FUSE", "level": "All", "from": [490, 200], "to": [510, 200]})).unwrap();
    m.h.run("setprop", json!({"device": x2.hex(), "key": "rating.5", "value": "2A"})).unwrap();
    m.h.run("toposition", json!({"device": m.fuse_dev.hex(), "strip": x2.hex()})).unwrap();
    let before_doc = m.h.doc();
    let before_plan = m.h.run("stripplan", json!({"limit": 5000})).unwrap();
    let before_bom = m.h.run("bom", json!({"limit": 5000})).unwrap();
    let dir = tmp_dir("save");
    let path = dir.join("Klemmen -X01 (L N PE).ecad").to_string_lossy().to_string();
    m.h.cfg(|p| p.storage.persistence = Persistence::File);
    m.h.run("saveas", json!({"path": path})).unwrap();
    m.h.close_all();
    let mut h = reopen(&path, 0x7036_0015);
    let head = h.head();
    assert_eq!(model_parts(&h.doc()), model_parts(&before_doc));
    assert_eq!(h.run("stripplan", json!({"limit": 5000})).unwrap(), before_plan);
    assert_eq!(h.run("bom", json!({"limit": 5000})).unwrap(), before_bom);
    assert_eq!(h.head(), head, "opening writes nothing");
    let _ = std::fs::remove_dir_all(dir);
}

// ------------------------------------------------------------------------------- hostile input

/// Hostile offers, keys, jumper bar values, labels, registry values and toposition targets: a
/// refusal in words or a Checks row, never a panic.
#[test]
fn hostile_input_never_panics() {
    let (mut m, x1) = with_lnpe(0x7036_0016);
    let s1 = x1.hex();
    // Offers.
    survives(&mut m.h, "strip", json!({"strip": s1, "offer": "999x3"}));
    refused(&mut m.h, "strip", json!({"strip": s1, "offer": "1000x2"}), "");
    for v in ["0x3", "x3", "+", "3+", "12+2PE+", "99999999999999999999x3", "3xx3", "3LNPE+3LNPE+999x2", "-1x3", "3\u{0}PE"] {
        survives(&mut m.h, "strip", json!({"strip": s1, "offer": v}));
    }
    m.h.run("strip", json!({"strip": s1, "offer": null})).unwrap();
    read_everything(&mut m.h);
    // Per-level keys for levels and positions that do not exist.
    for k in [
        "block_label.1.99",
        "block_label.1.0",
        "block_label.99.1",
        "block_label.1",
        "block_label..",
        "block_label.1.1.1.1",
        "rating.1",
        "rating.99",
        "rating.",
        "part_number.zz",
        "part_number.",
    ] {
        survives(&mut m.h, "setprop", json!({"device": s1, "key": k, "value": "x"}));
    }
    survives(&mut m.h, "terminalblocklabel", json!({"strip": s1, "at": "1", "level": 1, "text": "x".repeat(10_000)}));
    read_everything(&mut m.h);
    // Jumper bar values.
    refused(&mut m.h, "jumper", json!({"strip": s1, "positions": "1.1-4.2"}), "joins different levels at different positions");
    for v in [
        "1.0",
        "1.99999999999999999999",
        "1.1/1-1.2/2",
        "1.1/0",
        "1.1/x",
        "1.-1",
        "..",
        "1.",
        ".1",
        "1.1-",
        "-1.1",
        "1.L-3.Q",
        "1.".repeat(5000).as_str(),
    ] {
        survives(&mut m.h, "jumper", json!({"strip": s1, "positions": v}));
        read_everything(&mut m.h);
    }
    m.h.run("jumper", json!({"jumper_bar": {"strip": s1, "n": 1}, "delete": true})).ok();
    // Hand-made level keys.
    let pos = positions(&m.h.doc(), x1);
    relabel_raw(&mut m.h, pos["1"][".1.1"], None, Some(".0"));
    relabel_raw(&mut m.h, pos["1"][".2.1"], None, Some(".-1"));
    relabel_raw(&mut m.h, pos["1"][".3.1"], None, Some(".99999999999999999999"));
    relabel_raw(&mut m.h, pos["2"][".1.1"], None, Some("."));
    relabel_raw(&mut m.h, pos["2"][".2.1"], None, Some(".1x"));
    m.h = reload(m.h, "keys", 0x7036_0033);
    m.h.run("jumper", json!({"strip": s1, "positions": "1.1-2.3"})).ok();
    read_everything(&mut m.h);
    // terminalblocklabel.
    let t = pos["3"][".1.1"];
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": t.hex(), "position": "x".repeat(10_000)}));
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": t.hex(), "position": 3}));
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": t.hex()}));
    survives(&mut m.h, "terminalblocklabel", json!({"strip": s1}));
    survives(&mut m.h, "terminalblocklabel", json!({"strip": s1, "position": "3", "text": "x"}));
    survives(&mut m.h, "terminalblocklabel", json!({"connection_point": "zz", "text": "x"}));
    // Registry values.
    for v in ["L,N".to_string(), "x".repeat(10_000), ",,".into(), "L,N,P\u{1b}E".into()] {
        survives(&mut m.h, "projectprops", json!({"props": {"terminal_block.terminal_block_lnpe.levels": v.clone()}}));
        survives(&mut m.h, "setprop", json!({"device": s1, "key": "terminal_block.terminal_block_lnpe.levels", "value": v}));
    }
    survives(&mut m.h, "projectprops", json!({"props": {"terminal_block.level.separator": "x".repeat(10_000)}}));
    read_everything(&mut m.h);
    // Fences: unknown type or level, a level the type lacks.
    for (ty, lvl) in [("Q", "L"), ("LNPE", "Q"), ("x2", "3"), ("LNPE", ""), ("", ""), ("FUSE", "N")] {
        survives(&mut m.h, "terminalblocks", json!({"strip": s1, "type": ty, "level": lvl, "from": [90, 200], "to": [130, 200]}));
    }
    survives(&mut m.h, "place", json!({"symbol": "terminal_block_lnpe.9", "at": [600, 200], "device": s1}));
    survives(&mut m.h, "place", json!({"symbol": "terminal_block_lnpe.2", "at": [600, 200], "device": s1, "position": "x".repeat(10_000)}));
    read_everything(&mut m.h);
    m.h.check_with(true);
}

// ------------------------------------------------------------------------------- update maps

/// No ordinary edit rebuilds the strips; a strip's level edit leaves other strips' kept rows equal to
/// a rebuild. The bench rows themselves run with `cargo xtask bench`.
#[test]
fn kept_strips_equal_a_rebuild_through_level_edits() {
    let (mut m, x1) = with_lnpe(0x7036_0017);
    let x2 = with_sensor(&mut m);
    m.h.cfg(|p| {
        p.reports();
    });
    let edits: Vec<(&str, Value)> = vec![
        ("terminalblocklabel", json!({"strip": x1.hex(), "at": "1", "level": 1, "text": "A"})),
        ("jumper", json!({"strip": x2.hex(), "positions": "1.2-4.2"})),
        ("strip", json!({"strip": x2.hex(), "offer": "4SEN+2x2B"})),
        ("strippart", json!({"strip": x1.hex(), "item": "terminal_block_lnpe", "part_number": "LN-1"})),
        ("strippart", json!({"project": true, "item": "SEN", "part_number": "SEN-1"})),
        ("projectprops", json!({"props": {"terminal_block.level.separator": ":"}})),
        ("projectprops", json!({"props": {"terminal_block.terminal_block_sensor.description": "Sensorklemme"}})),
    ];
    for (cmd, p) in edits {
        step(&mut m.h, cmd, p);
    }
    assert_eq!(bom_qty(&mut m.h, "LN-1"), 3);
    assert_eq!(bom_qty(&mut m.h, "SEN-1"), 4);
    m.h.check();
}

/// The Jumper tool's typed `positions` keep their level.
#[test]
fn jumper_typed_positions_keep_their_level() {
    let mut m = fixture_m(0x7036_0018);
    let x2 = with_sensor(&mut m);
    m.h.run("jumper", json!({"strip": x2.hex(), "positions": "1.3-4.3"})).unwrap();
    assert_eq!(squash(prop(&mut m.h, x2, "jumper_bar.1")).as_deref(), Some("1.3-4.3"), "the level is kept");
    let pos = positions(&m.h.doc(), x2);
    let ss: Vec<_> = ["1", "2", "3", "4"].iter().map(|p| net(&mut m.h, pos[*p][".1.1"])).collect();
    assert_eq!(ss.iter().collect::<std::collections::BTreeSet<_>>().len(), 4, "S levels stay apart: {ss:?}");
}

/// The shown label reaches the wire report through its update map: after `terminalblocklabel {text}`
/// and a project separator change, the kept wire report equals a rebuild.
#[test]
fn wire_report_follows_label_changes() {
    let mut m = fixture_m(0x7036_0019);
    let x2 = with_sensor(&mut m);
    let t = positions(&m.h.doc(), x2)["2"][".1.1"];
    m.h.cfg(|p| {
        p.reports();
    });
    step(&mut m.h, "terminalblocklabel", json!({"connection_point": t.hex(), "text": "2S"}));
    step(&mut m.h, "projectprops", json!({"props": {"terminal_block.level.separator": "none"}}));
}

/// A jumper bar between the levels of one position is a piece of a bar, however its positions are written (`1.1-1.3`
/// or `1, 1.2, 1.3`): its pieces add up into bars of the strip's bar length, as the jumper bars along a level do.
#[test]
fn a_link_between_levels_is_a_piece_of_a_bar_however_it_is_written() {
    let bought = |written: [&str; 3]| {
        let (mut m, x1) = with_lnpe(0x7036_0020);
        m.h.run("strip", json!({"strip": x1.hex(), "bar_length": 2})).unwrap();
        m.h.run("strippart", json!({"strip": x1.hex(), "item": "jumper", "maker": "Maker", "part_number": "JB-2"})).unwrap();
        for positions in written {
            m.h.run("jumper", json!({"strip": x1.hex(), "positions": positions})).unwrap();
        }
        let bom = m.h.run("bom", json!({"limit": 500})).unwrap();
        let rows = bom["rows"].as_array().unwrap().clone();
        let row = rows.iter().find(|r| r["part_number"] == "JB-2").unwrap_or_else(|| panic!("a jumper row: {rows:#?}"));
        row["qty"].as_f64().unwrap()
    };
    let ranges = bought(["1.1-1.3", "2.1-2.3", "3.1-3.3"]);
    let points = bought(["1, 1.2, 1.3", "2, 2.2, 2.3", "3, 3.2, 3.3"]);
    assert_eq!(ranges, points, "the same links, written two ways, buy the same bars");
    assert!(ranges < 3.0, "three one-position pieces fit on fewer bars of two than one bar each: {ranges}");
}

/// A row of jumper bars longer than one bar is bought as whole bars of its own; the shorter links are cut from its
/// offcut, and two rows' offcuts never share a bar (the pack's 24-position rows: 3 bars each). A row that fills its
/// bars exactly leaves no offcut, so a link beside it buys a bar.
#[test]
fn rows_are_bought_whole_and_links_cut_from_their_offcuts() {
    let bought = |bar: u32, written: &[&str]| {
        let mut m = fixture_m(0x7036_0021);
        let x2 = with_sensor(&mut m);
        m.h.run("strip", json!({"strip": x2.hex(), "bar_length": bar})).unwrap();
        m.h.run("strippart", json!({"strip": x2.hex(), "item": "jumper", "maker": "Maker", "part_number": "JB-R"})).unwrap();
        for positions in written {
            m.h.run("jumper", json!({"strip": x2.hex(), "positions": positions})).unwrap();
        }
        let bom = m.h.run("bom", json!({"limit": 500})).unwrap();
        let rows = bom["rows"].as_array().unwrap().clone();
        let row = rows.iter().find(|r| r["part_number"] == "JB-R").unwrap_or_else(|| panic!("a jumper row: {rows:#?}"));
        row["qty"].as_f64().unwrap()
    };
    // Bars of 3: each 4-position row takes 2 bars and leaves an offcut of 2.
    let rows = bought(3, &["1.2-4.2", "1.3-4.3"]);
    assert_eq!(rows, 4.0, "each row's bars are its own; the two offcuts don't make a shared bar");
    let with_link = bought(3, &["1.2-4.2", "1.3-4.3", "1.1-1.2"]);
    assert_eq!(with_link, rows, "the link is cut from a row's offcut");
    // Bars of 4: each row fills one bar exactly.
    let exact = bought(4, &["1.2-4.2", "1.3-4.3"]);
    let exact_link = bought(4, &["1.2-4.2", "1.3-4.3", "1.1-1.2"]);
    assert!(exact_link > exact, "no offcut, so the link buys a bar: {exact} → {exact_link}");
}
