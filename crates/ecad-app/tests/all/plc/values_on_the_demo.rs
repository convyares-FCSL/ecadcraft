//! On the demo project, what the value of a channel stands for (`0..10 bar`) and whether the channel is a safety channel:
//! set in the channels table, in Properties and by command, and read off the printed list and the CSV.

use super::counts_on_the_demo::{H, demo, iolist, node, run, slot, view};
use super::iolist_on_the_demo::{csv, page_of, printed};
use super::lists_on_the_demo::{click, column_of, open_list};
use super::mixed_slot_on_the_demo::{channel, checks_on};
use super::set_in_properties_on_the_demo::{reads, show_slot};
use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;
use ecad_app::shell::cards::Card;
use ecad_model::{DeviceId, Subject};
use ecad_widgets::table::{ColumnId, TableSource};
use eframe::egui;
use serde_json::{Value, json};

/// Type `text` in column `title` for the picked `channels` of slot `c`, and press Enter.
fn type_in(h: &mut H, c: DeviceId, channels: &[u32], title: &str, text: &str) {
    open_list(h, c, channels, title);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    if text.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        h.event(egui::Event::Text(text.into()));
    }
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(8);
}

/// Column `title` of slot `c`'s table, channel by channel, as it reads.
fn cells(h: &H, c: DeviceId, title: &str) -> Vec<String> {
    let s = &view(h).source;
    let col: ColumnId = s.columns().iter().find(|x| x.title == title).unwrap().id;
    let of_slot = s.keys().iter().filter(|k| k.0 == c);
    of_slot.map(|k| s.cell(*k, col).text(&ecad_widgets::table::Words::default()).into_owned()).collect()
}

fn several(h: &mut H, c: DeviceId, channels: &[u32], what: Value) -> Result<Value, String> {
    let mut p = json!({"slot": c.hex(), "channels": channels});
    p.as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
    run(h, "plcchannel", p)
}

#[test]
fn a_range_is_typed_in_one_go_or_in_parts_for_one_channel_or_several() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let c = slot(&mut h, &n, "plcai", 8);
    show_slot(&mut h, n, c);
    assert_eq!(cells(&h, c, "Min"), [""; 8], "a blank one stays blank");
    assert!(!reads(&h, "WIP"));

    type_in(&mut h, c, &[0, 1, 2], "Min", "0 .. 10 bar");
    assert_eq!(column_of(&mut h, c, "range"), ["0..10 bar", "0..10 bar", "0..10 bar", "", "", "", "", ""]);
    type_in(&mut h, c, &[2], "Max", "2,5");
    assert_eq!((cells(&h, c, "Max")[2].as_str(), cells(&h, c, "Unit")[2].as_str()), ("2.5", "bar"));

    // The unit is picked from a list, which ends in one of the person's own; a range can be typed there too.
    open_list(&mut h, c, &[3, 4], "Unit");
    take(&h, &deltas, "values-units.png");
    click(&mut h, "Edit Unit.°C");
    for (i, typed) in [(5, "pulses"), (6, "0..60 m3/h")] {
        open_list(&mut h, c, &[i], "Unit");
        h.get_by_id("Edit Unit.find").type_text(typed);
        h.run_steps(4);
        click(&mut h, "Edit Unit.own");
    }
    assert_eq!(column_of(&mut h, c, "range")[2..], ["0..2.5 bar", "°C", "°C", "pulses", "0..60 m³/h", ""]);
    // Its own unit's name is kept when its ends are typed.
    channel(&mut h, c, 5, json!({"range": "0..500 pulses"})).unwrap();
    // Emptied, it is gone.
    type_in(&mut h, c, &[1], "Min", "");
    assert_eq!(iolist(&mut h, c)[1]["range"], "..10 bar");
    channel(&mut h, c, 1, json!({"range": null})).unwrap();
    assert!(iolist(&mut h, c)[1]["range"].is_null());
}

