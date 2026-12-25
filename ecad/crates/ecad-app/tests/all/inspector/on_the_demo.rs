//! Properties edits on the demo project (`ecad-demo` writes it), by the mouse and keys: a field's whole text
//! selected and typed over, then left by a click on another object, keeps the typed text on the first object.

use crate::common::ById;
use eframe::egui::{self, Event};
use egui_kittest::kittest::NodeT;
use serde_json::json;

use crate::canvas::mouse::screen;
use crate::common::click;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::demo;

/// The description of the device tagged `tag`.
fn description(d: &ecad_model::Document, tag: &str) -> Option<String> {
    let c = d.devices().values().find(|c| c.tag.text().is_some_and(|t| *t == tag))?;
    c.description.as_ref().map(ToString::to_string)
}

/// Draw, -Q02 selected by a click, a triple-click in Description, typed text, then a click on -G01 on the
/// canvas: -Q02's description is the typed text and -G01's is unchanged.
#[test]
fn a_typed_over_field_is_kept_when_another_object_is_clicked() {
    let (_tmp, mut h, _) = demo("m4");
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [180, 100], "p2": [320, 200]})).unwrap();
    h.run_steps(3);
    let g01_before = description(&doc(&mut h), "-G01");
    let q02 = screen(&h, 245.0, 173.0);
    click(&mut h, q02);
    h.run_steps(3);
    let shown = h.state().props.lock().unwrap().view.sections.first().map(|s| s.title.clone()).unwrap_or_default();
    assert!(shown.ends_with("-Q02"), "the click selected -Q02: {shown}");
    let field = h.get_by_id("ecad.props.device.description").rect();
    h.event(Event::PointerButton { pos: field.center(), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.event(Event::PointerButton { pos: field.center(), button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    for _ in 0..2 {
        h.event(Event::PointerButton { pos: field.center(), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
        h.event(Event::PointerButton { pos: field.center(), button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    }
    h.run_steps(2);
    h.event(Event::Text("Isolator".into()));
    h.run_steps(2);
    let typed = h.get_by_id("ecad.props.device.description").accesskit_node().value().unwrap_or_default();
    assert_eq!(typed, "Isolator", "the typing replaced the whole text in the field");
    let g01 = screen(&h, 250.0, 142.5);
    click(&mut h, g01);
    h.run_steps(4);
    let d = doc(&mut h);
    assert_eq!(description(&d, "-Q02").as_deref(), Some("Isolator"), "-Q02 keeps the typed text");
    assert_eq!(description(&d, "-G01"), g01_before, "-G01 unchanged");
}

/// Typed in -Q02's Tag field: a tag with a space is refused, with the reason under the field, and nothing changes;
/// a short tag (`W1`, `Q7`) is written with the project's two digits, and the field says so in words.
#[test]
fn a_tag_is_validated_and_the_digit_rule_is_said() {
    use eframe::egui::Key;
    let (_tmp, mut h, _) = demo("m5");
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [180, 100], "p2": [320, 200]})).unwrap();
    h.run_steps(3);
    let q02 = screen(&h, 245.0, 173.0);
    click(&mut h, q02);
    h.run_steps(3);
    let type_tag = |h: &mut crate::shell::on_the_demo::H, text: &str| {
        h.get_by_id("ecad.props.device.tag").focus();
        h.run_steps(1);
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        h.get_by_id("ecad.props.device.tag").type_text(text);
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(4);
    };
    let before = crate::pages::project_panel::head(&mut h);
    type_tag(&mut h, "-CONVEYOR MOTOR");
    assert_eq!(crate::pages::project_panel::head(&mut h), before, "refused: nothing recorded");
    let err = h.state().props.lock().unwrap().errors.get("tag").map(ToString::to_string).unwrap_or_default();
    assert!(err.contains("no spaces"), "the reason under the field: {err}");
    type_tag(&mut h, "Q7");
    assert_eq!(crate::pages::project_panel::head(&mut h), before + 1, "one step");
    assert!(description(&doc(&mut h), "-Q07").is_some(), "written -Q07");
    let said = h.state().props.lock().unwrap().notes.get("tag").cloned().unwrap_or_default();
    assert!(said.starts_with("Tag -Q7 is written -Q07: tags here have 2 digits"), "the rule in words: {said:?}");
}

/// -Q02's and -G01's Properties: every rating row says its unit ("Rated current (A)"), the size says mm, and
/// neither a breaker nor a power supply has the ambiguous "Supply current (A)" (their current is their rating's).
#[test]
fn device_ratings_say_their_units_and_no_supply_current_on_breakers_or_power_supplies() {
    let (_tmp, mut h, _) = demo("b6");
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [180, 100], "p2": [320, 200]})).unwrap();
    h.run_steps(3);
    for (at, tag, want) in [((245.0, 173.0), "-Q02", "Rated current (A)"), ((250.0, 142.5), "-G01", "Output current (A)")] {
        let p = screen(&h, at.0, at.1);
        click(&mut h, p);
        h.run_steps(3);
        let view = h.state().props.lock().unwrap().view.clone();
        let s = view.sections.first().expect("a section");
        assert!(s.title.ends_with(tag), "{}", s.title);
        let labels: Vec<&str> = s.rows.iter().map(|r| r.label.as_str()).collect();
        assert!(labels.contains(&want), "{tag}: {want} in {labels:?}");
        assert!(labels.contains(&"Size W \u{d7} H \u{d7} D (mm)"), "{tag}: {labels:?}");
        assert!(!labels.contains(&"Supply current (A)"), "{tag}: {labels:?}");
        h.key_press(eframe::egui::Key::Escape);
        h.run_steps(2);
    }
}

/// The Symbol card is about what is selected: a power supply is named and has no contact table; a coil has both.
#[test]
fn the_symbol_card_names_a_power_supply_and_offers_it_no_contact_table() {
    let (_tmp, mut h, _) = demo("dev33");
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [180, 100], "p2": [320, 200]})).unwrap();
    h.run_steps(3);
    let p = screen(&h, 250.0, 142.5);
    click(&mut h, p);
    h.run_steps(3);
    let words = h.state().settings.inspector.device.as_ref().map(|d| d.symbol_words.clone()).unwrap_or_default();
    assert!(words.to_lowercase().contains("power supply") && !words.contains("coil"), "{words}");
    let doc = doc(&mut h);
    let table = |tag: &str| {
        let c = *doc.devices().iter().find(|(_, c)| c.tag.text().is_some_and(|t| *t == tag)).unwrap().0;
        let r = doc.representations_of(ecad_model::Subject::Device(c)).next().unwrap().0;
        let view =
            ecad_electrical::properties::device_section(&doc, &ecad_drawing_style::REGISTRY, None, &std::collections::BTreeSet::from([c]), Some(r));
        view.rows.iter().any(|r| r.key == ecad_electrical::references::devices::parse::MIRROR_KEY)
    };
    assert!(!table("-G01"));
    assert!(table("-K01"));
}

