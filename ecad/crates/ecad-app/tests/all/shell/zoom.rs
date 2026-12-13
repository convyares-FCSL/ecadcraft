//! The bottom bar's zoom on the demo project: − and + step through the zoom steps (75 % among them) from wherever
//! the zoom is, and the % is typed over to go to any zoom.

use crate::canvas::mouse::harness_with;
use ecad_app::shell::status_bar::{ZOOM_STEPS, zoom_step};
use eframe::egui::{self, Key};
use egui_kittest::kittest::Queryable;

#[test]
fn the_steps_hold_75_and_go_from_any_zoom_to_the_next() {
    assert!(ZOOM_STEPS.contains(&75.0));
    assert_eq!(zoom_step(72.0, true), 75.0);
    assert_eq!(zoom_step(75.0, true), 100.0);
    assert_eq!(zoom_step(82.0, false), 75.0);
    assert_eq!(zoom_step(75.2, false), 67.0);
    assert_eq!(zoom_step(1600.0, true), 1600.0);
}

fn zoom(h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>) -> f64 {
    h.state().zoom_percent().expect("the page is drawn")
}

#[test]
fn plus_goes_to_the_next_step_and_a_typed_zoom_is_taken() {
    let dir = std::env::temp_dir().join(format!("ecad-zoom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().zoom_to(72.0);
    h.run_steps(3);
    assert!((zoom(&h) - 72.0).abs() < 0.5, "{}", zoom(&h));
    h.get_by_label("Zoom in").click();
    h.run_steps(3);
    assert!((zoom(&h) - 75.0).abs() < 0.5, "+ from 72 % goes to 75 %: {}", zoom(&h));
    h.get_by_label("Zoom out").click();
    h.run_steps(3);
    assert!((zoom(&h) - 67.0).abs() < 0.5, "− from 75 % goes to 67 %: {}", zoom(&h));
    // Typed: a click opens the box, the number is replaced, Enter zooms.
    h.get_by_label_contains("Zoom: ").click();
    h.run_steps(2);
    h.event(egui::Event::Text("140".into()));
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!((zoom(&h) - 140.0).abs() < 0.5, "typed 140: {}", zoom(&h));
    let _ = std::fs::remove_dir_all(&dir);
}
