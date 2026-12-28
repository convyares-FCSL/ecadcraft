//! The ruled BOM page on the demo (docs/user/reports.md, "The parts list as a report"): per group a heading and a ruled table with
//! a drawing pack's columns, one row per part with every tag that uses it, sub-parts after their device; grouped by
//! location, function, type or nothing.

use ecad_electrical::pages::generated::TRow;
use serde_json::{Value, json};

use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// The BOM page's laid rows and column names.
fn laid(h: &mut H) -> (Vec<String>, Vec<TRow>) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let d = p.ledger.document();
        let page = *d.page_order().iter().find(|x| d.pages()[*x].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)).unwrap();
        let l = ecad_electrical::pages::generated::Laid::of(d, page, ecad_model::GenKind::Report, Some(p.reports()));
        (l.cols.iter().map(|(n, _)| n.clone()).collect(), l.rows)
    })
    .unwrap()
}

/// Draw the parts list ruled, with every column a pack has.
fn ruled(h: &mut H) {
    let all = ["item", "tags", "description", "manufacturer", "manufacturer_part_no", "supplier", "supplier_part_no", "qty", "order_qty", "unit"];
    let columns: Vec<Value> = all.iter().map(|c| json!({"field": c})).collect();
    run(h, "report", json!({"report": "Parts list", "form": "ruled", "columns": columns}));
}

/// Group the parts list by `field`; `none` takes its headings off.
fn grouped(h: &mut H, field: &str) {
    let by =
        if field == "none" { json!({"report": "Parts list", "no_group": true}) } else { json!({"report": "Parts list", "group": {"field": field}}) };
    run(h, "report", by);
}

fn headings(rows: &[TRow]) -> Vec<String> {
    rows.iter().filter(|r| r.heading).filter_map(|r| r.cells.first().cloned()).collect()
}

/// The Tags column's cells, after Item.
fn tags(rows: &[TRow]) -> Vec<String> {
    rows.iter().filter(|r| r.marks.ruled && !r.marks.header).filter_map(|r| r.cells.get(1).cloned()).filter(|t| !t.is_empty()).collect()
}

