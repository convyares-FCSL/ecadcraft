//! Properties edits on the demo project (`ecad-demo` writes it), by the mouse and keys: a field's whole text
//! selected and typed over, then left by a click on another object, keeps the typed text on the first object.

use eframe::egui::{self, Event};
use egui_kittest::kittest::{NodeT, Queryable};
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

/// Draw, -Q01 selected by a click, a triple-click in Description, typed text, then a click on -G01 on the
/// canvas: -Q01's description is the typed text and -G01's is unchanged.
#[test]
#[ignore = "known fault: an edit is lost when another object is clicked"]
fn a_typed_over_field_is_kept_when_another_object_is_clicked() {
    let (mut h, dir, _) = demo("m4");
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [0, 60], "p2": [100, 170]})).unwrap();
    h.run_steps(3);
    let g01_before = description(&doc(&mut h), "-G01");
    let q01 = screen(&h, 35.0, 120.0);
    click(&mut h, q01);
    h.run_steps(3);
    let shown = h.state().props.lock().unwrap().view.sections.first().map(|s| s.title.clone()).unwrap_or_default();
    assert!(shown.ends_with("-Q01"), "the click selected -Q01: {shown}");
    let field = h.get_by_label("ecad.props.device.description").rect();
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
    let typed = h.get_by_label("ecad.props.device.description").accesskit_node().value().unwrap_or_default();
    assert_eq!(typed, "Isolator", "the typing replaced the whole text in the field");
    let g01 = screen(&h, 40.0, 85.0);
    click(&mut h, g01);
    h.run_steps(4);
    let d = doc(&mut h);
    assert_eq!(description(&d, "-Q01").as_deref(), Some("Isolator"), "-Q01 keeps the typed text");
    assert_eq!(description(&d, "-G01"), g01_before, "-G01 unchanged");
    let _ = std::fs::remove_dir_all(&dir);
}
