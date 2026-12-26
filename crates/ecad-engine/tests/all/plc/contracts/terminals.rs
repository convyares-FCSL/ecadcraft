//! A slot's terminals from its part's entry (`plcterminals`), on a made-up safety input: four channels with a signal and
//! a supply out each, a common for each pair, and two supply groups.

use ecad_electrical::plc::terminals::{read_rows, rows_text};
use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::common::{H, id};
use crate::plc::contracts::{channel_points, placed, prop};
use crate::plc::visuals::texts;

/// The made-up part's terminals, as pasted from a sheet.
const SAFETY_INPUT: &str = "Terminal\tUse\tChannels\tSupply group\n\
    1\tsignal\t0\n2\tsupply out\t0\n\
    3\tsignal\t1\n4\tsupply out\t1\n\
    5\tsignal\t2\n6\tsupply out\t2\n\
    7\tsignal\t3\n8\tsupply out\t3\n\
    9\tcommon\t0-1\n10\tcommon\t2-3\n\
    A1\tsupply in\t0, 1\tA\nB1\tsupply in\t2, 3\tB\n";

/// A digital input of four channels with a part, the first two drawn on wires.
fn fixture(seed: u64) -> (H, DeviceId) {
    let mut h = H::new(seed);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    h.run("setprop", json!({"device": di.hex(), "key": "channels", "value": "4"})).unwrap();
    h.run("partset", json!({"device": di.hex(), "manufacturer": "Example Works", "manufacturer_part_no": "EX-SDI4"})).unwrap();
    for x in [100.0, 120.0] {
        placed(&mut h, "lamp", x, 260.0);
        h.wire_pp(&[(x, 255.0), (x, 150.0)]).unwrap();
    }
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [125.0, 200.0]})).unwrap();
    (h, di)
}

/// The labels of slot `c`'s channel points, by key.
fn labels(h: &mut H, c: DeviceId) -> Vec<String> {
    channel_points(&h.doc(), c).into_values().map(|(label, _)| label).collect()
}

/// What the slots on `page` have written in their frames.
fn words(h: &mut H, page: ecad_model::PageId) -> Vec<String> {
    h.cfg(|p| {
        ecad_engine::plc::draw::slot::parts_on_page(p.ledger.document(), page)
            .into_iter()
            .filter_map(|x| match x.shape {
                ecad_electrical::references::devices::table::Shape::Text { value, .. } => Some(value),
                _ => None,
            })
            .collect()
    })
}

/// The points of slot `c` that are no channel's: label, key and how many symbols show it, by label.
fn own_points(h: &mut H, c: DeviceId) -> Vec<(String, String, usize)> {
    let d = h.doc();
    let of = |(t, x): (ecad_model::ConnectionPointId, &ecad_model::ConnectionPoint)| {
        let key = x.key.as_ref().filter(|k| k.slot().is_some())?;
        Some((x.label.as_deref()?.to_string(), key.to_string(), d.representations_showing(t).count()))
    };
    let mut out: Vec<_> = d.connection_points_of(c).filter_map(of).collect();
    out.sort();
    out
}

fn unwired(h: &mut H) -> Vec<String> {
    let v = h.run("checks", json!({"kinds": ["common-unwired"]})).unwrap();
    v["checks"].as_array().unwrap().iter().map(|c| c["which"].as_str().unwrap().to_string()).collect()
}

fn rows(h: &mut H, c: DeviceId) -> Vec<Value> {
    h.run("iolist", json!({"slot": c.hex(), "limit": 2000})).unwrap()["rows"].as_array().cloned().unwrap()
}

