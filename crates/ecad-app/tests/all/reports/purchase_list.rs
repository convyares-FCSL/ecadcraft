//! The purchase list on the demo (docs/user/reports.md, "The purchase list"): one row for each part, grouped as it is bought; a
//! field typed on a row is written wherever the part is used; and what is on screen goes on its page when it is put there.

use ecad_app::reports::panel::{GROUP, WHICH};
use ecad_app::reports::to_page::{GO, PUSH};
use ecad_app::shell::ListsView;
use ecad_electrical::reports::Table;
use ecad_model::PageId;
use ecad_model::objects::report::PURCHASE_LIST;
use ecad_widgets::table::{Cell, ColumnId, ColumnKind, TableSource as _};
use eframe::egui::Key;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

use super::orders::{click, demo_drawn, picture, run};
use crate::canvas::mouse::Deltas;
use crate::common::has_key;
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::H;

/// The demo with three contactors of one part, two bought from one shop and one from another, and the purchase list shown.
fn purchase_list(deltas: &Deltas) -> (tempfile::TempDir, H) {
    let (tmp, mut h) = demo_drawn(deltas);
    let page = run(&mut h, "newpage", json!({"title": "Contactors"}))["page"].clone();
    run(&mut h, "openpage", json!({"page": page}));
    for (x, tag, supplier) in [(60, "K901", "Shop A"), (90, "K902", "Shop A"), (120, "K903", "Shop B")] {
        run(&mut h, "place", json!({"symbol": "coil", "at": [x, 100], "tag": tag}));
        let of = json!({"device": format!("-{tag}"), "manufacturer": "Generic", "manufacturer_part_no": "CT-900", "supplier": supplier});
        run(&mut h, "partset", of);
    }
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    click(&mut h, &format!("{WHICH}.purchase list"));
    (tmp, h)
}

/// Groups the list by `words`, picked in **Group**. A column's heading has the same words, and is no button.
fn group(h: &mut H, words: &str) {
    click(h, GROUP);
    h.get_by_role_and_label(Role::Button, words).click();
    h.run_steps(8);
}

/// Shows page `page` in Draw.
fn draw(h: &mut H, page: PageId) {
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(20);
}

fn shown(h: &H) -> Table {
    h.state().dialogs.reports.as_ref().unwrap().table().clone()
}

/// The cells of CT-900's rows in the columns `names`.
fn rows(t: &Table, names: &[&str]) -> Vec<Vec<String>> {
    let at = |n: &str| t.headers.iter().position(|h| *h == n).unwrap_or_else(|| panic!("{n}: {:?}", t.headers));
    let mut rows: Vec<Vec<String>> = t
        .rows
        .iter()
        .filter(|r| r[at("Manufacturer Part No")].text == "CT-900")
        .map(|r| names.iter().map(|n| r[at(n)].text.clone()).collect())
        .collect();
    rows.sort();
    rows
}

fn column(h: &H, name: &str) -> (ColumnId, bool) {
    let s = &h.state().dialogs.reports.as_ref().unwrap().list.parts.source;
    let c = s.columns().iter().find(|c| c.title == name).unwrap_or_else(|| panic!("no column {name}"));
    (c.id, matches!(c.kind, ColumnKind::Set(_)))
}

/// Types `text` over the cell of column `name` on the first row of CT-900.
fn type_in(h: &mut H, name: &str, text: &str) {
    let (col, _) = column(h, name);
    let key = {
        let (of, _) = column(h, "Manufacturer Part No");
        let s = &h.state().dialogs.reports.as_ref().unwrap().list.parts.source;
        s.keys().iter().copied().find(|k| s.cell(*k, of) == Cell::Input("CT-900".into())).unwrap()
    };
    let p = &mut h.state_mut().dialogs.reports.as_mut().unwrap().list.parts;
    p.table.selection.set([key]);
    p.table.cursor_col = Some(col);
    let id = p.table.id();
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(3);
    for t in text.chars() {
        h.event(eframe::egui::Event::Text(t.to_string()));
        h.run_steps(3);
    }
    h.key_press(Key::Enter);
    h.run_steps(8);
}

#[test]
fn a_supplier_typed_on_a_row_is_written_on_every_device_with_the_part() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = purchase_list(&deltas);
    let t = shown(&h);
    assert!(!t.headers.contains(&"Tags"), "it names no devices: {:?}", t.headers);
    assert_eq!(rows(&t, &["Qty", "Supplier"]), [["3", "?"]], "one row with the total");
    picture(&h, &deltas, "purchase-list.png");
    group(&mut h, "Supplier");
    assert_eq!(rows(&shown(&h), &["Supplier", "Qty"]), [["Shop A", "2"], ["Shop B", "1"]], "a row under each");
    picture(&h, &deltas, "purchase-list-by-supplier.png");
    // Every field of the part is typed in place; what is counted or belongs to one device is not.
    for (name, typed) in [("Manufacturer", true), ("Manufacturer Part No", true), ("Supplier", true), ("Description", true), ("Qty", false)] {
        assert_eq!(column(&h, name).1, typed, "{name}");
    }
    let n = head(&mut h);
    type_in(&mut h, "Supplier", "Shop C");
    assert_eq!(head(&mut h), n + 1, "one step");
    assert_eq!(rows(&shown(&h), &["Supplier", "Qty"]), [["Shop C", "3"]]);
    let d = doc(&mut h);
    for tag in ["-K901", "-K902", "-K903"] {
        assert_eq!(d.devices()[&d.components_tagged(tag)[0]].supplier(), Some("Shop C"), "{tag}");
    }
    run(&mut h, "undo", json!({}));
    h.run_steps(6);
    assert_eq!(rows(&shown(&h), &["Supplier", "Qty"]), [["Shop A", "2"], ["Shop B", "1"]], "one undo");
}

#[test]
fn the_list_goes_on_its_page_as_it_is_grouped() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = purchase_list(&deltas);
    let page = |h: &mut H| -> Option<PageId> {
        let d = doc(h);
        let of = |p: &PageId| d.pages()[p].title.as_ref() == "Purchase list";
        d.page_order().iter().copied().find(of)
    };
    assert_eq!(page(&mut h), None);
    group(&mut h, "Supplier");
    click(&mut h, PUSH);
    if has_key(&h, GO) {
        click(&mut h, GO);
    }
    let made = page(&mut h).expect("its page");
    let d = doc(&mut h);
    let id = d.pages()[&made].kind.report().unwrap();
    assert_ne!(id, PURCHASE_LIST, "the ready-made report stays as it came");
    let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    assert_eq!(rows(&o.listed(&d, id).unwrap().file_table(), &["Supplier", "Qty"]), [["Shop A", "2"], ["Shop B", "1"]]);
    draw(&mut h, made);
    picture(&h, &deltas, "purchase-list-page.png");
    let bom = d.page_order().iter().copied().find(|p| d.pages()[p].kind.report() == Some(ecad_model::objects::report::PARTS_LIST));
    draw(&mut h, bom.expect("the demo's page of the parts list"));
    picture(&h, &deltas, "bom-page-after.png");
    // Grouped another way on screen, the page stays, and its button now updates it.
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    group(&mut h, "Manufacturer");
    click(&mut h, PUSH);
    click(&mut h, GO);
    let d = doc(&mut h);
    let l = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK)
        .listed(&d, d.pages()[&made].kind.report().unwrap())
        .unwrap();
    assert_eq!(rows(&l.file_table(), &["Manufacturer", "Qty"]), [["Generic", "3"]], "the same page, updated");
}
