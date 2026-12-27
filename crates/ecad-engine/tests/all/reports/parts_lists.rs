//! The parts list and the purchase list as reports (docs/user/reports.md, "The purchase list"): a part has one row, or one
//! under each value it is used with, with the quantity that belongs there; a field of a part is written wherever it is used.

use ecad_electrical::reports::kept::{Listed, RowsOf};
use ecad_model::ReportId;
use ecad_model::objects::report::{PARTS_LIST, PURCHASE_LIST, PartColumn};
use serde_json::{Value, json};

use crate::common::{H, place};

/// Coils of one part, each as `(supplier, location)`.
fn bought(h: &mut H, of: &[(&str, &str)]) -> Vec<String> {
    let mut made = Vec::new();
    for (i, (supplier, location)) in of.iter().enumerate() {
        let d = place(h, "coil", (50.0 + 40.0 * i as f64, 100.0))["device"].as_str().unwrap().to_string();
        let mut p = json!({"device": d, "manufacturer": "Generic", "manufacturer_part_no": "CT-9"});
        if !supplier.is_empty() {
            p["supplier"] = json!(supplier);
        }
        h.run("partset", p).unwrap();
        h.run("setprop", json!({"device": d, "key": "location", "value": location})).unwrap();
        made.push(d);
    }
    made
}

fn listed(h: &mut H, id: ReportId, by: Option<PartColumn>) -> Listed {
    let doc = h.doc();
    h.cfg(|p| p.reports().parts_on_screen(&doc, id, Some(by))).unwrap()
}

/// The rows of CT-9: what each is under, and its cells in `columns`.
fn rows(l: &Listed, columns: &[&str]) -> Vec<Vec<String>> {
    let at = |n: &str| l.table.headers.iter().position(|h| *h == n).unwrap_or_else(|| panic!("{n} in {:?}", l.table.headers));
    let under = |i: usize| l.headings.iter().rfind(|(from, _)| *from <= i).map(|(_, c)| c.text.clone()).unwrap_or_default();
    let of = |(i, r): (usize, &Vec<ecad_electrical::reports::Cell>)| {
        std::iter::once(under(i)).chain(columns.iter().map(|c| r[at(c)].text.clone())).collect::<Vec<_>>()
    };
    l.table.rows.iter().enumerate().filter(|(_, r)| r[at("Manufacturer Part No")].text == "CT-9").map(of).collect()
}

#[test]
fn a_part_from_two_suppliers_has_a_row_under_each_and_one_with_the_total() {
    let mut h = H::new(0x10_0401);
    bought(&mut h, &[("Shop A", "+CP1"), ("Shop B", "+CP1"), ("Shop A", "+CP2"), ("", "+CP2")]);
    let l = listed(&mut h, PURCHASE_LIST, None);
    assert!(!l.table.headers.contains(&"Tags"), "no device is named until it is ticked: {:?}", l.table.headers);
    assert_eq!(rows(&l, &["Qty", "Supplier"]), [["", "4", "?"]], "one row with the total, and no one supplier");
    let l = listed(&mut h, PURCHASE_LIST, Some(PartColumn::Supplier));
    assert_eq!(rows(&l, &["Qty", "Supplier"]), [["Shop A", "2", "Shop A"], ["Shop B", "1", "Shop B"], ["(blank)", "1", ""]]);
    let l = listed(&mut h, PURCHASE_LIST, Some(PartColumn::Location));
    assert_eq!(rows(&l, &["Qty"]), [["+CP1", "2"], ["+CP2", "2"]]);
    let l = listed(&mut h, PURCHASE_LIST, Some(PartColumn::Manufacturer));
    assert_eq!(rows(&l, &["Qty"]), [["Generic", "4"]]);
}

#[test]
fn a_page_and_its_file_have_the_rows_of_the_list() {
    let mut h = H::new(0x10_0402);
    bought(&mut h, &[("Shop A", "+CP1"), ("Shop B", "+CP2")]);
    let page = h.run("newpage", json!({"report": "Purchase list"})).unwrap()["page"].clone();
    h.run("report", json!({"page": page, "group": {"field": "supplier"}, "columns": [{"field": "manufacturer_part_no"}, {"field": "qty"}]})).unwrap();
    let doc = h.doc();
    let id = doc.pages().values().find_map(|p| p.kind.report()).unwrap();
    assert_ne!(id, PURCHASE_LIST, "the page has a report of its own; the ready-made one stays");
    let l = h.cfg(|p| p.reports().listed(&doc, id)).unwrap();
    assert_eq!(rows(&l, &["Qty"]), [["Shop A", "1"], ["Shop B", "1"]]);
    let file = l.file_table();
    assert_eq!(file.headers, ["Supplier", "Manufacturer Part No", "Qty"], "a file has no headings, so what it is grouped by is a column");
    assert_eq!(file.rows[1].iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["Shop B", "CT-9", "1"]);
}

