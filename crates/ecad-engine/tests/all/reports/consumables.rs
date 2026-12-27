//! The BOM's Consumables and the parts cut from stock (docs/user/reports.md, "Consumables" and "Parts cut from stock"):
//! rail, trunking and busbar by what they are, anything else by its tick; whole pieces bought, by location for each
//! location and by part for all together. The kept report model equals a rebuild after every step.

use crate::common::{H, id, place};

use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{BomRow, BomView, Group};
use ecad_model::PanelItemId;
use serde_json::{Value, json};

/// A panel layout page of `location` with one rail of part RAIL-35 for each length.
fn rails(h: &mut H, location: &str, lengths: &[f64]) -> Vec<PanelItemId> {
    h.run("designationadd", json!({"aspect": "location", "code": location})).unwrap();
    h.run("newpage", json!({"location": location})).unwrap();
    let rail = |h: &mut H, (i, l): (usize, &f64)| {
        let from = [10.0, 100.0 + 80.0 * i as f64];
        let part = json!({"location": location, "from": from, "length": l, "manufacturer": "Generic", "manufacturer_part_no": "RAIL-35"});
        id(&h.run("rail", part).unwrap(), "item")
    };
    lengths.iter().enumerate().map(|x| rail(h, x)).collect()
}

fn stock(h: &mut H, items: &[PanelItemId], length: Value) {
    for i in items {
        h.run("rail", json!({"item": i, "stock_length": length})).unwrap();
    }
}

/// A contactor bought as CT-9, at `location`.
fn contactor(h: &mut H, x: f64, location: &str) -> String {
    let d = place(h, "coil", (x, 100.0))["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": d, "key": "location", "value": location})).unwrap();
    h.run("partset", json!({"device": d, "manufacturer": "Generic", "manufacturer_part_no": "CT-9"})).unwrap();
    d
}

/// The kept BOM rows, equal to a rebuild's in every grouping.
pub(crate) fn bom(h: &mut H, g: Group) -> Vec<BomRow> {
    h.run("bom", json!({})).unwrap();
    let (kept, built) = h.cfg(|p| (p.reports().clone(), ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK)));
    for g in [Group::Location, Group::Part] {
        for nested in [false, true] {
            let v = BomView { nested, setup: kept.view.setup, ..BomView::default() };
            assert_eq!(kept.bom_with(g, nested), built.bom_with(g, nested), "{g:?} nested {nested}");
            assert_eq!(kept.bom_table_with(g, v.clone(), true), built.bom_table_with(g, v, true), "{g:?} nested {nested}: the CSV");
        }
        assert_eq!(kept.bom_count(g), kept.bom_with(g, false).len(), "{g:?}: the count is the rows listed");
    }
    let doc = h.doc();
    let listed = |o: &ReportModels| o.listed(&doc, ecad_model::objects::report::PARTS_LIST).unwrap();
    assert_eq!(listed(&kept).table, listed(&built).table);
    h.checks_as_built("consumables");
    kept.bom_with(g, false)
}

/// The rows of part `pn` in one table: quantity and cuts.
fn bought(rows: &[BomRow], pn: &str) -> Vec<(String, Option<String>)> {
    let of = rows.iter().filter(|r| r.manufacturer_part_no.as_deref() == Some(pn));
    of.map(|r| (r.qty_text(), r.stock.as_ref().map(|s| s.cuts_text()))).collect()
}

fn too_long(h: &mut H) -> Vec<Value> {
    h.run("checks", json!({"kinds": ["cut-too-long"], "limit": 50})).unwrap()["checks"].as_array().cloned().unwrap_or_default()
}

/// The CSV's cell of the first row of part `pn` under `column`.
fn csv(h: &mut H, pn: &str, column: &str) -> String {
    h.run("bom", json!({})).unwrap();
    let t = h.cfg(|p| p.reports().bom_table_with(Group::Part, BomView::default(), true));
    let at = |n: &str| t.headers.iter().position(|x| *x == n).unwrap_or_else(|| panic!("no column {n}: {:?}", t.headers));
    let row = t.rows.iter().find(|r| r[at("Manufacturer Part No")].text == pn).unwrap_or_else(|| panic!("no row {pn}"));
    row[at(column)].text.clone()
}

