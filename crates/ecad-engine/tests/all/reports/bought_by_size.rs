//! A wire is bought by the part number of its size and colour in its wire type (docs/user/reports.md, "Wires and cables on
//! the BOM"): never by a part of the wrong size or colour.

use crate::common::H;

use ecad_electrical::reports::{Agreed, BomRow, Group, wire_types};
use serde_json::{Value, json};

use super::consumables::bom;

fn wire(h: &mut H, y: f64) -> String {
    h.points_at(&[(0.0, y), (60.0, y)]);
    h.run("wire", json!({"points": [[0, y], [60, y]], "potential": "24V"})).unwrap()["wire"].as_str().unwrap().to_string()
}

fn size(h: &mut H, params: Value) {
    let mut p = params;
    p["wire_type"] = json!("Panel wire");
    h.run("wiresize", p).unwrap();
}

/// The panel wire's 0.5 mm², bought in blue by `part` and ended with ferrule FE-05, 1.5 m a wire.
fn panel_wire(h: &mut H, part: &str) {
    let fields = json!({"manufacturer": "Generic", "description": "Wire, PVC", "pack_size": "100", "allowance": 1.5, "insulation": "pvc"});
    h.run("setstyle", json!({"catalogue": "wire", "id": "panel", "fields": fields})).unwrap();
    let colours = json!([{"colour": "BU", "manufacturer_part_no": part}]);
    size(h, json!({"size": "0.5", "colours": colours, "ferrule": {"manufacturer_part_no": "FE-05"}}));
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

/// Three wires of a type that allows 1.5 m each: one 0.5 as its potential gives, one typed 0.75, one typed 1.
#[test]
fn a_wire_typed_another_size_is_bought_by_the_part_of_that_size() {
    let mut h = H::new(0x79_10);
    let [_, b, c] = [20.0, 40.0, 60.0].map(|y| wire(&mut h, y));
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
    panel_wire(&mut h, "W-05");
    assert_eq!(wires(&mut h).len(), 1);
    assert_eq!(wires(&mut h)[0].2, "4.5 m", "3 x 1.5 m");
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("6"))]);
    let asked = h.run("checks", json!({})).unwrap()["checks"].clone();

    // The type has no line for 0.75 or 1: listed by size, colour and length with no part number, and nothing asks for one.
    for (w, size) in [(&b, "0.75"), (&c, "1")] {
        h.run("setprop", json!({"wire": w, "key": "size", "value": size})).unwrap();
    }
    let part = |h: &mut H, want: &str| wires(h).into_iter().find(|r| r.3.contains(&format!(" {want} BU"))).unwrap();
    for size in ["0.75", "1"] {
        let r = part(&mut h, size);
        assert_eq!((r.0, r.2.as_str()), (None, "1.5 m"), "{size}");
    }
    assert_eq!(part(&mut h, "0.5").0.as_deref(), Some("W-05"));
    assert_eq!(types(&mut h), [(s("0.5"), s("W-05"), 1, s("1.5")), (s("0.75"), s(""), 1, s("1.5")), (s("1"), s(""), 1, s("1.5"))]);
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("2"))], "a ferrule of 0.5 goes on no thicker wire");
    assert_eq!(h.run("checks", json!({})).unwrap()["checks"], asked, "nothing is asked for");

    // Its Order qty can be typed, and is found again when the metres change.
    let thicker = |r: &BomRow| r.description.as_deref().is_some_and(|d| d.contains(" 0.75 BU"));
    let id = bom(&mut h, Group::Part).into_iter().find(thicker).and_then(|r| r.id).expect("a row to order");
    h.run("bomorder", json!({"row": serde_json::to_value(id).unwrap(), "order": "100 m"})).unwrap();
    h.run("setprop", json!({"wire": b, "key": "length", "value": "2"})).unwrap();
    let row = bom(&mut h, Group::Part).into_iter().find(thicker).unwrap();
    assert_eq!((row.qty_text().as_str(), row.order_printed().english().as_str()), ("2 m", "100 m (typed for 1.5 m)"));

    // The size comes into the type in red: another colour is another wire, though the ferrule goes by the size.
    let red = json!({"colour": "RD", "manufacturer_part_no": "W-075-RD"});
    size(&mut h, json!({"size": "0.75", "colours": [red], "ferrule": {"manufacturer_part_no": "FE-075"}}));
    assert_eq!(part(&mut h, "0.75").0, None);
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("2")), (s("FE-075"), s("2"))]);
    // And in blue.
    size(&mut h, json!({"size": "0.75", "colours": [red, {"colour": "BU", "manufacturer_part_no": "W-075"}]}));
    let bought = part(&mut h, "0.75");
    assert_eq!((bought.0.as_deref(), bought.1.as_deref(), bought.2.as_str()), (Some("W-075"), Some("Generic"), "2 m"));
    assert!(types(&mut h).contains(&(s("0.75"), s("W-075"), 1, s("2"))));
    h.run("setprop", json!({"wire": b, "key": "length", "value": null})).unwrap();
    assert_eq!(part(&mut h, "0.75").2, "1.5 m", "with no length, the type's allowance");
}

