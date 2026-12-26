//! On the demo project, what a node and a slot are given in Properties, on screen and by command: a slot's channel
//! count, kept by a change of type and never lowered over a channel that would lose something.

use super::counts_on_the_demo::{H, controller, demo, node, pick, run, slot};
use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;
use ecad_app::plc::list::Focus;
use ecad_electrical::plc::node::{SlotKind, channel_count};
use ecad_electrical::plc::slot_kind_of;
use ecad_model::DeviceId;
use eframe::egui;
use egui_kittest::kittest::Queryable;
use serde_json::json;

/// Type `text` over what field `id` of Properties holds, and press Enter.
pub(crate) fn type_over(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_id(id).type_text(text);
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(6);
}

/// Slot `c` of node `n` in Properties.
pub(crate) fn show_slot(h: &mut H, n: DeviceId, c: DeviceId) {
    pick(h, n);
    let io = &mut h.state_mut().dialogs.reports.as_mut().unwrap().io;
    let at = io.tiles.iter().position(|t| t.slot() == Some(c)).unwrap();
    io.select(at);
    io.focus = Focus::Slot;
    h.run_steps(6);
}

/// Whether a text on screen holds `words`.
pub(crate) fn reads(h: &H, words: &str) -> bool {
    h.query_all_by(|n| n.label().is_some_and(|l| l.contains(words)) || n.value().is_some_and(|l| l.contains(words))).next().is_some()
}

const CHANNELS: &str = "ecad.plc.slot.editor.channels";

#[test]
fn a_slots_channel_count_is_set_in_properties_and_no_channel_that_holds_something_is_lost() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let di = slot(&mut h, &n, "plcdi", 16);
    show_slot(&mut h, n, di);
    type_over(&mut h, CHANNELS, "8");
    assert_eq!(channel_count(&doc(&mut h), di), 8);
    take(&h, &deltas, "slot-channels.png");

    // Each thing a channel can hold keeps it, on screen and by command, with the channel named.
    for p in [json!({"text": "Pump run"}), json!({"plc_variable": "Pump_Run"}), json!({"address": "I9.0"})] {
        let mut set = p.clone();
        set["slot"] = json!(di.hex());
        set["channel"] = json!(6);
        run(&mut h, "plcchannel", set.clone()).unwrap();
        type_over(&mut h, CHANNELS, "4");
        assert_eq!(channel_count(&doc(&mut h), di), 8, "{p}");
        assert!(reads(&h, "channel 6"), "says which: {p}");
        take(&h, &deltas, "slot-channels-refused.png");
        let e = run(&mut h, "setprop", json!({"device": di.hex(), "key": "plc.channels", "value": "4"})).unwrap_err();
        assert!(e.contains("channel 6"), "{e}");
        for k in ["text", "plc_variable", "address"] {
            if p.get(k).is_some() {
                set[k] = json!(null);
            }
        }
        run(&mut h, "plcchannel", set).unwrap();
        for count in ["16", "8"] {
            type_over(&mut h, CHANNELS, count);
        }
    }
    // More channels lose nothing, and empty is not a count.
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 6, "text": "Pump run"})).unwrap();
    assert!(run(&mut h, "setprop", json!({"device": di.hex(), "key": "plc.channels", "value": null})).is_err());
    type_over(&mut h, CHANNELS, "32");
    assert_eq!(channel_count(&doc(&mut h), di), 32);
    // A wire keeps its channel too.
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 6, "text": null})).unwrap();
    run(&mut h, "newpage", json!({"title": "Inputs"})).unwrap();
    run(&mut h, "place", json!({"symbol": "lamp", "at": [100, 60]})).unwrap();
    run(&mut h, "wire", json!({"points": [[100, 220], [100, 65]]})).unwrap();
    run(&mut h, "plcchannels", json!({"slot": di.hex(), "first": 9, "from": [95, 150], "to": [105, 150]})).unwrap();
    let e = run(&mut h, "setprop", json!({"device": di.hex(), "key": "plc.channels", "value": "8"})).unwrap_err();
    assert!(e.contains("channel 9"), "{e}");
}

#[test]
fn a_drawn_slot_keeps_its_channel_count_when_its_type_changes_as_an_undrawn_one_does() {
    let (_tmp, mut h) = demo(std::sync::Arc::default());
    let n = node(&mut h, "plccpu", 4);
    let di = slot(&mut h, &n, "plcdi", 16);
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 15, "text": "Pump run"})).unwrap();
    run(&mut h, "plcpage", json!({"slot": di.hex()})).unwrap();
    // A new analogue input slot of this project has four.
    let v = run(&mut h, "plctype", json!({"slot": di.hex(), "plc_type": "AI"})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("keeps its 16 channels"), "{v}");
    let d = doc(&mut h);
    assert_eq!((slot_kind_of(&d, di), channel_count(&d, di)), (Some(SlotKind::Ai), 16));
    assert_eq!(super::counts_on_the_demo::iolist(&mut h, di)[15]["text"], "Pump run");
}

/// Type `text` in the field Properties calls `label`, and press Enter.
fn type_in(h: &mut H, label: &str, text: &str) {
    let field = |h: &H| h.query_all_by(|n| n.role() == egui::accesskit::Role::TextInput && n.label().as_deref() == Some(label)).next().is_some();
    assert!(field(h), "Properties has no field {label}");
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, label).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, label).type_text(text);
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(6);
}

