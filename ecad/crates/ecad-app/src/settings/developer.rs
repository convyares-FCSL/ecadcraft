//! Settings ▸ Developer: the developer switch, which shows CADCraft's own interface inside the
//! main view (`--cad-ui`, `ui.cadchrome`).

use cadcraft_ui_egui::i18n;
use eframe::egui;

use crate::shell::DEVELOPER_SWITCH;
use crate::shell::app::App;

/// Draw the section.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    let mut on = t.shell.state.cad_chrome;
    ui.checkbox(&mut on, i18n::t(DEVELOPER_SWITCH)).on_hover_text(i18n::t(
        "CADCraft's menus, toolbar, Tool Sets, layers, layouts and command line, inside the main view. Also --cad-ui or ui.cadchrome.",
    ));
    if on != t.shell.state.cad_chrome {
        t.set_cad_chrome(on);
    }
    ecad_widgets::prim::read_value(ui, i18n::t("The ECAD command field, the debugger and Inspect Project are in the Commands panel (Ctrl+/)."));
}
