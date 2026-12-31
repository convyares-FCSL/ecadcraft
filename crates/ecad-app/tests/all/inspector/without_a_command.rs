//! What a fuse supplies and the wire sizes a ferrule takes, each typed where it belongs (docs/user/reports.md, "Cable types and fuses";
//! docs/user/styles.md, "Wire types"), and pictures of them for a person to look at.

use ecad_app::settings::wire_types::{FERRULE, FERRULE_TAKES};
use ecad_model::DeviceId;
use ecad_widgets::table::{Cell, ColumnId, TableSource as _};
use eframe::egui::{Key, vec2};
use serde_json::json;

use super::device_sections_on_the_demo::{in_draw, open};
use crate::canvas::mouse::{Deltas, doc};
use crate::common::{ById, save_shot, shots};
use crate::shell::on_the_demo::H;
use crate::wires::volt_drop::{demo, run};

const BANK: &str = "ecad.props.device.serves.2";

/// A fuse bank on a page of its own, its rating open in Properties.
fn a_bank(h: &mut H) -> DeviceId {
    run(h, "newpage", json!({"title": "Fuses"}));
    run(h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"}));
    let bank = doc(h).components_tagged("-F20")[0];
    for (key, value) in [("rating.1", "4 A"), ("rating.2", "6 A")] {
        run(h, "setprop", json!({"device": bank.hex(), "key": key, "value": value}));
    }
    in_draw(h, bank);
    open(h, "rating", BANK);
    bank
}

fn type_into(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(4);
    crate::pages::new_page_on_the_demo::type_over(h, id, text);
    if text.is_empty() {
        h.key_press(Key::Backspace);
    }
    h.key_press(Key::Enter);
    h.run_steps(5);
}

#[test]
fn what_each_output_of_a_bank_supplies_is_typed_beside_its_rating() {
    let (_tmp, mut h) = demo(Deltas::default());
    h.set_size(vec2(1920.0, 1600.0));
    let bank = a_bank(&mut h);
    type_into(&mut h, BANK, "Panel lights");
    let supplies = |h: &mut H| -> Vec<String> {
        let rows = ecad_electrical::reports::fuses::rows(&doc(h));
        rows.into_iter().filter(|r| r.device == bank && !r.derived).map(|r| r.supplies).filter(|s| !s.is_empty()).collect()
    };
    assert_eq!(supplies(&mut h), ["Panel lights"]);
    type_into(&mut h, BANK, "");
    assert!(supplies(&mut h).is_empty());
}

/// A wire type with one size, its table on the screen.
fn a_type(h: &mut H) {
    run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Trial wire", "fields": {"insulation": "pvc"}}));
    run(h, "wiresize", json!({"wire_type": "Trial wire", "size": "1.5", "amps": 15}));
    h.state_mut().open_wire_types();
    h.run_steps(4);
    let id = h.state().settings.wire_types.types.rows.iter().find(|r| r.name == "Trial wire").map(|r| r.id.clone());
    h.state_mut().settings.wire_types.pick(id);
    h.run_steps(4);
}

fn edit(h: &mut H, col: ColumnId, text: &str) {
    let v = &mut h.state_mut().settings.wire_types;
    assert!(v.size_table.start_edit(&v.sizes, 0, col), "the cell is set here");
    v.size_table.edit.as_mut().unwrap().text = text.into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(5);
}

#[test]
fn the_wire_sizes_a_ferrule_takes_are_typed_beside_its_part_number() {
    let (_tmp, mut h) = demo(Deltas::default());
    a_type(&mut h);
    let takes = |h: &H| h.state().settings.wire_types.sizes.cell(0, FERRULE_TAKES);
    assert_eq!(takes(&h), Cell::NotApplicable, "there is no ferrule yet");
    edit(&mut h, FERRULE, "FE-15");
    assert_eq!(takes(&h), Cell::Input(String::new()));
    edit(&mut h, FERRULE_TAKES, "0.5-1");
    assert_eq!(takes(&h), Cell::Input("0.5-1".into()));
}

/// Pictures (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_what_was_typed() {
    if shots().is_none() {
        return;
    }
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    h.set_size(vec2(1920.0, 1080.0));
    a_bank(&mut h);
    type_into(&mut h, BANK, "Panel lights");
    save_shot(&h, &deltas, "supplies.png");
    super::links::select(&mut h, "-K01");
    super::links::link_as(&mut h, "Auxiliary block");
    save_shot(&h, &deltas, "linked-as.png");
    let rails = crate::pages::new_page_on_the_demo::on_the_panel(&mut h);
    for r in &rails[..2] {
        h.get_by_id(&format!("{}.{}", ecad_app::pages::new_page::RAIL, r.hex())).click();
        h.run_steps(3);
    }
    save_shot(&h, &deltas, "new-page-rails.png");
    h.key_press(Key::Escape);
    h.run_steps(3);
    a_type(&mut h);
    edit(&mut h, FERRULE, "FE-15");
    edit(&mut h, FERRULE_TAKES, "0.5-1");
    save_shot(&h, &deltas, "ferrule.png");
    for (list, name) in [
        (ecad_app::shell::ListsView::Wires, "wires.png"),
        (ecad_app::shell::ListsView::Cables, "cables.png"),
        (ecad_app::shell::ListsView::TerminalBlocks, "terminals.png"),
    ] {
        h.state_mut().show_list(list);
        h.run_steps(8);
        save_shot(&h, &deltas, name);
    }
}
