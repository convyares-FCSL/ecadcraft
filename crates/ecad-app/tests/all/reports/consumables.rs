//! The Consumables and the parts cut from stock where they are typed and where they are read, on the demo
//! (docs/user/reports.md, "Consumables" and "Parts cut from stock"): the tick and Stock length in Properties, for a
//! rail, a device's part and a loose item; the printed BOM's group, after the devices and before what has no part.

use ecad_app::shell::ListsView;
use ecad_electrical::pages::generated::{Laid, TRow, sheets_of};
use ecad_electrical::reports::BomRow;
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::objects::panel::PanelItemKind;
use ecad_model::objects::parts::{OnBom, PartLine};
use ecad_model::{GenKind, PanelItemId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(3);
    r
}

fn type_into(h: &mut H, id: &str, text: &str) {
    use eframe::egui::{Key, Modifiers};
    crate::common::get_by_key(h, id).scroll_to_me();
    h.run_steps(3);
    crate::common::get_by_key(h, id).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    crate::common::get_by_key(h, id).type_text(text);
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
}

fn tick(h: &mut H, id: &str) {
    crate::common::get_by_key(h, id).scroll_to_me();
    h.run_steps(3);
    crate::common::get_by_key(h, id).click();
    h.run_steps(6);
}

/// The demo's rail (+CP1), its panel page shown.
fn rail(h: &mut H) -> PanelItemId {
    let d = doc(h);
    let page = d
        .page_order()
        .iter()
        .copied()
        .find(|p| matches!(d.pages()[p].kind, ecad_model::PageKind::PanelLayout { .. }))
        .expect("the panel layout page");
    let id = d.panel_items().iter().find(|(_, i)| i.is_rail()).map(|(id, _)| *id).expect("the demo's rail");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    id
}

fn part(h: &mut H, id: PanelItemId) -> PartLine {
    match &doc(h).panel_items()[&id].kind {
        PanelItemKind::Rail { part, .. } | PanelItemKind::Trunking { part, .. } | PanelItemKind::Busbar { part, .. } => part.clone(),
        other => panic!("{other:?} has no part"),
    }
}

/// The rows of the BOM for `pn`, with whether each is among the Consumables.
fn bought(h: &mut H, pn: &str) -> Vec<BomRow> {
    let d = doc(h);
    let m = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    m.bom_with(Default::default(), false).into_iter().filter(|r| r.manufacturer_part_no.as_deref() == Some(pn)).collect()
}

#[test]
fn a_rails_tick_and_stock_length_are_typed_in_properties() {
    let (_tmp, mut h, _) = demo("consumable-rail");
    let r = rail(&mut h);
    run(&mut h, "rail", json!({"item": r, "manufacturer_part_no": "TS35-2M", "manufacturer": "Generic"}));
    for c in ecad_app::shell::cards::Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == ecad_app::shell::cards::Card::Page;
    }
    crate::panel::right_panel::select_item(&mut h, &r.hex());
    assert!(bought(&mut h, "TS35-2M")[0].consumable(), "a rail is one by what it is");
    type_into(&mut h, "ecad.panel.rail.part.stock_length", "2");
    let b = &bought(&mut h, "TS35-2M")[0];
    assert_eq!((b.qty_text().as_str(), b.stock.as_ref().unwrap().cuts_text().as_str()), ("1 \u{d7} 2 m", "cut 0.45 m"));
    tick(&mut h, "ecad.panel.rail.part.consumable");
    assert_eq!(part(&mut h, r).on_bom, Some(OnBom::Listed), "the tick can be cleared for a rail");
    assert!(!bought(&mut h, "TS35-2M")[0].consumable());
    tick(&mut h, "ecad.panel.rail.part.consumable");
    assert!(bought(&mut h, "TS35-2M")[0].consumable());
}