#[test]
fn a_slot_shows_the_terminals_of_its_part_drawn_or_not_and_counts_them_without() {
    let (mut h, di) = fixture(2601);
    assert_eq!(labels(&mut h, di), ["1", "2"], "counted");
    assert_eq!(rows(&mut h, di)[1]["terminals_from"], "counted");

    let kept = h.run("plcterminals", json!({"slot": di.hex(), "rows": SAFETY_INPUT, "for_part": true})).unwrap();
    assert_eq!(kept["from"], "part", "{kept}");
    assert_eq!(labels(&mut h, di), ["1", "3"], "channel 1 is at terminal 3, not 2");
    let r = rows(&mut h, di);
    assert_eq!(r[1]["terminals_from"], "part");
    let beside =
        |r: &Value| r["beside"].as_array().unwrap().iter().map(|b| format!("{} {}", b["terminal"], b["role"]).replace('"', "")).collect::<Vec<_>>();
    assert_eq!(beside(&r[1]), ["4 supply_out", "9 common", "A1 supply_in"]);
    // A channel that is not drawn has them too.
    assert_eq!((&r[3]["drawn"], &r[3]["pins"]), (&json!(false), &json!([{"role": "in", "pin": "7"}])));
    assert_eq!(beside(&r[3]), ["8 supply_out", "10 common", "B1 supply_in"]);
    // On the drawing, beside the channel's point.
    let page = h.doc().page_order()[0];
    let drawn = words(&mut h, page);
    for want in ["2 supply out", "4 supply out", "9 common 0-1", "A1 supply in 0-1"] {
        assert!(drawn.iter().any(|t| t == want), "{want}: {drawn:?}");
    }

    // One undo puts the counted pins back.
    h.run("undo", json!({})).unwrap();
    assert_eq!(labels(&mut h, di), ["1", "2"]);
}

#[test]
fn another_slot_of_the_part_has_them_and_one_slot_can_have_its_own() {
    let (mut h, di) = fixture(2602);
    h.run("plcterminals", json!({"slot": di.hex(), "rows": SAFETY_INPUT, "for_part": true})).unwrap();
    // Given the part, a slot has its terminals; without it they are counted again.
    let other = placed(&mut h, "plcdi", 180.0, 400.0);
    h.run("partset", json!({"device": other.hex(), "manufacturer_part_no": "ex-sdi4"})).unwrap();
    assert_eq!(rows(&mut h, other)[1]["terminals_from"], "part");
    h.run("partset", json!({"device": di.hex(), "manufacturer_part_no": null})).unwrap();
    assert_eq!(labels(&mut h, di), ["1", "2"], "no part, no entry");
    // One column is each channel's signal terminal in order.
    let own = h.run("plcterminals", json!({"slot": di.hex(), "rows": "X1.1\nX1.2\nX1.3\nX1.4"})).unwrap();
    assert_eq!(own["from"], "slot");
    assert_eq!(labels(&mut h, di), ["X1.1", "X1.2"]);
    let cleared = h.run("plcterminals", json!({"slot": di.hex(), "rows": null})).unwrap();
    assert_eq!(cleared["from"], "counted");
    assert_eq!(labels(&mut h, di), ["1", "2"]);
}

#[test]
fn a_channel_drawn_later_takes_its_terminals_text_and_a_page_lists_them() {
    let (mut h, di) = fixture(2603);
    h.run("plcterminals", json!({"slot": di.hex(), "rows": SAFETY_INPUT, "for_part": true})).unwrap();
    placed(&mut h, "lamp", 140.0, 260.0);
    h.wire_pp(&[(140.0, 255.0), (140.0, 150.0)]).unwrap();
    h.run("plcchannels", json!({"slot": di.hex(), "first": 2, "from": [135.0, 200.0], "to": [145.0, 200.0]})).unwrap();
    assert_eq!(labels(&mut h, di), ["1", "3", "5"]);
    let page = id(&h.run("newpage", json!({"generated": "iolist"})).unwrap(), "page");
    let on_page = texts(&mut h, ecad_model::PageId(page));
    assert!(on_page.iter().any(|t| t == "10 common"), "{on_page:?}");
}

