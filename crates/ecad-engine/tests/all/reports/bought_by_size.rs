//! A wire of another size or colour than its type's is bought by the wire type of its own size and colour
//! (docs/user/reports.md, "Wires and cables on the BOM"): never by a part of the wrong size or colour.

use crate::common::H;

use ecad_electrical::reports::{BomRow, Group, wire_types};
use serde_json::{Value, json};

use super::consumables::bom;

fn wire(h: &mut H, y: f64) -> String {
    h.points_at(&[(0.0, y), (60.0, y)]);
    h.run("wire", json!({"points": [[0, y], [60, y]], "potential": "24V"})).unwrap()["wire"].as_str().unwrap().to_string()
}

fn style(h: &mut H, params: Value) -> String {
    let mut p = params;
    p["catalogue"] = json!("wire");
    h.run("setstyle", p).unwrap()["id"].as_str().unwrap_or_default().to_string()
}

/// Every wire row of the BOM: part, manufacturer, metres and how the row reads.
fn wires(h: &mut H) -> Vec<(Option<String>, Option<String>, String, String)> {
    let all: Vec<BomRow> = h.cfg(|p| p.reports().wires_and_cables());
    all.into_iter()
        .map(|r| (r.manufacturer_part_no.clone(), r.manufacturer.clone(), r.qty_text(), r.description.clone().unwrap_or_default()))
        .collect()
}

/// How many ferrules of each part are bought, one with no part by its description.
fn ferrules(h: &mut H) -> Vec<(String, String)> {
    let all = bom(h, Group::Part).into_iter().filter(|r| r.consumable());
    let mut all: Vec<_> = all.map(|r| (r.manufacturer_part_no.clone().or(r.description.clone()).unwrap(), r.qty_text())).collect();
    all.sort();
    all
}

/// The wire types list: size, part, how many wires and the estimate.
fn types(h: &mut H) -> Vec<(String, String, usize, String)> {
    let d = h.doc();
    let rows = h.cfg(|p| wire_types::rows(&d, p.reports().wires()));
    rows.into_iter().map(|r| (r.size, r.manufacturer_part_no, r.wires.len(), r.estimate.map(|q| q.to_string()).unwrap_or_default())).collect()
}

fn s(t: &str) -> String {
    t.to_string()
}

/// Three wires of a 0.5 mm² type that allows 1.5 m each: one as the type is, one typed 0.75, one typed 1.
#[test]
fn a_wire_typed_another_size_is_bought_by_the_type_of_that_size() {
    let mut h = H::new(0x79_10);
    let [_, b, c] = [20.0, 40.0, 60.0].map(|y| wire(&mut h, y));
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
    let small = json!({
        "manufacturer": "Generic", "manufacturer_part_no": "W-05", "description": "Wire 0.5 blue", "datasheet": "https://example.com/w05",
        "link": "https://example.com/w", "pack_size": "100", "allowance": 1.5, "insulation": "pvc", "ferrule_manufacturer_part_no": "FE-05"
    });
    style(&mut h, json!({"id": "dc24", "fields": small}));
    assert_eq!(wires(&mut h).len(), 1);
    assert_eq!(wires(&mut h)[0].2, "4.5 m", "3 x 1.5 m");
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("6"))]);
    let asked = h.run("checks", json!({})).unwrap()["checks"].clone();

    // No type of 0.75 or 1: listed by size, colour and length, with no part, and nothing asks for one.
    for (w, size) in [(&b, "0.75"), (&c, "1")] {
        h.run("setprop", json!({"wire": w, "key": "size", "value": size})).unwrap();
    }
    let said = |size: &str| format!("Wire {size} BU (1 wire, estimate)");
    let blank = |size: &str| (None, None, s("1.5 m"), said(size));
    assert_eq!(wires(&mut h)[..2], [blank("0.75"), blank("1")]);
    assert_eq!((wires(&mut h)[2].0.as_deref(), wires(&mut h)[2].2.as_str()), (Some("W-05"), "1.5 m"));
    let row = h.cfg(|p| p.reports().wires_and_cables())[0].clone();
    assert!(row.datasheet.is_none() && row.link.is_none() && row.pack_size.is_empty(), "{row:?}");
    assert_eq!(types(&mut h), [(s("0.5"), s("W-05"), 1, s("1.5")), (s("0.75"), s(""), 1, s("1.5")), (s("1"), s(""), 1, s("1.5"))]);
    let sized = |size: &str| (format!("Ferrule {size}"), s("2"));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("2")), sized("0.75"), sized("1")], "a ferrule of 0.5 goes on no thicker wire, and none is lost");
    assert_eq!(h.run("checks", json!({})).unwrap()["checks"], asked, "nothing is asked for");

    // Its Order qty can be typed, and is found again when the metres change.
    let id =
        bom(&mut h, Group::Part).into_iter().find(|r| r.description.as_deref() == Some(&said("0.75"))).and_then(|r| r.id).expect("a row to order");
    h.run("bomorder", json!({"row": serde_json::to_value(id).unwrap(), "order": "100 m"})).unwrap();
    h.run("setprop", json!({"wire": b, "key": "length", "value": "2"})).unwrap();
    let row = bom(&mut h, Group::Part).into_iter().find(|r| r.description.as_deref().is_some_and(|d| d.starts_with("Wire 0.75"))).unwrap();
    assert_eq!((row.qty_text().as_str(), row.order_printed().english().as_str()), ("2 m", "100 m (typed for 1.5 m)"));

    // One type of 0.75, blue and PVC: its part and ferrule, and the 0.5 type's allowance no more, as the length is typed.
    let of = |pn: &str, insulation: &str, colours: &str| {
        json!({"size": "0.75", "colours": colours, "insulation": insulation, "manufacturer": "Generic", "manufacturer_part_no": pn,
               "description": "Wire, thicker", "allowance": 9.0, "ferrule_manufacturer_part_no": "FE-075"})
    };
    style(&mut h, json!({"new": true, "name": "Red", "fields": of("W-RED", "pvc", "RD")}));
    style(&mut h, json!({"new": true, "name": "Silicone", "fields": of("W-SIL", "silicone", "BU")}));
    assert_eq!(wires(&mut h)[0].0, None, "another colour or insulation is another wire");
    let blue = style(&mut h, json!({"new": true, "name": "Blue 0.75", "fields": of("W-075", "pvc", "BU")}));
    let bought = wires(&mut h).into_iter().find(|r| r.0.as_deref() == Some("W-075")).expect("bought by its size");
    assert_eq!((bought.1.as_deref(), bought.2.as_str(), bought.3.as_str()), (Some("Generic"), "2 m", "Wire, thicker 0.75 BU (1 wire)"));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("2")), (s("FE-075"), s("2")), sized("1")]);
    assert!(types(&mut h).contains(&(s("0.75"), s("W-075"), 1, s("2"))));
    // With no length its own type's 1.5 m is allowed, not the other's 9.
    h.run("setprop", json!({"wire": b, "key": "length", "value": null})).unwrap();
    assert!(wires(&mut h).iter().any(|r| r.0.as_deref() == Some("W-075") && r.2 == "1.5 m"));

    // Two such types: neither.
    style(&mut h, json!({"new": true, "name": "Blue 0.75 too", "fields": of("W-075-B", "pvc", "BU")}));
    assert!(wires(&mut h).iter().all(|r| !r.0.as_deref().is_some_and(|p| p.starts_with("W-075"))));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("2")), sized("0.75"), sized("1")]);
    h.run("deletestyle", json!({"catalogue": "wire", "name": "Blue 0.75 too"})).unwrap();
    assert!(wires(&mut h).iter().any(|r| r.0.as_deref() == Some("W-075")), "{blue}");
}

