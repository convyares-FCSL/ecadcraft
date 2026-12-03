//! Settings ▸ Agent access: three groups.
//!
//! - **Listening**: the status with its mark, the port (applied on Enter or focus loss; a new port
//!   is used at the next start while the listener runs), and **Remember this choice** (on: the mode
//!   is saved for the next start; off: it holds for this run, and ECAD starts with Off next time,
//!   which is written to the same `agent-access.json` as `mode: off`).
//! - **What an agent may do**: Off, Read only, Read and change as choice cards (a radio group);
//!   choosing runs `agentaccess {"mode": …}`. Under `--control` the cards are disabled with the
//!   reason.
//! - **Connected now**: the agent connected, if any, and a link to the Agent panel.

use cadcraft_ui_egui::i18n;
use eframe::egui;

use ecad_engine::agent::access::Mode;
use ecad_widgets::control::{TextEntry, Toggle};
use ecad_widgets::prim::{self, ChoiceCard, Tone};
use ecad_widgets::tokens::space;

use crate::shell::app::App;

/// Accessible names of the page's controls.
pub const AGENT_MODE: &str = "agent.access.mode";
pub const AGENT_PORT: &str = "agent.access.port";
pub const AGENT_STATUS: &str = "agent.access.status";
pub const AGENT_REMEMBER: &str = "agent.access.remember";
/// The Remember toggle's visible words.
const REMEMBER: &str = "Remember this choice";
/// The cards' names, by mode.
pub const MODE_CARDS: [&str; 3] = ["agent.access.mode.off", "agent.access.mode.read", "agent.access.mode.write"];
/// The port field's tooltip and warning.
pub const AGENT_PORT_RANGE: &str = "1024–65535";
/// Said when the port changes while the listener runs on another.
pub(crate) const AGENT_RESTART: &str = "The new port is used the next time ECAD starts.";
/// The cards' reason under `--control`.
pub const AGENT_THIS_RUN: &str = "Set by --control for this run";
/// The port entry's width: five digits and its frame.
const PORT_WIDTH: f32 = 72.0;

/// The cards' titles and lines, in the order of [`Mode::ALL`].
const CARD_WORDS: [(&str, &str); 3] = [
    ("Off", "Nothing listens; no agent can connect."),
    ("Read only", "An agent may read this project and its pages. It cannot change anything."),
    ("Read and change", "An agent may also change the project. Every change is yours to undo."),
];

/// Draw the page.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = space::S;
    // Listening.
    prim::caption(ui, i18n::t("Listening"));
    let mark_state = t.agent.state();
    prim::property_row(ui, i18n::t("Status"), |ui| {
        ui.horizontal(|ui| {
            prim::mark(ui, mark_state.mark(), mark_state.color(), &mark_state.words());
            let r = prim::read_value(ui, &t.agent.status_text());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, AGENT_STATUS));
            if t.agent.author_pending {
                prim::note(ui, i18n::t(crate::agent::RESETTING_LOG), Tone::Warning);
            }
        });
    });
    let locked = t.agent.this_run;
    let port = prim::property_row(ui, i18n::t("Port"), |ui| {
        ui.add_enabled_ui(!locked, |ui| TextEntry::new(&mut t.agent.port_text, AGENT_PORT).number("").width(PORT_WIDTH).char_limit(5).show(ui)).inner
    });
    if port.changed() {
        t.agent.port_text.retain(|c| c.is_ascii_digit());
    }
    if port.lost_focus() {
        t.agent_run_port();
    }
    if t.agent.port_warning {
        prim::note(ui, AGENT_PORT_RANGE, Tone::Warning);
    }
    if t.agent.restart_note {
        prim::note(ui, i18n::t(AGENT_RESTART), Tone::Neutral);
    }
    let mut remember = t.agent.remember;
    prim::property_row(ui, i18n::t(REMEMBER), |ui| ui.add_enabled_ui(!locked, |ui| Toggle::new(&mut remember, AGENT_REMEMBER).show(ui)));
    if remember != t.agent.remember {
        t.agent_set_remember(remember);
    }
    ui.add_space(space::M);
    // What an agent may do.
    prim::caption(ui, i18n::t("What an agent may do"));
    let words: Vec<(&str, &str)> = CARD_WORDS.iter().map(|(a, b)| (i18n::t(a), i18n::t(b))).collect();
    let cards: Vec<ChoiceCard<'_>> = words.iter().zip(MODE_CARDS).map(|((title, line), name)| ChoiceCard { title, line, name }).collect();
    let chosen = Mode::ALL.iter().position(|m| *m == t.agent.pref.mode).unwrap_or(0);
    let reason = locked.then(|| i18n::t(AGENT_THIS_RUN));
    let picked = ui.scope(|ui| {
        let r = prim::choice_cards(ui, chosen, &cards, reason);
        // The group's own name, so the radio group is found as one.
        let g = ui.interact(ui.min_rect(), egui::Id::unique(AGENT_MODE), egui::Sense::hover());
        g.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, AGENT_MODE));
        r
    });
    if let Some(mode) = picked.inner.and_then(|i| Mode::ALL.get(i).copied()) {
        t.agent_run_access(mode);
    }
    ui.add_space(space::M);
    // Connected now.
    prim::caption(ui, i18n::t("Connected now"));
    let now = match t.agent.view.as_ref().filter(|v| v.live()) {
        Some(v) => i18n::format("{agent}, since {t}", &[("agent", v.agent.clone()), ("t", crate::agent::status::clock_short(v.since_ms))]),
        None => i18n::t("No agent connected").to_string(),
    };
    prim::body(ui, &now, false);
    if t.agent.tab_shown() && ecad_widgets::control::link(ui, i18n::t(crate::agent::popup::OPEN_PANEL)).clicked() {
        t.shell.settings_open = false;
        t.set_agent_panel(true);
    }
}