#[test]
fn rows_read_back_as_written_and_a_wrong_line_is_named() {
    let read = read_rows(SAFETY_INPUT, 0).unwrap();
    assert_eq!(read_rows(&rows_text(&read, 0), 0).unwrap(), read);
    assert_eq!(read_rows(&rows_text(&read, 1), 1).unwrap(), read, "by the numbers shown");
    assert_eq!(read.group_of(3).map(|g| g.name.as_str()), Some("B"));
    for (text, why) in [
        ("1;signal;0\n2;plug;0", "Line 2"),
        ("1;signal;zero", "channel number"),
        ("1;signal;0\n1;signal;1", "given twice"),
        ("1;signal;0-1", "one channel"),
        ("1;signal;0\nA1;supply in;0", "supply group"),
        ("1;signal;0;;X9", "point"),
        ("", "terminals"),
    ] {
        let e = read_rows(text, 0).unwrap_err().to_string();
        assert!(e.contains(why), "{text:?}: {e}");
    }
}

#[test]
fn a_node_takes_no_part_by_any_way_in() {
    let mut h = H::new(2604);
    let cpu = placed(&mut h, "plccpu", 50.0, 400.0);
    let node = ecad_electrical::plc::edit::slot_of(&h.doc(), cpu).and_then(|m| m.node).unwrap();
    let head = h.head();
    for (command, params) in [
        ("partset", json!({"device": node.hex(), "manufacturer_part_no": "EX-1"})),
        ("setprop", json!({"device": node.hex(), "key": "manufacturer_part_no", "value": "EX-1"})),
        ("setprop", json!({"device": node.hex(), "key": "manufacturer", "value": "Example Works"})),
    ] {
        let e = h.run(command, params).unwrap_err().to_string();
        assert!(e.contains("on the slot"), "{command}: {e}");
    }
    assert_eq!(h.head(), head, "nothing changed");
    assert_eq!(prop(&mut h, node, "manufacturer_part_no"), None);
}

#[test]
fn a_shared_common_is_one_point_and_the_slots_other_page_says_where_it_is() {
    let mut h = H::numbered(2605);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    h.run("setprop", json!({"device": di.hex(), "key": "channels", "value": "4"})).unwrap();
    let rows = "1;signal;0\n2;supply out;0\n3;signal;1\n4;signal;2\n5;signal;3\n9;common;0-3";
    h.run("plcterminals", json!({"slot": di.hex(), "rows": rows})).unwrap();
    let first = h.doc().page_order()[0];
    for x in [100.0, 130.0] {
        h.wire_pp(&[(x, 255.0), (x, 150.0)]).unwrap();
    }
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [135.0, 200.0]})).unwrap();
    assert_eq!(own_points(&mut h, di), [("2".to_string(), ".slot.supply_out".to_string(), 1)], "a channel's own is drawn with it");
    assert!(words(&mut h, first).iter().any(|t| t == "9 common 0-3"), "not drawn yet");

    // The slot's last channels, on another page, bring the common.
    let second = ecad_model::PageId(id(&h.run("newpage", json!({"title": "More inputs"})).unwrap(), "page"));
    h.activate(second);
    for x in [100.0, 130.0] {
        h.wire_pp(&[(x, 255.0), (x, 150.0)]).unwrap();
    }
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [135.0, 200.0]})).unwrap();
    assert_eq!(own_points(&mut h, di)[1], ("9".to_string(), ".slot.common".to_string(), 1), "once in the project");
    let there = words(&mut h, first).into_iter().find(|t| t.starts_with("9 common 0-3 (")).expect("where it is");
    assert!(there.contains('2'), "its page: {there}");
    assert_eq!(words(&mut h, first).iter().filter(|t| t.starts_with("9 ")).count(), 1, "said once for the page");
    assert!(!words(&mut h, second).iter().any(|t| t.starts_with("9 common")), "drawn here");
    let e = h.run("plcterminals", json!({"slot": di.hex(), "draw": ["9"], "at": [300, 200]})).unwrap_err().to_string();
    assert!(e.contains("drawn already"), "{e}");

    // Its text follows the slot's terminals.
    h.run("plcterminals", json!({"slot": di.hex(), "rows": rows.replace("9;", "X9;")})).unwrap();
    assert_eq!(own_points(&mut h, di)[1].0, "X9");
}