/// +CP1 cuts 1.2, 0.45 and 0.45 m, two pieces of 2 m; +CP2 cuts 0.7 and 0.7 m, one. Together 1.2 + 0.7 and
/// 0.7 + 0.45 + 0.45 come from two.
#[test]
fn each_location_buys_its_own_pieces_and_by_part_all_are_cut_together() {
    let mut h = H::new(0x38_01);
    let mut all = rails(&mut h, "+CP1", &[450.0, 1200.0, 450.0]);
    all.extend(rails(&mut h, "+CP2", &[700.0, 700.0]));
    // No stock length: metres, as many as are cut.
    let rows = bom(&mut h, Group::Part);
    assert_eq!(bought(&rows, "RAIL-35"), [("3.5 m".to_string(), None)]);
    stock(&mut h, &all, json!("2 m"));
    let rows = bom(&mut h, Group::Location);
    let cp = |n: &str, cuts: &str| (n.to_string(), Some(cuts.to_string()));
    let at: Vec<_> = rows.iter().filter(|r| r.stock.is_some()).map(|r| r.location.as_deref()).collect();
    assert_eq!(at, [Some("+CP1"), Some("+CP2")]);
    assert_eq!(bought(&rows, "RAIL-35"), [cp("2 \u{d7} 2 m", "cut 1.2 m, 0.45 m, 0.45 m"), cp("1 \u{d7} 2 m", "cut 0.7 m, 0.7 m")]);
    let rows = bom(&mut h, Group::Part);
    assert_eq!(bought(&rows, "RAIL-35"), [("2 \u{d7} 2 m".to_string(), Some("cut 1.2 m, 0.7 m, 0.7 m, 0.45 m, 0.45 m".to_string()))]);
    // A saw cut's loss counts once it is typed; here each piece still has room for it.
    h.run("setdefault", json!({"key": "bom.saw_cut", "value": 3})).unwrap();
    assert_eq!(bought(&bom(&mut h, Group::Part), "RAIL-35")[0].0, "2 \u{d7} 2 m");
    // A longer rail, and a rail gone, are cut again.
    h.run("rail", json!({"item": all[4], "length": 1300})).unwrap();
    assert_eq!(bought(&bom(&mut h, Group::Part), "RAIL-35")[0].0, "3 \u{d7} 2 m", "1.3, 1.2, 0.7, 0.45 and 0.45 m are 4.1 m");
    h.run("undo", json!({})).unwrap();
    assert_eq!(bought(&bom(&mut h, Group::Part), "RAIL-35")[0].0, "2 \u{d7} 2 m");
    stock(&mut h, &all, Value::Null);
    assert_eq!(bought(&bom(&mut h, Group::Part), "RAIL-35"), [("3.5 m".to_string(), None)]);
}

/// One part typed in upper and in lower case is one part: the metres add up, and its cuts come from the same pieces.
#[test]
fn a_consumable_typed_in_two_cases_is_one_row_and_is_cut_together() {
    let mut h = H::new(0x38_08);
    let all = rails(&mut h, "+CP1", &[700.0, 500.0, 600.0]);
    h.run("rail", json!({"item": all[1], "manufacturer": "GENERIC", "manufacturer_part_no": "rail-35"})).unwrap();
    for (length, qty) in [(Value::Null, "1.8 m"), (json!(2), "1 \u{d7} 2 m")] {
        stock(&mut h, &all, length);
        for group in [Group::Location, Group::Part] {
            let rows = bom(&mut h, group);
            let same = |r: &&BomRow| r.manufacturer_part_no.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("RAIL-35"));
            let of: Vec<_> = rows.iter().filter(same).map(|r| (r.qty_text(), r.consumable(), r.manufacturer_part_no.as_deref())).collect();
            assert_eq!(of, [(qty.to_string(), true, Some("RAIL-35"))], "{group:?}");
        }
    }
}

#[test]
fn a_saw_cut_typed_can_take_a_piece_more() {
    let mut h = H::new(0x38_02);
    let all = rails(&mut h, "+CP1", &[1200.0, 400.0, 400.0]);
    stock(&mut h, &all, json!(2));
    assert_eq!(bought(&bom(&mut h, Group::Part), "RAIL-35")[0].0, "1 \u{d7} 2 m");
    h.run("setdefault", json!({"key": "bom.saw_cut", "value": 2})).unwrap();
    assert_eq!(bought(&bom(&mut h, Group::Part), "RAIL-35")[0].0, "2 \u{d7} 2 m");
}

#[test]
fn a_cut_longer_than_its_stock_length_is_a_checks_row() {
    let mut h = H::new(0x38_03);
    let all = rails(&mut h, "+CP1", &[1200.0, 450.0]);
    stock(&mut h, &all, json!(1));
    assert_eq!(bought(&bom(&mut h, Group::Location), "RAIL-35")[0].0, "3 \u{d7} 1 m", "enough to cover it, and one for the other");
    let rows = too_long(&mut h);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].to_string().contains("1.2 m"), "{rows:?}");
    // It attracts attention only, and goes when the length is right.
    stock(&mut h, &all, json!(2));
    bom(&mut h, Group::Location);
    assert!(too_long(&mut h).is_empty());
}

