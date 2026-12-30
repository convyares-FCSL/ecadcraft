//! What a person does about buying, on the demo: chooses how the BOM is made in **BOM setup**, picks or types an Order qty on a
//! row of the Parts list, and takes something off the BOM with its tick **Include in BOM** (docs/user/reports.md, "How it is
//! bought").

use ecad_app::reports::bom_setup as setup;
use ecad_app::shell::ListsView;
use ecad_electrical::defaults::bom::CablesOnBom;
use ecad_electrical::reports::bom::Setup;
use ecad_widgets::table::{Cell, ColumnId, TableSource as _};
use eframe::egui::Key;
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, shot};
use crate::common::{get_by_key, has_key};
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, demo};

/// The demo in a window whose frames can be drawn as pictures.
pub(crate) fn demo_drawn(deltas: &Deltas) -> (tempfile::TempDir, H) {
    let tmp = tempfile::tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut h = crate::common::harness(crate::common::Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    (tmp, h)
}

/// The frame as `name` in the folder `ECAD_TESTER_SHOTS` names, if it is set.
pub(crate) fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        shot(h, deltas, &std::path::Path::new(&dir).join(name));
    }
}

pub(crate) fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(4);
    r
}

pub(crate) fn click(h: &mut H, id: &str) {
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
pub(crate) fn at(h: &H, pn: &str, name: &str) -> (usize, ColumnId) {
    let s = &h.state().dialogs.reports.as_ref().unwrap().list.parts.source;
    let col = s.columns().iter().find(|c| c.title == name).unwrap_or_else(|| panic!("{name}")).id;
    let is = |c: Cell| c == Cell::read(pn) || c == Cell::Input(pn.into());
    let has = |k: usize| s.columns().iter().any(|c| is(s.cell(k, c.id)));
    (s.keys().iter().copied().find(|k| has(*k)).unwrap_or_else(|| panic!("no row {pn}")), col)
}

pub(crate) fn cell(h: &H, pn: &str, name: &str) -> Cell {
    let (k, c) = at(h, pn, name);
    h.state().dialogs.reports.as_ref().unwrap().list.parts.source.cell(k, c)
}

/// Opens the list of `pn`'s Order qty, typing `text` on the cell when there is any.
fn open_order(h: &mut H, pn: &str, text: &str) {
    open_cell(h, &[pn], "Order qty", text);
}

/// Picks the rows of `parts` and edits the first one's cell under `name`, typing `text` on it when there is any.
pub(crate) fn open_cell(h: &mut H, parts: &[&str], name: &str, text: &str) {
    let rows: Vec<usize> = parts.iter().map(|pn| at(h, pn, name).0).collect();
    let c = at(h, parts[0], name).1;
    let p = &mut h.state_mut().dialogs.reports.as_mut().unwrap().list.parts;
    p.table.selection.set(rows.iter().rev().copied());
    p.table.cursor_col = Some(c);
    let id = p.table.id();
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run_steps(3);
    if text.is_empty() {
        h.key_press(Key::Enter);
    }
    for t in text.chars() {
        h.event(eframe::egui::Event::Text(t.to_string()));
        h.run_steps(3);
    }
    h.run_steps(6);
}

fn pick_order(h: &mut H, pn: &str, value: &str) {
    open_order(h, pn, "");
    click(h, &format!("Edit Order qty.{value}"));
}

fn type_order(h: &mut H, pn: &str, text: &str) {
    open_order(h, pn, text);
    h.key_press(Key::Enter);
    h.run_steps(8);
}

fn order_of(h: &H, pn: &str) -> String {
    match cell(h, pn, "Order qty") {
        Cell::Input(t) => t,
        c => panic!("{c:?}"),
    }
}

#[test]
fn a_pack_size_is_picked_on_the_row_and_an_order_typed_there_is_kept() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    let item = run(&mut h, "bomitem", json!({"description": "Terminal marker", "manufacturer_part_no": "TM-8", "qty": 12, "pack_size": "1, 5, 10"}))
        ["item"]
        .clone();
    let qty = |h: &mut H, n: u32| {
        run(h, "bomitem", json!({"item": item, "set": {"qty": n}}));
        h.run_steps(8);
    };
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    assert_eq!(order_of(&h, "TM-8"), "12", "sold singly");

    open_order(&mut h, "TM-8", "");
    picture(&h, &deltas, "packs-list.png");
    h.key_press(Key::Escape);
    h.run_steps(4);
    pick_order(&mut h, "TM-8", "packs of 5");
    assert_eq!(order_of(&h, "TM-8"), "3 packs of 5");
    picture(&h, &deltas, "packs-before.png");
    // The design needs more: the packs are counted again, and nothing is marked.
    qty(&mut h, 21);
    assert_eq!(order_of(&h, "TM-8"), "5 packs of 5");
    assert_eq!(cell(&h, "TM-8", "Qty"), Cell::read("21"));
    picture(&h, &deltas, "packs-after.png");

    // A number typed is the person's own, also when a pack has that size; the Qty beside it says when it changed.
    type_order(&mut h, "TM-8", "10");
    assert_eq!(order_of(&h, "TM-8"), "10");
    qty(&mut h, 8);
    assert_eq!(order_of(&h, "TM-8"), "10");
    assert!(matches!(cell(&h, "TM-8", "Qty"), Cell::Badge(t, _) if t == "8 (was 21)"), "{:?}", cell(&h, "TM-8", "Qty"));
    // The same typed again says that it is still right.
    type_order(&mut h, "TM-8", "10");
    assert_eq!(cell(&h, "TM-8", "Qty"), Cell::read("8"));
    type_order(&mut h, "TM-8", "packs of 5");
    assert_eq!(order_of(&h, "TM-8"), "2 packs of 5");
    pick_order(&mut h, "TM-8", "");
    assert_eq!(order_of(&h, "TM-8"), "8", "as worked out");
}

