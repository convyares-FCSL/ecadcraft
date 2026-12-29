//! The sizes of a wire type (`wiresize`), what a potential gives its wires, and the wire sizes a part takes (docs/user/wires.md,
//! "Wire types" and "From the command line").

use ecad_electrical::styles::wire::{size_line, size_lines};
use ecad_model::objects::wire::WireSize;
use ecad_model::{StyleRef, Word};
use serde_json::{Value, json};

use crate::common::{H, place};

fn size(t: &str) -> WireSize {
    WireSize::parse(t).unwrap()
}

/// A new wire type of the project.
fn new_type(h: &mut H, name: &str) -> StyleRef {
    let v = h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": name, "copy_of": "signal"})).unwrap();
    StyleRef::parse(v["id"].as_str().unwrap()).unwrap()
}

#[test]
fn a_size_holds_its_colours_their_part_numbers_and_its_figures() {
    let mut h = H::new(0x0106_1001);
    let id = new_type(&mut h, "Panel A");
    let v = h
        .run(
            "wiresize",
            json!({"wire_type": "Panel A", "size": "2.5", "amps": "24 A", "resistance": 7.98, "outside_diameter": 3.4, "weight": 33, "copper": 24,
                "colours": [{"colour": "BK", "manufacturer_part_no": "A-25-BK"}, {"colour": "GN/YE", "manufacturer_part_no": "A-25-GY"}],
                "ferrule": {"manufacturer_part_no": "F-25", "wire_sizes": "2.5, 14 AWG"}}),
        )
        .unwrap();
    assert_eq!(v["line"]["amps"], json!(24.0), "{v}");
    // 14 AWG is a size of its own beside 2.5 mm².
    h.run("wiresize", json!({"wire_type": "Panel A", "size": "14 AWG", "amps": 20})).unwrap();
    let doc = h.doc();
    let of = |t: &str| size_line(&doc, &id, size(t)).unwrap();
    assert_eq!((of("2.5").amps.unwrap().0, of("14 AWG").amps.unwrap().0), (24.0, 20.0));
    assert_eq!(of("2.5").colours.iter().map(|c| c.manufacturer_part_no.as_ref().unwrap().as_str()).collect::<Vec<_>>(), ["A-25-BK", "A-25-GY"]);
    assert_eq!(of("2.5").ferrule.unwrap().wire_sizes.unwrap().takes(size("2.5")), Some(true));
    assert_eq!(size_lines(&doc, &id).len(), 2);
    // What is left out stays; null clears.
    h.run("wiresize", json!({"wire_type": "Panel A", "size": "2.5", "amps": null, "ferrule": {"supplier": "Shop"}})).unwrap();
    let doc = h.doc();
    let l = size_line(&doc, &id, size("2.5")).unwrap();
    let f = l.ferrule.as_ref().unwrap();
    assert_eq!((l.amps, l.resistance.map(|r| r.0)), (None, Some(7.98)));
    assert_eq!((f.manufacturer_part_no.as_deref(), f.supplier.as_deref()), (Some("F-25"), Some("Shop")));
    h.check();
}

#[test]
fn a_copy_of_a_type_has_its_sizes_and_one_is_taken_out() {
    let mut h = H::new(0x0106_1002);
    new_type(&mut h, "Panel A");
    for s in ["0.5", "0.75"] {
        h.run("wiresize", json!({"wire_type": "Panel A", "size": s, "amps": 5})).unwrap();
    }
    let v = h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": "Panel B", "copy_of": "Panel A"})).unwrap();
    assert_eq!(v["sizes"].as_array().map(Vec::len), Some(2), "{v}");
    let b = StyleRef::parse(v["id"].as_str().unwrap()).unwrap();
    let out = h.run("wiresize", json!({"wire_type": "Panel B", "size": "0.5", "remove": true})).unwrap();
    assert!(out.get("line").is_none(), "{out}");
    assert_eq!(size_lines(&h.doc(), &b).iter().map(|l| l.size).collect::<Vec<_>>(), [size("0.75")]);
    let e = h.run("wiresize", json!({"wire_type": "Panel B", "size": "0.5", "remove": true})).unwrap_err();
    assert!(e.contains("no size 0.5"), "{e}");
    for (p, why) in [
        (json!({"wire_type": "Panel A", "size": "thick"}), "not a wire size"),
        (json!({"wire_type": "Panel A", "size": "1", "amps": "-3"}), "above 0 in A"),
        (json!({"wire_type": "Panel A", "size": "1", "ferrule": {"wire_sizes": "big"}}), ""),
    ] {
        let e = h.run("wiresize", p.clone()).unwrap_err();
        assert!(e.contains(why), "{p}: {e}");
    }
}

