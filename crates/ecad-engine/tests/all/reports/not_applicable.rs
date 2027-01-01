//! A cell whose column does not apply to its row says `- - -` on a report, on its page and in its files, and a blank one is still
//! to be filled (docs/user/workspace.md, "Blank cells").

use ecad_electrical::releases::release::page_table;
use ecad_electrical::reports::{Cell, Table, csv};
use ecad_model::objects::report::{DEVICE_LIST, IO_LIST, NOT_APPLICABLE, TERMINAL_LIST};
use ecad_model::{PageId, ReportId};
use serde_json::json;

use crate::common::{H, id, place};

fn listed(h: &mut H, id: ReportId) -> Table {
    let doc = h.doc();
    h.cfg(|p| p.reports().listed(&doc, id)).unwrap().table.clone()
}

/// The cells under `column`, a row each.
fn column(t: &Table, column: &str) -> Vec<Cell> {
    let at = t.headers.iter().position(|h| *h == column).unwrap_or_else(|| panic!("{column} in {:?}", t.headers));
    t.rows.iter().map(|r| r[at].clone()).collect()
}

fn tagged(h: &mut H, symbol: &str, tag: &str, at: (f64, f64)) {
    let d = id::<ecad_model::DeviceId>(&place(h, symbol, at), "device");
    h.run("setprop", json!({"device": d.hex(), "key": "tag", "value": tag})).unwrap();
}

/// A breaker with no rating typed is still to be rated; a push button has none to give until one is typed.
#[test]
fn a_rating_is_blank_where_one_is_missing_and_said_not_to_apply_where_there_is_none() {
    let mut h = H::new(0x33_0001);
    tagged(&mut h, "mcb1", "-F1", (100.0, 100.0));
    tagged(&mut h, "pbno", "-S1", (140.0, 100.0));
    let columns = json!([{"field": "tag"}, {"field": "rating"}]);
    let page: PageId = id(&h.run("newpage", json!({"report": "Device list"})).unwrap(), "page");
    h.run("report", json!({"page": page.hex(), "columns": columns})).unwrap();
    let doc = h.doc();
    let file = h.cfg(|p| page_table(&doc, page, p.reports_with_pages())).unwrap().1;
    let ratings = column(&file, "Rating");
    assert_eq!(ratings.iter().map(|c| (c.text.as_str(), c.not_applicable)).collect::<Vec<_>>(), [("", false), (NOT_APPLICABLE, true)]);
    // As it is shown, in either file: a `.csv` has a `'` before it, as before every cell a spreadsheet could take for a formula.
    let text = csv(&file, true);
    assert!(text.contains(",'- - -\r\n"), "{text}");
    let sheet = file.sheet("Devices");
    assert_eq!(sheet.rows[1][1], ecad_electrical::lists::xlsx::Value::Text(NOT_APPLICABLE.into()));

    // Neither has a value for a filter to find.
    h.run("report", json!({"page": page.hex(), "filter": [{"field": "rating", "test": "is_blank"}]})).unwrap();
    let doc = h.doc();
    assert_eq!(h.cfg(|p| page_table(&doc, page, p.reports_with_pages())).unwrap().1.rows.len(), 2);
}

/// A list saved from ECAD and read back changes nothing where a column does not apply.
#[test]
fn a_list_read_back_takes_it_as_nothing() {
    let mut h = H::new(0x33_0002);
    tagged(&mut h, "pbno", "-S1", (100.0, 100.0));
    // As a workbook has it, and as a `.csv`.
    let r = h.run("importlist", json!({"text": "Tag,Manufacturer,Manufacturer Part No,Description\n-S01,- - -,'- - -,Start\n"})).unwrap();
    let doc = h.doc();
    let d = doc.devices().values().next().unwrap();
    assert_eq!(d.description.as_ref().map(ToString::to_string).as_deref(), Some("Start"), "{r}");
    assert!(d.main.is_none(), "no manufacturer called {NOT_APPLICABLE}");
}

#[test]
fn a_wire_in_no_cable_has_no_cable_or_core() {
    let mut h = H::new(0x33_0003);
    h.run("wire", json!({"points": [[100, 100], [100, 200]]})).unwrap();
    let doc = h.doc();
    let wires = h.cfg(|p| p.reports().on_screen(&doc, ecad_model::objects::report::WIRE_LIST)).unwrap().table;
    for c in ["Cable", "Core"] {
        assert!(column(&wires, c).iter().all(|c| c.not_applicable), "{c}");
    }
    assert!(column(&wires, "Length (m)").iter().all(|c| c.text.is_empty()), "a length can still be typed");
}

#[test]
fn a_digital_channel_has_no_range_and_an_input_no_safe_state() {
    let mut h = H::numbered(0x33_0004);
    for (key, x) in [("plcdi", 100.0), ("plcdq", 140.0), ("plcai", 180.0)] {
        place(&mut h, key, (x, 400.0));
    }
    let l = {
        let doc = h.doc();
        h.cfg(|p| p.reports().on_screen(&doc, IO_LIST)).unwrap().table
    };
    let (types, ranges, safe) = (column(&l, "PLC type"), column(&l, "Range"), column(&l, "Safe state"));
    let of = |ty: &str, cells: &[Cell]| {
        let found: Vec<bool> = types.iter().zip(cells).filter(|(t, _)| t.text.contains(ty)).map(|(_, c)| c.not_applicable).collect();
        assert!(!found.is_empty() && found.iter().all(|x| *x == found[0]), "{ty}: {found:?}");
        found[0]
    };
    assert_eq!([of("DI", &ranges), of("DQ", &ranges), of("AI", &ranges)], [true, true, false]);
    assert_eq!([of("DI", &safe), of("DQ", &safe), of("AI", &safe)], [true, false, true]);
}

#[test]
fn a_terminal_with_no_fuse_has_no_rating() {
    let mut h = H::new(0x33_0005);
    place(&mut h, "terminal_block", (100.0, 100.0));
    place(&mut h, "terminal_block_fuse", (140.0, 100.0));
    let doc = h.doc();
    let t = h.cfg(|p| p.reports().on_screen(&doc, TERMINAL_LIST)).unwrap().table;
    let mut found: Vec<bool> = column(&t, "Rating").iter().map(|c| c.not_applicable).collect();
    found.sort_unstable();
    assert_eq!(found, [false, true]);
    assert!(!listed(&mut h, DEVICE_LIST).rows.is_empty());
}