/// Raised to its potential's minimum, a wire is bought as one of the minimum's size is.
#[test]
fn a_raised_wire_is_not_bought_by_the_smaller_part() {
    let mut h = H::new(0x79_11);
    for y in [20.0, 40.0] {
        wire(&mut h, y);
    }
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
    style(&mut h, json!({"id": "dc24", "fields": {"manufacturer_part_no": "W-05", "allowance": 2, "ferrule_manufacturer_part_no": "FE-05"}}));
    let least = |h: &mut H, v: &str| h.run("setdefault", json!({"key": "wiring.minimum_sizes", "level": "project", "value": v})).unwrap();
    least(&mut h, "24V = 0.75");
    assert_eq!(wires(&mut h), [(None, None, s("4 m"), s("Wire 0.75 BU (2 wires, estimate)"))]);
    assert_eq!(ferrules(&mut h), [(s("Ferrule 0.75"), s("4"))]);
    least(&mut h, "24V = 0.5");
    assert_eq!(wires(&mut h)[0].0.as_deref(), Some("W-05"));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("4"))]);
}

/// Of three blue wires one is typed red: the blue part is not bought for it. The ferrule, which goes by the size, is.
#[test]
fn a_wire_typed_another_colour_is_bought_by_the_type_of_that_colour() {
    let mut h = H::new(0x80_10);
    let [_, _, red] = [20.0, 40.0, 60.0].map(|y| wire(&mut h, y));
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
    let blue = json!({"manufacturer_part_no": "W-BU", "allowance": 1.5, "insulation": "pvc", "ferrule_manufacturer_part_no": "FE-05"});
    style(&mut h, json!({"id": "dc24", "fields": blue}));
    let asked = h.run("checks", json!({})).unwrap()["checks"].clone();
    h.run("setprop", json!({"wire": red, "key": "colours", "value": "RD"})).unwrap();
    let parts = |h: &mut H| wires(h).into_iter().map(|r| (r.0.unwrap_or_default(), r.2)).collect::<std::collections::BTreeSet<_>>();
    let set = |rows: &[(&str, &str)]| rows.iter().map(|(p, q)| (s(p), s(q))).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(parts(&mut h), set(&[("", "1.5 m"), ("W-BU", "3 m")]));
    assert!(wires(&mut h).iter().any(|r| r.3 == "Wire 0.5 RD (1 wire, estimate)"));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("6"))]);
    assert_eq!(h.run("checks", json!({})).unwrap()["checks"], asked, "nothing is asked for");

    // Two red types that name one part are one; a third that names another leaves it open.
    let of = |pn: &str| json!({"size": "0.5", "colours": "RD", "insulation": "pvc", "manufacturer_part_no": pn});
    style(&mut h, json!({"new": true, "name": "Red", "fields": of("W-RD")}));
    assert_eq!(parts(&mut h), set(&[("W-RD", "1.5 m"), ("W-BU", "3 m")]));
    style(&mut h, json!({"new": true, "name": "Red, control", "fields": of("W-RD")}));
    assert_eq!(parts(&mut h), set(&[("W-RD", "1.5 m"), ("W-BU", "3 m")]));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("6"))], "the red types name none, and the size is right");
    style(&mut h, json!({"new": true, "name": "Red, other", "fields": of("W-RD-2")}));
    assert_eq!(parts(&mut h), set(&[("", "1.5 m"), ("W-BU", "3 m")]));
}
