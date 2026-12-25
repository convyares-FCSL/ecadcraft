//! On the demo project, a slot's type and a channel's type and signal picked from their lists, on screen and by command,
//! for one channel or several; and a slot of several kinds of channel, said and addressed as what it has.

use super::counts_on_the_demo::{H, demo, iolist, node, pick, run, slot, view};
use super::iolist_on_the_demo::{page_of, printed};
use super::set_in_properties_on_the_demo::{reads, show_slot, type_over};
use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;
use ecad_app::workspace::ListAction;
use ecad_electrical::plc::rack::{CardType, slot_types};
use ecad_model::DeviceId;
use ecad_model::objects::plc::PlcType;
use ecad_widgets::table::{ColumnId, TableSource};
use eframe::egui;
use egui_kittest::kittest::Queryable;
use serde_json::json;

const TYPE: &str = "ecad.plc.card.editor.type";

fn column(h: &H, title: &str) -> ColumnId {
    view(h).source.columns().iter().find(|c| c.title == title).unwrap().id
}

/// Open the list of column `title` for the picked `channels` of slot `c`.
pub(super) fn open_list(h: &mut H, c: DeviceId, channels: &[u32], title: &str) {
    let col = column(h, title);
    let io = &mut h.state_mut().dialogs.reports.as_mut().unwrap().io;
    io.table.selection.set(channels.iter().map(|i| (c, *i)));
    assert!(io.table.start_edit(&io.source, (c, channels[0]), col));
    h.run_steps(6);
}

pub(super) fn click(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(8);
}

pub(super) fn column_of(h: &mut H, c: DeviceId, k: &str) -> Vec<String> {
    iolist(h, c).iter().map(|r| r[k].as_str().unwrap_or("").to_string()).collect()
}

fn stated(h: &mut H, c: DeviceId) -> PlcType {
    ecad_electrical::plc::edit::module_of(&doc(h), c).unwrap().plc_type.clone()
}

#[test]
fn several_channels_get_their_type_and_signal_from_the_lists_together() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let c = slot(&mut h, &n, "plcdi", 8);
    show_slot(&mut h, n, c);

    open_list(&mut h, c, &[4, 5], "Channel type");
    click(&mut h, "Edit Channel type.DQ");
    open_list(&mut h, c, &[6, 7], "Channel type");
    click(&mut h, "Edit Channel type.AI");
    assert_eq!(column_of(&mut h, c, "channel_type"), ["DI", "DI", "DI", "DI", "DQ", "DQ", "AI", "AI"]);

    // An analogue input offers what an analogue input carries, thermocouples and RTDs among it, and typing narrows it.
    open_list(&mut h, c, &[6, 7], "Signal");
    assert!(h.query_by_label("4..20 mA").is_some() && h.query_by_label("relay").is_none());
    take(&h, &deltas, "lists-signal.png");
    let find = "Edit Signal.find";
    h.get_by_id(find).type_text("thermocouple k");
    h.run_steps(4);
    assert!(h.query_by_label("Thermocouple K").is_some() && h.query_by_label("Pt100").is_none());
    h.key_press(egui::Key::Enter);
    h.run_steps(8);
    assert_eq!(column_of(&mut h, c, "signal")[6..], ["Thermocouple K", "Thermocouple K"]);
    // One of the person's own is last in the list, by the name typed.
    open_list(&mut h, c, &[7], "Signal");
    h.get_by_id(find).type_text("0..50 mV");
    h.run_steps(4);
    click(&mut h, "Edit Signal.own");
    assert_eq!(column_of(&mut h, c, "signal")[6..], ["Thermocouple K", "0..50 mV"]);
    // Esc closes the list and changes nothing.
    open_list(&mut h, c, &[0], "Signal");
    h.key_press(egui::Key::Escape);
    h.run_steps(6);
    assert!(h.query_by_id(find).is_none() && view(&h).table.edit.is_none());

    // The slot says what it has, wherever it is summed up, and each kind starts at its own first address.
    let summary = "4 DI, 2 DQ, 2 AI";
    assert!(view(&h).tiles.iter().any(|t| t.card() == Some(c) && t.what == summary));
    take(&h, &deltas, "lists-mixed.png");
    let addresses = column_of(&mut h, c, "address");
    assert!(addresses[4].contains('Q') && addresses[0].ends_with("0.0") && addresses[4].ends_with("0.0"), "{addresses:?}");
    let word: u32 = addresses[6].trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap();
    assert_eq!(word % 2, 0, "{addresses:?}");
    let page = page_of(&mut h, "lists.pdf");
    let printed = printed(&mut h, page);
    assert!(printed.iter().any(|t| t.contains("Slot 1") && t.contains(summary)), "{printed:?}");
}

