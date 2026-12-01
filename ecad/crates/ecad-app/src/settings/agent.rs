//! Settings ▸ Agent access: Off, Read only or Read and change, the port, and what listens. Its element
//! names are kept (`agent.access.mode`, `agent.access.port`, `agent.access.status`).

use cadcraft_ui_egui::i18n;
use eframe::egui;

use crate::developer;
use crate::shell::app::App;

/// Draw the section.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    ecad_widgets::prim::read_value(ui, i18n::t("Whether an agent (through ECAD's MCP bridge) may read this project, or read and change it."));
    ui.add_space(ecad_widgets::tokens::space::S);
    let busy = t.cad.session.running.is_some();
    let mut out = Vec::new();
    developer::agent_row(
        ui,
        developer::AgentRow {
            mode: t.agent.pref.mode,
            status: t.agent.status_text(),
            warning: t.agent.author_pending || matches!(t.agent.listen(), crate::agent::Listen::InUse(_)),
            locked: t.agent.this_run,
            port_warning: t.agent.port_warning,
            restart_note: t.agent.restart_note,
            // The banner has its own slot under the top bar.
            banner: None,
            busy,
            port: &mut t.agent.port_text,
        },
        &mut out,
    );
    for a in out {
        t.developer_action(a);
    }
}
