//! A device's front set in Properties: the terminals along its edges as they are printed on it. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::inspector;
use ecad_app::shell::cards::Card;
use ecad_app::shell::state::RightTab;
use ecad_electrical::panel::terminals::lines;
use ecad_model::{DeviceId, RepresentationId, Subject};
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{doc, take};
use crate::pages::project_workspace::H;

use super::items_on_the_demo::{layout, run};

/// Three-pole breakers on a page of their own, each with a size, in +CP1.
fn breakers(h: &mut H, code: &str, at: &[i32]) -> Vec<DeviceId> {
    run(h, "newpage", json!({"title": "Feeders"}));
    let schematic = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(schematic).unwrap();
    h.run_steps(3);
    let one = |x: &i32| {
        let id = run(h, "place", json!({"symbol": "mcb3", "at": [x, 200]}))["device"].as_str().unwrap().to_string();
        for (key, value) in [("location", code), ("size", "54x90x70"), ("mounting", "rail")] {
            run(h, "setprop", json!({"device": id, "key": key, "value": value}));
        }
        DeviceId::parse(&id).unwrap()
    };
    at.iter().map(one).collect()
}

/// `devices` selected by their symbols, with what their Device card says of their datasheet open.
fn select(h: &mut H, devices: &[DeviceId]) {
    let d = doc(h);
    let reps: Vec<RepresentationId> = devices.iter().filter_map(|c| Some(d.representations_of(Subject::Device(*c)).next()?.0)).collect();
    h.state_mut().goto_symbols(&reps).unwrap();
    h.state_mut().open_inspector(RightTab::Device);
    for x in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[x.index()] = x == Card::Device;
    }
    h.run_steps(5);
    if h.query_by_id(TOP).is_none() {
        h.get_by_id(&inspector::section_name("datasheet")).scroll_to_me();
        h.run_steps(3);
        h.get_by_id(&inspector::section_name("datasheet")).click();
        h.run_steps(8);
    }
}

const TOP: &str = "ecad.props.device.terminals_top";

fn shown(h: &H, id: &str) -> String {
    h.get_by_id(id).accesskit_node().value().unwrap_or_default()
}

fn type_into(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    if text.is_empty() {
        h.key_press(Key::Backspace);
    } else {
        h.get_by_id(id).type_text(text);
    }
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(5);
}

/// One typing for two equal devices; what is left out, and what they do not have, is said under the line; emptied it is Auto again.
#[test]
fn a_line_of_terminals_is_typed_once_for_equal_devices() {
    let deltas = Deltas::default();
    let (_dir, mut h, e, _) = layout(&deltas);
    h.set_size(vec2(1920.0, 1080.0));
    let code = ecad_electrical::panel::checks::code(&doc(&mut h), &doc(&mut h).enclosures()[&e]);
    let both = breakers(&mut h, &code, &[100, 160]);
    let auto = lines(&doc(&mut h), both[0])[0].typed();
    let words: Vec<&str> = auto.split(' ').collect();
    select(&mut h, &both);
    let _ = take(&h, &deltas, "1-auto-for-two.png");
    type_into(&mut h, TOP, &format!("{} XX {}", words[0], words[1]));
    let typed = format!("{} - {}", words[0], words[1]);
    for d in &both {
        assert_eq!(lines(&doc(&mut h), *d)[0].typed(), typed);
    }
    assert_eq!(shown(&h, TOP), typed);
    let says = |h: &H, text: &str| h.query_all_by_label_contains(text).next().is_some();
    assert!(says(&h, "XX"), "what they do not have");
    assert!(says(&h, "Not placed"), "what was left out");
    let _ = take(&h, &deltas, "2-typed-for-two.png");
    select(&mut h, &both[..1]);
    assert_eq!(shown(&h, TOP), typed);
    type_into(&mut h, TOP, "");
    assert!(lines(&doc(&mut h), both[0])[0].auto);
    assert!(!lines(&doc(&mut h), both[1])[0].auto, "the other one keeps its line");
}