#[test]
fn a_field_of_a_part_is_written_wherever_it_is_used_in_one_step() {
    let mut h = H::new(0x10_0403);
    let made = bought(&mut h, &[("Shop A", "+CP1"), ("Shop B", "+CP1"), ("", "+CP2")]);
    h.run("partline", json!({"device": made[0], "add": {"manufacturer": "Generic", "manufacturer_part_no": "CT-9"}})).unwrap();
    h.run("bomitem", json!({"description": "Spare", "manufacturer": "Generic", "manufacturer_part_no": "CT-9"})).unwrap();
    // The same number of another manufacturer, and of none, is another part.
    h.run("bomitem", json!({"description": "Other", "manufacturer": "Other", "manufacturer_part_no": "CT-9"})).unwrap();
    h.run("bomitem", json!({"description": "Nobody's", "manufacturer_part_no": "CT-9"})).unwrap();
    let texts = |h: &mut H, column: &str| {
        let l = listed(h, PURCHASE_LIST, None);
        let mut r = rows(&l, &["Manufacturer", column]);
        r.sort();
        r
    };
    let fields =
        [("supplier", "Supplier", "Shop C"), ("supplier_part_no", "Supplier Part No", "77-1"), ("description", "Description", "Contactor, 9 A")];
    for (field, column, value) in fields {
        let (head, before) = (h.head(), texts(&mut h, column));
        let v = h.run("partfield", json!({"manufacturer_part_no": "CT-9", "manufacturer": "Generic", "field": field, "value": value})).unwrap();
        assert_eq!((v["parts"].clone(), h.head()), (json!(5), head + 1), "{field}: {v}");
        let after = texts(&mut h, column);
        assert!(after.contains(&vec![String::new(), "Generic".into(), value.into()]), "{field}: {after:?}");
        assert_eq!(after.iter().filter(|r| r[2] == value).count(), 1, "{field}: only that manufacturer's: {after:?}");
        h.cmdline("u");
        assert_eq!(texts(&mut h, column), before, "{field}: undone at once");
        h.cmdline("redo");
    }
    let v = h.run("partfield", json!({"manufacturer_part_no": "CT-9", "manufacturer": "", "field": "supplier", "value": "Shop D"})).unwrap();
    assert_eq!(v["parts"], 1, "a blank manufacturer is only the part with none: {v}");
    // Blank clears it; a value the field does not take is refused.
    h.run("partfield", json!({"manufacturer_part_no": "CT-9", "manufacturer": "Generic", "field": "supplier", "value": Value::Null})).unwrap();
    assert!(texts(&mut h, "Supplier").contains(&vec![String::new(), "Generic".into(), String::new()]));
    let e = h.run("partfield", json!({"manufacturer_part_no": "CT-9", "field": "datasheet", "value": "not an address"})).unwrap_err();
    assert!(e.contains("Datasheet"), "{e}");
}

#[test]
fn an_item_number_is_the_one_the_parts_lists_page_has() {
    let mut h = H::new(0x10_0404);
    bought(&mut h, &[("", "+CP1"), ("", "+CP2")]);
    h.run("bomitem", json!({"description": "Ties", "manufacturer_part_no": "TIE", "location": "+CP1"})).unwrap();
    let l = listed(&mut h, PARTS_LIST, None);
    let item = l.table.headers.iter().position(|h| *h == "Item").unwrap();
    let RowsOf::Parts(_, parts) = &l.of else { panic!("a list of parts") };
    let of = |pn: &str| l.table.rows[parts.iter().position(|r| r.manufacturer_part_no.as_deref() == Some(pn)).unwrap()][item].text.clone();
    assert_eq!((of("CT-9"), of("TIE")), ("1, 3".into(), "2".into()), "the page lists CT-9 under each cabinet");
}

#[test]
fn the_parts_lists_one_page_changes_the_list_itself_until_it_leaves_parts_out() {
    let mut h = H::new(0x10_0405);
    bought(&mut h, &[("Shop B", "+CP1"), ("Shop A", "+CP2")]);
    let page = h.run("newpage", json!({"report": "Parts list"})).unwrap()["page"].clone();
    let shows = |h: &mut H| h.doc().pages().values().filter_map(|p| p.kind.report()).collect::<Vec<_>>();
    // Its item numbers are on panels, so they are those of the page.
    h.run("report", json!({"page": page, "group": {"field": "supplier"}})).unwrap();
    assert_eq!(shows(&mut h), [PARTS_LIST]);
    let grouped = |h: &mut H| ecad_model::objects::report::report(&h.doc(), PARTS_LIST).unwrap().lists.words().group.unwrap().field;
    assert_eq!(serde_json::to_value(grouped(&mut h)).unwrap(), "supplier");
    // A page of one cabinet is another list: the project's BOM stays whole.
    h.run("report", json!({"page": page, "where": {"location": "+CP1"}})).unwrap();
    assert_ne!(shows(&mut h), [PARTS_LIST]);
    assert!(ecad_model::objects::report::report(&h.doc(), PARTS_LIST).unwrap().place == ecad_model::objects::report::Place::Project);
}
