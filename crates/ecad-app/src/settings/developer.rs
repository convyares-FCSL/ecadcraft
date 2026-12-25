//! Settings ▸ Developer: where the developer's tools are.

use ecad_text_macros::tr;
use eframe::egui;

/// Draw the section.
pub(crate) fn show(ui: &mut egui::Ui) {
    ecad_widgets::prim::read_value(ui, tr!("settings.developer.the_ecad_command_field_the_debugger"));
}
