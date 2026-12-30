//! On the demo's Devices, a cell whose column does not apply to its device says `- - -`, and the page of the same list says the
//! same of the same cells. The guide: docs/user/workspace.md, "Blank cells".

use ecad_app::shell::ListsView;
use ecad_model::objects::report::{DEVICE_LIST, NOT_APPLICABLE};
use ecad_widgets::table::{Cell, ColumnId, TableSource as _, Words};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

/// The demo with a PLC node, on Devices.
fn devices(tag: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(tag);
    h.state_mut().cad.run("plcadd", serde_json::json!({"symbol": "plccpu"})).unwrap();
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    (tmp, h)
}

fn column(h: &H, title: &str) -> ColumnId {
    let cols = h.state().panel.devices.source.columns();
    cols.iter().find(|c| c.title == title).unwrap_or_else(|| panic!("a column {title}")).id
}

#[test]
fn the_list_and_its_page_say_the_same_of_every_device() {
    let (_tmp, mut h) = devices("not-applicable");
    let d = doc(&mut h);
    let p = h.state().project().unwrap().clone();
    let page = p.read(&mut h.state_mut().cad.session, |p, _| p.reports().on_screen(&d, DEVICE_LIST)).unwrap().unwrap();
    let ecad_electrical::reports::kept::RowsOf::Devices(_, rows) = &page.of else { panic!("the device list") };
    let src = &h.state().panel.devices.source;
    // The screen's column and the page's.
    for (title, header) in
        [("Rating", "Rating"), ("Heat loss", "Heat loss"), ("Symbol name", "Symbol"), ("Symbols", "Page"), ("Manufacturer", "Manufacturer")]
    {
        let at = page.table.headers.iter().position(|h| *h == header).unwrap_or_else(|| panic!("{header}"));
        let col = column(&h, title);
        for (row, cells) in rows.iter().zip(&page.table.rows) {
            let seen = src.cell(row.device(), col);
            assert_eq!(seen == Cell::NotApplicable, cells[at].not_applicable, "{title} of {:?}: {seen:?}", row.entry.shown());
        }
    }
    // Both kinds of cell are there, and the file says what is shown.
    let rating = column(&h, "Rating");
    let of = |want: &Cell| src.keys().iter().filter(|k| src.cell(**k, rating) == *want).count();
    assert!(of(&Cell::NotApplicable) > 0 && of(&Cell::Empty) > 0);
    assert!(h.state().panel.devices.table.csv(src).contains(NOT_APPLICABLE));
}

/// A node of a PLC has no part and no place in a panel of its own.
#[test]
fn a_node_has_no_part_page_or_place_in_a_panel() {
    let (_tmp, mut h) = devices("not-applicable-node");
    let d = doc(&mut h);
    let node = *d.devices().iter().find(|(_, x)| x.device_type.is_collection()).expect("a PLC node").0;
    let src = &h.state().panel.devices.source;
    for title in ["Manufacturer", "Symbols", "Symbol name", "On panel"] {
        assert_eq!(src.cell(node, column(&h, title)), Cell::NotApplicable, "{title}");
    }
    assert!(src.cell(node, column(&h, "Tag")).text(&Words::default()).starts_with('-'), "it has its tag");
}
