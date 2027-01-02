//! Wiring ▸ Wire types: a type's sizes, the figures of each and the colours it is sold in (docs/user/wires.md, "The Wire types table").

use ecad_app::settings::wire_types::{ADD_SIZE, AMPS, COLOUR_PART_NO, OTHER, PART_NO, SERIES, TICKS, WEIGHT, WireTypes};
use ecad_app::shell::{Tab, Workspace};
use ecad_model::objects::styles::wire_sizes::SizeLine;
use ecad_widgets::table::{Cell, ColumnId, TableSource as _};
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::rating::H;
use super::volt_drop::{demo, run};
use crate::canvas::mouse::{Deltas, doc, head, shot};
use crate::common::{ById, has_key};

/// A type of the demo with two sizes, picked in its tab.
fn trial(h: &mut H) {
    run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Trial wire", "fields": {"insulation": "pvc", "manufacturer": "Acme"}}));
    let colours = json!([{"colour": "BK", "manufacturer_part_no": "T-1-BK"}, {"colour": "BU", "manufacturer_part_no": "T-1-BU"}]);
    run(h, "wiresize", json!({"wire_type": "Trial wire", "size": "1", "colours": colours, "amps": 10, "weight": 20, "copper": 10}));
    run(h, "wiresize", json!({"wire_type": "Trial wire", "size": "18 AWG", "amps": 9}));
    h.state_mut().open_wire_types();
    h.run_steps(4);
    let id = view(h).types.rows.iter().find(|r| r.name == "Trial wire").map(|r| r.id.clone());
    h.state_mut().settings.wire_types.pick(id);
    h.run_steps(4);
}

fn view(h: &H) -> &WireTypes {
    &h.state().settings.wire_types
}

fn line(h: &mut H, size: &str) -> SizeLine {
    let d = doc(h);
    let id = ecad_electrical::styles::find(&d, &ecad_electrical::styles::wire::CATALOGUE, "Trial wire").unwrap();
    let all = ecad_electrical::styles::wire::size_lines(&d, &id);
    all.into_iter().find(|l| l.size.to_string() == size).unwrap_or_else(|| panic!("no {size}"))
}

/// Type `text` into cell (`k`, `col`) of the sizes and press Enter.
fn edit(h: &mut H, k: usize, col: ColumnId, text: &str) {
    let v = &mut h.state_mut().settings.wire_types;
    assert!(v.size_table.start_edit(&v.sizes, k, col), "the cell is set here");
    v.size_table.edit.as_mut().unwrap().text = text.into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(5);
}

