//! Terminals' right panel edits the strip it names, whatever was picked in another workspace before.

use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::common::ById as _;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::demo;

/// A device picked in Devices, then Terminals opened with nothing picked there: the panel names the first strip, so
/// its fields are that strip's, and what is typed changes the strip and not the device picked before.
#[test]
fn the_strip_named_is_the_one_edited() {
    let (_tmp, mut h, _) = demo("strip-edited");
    let k01 = doc(&mut h).components_tagged("-K01")[0];
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(4);
    h.state_mut().show_device_row(k01);
    h.run_steps(6);
    let field = "Description field";
    let own = "ecad.props.device.description";
    let before = doc(&mut h).devices()[&k01].description.as_ref().map(ToString::to_string);
    assert_eq!(h.get_by_id(own).accesskit_node().value(), before, "Devices edits the device picked there");

    h.state_mut().show_project_tab(ecad_app::shell::ListsView::TerminalBlocks);
    h.run_steps(8);
    let strip = h.state().dialogs.reports.as_ref().unwrap().strip_list.selected().expect("the demo has a strip");
    let strips = doc(&mut h).devices()[&strip].description.as_ref().map(ToString::to_string);
    assert_ne!(strips, before, "two descriptions to tell apart");
    assert_eq!(h.get_by_label(field).accesskit_node().value(), strips, "the fields are the strip's");

    h.get_by_label(field).focus();
    h.run_steps(1);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
    h.get_by_label(field).type_text("Incoming terminals");
    h.run_steps(1);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    let d = doc(&mut h);
    assert_eq!(d.devices()[&strip].description.as_deref(), Some("Incoming terminals"));
    assert_eq!(d.devices()[&k01].description.as_ref().map(ToString::to_string), before, "the device picked before is untouched");
}
