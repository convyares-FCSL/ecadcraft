//! The ruled BOM page on the demo (docs/user/reports.md, "BOM page form"): per group a heading and a ruled table with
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
        let page =
            *d.page_order().iter().find(|x| ecad_electrical::pages::generated::kind_of(d, **x) == Some(ecad_model::GenKind::BomLocation)).unwrap();
        let l = ecad_electrical::pages::generated::Laid::of(d, page, ecad_model::GenKind::BomLocation, p.kept_reports());
        (l.cols.iter().map(|(n, _)| n.clone()).collect(), l.rows)
    })
    .unwrap()
}

fn headings(rows: &[TRow]) -> Vec<String> {
    rows.iter().filter(|r| r.heading).filter_map(|r| r.cells.first().cloned()).collect()
}

fn tags(rows: &[TRow]) -> Vec<String> {
    rows.iter().filter(|r| r.marks.ruled && !r.marks.header).filter_map(|r| r.cells.first().cloned()).filter(|t| !t.is_empty()).collect()
}

#[test]
fn the_ruled_bom_page_has_the_pack_form() {
    let (mut h, _, _) = demo("bom-ruled");
    let (cols, rows) = laid(&mut h);
    assert!(rows.iter().all(|r| !r.marks.ruled), "the list is the default");
    assert!(cols.iter().any(|c| c == "Part number"));
    run(&mut h, "setdefault", json!({"key": "bom.page.form", "value": "ruled"}));
    let (cols, rows) = laid(&mut h);
    for c in ["Tag", "Description", "Manufacturer", "Manufacturer Part No", "Supplier", "Supplier Part No", "Qty", "Unit"] {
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

    // Grouped by device type, then by nothing (one table, no heading).
    run(&mut h, "setdefault", json!({"key": "bom.page.group", "value": "type"}));
    let (_, rows) = laid(&mut h);
    assert!(headings(&rows).iter().any(|x| x == "Switching") && !headings(&rows).iter().any(|x| x.starts_with('+')), "{:?}", headings(&rows));
    run(&mut h, "setdefault", json!({"key": "bom.page.group", "value": "none"}));
    let (_, rows) = laid(&mut h);
    assert!(headings(&rows).is_empty() && rows.iter().filter(|r| r.marks.header).count() == 1);
    // The optional columns.
    run(&mut h, "setdefault", json!({"key": "bom.page.column.location", "value": "yes"}));
    assert!(laid(&mut h).0.iter().any(|c| c == "Location"));
}