#[test]
fn a_range_by_command_is_refused_in_words_and_only_one_that_spans_nothing_is_a_check() {
    let (_tmp, mut h) = demo(Deltas::default());
    let n = node(&mut h, "plccpu", 4);
    let c = slot(&mut h, &n, "plcai", 4);
    several(&mut h, c, &[0, 1], json!({"min": -50, "max": "150", "unit": "degC"})).unwrap();
    assert_eq!(iolist(&mut h, c)[1]["range"], "-50..150 °C");
    let e = channel(&mut h, c, 0, json!({"range": "0..10 barr"})).unwrap_err();
    assert!(e.contains("barr") && e.contains("mbar") && e.contains("custom:"), "{e}");
    assert!(channel(&mut h, c, 0, json!({"min": "low"})).is_err());
    assert_eq!(iolist(&mut h, c)[0]["range"], "-50..150 °C", "a refusal changes nothing");

    let flat = |h: &mut H| checks_on(h, c).iter().filter(|k| *k == "channel-range").count();
    channel(&mut h, c, 2, json!({"range": "0.. %"})).unwrap();
    assert_eq!(flat(&mut h), 0, "nothing is asked for what is left out");
    for (range, found) in [("100..0 %", 0), ("5..5 bar", 1), ("0..10 bar", 0)] {
        channel(&mut h, c, 2, json!({"range": range})).unwrap();
        assert_eq!(flat(&mut h), found, "{range}");
    }
    channel(&mut h, c, 2, json!({"range": "5..5 bar", "not_used": true})).unwrap();
    assert_eq!(flat(&mut h), 0, "a channel not used is quiet");

    // A digital channel has none, and one made digital loses what it had.
    let di = slot(&mut h, &n, "plcdi", 4);
    let e = channel(&mut h, di, 0, json!({"range": "0..10 bar"})).unwrap_err();
    assert!(e.contains("digital input"), "{e}");
    channel(&mut h, c, 0, json!({"kind": "DI"})).unwrap();
    channel(&mut h, c, 0, json!({"kind": "AI"})).unwrap();
    assert!(iolist(&mut h, c)[0]["range"].is_null());
}

/// Two slots: a safety slot of four inputs and two outputs, one input and one output of it ordinary; and an analogue
/// slot with a range on three of its channels.
fn slots(h: &mut H) -> (DeviceId, DeviceId, DeviceId) {
    let n = node(h, "plccpu", 8);
    let v = run(h, "plcadd", json!({"plc_type": "mixed", "node": n.hex(), "channels": "4 DI, 2 DQ"})).unwrap();
    let safe = DeviceId::parse(v["device"].as_str().unwrap()).unwrap();
    run(h, "setprop", json!({"device": safe.hex(), "key": "plc.safety_rated", "value": "yes"})).unwrap();
    let ai = slot(h, &n, "plcai", 4);
    for (c, i, text, tag) in [
        (safe, 0, "Emergency stop, channel 1", "EStop_Ch1"),
        (safe, 1, "Emergency stop, channel 2", "EStop_Ch2"),
        (safe, 2, "Guard door closed", "Guard_Door_Closed"),
        (safe, 3, "Reset button", "Reset_Button"),
        (safe, 4, "Main contactor", "Main_Contactor"),
        (safe, 5, "Reset lamp", "Reset_Lamp"),
        (ai, 0, "Hydraulic pressure at the pump outlet, before the filter", "Hydraulic_Pressure"),
        (ai, 1, "Cooling water flow", "Cooling_Water_Flow"),
        (ai, 2, "Oil temperature", "Oil_Temperature"),
    ] {
        channel(h, c, i, json!({"text": text, "plc_variable": tag})).unwrap();
    }
    several(h, safe, &[3, 5], json!({"safety": "standard"})).unwrap();
    channel(h, ai, 0, json!({"range": "0..250 bar"})).unwrap();
    channel(h, ai, 1, json!({"range": "0..60 m3/h"})).unwrap();
    channel(h, ai, 2, json!({"signal": "Pt100", "range": "-50..150 °C"})).unwrap();
    (n, safe, ai)
}

#[test]
fn a_channels_safety_is_its_slots_until_it_states_its_own() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let (n, safe, ai) = slots(&mut h);
    show_slot(&mut h, n, safe);
    take(&h, &deltas, "values-safety.png");
    assert_eq!(cells(&h, safe, "Safety"), ["Safety", "Safety", "Safety", "Standard", "Safety", "Standard"]);
    // The part switches off its safety output; the ordinary one is set as any other.
    channel(&mut h, safe, 5, json!({"safe": "hold"})).unwrap();
    assert!(channel(&mut h, safe, 4, json!({"safe": "hold"})).unwrap_err().contains("safety-rated"));
    // Picked for several, given back to the slot, and a wrong word told those there are.
    open_list(&mut h, safe, &[3, 5], "Safety");
    click(&mut h, "Edit Safety.slot");
    assert_eq!(cells(&h, safe, "Safety"), ["Safety"; 6]);
    let e = channel(&mut h, safe, 3, json!({"safety": "sil2"})).unwrap_err();
    assert!(e.contains("safety, standard"), "{e}");
    // An ordinary slot says nothing, until one of its channels does.
    show_slot(&mut h, n, ai);
    take(&h, &deltas, "values-ranges.png");
    assert_eq!(cells(&h, ai, "Safety"), [""; 4]);
    channel(&mut h, ai, 3, json!({"safety": "safety"})).unwrap();
    assert_eq!(cells(&h, ai, "Safety"), ["", "", "", "Safety"]);
}