#[test]
fn a_devices_part_and_a_loose_item_are_ticked_in_properties() {
    let (_tmp, mut h, _) = demo("consumable-lines");
    let k = doc(&mut h).components_tagged("-K01")[0].hex();
    run(&mut h, "partline", json!({"device": k, "add": {"manufacturer_part_no": "FERRULE-1", "manufacturer": "Generic", "description": "Ferrules"}}));
    let item = run(&mut h, "bomitem", json!({"description": "Label tape", "manufacturer_part_no": "TAPE-9"}))["item"].as_str().unwrap().to_string();
    let item = ecad_model::LoosePartId::parse(&item).unwrap();
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    let pick = |h: &mut H| {
        let r = h.state_mut().dialogs.reports.as_mut().unwrap();
        let at = r.items.iter().position(|i| *i == Some(item)).expect("the item's row");
        r.list.parts.table.selection.set([at]);
        h.run_steps(6);
    };
    pick(&mut h);
    tick(&mut h, "ecad.project.detail.part.0.consumable");
    assert_eq!(doc(&mut h).loose_parts()[&item].part.on_bom, Some(OnBom::Consumables));
    assert!(bought(&mut h, "TAPE-9")[0].consumable());
    // Its row has moved among the Consumables; Properties still shows it. A length is then sold by the piece.
    type_into(&mut h, "ecad.project.detail.part.0.qty", "3 m");
    type_into(&mut h, "ecad.project.detail.part.0.stock_length", "8");
    assert_eq!(bought(&mut h, "TAPE-9")[0].qty_text(), "1 \u{d7} 8 m");
    assert!(!bought(&mut h, "FERRULE-1")[0].consumable(), "nothing else is ticked with it");
    run(&mut h, "partline", json!({"device": k, "line": 1, "set": {"on_bom": "consumables"}}));
    assert!(bought(&mut h, "FERRULE-1")[0].consumable());
}

/// Group the parts list by `field`; `none` takes its headings off.
fn grouped(h: &mut H, field: &str) {
    let by =
        if field == "none" { json!({"report": "Parts list", "no_group": true}) } else { json!({"report": "Parts list", "group": {"field": field}}) };
    run(h, "report", by);
}

/// The laid BOM page and how many sheets it is said to take.
fn laid(h: &mut H) -> (Vec<TRow>, usize, usize) {
    let d = doc(h);
    let m = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let page = *d.page_order().iter().find(|x| d.pages()[*x].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)).unwrap();
    let l = Laid::of(&d, page, GenKind::Report, Some(&m));
    let sheets = l.sheets.len();
    (l.rows, sheets, sheets_of(&d, page, Some(&m)))
}

#[test]
fn the_printed_bom_has_the_consumables_after_the_devices_and_before_what_has_no_part() {
    let (_tmp, mut h, _) = demo("consumable-page");
    let r = rail(&mut h);
    run(&mut h, "rail", json!({"item": r, "manufacturer_part_no": "TS35-2M", "manufacturer": "Generic", "stock_length": 2}));
    for l in [1200, 700, 300] {
        let more = json!({"location": "+CP1", "from": [20, 100 + l / 3], "length": l, "manufacturer_part_no": "TS35-2M", "manufacturer": "Generic", "stock_length": 2});
        run(&mut h, "rail", more);
    }
    run(&mut h, "bomitem", json!({"description": "Cable ties", "manufacturer_part_no": "TIE-100", "on_bom": "consumables"}));
    run(&mut h, "partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9"}));
    for form in ["list", "ruled"] {
        for by in ["none", "location", "function", "device_type"] {
            run(&mut h, "report", json!({"report": "Parts list", "form": form}));
            grouped(&mut h, by);
            let (rows, sheets, counted) = laid(&mut h);
            let has = |r: &TRow, t: &str| r.cells.iter().any(|c| c.contains(t));
            let at = |t: &str| rows.iter().position(|r| has(r, t)).unwrap_or_else(|| panic!("{form} {by:?}: no {t}"));
            let heading = rows.iter().position(|r| r.heading && has(r, "Consumables")).unwrap_or_else(|| panic!("{form} {by:?}: no heading"));
            let none = at("No part chosen");
            assert!(at("CT-9") < heading, "{form} {by:?}: devices first");
            for pn in ["TS35-2M", "TIE-100"] {
                assert!((heading..none).contains(&at(pn)), "{form} {by:?}: {pn} under Consumables");
            }
            // The technician reads what to cut by the rail.
            let words: String = rows[at("TS35-2M")..none].iter().flat_map(|r| r.cells.clone()).collect::<Vec<_>>().join(" ");
            for cut in ["2 \u{d7} 2 m", "1.2 m", "0.7 m", "0.45 m", "0.3 m"] {
                assert!(words.contains(cut), "{form} {by:?}: {cut} in {words}");
            }
            assert_eq!(sheets, counted, "{form} {by:?}: the sheets counted are the sheets drawn");
        }
    }
}
