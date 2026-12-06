//! Settings ▸ Agent access: three groups.
//!
//! - **Listening**: the Agent access switch (off in one click; on with what an agent may do), the
//!   status with its mark, the port (applied on Enter or focus loss; a new port is used at the next
//!   start while the listener runs), and **Remember this choice** (off by default, and off again
//!   whenever the file holds Off: the mode holds for this run and ECAD starts with Off next time,
//!   which is written to the same `agent-access.json` as `mode: off`; on: the mode is saved for the
//!   next start). Both switches carry their words after them, wrapping, so no language cuts them.
//! - **What an agent may do**: Read only and Read and change as choice cards (a radio group). With
//!   access on, choosing runs `agentaccess {"mode": …}`; with access off it sets what the switch
//!   turns on.
//! - **Connected now**: the agent connected, if any, and a link to the Agent panel.
//!
//! The switch, the port and the cards are [`crate::agent::controls`]'s, the Agent panel's own, and
//! work in every state. Under `--control` a change holds for this run, and Remember this choice is
//! disabled with the reason.

use cadcraft_ui_egui::i18n;
use eframe::egui;

use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::space;

use crate::agent::controls;
use crate::shell::app::App;

/// The Remember toggle's visible words and accessible name.
pub const AGENT_REMEMBER: &str = "Remember this choice";
/// Remember's reason under `--control`.
pub const AGENT_REMEMBER_THIS_RUN: &str = "Set by --control for this run";

/// Draw the page.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = space::S;
    // Listening.
    prim::caption(ui, i18n::t("Listening"));
    controls::switch(t, ui);
    let mark_state = t.agent.state();
    prim::property_row(ui, i18n::t("Status"), |ui| {
        ui.horizontal(|ui| {
            prim::mark(ui, mark_state.mark(), mark_state.color(), i18n::t(mark_state.mark().name()));
            prim::read_value(ui, &t.agent.status_text());
            if t.agent.author_pending {
                prim::note(ui, i18n::t(crate::agent::RESETTING_LOG), Tone::Warning);
            }
        });
    });
    controls::port_field(t, ui);
    let locked = t.agent.this_run;
    let mut remember = t.agent.remember;
    let r = ecad_widgets::control::switch_row(ui, &mut remember, i18n::t(AGENT_REMEMBER), !locked);
    if locked {
        r.on_disabled_hover_text(i18n::t(AGENT_REMEMBER_THIS_RUN));
    }
    if remember != t.agent.remember {
        t.agent_set_remember(remember);
    }
    ui.add_space(space::M);
    // What an agent may do.
    prim::caption(ui, i18n::t(controls::AGENT_MODE));
    controls::mode_cards(t, ui, false);
    ui.add_space(space::M);
    // Connected now.
    prim::caption(ui, i18n::t("Connected now"));
    let now = match t.agent.view.as_ref().filter(|v| v.live()) {
        Some(v) => i18n::format("{agent}, since {t}", &[("agent", v.agent.clone()), ("t", crate::agent::status::clock_short(v.since_ms))]),
        None => i18n::t("No agent connected").to_string(),
    };
    prim::body(ui, &now, false);
    if ecad_widgets::control::link(ui, i18n::t(controls::OPEN_PANEL)).clicked() {
        t.shell.settings_open = false;
        t.set_agent_panel(true);
    }
}
