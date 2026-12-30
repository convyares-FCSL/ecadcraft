//! Properties edits on the demo project (`ecad-demo` writes it), by the mouse and keys: a field's whole text
//! selected and typed over, then left by a click on another object, keeps the typed text on the first object.

use crate::common::ById;
use eframe::egui::{self, Event};
use egui_kittest::kittest::NodeT;
use serde_json::json;

use crate::canvas::mouse::screen;
use crate::common::click;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo, symbol_at};

/// Brings the power supply -G01 and its breaker -Q02 near, on the first page.
fn near_the_supply(h: &mut H) {
    let g01 = symbol_at(&doc(h), "Power distribution", "-G01");
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [g01.x - 70.0, g01.y - 40.0], "p2": [g01.x + 70.0, g01.y + 60.0]})).unwrap();
}

/// A point on the lines of `tag`'s symbol there, clear of its middle.
fn on_symbol(h: &mut H, tag: &str) -> egui::Pos2 {
    let at = symbol_at(&doc(h), "Power distribution", tag);
    screen(h, at.x, at.y + if tag == "-Q02" { 3.0 } else { 2.5 })
}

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
    near_the_supply(&mut h);
    h.run_steps(3);
    let g01_before = description(&doc(&mut h), "-G01");
    let q02 = on_symbol(&mut h, "-Q02");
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
    let g01 = on_symbol(&mut h, "-G01");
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
    near_the_supply(&mut h);
    h.run_steps(3);
    let q02 = on_symbol(&mut h, "-Q02");
    click(&mut h, q02);
    h.run_steps(3);
    let type_tag = |h: &mut H, text: &str| {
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
/// neither a breaker nor a power supply has the ambiguous "Current drawn (A)" (their current is their rating's).
#[test]
fn device_ratings_say_their_units_and_no_current_drawn_on_breakers_or_power_supplies() {
    let (_tmp, mut h, _) = demo("b6");
    near_the_supply(&mut h);
    h.run_steps(3);
    for (tag, want) in [("-Q02", "Rated current (A)"), ("-G01", "Output current (A)")] {
        let p = on_symbol(&mut h, tag);
        click(&mut h, p);
        h.run_steps(3);
        let view = h.state().props.lock().unwrap().view.clone();
        let s = view.sections.first().expect("a section");
        assert!(s.title.ends_with(tag), "{}", s.title);
        let labels: Vec<&str> = s.rows.iter().map(|r| r.label.as_str()).collect();
        assert!(labels.contains(&want), "{tag}: {want} in {labels:?}");
        assert!(labels.contains(&"Size W \u{d7} H \u{d7} D (mm)"), "{tag}: {labels:?}");
        assert!(!labels.contains(&"Current drawn (A)"), "{tag}: {labels:?}");
        h.key_press(eframe::egui::Key::Escape);
        h.run_steps(2);
    }
}

/// The Symbol card is about what is selected: a power supply is named and has no contact table; a coil has both.
#[test]
fn the_symbol_card_names_a_power_supply_and_offers_it_no_contact_table() {
    let (_tmp, mut h, _) = demo("dev33");
    near_the_supply(&mut h);
    h.run_steps(3);
    let p = on_symbol(&mut h, "-G01");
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
    // -F11 has a trip class and no part, so it is on no BOM row.
    assert!(!in_use.contains(&"trip_class"), "{in_use:?}");
}

/// The Device card keeps its fields still: the checks about the selection are the Checks card's, never above
/// the fields. The first field, Tag, is at the same height for a device with no checks (-G01, its current and its loads' typed, and no field required) and one with checks (a
/// coil placed with no wires, -K09, whose open connection points are its symbol's).
#[test]
fn the_device_panel_keeps_its_fields_in_place_whatever_its_checks() {
    let (_tmp, mut h, _) = demo("m3");
    crate::pages::project_panel::ok(&mut h, r#"place {"symbol":"coil","at":[150,120],"tag":"K09"}"#);
    // A required field left blank is a check on the device.
    crate::pages::project_panel::ok(&mut h, "requirenofields");
    for tag in ["K01", "H01", "H02", "B01", "G01"] {
        crate::wires::volt_drop::draws(&mut h, tag, Some("0.1"));
    }
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [100, 100], "p2": [300, 200]})).unwrap();
    h.run_steps(3);
    let tag_top = |h: &mut H, p: egui::Pos2| {
        click(h, p);
        h.run_steps(4);
        h.get_by_id("ecad.props.device.tag").rect().top()
    };
    let g01 = on_symbol(&mut h, "-G01");
    let without = tag_top(&mut h, g01);
    let lists = |h: &H| [h.query_by_id("ecad.inspector.checks.device").is_some(), h.query_by_id("ecad.inspector.checks.symbol").is_some()];
    assert_eq!(lists(&h), [false, false], "no checks on -G01");
    let k09 = screen(&h, 150.0, 120.0);
    let with = tag_top(&mut h, k09);
    assert_eq!(without, with, "the field does not move with the checks");
    assert!(h.query_by_id("ecad.inspector.checks.symbol").is_some(), "-K09's symbol checks, in the Checks card");
}