#[test]
fn the_page_the_csv_and_the_tag_table_say_the_range_and_the_safety() {
    let (tmp, mut h) = demo(Deltas::default());
    let (n, safe, ai) = slots(&mut h);
    let di = slot(&mut h, &n, "plcdi", 4);
    let page = page_of(&mut h, "values.pdf");
    let words = printed(&mut h, page);
    for want in ["0..250 bar", "0..60 m³/h", "-50..150 °C", "Standard"] {
        assert!(words.iter().any(|t| t == want), "{want}: {words:?}");
    }
    // Every slot has the report's columns, under a header row of its own.
    let times = |t: &str| words.iter().filter(|w| *w == t).count();
    let slots = times("Channel");
    assert!(slots >= 3, "{words:?}");
    assert_eq!((times("Range"), times("Safety")), (slots, slots + 4), "one heading for each slot, and four safety channels");
    let rows = csv(&mut h);
    let of = |h: &mut H, c: DeviceId, i: usize, column: &str| {
        let tag = ecad_electrical::devices::tags::tag_words(&doc(h), c);
        rows.iter().filter(|r| r["Slot tag"] == tag).nth(i).unwrap()[column].clone()
    };
    assert_eq!((of(&mut h, ai, 0, "Range"), of(&mut h, ai, 3, "Range")), ("0..250 bar".into(), String::new()));
    assert_eq!((of(&mut h, safe, 0, "Safety"), of(&mut h, safe, 3, "Safety")), ("Safety".into(), "Standard".into()));
    assert_eq!(of(&mut h, di, 0, "Safety"), "", "nobody says: never a no");

    let path = tmp.path().join("tags.csv");
    run(&mut h, "plcexport", json!({"path": path.to_string_lossy()})).unwrap();
    let table = std::fs::read_to_string(&path).unwrap();
    assert!(table.lines().any(|l| l.starts_with("Hydraulic_Pressure") && l.contains("0..250 bar")), "{table}");
}

#[test]
fn a_drawn_channels_properties_set_its_range_and_its_safety() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let (_, safe, ai) = slots(&mut h);
    // Only the Device card open, with room for its rows, and the slot's first channel selected.
    h.set_size(egui::vec2(1920.0, 1500.0));
    let select = |h: &mut H, c: DeviceId| {
        run(h, "plcpage", json!({"slot": c.hex()})).unwrap();
        let d = doc(h);
        let first = |r: &ecad_model::Representation| {
            let points = r.connection_points.keys().filter_map(|t| d.connection_points().get(t)?.key.as_ref()?.channel());
            points.map(|(i, _)| i).min() == Some(0)
        };
        let rep = d.representations_of(Subject::Device(c)).find(|(_, r)| first(r)).unwrap().0;
        h.state_mut().goto_symbols(&[rep]).unwrap();
        h.state_mut().open_inspector();
        h.run_steps(5);
        crate::inspector::tabs::only(h, Card::Device);
    };
    select(&mut h, ai);
    let notes = ecad_app::inspector::section_name("notes");
    h.get_by_id(&notes).scroll_to_me();
    h.run_steps(5);
    h.get_by_id(&notes).click();
    h.run_steps(5);
    take(&h, &deltas, "values-properties.png");
    assert!(reads(&h, "0..250 bar"), "its range");
    run(&mut h, "setprop", json!({"device": ai.hex(), "key": "plc.ch.0.range", "value": "0..400 bar"})).unwrap();
    h.run_steps(3);
    assert!(reads(&h, "0..400 bar"));
    select(&mut h, safe);
    take(&h, &deltas, "values-properties-safety.png");
    run(&mut h, "setprop", json!({"device": safe.hex(), "key": "plc.ch.0.safety", "value": "Standard channel"})).unwrap();
    h.run_steps(3);
    assert!(reads(&h, "Standard channel"));
    assert_eq!(iolist(&mut h, safe)[0]["safety"], "standard");
}
