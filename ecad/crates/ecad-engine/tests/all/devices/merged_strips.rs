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
    h.run("strippart", json!({"strip": c.hex(), "item": item, "manufacturer": "Generic", "manufacturer_part_no": number})).unwrap();
}

/// Each part number the BOM buys and how many.
fn bought(h: &mut H) -> Vec<(String, String)> {
    let b = h.run("bom", json!({})).unwrap();
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    let mut v: Vec<(String, String)> = b["rows"].as_array().unwrap().iter().map(|r| (text(&r["manufacturer_part_no"]), text(&r["qty"]))).collect();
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
    h.run("strippart", json!({"strip": b.hex(), "at": "3", "manufacturer_part_no": "OWN-3"})).unwrap();
    merge(&mut h, b, "-X01");
    assert_eq!(rail(&h.doc(), a), "1 2 3 4 5 6");
    assert_eq!(strip(&h.doc(), a).offered_total(), 6);
    assert_eq!(kept(&mut h, a), 1);
    let own = strip(&h.doc(), a).block("6").unwrap().part.clone().unwrap();
    assert_eq!(own.manufacturer_part_no(), Some("OWN-3"), "a spare's own part goes with it");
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
    h.run("partline", json!({"device": b.hex(), "add": {"manufacturer_part_no": "TP-1", "for": "12"}})).unwrap();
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

/// A coil's A1 and A2 are no terminals and a strip's terminals have no place on a coil: whichever way round, drawn or not, the
/// two do not become one, nothing changes and the BOM buys what it did.
#[test]
fn a_strip_and_another_kind_of_device_do_not_become_one() {
    let (mut h, a, _) = two(0x3100_0005);
    let k: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [900.0, 100.0]})).unwrap(), "device");
    let not_drawn: DeviceId = id(&h.run("stripnew", json!({"offer": "4"})).unwrap(), "strip");
    part(&mut h, not_drawn, "feedthrough", "FT-3");
    part(&mut h, a, "feedthrough", "FT-1");
    let before = h.doc();
    let tag = |c: DeviceId| before.devices()[&c].tag().unwrap().to_string();
    for (from, into) in [(k, a), (k, not_drawn), (a, k), (not_drawn, k)] {
        let mut set = |conflict: Option<&str>| {
            let mut p = json!({"device": from.hex(), "key": "tag", "value": tag(into)});
            if let Some(c) = conflict {
                p["conflict"] = json!(c);
            }
            h.run("setprop", p).unwrap_err().to_string()
        };
        assert!(!set(None).contains("merge"), "not offered: {}", set(None));
        let e = set(Some("merge"));
        assert!(e.contains(&tag(from)) && e.contains(&tag(into)) && e.contains("Linked devices"), "{e}");
    }
    assert!(h.doc() == before);
    assert_eq!(bought(&mut h), of(&[("FT-1", "2"), ("FT-3", "4")]));
}