#[test]
fn consumables_are_what_a_run_is_and_what_is_ticked_after_the_devices() {
    let mut h = H::new(0x38_04);
    let all = rails(&mut h, "+CP1", &[500.0]);
    let k = contactor(&mut h, 100.0, "+CP1");
    contactor(&mut h, 150.0, "+CP2");
    h.run("partline", json!({"device": k, "add": {"manufacturer_part_no": "AUX-1", "manufacturer": "Generic"}})).unwrap();
    let ties = h.run("bomitem", json!({"description": "Cable ties", "manufacturer_part_no": "A-TIE", "location": "+CP1"})).unwrap()["item"].clone();
    let order = |h: &mut H, g: Group| -> Vec<(String, bool)> {
        bom(h, g).iter().map(|r| (r.manufacturer_part_no.clone().unwrap_or_default(), r.consumable())).collect()
    };
    let is = |h: &mut H, pn: &str| order(h, Group::Part).iter().any(|(p, c)| p == pn && *c);
    assert!(is(&mut h, "RAIL-35") && !is(&mut h, "A-TIE") && !is(&mut h, "AUX-1"), "a rail by what it is, the rest when ticked");
    h.run("bomitem", json!({"item": ties, "set": {"on_bom": "consumables"}})).unwrap();
    h.run("partline", json!({"device": k, "line": 1, "set": {"on_bom": "consumables"}})).unwrap();
    for g in [Group::Location, Group::Part] {
        let rows = order(&mut h, g);
        let first = rows.iter().position(|(_, c)| *c).expect("consumables");
        assert!(rows[first..].iter().all(|(_, c)| *c), "{g:?}: after every device, together: {rows:?}");
        assert_eq!(rows.len() - first, 3, "{g:?}: {rows:?}");
    }
    assert_eq!(csv(&mut h, "A-TIE", "Consumable"), "yes");
    assert_eq!(csv(&mut h, "CT-9", "Consumable"), "");
    // One part used both ways is two rows: the buyer's filter finds what was ticked.
    h.run("partset", json!({"device": k, "on_bom": "consumables"})).unwrap();
    assert_eq!(order(&mut h, Group::Part).iter().filter(|(p, _)| p == "CT-9").count(), 2);
    // The tick is cleared for a rail too, and emptied it is what the rail is again.
    h.run("rail", json!({"item": all[0], "on_bom": "listed"})).unwrap();
    assert!(!is(&mut h, "RAIL-35"));
    h.run("rail", json!({"item": all[0], "on_bom": null})).unwrap();
    assert!(is(&mut h, "RAIL-35"));
}

/// A main part among the Consumables with no part number is a row of its own there, and its device's lines are listed
/// once: under their own tag with the devices.
#[test]
fn the_lines_of_a_consumable_main_part_are_listed_once() {
    let mut h = H::new(0x38_06);
    let k = contactor(&mut h, 100.0, "+CP1");
    h.run("partset", json!({"device": k, "manufacturer": "Generic", "manufacturer_part_no": null, "on_bom": "consumables"})).unwrap();
    h.run("partline", json!({"device": k, "add": {"manufacturer_part_no": "AUX-1", "manufacturer": "Generic"}})).unwrap();
    h.run("setdefault", json!({"key": "bom.lines", "value": "nested"})).unwrap();
    bom(&mut h, Group::Location);
    let rows = h.cfg(|p| p.reports().bom(Group::Location));
    assert_eq!(bought(&rows, "AUX-1"), [("1".to_string(), None)], "{rows:?}");
}

