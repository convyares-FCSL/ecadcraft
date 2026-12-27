//! The BOM page's Item column on the demo (docs/user/reports.md, "Item numbers"): its rows are numbered 1, 2, 3… in the
//! order it prints them, through every group, in either form and grouping; what is not a row of its own has no number.

use ecad_electrical::pages::generated::{Laid, TRow};
use serde_json::{Value, json};

use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

fn laid(h: &mut H) -> (Vec<String>, Vec<TRow>) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let d = p.ledger.document();
        let page = *d.page_order().iter().find(|x| d.pages()[*x].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)).unwrap();
        let l = Laid::of(d, page, ecad_model::GenKind::Report, Some(p.reports()));
        (l.cols.iter().map(|(n, _)| n.clone()).collect(), l.rows)
    })
    .unwrap()
}

/// Group the parts list by `field`; `none` takes its headings off.
fn grouped(h: &mut H, field: &str) {
    let by =
        if field == "none" { json!({"report": "Parts list", "no_group": true}) } else { json!({"report": "Parts list", "group": {"field": field}}) };
    run(h, "report", by);
}

/// The page's item numbers read from 1 with none left out, only on rows with a quantity or a part; how many there are.
fn numbered(h: &mut H, what: &str) -> usize {
    let (cols, rows) = laid(h);
    let at = |name: &str| cols.iter().position(|c| c == name).unwrap_or_else(|| panic!("{what}: {name} in {cols:?}"));
    let (item, qty) = (at("Item"), at("Qty"));
    let unbought = rows.iter().position(|r| r.heading && r.cells[0] == "No part chosen").unwrap_or(rows.len());
    let mut n = 0;
    for (i, r) in rows.iter().enumerate().filter(|(_, r)| !r.heading && !r.marks.header) {
        let cell = |c: usize| r.cells.get(c).map_or("", String::as_str);
        if i < unbought && !cell(qty).is_empty() {
            n += 1;
            assert_eq!(cell(item), n.to_string(), "{what}: {:?}", r.cells);
        } else {
            assert_eq!(cell(item), "", "{what}: {:?}", r.cells);
        }
    }
    n
}

#[test]
fn the_bom_pages_rows_are_numbered_in_the_order_it_prints_them() {
    let (_tmp, mut h, _) = demo("bom-items");
    run(&mut h, "partset", json!({"device": "-Q01", "manufacturer": "Generic", "manufacturer_part_no": "ISO-3"}));
    // A rail cut from a stock length has its cuts on lines of their own.
    let rail = crate::pages::project_panel::doc(&mut h).panel_items().iter().find(|(_, it)| it.is_rail()).map(|(id, _)| id.hex()).unwrap();
    run(&mut h, "rail", json!({"item": rail, "manufacturer_part_no": "TS35-2M", "manufacturer": "Generic", "stock_length": "2"}));
    let list = numbered(&mut h, "list");
    assert!(list > 3, "{list}");
    run(&mut h, "partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "ONE-OF-A-KIND"}));
    run(&mut h, "report", json!({"report": "Parts list", "form": "ruled"}));
    for group in ["location", "function", "device_type", "none"] {
        grouped(&mut h, group);
        assert!(numbered(&mut h, group) > 3, "{group}");
    }
}