/// Its potential's smallest size goes up, and the wire is bought as one of that size is.
#[test]
fn a_wire_whose_potential_takes_a_larger_size_is_not_bought_by_the_smaller_part() {
    let mut h = H::new(0x79_11);
    for y in [20.0, 40.0] {
        wire(&mut h, y);
    }
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
    panel_wire(&mut h, "W-05");
    h.change_potential("24V", &json!({"smallest_size": "0.75"})).unwrap();
    assert_eq!((wires(&mut h)[0].0.clone(), wires(&mut h)[0].2.clone()), (None, s("3 m")));
    assert!(ferrules(&mut h).is_empty());
    h.change_potential("24V", &json!({"smallest_size": "0.5"})).unwrap();
    assert_eq!(wires(&mut h)[0].0.as_deref(), Some("W-05"));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("4"))]);
}

/// Of three blue wires one is typed red: the blue part is not bought for it. The ferrule, which goes by the size, is.
#[test]
fn a_wire_typed_another_colour_is_bought_by_the_part_of_that_colour() {
    let mut h = H::new(0x80_10);
    let [_, _, red] = [20.0, 40.0, 60.0].map(|y| wire(&mut h, y));
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
    panel_wire(&mut h, "W-BU");
    let asked = h.run("checks", json!({})).unwrap()["checks"].clone();
    h.run("setprop", json!({"wire": red, "key": "colours", "value": "RD"})).unwrap();
    let parts = |h: &mut H| wires(h).into_iter().map(|r| (r.0.unwrap_or_default(), r.2)).collect::<std::collections::BTreeSet<_>>();
    let set = |rows: &[(&str, &str)]| rows.iter().map(|(p, q)| (s(p), s(q))).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(parts(&mut h), set(&[("", "1.5 m"), ("W-BU", "3 m")]));
    assert!(wires(&mut h).iter().any(|r| r.0.is_none() && r.3.contains("0.5 RD")));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("6"))]);
    assert_eq!(h.run("checks", json!({})).unwrap()["checks"], asked, "nothing is asked for");
    let colours = json!([{"colour": "BU", "manufacturer_part_no": "W-BU"}, {"colour": "RD", "manufacturer_part_no": "W-RD"}]);
    size(&mut h, json!({"size": "0.5", "colours": colours}));
    assert_eq!(parts(&mut h), set(&[("W-RD", "1.5 m"), ("W-BU", "3 m")]));
    assert_eq!(ferrules(&mut h), [(s("FE-05"), s("6"))]);
}

/// The supplier is the type's, its number the colour's of the size, and the data sheet the size's own where it has one.
#[test]
fn a_wire_is_bought_with_its_suppliers_number_and_the_data_sheet_of_its_size() {
    let mut h = H::new(0x79_14);
    h.run("bomsetup", json!({"wires": "in"})).unwrap();
    panel_wire(&mut h, "W-05-BU");
    h.run(
        "setstyle",
        json!({"catalogue": "wire", "id": "panel", "fields": {"supplier": "Reel Supplies", "datasheet": "https://example.com/type.pdf"}}),
    )
    .unwrap();
    let blue = json!([{"colour": "BU", "manufacturer_part_no": "W-05-BU", "supplier_part_no": "88-05"}]);
    size(&mut h, json!({"size": "0.5", "colours": blue}));
    wire(&mut h, 0.0);
    let row = |h: &mut H| -> BomRow { h.cfg(|p| p.reports().wires_and_cables()).into_iter().next().unwrap() };
    let said = |a: &Option<Agreed>| if let Some(Agreed::All(t)) = a { Some(t.clone()) } else { None };
    let r = row(&mut h);
    assert_eq!((said(&r.supplier).as_deref(), said(&r.article).as_deref()), (Some("Reel Supplies"), Some("88-05")));
    assert_eq!(said(&r.datasheet).as_deref(), Some("https://example.com/type.pdf"));
    size(&mut h, json!({"size": "0.5", "datasheet": "https://example.com/05.pdf"}));
    assert_eq!(said(&row(&mut h).datasheet).as_deref(), Some("https://example.com/05.pdf"));
}