#[test]
fn the_ruled_bom_page_has_the_pack_form() {
    let (_tmp, mut h, _) = demo("bom-ruled");
    let (cols, rows) = laid(&mut h);
    assert!(rows.iter().all(|r| !r.marks.ruled), "the list is the default");
    assert!(cols.iter().any(|c| c == "Manufacturer Part No"));
    ruled(&mut h);
    // The sensor and its plug, bought (a part-less device or run has no row).
    let doc = crate::pages::project_panel::doc(&mut h);
    let b01 = doc.components_tagged("-B01")[0];
    let plug = doc.sub_parts_of(b01).next().expect("-B01's plug").hex();
    let b01 = b01.hex();
    run(&mut h, "partset", json!({"device": b01, "manufacturer": "Generic", "manufacturer_part_no": "PROX-M12"}));
    run(&mut h, "setprop", json!({"device": plug, "key": "half.p.manufacturer_part_no", "value": "M12-PLUG-4"}));
    // And a rail, bought by the metre.
    let rail = crate::pages::project_panel::doc(&mut h).panel_items().iter().find(|(_, it)| it.is_rail()).map(|(id, _)| id.hex()).unwrap();
    run(&mut h, "rail", json!({"item": rail, "manufacturer_part_no": "TS35-2M", "manufacturer": "Generic"}));
    let (cols, rows) = laid(&mut h);
    for c in ["Item", "Tags", "Description", "Manufacturer", "Manufacturer Part No", "Supplier", "Supplier Part No", "Qty", "Unit"] {
        assert!(cols.iter().any(|x| x == c), "{c} in {cols:?}");
    }
    assert!(!cols.iter().any(|x| x == "Location" || x == "Function"), "optional columns are off");
    // A heading per location, each followed by its header row.
    assert!(headings(&rows).contains(&"+CP1".to_string()) && headings(&rows).contains(&"+FIELD".to_string()), "{:?}", headings(&rows));
    for (k, r) in rows.iter().enumerate().filter(|(_, r)| r.heading) {
        assert!(rows.get(k + 1).is_some_and(|n| n.marks.header), "a header under {:?}", r.cells);
    }
    // The sub-part follows its device; metres read in their unit.
    let t = tags(&rows);
    let at = |x: &str| t.iter().position(|y| y.starts_with(x)).unwrap_or_else(|| panic!("{x} in {t:?}"));
    assert!(at("-B01 X01") > at("-B01"), "{t:?}");
    let unit = cols.iter().position(|c| c == "Unit").unwrap();
    assert!(rows.iter().any(|r| r.cells.get(unit).is_some_and(|u| u == "m")) && rows.iter().any(|r| r.cells.get(unit).is_some_and(|u| u == "each")));

    // Grouped by device type, then by nothing (one table, no heading but the consumables' and, last, that of what has no part)
    grouped(&mut h, "device_type");
    let (_, rows) = laid(&mut h);
    assert!(headings(&rows).iter().any(|x| x == "Switching") && !headings(&rows).iter().any(|x| x.starts_with('+')), "{:?}", headings(&rows));
    grouped(&mut h, "none");
    let (_, rows) = laid(&mut h);
    let bought = rows.iter().position(|r| r.heading).unwrap_or(rows.len());
    assert_eq!(headings(&rows), ["Consumables", "No part chosen"], "the rail is a consumable");
    assert_eq!(rows[..bought].iter().filter(|r| r.marks.header).count(), 1);
    // The optional columns.
    let columns = json!([{"field": "tags"}, {"field": "description"}, {"field": "manufacturer"}, {"field": "manufacturer_part_no"}, {"field": "qty"}, {"field": "location"}]);
    run(&mut h, "report", json!({"report": "Parts list", "columns": columns}));
    assert!(laid(&mut h).0.iter().any(|c| c == "Location"));
}

#[test]
fn a_supplier_and_a_pack_reach_the_page_and_the_table() {
    let (_tmp, mut h, _) = demo("bom-supplier");
    // -K01's accessory: marker strips bought in packs of 10 from a supplier.
    let k1 = crate::pages::project_panel::doc(&mut h).components_tagged("-K01")[0].hex();
    run(
        &mut h,
        "partline",
        json!({"device": k1, "add": {"description": "Marker strip", "manufacturer_part_no": "MS-10", "qty": 2, "supplier": "Example Supplies", "pack_size": 10}}),
    );
    ruled(&mut h);
    let (cols, rows) = laid(&mut h);
    let col = |n: &str| cols.iter().position(|c| c == n).unwrap();
    let row = rows.iter().find(|r| r.cells.get(col("Manufacturer Part No")).is_some_and(|p| p == "MS-10")).expect("the line's row");
    assert_eq!(row.cells.get(col("Supplier")).map(String::as_str), Some("Example Supplies"));
    assert_eq!(row.cells.get(col("Unit")).map(String::as_str), Some("each"));
    assert_eq!(row.cells.get(col("Qty")).map(String::as_str), Some("2"), "what is needed, whatever it is sold in");
    assert_eq!(row.cells.get(col("Order qty")).map(String::as_str), Some("1 pack of 10"));
    // The BOM table and CSV show the supplier beside the article number.
    run(&mut h, "report", crate::common::parts_list_with(&["supplier", "supplier_part_no"]));
    let bom = run(&mut h, "bom", json!({"limit": 500}));
    assert!(bom.to_string().contains("Example Supplies"), "{bom}");
    // A pack is a whole number, of metres too: a reel.
    run(&mut h, "bomitem", json!({"description": "Wire", "qty": 2, "unit": "m", "pack_size": "25, 100"}));
    let e = h.state_mut().cad.run("bomitem", json!({"description": "Wire", "qty": 2, "pack_size": "2.5"})).unwrap_err().to_string();
    assert!(e.contains("whole number"), "{e}");
}