/// The sheets of the BOM page are counted without its rows: both halves of a connector among the Consumables, one bought
/// as a contactor there is, are listed under that heading and counted there.
#[test]
fn a_connector_among_the_consumables_is_counted_where_it_is_listed() {
    let mut h = H::new(0xC0A);
    let coil = contactor(&mut h, 30.0, "+CP1");
    let x = h.run("connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [100, 200]})).unwrap()["device"].clone();
    h.run("setlocation", json!({"device": x, "value": "+CP1"})).unwrap();
    for half in ["-X01.P", "-X01.S"] {
        h.run("partset", json!({"device": half, "manufacturer": "Generic", "manufacturer_part_no": "CT-9"})).unwrap();
    }
    for d in [json!(coil), x] {
        h.run("partset", json!({"device": d, "on_bom": "consumables"})).unwrap();
    }
    let rows = bom(&mut h, Group::Location);
    assert_eq!(bought(&rows, "CT-9"), [("3".to_string(), None)], "{rows:#?}");
    assert!(rows.iter().filter(|r| r.manufacturer_part_no.as_deref() == Some("CT-9")).all(BomRow::consumable));
}

#[test]
fn a_stock_length_is_for_what_is_counted_in_metres() {
    let mut h = H::new(0x38_05);
    let k = contactor(&mut h, 100.0, "+CP1");
    let e = h.run("partset", json!({"device": k, "stock_length": 2})).unwrap_err().to_string();
    assert!(e.contains("metres"), "{e}");
    h.run("partset", json!({"device": k, "unit": "m", "qty": "0.251", "stock_length": "1"})).unwrap();
    assert_eq!(bought(&bom(&mut h, Group::Part), "CT-9"), [("1 \u{d7} 1 m".to_string(), Some("cut 0.251 m".to_string()))]);
    assert_eq!(csv(&mut h, "CT-9", "Cut lengths"), "0.251 m");
    assert_eq!(csv(&mut h, "CT-9", "Qty"), "1");
    for bad in [json!(0), json!(-1), json!("two"), json!(100_000)] {
        assert!(h.run("partset", json!({"device": k, "stock_length": bad})).is_err(), "{bad}");
    }
}

/// Two wires of a type that names a ferrule take four, a third of another type that names the same one two more: one row
/// among the Consumables. A cable's core adds none, nor does a line with a free end, and nothing is asked for.
#[test]
fn a_wire_types_ferrule_is_a_consumable_one_to_each_end_on_a_point() {
    let mut h = H::new(0x38_20);
    let wire = |h: &mut H, y: f64, potential: &str| {
        h.points_at(&[(0.0, y), (60.0, y)]);
        h.run("wire", json!({"points": [[0, y], [60, y]], "potential": potential})).unwrap()["wire"].clone()
    };
    let first = wire(&mut h, 20.0, "24V");
    wire(&mut h, 40.0, "24V");
    wire(&mut h, 60.0, "0V");
    let checks = |h: &mut H| h.run("checks", json!({})).unwrap()["checks"].clone();
    let asked = checks(&mut h);
    let ferrule = |h: &mut H, of: &str, pn: Value| {
        // The whole part in one call.
        let fields = json!({
            "ferrule_manufacturer": "Generic", "ferrule_manufacturer_part_no": pn, "ferrule_supplier": "Example Supplies", "ferrule_supplier_part_no": "EX-1005",
            "ferrule_description": "Ferrule 0.5 mm², white, with an insulating collar", "ferrule_pack_size": 100,
        });
        h.run("setstyle", json!({"catalogue": "wire", "id": of, "fields": fields})).unwrap();
    };
    let row = |h: &mut H| {
        let rows: Vec<BomRow> = bom(h, Group::Location).into_iter().filter(|r| r.manufacturer_part_no.as_deref() == Some("FE-1")).collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
        (rows[0].qty_text(), rows[0].order_printed().english(), rows[0].consumable())
    };
    ferrule(&mut h, "dc24", json!("FE-1"));
    assert_eq!(row(&mut h), ("4".into(), "1 pack of 100".into(), true));
    ferrule(&mut h, "dc0", json!("FE-1"));
    assert_eq!(row(&mut h).0, "6");
    let cells = h.cfg(|p| p.reports().bom_table_with(Group::Location, BomView::default(), true));
    assert!(cells.rows.iter().flatten().all(|c| !c.flag.as_ref().is_some_and(|f| f.contains("location"))), "no location is missing");
    assert_eq!(checks(&mut h), asked, "and nothing is asked for");
    h.points_at(&[(0.0, 80.0)]);
    h.run("wire", json!({"points": [[0, 80], [60, 80]], "potential": "24V"})).unwrap();
    assert_eq!(row(&mut h).0, "6", "a line with a free end is no wire yet");
    h.run("cableadd", json!({"wires": [first]})).unwrap();
    assert_eq!(row(&mut h).0, "4", "a core is no wire to end with one");
    for of in ["dc24", "dc0"] {
        let clear = json!({
            "ferrule_manufacturer": null, "ferrule_manufacturer_part_no": null, "ferrule_supplier": null, "ferrule_supplier_part_no": null,
            "ferrule_description": null, "ferrule_pack_size": null,
        });
        h.run("setstyle", json!({"catalogue": "wire", "id": of, "fields": clear})).unwrap();
    }
    assert_eq!(bom(&mut h, Group::Part).iter().filter(|r| r.consumable()).count(), 0);
}
