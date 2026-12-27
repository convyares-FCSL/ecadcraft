//! One part with all its fields wherever a part is held (docs/user/reports.md, "Part lines" and "Items"): a device's main
//! part and accessories, a connector's halves, a loose item, a strip's parts.

use crate::common::H;
use serde_json::{Value, json};

/// The BOM's rows that buy `pn`.
fn rows(h: &mut H, pn: &str) -> Vec<Value> {
    let all = h.run("bom", json!({"group": "part", "columns": ["supplier_part_no"], "limit": 500})).unwrap()["rows"].as_array().unwrap().clone();
    all.into_iter().filter(|r| r["manufacturer_part_no"] == pn).collect()
}

/// The one row that buys `pn`.
fn row(h: &mut H, pn: &str) -> Value {
    let mut found = rows(h, pn);
    assert_eq!(found.len(), 1, "{pn}: {found:?}");
    found.remove(0)
}

/// -K01, bought as CT-9A and described on the device alone, with accessories.
fn contactor(seed: u64, accessories: Value) -> H {
    let mut h = H::new(seed);
    h.run("place", json!({"symbol": "coil", "at": [40, 150], "tag": "K01"})).unwrap();
    h.run("setprop", json!({"device": "-K01", "key": "description", "value": "Pump contactor"})).unwrap();
    h.run("partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9A", "supplier": "Shop"})).unwrap();
    h.run("partline", json!({"device": "-K01", "add": accessories})).unwrap();
    h
}

#[test]
fn an_accessory_and_the_main_part_change_places_and_the_bom_buys_the_same() {
    let mut h = contactor(
        6201,
        json!([{"manufacturer_part_no": "AB-1", "description": "Aux block", "qty": 2, "pack_size": "5"}, {"manufacturer_part_no": "AB-2"}]),
    );
    let buys = |h: &mut H| {
        ["CT-9A", "AB-1", "AB-2"].map(|pn| {
            let r = row(h, pn);
            [&r["qty"], &r["description"], &r["supplier"], &r["pack_size"]].map(ToString::to_string)
        })
    };
    let before = buys(&mut h);
    let said = h.run("partline", json!({"device": "-K01", "line": 1, "main": true})).unwrap();
    assert_eq!(said["lines"], json!([0, 1]), "{said}");
    let doc = h.cfg(|p| p.ledger.document().clone());
    let d = doc.devices().values().next().unwrap();
    assert_eq!(d.manufacturer_part_no(), Some("AB-1"));
    assert_eq!(d.accessories.iter().map(|a| a.line.manufacturer_part_no().unwrap()).collect::<Vec<_>>(), ["CT-9A", "AB-2"], "in its place");
    assert_eq!(buys(&mut h), before);
    // The same call puts them back.
    h.run("partline", json!({"device": "-K01", "line": 1, "main": true})).unwrap();
    assert_eq!(
        h.cfg(|p| p.ledger.document().devices().values().next().unwrap().manufacturer_part_no().map(str::to_string)).as_deref(),
        Some("CT-9A")
    );
    // With no main part, the line only moves up.
    h.run("partset", json!({"device": "-K01", "remove": true})).unwrap();
    h.run("partline", json!({"device": "-K01", "line": 1, "main": true})).unwrap();
    assert_eq!(h.cfg(|p| p.ledger.document().devices().values().next().unwrap().accessories.len()), 1);
    assert!(h.run("partline", json!({"device": "-K01", "line": 7, "main": true})).is_err());
}

#[test]
fn a_connectors_half_is_bought_with_its_supplier_quantity_and_pack() {
    let mut h = H::new(6202);
    let at = json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [100, 100]});
    let x = h.run("connector", at).unwrap()["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": x, "key": "tag", "value": "X10"})).unwrap();
    for (half, pn) in [("S", "SKT-4"), ("P", "PLG-4")] {
        h.run("partset", json!({"device": format!("-X10.{half}"), "manufacturer": "Generic", "manufacturer_part_no": pn})).unwrap();
    }
    h.run("partset", json!({"device": "-X10.P", "supplier": "Shop", "qty": "2", "pack_size": "1, 5"})).unwrap();
    // A supplier part number set for every use of the part reaches the half.
    h.run("partfield", json!({"manufacturer_part_no": "PLG-4", "field": "supplier_part_no", "value": "A-77"})).unwrap();
    let plug = row(&mut h, "PLG-4");
    assert_eq!(
        [&plug["qty"], &plug["supplier"], &plug["pack_size"], &plug["supplier_part_no"]],
        [&json!(2), &json!("Shop"), &json!("1, 5"), &json!("A-77")]
    );
    assert_eq!(row(&mut h, "SKT-4")["supplier"], "", "the other half keeps its own");
    // Left out, it is not listed and nobody asks for its part.
    h.run("partset", json!({"device": "-X10.P", "remove": true})).unwrap();
    h.run("partset", json!({"device": "-X10.P", "on_bom": "left_out"})).unwrap();
    assert!(rows(&mut h, "PLG-4").is_empty());
    let checks = h.run("checks", json!({"limit": 500})).unwrap()["checks"].to_string();
    assert!(!checks.contains("no-part"), "{checks}");
}

