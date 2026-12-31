//! Rows of a report that say the same as one line (docs/user/reports.md, "Rows that say the same"): what is joined, what is
//! added up, and what stays a line of its own.

use std::sync::Arc;

use ecad_electrical::reports::Table;
use ecad_electrical::reports::kept::Listed;
use ecad_model::ReportId;
use ecad_model::objects::report::PARTS_LIST;
use serde_json::{Value, json};

use crate::common::{H, id, place};

fn listed(h: &mut H, id: ReportId) -> Arc<Listed> {
    let doc = h.doc();
    h.cfg(|p| p.reports().listed(&doc, id)).unwrap()
}

/// A report made as `choices` say.
fn report(h: &mut H, choices: Value) -> ReportId {
    id(&h.run("report", choices).unwrap(), "report")
}

/// Every cell of `t`, a missing value as `!?`.
fn texts(t: &Table) -> Vec<Vec<String>> {
    let text = |c: &ecad_electrical::reports::Cell| if c.flag.is_some() { format!("!{}", c.text) } else { c.text.clone() };
    t.rows.iter().map(|r| r.iter().map(text).collect()).collect()
}

fn columns(words: &[&str]) -> Value {
    words.iter().map(|w| json!({"field": w})).collect()
}

/// Wires between two lamps each, with the size and the length typed on it.
fn wires(h: &mut H, of: &[(&str, &str)]) -> Vec<String> {
    let mut made = Vec::new();
    for (i, (size, length)) in of.iter().enumerate() {
        let x = 50.0 + 20.0 * i as f64;
        place(h, "lamp", (x, 260.0));
        place(h, "lamp", (x, 195.0));
        let made_now = h.run("wire", json!({"points": [[x, 255], [x, 200]]})).unwrap();
        let w = made_now["wire"].as_str().unwrap_or_else(|| panic!("{made_now}")).to_string();
        for (key, value) in [("size", size), ("length", length)].into_iter().filter(|(_, v)| !v.is_empty()) {
            h.run("setprop", json!({"wire": w, "key": key, "value": value})).unwrap();
        }
        made.push(w);
    }
    made
}

#[test]
fn wires_that_say_the_same_are_one_line_with_their_lengths_added_up() {
    let mut h = H::new(0x10_0701);
    let made = wires(&mut h, &[("1.5", "2"), ("0.75", "1"), ("1.5", "3.5"), ("1.5", ""), ("1.5", "")]);
    let of = report(&mut h, json!({"copy": "Wire list", "columns": columns(&["cross_section", "length"]), "sort": []}));
    let before = listed(&mut h, of);
    assert_eq!((before.table.rows.len(), before.joined_into()), (5, None));

    h.run("report", json!({"report": of.hex(), "join": true})).unwrap();
    let l = listed(&mut h, of);
    assert_eq!(l.table.headers.last(), Some(&"Qty"), "how many wires each line stands for");
    // A wire with no length is never hidden in a sum.
    let mut lines = texts(&l.table);
    lines.sort();
    assert_eq!(lines, [["0.75", "1", "1"], ["1.5", "", "2"], ["1.5", "5.5", "2"]]);
    assert_eq!(l.joined_into(), Some((5, 3)));
    let firsts: Vec<&String> = l.table.rows.iter().map(|r| &r[0].text).collect();
    let mut order: Vec<&String> = before.table.rows.iter().map(|r| &r[0].text).collect();
    order.dedup();
    assert_eq!(firsts[0], order[0], "in the order of the first of them");
    let covers = l.covers.last().unwrap().english();
    assert!(covers.contains("5 rows joined into 3"), "the page says it: {covers}");
    assert_eq!(texts(&l.file_table()), texts(&l.table), "the file is the page");

    // An agent reads the same lines, each with the id of its first wire.
    let rows = h.run("wirelist", json!({"report": of.hex()})).unwrap()["rows"].as_array().unwrap().clone();
    let mut counts: Vec<u64> = rows.iter().map(|r| r["qty"].as_u64().unwrap()).collect();
    counts.sort_unstable();
    assert_eq!(counts, [1, 2, 2]);
    assert!(rows.iter().all(|r| made.iter().any(|w| r.to_string().contains(w))), "{rows:?}");

    h.run("report", json!({"report": of.hex(), "join": false})).unwrap();
    assert_eq!(listed(&mut h, of).table, before.table, "each wire has its row again");
}