#[test]
fn a_slots_type_is_any_of_the_definitions_or_one_of_the_persons_own() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 32);
    pick(&mut h, n);
    // Every type offered can be added by its word, reads back as it, and can be drawn.
    for (word, _, ty) in slot_types() {
        let v = run(&mut h, "plcadd", json!({"plc_type": word, "rack": n.hex()})).unwrap_or_else(|e| panic!("{word}: {e}"));
        let c = DeviceId::parse(v["device"].as_str().unwrap()).unwrap();
        assert_eq!(stated(&mut h, c), ty, "{word}");
        run(&mut h, "plcpage", json!({"card": c.hex()})).unwrap_or_else(|e| panic!("{word}: {e}"));
        assert_eq!(stated(&mut h, c), ty, "{word}, drawn");
    }
    // On screen: the free place's list, open at once, and one of the person's own.
    pick(&mut h, n);
    let io = &mut h.state_mut().dialogs.reports.as_mut().unwrap().io;
    assert!(io.handle(ListAction::AddSlot).is_none());
    h.run_steps(6);
    take(&h, &deltas, "lists-add.png");
    h.get_by_id("ecad.plc.add.find").type_text("Weighing");
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    h.run_steps(8);
    let c = view(&h).source.only().or_else(|| view(&h).tiles.iter().filter_map(|t| t.card()).next_back()).unwrap();
    assert!(matches!(stated(&mut h, c), PlcType::Custom(name) if name.as_str() == "Weighing"));
    // It has no channels until it is said what it has.
    show_slot(&mut h, n, c);
    type_over(&mut h, "ecad.plc.card.editor.channels", "4 AI, 2 DQ");
    assert_eq!(column_of(&mut h, c, "channel_type"), ["AI", "AI", "AI", "AI", "DQ", "DQ"]);
    assert!(view(&h).tiles.iter().any(|t| t.card() == Some(c) && t.what == "Weighing, 4 AI, 2 DQ"));

    // Properties offers them too: a mixed slot keeps each channel as it is.
    click(&mut h, TYPE);
    take(&h, &deltas, "lists-type.png");
    click(&mut h, &format!("{TYPE}.MIXED"));
    assert!(reads(&h, "It keeps its 6 channels"));
    h.get_by_label("Change PLC type").click();
    h.run_steps(8);
    assert_eq!(stated(&mut h, c), PlcType::Mixed);
    assert_eq!(column_of(&mut h, c, "channel_type"), ["AI", "AI", "AI", "AI", "DQ", "DQ"]);
    let e = run(&mut h, "plccardtype", json!({"card": c.hex(), "type": "lamp"})).unwrap_err();
    assert!(e.contains("SAFETY LOGIC") && e.contains("custom:"), "a wrong word is told those there are: {e}");
}

#[test]
fn a_drawn_slot_of_a_type_with_no_symbol_of_its_own_is_drawn_and_named_as_what_it_is() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let v = run(&mut h, "plcadd", json!({"plc_type": "mixed", "rack": n.hex(), "channels": "4 DI, 2 DQ"})).unwrap();
    let c = DeviceId::parse(v["device"].as_str().unwrap()).unwrap();
    let page = run(&mut h, "plcpage", json!({"card": c.hex()})).unwrap()["page"].as_str().unwrap().to_string();
    h.state_mut().show_page(ecad_model::PageId::parse(&page).unwrap()).unwrap();
    h.run_steps(4);
    take(&h, &deltas, "lists-drawn.png");
    assert_eq!(ecad_electrical::plc::draw::type_text(&doc(&mut h), c), "4 DI, 2 DQ");
    // Drawn, it changes among those with the same terminals, and no more channels are lost than were.
    run(&mut h, "plccardtype", json!({"card": c.hex(), "type": "Safety logic"})).unwrap();
    assert_eq!(stated(&mut h, c), PlcType::SafetyLogic);
    assert_eq!(column_of(&mut h, c, "channel_type"), ["DI", "DI", "DI", "DI", "DQ", "DQ"]);
    assert!(run(&mut h, "plccardtype", json!({"card": c.hex(), "type": "PS"})).is_err());
    run(&mut h, "plccardtype", json!({"card": c.hex(), "type": "DI"})).unwrap();
    assert_eq!(ecad_electrical::plc::card_type_of(&doc(&mut h), c), Some(CardType::Di));
}

#[test]
fn channels_are_set_together_by_command_and_addressed_as_the_slot_says() {
    let (_tmp, mut h) = demo(Deltas::default());
    let n = node(&mut h, "plccpu", 4);
    let c = slot(&mut h, &n, "plcdi", 8);
    let several = |h: &mut H, p: serde_json::Value| {
        let mut set = json!({"card": c.hex(), "channels": [4, 5, 6, 7]});
        set.as_object_mut().unwrap().extend(p.as_object().unwrap().clone());
        run(h, "plcchannel", set)
    };
    several(&mut h, json!({"kind": "DQ", "signal": "relay", "safe": "off"})).unwrap();
    assert_eq!(column_of(&mut h, c, "signal")[4..], ["relay"; 4]);
    for p in [json!({"text": "Pump"}), json!({"kind": "lamp"}), json!({"signal": "Pt100"}), json!({"channel": 1, "not_used": true})] {
        assert!(several(&mut h, p.clone()).is_err(), "{p}");
    }
    let e = several(&mut h, json!({"kind": "lamp"})).unwrap_err();
    assert!(e.contains("DQ") && e.contains("Measurement"), "{e}");
    let outputs = |h: &mut H| column_of(h, c, "address")[4..].to_vec();
    let apart = outputs(&mut h);
    let groups = |h: &mut H, v: &str| run(h, "setprop", json!({"device": c.hex(), "key": "plc.groups", "value": v}));
    groups(&mut h, "by_place").unwrap();
    let by_place = outputs(&mut h);
    assert!(apart[0].ends_with(".0") && by_place[0].ends_with(".4"), "{apart:?} {by_place:?}");
    assert!(groups(&mut h, "sideways").unwrap_err().contains("by_place"));
    groups(&mut h, "separate").unwrap();
    assert_eq!(outputs(&mut h), apart);
    // A slot of one kind has nothing to choose.
    let one = slot(&mut h, &n, "plcdq", 8);
    assert!(run(&mut h, "setprop", json!({"device": one.hex(), "key": "plc.groups", "value": "by_place"})).is_err());
}