#[test]
fn a_size_holds_the_figures_and_a_click_ticks_a_colour() {
    let (_t, mut h) = demo(Deltas::default());
    trial(&mut h);
    assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Wiring, Tab::WireTypes));
    assert_eq!(view(&h).sizes.lines.len(), 1, "the ISO series is shown: the gauge is not in it");

    // A figure typed is one step, and touches nothing else of the size.
    let (was, before) = (head(&mut h), line(&mut h, "1"));
    edit(&mut h, 0, AMPS, "12.5");
    assert_eq!(head(&mut h), was + 1);
    let now = line(&mut h, "1");
    assert_eq!(now.amps.map(|a| a.0), Some(12.5));
    assert_eq!(SizeLine { amps: before.amps, ..now }, before);
    edit(&mut h, 0, WEIGHT, "");
    assert_eq!(line(&mut h, "1").weight, None, "a blank clears it");
    edit(&mut h, 0, WEIGHT, "heavy");
    assert!(view(&h).size_table.refusal.is_some(), "said under its cell");
    h.key_press(Key::Escape);
    h.run_steps(3);

    // A colour is ticked, and its tick taken off, by a click.
    let codes = |h: &mut H| line(h, "1").colours.iter().map(|c| c.colours.to_string()).collect::<Vec<_>>();
    h.get_by_label("Red, 1 mm\u{b2}").click();
    h.run_steps(5);
    assert_eq!(codes(&mut h), ["BK", "BU", "RD"]);
    h.get_by_label("Red, 1 mm\u{b2}").click();
    h.run_steps(5);
    assert_eq!(codes(&mut h), ["BK", "BU"]);
    assert_eq!(
        line(&mut h, "1").colours[0].manufacturer_part_no.as_ref().map(ToString::to_string).as_deref(),
        Some("T-1-BK"),
        "the others keep theirs"
    );
    // One that is not among the usual ones is picked under Other colour, and is then a tick of its own.
    let v = &mut h.state_mut().settings.wire_types;
    assert!(v.size_table.start_edit(&v.sizes, 0, OTHER));
    h.run_steps(4);
    h.event(eframe::egui::Event::Text("PK".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(5);
    assert_eq!(codes(&mut h), ["BK", "BU", "PK"]);
    let Cell::Swatches(all) = view(&h).sizes.cell(0, TICKS) else { panic!("the colours are swatches") };
    assert_eq!((all.len(), all.iter().filter(|s| s.on).count()), (10, 3));
}

#[test]
fn a_part_number_is_typed_once_for_every_colour_or_for_each() {
    let (_t, mut h) = demo(Deltas::default());
    trial(&mut h);
    let numbers = |h: &mut H| line(h, "1").colours.iter().map(|c| c.manufacturer_part_no.as_ref().map(ToString::to_string)).collect::<Vec<_>>();
    assert_eq!(view(&h).sizes.cell(0, PART_NO), Cell::Input("T-1-*".into()), "the same but for the colour");
    edit(&mut h, 0, PART_NO, "T-9");
    assert!(view(&h).size_table.refusal.is_some(), "one number for two colours is asked about");
    h.key_press(Key::Escape);
    h.run_steps(3);
    edit(&mut h, 0, PART_NO, "N*-1");
    assert_eq!(numbers(&mut h), [Some("NBK-1".to_string()), Some("NBU-1".to_string())]);

    // Its colours stand under the sizes once it is picked, each with its own.
    let size = view(&h).sizes.lines[0].size;
    h.state_mut().settings.wire_types.size = Some(size);
    edit(&mut h, 0, AMPS, "11");
    let v = &mut h.state_mut().settings.wire_types;
    assert!(v.colour_table.start_edit(&v.colours, 1, COLOUR_PART_NO));
    v.colour_table.edit.as_mut().unwrap().text = "Own-7".into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(5);
    assert_eq!(numbers(&mut h), [Some("NBK-1".to_string()), Some("Own-7".to_string())]);
    assert!(matches!(view(&h).sizes.cell(0, PART_NO), Cell::Read { .. }), "two numbers that differ are not one");
}

#[test]
fn a_size_of_either_series_is_offered_and_any_other_typed() {
    let (_t, mut h) = demo(Deltas::default());
    trial(&mut h);
    let press = |h: &mut H, id: &str| {
        h.get_by_id(id).click();
        h.run_steps(5);
    };
    press(&mut h, ADD_SIZE);
    assert!(!has_key(&h, &format!("{ADD_SIZE}.1")), "the size it has is not offered");
    press(&mut h, &format!("{ADD_SIZE}.2.5"));
    assert_eq!(line(&mut h, "2.5"), SizeLine::new(ecad_model::objects::wire::WireSize::parse("2.5").unwrap()), "with no figure guessed");
    assert_eq!(view(&h).size.map(|s| s.to_string()).as_deref(), Some("2.5"), "and it is the one picked");
    press(&mut h, &format!("{SERIES}.us, awg"));
    assert!(view(&h).shows_us());
    assert_eq!(view(&h).sizes.lines.iter().map(|l| l.size.to_string()).collect::<Vec<_>>(), ["18 AWG"]);
    press(&mut h, ADD_SIZE);
    press(&mut h, &format!("{ADD_SIZE}.14 AWG"));
    line(&mut h, "14 AWG");
    press(&mut h, ADD_SIZE);
    let kcmil = format!("{ADD_SIZE}.250 kcmil");
    // Typed, as the list is longer than it is high.
    h.get_by_id(&format!("{ADD_SIZE}.find")).type_text("250");
    h.run_steps(3);
    press(&mut h, &kcmil);
    line(&mut h, "250 kcmil");
    assert_eq!(view(&h).sizes.lines.iter().map(|l| l.size.to_string()).collect::<Vec<_>>(), ["18 AWG", "14 AWG", "250 kcmil"]);
}

/// Pictures of the tab, for a person to look at (only where a folder for them is set).
#[test]
fn look_check_wire_types() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let tmp = tempfile::Builder::new().prefix("ecad-look-wire-types-").tempdir().unwrap();
    for (w, high) in [(1920.0_f32, 1080.0_f32), (1366.0, 768.0)] {
        let folder = tmp.path().join(w.to_string());
        std::fs::create_dir(&folder).unwrap();
        let path = crate::checks::ui::demo_file(&folder);
        let deltas: Deltas = std::sync::Arc::default();
        let mut h = crate::shell::look::window(w, high, deltas.clone());
        h.state_mut().close_project();
        h.run_steps(3);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(3);
        trial(&mut h);
        let table = "Size,Colour,OD,Weight,Copper,Amps,Resistance\n0.5,BU,2,10,5,5,40\n0.75,\"BU,RD\",2.5,15,7,8,30\n1.5,\"BK,BN,GY,GN/YE\",3.5,30,15,15,15\n\
                     2.5,\"BK,BN,GY,GN/YE\",4,40,25,20,8\n4,\"BK,GN/YE\",5,60,40,30,5\n6,\"BK,GN/YE,WH/BU\",6,80,60,40,3\n10,GN/YE,7,120,100,60,2\n";
        run(&mut h, "importlist", json!({"text": table, "kind": "wire_types", "wire_type": "Trial wire"}));
        h.run_steps(6);
        h.get_by_label("Black, 1 mm\u{b2}").click();
        h.run_steps(4);
        h.get_by_label("Black, 1 mm\u{b2}").click();
        h.run_steps(10);
        let _ = shot(&h, &deltas, &out.join(format!("wire-types-{w}.png")));
        h.get_by_id(ADD_SIZE).click();
        h.run_steps(8);
        let _ = shot(&h, &deltas, &out.join(format!("add-size-{w}.png")));
        h.key_press(Key::Escape);
        h.run_steps(3);
        h.state_mut().shell.state.language = ecad_app::languages::Language::German;
        h.run_steps(8);
        let _ = shot(&h, &deltas, &out.join(format!("german-{w}.png")));
        h.state_mut().shell.state.language = ecad_app::languages::Language::English;
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::LIGHT);
        h.run_steps(8);
        let _ = shot(&h, &deltas, &out.join(format!("light-{w}.png")));
        h.state_mut().open_standard(None);
        h.run_steps(8);
        let _ = shot(&h, &deltas, &out.join(format!("standards-{w}.png")));
    }
}
