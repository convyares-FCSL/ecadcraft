//! On the demo project, what a PLC channel does with a test pulse, set on screen (docs/user/wires.md, "Test pulses"): in the
//! channels' table, for one channel or several, and in the slot's Properties; and read in the I/O list.

use super::counts_on_the_demo::{H, demo, node, run, slot, view};
use super::lists_on_the_demo::{click, column_of, open_list};
use super::set_in_properties_on_the_demo::show_slot;
use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{head, take};
use ecad_app::plc::list::TEST_PULSE;
use ecad_app::shell::ListsView;
use ecad_model::DeviceId;
use ecad_widgets::table::{Column, TableSource};
use serde_json::json;

/// Whether the channels' table opens with the test pulse column.
fn opens_with_it(h: &H) -> bool {
    view(h).source.columns().iter().any(|c| c.id == TEST_PULSE && !c.off)
}

fn said(h: &mut H, c: DeviceId) -> Vec<String> {
    column_of(h, c, "test_pulse")
}

/// A node with a plain input slot, a safety-rated input slot and a safety-rated output slot that gives T5 at channel 0.
fn slots(h: &mut H) -> (DeviceId, DeviceId, DeviceId, DeviceId) {
    let n = node(h, "plccpu", 4);
    let plain = slot(h, &n, "plcdi", 4);
    let safe = slot(h, &n, "plcdi", 4);
    let out = slot(h, &n, "plcdq", 4);
    for c in [safe, out] {
        run(h, "setprop", json!({"device": c.hex(), "key": "plc.safety_rated", "value": "yes"})).unwrap();
    }
    run(h, "testpulse", json!({"device": out.hex(), "channel": 0, "use": "gives", "name": "T5"})).unwrap();
    (n, plain, safe, out)
}

#[test]
fn channels_get_their_test_pulse_in_the_table_and_in_the_slots_properties() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    let (n, plain, safe, out) = slots(&mut h);
    show_slot(&mut h, n, plain);
    assert!(!opens_with_it(&h), "hidden until it is ticked");
    let of_channel = |i: u32| format!("ecad.plc.slot.editor.test_pulse.{i}");
    assert!(h.query_by_id(&of_channel(0)).is_none(), "a plain slot is not asked");
    show_slot(&mut h, n, safe);
    assert!(opens_with_it(&h));

    // Two channels together, in one step: the pulse of another slot is offered by its tag.
    let before = head(&mut h);
    open_list(&mut h, safe, &[0, 1], "Test pulse");
    take(&h, &deltas, "channels-list.png");
    click(&mut h, &format!("Edit Test pulse.expects T5 of {}", out.hex()));
    let tag = ecad_electrical::devices::tags::tag_words(&crate::canvas::mouse::doc(&mut h), out);
    let expects = format!("expects T5 of {tag}");
    assert_eq!(said(&mut h, safe), [expects.as_str(), &expects, "", ""]);
    assert_eq!(head(&mut h), before + 1);

    // One typed: as it reads; its name alone goes by what is there; and with nothing there it is asked for, and writes nothing.
    let typed = |h: &mut H, i: u32, text: &str| {
        open_list(h, safe, &[i], "Test pulse");
        h.get_by_id("Edit Test pulse.find").type_text(text);
        h.run_steps(4);
        click(h, "Edit Test pulse.own");
    };
    typed(&mut h, 2, "expects T9");
    typed(&mut h, 0, "T8");
    assert_eq!(said(&mut h, safe), ["expects T8", &expects, "expects T9", ""]);
    let before = head(&mut h);
    typed(&mut h, 3, "T8");
    assert_eq!((said(&mut h, safe)[3].as_str(), head(&mut h)), ("", before));
    assert!(view(&h).table.refusal.as_ref().is_some_and(|r| r.message.contains("gives T1")), "it says what to type");

    // In Properties, a row for each channel; None takes one off.
    let row = of_channel(2);
    click(&mut h, &row);
    take(&h, &deltas, "slot-panel.png");
    assert!(h.query_by_id(&format!("{row}.gives T9")).is_some(), "a name expected in the project is offered");
    click(&mut h, &format!("{row}.gives T2"));
    assert_eq!(said(&mut h, safe)[2], "gives T2");
    click(&mut h, &row);
    click(&mut h, &format!("{row}."));
    assert_eq!(said(&mut h, safe)[2], "");
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::LIGHT);
    h.run_steps(6);
    take(&h, &deltas, "slot-panel-light.png");
}

#[test]
fn the_io_list_has_the_test_pulse_and_shows_it_where_a_slot_is_safety_rated() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    let shown = |h: &mut H| {
        h.state_mut().show_list(ListsView::IoList);
        h.run_steps(8);
        let list = &h.state().dialogs.reports.as_ref().unwrap().io_list;
        let col: Column = list.source.columns().iter().find(|c| c.title == "Test pulse").cloned().unwrap();
        let cells = list.source.keys().iter().map(|k| list.source.cell(*k, col.id).text(&Default::default()).into_owned());
        (!col.off, cells.filter(|t| !t.is_empty()).collect::<Vec<_>>())
    };
    let n = node(&mut h, "plccpu", 4);
    slot(&mut h, &n, "plcdi", 4);
    assert_eq!(shown(&mut h), (false, Vec::new()));
    slots(&mut h);
    assert_eq!(shown(&mut h), (true, vec!["gives T5".to_string()]));
    take(&h, &deltas, "io-list.png");
}

/// Several channels in one transaction, and one that is not there refuses them all.
#[test]
fn several_channels_are_said_together_by_command() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (_, plain, ..) = slots(&mut h);
    let v = run(&mut h, "testpulse", json!({"device": plain.hex(), "channels": [0, 2], "use": "expects", "name": "T1"})).unwrap();
    assert_eq!(v["changed"], true);
    assert_eq!(said(&mut h, plain), ["expects T1", "", "expects T1", ""]);
    let before = head(&mut h);
    let e = run(&mut h, "testpulse", json!({"device": plain.hex(), "channels": [1, 40], "use": "expects", "name": "T1"})).unwrap_err();
    assert!(e.contains("has no channel 40"), "{e}");
    assert_eq!(head(&mut h), before);
}
