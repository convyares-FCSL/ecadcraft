//! Terminals ▸ Terminal list, PLC ▸ I/O list and Devices on the demo (docs/user/reports.md): the rows on screen, and each list
//! put on its page. Pictures are written when `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::devices::list as devices;
use ecad_app::reports::to_page::{Aspect, GO, NOTE, PUSH};
use ecad_app::shell::{ListsView, Workspace};
use ecad_model::objects::report::{self, DEVICE_LIST, IO_LIST, TERMINAL_LIST};
use ecad_model::{PageId, ReportId};

use super::orders::{click, picture};
use crate::canvas::mouse::Deltas;
use crate::common::ById as _;
use crate::pages::project_panel::doc;
use crate::plc::counts_on_the_demo::{H, demo, run};
use crate::plc::iolist_on_the_demo::nodes;
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

fn show(h: &mut H, v: ListsView) {
    h.state_mut().show_project_tab(v);
    h.run_steps(8);
}

fn last_page(h: &mut H) -> PageId {
    *doc(h).page_order().last().unwrap()
}

/// How many rows the page's report has.
fn rows_on(h: &mut H, page: PageId) -> usize {
    let d = doc(h);
    let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    o.listed(&d, d.pages()[&page].kind.report().unwrap()).unwrap().table.rows.len()
}

#[test]
fn the_terminal_list_and_the_io_list_have_every_row_and_go_to_their_pages() {
    let (_tmp, mut h) = demo(Deltas::default());
    nodes(&mut h);
    for (v, id) in [(ListsView::TerminalList, TERMINAL_LIST), (ListsView::IoList, IO_LIST)] {
        show(&mut h, v);
        let n = h.state().dialogs.reports.as_ref().unwrap().plain(v).unwrap().rows().len();
        assert!(n > 0, "{v:?}");
        click(&mut h, PUSH);
        let page = last_page(&mut h);
        assert_eq!(doc(&mut h).pages()[&page].kind.report(), Some(id), "nothing is chosen, so it is the list as it is shipped");
        assert_eq!(rows_on(&mut h, page), n);
        show(&mut h, v);
        // A search is the person's until Update page gives it to the page.
        let word = "zzz-nothing";
        h.state_mut().dialogs.reports.as_mut().unwrap().plain_mut(v).unwrap().table_mut().query = word.into();
        h.run_steps(4);
        assert_eq!(rows_on(&mut h, page), n);
        assert!(h.query_by_id(NOTE).is_some(), "the head says the page shows another choice");
        click(&mut h, PUSH);
        click(&mut h, GO);
        assert_eq!(rows_on(&mut h, page), 0);
    }
}

/// A row picked is the slot in Properties, and a list that is read only says where its rows are changed.
#[test]
fn a_channel_picked_is_its_slot_in_properties() {
    let (_tmp, mut h) = demo(Deltas::default());
    nodes(&mut h);
    show(&mut h, ListsView::IoList);
    let l = h.state_mut().dialogs.reports.as_mut().unwrap().plain_mut(ListsView::IoList).unwrap();
    let slot = l.rows()[0].device;
    l.table_mut().selection.set([0]);
    h.run_steps(4);
    assert_eq!(h.state().panel.devices.selected, Some(slot));
    let last = h.state().dialogs.reports.as_ref().unwrap().plain(ListsView::IoList).unwrap().words();
    assert!(last.read_only.contains("PLC"));
}

#[test]
fn devices_go_to_a_page_with_the_columns_ticked_and_what_only_the_screen_has_is_said() {
    let (_tmp, mut h) = demo(Deltas::default());
    show(&mut h, ListsView::Devices);
    let n = h.state().panel.devices.list.entries.len();
    click(&mut h, PUSH);
    assert!(h.state().dialogs.to_page.is_none(), "nothing is chosen, so there is no box");
    let page = last_page(&mut h);
    assert_eq!((doc(&mut h).pages()[&page].kind.report(), rows_on(&mut h, page)), (Some(DEVICE_LIST), n));
    show(&mut h, ListsView::Devices);
    assert!(h.query_by_id(NOTE).is_none(), "the page shows the list as it is");
    // Grouped by location, and sorted by a column that is on the screen alone.
    let d = &mut h.state_mut().panel.devices;
    d.table.view.set_group(&d.source, Some(devices::LOCATION));
    d.table.view.set_sort(&d.source, Some((devices::DRAWN, ecad_widgets::table::Dir::Desc)));
    h.run_steps(4);
    click(&mut h, PUSH);
    let to = h.state().dialogs.to_page.as_ref().unwrap();
    assert_eq!(to.lines().iter().map(|l| l.0).collect::<Vec<_>>(), [Aspect::Group]);
    assert!(to.left_out.len() == 1 && to.left_out[0].contains("Current drawn"), "{:?}", to.left_out);
    click(&mut h, GO);
    let d = doc(&mut h);
    let of = report::report(&d, d.pages()[&page].kind.report().unwrap()).unwrap();
    let report::Lists::Devices(c) = &of.lists else { panic!("{of:?}") };
    assert_eq!(c.group.as_ref().map(|g| g.field), Some(report::DeviceColumn::Location));
}