#[test]
fn an_items_tag_is_on_its_bom_row_and_two_items_may_share_it() {
    let mut h = H::new(6203);
    for tag in ["-WD1", "-WD1"] {
        h.run("bomitem", json!({"tag": tag, "description": "Trunking", "manufacturer_part_no": "TR-60", "qty": 2, "unit": "m"})).unwrap();
    }
    let untagged = h.run("bomitem", json!({"description": "Trunking", "manufacturer_part_no": "TR-60", "qty": 1, "unit": "m"})).unwrap();
    let r = row(&mut h, "TR-60");
    assert_eq!((&r["qty"], &r["tags"]), (&json!(5), &json!("-WD01")), "{r}");
    // A provisional tag is a device's; a blank one is no tag.
    assert!(h.run("bomitem", json!({"item": untagged["item"], "set": {"tag": "-WD?2"}})).is_err());
    let items = h.cfg(|p| p.ledger.document().loose_parts().values().filter(|p| p.tag.is_none()).count());
    assert_eq!(items, 1);
}

#[test]
fn a_strips_accessory_an_enclosure_and_a_gland_type_are_ticked_as_consumables() {
    use super::consumables::bom;
    use ecad_electrical::reports::Group;
    let mut h = H::new(6204);
    h.run("place", json!({"symbol": "terminal_block", "at": [40, 40], "tag": "X01"})).unwrap();
    let strip = h.doc().devices().keys().next().unwrap().hex();
    h.run("accessory", json!({"strip": strip, "at": "start", "add": ["end_stop"]})).unwrap();
    h.run("strippart", json!({"strip": strip, "item": "end_stop", "manufacturer_part_no": "ES-1", "on_bom": "consumables"})).unwrap();
    h.run("designationadd", json!({"aspect": "location", "code": "CP1"})).unwrap();
    h.run("designationadd", json!({"aspect": "location", "code": "FIELD"})).unwrap();
    h.run("enclosure", json!({"location": "+CP1", "manufacturer_part_no": "ENC-1", "on_bom": "consumables"})).unwrap();
    let ticks = |on: Value, used: Value| json!({"catalogue": "gland", "name": "M20", "fields": {"manufacturer_part_no": "GL-20", "on_bom": on, "consumable": used}});
    h.run("setstyle", ticks(Value::Null, json!("yes"))).unwrap();
    h.run("cablenew", json!({"cores": "4G", "length": 5, "to": {"location": "+FIELD", "gland": "M20"}})).unwrap();
    let used_up = |h: &mut H, pn: &str| bom(h, Group::Part).iter().find(|r| r.manufacturer_part_no.as_deref() == Some(pn)).map(|r| r.consumable());
    for pn in ["ES-1", "ENC-1", "GL-20"] {
        assert_eq!(used_up(&mut h, pn), Some(true), "{pn}");
    }
    // Included and not a consumable, then not included.
    h.run("setstyle", ticks(json!("yes"), json!("no"))).unwrap();
    assert_eq!(used_up(&mut h, "GL-20"), Some(false));
    h.run("setstyle", ticks(json!("no"), Value::Null)).unwrap();
    assert_eq!(used_up(&mut h, "GL-20"), None);
}

#[test]
fn a_strips_part_is_bought_as_many_times_as_typed_and_in_its_packs() {
    let mut h = H::new(6205);
    h.run("stripnew", json!({"offer": "6+2PE"})).unwrap();
    let strip = h.doc().devices().keys().next().unwrap().hex();
    h.run("partset", json!({"device": strip, "manufacturer_part_no": "FT-4", "qty": "2", "pack_size": "10"})).unwrap();
    h.run("strippart", json!({"project": true, "item": "PE", "manufacturer_part_no": "PE-4", "qty": 3, "pack_size": "5"})).unwrap();
    for (pn, qty, pack_size) in [("FT-4", 12, "10"), ("PE-4", 6, "5")] {
        let r = row(&mut h, pn);
        assert_eq!((&r["qty"], &r["pack_size"]), (&json!(qty), &json!(pack_size)), "{r}");
    }
    h.run("strippart", json!({"strip": strip, "item": "PE", "qty": 1})).unwrap();
    assert_eq!(row(&mut h, "PE-4")["qty"], 2, "the strip's own over the project's");
    // Another part takes neither the number nor the pack of the project's.
    h.run("strippart", json!({"strip": strip, "item": "PE", "qty": null, "manufacturer_part_no": "PE-9"})).unwrap();
    let other = row(&mut h, "PE-9");
    assert_eq!((&other["qty"], other["pack_size"].as_str().unwrap_or_default()), (&json!(2), ""), "{other}");
    for bad in [json!({"device": strip, "unit": "m"}), json!({"device": strip, "qty": "1.5"})] {
        assert!(h.run("partset", bad).is_err());
    }
}

#[test]
fn jumper_bars_of_one_part_from_two_suppliers_say_both() {
    let mut h = H::new(6206);
    h.run("stripnew", json!({"offer": "8"})).unwrap();
    let strip = h.doc().devices().keys().next().unwrap().hex();
    for (n, positions, supplier) in [(1, "1-2", "Shop"), (2, "4-5", "Depot")] {
        h.run("jumperbar", json!({"strip": strip, "positions": positions})).unwrap();
        h.run("strippart", json!({"strip": strip, "jumper_bar": n, "manufacturer_part_no": "JB-10", "supplier": supplier, "pack_size": "1"}))
            .unwrap();
    }
    use super::consumables::bom;
    use ecad_electrical::reports::{Agreed, Group};
    let rows: Vec<_> = bom(&mut h, Group::Part).into_iter().filter(|r| r.manufacturer_part_no.as_deref() == Some("JB-10")).collect();
    let [one] = rows.as_slice() else { panic!("{rows:?}") };
    let Some(Agreed::Differ(said)) = &one.supplier else { panic!("{one:?}") };
    assert!(said.contains("Shop (jumper bar 1)") && said.contains("Depot (jumper bar 2)"), "{said}");
}