/// The rows of the potentials table with `change` made to the row named `name`.
fn rows_with(h: &mut H, name: &str, change: &Value) -> Vec<Value> {
    let v = h.run("wiresettings", json!({})).unwrap();
    let mut rows = v["potentials"].as_array().cloned().unwrap();
    let row = rows.iter_mut().find(|r| r["name"] == json!(name)).unwrap_or_else(|| panic!("a row {name} in {v}"));
    for (k, x) in change.as_object().unwrap() {
        row[k] = x.clone();
    }
    rows
}

#[test]
fn a_potential_says_its_wire_its_look_and_its_kind() {
    let mut h = H::new(0x0106_1003);
    let id = new_type(&mut h, "Panel A");
    place(&mut h, "coil", (100.0, 200.0));
    let change = json!({"wire_type": "Panel A", "colour": "BU", "smallest_size": "0.75", "kind": "safety", "look": {"line_type": "dashed"},
        "test_pulse": {"name": "T1", "from": "-K01"}});
    let rows = rows_with(&mut h, "24V", &change);
    h.run("wiresettings", json!({"potentials": rows})).unwrap();
    let doc = h.doc();
    let p = doc.settings().wiring.potentials.iter().find(|p| p.name.as_str() == "24V").unwrap();
    assert_eq!((p.wire_type.as_ref(), p.smallest_size), (Some(&id), Some(size("0.75"))));
    assert_eq!(p.colours.as_ref().map(ToString::to_string).as_deref(), Some("BU"));
    assert_eq!(p.look.line_type.map(Word::word), Some("dashed"));
    let pulse = p.test_pulse.as_ref().unwrap();
    assert_eq!((pulse.name.as_str(), pulse.from), ("T1", Some(doc.components_tagged("-K01")[0])));
    // What was written is what is read, and writing it back changes nothing.
    let head = h.head();
    let same = rows_with(&mut h, "24V", &json!({}));
    h.run("wiresettings", json!({"potentials": same})).unwrap();
    assert_eq!(h.head(), head);
    // A test pulse belongs to a safety potential.
    let rows = rows_with(&mut h, "24V", &json!({"kind": "dc_plus"}));
    h.run("wiresettings", json!({"potentials": rows})).unwrap_err();
    h.check();
}

#[test]
fn a_part_says_the_wire_sizes_its_terminals_take() {
    let mut h = H::new(0x0106_1004);
    place(&mut h, "coil", (100.0, 200.0));
    h.run("partset", json!({"device": "-K01", "manufacturer_part_no": "C-1", "wire_sizes": "0.14-4, 26-12 AWG"})).unwrap();
    let doc = h.doc();
    let c = doc.components_tagged("-K01")[0];
    let takes = doc.devices()[&c].main.as_ref().unwrap().wire_sizes.unwrap();
    assert_eq!(takes.to_string(), "0.14-4, 26-12 AWG");
    assert_eq!((takes.takes(size("2.5")), takes.takes(size("6")), takes.takes(size("14 AWG"))), (Some(true), Some(false), Some(true)));
    h.run("partset", json!({"device": "-K01", "wire_sizes": "4-0.14 AWG mm"})).unwrap_err();
    h.run("partset", json!({"device": "-K01", "wire_sizes": null})).unwrap();
    assert_eq!(h.doc().devices()[&c].main.as_ref().unwrap().wire_sizes, None);
}
