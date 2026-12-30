//! On the demo project, PLC slots added to the project: which slots is asked first, each choice with its number, all get their
//! pages in one step, and the first page made is shown.

use super::counts_on_the_demo::{H, demo, node, pick, run, slot, view};
use super::set_in_properties_on_the_demo::reads;
use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;
use ecad_app::plc::add_slots::{ADD, ALL, CANCEL, MISSING, PICKED, THIS};
use ecad_model::{DeviceId, PageId, Subject};
use eframe::egui::Modifiers;
use egui_kittest::kittest::NodeT;
use serde_json::json;

pub(crate) fn click(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(8);
}

fn pages(h: &mut H) -> Vec<PageId> {
    doc(h).page_order().to_vec()
}

pub(crate) fn drawn_on(h: &mut H, c: DeviceId) -> Vec<PageId> {
    let mut on: Vec<PageId> = doc(h).representations_of(Subject::Device(c)).map(|(_, r)| r.page).collect();
    on.dedup();
    on
}

/// A node of a CPU and four slots: the second drawn already, the rest on no page.
fn node_of_four(h: &mut H) -> (DeviceId, [DeviceId; 4]) {
    let n = node(h, "plccpu", 8);
    let of = ["plcdi", "plcdq", "plcdi", "plcdq"].map(|s| slot(h, &n, s, 8));
    run(h, "plcpage", json!({"slot": of[1].hex()})).unwrap();
    pick(h, n);
    (n, of)
}

fn greyed(h: &H, id: &str) -> bool {
    h.get_by_id(id).accesskit_node().is_disabled()
}

#[test]
fn the_slots_picked_get_their_pages_in_one_step_and_the_first_is_shown() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let (_, of) = node_of_four(&mut h);
    let before = pages(&mut h);

    // The first and the last slot, and the drawn one between them.
    click(&mut h, "ecad.plc.tile.1");
    h.get_by_id("ecad.plc.tile.4").click_modifiers(Modifiers::COMMAND);
    h.run_steps(6);
    h.get_by_id("ecad.plc.tile.2").click_modifiers(Modifiers::COMMAND);
    h.run_steps(6);
    assert_eq!(view(&h).picked_slots(), [of[0], of[1], of[3]]);

    click(&mut h, "ecad.plc.tile.1.toproject");
    assert_eq!(pages(&mut h), before, "asked first");
    assert!(reads(&h, "3 slots, 1 with nothing left to draw"), "the picked");
    assert!(reads(&h, "5 slots, 1 with nothing left to draw"), "all, the CPU with them");
    assert!(reads(&h, "4 slots"), "those with no page");
    take(&h, &deltas, "question.png");
    click(&mut h, CANCEL);
    assert_eq!(pages(&mut h), before);

    click(&mut h, "ecad.plc.tile.1.toproject");
    click(&mut h, ADD);
    let made: Vec<PageId> = pages(&mut h).into_iter().filter(|p| !before.contains(p)).collect();
    assert_eq!(made.len(), 2, "the drawn one is not drawn again");
    assert_eq!([drawn_on(&mut h, of[0]), drawn_on(&mut h, of[3])], [vec![made[0]], vec![made[1]]]);
    assert_eq!(drawn_on(&mut h, of[1]).len(), 1);
    assert_eq!(h.state().panel.active, Some(made[0]), "the first page made is shown");
    assert_eq!(h.state().shell.state.workspace, ecad_app::shell::Workspace::Draw, "the list is left");
    take(&h, &deltas, "page-made.png");
    run(&mut h, "u", json!({})).unwrap();
    assert_eq!(pages(&mut h), before, "one step for them all");
}

#[test]
fn those_with_no_page_go_in_the_folder_picked_and_a_choice_with_nothing_left_is_greyed() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let (n, of) = node_of_four(&mut h);
    let v = run(&mut h, "newfolder", json!({"name": "PLC sheets"})).unwrap();
    let folder = ecad_model::FolderId::parse(v["folder"].as_str().unwrap()).unwrap();

    click(&mut h, "ecad.plc.tile.3.toproject");
    assert!([THIS, PICKED, MISSING, ALL].iter().all(|c| !greyed(&h, c)));
    click(&mut h, MISSING);
    click(&mut h, ecad_app::plc::add_slots::FOLDER);
    crate::common::get_by_key(&h, "PLC sheets").click();
    h.run_steps(6);
    click(&mut h, ADD);
    let d = doc(&mut h);
    for c in [of[0], of[2], of[3]] {
        let on = drawn_on(&mut h, c);
        assert_eq!(on.len(), 1);
        assert_eq!(ecad_model::document::book::folder_of(&d, on[0]), Some(folder));
    }
    // Every slot is drawn: nothing is left to ask for.
    pick(&mut h, n);
    assert!(view(&h).tiles.iter().filter(|t| t.slot().is_some()).all(|t| t.drawn));
}
