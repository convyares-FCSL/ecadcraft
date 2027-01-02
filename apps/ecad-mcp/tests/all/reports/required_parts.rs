//! What counts as blank among the parts and wires of a project (docs/user/checks.md, "Required fields"): a strip is counted by its
//! terminals, a core has its size and colour from its cable, and a line counted in pieces says so.

use serde_json::json;

use crate::common::{Client, writer};

/// What the checks say of required fields left blank.
fn blank(c: &mut Client) -> Vec<String> {
    let rows = c.exec("checks", json!({}));
    rows["checks"].as_array().unwrap().iter().filter(|r| r["kind"] == "required-blank").map(|r| r["which"].as_str().unwrap().to_string()).collect()
}

/// Whether a row says that some `noun` has no `field`.
fn says(c: &mut Client, noun: &str, field: &str) -> bool {
    blank(c).iter().any(|row| row.contains(noun) && row.ends_with(&format!("no {field}")))
}

#[test]
fn a_strip_is_counted_by_its_terminals_and_a_line_in_pieces_has_a_unit() {
    let mut c = writer(0x5_3012);
    c.exec("place", json!({"symbol": "terminal_block", "at": [100, 200], "tag": "X01"}));
    assert!(!says(&mut c, "part", "Qty") && !says(&mut c, "part", "Unit"), "{:?}", blank(&mut c));

    c.exec("place", json!({"symbol": "coil", "at": [200, 200], "tag": "K01"}));
    c.exec("partset", json!({"device": "-K01", "manufacturer": "ACME", "manufacturer_part_no": "C09", "qty": "1", "unit": "each"}));
    let line = json!({"qty": "1", "unit": "each", "manufacturer": "ACME", "manufacturer_part_no": "C09-A11", "description": "Contact block"});
    c.exec("partline", json!({"device": "-K01", "add": line}));
    assert!(!says(&mut c, "part", "Unit"), "the unit typed is kept: {:?}", blank(&mut c));
    // One that gives no unit is still told.
    c.exec(
        "partline",
        json!({"device": "-K01", "add": {"qty": "1", "manufacturer": "ACME", "manufacturer_part_no": "C09-B", "description": "Cover"}}),
    );
    assert!(says(&mut c, "part", "Unit"), "{:?}", blank(&mut c));
}

#[test]
fn a_core_has_its_size_and_colour_from_its_cable() {
    let mut c = writer(0x5_3013);
    for (at, tag) in [([100, 250], "P01"), ([100, 150], "P02")] {
        c.exec("place", json!({"symbol": "lamp", "at": at, "tag": tag}));
    }
    c.exec("wire", json!({"points": [[100, 245], [100, 155]]}));
    assert!(says(&mut c, "wire", "Size") && says(&mut c, "wire", "Colours"), "{:?}", blank(&mut c));
    let fields = json!({"size": "0.75", "core_colours": "BN,BU", "outer_diameter": "6"});
    c.exec("setstyle", json!({"catalogue": "cable", "new": true, "name": "FLEX 2x0.75", "fields": fields}));
    c.exec("cableslash", json!({"from": [95, 200], "to": [105, 200], "tag": "-W01", "cable_type": "FLEX 2x0.75", "length": 8}));
    for field in ["Size", "Colours", "Type"] {
        assert!(!says(&mut c, "wire", field), "{field}: {:?}", blank(&mut c));
    }
}
