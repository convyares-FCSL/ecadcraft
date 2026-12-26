//! Flip: on the wheel of any symbol of a PLC slot and in the search, and only there. With `ECAD_TESTER_SHOTS` set, it
//! writes a picture of the wheel.

use std::path::PathBuf;

use eframe::egui::{Event, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, doc, harness_with, shot};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

/// Right-click on the page at `x`, `y`.
fn wheel_at(h: &mut H, x: f64, y: f64) {
    let at = h.state().cad.canvas.xf.expect("the page is drawn").to_screen(ecad_canvas::geom::Vec2::new(x, y));
    for pressed in [true, false] {
        h.event(Event::PointerMoved(at));
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(8);
}

#[test]
fn flip_turns_a_slot_over_from_the_wheel_of_any_of_its_cells() {
    let deltas = Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    let slot = run(&mut h, "plcadd", json!({"symbol": "plcdi", "channels": "16"}))["device"].as_str().unwrap().to_string();
    let page = run(&mut h, "plcpage", json!({"slot": slot}))["page"].as_str().unwrap().to_string();
    let page = ecad_model::PageId(u128::from_str_radix(&page, 16).unwrap());
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let slot = ecad_model::DeviceId(u128::from_str_radix(&slot, 16).unwrap());
    let frame = |h: &mut H| ecad_electrical::plc::draw::runs_on_page(&doc(h), page).remove(0);
    let before = frame(&mut h);
    // On the edge of its sixth cell, beside the terminal.
    wheel_at(&mut h, before.left + 105.0, before.top);
    let target = h.state().wheel_target().cloned().expect("the wheel is open");
    assert_eq!(target.component, Some(slot), "{target:?}");
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from)
        && std::fs::create_dir_all(&dir).is_ok()
        && shot(&h, &deltas, &dir.join("wheel-flip.png")).is_none()
    {
        eprintln!("no wgpu adapter: the picture is skipped");
    }
    let c = h.state().shell.tools.wheel.as_ref().map(|w| w.widget.center).unwrap();
    let at = h
        .get_all_by_label("Flip")
        .map(|n| n.rect().center())
        .find(|p| (*p - c).length() <= ecad_widgets::tokens::wheel::OUTER_RADIUS)
        .expect("Flip is on the wheel");
    for pressed in [true, false] {
        h.event(Event::PointerMoved(at));
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    let after = frame(&mut h);
    assert!(before.dir < 0.0 && after.dir > 0.0, "turned over");
    assert_eq!((before.left, before.right), (after.left, after.right));
}

#[test]
fn flip_is_greyed_for_what_is_no_slot_and_found_by_the_search() {
    use ecad_app::commands::actions;
    use ecad_electrical::devices::kinds::ObjectKind;
    assert!(actions::search("flip", 20).iter().any(|a| a.id == "plc.flip"));
    let mut h = harness_with(None);
    run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    h.run_steps(3);
    wheel_at(&mut h, 100.0, 100.0);
    let target = h.state().wheel_target().cloned().expect("the wheel is open");
    assert_eq!(target.kind, ObjectKind::Device);
    let action = actions::find("plc.flip").unwrap();
    let cx = actions::Context { target: Some(&target), writable: true };
    assert!(matches!((action.enabled)(&cx), actions::Enabled::Greyed { .. }), "a coil is no slot");
    assert!(actions::wheel_for(&target).iter().flatten().all(|a| a.id != "plc.flip"));
}
