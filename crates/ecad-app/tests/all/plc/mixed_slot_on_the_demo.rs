//! On the demo project, a slot whose channels are of several kinds, each with its own signal, and one marked not used:
//! every list, page, address and check reads each channel as what it is.

use super::counts_on_the_demo::{H, controller, demo, iolist, node, pick, run, slot, view};
use super::iolist_on_the_demo::{page_of, printed};
use super::set_in_properties_on_the_demo::{reads, show_slot, type_over};
use crate::canvas::mouse::{Deltas, doc};
use crate::pages::project_panel::take;
use ecad_electrical::plc::points::Wiring;
use ecad_model::DeviceId;
use ecad_widgets::table::{Cell, TableSource};
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn channel(h: &mut H, c: DeviceId, i: u32, what: Value) -> Result<Value, String> {
    let mut p = json!({"slot": c.hex(), "channel": i});
    p.as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
    run(h, "plcchannel", p)
}

/// An input slot of `n` channels whose last four are two outputs, a Pt100 and a thermocouple.
fn mixed(h: &mut H, node: &DeviceId, n: u32) -> DeviceId {
    let c = slot(h, node, "plcdi", n);
    for (i, kind, signal) in [(n - 4, "DQ", "relay"), (n - 3, "DQ", "24 V"), (n - 2, "AI", "Pt100"), (n - 1, "AI", "Thermocouple K")] {
        channel(h, c, i, json!({"kind": kind, "signal": signal})).unwrap_or_else(|e| panic!("{kind} {signal}: {e}"));
    }
    c
}

/// What Checks says of device `c`, by the kinds of its rows.
pub(super) fn checks_on(h: &mut H, c: DeviceId) -> Vec<String> {
    let v = run(h, "checks", json!({"limit": 2000})).unwrap();
    let rows = v["checks"].as_array().unwrap();
    rows.iter().filter(|r| r["object"]["device"] == c.hex()).map(|r| r["kind"].as_str().unwrap().to_string()).collect()
}

#[test]
fn every_channel_of_a_mixed_slot_is_listed_and_addressed_as_what_it_is() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let c = mixed(&mut h, &n, 8);
    let after = slot(&mut h, &n, "plcdi", 8);
    for (i, text) in [(0, "Guard door closed"), (4, "Main contactor"), (6, "Oil temperature"), (7, "Oven temperature")] {
        channel(&mut h, c, i, json!({"text": text})).unwrap();
    }
    channel(&mut h, c, 5, json!({"not_used": true})).unwrap();

    let rows = iolist(&mut h, c);
    let said = |k: &str| rows.iter().map(|r| r[k].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
    assert_eq!(said("channel_type"), ["DI", "DI", "DI", "DI", "DQ", "DQ", "AI", "AI"]);
    assert_eq!(said("signal")[3..], ["24 V", "relay", "24 V", "Pt100", "Thermocouple K"]);
    // Each has an address of its own, by which way it goes and how wide it is, and none is the next slot's.
    let addresses = said("address");
    let next: Vec<String> = iolist(&mut h, after).iter().map(|r| r["address"].as_str().unwrap().to_string()).collect();
    assert_eq!(addresses.iter().chain(&next).filter(|a| !a.is_empty()).collect::<BTreeSet<_>>().len(), 16, "{addresses:?} {next:?}");
    let input = &addresses[0];
    assert!(addresses[4].contains('Q') && !input.contains('Q') && addresses[6].contains('W'), "{addresses:?}");
    // Only the outputs have a safe state, and an output's is taken.
    assert!(rows.iter().zip(said("channel_type")).all(|(r, ty)| r["safe"].is_null() == (ty != "DQ")));
    channel(&mut h, c, 4, json!({"safe": "on"})).unwrap();
    assert!(channel(&mut h, c, 6, json!({"safe": "on"})).is_err());

    // The workspace and the printed page say the same.
    show_slot(&mut h, n, c);
    take(&h, &deltas, "mixed-slot.png");
    let source = &view(&h).source;
    let column = |title: &str| source.columns().iter().find(|c| c.title == title).unwrap().id;
    for r in &rows {
        let key = (c, r["index"].as_u64().unwrap() as u32);
        let cell = |title| source.cell(key, column(title));
        assert!(matches!(cell("Channel type"), Cell::Colour(_, t) if t == r["channel_type"].as_str().unwrap()), "{r}");
        assert_eq!(cell("Signal"), Cell::Input(r["signal"].as_str().unwrap().to_string()), "set here");
        assert_eq!(cell("Not used"), Cell::Check(r["not_used"].as_bool().unwrap()));
    }
    let page = page_of(&mut h, "mixed.pdf");
    let printed = printed(&mut h, page);
    for r in &rows {
        for k in ["address", "signal"] {
            let v = r[k].as_str().unwrap();
            assert!(printed.iter().any(|t| t.contains(v)), "{v} is not on the page: {printed:?}");
        }
    }
    assert!(printed.iter().any(|t| t == "Not used"), "{printed:?}");
}