/// A connector's pins in Properties: what each carries is typed beside its name, the hover over the pin says it, and Save as type
/// keeps the connector as a type.
#[test]
fn a_connectors_pin_descriptions_are_typed_and_hovered_and_it_is_saved_as_a_type() {
    let (_tmp, mut h, _) = demo("pins");
    h.state_mut().hover.delay = 0.0;
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [60, 30], "p2": [160, 100]})).unwrap();
    h.run_steps(3);
    let made =
        h.state_mut().cad.run("connector", json!({"halves": "socket", "family": "m12_a", "pins": 4, "layout": "row", "at": [100, 60]})).unwrap();
    h.run_steps(3);
    let device = ecad_model::DeviceId::parse(made["device"].as_str().unwrap()).unwrap();
    let d = doc(&mut h);
    let page = d.page_order()[0];
    let reps: Vec<_> = d.representations_of(ecad_model::Subject::Device(device)).map(|(id, _)| id).collect();
    h.set_size(egui::vec2(1920.0, 1400.0));
    h.state_mut().goto_symbols(&reps[..1]).unwrap();
    h.state_mut().open_inspector();
    h.run_steps(5);
    crate::inspector::tabs::only(&mut h, ecad_app::shell::cards::Card::Device);
    let row = "ecad.props.connector.pin.4.description";
    if h.query_by_id(row).is_none() {
        let notes = ecad_app::inspector::section_name("notes");
        h.get_by_id(&notes).scroll_to_me();
        h.run_steps(5);
        h.get_by_id(&notes).click();
        h.run_steps(5);
    }
    h.get_by_id(row).scroll_to_me();
    h.run_steps(5);
    h.get_by_id(row).focus();
    h.run_steps(1);
    h.get_by_id(row).type_text("Level signal");
    h.run_steps(1);
    h.key_press(egui::Key::Tab);
    h.run_steps(4);
    let said = |d: &ecad_model::Document| ecad_electrical::connectors::connector_of(d, device).unwrap().pin_description("4").map(str::to_string);
    assert_eq!(said(&doc(&mut h)).as_deref(), Some("Level signal"));
    assert_eq!(h.get_by_id(row).accesskit_node().value().unwrap_or_default(), "Level signal", "the row shows it");

    // Its hover, at the pin itself.
    let at = |h: &H, pin: &str| {
        let of = ecad_model::connectivity::derive::connection_point_positions(&d, page);
        let (_, _, p) = of
            .into_iter()
            .find(|(t, ..)| {
                let point = &d.connection_points()[t];
                point.device() == Some(device) && point.label.as_deref() == Some(pin)
            })
            .unwrap();
        screen(h, p.x, p.y)
    };
    for (pin, line) in [("4", Some("Description: Level signal")), ("1", None)] {
        let p = at(&h, pin);
        h.event(Event::PointerMoved(p));
        h.run_steps(4);
        let lines: Vec<String> = h.state().hover_lines().into_iter().flatten().map(|l| l.text.clone()).collect();
        assert!(lines.first().is_some_and(|l| l.starts_with("Connection point")), "{pin}: {lines:?}");
        assert_eq!(lines.iter().find(|l| l.starts_with("Description")).map(String::as_str), line, "{pin}: {lines:?}");
    }

    h.get_by_id("ecad.props.connector.save_as_type").scroll_to_me();
    h.run_steps(5);
    h.get_by_id("ecad.props.connector.save_as_type").click();
    h.run_steps(3);
    h.get_by_id("ecad.props.connector.type_name").type_text("Level sensor");
    h.run_steps(3);
    h.get_by_id("ecad.props.connector.save_type").click();
    h.run_steps(4);
    let d = doc(&mut h);
    let saved = ecad_electrical::connectors::saved::list(&d);
    assert_eq!(saved.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(), ["Level sensor"]);
    let t = ecad_electrical::connectors::saved::get(&d, &saved[0].0).unwrap();
    assert_eq!((t.pins().len(), t.connector.pin_description("4")), (4, Some("Level signal")));
}