/// Size and Mounting are on no page until they are ticked on the list; then the page and its files have them.
#[test]
fn size_and_mounting_ticked_on_the_devices_list_go_along_to_its_page_and_files() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let k = doc(&mut h).components_tagged("-K01")[0];
    for (key, value) in [("size", "45x90x75"), ("mounting", "rail")] {
        run(&mut h, "setprop", json!({"device": k.hex(), "key": key, "value": value})).unwrap();
    }
    let size = "Size W \u{d7} H \u{d7} D (mm)";
    let sheet = |h: &mut H, page: PageId| {
        let d = doc(h);
        let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
        // What Export writes, as CSV and as Excel.
        ecad_electrical::releases::release::page_table(&d, page, &o).unwrap().1
    };
    show(&mut h, ListsView::Devices);
    click(&mut h, PUSH);
    let usual = last_page(&mut h);
    assert!(!sheet(&mut h, usual).headers.iter().any(|c| [size, "Mounting"].contains(c)), "off as it comes");
    show(&mut h, ListsView::Devices);
    h.get_all_by_label("Columns").last().unwrap().click();
    h.run_steps(4);
    for title in [size, "Mounting"] {
        h.get_all_by_label(title).last().unwrap().click();
        h.run_steps(3);
    }
    h.get_by_label("Done").click();
    h.run_steps(4);
    click(&mut h, PUSH);
    assert!(h.state().dialogs.to_page.as_ref().unwrap().left_out.is_empty());
    click(&mut h, GO);
    let page = last_page(&mut h);
    let table = sheet(&mut h, page);
    let at = |name: &str| table.headers.iter().position(|c| *c == name).unwrap_or_else(|| panic!("{name}: {:?}", table.headers));
    let row = table.rows.iter().find(|r| r[at("Tag")].text == "-K01").unwrap();
    assert_eq!((&*row[at(size)].text, &*row[at("Mounting")].text), ("45 \u{d7} 90 \u{d7} 75", "rail"));
    assert!(ecad_electrical::reports::csv(&table, true).lines().next().unwrap().contains(size));
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(20);
    picture(&h, &deltas, "device-page-size-mounting.png");
}

/// The pictures of the lists and of their pages.
#[test]
fn pictures_of_the_lists_and_their_pages() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    nodes(&mut h);
    let all: [(ListsView, ReportId, &str); 3] =
        [(ListsView::Devices, DEVICE_LIST, "device"), (ListsView::TerminalList, TERMINAL_LIST, "terminal"), (ListsView::IoList, IO_LIST, "io")];
    for (v, id, name) in all {
        show(&mut h, v);
        picture(&h, &deltas, &format!("{name}-list.png"));
        click(&mut h, PUSH);
        let page = last_page(&mut h);
        assert_eq!(doc(&mut h).pages()[&page].kind.report(), Some(id));
        h.state_mut().choose_workspace(Workspace::Draw);
        h.state_mut().show_page(page).unwrap();
        h.run_steps(20);
        picture(&h, &deltas, &format!("{name}-page.png"));
        if let Some(dir) = crate::pages::project_panel::shots() {
            let number = ecad_electrical::references::cables::page_number(&doc(&mut h), page);
            let path = dir.join(format!("{name}-page.pdf"));
            crate::plc::counts_on_the_demo::run(&mut h, "printbook", serde_json::json!({"scope": {"pages": number}, "path": path.to_string_lossy()}))
                .unwrap();
        }
    }
}

#[test]
fn the_page_card_names_the_columns_to_untick_when_they_do_not_fit() {
    use ecad_app::reports::report_choices::TOO_MANY;
    use ecad_model::Word as _;
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    show(&mut h, ListsView::Devices);
    click(&mut h, PUSH);
    let page = last_page(&mut h);
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(8);
    assert!(h.query_by_id(TOO_MANY).is_none(), "it fits as it comes");
    // Each place of the circuits once: a footprint on the panel layout is no place to look a device up.
    let d = doc(&mut h);
    let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let table = o.listed(&d, DEVICE_LIST).unwrap().table.clone();
    let at = table.headers.iter().position(|c| *c == "Page").unwrap();
    for row in &table.rows {
        let places: Vec<&str> = row[at].text.split(", ").collect();
        let once: std::collections::BTreeSet<&str> = places.iter().copied().collect();
        assert!(!places.contains(&"?") && once.len() == places.len(), "{places:?}");
    }
    let all: Vec<_> = report::DeviceColumn::WORDS.iter().map(|w| serde_json::json!({"field": w})).collect();
    crate::plc::counts_on_the_demo::run(&mut h, "report", serde_json::json!({"page": page.hex(), "columns": all})).unwrap();
    crate::inspector::tabs::only(&mut h, ecad_app::shell::cards::Card::Page);
    h.run_steps(8);
    assert!(h.query_by_id(TOO_MANY).is_some());
    picture(&h, &deltas, "too-many-columns.png");
}
