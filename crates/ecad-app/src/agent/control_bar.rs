//! Who has control of the project, in the title bar: said left of the agent icon, with the button that passes it on.
//!
//! # Semantics
//! - While an agent has control: who it is, its newest change and that change's page, and **Take back control**.
//! - An edit of the person's that was refused is said here for [`REFUSED_FOR`], beside the button that helps.
//! - After the person took it back: that they have it, and **Let it go on**. This stays, also when the agent has gone, until they
//!   press it or the last agent leaves.
//! - Else nothing. It takes no height, so the drawing never moves; the words are cut where the bar is narrow, the button never.
//!
//! Excluded: refusing the person's edits (the project does, [`ecad_engine::agent::control`]).

use std::time::Duration;

use ecad_text_macros::tr;
use ecad_widgets::prim::{Button, Kind};
use ecad_widgets::tokens::{line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::agent::{Agent, AgentView, controls};
use crate::shell::app::App;
use crate::shell::{bar, keymap};

/// The words' stable id (author id).
pub const WORDS: &str = "agent.control.words";

/// How long a refused edit is said in the bar.
const REFUSED_FOR: Duration = Duration::from_secs(5);

/// How much longer the bar says that the person's edit was refused.
fn refused(agent: &Agent) -> Option<Duration> {
    agent.control.refused_since().and_then(|t| REFUSED_FOR.checked_sub(t)).filter(|left| !left.is_zero())
}

/// Whether the bar shows: an agent has control, or the person took it back.
pub(crate) fn shown(agent: &Agent) -> bool {
    agent.control.taken_back() || agent.control.holder().is_some()
}

/// What the bar says; `None` when it does not show.
pub fn words(agent: &Agent) -> Option<String> {
    let live = agent.view.as_ref().filter(|v| v.live());
    if agent.control.taken_back() {
        return Some(match live {
            Some(v) => tr!("agent.control.you_have_control_agent_waits", agent = v.agent.clone()),
            None => tr!("agent.status.you_have_control").to_string(),
        });
    }
    let holder = agent.control.holder()?;
    if refused(agent).is_some() {
        return Some(tr!("agent.control.nothing_changed_agent_has_control", agent = holder.name));
    }
    let mut said = tr!("agent.control.agent_is_changing_this_project", agent = holder.name);
    if let Some(c) = live.filter(|v| v.session == holder.session).and_then(AgentView::newest) {
        said = match &c.page {
            Some(page) => tr!("agent.control.agent_is_changing_what_page", agent = holder.name, what = c.label.clone(), page = page.clone()),
            None => format!("{said} · {}", c.label),
        };
    }
    Some(said)
}

/// Draw it against `right`, no further left than `left`; its left edge (`right` when it does not show).
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, left: f32, right: f32, bar_rect: Rect) -> f32 {
    let Some(words) = words(&t.agent) else { return right };
    let s = ecad_widgets::SHELL;
    let taken = t.agent.control.taken_back();
    let (label, kind) =
        if taken { (crate::text::label(controls::GO_ON), Kind::Secondary) } else { (crate::text::label(controls::TAKE_BACK), Kind::Primary) };
    let button_w = bar::text_width(ui, label, ui_type::BODY_EMPHASIS) + 2.0 * space::L;
    let words_w = bar::text_width(ui, &words, ui_type::BODY).ceil();
    let room = (right - left - button_w - 3.0 * space::S).max(0.0);
    let words_w = words_w.min(room);
    let y = bar_rect.center().y;
    let h = size::CONTROL_SMALL;
    let whole = Rect::from_min_max(pos2(right - button_w - words_w - 2.0 * space::S, y - h / 2.0), pos2(right, y + h / 2.0));
    let refused = refused(&t.agent);
    if let Some(left) = refused {
        ui.ctx().request_repaint_after(left);
    }
    let (ground, edge) = match (taken, refused) {
        (true, _) => (s.raised, s.line),
        (false, Some(_)) => (s.accent_soft, s.warning),
        (false, None) => (s.accent_soft, s.accent),
    };
    ui.painter().rect(
        whole,
        ecad_widgets::style::corner(radius::BUTTON),
        ecad_widgets::color(ground),
        egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(edge)),
        egui::StrokeKind::Inside,
    );
    let at = Rect::from_min_size(pos2(whole.left() + space::S, whole.top()), vec2(words_w, h));
    crate::shell::in_rect(ui, at, WORDS, |ui| {
        ui.horizontal_centered(|ui| {
            let text = egui::RichText::new(&words).font(bar::font(ui, ui_type::BODY)).color(ecad_widgets::color(s.text));
            let r = ui.add(egui::Label::new(text).truncate().selectable(false)).on_hover_text(&words);
            ui.ctx().accesskit_node_builder(r.id, |n| n.set_author_id(WORDS));
        });
    });
    let button = Rect::from_min_max(pos2(right - button_w, whole.top()), whole.max);
    let key = keymap::first_words("agent_control").unwrap_or_default();
    let pressed = crate::shell::in_rect(ui, button, "agent.control.button", |ui| {
        let r = ui.add(Button::new(label).kind(kind).small());
        if key.is_empty() { r } else { r.on_hover_text(format!("{label} ({key})")) }
    });
    if pressed.clicked() {
        t.agent_control_toggle();
    }
    whole.left()
}
