//! What a person does about buying, on the demo: chooses how the BOM is made in **BOM setup**, types an Order qty on a row
//! of the Parts list, and takes something off the BOM with its tick **Include in BOM** (docs/user/reports.md, "How it is
//! bought").

use ecad_app::reports::bom_setup as setup;
use ecad_app::shell::ListsView;
use ecad_electrical::defaults::bom::OrderBy;
use ecad_electrical::reports::bom::Setup;
use ecad_widgets::table::{Cell, ColumnId, TableSource as _};
use eframe::egui::Key;
use serde_json::{Value, json};

use crate::common::{get_by_key, has_key};
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(4);
    r
}

fn click(h: &mut H, id: &str) {
    get_by_key(h, id).click();
    h.run_steps(6);
}

/// Picks the option called `words` in list `id`.
fn choose(h: &mut H, id: &str, words: &str) {
    use egui_kittest::kittest::Queryable as _;
    click(h, id);
    h.get_by_label(words).click();
    h.run_steps(4);
}

/// The Parts list's row of `pn` and the columns headed `name`.
fn at(h: &H, pn: &str, name: &str) -> (usize, ColumnId) {
    let s = &h.state().dialogs.reports.as_ref().unwrap().list.parts.source;
    let col = s.columns().iter().find(|c| c.title == name).unwrap_or_else(|| panic!("{name}")).id;
    let has = |k: usize| s.columns().iter().any(|c| s.cell(k, c.id) == Cell::read(pn));
    (s.keys().iter().copied().find(|k| has(*k)).unwrap_or_else(|| panic!("no row {pn}")), col)
}

fn cell(h: &H, pn: &str, name: &str) -> Cell {
    let (k, c) = at(h, pn, name);
    h.state().dialogs.reports.as_ref().unwrap().list.parts.source.cell(k, c)
}

fn type_order(h: &mut H, pn: &str, text: &str) {
    let (k, c) = at(h, pn, "Order qty");
    let p = &mut h.state_mut().dialogs.reports.as_mut().unwrap().list.parts;
    assert!(p.table.start_edit(&p.source, k, c), "an order is typed on its row");
    p.table.edit.as_mut().unwrap().text = text.into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(8);
}

#[test]
fn the_bom_is_set_up_in_its_dialog_and_an_order_is_typed_on_its_row() {
    let (_tmp, mut h, _) = demo("bom-orders");
    let item = run(&mut h, "bomitem", json!({"description": "Terminal marker", "part_number": "TM-8", "qty": 8, "pack": "1, 5, 10"}))["item"].clone();
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    assert_eq!(cell(&h, "TM-8", "Order qty"), Cell::Input("8".into()));

    let before = head(&mut h);
    click(&mut h, ecad_app::reports::panel::SETUP);
    choose(&mut h, setup::ORDER, "Packs, where sizes are known");
    assert_eq!(head(&mut h), before, "nothing is written until it is used");
    click(&mut h, setup::OK);
    assert!(!has_key(&h, setup::OK), "the dialog closes");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(Setup::of(&doc(&mut h)).order, OrderBy::Packs);
    h.run_steps(8);
    assert_eq!(cell(&h, "TM-8", "Order qty"), Cell::Input("1 pack of 10".into()));

    type_order(&mut h, "TM-8", "1 pack of 5 + 3 each");
    assert_eq!(cell(&h, "TM-8", "Order qty"), Cell::Input("1 pack of 5 + 3 each".into()));
    // The design needs more: the order stays, and the Qty beside it says that it changed.
    run(&mut h, "bomitem", json!({"item": item, "set": {"qty": 12}}));
    h.run_steps(8);
    assert_eq!(cell(&h, "TM-8", "Order qty"), Cell::Input("1 pack of 5 + 3 each".into()));
    assert!(matches!(cell(&h, "TM-8", "Qty"), Cell::Badge(t, _) if t.contains("12") && t.contains('8')), "{:?}", cell(&h, "TM-8", "Qty"));
    // Emptied, it is worked out again.
    type_order(&mut h, "TM-8", "");
    assert_eq!(cell(&h, "TM-8", "Order qty"), Cell::Input("1 pack of 10 + 2 each".into()));
}

/// Properties has one BOM row for a cable, a device's part and an item: **Include in BOM**.
#[test]
fn a_cable_is_taken_off_the_bom_by_its_own_tick() {
    let (_tmp, mut h, _) = demo("bom-include");
    let cable = *doc(&mut h).cables().keys().next().unwrap();
    run(&mut h, "bomsetup", json!({"cables": "all"}));
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let i = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == cable).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([i]);
    h.run_steps(6);
    let on = |h: &mut H| ecad_electrical::reports::supply::cable_on_bom(&doc(h), cable).0;
    assert!(on(&mut h));
    get_by_key(&h, INCLUDE).scroll_to_me();
    h.run_steps(3);
    click(&mut h, INCLUDE);
    assert!(!on(&mut h), "its own tick, over the setup");
    click(&mut h, INCLUDE);
    assert!(on(&mut h));
}

/// The cable's tick in Wiring ▸ Cables' right panel.
const INCLUDE: &str = "ecad.project.detail.part.0.include";
