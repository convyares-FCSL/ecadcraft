//! The agent access controls the Agent panel and Settings ▸ Agent share, and the top-bar
//! icon's status mark.
//!
//! # Semantics
//! - [`switch`]: **Agent access**, on or off in one click. Off runs `agentaccess {"mode":"off"}`;
//!   on runs it with what an agent may do ([`crate::agent::Agent::last_on`], Read only unless the
//!   person chose otherwise).
//! - [`port_field`]: the port, applied on Enter or focus loss. A new port is saved and used at the
//!   next start while the listener runs on another; under `--control` it is saved for the next
//!   start without `--control`.
//! - [`mode_cards`]: **Read only** and **Change the drawing** as choice cards (a radio group named
//!   [`AGENT_MODE`]). With access on, choosing one runs `agentaccess {"mode": …}`; with access off it
//!   sets what the switch turns on.
//! - Every control works in every state: off, available, connected, waiting, and under
//!   `--control`, where a change holds for this run and the mode is not written.
//! - [`paint_mark`]: the icon's status mark; it pulses while the agent is changing the project,
//!   unless the system asks for reduced motion ([`App::agent_mark_phase`]). Off strikes the whole
//!   icon through ([`off_strike`]) instead of a small slash, so off reads without its grey.
//!
//! Excluded: the panel's sections ([`crate::agent::panel`]) and the page's own groups
//! ([`crate::settings::agent`]).

use eframe::egui;

use ecad_engine::agent::access::Mode;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, ChoiceCard, Tone};

use crate::agent::AgentView;
use crate::agent::status::{self, AgentState};
use crate::shell::app::App;

/// The live region's stable id (its author id).
pub const LIVE: &str = "agent.live";
/// The switch's visible words and accessible name.
pub const AGENT_SWITCH: &str = "Agent access";
/// The cards' group: its heading, and the radio group's accessible name.
pub const AGENT_MODE: &str = "What an agent may do";
/// The port field's label and accessible name.
pub const AGENT_PORT: &str = "Port";
/// The cards' stable ids (author ids), by mode ([`CARD_MODES`]).
pub const MODE_CARDS: [&str; 2] = ["agent.access.mode.read", "agent.access.mode.write"];
/// The modes the cards choose, in order.
pub const CARD_MODES: [Mode; 2] = [Mode::Read, Mode::Write];
/// The port field's tooltip and warning.
pub const AGENT_PORT_RANGE: &str = "1024–65535";
/// Said when the port changes while the listener runs on another.
pub(crate) const AGENT_RESTART: &str = "The new port is used the next time ECAD starts.";
/// Said under `--control`: what a change does.
pub const AGENT_THIS_RUN: &str = "Set by --control: changes hold for this run.";
/// Visible labels (and accessible names) of the session's buttons.
pub const TAKE_BACK: &str = ecad_engine::agent::control::TAKE_BACK;
pub const GO_ON: &str = "Let it go on";
/// The Agent panel's Stop (it disconnects the agent; its hover says so).
pub const STOP: &str = "Stop";
pub const DISCONNECT: &str = "Disconnect";
pub const OPEN_PANEL: &str = "Open the Agent panel";
pub const SETTINGS: &str = "Agent access settings";
/// The port entry's width: five digits and its frame.
const PORT_WIDTH: f32 = 72.0;

/// The cards' titles and lines, in the order of [`CARD_MODES`].
const CARD_WORDS: [(&str, &str); 2] = [
    ("Read only", "An agent may read this project and its pages. It cannot change anything."),
    ("Change the drawing", "An agent may also change the project. Every change is yours to undo."),
];

/// The words of the Writes fact: `Change the drawing`, `Read only`, or why writes are off.
pub(crate) fn writes_words(t: &App, v: &AgentView) -> String {
    match &v.writes_off {
        Some(why) => why.lines().next().unwrap_or(why).to_string(),
        None => crate::text::label(t.agent.pref.mode.label()).to_string(),
    }
}

/// The Undo session button for `v`: its label and why it is disabled, if it is.
pub(crate) fn undo_button(t: &App, v: &AgentView) -> (String, Option<&'static str>) {
    let why = if v.steps == 0 {
        Some(crate::text::label(status::NOTHING_TO_UNDO))
    } else if t.cad.session.running.is_some() {
        Some(crate::text::label(status::FINISH_FIRST))
    } else {
        None
    };
    (status::undo_text(v.steps), why)
}

/// The stroke striking the icon through when access is off: corner to corner across `icon`,
/// lower left to upper right; `None` in every other state.
pub fn off_strike(icon: egui::Rect, state: &AgentState) -> Option<[egui::Pos2; 2]> {
    (*state == AgentState::Off).then(|| [icon.left_bottom(), icon.right_top()])
}

