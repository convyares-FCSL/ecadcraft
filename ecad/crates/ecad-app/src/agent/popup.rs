//! The top-bar agent icon and its popup.
//!
//! # Semantics
//! - The icon is a menu button: its accessible name is the state's words
//!   ([`crate::agent::AgentState::words`]), its colour and status mark the state's; it is
//!   `expanded` while the popup is open. Click, Enter or Space opens the popup; it never opens
//!   another panel.
//! - The popup ([`ecad_widgets::popover::Popover`], 280 px, non-modal) holds the state with its
//!   mark, the facts (agent, port, writes), the buttons while an agent is connected (Pause writes or
//!   Resume, Undo session, Disconnect, each running `agentsession`), and the links to the Agent panel
//!   (`ui.agentpanel on`) and to Settings ▸ Agent access. Off shows only the settings link, worded
//!   to turn access on; Stopped shows the reason.
//! - While the Agent panel is closed, the icon carries the agent's live region, so its
//!   announcements are heard without opening the panel.
//!
//! Excluded: the panel itself ([`crate::agent::panel`]).

use cadcraft_ui_egui::i18n;
use eframe::egui;

use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::{space, ui_type};

use crate::agent::status::{self, AgentState};
use crate::agent::{AgentView, SessionDo};
use crate::shell::app::App;

/// The popup's id in egui's memory.
pub const POPUP: &str = "agent.popup";
/// The live region's own label.
pub const LIVE: &str = "agent.live";
/// Visible labels (and accessible names) of the popup's controls.
pub const PAUSE: &str = "Pause writes";
pub const RESUME: &str = "Resume";
pub const DISCONNECT: &str = "Disconnect";
pub const OPEN_PANEL: &str = "Open the Agent panel";
pub const SETTINGS: &str = "Agent access settings";
pub const TURN_ON: &str = "Turn on in Agent access settings";

/// The popup's id.
pub fn id() -> egui::Id {
    egui::Id::unique(POPUP)
}

/// What a control of the popup asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Session(SessionDo),
    Panel,
    Settings,
}

/// The words of the Writes fact: `Read and change`, `Read only`, or why writes are off.
pub(crate) fn writes_words(t: &App, v: &AgentView) -> String {
    match &v.writes_off {
        Some(why) => why.lines().next().unwrap_or(why).to_string(),
        None => i18n::t(t.agent.pref.mode.label()).to_string(),
    }
}

/// The port the window listens on, or will.
pub(crate) fn port_words(t: &App, state: &AgentState) -> String {
    match state {
        AgentState::Off => i18n::t("not listening").to_string(),
        _ => format!("127.0.0.1:{}", t.agent.listen_port().unwrap_or(t.agent.pref.port)),
    }
}

/// The Undo session button for `v`: its label and why it is disabled, if it is.
pub(crate) fn undo_button(t: &App, v: &AgentView) -> (String, Option<&'static str>) {
    let why = if v.steps == 0 {
        Some(i18n::t(status::NOTHING_TO_UNDO))
    } else if t.cad.session.running.is_some() {
        Some(i18n::t(status::FINISH_FIRST))
    } else {
        None
    };
    (status::undo_text(v.steps), why)
}

/// Paint the icon's status mark at its lower right.
pub(crate) fn paint_mark(ui: &egui::Ui, icon: egui::Rect, state: &AgentState) {
    let d = ecad_widgets::tokens::size::STATUS_MARK;
    let c = egui::pos2(icon.right() - d / 2.0, icon.bottom() - d / 2.0);
    // A ground behind the mark so it reads over the icon's strokes.
    ui.painter().circle_filled(c, d / 2.0 + 1.5, ecad_widgets::color(ecad_widgets::SHELL.panel));
    prim::mark::paint(ui.painter(), c, d, state.mark(), state.color());
}

/// Draw the popup under `icon` while it is open, and run what its controls ask for.
pub(crate) fn show(t: &mut App, ctx: &egui::Context, icon: &egui::Response) {
    let state = t.agent.state();
    let view = t.agent.view.clone().filter(AgentView::live);
    let facts = (port_words(t, &state), view.as_ref().map(|v| writes_words(t, v)), view.as_ref().map(|v| undo_button(t, v)));
    let paused = t.agent.paused;
    let mut act = None;
    ecad_widgets::popover::Popover::new(id(), icon).width(280.0).show(ctx, |ui, focus| {
        ui.spacing_mut().item_spacing.y = space::S;
        ui.horizontal(|ui| {
            // The heading says the state; the mark is named by its shape only.
            prim::mark(ui, state.mark(), state.color(), i18n::t(state.mark().name()));
            let h = ui.label(egui::RichText::new(state.words()).font(ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS)));
            h.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, state.words()));
        });
        if let AgentState::Stopped { .. } = state {
            prim::note(ui, &state.words(), Tone::Error);
        }
        if let Some(v) = &view {
            prim::property_row(ui, i18n::t("Agent"), |ui| {
                ui.horizontal(|ui| {
                    prim::pill(ui, &v.agent, Tone::Agent);
                    prim::read_value(ui, &i18n::format("connected since {t}", &[("t", status::clock_short(v.since_ms))]));
                });
            });
        }
        prim::property_row(ui, i18n::t("Port"), |ui| prim::read_value(ui, &facts.0));
        if let Some(w) = &facts.1 {
            prim::property_row(ui, i18n::t("Writes"), |ui| prim::read_value(ui, w));
        }
        if view.is_some() {
            ui.horizontal_wrapped(|ui| {
                let (label, what) = if paused { (i18n::t(RESUME), SessionDo::Resume) } else { (i18n::t(PAUSE), SessionDo::Pause) };
                let b = ui.add(prim::Button::new(label).small());
                focus.add(&b);
                if b.clicked() {
                    act = Some(Act::Session(what));
                }
                if let Some((label, why)) = &facts.2 {
                    let mut button = prim::Button::new(label).kind(Kind::Danger).small();
                    if let Some(why) = why {
                        button = button.disabled(why);
                    }
                    let b = ui.add(button);
                    focus.add(&b);
                    if b.clicked() && why.is_none() {
                        act = Some(Act::Session(SessionDo::Undo));
                    }
                }
                let b = ui.add(prim::Button::new(i18n::t(DISCONNECT)).kind(Kind::Quiet).small());
                focus.add(&b);
                if b.clicked() {
                    act = Some(Act::Session(SessionDo::Disconnect));
                }
            });
        }
        ecad_widgets::panel::hairline(ui, ui.max_rect().x_range());
        if !matches!(state, AgentState::Off | AgentState::Stopped { .. }) {
            let l = ecad_widgets::control::link(ui, i18n::t(OPEN_PANEL));
            focus.add(&l);
            if l.clicked() {
                act = Some(Act::Panel);
            }
        }
        let words = if state == AgentState::Off { i18n::t(TURN_ON) } else { i18n::t(SETTINGS) };
        let l = ecad_widgets::control::link(ui, words);
        focus.add(&l);
        if l.clicked() {
            act = Some(Act::Settings);
        }
    });
    match act {
        None => {}
        Some(Act::Session(what)) => t.agent_run_session(what, None),
        Some(Act::Panel) => {
            ecad_widgets::popover::close(ctx, id());
            t.set_agent_panel(true);
        }
        Some(Act::Settings) => {
            ecad_widgets::popover::close(ctx, id());
            t.open_settings(crate::settings::Section::AgentAccess);
        }
    }
}
