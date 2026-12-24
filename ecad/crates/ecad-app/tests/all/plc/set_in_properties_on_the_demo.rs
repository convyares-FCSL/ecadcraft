//! On the demo project, what a node and a slot are given in Properties, on screen and by command: a slot's channel
//! count, kept by a change of type and never lowered over a channel that would lose something.

use super::counts_on_the_demo::{H, demo, node, pick, run, slot};
use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;
use ecad_app::plc::list::Focus;
use ecad_electrical::plc::card_type_of;
use ecad_electrical::plc::rack::{CardType, channel_count};
use ecad_model::DeviceId;
use eframe::egui;
use egui_kittest::kittest::Queryable;
use serde_json::json;

/// Type `text` over what field `id` of Properties holds, and press Enter.
fn type_over(h: &mut H, id: &str, text: &str) {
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
fn show_slot(h: &mut H, n: DeviceId, c: DeviceId) {
    pick(h, n);
    let io = &mut h.state_mut().dialogs.reports.as_mut().unwrap().io;
    let at = io.tiles.iter().position(|t| t.card() == Some(c)).unwrap();
    io.select(at);
    io.focus = Focus::Slot;
    h.run_steps(6);
}

/// Whether a text on screen holds `words`.
fn reads(h: &H, words: &str) -> bool {
    h.query_all_by(|n| n.label().is_some_and(|l| l.contains(words)) || n.value().is_some_and(|l| l.contains(words))).next().is_some()
}

const CHANNELS: &str = "ecad.plc.card.editor.channels";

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
    for p in [json!({"text": "Pump run"}), json!({"tag": "Pump_Run"}), json!({"address": "I9.0"})] {
        let mut set = p.clone();
        set["card"] = json!(di.hex());
        set["channel"] = json!(6);
        run(&mut h, "plcchannel", set.clone()).unwrap();
        type_over(&mut h, CHANNELS, "4");
        assert_eq!(channel_count(&doc(&mut h), di), 8, "{p}");
        assert!(reads(&h, "channel 6"), "says which: {p}");
        take(&h, &deltas, "slot-channels-refused.png");
        let e = run(&mut h, "setprop", json!({"device": di.hex(), "key": "plc.channels", "value": "4"})).unwrap_err();
        assert!(e.contains("channel 6"), "{e}");
        for k in ["text", "tag", "address"] {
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
    run(&mut h, "plcchannel", json!({"card": di.hex(), "channel": 6, "text": "Pump run"})).unwrap();
    assert!(run(&mut h, "setprop", json!({"device": di.hex(), "key": "plc.channels", "value": null})).is_err());
    type_over(&mut h, CHANNELS, "32");
    assert_eq!(channel_count(&doc(&mut h), di), 32);
    // A wire keeps its channel too.
    run(&mut h, "plcchannel", json!({"card": di.hex(), "channel": 6, "text": null})).unwrap();
    run(&mut h, "newpage", json!({"title": "Inputs"})).unwrap();
    run(&mut h, "place", json!({"symbol": "lamp", "at": [100, 60]})).unwrap();
    run(&mut h, "wire", json!({"points": [[100, 220], [100, 65]]})).unwrap();
    run(&mut h, "plcchannels", json!({"card": di.hex(), "first": 9, "from": [95, 150], "to": [105, 150]})).unwrap();
    let e = run(&mut h, "setprop", json!({"device": di.hex(), "key": "plc.channels", "value": "8"})).unwrap_err();
    assert!(e.contains("channel 9"), "{e}");
}

#[test]
fn a_drawn_slot_keeps_its_channel_count_when_its_type_changes_as_an_undrawn_one_does() {
    let (_tmp, mut h) = demo(std::sync::Arc::default());
    let n = node(&mut h, "plccpu", 4);
    let di = slot(&mut h, &n, "plcdi", 16);
    run(&mut h, "plcchannel", json!({"card": di.hex(), "channel": 15, "text": "Pump run"})).unwrap();
    run(&mut h, "plcpage", json!({"card": di.hex()})).unwrap();
    // A new analogue input slot of this project has four.
    let v = run(&mut h, "plccardtype", json!({"card": di.hex(), "type": "AI"})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("keeps its 16 channels"), "{v}");
    let d = doc(&mut h);
    assert_eq!((card_type_of(&d, di), channel_count(&d, di)), (Some(CardType::Ai), 16));
    assert_eq!(super::counts_on_the_demo::iolist(&mut h, di)[15]["text"], "Pump run");
}
