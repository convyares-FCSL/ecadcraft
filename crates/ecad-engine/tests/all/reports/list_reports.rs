//! The device list, the terminal list and the I/O list as reports (docs/user/reports.md): their rows, their page, their file
//! and a release's.

use std::sync::Arc;

use ecad_electrical::pages::generated::{Laid, too_many_columns};
use ecad_electrical::releases::release::{LISTS, page_table};
use ecad_electrical::reports::Table;
use ecad_electrical::reports::kept::Listed;
use ecad_model::objects::report::{DEVICE_LIST, IO_LIST, TERMINAL_LIST, all_ready_made, shipped_name};
use ecad_model::{DeviceId, GenKind, PageId, ReportId, Word as _};
use serde_json::json;

use crate::common::{H, id, place};

fn listed(h: &mut H, id: ReportId) -> Arc<Listed> {
    let doc = h.doc();
    h.cfg(|p| p.reports().listed(&doc, id)).unwrap()
}

/// Each row's cells under `columns`.
fn cells(t: &Table, columns: &[&str]) -> Vec<Vec<String>> {
    let at = |n: &str| t.headers.iter().position(|h| *h == n).unwrap_or_else(|| panic!("{n} in {:?}", t.headers));
    t.rows.iter().map(|r| columns.iter().map(|c| r[at(c)].text.clone()).collect()).collect()
}

/// A page of the ready-made list `name`, its file, and how it is laid out.
fn page_of(h: &mut H, name: &str) -> (PageId, Table, Laid) {
    let page: PageId = id(&h.run("newpage", json!({"report": name})).unwrap(), "page");
    let doc = h.doc();
    let file = h.cfg(|p| page_table(&doc, page, p.reports_with_pages())).unwrap().1;
    let laid = h.cfg(|p| Laid::of(&doc, page, GenKind::Report, Some(p.reports_with_pages())));
    (page, file, laid)
}

/// The file of the release's list `slot`.
fn released(h: &mut H, slot: &str) -> Option<Table> {
    let doc = h.doc();
    let list = LISTS.iter().find(|s| s.id == slot).unwrap_or_else(|| panic!("no {slot} in a release"));
    h.cfg(|p| list.table(&doc, p.reports()))
}

/// A device at `at`, tagged and in `location`.
fn device(h: &mut H, symbol: &str, tag: &str, location: &str, at: (f64, f64)) -> DeviceId {
    let d: DeviceId = id(&place(h, symbol, at), "device");
    for (key, value) in [("tag", tag), ("location", location)] {
        h.run("setprop", json!({"device": d.hex(), "key": key, "value": value})).unwrap();
    }
    d
}

#[test]
fn the_device_list_has_every_device_drawn_or_not_with_its_part() {
    let mut h = H::new(0x10_0601);
    let k = device(&mut h, "coil", "-K1", "+CP1", (100.0, 100.0));
    device(&mut h, "lamp", "-P1", "+CP2", (150.0, 100.0));
    h.run("partset", json!({"device": k.hex(), "manufacturer": "Acme", "manufacturer_part_no": "C-24"})).unwrap();
    h.run("ecadduplicate", json!({"device": k.hex()})).unwrap();
    let l = listed(&mut h, DEVICE_LIST);
    let rows = cells(&l.table, &["Tag", "Manufacturer", "Manufacturer Part No", "Page"]);
    assert_eq!(rows.iter().map(|r| r[0].as_str()).collect::<Vec<_>>(), ["-K01", "-K02", "-P01"]);
    assert_eq!(rows[0][1..3], ["Acme", "C-24"]);
    assert!(!rows[0][3].is_empty() && rows[1][3] == "not drawn", "{rows:?}");
    // One place, and one kind: what a page is told.
    let made = h.run("newpage", json!({"new_report": {"copy": "Device list", "where": {"location": "+CP2"}}})).unwrap();
    let doc = h.doc();
    let of = doc.pages()[&id(&made, "page")].kind.report().unwrap();
    assert_eq!(cells(&listed(&mut h, of).table, &["Tag"]), [["-P01"]]);
}

#[test]
fn every_wire_on_a_clamp_reads_across_to_its_own_target() {
    let mut h = H::new(0x10_0602);
    for (tag, x) in [("-P1", 100.0), ("-P2", 140.0)] {
        device(&mut h, "lamp", tag, "+FIELD", (x, 260.0));
        h.run("wire", json!({"points": [[x, 255], [x, 100]]})).unwrap();
    }
    let strip = h.run("terminalblocks", json!({"from": [95, 200], "to": [145, 200]})).unwrap()["strip"].clone();
    // A second wire onto the first terminal's lower clamp, to a third lamp.
    device(&mut h, "lamp", "-P3", "+FIELD", (100.0, 95.0));
    h.run("setprop", json!({"device": strip, "key": "location", "value": "+CP1"})).unwrap();
    let l = listed(&mut h, TERMINAL_LIST);
    let rows = cells(&l.table, &["Clamp 1 target", "Terminal", "Clamp 2 target"]);
    assert_eq!(rows.iter().map(|r| r[1].as_str()).collect::<Vec<_>>(), ["1", "2"]);
    assert!(rows.iter().flatten().any(|c| c.contains("-P01:")) && rows.iter().flatten().any(|c| c.contains("-P03:")), "{rows:?}");
    let (_, file, laid) = page_of(&mut h, "Terminal list");
    assert_eq!(file.headers[..2], ["Strip", "Location"], "a file has no headings, so the strip is a column");
    let heading = &l.headings[0].1.text;
    assert!(heading.contains("+CP1") && heading.contains("2 drawn"), "{heading}");
    let middle = l.table.headers.iter().position(|c| *c == "Terminal").unwrap();
    assert_eq!(l.table.headers[middle - 1], "Clamp 1 wire");
    let target = &rows[0][0];
    assert!(laid.rows.iter().any(|r| r.cells.contains(target)), "{target} is on the page");
}