#[test]
fn a_mixed_slots_page_draws_each_channel_with_the_cell_of_its_signal() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let c = mixed(&mut h, &n, 8);
    let v = run(&mut h, "plcpage", json!({"slot": c.hex()})).unwrap();
    h.state_mut().show_page(ecad_model::PageId::parse(v["page"].as_str().unwrap()).unwrap()).unwrap();
    h.run_steps(4);
    take(&h, &deltas, "mixed-drawn.png");
    let d = doc(&mut h);
    let drawn = ecad_electrical::plc::channels::points(&d, c);
    let wired = [Wiring::Di, Wiring::Di, Wiring::Di, Wiring::Di, Wiring::Dq, Wiring::Dq, Wiring::Rtd, Wiring::Thermocouple];
    for (i, w) in (0u32..).zip(wired) {
        let roles: Vec<_> = drawn[&i].iter().map(|(r, ..)| *r).collect();
        assert_eq!(roles, w.points(&ecad_model::Document::default()), "channel {i}");
    }
    let pins: Vec<&String> = drawn.values().flatten().map(|(_, _, pin)| pin).collect();
    assert_eq!(pins.iter().collect::<BTreeSet<_>>().len(), pins.len(), "no two terminals have one number: {pins:?}");
    assert!(checks_on(&mut h, c).iter().all(|k| k != "channel-type"));

    // A channel turned into another kind stays as it is drawn, and Checks says so of it alone.
    channel(&mut h, c, 0, json!({"kind": "DQ"})).unwrap();
    assert_eq!(checks_on(&mut h, c).iter().filter(|k| *k == "channel-type").count(), 1);
    // One signal for them all is asked of a slot of one kind only.
    assert!(run(&mut h, "setprop", json!({"device": c.hex(), "key": "plc.signal", "value": "24 V"})).is_err());
}

#[test]
fn a_channel_ticked_not_used_says_so_and_its_checks_are_quiet() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let c = slot(&mut h, &n, "plcdi", 4);
    // Two channels given one address: a check on both.
    channel(&mut h, c, 1, json!({"address": "I0.0"})).unwrap();
    channel(&mut h, c, 2, json!({"address": "I0.0"})).unwrap();
    let twice = |h: &mut H| checks_on(h, c).iter().filter(|k| k.contains("address")).count();
    assert!(twice(&mut h) > 0, "{:?}", checks_on(&mut h, c));

    show_slot(&mut h, n, c);
    for i in [1usize, 2] {
        let tick = h.query_all_by(|n| n.role() == Role::CheckBox && n.label().as_deref() == Some("Tick")).nth(i).unwrap();
        tick.click();
        h.run_steps(6);
    }
    let not_used = |h: &mut H| iolist(h, c).iter().map(|r| r["not_used"].as_bool().unwrap()).collect::<Vec<_>>();
    assert_eq!(not_used(&mut h), [false, true, true, false]);
    assert_eq!(twice(&mut h), 0, "{:?}", checks_on(&mut h, c));
    take(&h, &deltas, "not-used.png");

    // What it prints as is the project's words.
    run(&mut h, "setdefault", json!({"key": "plc.not_used.text", "value": "Blanked"})).unwrap();
    let page = page_of(&mut h, "not-used.pdf");
    assert!(printed(&mut h, page).iter().any(|t| t == "Blanked"));
    // The tick comes off again, and its check comes back.
    pick(&mut h, n);
    show_slot(&mut h, n, c);
    h.query_all_by(|n| n.role() == Role::CheckBox && n.label().as_deref() == Some("Tick")).nth(1).unwrap().click();
    h.run_steps(6);
    assert_eq!(not_used(&mut h), [false, false, true, false]);
}

#[test]
fn a_slot_that_draws_nothing_from_the_backplane_is_known() {
    let (_tmp, mut h) = demo(Deltas::default());
    let n = node(&mut h, "plccpu", 4);
    let (di, pm) = (slot(&mut h, &n, "plcdi", 8), run(&mut h, "plcadd", json!({"symbol": "plcpm", "node": n.hex()})).unwrap());
    let pm = DeviceId::parse(pm["device"].as_str().unwrap()).unwrap();
    let cpu = controller(&mut h, n);
    run(&mut h, "setprop", json!({"device": cpu.hex(), "key": "rating.backplane_capacity", "value": "300 mA"})).unwrap();
    run(&mut h, "setprop", json!({"device": di.hex(), "key": "rating.backplane_current_drawn", "value": "120 mA"})).unwrap();
    pick(&mut h, n);
    assert!(reads(&h, "at least 120 mA of 300 mA"), "the power feed's is not known yet");
    show_slot(&mut h, n, pm);
    type_over(&mut h, "ecad.plc.slot.editor.backplane", "0");
    pick(&mut h, n);
    assert!(reads(&h, "120 mA of 300 mA") && !reads(&h, "at least"), "every slot's is known");
}
