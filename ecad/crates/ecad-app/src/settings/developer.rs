//! Settings ▸ Developer: the developer switch, which shows CADCraft's own interface inside the
//! main view (`--cad-ui`, `ui.cadchrome`).

use ecad_text_macros::tr;
use eframe::egui;

use crate::shell::DEVELOPER_SWITCH;
use crate::shell::app::App;

/// Draw the section.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    let mut on = t.shell.state.cad_chrome;
    ui.checkbox(&mut on, crate::text::label(DEVELOPER_SWITCH)).on_hover_text(tr!("settings.developer.cadcraft_s_menus_toolbar_tool_sets"));
    if on != t.shell.state.cad_chrome {
        t.set_cad_chrome(on);
    }
    ecad_widgets::prim::read_value(ui, tr!("settings.developer.the_ecad_command_field_the_debugger"));
}