/// Its Unit, Pack size and Order qty, as the cells of `pn`'s row say them.
fn bought(h: &H, pn: &str) -> [Cell; 3] {
    ["Unit", "Pack size", "Order qty"].map(|c| cell(h, pn, c))
}

/// docs/user/reports.md, "Each, by the metre or by the pack".
#[test]
fn how_a_part_is_bought_is_changed_on_one_row_or_several() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    for (pn, qty) in [("TM-8", 12), ("TM-9", 3)] {
        run(&mut h, "bomitem", json!({"description": "Terminal marker", "manufacturer_part_no": pn, "qty": qty}));
    }
    let set = |t: &str| Cell::Input(t.into());
    for (list, name) in [(ListsView::Reports, "parts"), (ListsView::PurchaseList, "purchase")] {
        h.state_mut().show_project_tab(list);
        h.run_steps(8);
        assert_eq!(bought(&h, "TM-8"), [set("each"), Cell::NotApplicable, set("12")], "{name}: no pack size is asked for");
        let before = head(&mut h);
        open_cell(&mut h, &["TM-8", "TM-9"], "Unit", "");
        picture(&h, &deltas, &format!("bought-{name}-unit.png"));
        h.key_press(Key::Escape);
        h.run_steps(4);
        open_cell(&mut h, &["TM-8", "TM-9"], "Unit", "5");
        h.key_press(Key::Enter);
        h.run_steps(8);
        assert_eq!(head(&mut h), before + 1, "{name}: one step for both");
        assert_eq!(bought(&h, "TM-8"), [set("pack"), set("5"), set("3 packs of 5")]);
        assert_eq!(bought(&h, "TM-9"), [set("pack"), set("5"), set("1 pack of 5")]);
        open_cell(&mut h, &["TM-8", "TM-9"], "Pack size", "10");
        h.key_press(Key::Enter);
        h.run_steps(8);
        assert_eq!(bought(&h, "TM-9"), [set("pack"), set("10"), set("1 pack of 10")]);
        open_cell(&mut h, &["TM-8", "TM-9"], "Order qty", "20");
        h.key_press(Key::Enter);
        h.run_steps(8);
        assert_eq!([&bought(&h, "TM-8")[2], &bought(&h, "TM-9")[2]], [&set("20"), &set("20")]);
        picture(&h, &deltas, &format!("bought-{name}.png"));
        open_cell(&mut h, &["TM-9"], "Unit", "");
        click(&mut h, "Edit Unit.m");
        assert_eq!(bought(&h, "TM-9")[..2], [set("m"), Cell::NotApplicable]);
        assert_eq!(bought(&h, "TM-8")[0], set("pack"), "only the row picked");
        for _ in 0..4 {
            run(&mut h, "undo", json!({}));
        }
        h.run_steps(8);
    }
}

#[test]
fn the_bom_is_set_up_in_its_dialog() {
    let (_tmp, mut h, _) = demo("bom-setup");
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    let before = head(&mut h);
    click(&mut h, ecad_app::reports::panel::SETUP);
    choose(&mut h, setup::CABLES, "All");
    assert_eq!(head(&mut h), before, "nothing is written until it is used");
    click(&mut h, setup::OK);
    assert!(!has_key(&h, setup::OK), "the dialog closes");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(Setup::of(&doc(&mut h)).cables, CablesOnBom::All);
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
