//! What a merge of two terminal strips keeps of the one merged away (docs/user/terminal-strips.md, "One strip out of two").

use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::common::{H, id};
use crate::terminal_strips::items::{bar, rail, strip};

/// A strip of `n` terminals of type `ty` on `n` wires, from `x` on.
fn strip_at(h: &mut H, x: f64, n: u32, ty: &str) -> DeviceId {
    for i in 0..n {
        let at = x + 40.0 * f64::from(i);
        h.wire_pp(&[(at, 100.0), (at, 0.0)]).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [x - 10.0, 50], "to": [x + 40.0 * f64::from(n) - 30.0, 50], "type": ty})).unwrap();
    id(&v, "strip")
}

/// Two strips of two feed-through terminals each, `-X01` and `-X02`.
fn two(seed: u64) -> (H, DeviceId, DeviceId) {
    let mut h = H::new(seed);
    h.first_page();
    let a = strip_at(&mut h, 0.0, 2, "feedthrough");
    let b = strip_at(&mut h, 400.0, 2, "feedthrough");
    (h, a, b)
}

fn merge(h: &mut H, from: DeviceId, into: &str) -> String {
    let v: Value = h.run("setprop", json!({"device": from.hex(), "key": "tag", "value": into, "conflict": "merge"})).unwrap();
    v["message"].as_str().unwrap().to_string()
}

/// Sets part field `key` of what strip `c` buys `item` as.
fn part(h: &mut H, c: DeviceId, item: &str, number: &str) {
    h.run("strippart", json!({"strip": c.hex(), "item": item, "maker": "Generic", "part_number": number})).unwrap();
}

/// Each part number the BOM buys and how many.
fn bought(h: &mut H) -> Vec<(String, String)> {
    let b = h.run("bom", json!({})).unwrap();
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    let mut v: Vec<(String, String)> = b["rows"].as_array().unwrap().iter().map(|r| (text(&r["part_number"]), text(&r["qty"]))).collect();
    v.sort();
    v
}

fn of(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter().map(|(p, q)| ((*p).to_string(), (*q).to_string())).collect()
}

/// Strip `b`'s terminals are on `a`, each with its wires, and both strips' parts are bought as often as they were.
#[test]
fn two_strips_with_the_same_numbers_become_one_that_buys_what_both_did() {
    let (mut h, a, b) = two(0x3100_0001);
    for (c, n) in [(a, "FT-1"), (b, "FT-2")] {
        part(&mut h, c, "feedthrough", n);
        h.run("accessory", json!({"strip": c.hex(), "at": "end", "items": ["end_stop"]})).unwrap();
    }
    part(&mut h, b, "end_stop", "ES-2");
    part(&mut h, b, "partition", "PT-2");
    part(&mut h, b, "jumper_bar", "JB-2");
    h.run("accessory", json!({"strip": b.hex(), "at": "1", "items": ["partition"]})).unwrap();
    h.run("jumperbar", json!({"strip": a.hex(), "positions": "1-2"})).unwrap();
    h.run("jumperbar", json!({"strip": b.hex(), "positions": "1-2"})).unwrap();
    let before = h.doc();
    let nets = before.routes().len();
    let said = merge(&mut h, b, "-X01");
    let d = h.doc();
    assert!(!d.devices().contains_key(&b) && d.routes().len() == nets, "the wires stay");
    assert_eq!(rail(&d, a), "1 2 3 partition 4 end_stop!", "the end stop both close with is there once");
    assert_eq!((bar(&d, a, 1).as_deref(), bar(&d, a, 2).as_deref()), (Some("1-2"), Some("3-4")));
    assert_eq!(bought(&mut h), of(&[("ES-2", "1"), ("FT-1", "2"), ("FT-2", "2"), ("JB-2", "1"), ("PT-2", "1")]));
    for words in ["its 1 is now 3", "FT-2", "ES-2", "PT-2"] {
        assert!(said.contains(words), "{words}: {said}");
    }
    h.check();
    h.cmdline("u");
    assert!(h.doc() == before, "one undo takes it back");
}

