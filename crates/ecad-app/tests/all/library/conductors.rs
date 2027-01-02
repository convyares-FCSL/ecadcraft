//! docs/user/library.md, "Cables and wires": the number of a cable is typed in its Properties and the rest comes with it, out of ECM, the made-up
//! maker of samples/libraries; a type that no manufacturer is named for is picked from the lists of types. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::library::shelf_parts::{SEARCH, TAKE};
use ecad_app::shell::{ListsView, Tab, Workspace};
use ecad_electrical::cables::{self, CableField, Source};
use ecad_engine::dev::test_library::MadeUp;
use ecad_model::{CableId, StyleCatalogue};
use egui_kittest::kittest::Queryable;
use serde_json::json;
use tempfile::TempDir;

use super::parts::{desk, in_list, open};
use crate::canvas::mouse::Deltas;
use crate::common::{self, ById, H, doc, hex_id, press_id, run, save_both};

const NUMBER: &str = "ecad.project.detail.part.0.manufacturer_part_no";
const TYPE: &str = "ecad.project.detail.cable.cable_type";
const ECM: &str = "ecad.part_pick.row.ECM-FL-4G1.5";
const CABLES: &str = "key,name,description,cores,core_colours\nplain,H05VV-F 3G1.5,PVC flexible cable,3G1.5,\"BN,BU,GN/YE\"\n";
const WIRES: &str = "key,name,description,insulation\nh07v_k,H07V-K,Flexible PVC wire,pvc\n";

/// ECM and a library of types that no manufacturer is named for, and a cable picked in Wiring ▸ Cables.
fn at_a_cable() -> (TempDir, H, Deltas, CableId) {
    let (dir, mut h, deltas) = desk(1920.0, 1080.0);
    let file = dir.path().join("types.ecadlib");
    let files = vec![("cables.csv", CABLES.to_string()), ("wire_types.csv", WIRES.to_string())];
    MadeUp { files, ..MadeUp::default() }.write(&file).unwrap();
    open(&mut h, &file);
    let k = hex_id(&run(&mut h, "cablenew", json!({"length": 12})), "cable");
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(20);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let at = r.cables.ids.iter().position(|c| *c == k).unwrap();
    r.cables.table.selection.set([at]);
    r.cables.details = true;
    h.run_steps(8);
    (dir, h, deltas, k)
}

fn type_number(h: &mut H, text: &str) {
    h.get_by_id(NUMBER).scroll_to_me();
    h.run_steps(4);
    h.get_by_id(NUMBER).focus();
    h.run_steps(2);
    h.get_by_id(NUMBER).type_text(text);
    h.run_steps(4);
}

fn number(h: &mut H, k: CableId) -> Option<(String, Source)> {
    cables::part_value(&doc(h), k, CableField::ManufacturerPartNo)
}

fn pick(h: &mut H, id: &str, item: &str) {
    press_id(h, id);
    h.get_all_by_label(item).last().unwrap().scroll_to_me();
    h.run_steps(4);
    h.get_all_by_label(item).last().unwrap().click();
    h.run_steps(6);
}

#[test]
fn a_number_typed_on_a_cable_brings_the_rest() {
    let (_dir, mut h, deltas, k) = at_a_cable();
    type_number(&mut h, "ecm-fl");
    assert!(h.query_by_id(ECM).is_some(), "the cables that fit what is typed");
    assert!(h.query_by_id("ecad.part_pick.row.ECM-C09-DC24").is_none(), "and no part of a device");
    assert_eq!(number(&mut h, k), None, "nothing is taken while it is typed");
    save_both(&mut h, &deltas, "01-cable-typed");
    press_id(&mut h, ECM);
    assert_eq!(number(&mut h, k), Some(("ECM-FL-4G1.5".into(), Source::Type)));
    assert_eq!(doc(&mut h).cables()[&k].cores.len(), 4);
    assert!(h.query_by_id(ECM).is_none(), "the list closes");
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"description": "To the pump"}}));
    let copy = ecad_app::cables::editor::copy(&doc(&mut h), k);
    assert_eq!(copy.values[&CableField::Description].0, "To the pump", "what is typed is what its Properties show");
    save_both(&mut h, &deltas, "02-cable-taken");
}

/// docs/user/library.md, "Cables and wires", **Too few cores**.
#[test]
fn a_cable_with_too_few_cores_is_not_taken_and_its_panel_says_why() {
    let (_dir, mut h, deltas, k) = at_a_cable();
    let ends: Vec<(f64, f64)> = [200.0, 210.0, 220.0].iter().flat_map(|x| [(*x, 100.0), (*x, 150.0)]).collect();
    common::points_at(h.state_mut(), &ends);
    for x in [200, 210, 220] {
        run(&mut h, "wire", json!({"points": [[x, 100], [x, 150]]}));
    }
    run(&mut h, "cableslash", json!({"from": [195, 125], "to": [225, 125], "cable": k.hex()}));
    h.run_steps(10);
    let before = doc(&mut h);
    type_number(&mut h, "ecm-fl-2");
    press_id(&mut h, "ecad.part_pick.row.ECM-FL-2X0.75");
    assert_eq!(doc(&mut h), before, "nothing is taken and no core is dropped");
    assert!(h.query_by_label_contains("has wires on cores").is_some(), "the panel says why");
    save_both(&mut h, &deltas, "05-too-few-cores");
}

#[test]
fn a_number_no_library_has_is_kept_as_typed() {
    let (_dir, mut h, _, k) = at_a_cable();
    type_number(&mut h, "NOBODY-1");
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(number(&mut h, k), Some(("NOBODY-1".into(), Source::Here)));
}

#[test]
fn a_type_with_no_manufacturer_is_picked_from_the_lists_of_types() {
    let (_dir, mut h, deltas, k) = at_a_cable();
    press_id(&mut h, TYPE);
    save_both(&mut h, &deltas, "03-cable-types");
    press_id(&mut h, TYPE);
    pick(&mut h, TYPE, "H05VV-F 3G1.5 (from Example Works)");
    let d = doc(&mut h);
    let of = d.cables()[&k].cable_type.clone().unwrap();
    assert_eq!(d.styles()[&StyleCatalogue::Cable][&of].name_str(), "H05VV-F 3G1.5");
    assert_eq!(d.cables()[&k].cores.len(), 3);
    press_id(&mut h, TYPE);
    assert!(h.query_by_label("H05VV-F 3G1.5 (from Example Works)").is_none(), "the project has it now");
}

#[test]
fn library_parts_gives_a_cable_to_the_one_picked_last() {
    let (_dir, mut h, deltas, k) = at_a_cable();
    h.state_mut().set_workspace(Workspace::Library);
    h.run_steps(3);
    h.state_mut().shell.state.set_tab(Tab::Parts);
    h.run_steps(6);
    h.get_by_id(SEARCH).focus();
    h.run_steps(1);
    h.get_by_id(SEARCH).type_text("motor cable");
    h.run_steps(6);
    in_list(&h, "ECM-FL-4G1.5").unwrap().click();
    h.run_steps(4);
    save_both(&mut h, &deltas, "04-library-parts");
    press_id(&mut h, TAKE);
    assert_eq!(number(&mut h, k).map(|n| n.0).as_deref(), Some("ECM-FL-4G1.5"));
}