#[test]
fn rows_under_two_headings_or_of_two_tags_are_two_lines_and_a_hidden_column_does_not_count() {
    let mut h = H::new(0x10_0702);
    wires(&mut h, &[("1.5", "2"), ("0.75", "2"), ("1.5", "4"), ("0.75", "2")]);
    // Grouped by its size, no two sizes are one line; the wires' numbers and places are hidden and do not count.
    let choices = json!({"copy": "Wire list", "columns": columns(&["wire_type"]), "group": {"field": "cross_section"}, "join": true});
    let of = report(&mut h, choices);
    let l = listed(&mut h, of);
    assert_eq!(l.headings.len(), 2);
    assert_eq!(texts(&l.file_table()), [["0.75", "", "2"], ["1.5", "", "2"]]);
    assert_eq!((l.rows_of(0), l.rows_of(1)), (0..2, 2..4));
    // A tag is a row's own.
    h.run("report", json!({"report": of.hex(), "columns": columns(&["wire_number"])})).unwrap();
    for (tag, x) in [("-K1", 300.0), ("-K2", 340.0)] {
        let d = place(&mut h, "coil", (x, 100.0))["device"].clone();
        h.run("setprop", json!({"device": d, "key": "tag", "value": tag})).unwrap();
    }
    let devices = report(&mut h, json!({"copy": "Device list", "columns": columns(&["tag", "device_type"]), "join": true}));
    assert_eq!(listed(&mut h, devices).table.rows.len(), 10, "eight lamps and two coils");
    h.run("report", json!({"report": devices.hex(), "columns": columns(&["device_type"])})).unwrap();
    let coils: Vec<String> = texts(&listed(&mut h, devices).table).into_iter().map(|r| r[1].clone()).collect();
    assert_eq!(coils, ["2", "8"], "the coils, then the lamps");
}

#[test]
fn a_missing_value_is_joined_with_a_missing_value_alone() {
    let mut h = H::new(0x10_0703);
    for (description, manufacturer) in [("Clip", None), ("Label", None), ("Tie", Some("?"))] {
        let mut item = json!({"description": description, "qty": "2"});
        if let Some(m) = manufacturer {
            item["manufacturer"] = json!(m);
        }
        h.run("bomitem", item).unwrap();
    }
    let of = report(&mut h, json!({"copy": "Purchase list", "columns": columns(&["manufacturer", "qty"]), "join": true}));
    let mut lines = texts(&listed(&mut h, of).table);
    lines.sort();
    assert_eq!(lines, [["!?", "4"], ["?", "2"]], "a manufacturer somebody typed as ? is no missing one");
}

#[test]
fn a_joined_parts_list_adds_up_in_one_unit_and_every_part_keeps_its_item_number() {
    let mut h = H::new(0x10_0704);
    let mut devices = Vec::new();
    for (i, number) in ["CT-1", "CT-2", "CT-3"].into_iter().enumerate() {
        let d = place(&mut h, "coil", (50.0 + 40.0 * i as f64, 100.0))["device"].clone();
        h.run("partset", json!({"device": d, "manufacturer": "Generic", "manufacturer_part_no": number})).unwrap();
        devices.push(d);
    }
    h.run("bomitem", json!({"description": "Duct", "qty": "2.5", "unit": "m", "manufacturer": "Generic", "manufacturer_part_no": "D-1"})).unwrap();
    // No column of its own says how many: the parts list's Qty does, put last.
    h.run("report", json!({"report": "Parts list", "no_group": true, "columns": columns(&["item", "manufacturer"]), "join": true})).unwrap();
    let l = listed(&mut h, PARTS_LIST);
    assert_eq!(l.table.headers, ["Item", "Manufacturer", "Qty"]);
    let mut lines: Vec<Vec<String>> = texts(&l.table).into_iter().map(|r| r[1..].to_vec()).collect();
    lines.sort();
    assert_eq!(lines, [["Generic", "2.5 m"], ["Generic", "3"]], "pieces and metres are two lines");
    let numbers: Vec<String> = texts(&l.table).into_iter().map(|r| r[0].clone()).collect();
    assert_eq!(numbers, ["1", "2"], "numbered as the page prints them");
    // What a panel layout says of a part is the line it is on.
    let line = l.table.rows.iter().position(|r| r[2].text == "3").unwrap() + 1;
    let doc = h.doc();
    let items = h.cfg(|p| p.reports().item_numbers(&doc));
    assert_eq!(items.len(), devices.len());
    assert!(items.values().all(|n| *n == [line]), "{items:?}");
}

#[test]
fn packs_are_added_up_part_by_part_and_an_order_somebody_typed_keeps_its_line() {
    let mut h = H::new(0x10_0705);
    for number in ["F-1", "F-2", "F-3"] {
        let item = json!({"description": "Clip", "qty": "3", "manufacturer": "Generic", "manufacturer_part_no": number});
        h.run("bomitem", item).unwrap();
        h.run("partfield", json!({"manufacturer": "Generic", "manufacturer_part_no": number, "field": "pack_size", "value": "5"})).unwrap();
    }
    let of = report(&mut h, json!({"copy": "Purchase list", "columns": columns(&["description", "qty", "order_qty"]), "join": true}));
    assert_eq!(texts(&listed(&mut h, of).table), [["Clip", "9", "3 packs of 5"]], "a pack of each, not two packs for nine");
    let doc = h.doc();
    let row = h.cfg(|p| p.reports().listed(&doc, of)).unwrap();
    let ecad_electrical::reports::kept::RowsOf::Parts(_, rows) = &row.of else { panic!("a list of parts") };
    let typed = rows[1].id.clone().unwrap();
    h.run("bomorder", json!({"row": typed, "order": "20"})).unwrap();
    let mut lines = texts(&listed(&mut h, of).table);
    lines.sort();
    assert_eq!(lines, [["Clip", "3", "20"], ["Clip", "6", "2 packs of 5"]]);
}
