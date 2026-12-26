//! A part's two web addresses, its Datasheet and its Link (docs/reference/fields.md): on every kind of thing that has a
//! part, refused when they are not web addresses, and on the BOM in columns of their own.

use crate::common::{H, id, place};
use crate::terminal_strips::edit::fixture;

use ecad_electrical::cables::{CableField, Source, part_value};
use serde_json::{Value, json};

const SHEET: &str = "https://maker.example/ct-9a.pdf";
const LINK: &str = "https://company.example/parts/ct-9a";

/// `params` with `key` set to `value` in the object at `path` (its keys, `/` between them).
fn with(params: &Value, path: &str, key: &str, value: &str) -> Value {
    let mut p = params.clone();
    let at = if path.is_empty() { &mut p } else { p.pointer_mut(path).unwrap() };
    at[key] = json!(value);
    p
}

/// Each command that sets a part takes both addresses as typed, and refuses anything a browser should not be given.
#[test]
fn every_part_takes_two_web_addresses_and_nothing_else() {
    let mut f = fixture(0x73_01);
    let strip = f.strip.hex();
    let h = &mut f.h;
    let device = place(h, "coil", (300.0, 100.0))["device"].clone();
    h.run("partline", json!({"device": device, "add": {"manufacturer_part_no": "AB-1NO"}})).unwrap();
    h.run("designationadd", json!({"aspect": "location", "code": "+CP9"})).unwrap();
    h.run("enclosure", json!({"location": "+CP9", "size": "800x1200x300"})).unwrap();
    let rail = h.run("rail", json!({"location": "+CP9", "from": [20, 600], "length": 400})).unwrap()["item"].clone();
    let cable = h.run("cablenew", json!({"tag": "-W9", "cores": "3"})).unwrap()["cable"].clone();
    let item = h.run("bomitem", json!({"description": "Cable tie"})).unwrap()["item"].clone();
    for catalogue in ["wire", "cable", "gland"] {
        h.run("setstyle", json!({"catalogue": catalogue, "new": true, "name": "Web"})).unwrap();
    }
    let style = |c: &str| ("setstyle", json!({"catalogue": c, "name": "Web", "fields": {}}), "/fields");
    let every = [
        ("partset", json!({"device": device}), ""),
        ("partline", json!({"device": device, "line": 1, "set": {}}), "/set"),
        ("strippart", json!({"strip": strip, "item": "end_stop"}), ""),
        ("strippart", json!({"strip": strip, "at": "3"}), ""),
        ("strippart", json!({"project": true, "item": "end_plate"}), ""),
        ("enclosure", json!({"location": "+CP9"}), ""),
        ("rail", json!({"item": rail}), ""),
        ("cableedit", json!({"cable": cable, "set": {}}), "/set"),
        ("bomitem", json!({"item": item, "set": {}}), "/set"),
        style("wire"),
        style("cable"),
        style("gland"),
    ];
    for (n, (cmd, params, path)) in every.iter().enumerate() {
        for key in ["datasheet", "link"] {
            for bad in ["file:///etc/passwd", "javascript:alert(1)", "example.com/a.pdf"] {
                let e = h.run(cmd, with(params, path, key, bad)).expect_err(bad);
                assert!(e.contains("http:// or https://"), "{cmd} {params} {key}: {e}");
            }
            let own = format!("https://example.com/{n}/{key}");
            h.run(cmd, with(params, path, key, &own)).unwrap_or_else(|e| panic!("{cmd} {params} {key}: {e}"));
            assert!(format!("{:?}", h.doc()).contains(&own), "{cmd} {params} keeps its {key}");
        }
    }
}

/// The BOM's two columns are off until they are asked for, then in its rows and its CSV; a row whose devices give one
/// address between them shows it.
#[test]
fn the_bom_shows_the_addresses_in_columns_that_are_off_at_first() {
    let mut h = H::new(0x73_02);
    for (at, web) in [(100.0, json!({"datasheet": SHEET, "link": LINK})), (160.0, json!({}))] {
        let d = place(&mut h, "coil", (at, 100.0))["device"].clone();
        let mut p = json!({"device": d, "manufacturer": "Generic", "manufacturer_part_no": "CT-9A"});
        p.as_object_mut().unwrap().extend(web.as_object().unwrap().clone());
        h.run("partset", p).unwrap();
    }
    let csv = |h: &mut H| {
        let v = h.run("bom", json!({})).unwrap();
        let table = h.cfg(|p| {
            let o = p.reports();
            o.bom_table_with(ecad_electrical::reports::Group::Part, o.view.clone(), true)
        });
        (v["rows"][0].clone(), ecad_electrical::reports::csv(&table, false))
    };
    let (row, text) = csv(&mut h);
    assert!(row.get("datasheet").is_none() && !text.contains(SHEET), "{row} {text}");
    for key in ["bom.column.datasheet", "bom.column.link"] {
        h.run("setdefault", json!({"key": key, "level": "project", "value": "on"})).unwrap();
    }
    let (row, text) = csv(&mut h);
    assert_eq!((row["qty"].as_f64(), row["datasheet"].as_str(), row["link"].as_str()), (Some(2.0), Some(SHEET), Some(LINK)), "{row}");
    assert!(text.contains(SHEET) && text.contains(LINK), "{text}");
}

/// A cable with none of its own has its type's, and says so.
#[test]
fn a_cable_takes_its_types_addresses() {
    let mut h = H::new(0x73_03);
    h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Flex", "fields": {"datasheet": SHEET, "link": LINK}})).unwrap();
    let k = id(&h.run("cablenew", json!({"tag": "-W9", "cable_type": "Flex"})).unwrap(), "cable");
    let of = |h: &mut H, f| part_value(&h.doc(), k, f);
    assert_eq!(of(&mut h, CableField::Datasheet), Some((SHEET.into(), Source::Type)));
    h.run("cableedit", json!({"cable": "-W9", "set": {"datasheet": "https://example.com/own"}})).unwrap();
    assert_eq!(of(&mut h, CableField::Datasheet), Some(("https://example.com/own".into(), Source::Here)));
    assert_eq!(of(&mut h, CableField::Link), Some((LINK.into(), Source::Type)));
}
