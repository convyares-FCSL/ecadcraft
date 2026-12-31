//! Devices' tabs for its lists on the demo (docs/user/reports.md, "Where the lists are" and "The purchase list"): the parts list and the
//! purchase list each on a tab, and Export on the ribbon in place of the buttons over a list.

use ecad_app::lists::excel_dialog;
use ecad_app::shell::{ListsView, Tab, Workspace};
use eframe::egui::accesskit::Role;
use eframe::egui::{OutputCommand, Vec2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::orders::{click, demo_drawn, picture};
use crate::canvas::mouse::Deltas;
use crate::common::get_by_key;
use crate::shell::on_the_demo::{H, button, ribbon};

/// A click on the ribbon's tab `tab`.
fn open(h: &mut H, tab: Tab) {
    let bar = h.state().shell.slots.expect("laid out").ribbon;
    h.query_all_by_label(tab.label()).find(|n| bar.contains(n.rect().center())).unwrap_or_else(|| panic!("{tab:?}")).click();
    h.run_steps(8);
}

fn headers(h: &H) -> Vec<&'static str> {
    h.state().dialogs.reports.as_ref().unwrap().table().headers.clone()
}

/// The buttons whose names start with `words`.
fn named(h: &H, words: &str) -> usize {
    h.query_all_by_role(Role::Button).filter(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with(words))).count()
}

/// `kind` in Export's list.
fn export(h: &mut H, kind: &str) {
    ribbon(h, "Export");
    button(h, kind).click();
}

/// What Export ▸ CSV puts on the clipboard.
fn copied(h: &mut H) -> String {
    export(h, "CSV");
    for _ in 0..6 {
        h.step();
        let text = |c: &OutputCommand| if let OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None };
        if let Some(t) = h.output().platform_output.commands.iter().find_map(text) {
            return t;
        }
    }
    panic!("Export copies nothing");
}

#[test]
fn each_list_of_parts_has_its_tab_and_what_both_have_does_the_same() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    h.state_mut().set_workspace(Workspace::Devices);
    h.run_steps(4);
    assert_eq!(Workspace::Devices.tabs(), [Tab::Devices, Tab::PartsList, Tab::PurchaseList, Tab::Structure, Tab::View]);
    open(&mut h, Tab::PartsList);
    assert!(headers(&h).contains(&"Tags"), "{:?}", headers(&h));
    open(&mut h, Tab::PurchaseList);
    assert!(!headers(&h).contains(&"Tags"), "{:?}", headers(&h));
    assert!(!crate::common::has_key(&h, "ecad.reports.which.purchase list"), "the tabs are the only switch");
    // Grouped by supplier, then with a row for each part, from the ribbon.
    let grouped = |h: &H| h.state().dialogs.reports.as_ref().unwrap().list.parts.grouped();
    ribbon(&mut h, "By supplier");
    assert_eq!(grouped(&h), Some(ecad_model::objects::report::PartColumn::Supplier));
    ribbon(&mut h, "By part");
    assert_eq!(grouped(&h), None);
    // Each list keeps its own grouping, and Add item opens its line over either.
    for tab in [Tab::PartsList, Tab::PurchaseList] {
        open(&mut h, tab);
        assert_eq!(grouped(&h).is_none(), tab == Tab::PurchaseList, "{tab:?}");
        ribbon(&mut h, "Add item");
        assert!(crate::common::has_key(&h, ecad_app::reports::panel::ITEM_ENTRY), "{tab:?}");
        button(&h, "Cancel").click();
        h.run_steps(4);
    }
}

#[test]
fn export_on_the_ribbon_does_what_the_buttons_over_a_list_did() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    for list in ListsView::ALL.into_iter().chain([ListsView::Checks]) {
        h.state_mut().show_project_tab(list);
        h.run_steps(8);
        assert_eq!((named(&h, "Copy as CSV"), named(&h, "Save as Excel")), (0, 0), "{list:?}");
        assert!(named(&h, "Export") > 0, "{list:?}");
    }
    for list in [ListsView::Reports, ListsView::PurchaseList, ListsView::Checks] {
        h.state_mut().show_project_tab(list);
        h.run_steps(8);
        let csv = copied(&mut h);
        assert!(csv.lines().count() > 2, "{list:?}: {csv}");
        h.run_steps(3);
        export(&mut h, "Excel");
        h.run_steps(6);
        assert!(h.state().dialogs.excel.is_some(), "{list:?}");
        get_by_key(&h, excel_dialog::CLOSE).click();
        h.run_steps(3);
    }
}

/// A quantity is a number in the workbook, as in the file the `bom` command writes, and the CSV file is still written.
#[test]
fn the_parts_list_is_saved_with_its_numbers() {
    let deltas = Deltas::default();
    let (tmp, mut h) = demo_drawn(&deltas);
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    export(&mut h, "Excel");
    h.run_steps(6);
    let file = tmp.path().join("parts.xlsx");
    h.state_mut().dialogs.excel.as_mut().unwrap().path = file.to_string_lossy().into_owned();
    h.run_steps(2);
    click(&mut h, excel_dialog::SAVE);
    click(&mut h, excel_dialog::CLOSE);
    let (name, rows) = super::excel::read(&file);
    assert_eq!(name, "Parts list");
    let numbers = super::excel::column(&rows, "Qty").iter().filter(|q| matches!(q, calamine::Data::Float(_))).count();
    assert!(numbers > 0 && rows.len() > 2, "{rows:?}");
    export(&mut h, "CSV file");
    h.run_steps(6);
    let file = tmp.path().join("parts.csv");
    h.state_mut().dialogs.reports.as_mut().unwrap().export = Some(file.to_string_lossy().into_owned());
    h.run_steps(2);
    button(&h, "Save").click();
    h.run_steps(4);
    assert_eq!(std::fs::read_to_string(&file).unwrap().lines().count(), rows.len());
}

/// Each tab at two sizes of window: nothing of the ribbon or of the head runs into another.
#[test]
fn the_tabs_at_two_sizes() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    for size in [vec2(1920.0, 1080.0), vec2(1366.0, 768.0)] {
        h.set_size(size);
        for (list, name) in [
            (ListsView::Devices, "devices"),
            (ListsView::Reports, "parts-list"),
            (ListsView::PurchaseList, "purchase-list"),
            (ListsView::Connectors, "connectors"),
        ] {
            h.state_mut().show_project_tab(list);
            h.run_steps(12);
            let (_, tab) = list.home();
            let bar = h.state().shell.slots.expect("laid out").ribbon;
            assert!(h.query_all_by_label(tab.label()).any(|n| bar.contains_rect(n.rect())), "{tab:?} at {size:?}");
            let Vec2 { x, .. } = size;
            picture(&h, &deltas, &format!("{name}-{x:.0}.png"));
        }
    }
}