/// Publish and Lists ▸ Reports ▸ BOM on the demo: Columns ▸ Rating offers the rating fields a device has a value
/// for (-G01's voltages, current and power), not every field of every kind (no trip curve: no breaker has one).
#[test]
fn the_bom_offers_only_the_rating_columns_in_use() {
    let (_tmp, mut h, _) = demo("b6bom");
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Reports);
    h.run_steps(6);
    let in_use: Vec<&str> = h.state().dialogs.reports.as_ref().expect("the reports").ratings_in_use.iter().map(|(w, _)| *w).collect();
    for want in ["voltages", "current", "power"] {
        assert!(in_use.contains(&want), "{want} in {in_use:?}");
    }
    assert!(!in_use.contains(&"curve"), "{in_use:?}");
}

/// The Device card keeps its fields still: the checks about the selection are the Checks card's, never above
/// the fields. The first field, Tag, is at the same height for a device with no checks (-G01, its loads' currents typed) and one with checks (a
/// coil placed with no wires, -K09, whose open connection points are its symbol's).
#[test]
fn the_device_panel_keeps_its_fields_in_place_whatever_its_checks() {
    let (_tmp, mut h, _) = demo("m3");
    crate::pages::project_panel::ok(&mut h, r#"place {"symbol":"coil","at":[150,120],"tag":"K09"}"#);
    for tag in ["K01", "H01", "H02", "B01"] {
        crate::wires::volt_drop::draws(&mut h, tag, Some("0.1"));
    }
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [100, 100], "p2": [300, 200]})).unwrap();
    h.run_steps(3);
    let tag_top = |h: &mut crate::shell::on_the_demo::H, at: (f64, f64)| {
        let p = screen(h, at.0, at.1);
        click(h, p);
        h.run_steps(4);
        h.get_by_id("ecad.props.device.tag").rect().top()
    };
    let without = tag_top(&mut h, (250.0, 142.5));
    let lists = |h: &crate::shell::on_the_demo::H| {
        [h.query_by_id("ecad.inspector.checks.device").is_some(), h.query_by_id("ecad.inspector.checks.symbol").is_some()]
    };
    assert_eq!(lists(&h), [false, false], "no checks on -G01");
    let with = tag_top(&mut h, (150.0, 120.0));
    assert_eq!(without, with, "the field does not move with the checks");
    assert!(h.query_by_id("ecad.inspector.checks.symbol").is_some(), "-K09's symbol checks, in the Checks card");
}