#[test]
fn the_io_list_is_the_same_on_its_page_in_its_file_and_in_a_release() {
    let mut h = H::numbered(0x10_0603);
    for (key, x) in [("plccpu", 50.0), ("plcdi", 100.0), ("plcdq", 140.0)] {
        place(&mut h, key, (x, 400.0));
    }
    let slot = listed(&mut h, IO_LIST);
    assert_eq!(slot.table.rows.len(), 32, "every channel, wired or not");
    assert_eq!(slot.headings.len(), 2, "a heading for each slot");
    let (page, file, _) = page_of(&mut h, "I/O list");
    assert_eq!(Some(file.clone()), released(&mut h, "io-list"));
    assert!(file.headers.contains(&"Slot tag") && file.headers.contains(&"State"), "{:?}", file.headers);
    // The page is a report like any other: its columns and its filter are its own.
    h.run("report", json!({"page": page.hex(), "filter": [{"field": "plc_type", "test": {"contains": "DQ"}}]})).unwrap();
    let doc = h.doc();
    let kept = h.cfg(|p| page_table(&doc, page, p.reports_with_pages())).unwrap().1;
    assert_eq!(kept.rows.len(), 16);
    assert_eq!(released(&mut h, "io-list"), Some(file), "the release's stays whole");
}

#[test]
fn a_release_has_the_devices_and_the_terminals_only_where_there_are_some() {
    let mut h = H::new(0x10_0604);
    for slot in ["devices", "terminals", "io-list"] {
        assert_eq!(released(&mut h, slot), None, "{slot}");
    }
    device(&mut h, "coil", "-K1", "+CP1", (100.0, 100.0));
    assert_eq!(released(&mut h, "devices").unwrap().rows.len(), 1);
    assert_eq!(released(&mut h, "terminals"), None);
}

#[test]
fn a_page_with_more_columns_than_fit_says_which_to_untick_and_cuts_no_text() {
    let mut h = H::new(0x10_0605);
    let far = "A lamp whose description is far longer than any column of this page is wide";
    let lamp = device(&mut h, "lamp", "-P1", "+CP1", (100.0, 260.0));
    h.run("setprop", json!({"device": lamp.hex(), "key": "description", "value": far})).unwrap();
    h.run("wire", json!({"points": [[100, 255], [100, 100]]})).unwrap();
    // Every report fits its sheet as it comes.
    for id in all_ready_made() {
        let (page, ..) = page_of(&mut h, shipped_name(id).unwrap());
        assert_eq!(too_many_columns(&h.doc(), page), [0usize; 0], "{:?}", shipped_name(id));
    }
    let (page, ..) = page_of(&mut h, "Device list");
    let words = ecad_model::objects::report::DeviceColumn::WORDS;
    let all: Vec<_> = words.iter().map(|w| json!({"field": w})).collect();
    h.run("report", json!({"page": page.hex(), "columns": all})).unwrap();
    let off = too_many_columns(&h.doc(), page);
    assert!(!off.is_empty() && !off.contains(&0), "{off:?}");
    let link = words.iter().position(|w| *w == "link");
    assert_eq!(off.last().copied(), link, "a user field with no name is not on the page");
    // Nothing on it is cut, and its text is as high as on any other page.
    let doc = h.doc();
    let parts = h.cfg(|p| ecad_engine::pages::generated::parts_of(&doc, page, Some(p.reports_with_pages())));
    let texts: Vec<&str> =
        parts.iter().filter_map(|p| if let ecad_canvas::doc::EntityKind::Text(t) = &p.kind { Some(&*t.value) } else { None }).collect();
    assert!(!texts.iter().any(|t| t.ends_with('\u{2026}')), "{texts:?}");
    for word in far.split(' ') {
        assert!(texts.iter().any(|t| t.contains(word)), "{word}: {texts:?}");
    }
    // Without those columns the others have the width they need.
    let left: Vec<_> = all.iter().enumerate().filter(|(i, _)| !off.contains(i)).map(|(_, c)| c.clone()).collect();
    h.run("report", json!({"page": page.hex(), "columns": left})).unwrap();
    assert!(too_many_columns(&h.doc(), page).is_empty());
}