#[test]
fn a_common_without_a_wire_is_a_row_while_a_channel_of_it_is_used() {
    let (mut h, di) = fixture(2606);
    assert_eq!(unwired(&mut h), [""; 0], "counted terminals say nothing of a common");
    h.run("plcterminals", json!({"slot": di.hex(), "rows": SAFETY_INPUT, "for_part": true})).unwrap();
    let r = unwired(&mut h);
    assert_eq!(r.len(), 1, "the common of channels 2-3, both spare, is no row: {r:?}");
    assert!(r[0].ends_with("common 9 has no wire; its channels 0-1 are used"), "{r:?}");
    let e = h.run("place", json!({"symbol": "chterm", "at": [200, 200]})).unwrap_err().to_string();
    assert!(e.contains("name the slot"), "{e}");
    h.run("place", json!({"symbol": "chterm", "at": [200, 195], "device": di.hex(), "pin": "9"})).unwrap();
    assert_eq!(own_points(&mut h, di), [("9".to_string(), ".slot.common".to_string(), 1)]);
    assert_eq!(unwired(&mut h).len(), 1, "drawn, without a wire");
    placed(&mut h, "lamp", 200.0, 160.0);
    let lamp = h.doc();
    let (_, _, end) = ecad_model::connectivity::derive::connection_point_positions(&lamp, lamp.page_order()[0])
        .into_iter()
        .filter(|(.., p)| (p.x - 200.0).abs() < 0.1 && p.y < 199.0)
        .max_by(|a, b| a.2.y.total_cmp(&b.2.y))
        .unwrap();
    h.wire_pp(&[(200.0, 200.0), (end.x, end.y)]).unwrap();
    assert_eq!(unwired(&mut h), [""; 0]);
}

#[test]
fn a_page_made_for_a_slot_draws_its_terminals_and_not_the_counted_body() {
    let mut h = H::numbered(2607);
    let cpu = placed(&mut h, "plccpu", 50.0, 400.0);
    let node = ecad_electrical::plc::edit::slot_of(&h.doc(), cpu).and_then(|m| m.node).unwrap();
    let di = h.run("plcadd", json!({"plc_type": "DI", "node": node.hex(), "channels": 4})).unwrap();
    let di = DeviceId(id(&di, "device"));
    h.run("plcterminals", json!({"slot": di.hex(), "rows": SAFETY_INPUT})).unwrap();
    h.run("plcpage", json!({"slot": di.hex()})).unwrap();
    let names: Vec<String> = own_points(&mut h, di).into_iter().map(|x| x.0).collect();
    assert_eq!(names, ["10", "2", "4", "6", "8", "9", "A1", "B1"]);
    let points = h.doc().connection_points_of(di).count();
    assert_eq!(points, 12, "the part's terminals and no more");
}

#[test]
fn a_terminal_deleted_from_the_page_can_be_drawn_again() {
    let (mut h, di) = fixture(2608);
    h.run("plcterminals", json!({"slot": di.hex(), "rows": SAFETY_INPUT})).unwrap();
    h.run("plcterminals", json!({"slot": di.hex(), "draw": ["9"], "at": [200, 200]})).unwrap();
    let d = h.doc();
    let common = d.connection_points_of(di).find(|(_, x)| x.label.as_deref() == Some("9")).unwrap().0;
    let (_, r) = d.representations_showing(common).next().unwrap();
    let handle = h.handle_of(r.page, r.items[0]).hex();
    h.run("erase", json!({"handles": [handle]})).unwrap();
    let v = h.run("plcterminals", json!({"slot": di.hex()})).unwrap();
    assert!(v["not_drawn"].as_array().unwrap().contains(&json!("9")), "{v}");
    h.run("plcterminals", json!({"slot": di.hex(), "draw": ["9"], "at": [200, 200]})).unwrap();
    assert_eq!(own_points(&mut h, di), [("9".to_string(), ".slot.common".to_string(), 1)]);
}
