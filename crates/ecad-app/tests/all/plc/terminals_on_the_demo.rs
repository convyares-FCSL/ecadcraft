//! On the demo project, a slot's terminals set in Properties from pasted columns, kept for its part, and drawn in its
//! cells. The part is made up: a safety input of four channels with two terminals each and two supply groups.

use super::counts_on_the_demo::{H, demo, iolist, node, run, slot, view};
use super::set_in_properties_on_the_demo::{reads, show_slot};
use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;
use ecad_app::plc::list;
use ecad_model::{DeviceId, PageId};
use ecad_widgets::table::{Cell, TableSource};
use serde_json::json;

const EDITOR: &str = "ecad.plc.slot.editor.terminals";

const SAFETY_INPUT: &str = "1;signal;0\n2;supply out;0\n3;signal;1\n4;supply out;1\n5;signal;2\n6;supply out;2\n\
    7;signal;3\n8;supply out;3\n9;common;0-1\n10;common;2-3\nA1;supply in;0-1;A\nB1;supply in;2-3;B";

fn click(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(6);
}

/// The texts drawn on the page shown.
fn drawn(h: &H) -> Vec<String> {
    let text = |e: &ecad_canvas::doc::Entity| match &e.kind {
        ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
        _ => None,
    };
    h.state().cad.session.doc().unwrap().model.iter().filter_map(|e| text(e)).collect()
}

/// The labels of slot `c`'s channel points, in channel order.
fn labels(h: &mut H, c: DeviceId) -> Vec<String> {
    ecad_electrical::plc::channels::points(&doc(h), c).into_values().flatten().map(|(_, _, label)| label).collect()
}

#[test]
fn a_parts_terminals_are_pasted_in_properties_and_drawn_in_the_slots_cells() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let di = slot(&mut h, &n, "plcdi", 4);
    run(&mut h, "partset", json!({"device": di.hex(), "manufacturer": "Example Works", "manufacturer_part_no": "EX-SDI4"})).unwrap();
    let page = PageId::parse(run(&mut h, "newpage", json!({"title": "Safety inputs"})).unwrap()["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(page).unwrap();
    for x in [100, 130, 160, 190] {
        run(&mut h, "wire", json!({"points": [[x, 200], [x, 140]]})).unwrap();
    }
    run(&mut h, "plcchannels", json!({"slot": di.hex(), "from": [95, 180], "to": [195, 180]})).unwrap();
    assert_eq!(labels(&mut h, di), ["1", "2", "3", "4"], "counted");

    show_slot(&mut h, n, di);
    assert!(reads(&h, "Counted"), "Properties says they are counted");
    click(&mut h, &format!("{EDITOR}.open"));
    h.get_by_id(EDITOR).focus();
    h.run_steps(1);
    h.get_by_id(EDITOR).type_text(SAFETY_INPUT);
    h.run_steps(3);
    take(&h, &deltas, "plc26-properties.png");
    click(&mut h, &format!("{EDITOR}.part"));
    assert_eq!(labels(&mut h, di), ["1", "3", "5", "7"]);
    assert!(reads(&h, "From its part"));
    assert!(iolist(&mut h, di).iter().all(|r| r["terminals_from"] == "part"));

    let cell = view(&h).source.cell((di, 3), list::TERMINALS);
    assert_eq!(cell, Cell::read("7, 8 supply out, 10 common, B1 supply in"), "in the channel's row");
    take(&h, &deltas, "plc26-plc-page.png");
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    run(&mut h, "zoom", json!({"mode": "window", "p1": [60, 150], "p2": [230, 225]})).unwrap();
    h.run_steps(4);
    let on = drawn(&h);
    for want in ["8 supply out", "9 common", "10 common", "B1 supply in"] {
        assert!(on.iter().any(|t| t == want), "{want}: {on:?}");
    }
    take(&h, &deltas, "plc26-slot.png");

    // A change of a terminal that no point draws is drawn at once.
    let changed = SAFETY_INPUT.replace("10;common", "12;common");
    run(&mut h, "plcterminals", json!({"slot": di.hex(), "rows": changed, "for_part": true})).unwrap();
    h.run_steps(3);
    let on = drawn(&h);
    assert!(on.iter().any(|t| t == "12 common") && !on.iter().any(|t| t == "10 common"), "{on:?}");
}

#[test]
fn a_wrong_row_is_said_beside_the_table_and_changes_nothing() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas);
    let n = node(&mut h, "plccpu", 4);
    let di = slot(&mut h, &n, "plcdi", 4);
    show_slot(&mut h, n, di);
    click(&mut h, &format!("{EDITOR}.open"));
    h.get_by_id(EDITOR).focus();
    h.run_steps(1);
    h.get_by_id(EDITOR).type_text("1;signal;0\n1;signal;1");
    h.run_steps(2);
    click(&mut h, &format!("{EDITOR}.slot"));
    assert!(reads(&h, "terminal 1 is given twice"));
    assert_eq!(iolist(&mut h, di)[0]["terminals_from"], "counted");
}