#[test]
fn a_strip_that_is_not_drawn_gives_its_parts_and_its_positions_too() {
    let (mut h, a, b) = two(0x3100_0002);
    h.run("strip", json!({"strip": a.hex(), "offer": "3"})).unwrap();
    h.run("strip", json!({"strip": b.hex(), "offer": "3"})).unwrap();
    let kept = |h: &mut H, c: DeviceId| strip(&h.doc(), c).terminal_parts.len();
    part(&mut h, b, "PE", "PE-2");
    h.run("strippart", json!({"strip": b.hex(), "at": "3", "part_number": "OWN-3"})).unwrap();
    merge(&mut h, b, "-X01");
    assert_eq!(rail(&h.doc(), a), "1 2 3 4 5 6");
    assert_eq!(strip(&h.doc(), a).offered_total(), 6);
    assert_eq!(kept(&mut h, a), 1);
    let own = strip(&h.doc(), a).block("6").unwrap().part.clone().unwrap();
    assert_eq!(own.part_number(), Some("OWN-3"), "a spare's own part goes with it");
    h.check();
}

/// Numbers that do not meet stay as the drawing has them; terminals of more than one level keep their levels.
#[test]
fn a_strip_whose_numbers_are_free_keeps_them_and_each_terminals_levels() {
    let mut h = H::new(0x3100_0003);
    h.first_page();
    let a = strip_at(&mut h, 0.0, 2, "feedthrough");
    let b = strip_at(&mut h, 400.0, 2, "x3");
    h.run("renumber", json!({"kind": "terminal_blocks", "scope": "selection", "strips": [b.hex()], "start": 11})).unwrap();
    h.run("partline", json!({"device": b.hex(), "add": {"part_number": "TP-1", "for": "12"}})).unwrap();
    let levels = |h: &mut H, c: DeviceId| {
        let mut v: Vec<_> = h.doc().connection_points_of(c).map(|(_, p)| (p.label.clone(), p.key.clone())).collect();
        v.sort();
        v
    };
    let was = levels(&mut h, b);
    let said = merge(&mut h, b, "-X01");
    assert_eq!(rail(&h.doc(), a), "1 2 11 12");
    assert!(was.iter().all(|p| levels(&mut h, a).contains(p)), "{:?}", levels(&mut h, a));
    assert!(!said.contains("numbered on"), "{said}");
    assert_eq!(h.doc().devices()[&a].accessories[0].applies_to[0].as_str(), "12");
    h.check();
}

/// The part of a device that joins a strip is bought as often as it was, never once per terminal.
#[test]
fn a_device_merged_into_a_strip_keeps_its_part_as_an_accessory() {
    for terminals in [None, Some("FT-1")] {
        let (mut h, a, _) = two(0x3100_0004);
        let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [900.0, 100.0]})).unwrap(), "device");
        h.run("partset", json!({"device": k.hex(), "made_by": {"company": "Generic", "part_number": "CT-9A"}, "quantity": "1"})).unwrap();
        if let Some(n) = terminals {
            part(&mut h, a, "feedthrough", n);
        }
        let said = merge(&mut h, k, "-X01");
        assert!(bought(&mut h).contains(&("CT-9A".into(), "1".into())), "{:?}", bought(&mut h));
        let d = h.doc();
        assert_eq!(d.devices()[&a].part_number(), terminals, "the terminals' part is the strip's own");
        assert_eq!(d.devices()[&a].accessories.len(), 1);
        assert!(said.contains("CT-9A") && said.contains("accessory"), "{said}");
        h.check();
    }
}

/// A strip has no place for its terminals on another device, drawn or not: refused, with what to do, and nothing is lost.
#[test]
fn a_strip_does_not_become_part_of_another_kind_of_device() {
    let (mut h, a, _) = two(0x3100_0005);
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [900.0, 100.0]})).unwrap(), "device");
    let not_drawn: DeviceId = id(&h.run("stripnew", json!({"offer": "4"})).unwrap(), "strip");
    part(&mut h, not_drawn, "feedthrough", "FT-3");
    let tag = h.doc().devices()[&k].tag().unwrap().to_string();
    for s in [a, not_drawn] {
        let e = h.run("setprop", json!({"device": s.hex(), "key": "tag", "value": tag, "conflict": "merge"})).unwrap_err().to_string();
        assert!(e.contains(&tag) && e.contains("instead"), "{e}");
    }
    assert_eq!(bought(&mut h), of(&[("FT-3", "4")]));
}
