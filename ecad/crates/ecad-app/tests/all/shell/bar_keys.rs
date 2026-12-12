//! The bottom bar moves from the keyboard on the demo project: with its grip focused, Up docks it under the ribbon
//! and Down at the bottom, as dragging the grip does.

use crate::canvas::mouse::harness_with;
use crate::common::ById;
use ecad_app::shell::cards::BarPlace;
use eframe::egui::Key;
use egui_kittest::kittest::NodeT;

#[test]
fn the_bottom_bar_moves_from_the_keyboard() {
    let dir = std::env::temp_dir().join(format!("ecad-bar-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().shell.state.bar_place, BarPlace::Bottom);
    let grip = h.get_by_id(ecad_app::shell::status_bar::GRIP);
    assert_eq!(grip.accesskit_node().label().as_deref(), Some("Move the bottom bar"), "named in words");
    grip.focus();
    h.run_steps(2);
    h.key_press(Key::ArrowUp);
    h.run_steps(3);
    assert_eq!(h.state().shell.state.bar_place, BarPlace::Top, "Up docks it under the ribbon");
    h.get_by_id(ecad_app::shell::status_bar::GRIP).focus();
    h.run_steps(2);
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    assert_eq!(h.state().shell.state.bar_place, BarPlace::Bottom, "Down docks it at the bottom");
    let _ = std::fs::remove_dir_all(&dir);
}