/// What Checks says of device `c`: each row's kind and its words.
fn checks_on(h: &mut H, c: DeviceId) -> Vec<(String, String)> {
    let v = run(h, "checks", json!({"limit": 2000})).unwrap();
    let rows = v["checks"].as_array().unwrap();
    rows.iter()
        .filter(|r| r["object"]["device"] == c.hex())
        .map(|r| (r["kind"].as_str().unwrap().to_string(), r["which"].as_str().unwrap().to_string()))
        .collect()
}

const BACKPLANE: &str = "ecad.plc.slot.editor.backplane";
const SUPPLIES: &str = "ecad.plc.slot.editor.supplies";

#[test]
fn a_nodes_slot_limit_and_backplane_current_are_set_and_checked_against_its_slots() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 8);
    let slots = [slot(&mut h, &n, "plcdi", 16), slot(&mut h, &n, "plcdq", 16), slot(&mut h, &n, "plcai", 4)];

    // Fewer slots than it has: said of the slot left outside, in Checks and in its Properties.
    pick(&mut h, n);
    type_in(&mut h, "Slot limit", "2");
    let said = checks_on(&mut h, slots[2]);
    assert!(said.iter().any(|(k, _)| k == "slot-range"), "{said:?}");
    show_slot(&mut h, n, slots[2]);
    assert!(!reads(&h, "No checks on"), "Properties does not pass a slot that has a check");
    pick(&mut h, n);
    type_in(&mut h, "Slot limit", "none at all");
    assert!(reads(&h, "whole number"), "a refusal is said where it was typed");
    type_in(&mut h, "Slot limit", "8");
    assert!(checks_on(&mut h, slots[2]).iter().all(|(k, _)| k != "slot-range"));

    // No slot's current is known, then only some: the sum is at least that, and no pass is given.
    let cpu = controller(&mut h, n);
    show_slot(&mut h, n, cpu);
    type_over(&mut h, SUPPLIES, "300");
    let power = |h: &mut H| checks_on(h, n).into_iter().filter(|(k, _)| k.starts_with("power-")).collect::<Vec<_>>();
    assert!(power(&mut h).iter().any(|(k, _)| k == "power-load-missing"), "{:?}", power(&mut h));
    for (c, ma) in [(slots[0], "120"), (slots[1], "100 mA")] {
        show_slot(&mut h, n, c);
        type_over(&mut h, BACKPLANE, ma);
    }
    // The third slot's draw on another supply is not what it draws from the backplane.
    run(&mut h, "setprop", json!({"device": slots[2].hex(), "key": "supply_current", "value": "2 A"})).unwrap();
    pick(&mut h, n);
    take(&h, &deltas, "node-backplane-partly.png");
    assert!(reads(&h, "at least 220 mA of 300 mA"), "the known loads only");
    assert!(!reads(&h, "No checks on"));
    let said = power(&mut h);
    assert!(said.iter().any(|(_, w)| w.contains("at least")) && said.iter().all(|(k, _)| k != "power-over"), "{said:?}");

    // All known and over: an error, on the node and in Checks. The drawing and the edit are not refused.
    show_slot(&mut h, n, slots[2]);
    type_over(&mut h, BACKPLANE, "90");
    take(&h, &deltas, "slot-backplane.png");
    pick(&mut h, n);
    assert!(reads(&h, "310 mA of 300 mA") && !reads(&h, "at least"));
    assert!(power(&mut h).iter().any(|(k, w)| k == "power-over" && w.contains("backplane")), "{:?}", power(&mut h));
    take(&h, &deltas, "node-backplane-over.png");

    // A CPU that gives enough: nothing left to say.
    show_slot(&mut h, n, cpu);
    type_over(&mut h, SUPPLIES, "1000");
    pick(&mut h, n);
    assert_eq!(power(&mut h), []);
    assert!(reads(&h, "310 mA of 1000 mA"));
}

/// The Node list's **None** takes a slot out of its node in every language, and a node takes it back in.
#[test]
fn a_slot_is_taken_out_of_its_node_in_every_language() {
    use ecad_app::languages::Language;
    let (_tmp, mut h) = demo(std::sync::Arc::default());
    let n = node(&mut h, "plccpu", 4);
    let di = slot(&mut h, &n, "plcdi", 16);
    let node = |h: &mut H| ecad_electrical::plc::edit::slot_of(&doc(h), di).unwrap().node;
    for (language, code) in [(Language::English, "en"), (Language::German, "de"), (Language::French, "fr")] {
        h.state_mut().shell.state.language = language;
        show_slot(&mut h, n, di);
        assert_eq!(node(&mut h), Some(n));
        h.get_by_id("ecad.plc.slot.editor.node").click();
        h.run_steps(4);
        let none = ecad_app::text::scope(code, || ecad_app::text::label("None").to_string());
        h.get_by_label(&none).click();
        h.run_steps(6);
        assert_eq!(node(&mut h), None, "{code}: {none}");
        run(&mut h, "plcslot", json!({"slot": di.hex(), "node": n.hex()})).unwrap();
    }
}