/// Paint the icon's status mark at its lower right, at the pulse `phase`; off strikes the icon
/// through instead, over a ground-coloured halo so it reads over the icon's strokes.
pub(crate) fn paint_mark(ui: &egui::Ui, icon: egui::Rect, state: &AgentState, phase: f32) {
    if let Some(line) = off_strike(icon, state) {
        let w = ecad_widgets::tokens::line::ICON_STROKE_PX;
        ui.painter().line_segment(line, egui::Stroke::new(w + 2.0, ecad_widgets::color(ecad_widgets::SHELL.panel)));
        ui.painter().line_segment(line, egui::Stroke::new(w, ecad_widgets::color(state.color())));
        return;
    }
    let d = ecad_widgets::tokens::size::STATUS_MARK;
    let c = egui::pos2(icon.right() - d / 2.0, icon.bottom() - d / 2.0);
    // A ground behind the mark so it reads over the icon's strokes.
    ui.painter().circle_filled(c, d / 2.0 + 1.5, ecad_widgets::color(ecad_widgets::SHELL.panel));
    prim::mark::paint_pulsing(ui.painter(), c, d, state.mark(), state.color(), phase);
}

/// The Agent access switch, with its words after it.
pub(crate) fn switch(t: &mut App, ui: &mut egui::Ui) {
    let mut on = t.agent.on();
    ecad_widgets::control::switch_row(ui, &mut on, crate::text::label(AGENT_SWITCH), true);
    if on != t.agent.on() {
        t.agent_switch(on);
    }
}

/// The port field, as a property row, with its warning and notes under it.
pub(crate) fn port_field(t: &mut App, ui: &mut egui::Ui) {
    let port = prim::property_row(ui, crate::text::label(AGENT_PORT), |ui| {
        TextEntry::new(&mut t.agent.port_text, crate::text::label(AGENT_PORT)).number("").width(PORT_WIDTH).char_limit(5).show(ui)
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
        prim::note(ui, crate::text::label(AGENT_RESTART), Tone::Neutral);
    }
    if t.agent.this_run {
        prim::note(ui, crate::text::label(AGENT_THIS_RUN), Tone::Neutral);
    }
}

/// The two mode cards under their caption; `stacked` keeps them one above the other at any width.
pub(crate) fn mode_cards(t: &mut App, ui: &mut egui::Ui, stacked: bool) {
    let words: Vec<(&str, &str)> = CARD_WORDS.iter().map(|(a, b)| (crate::text::label(a), crate::text::label(b))).collect();
    let cards: Vec<ChoiceCard<'_>> = words.iter().zip(MODE_CARDS).map(|((title, line), name)| ChoiceCard { title, line, name }).collect();
    let shown = if t.agent.on() { t.agent.pref.mode } else { t.agent.last_on };
    let chosen = CARD_MODES.iter().position(|m| *m == shown).unwrap_or(0);
    let picked = ui.scope(|ui| {
        let r = if stacked { prim::choice_cards_stacked(ui, chosen, &cards, None) } else { prim::choice_cards(ui, chosen, &cards, None) };
        // The group's own name, so the radio group is found as one.
        let g = ui.interact(ui.min_rect(), ui.scope_id().with("agent.access.mode"), egui::Sense::hover());
        g.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, crate::text::label(AGENT_MODE)));
        r
    });
    if let Some(mode) = picked.inner.and_then(|i| CARD_MODES.get(i).copied()) {
        t.agent_choose(mode);
    }
}

impl App {
    /// The phase of the agent's status mark this frame: it pulses while the agent is changing the
    /// project and the system shows animations, else stands still ([`prim::mark::STEADY`]).
    /// `None` when it stands still.
    pub fn agent_mark_pulse(&self, time: f64) -> Option<f32> {
        (matches!(self.agent.state(), AgentState::Changing { .. }) && self.cad.shows_animations()).then(|| prim::mark::pulse(time))
    }

    /// [`App::agent_mark_pulse`] for this frame, asking for the next frame while it pulses.
    pub(crate) fn agent_mark_phase(&self, ctx: &egui::Context) -> f32 {
        match self.agent_mark_pulse(ctx.input(|i| i.time)) {
            Some(p) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
                p
            }
            None => prim::mark::STEADY,
        }
    }

    /// The switch: off, or on with what an agent may do.
    pub fn agent_switch(&mut self, on: bool) {
        let mode = if on { self.agent.last_on } else { Mode::Off };
        self.agent_run_access(mode);
    }

    /// A mode card: with access on, the mode now; with access off, what the switch turns on.
    pub fn agent_choose(&mut self, mode: Mode) {
        if self.agent.on() {
            self.agent_run_access(mode);
        } else if mode != Mode::Off {
            self.agent.last_on = mode;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Off strikes the whole icon through, corner to corner; no other state does.
    #[test]
    fn off_strikes_the_icon_through_and_nothing_else_does() {
        let icon = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(16.0, 16.0));
        let [a, b] = off_strike(icon, &AgentState::Off).unwrap_or_default();
        assert_eq!((a, b), (icon.left_bottom(), icon.right_top()));
        assert!(a.distance(b) >= icon.width(), "it crosses the icon, not a corner of it");
        let agent = || "claude-code".to_string();
        for state in [
            AgentState::Available,
            AgentState::Connected { agent: agent(), reading_only: false },
            AgentState::Changing { agent: agent() },
            AgentState::TakenBack { agent: agent() },
            AgentState::Stopped { port: 47823 },
        ] {
            assert_eq!(off_strike(icon, &state), None, "{state:?}");
        }
    }
}
