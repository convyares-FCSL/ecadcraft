//! On the demo project, the colour of each PLC type: a slot has its type's in every place it is shown, beside the type's
//! words, and takes a new one as soon as the setting changes.

use super::counts_on_the_demo::{H, demo, node, pick, run, slot, view};
use super::set_in_properties_on_the_demo::show_slot;
use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::take;
use ecad_model::DeviceId;
use ecad_model::palette::Color;
use ecad_widgets::table::{Cell, TableSource};
use ecad_widgets::tokens::hue::Hue;
use serde_json::json;

/// Slot `c`'s tile: its hue, and what it says it is.
fn tile(h: &H, c: DeviceId) -> (Option<Hue>, String) {
    let v = view(h);
    let i = v.tiles.iter().position(|t| t.slot() == Some(c)).unwrap();
    (v.strip[i].hue, v.strip[i].kind.clone())
}

/// The colours and the word in the type column of slot `c`'s first channel.
fn cell(h: &H, c: DeviceId) -> (Vec<Color>, String) {
    let source = &view(h).source;
    let column = source.columns().iter().find(|c| c.title == "Channel type").unwrap().id;
    match source.cell((c, 0), column) {
        Cell::Colour(colours, word) => (colours, word),
        Cell::Read { text, .. } => (Vec::new(), text),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_slot_has_the_colour_of_its_plc_type_beside_its_words() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 12);
    let di = slot(&mut h, &n, "plcdi", 16);
    let dq = slot(&mut h, &n, "plcdq", 16);
    let ai = slot(&mut h, &n, "plcai", 4);
    slot(&mut h, &n, "plcao", 4);
    slot(&mut h, &n, "plciol", 4);
    pick(&mut h, n);
    show_slot(&mut h, n, dq);
    take(&h, &deltas, "colours.png");
    h.state_mut().dialogs.reports.as_mut().unwrap().io.adding = Some(ecad_app::plc::list::Adding::Slot(6));
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::LIGHT);
    h.run_steps(4);
    take(&h, &deltas, "colours-light.png");
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
    h.run_steps(2);
    let hues: Vec<Hue> = [di, dq, ai].map(|c| tile(&h, c).0.expect("a colour of its own")).to_vec();
    assert!(hues[0] != hues[1] && hues[1] != hues[2] && hues[0] != hues[2], "{hues:?}");
    assert_eq!(cell(&h, dq), (vec![hues[1].shown()], "DQ".into()), "the table has the tile's colour, and the type's word");
    let (_, words) = tile(&h, dq);
    assert!(!words.is_empty());

    // Set for the project: every slot of the type takes it, no other does; `none` leaves the words.
    run(&mut h, "setdefault", json!({"key": "plc.dq.colour", "level": "project", "value": "brown"})).unwrap();
    h.run_steps(3);
    assert_eq!(tile(&h, dq), (Some(ecad_widgets::tokens::hue::BROWN), words.clone()));
    assert_eq!(tile(&h, di).0, Some(hues[0]));
    run(&mut h, "setdefault", json!({"key": "plc.dq.colour", "level": "project", "value": "none"})).unwrap();
    h.run_steps(3);
    assert_eq!((tile(&h, dq), cell(&h, dq)), ((None, words), (Vec::new(), "DQ".into())));
    // Only the colours offered can be set.
    assert!(run(&mut h, "setdefault", json!({"key": "plc.dq.colour", "level": "project", "value": "#ff0000"})).is_err());
    assert_eq!(tile(&h, dq).0, None);
}

/// Every colour's name and label is in the language shown.
#[test]
fn the_colours_are_offered_in_every_language() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    h.state_mut().open_settings(ecad_app::settings::Section::Plc);
    h.run_steps(4);
    take(&h, &deltas, "colours-settings.png");
    let words = <ecad_electrical::defaults::plc::TypeColour as ecad_model::Word>::WORDS;
    let labels = ["DI", "DQ"].map(|t| format!("Colour of a {t} slot"));
    for w in words.iter().map(|w| (*w).to_string()).chain(labels) {
        assert!(ecad_app::text::id_of(&w).is_some(), "{w}");
    }
}
