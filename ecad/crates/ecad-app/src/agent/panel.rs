//! The Agent panel: the right rail's Agent tab (drawn over the right column in Library and
//! Publish), showing the agent session at a glance and each of its changes.
//!
//! # Semantics
//! - Header: the title, the state pill (the state's mark and short words; the mark pulses while
//!   the agent changes the project, unless the system asks for reduced motion) and the close cross.
//! - The same four folding sections in every state and at every width, top to bottom:
//!   **Status** (the Agent access switch, what listens, the port field; while an agent is
//!   connected its name, since, writes and other readers, with Pause writes or Resume and
//!   Disconnect; Dismiss for a finished record), **What an agent may do** (the two mode cards,
//!   stacked), **Now** (one line from the live state, the writer role passing from a quiet
//!   session when it did, or how to connect an agent when none is;
//!   the last refusal under it while there is one, × dismisses it, view state only), and
//!   **Changes** (each accepted change and each refusal, newest first, at most
//!   [`crate::agent::status::MAX_LISTED`]; Undo session in its foot; a line when there are none).
//! - The controls of Status and What an agent may do are [`crate::agent::controls`]'s, shared with
//!   Settings ▸ Agent access, and work in every state.
//! - Selecting a change row (click, or Up/Down while the list has focus; Home and End go to the
//!   newest and oldest) outlines it on the page; Enter or its `→ page` link shows it
//!   (`ui.agentpanel {"show": seq}`); **Undo to here** on the selected row runs
//!   `agentsession {"do":"undo","from": seq}`.
//! - It draws from the kept [`crate::agent::AgentView`] only, never the project, and carries the
//!   agent's live region while open.
//! - The top-bar agent icon opens and closes it; it never opens by itself. The bottom of the panel
//!   is kept free for a chat later.
//!
//! Excluded: the chat, and taking back one change while keeping later ones.

use ecad_text_macros::tr;
use eframe::egui::{self, Rect, pos2, vec2};

use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::{Icon, size, space};

use crate::agent::controls;
use crate::agent::status::{self, AgentState, Change, Row};
use crate::agent::{AgentView, RefusalKind, SessionDo};
use crate::shell::app::App;

/// The `ui.agentpanel` refusal when its JSON form has no `show` number.
const AGENT_PANEL_USAGE: &str = "ui.agentpanel takes on, off, or {\"show\": a change's number}.";

/// The panel's title.
pub const TITLE: &str = "Agent";
/// The close cross's label.
pub const CLOSE: &str = "Close the Agent panel";
/// Section titles.
pub const STATUS: &str = "Status";
pub const NOW: &str = "Now";
/// The head's name with no agent connected or finished.
pub const NO_AGENT: &str = "No agent";
/// What an agent may do: the choice's stable id (each segment's author id starts with it).
pub const MAY: &str = "agent.access.may";
/// Why Review and Merge into main are greyed.
pub const BRANCH_LATER: &str = "An agent changes the project itself today, and undo is the way back. Working on its own branch comes later.";
pub const CHANGES: &str = "Changes";
/// The Now line with no agent connected, by whether access is on.
pub const NO_AGENT_ON: &str = "No agent connected. Start ecad-mcp --connect with this port in your agent's MCP settings.";
pub const NO_AGENT_OFF: &str = "Agent access is off. Turn it on above, then start ecad-mcp --connect with this port in your agent's MCP settings.";
/// The Changes line with no session shown.
pub const NO_CHANGES: &str = "No changes yet.";
/// Visible labels (and accessible names) of its controls.
pub const DISMISS: &str = "Dismiss";
pub const DISMISS_REFUSAL: &str = "Dismiss the refusal";
pub const UNDO_TO_HERE: &str = "Undo to here";
pub const HOW_TO: &str = "How to connect an agent";
pub const OLDER: &str = "Older changes are in History";
/// Where the guide is: shown in a notice (and said in the command history) by the help link.
pub const GUIDE: &str = "How to connect an agent: the user guide Agent access (docs/user/agent-access.md).";

/// The Now line for `state` and `v`: from the live state only, never from the last refusal.
pub fn now_line(state: &AgentState, v: &AgentView) -> String {
    match state {
        AgentState::Changing { .. } => match v.newest() {
            Some(c) => tr!("agent.panel.changing_seq_label", seq = c.seq.to_string(), label = c.label.clone()),
            None => tr!("agent.panel.changing").to_string(),
        },
        AgentState::Waiting { busy, .. } => tr!("agent.panel.waiting_for_you_to_finish_what", what = busy.shown()),
        AgentState::Paused { .. } => tr!("agent.panel.paused_its_changes_are_refused").to_string(),
        AgentState::Connected { reading_only: true, .. } => {
            tr!("agent.panel.reading_only_why", why = v.writes_off.as_deref().map(|w| w.lines().next().unwrap_or(w)).unwrap_or("").to_string())
        }
        AgentState::Connected { .. } => match v.last_call_ms {
            Some(ms) => tr!("agent.panel.idle_since_t", t = status::clock_short(ms)),
            None => tr!("agent.panel.idle_since_t", t = status::clock_short(v.since_ms)),
        },
        _ => match v.finished_ms {
            Some(ms) => tr!(
                "agent.panel.agent_finished_at_t_n",
                agent = v.agent.clone(),
                t = status::clock_short(ms),
                n = tr!("history.panel.n_change", n = v.changes.len() as u64)
            ),
            None => String::new(),
        },
    }
}

/// The text of a change row (its accessible name too).
pub fn change_text(c: &Change) -> String {
    let mut s = if c.elsewhere.is_some() { c.label.clone() } else { format!("#{} {}", c.seq, c.label) };
    if c.undone {
        s.push_str(&format!(" · {}", tr!("agent.panel.undone")));
    }
    s
}

/// What a control of the panel asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Session(SessionDo, Option<u64>),
    Select(Option<u64>),
    Show(u64),
    DismissRefusal,
    Close,
    Help,
    History(u64),
    Settings,
}

fn focus_id() -> egui::Id {
    egui::Id::unique("ecad.agent.panel.focus")
}

fn folded_id(key: &str) -> egui::Id {
    egui::Id::unique(("ecad.agent.panel.folded", key))
}

/// A folding section: its header, and whether it is open.
fn section(ui: &mut egui::Ui, key: &'static str, title: &str, summary: &str) -> bool {
    let ctx = ui.ctx().clone();
    let mut open = !ctx.data(|d| d.get_temp::<bool>(folded_id(key))).unwrap_or(false);
    prim::SectionHeader::new(&mut open, title).summary(summary).show(ui);
    ctx.data_mut(|d| d.insert_temp(folded_id(key), !open));
    open
}

/// Draw the panel in `rect`.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.panel));
    let state = t.agent.state();
    let view = t.agent.view.clone();
    let writes = view.as_ref().map(|v| controls::writes_words(t, v));
    let undo = view.as_ref().map(|v| controls::undo_button(t, v));
    let busy = t.cad.session.running.is_some();
    let phase = t.agent_mark_phase(ui.ctx());
    let mut acts: Vec<Act> = Vec::new();
    // The header.
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), size::PANEL_HEADER));
    crate::shell::in_rect(ui, head.shrink2(vec2(space::L, 0.0)), "ecad.agent.panel.head", |ui| {
        ui.horizontal_centered(|ui| {
            // Who it is, as every panel's head says what is shown.
            let who = view.as_ref().map_or_else(|| crate::text::label(NO_AGENT).to_string(), |v| v.agent.clone());
            prim::heading(ui, &who);
            ecad_widgets::panel::state_pill_pulsing(ui, state.mark(), state.color(), phase, &state.short(), &state.words());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(prim::IconButton::new(Icon::Close, crate::text::label(CLOSE))).clicked() {
                    acts.push(Act::Close);
                }
            });
        });
    });
    ui.painter().hline(rect.x_range(), head.bottom() - 0.5, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)));
    let body = Rect::from_min_max(pos2(rect.left() + space::L, head.bottom() + space::S), pos2(rect.right() - space::L, rect.bottom()));
    crate::shell::in_rect(ui, body, "ecad.agent.panel.body", |ui| {
        ecad_widgets::live::region(ui, controls::LIVE);
        egui::ScrollArea::vertical().id_salt("ecad.agent.panel.scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = space::S;
            // What kind of thing it is, what it may do and since when.
            let mut rest: Vec<String> = Vec::new();
            if let Some(v) = view.as_ref().filter(|v| v.live()) {
                rest.extend(writes.clone());
                rest.push(format!("{} {}", tr!("agent.panel.since_2"), status::clock_short(v.since_ms)));
                if v.others > 0 {
                    rest.push(format!("{} {}", tr!("agent.panel.also_reading"), tr!("agent.panel.n_agent", n = v.others as u64)));
                }
            }
            let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
            prim::caption(ui, &crate::workspace::detail::kind_line(crate::text::label(TITLE), &rest));
            status_section(t, ui, &state, view.as_ref(), &mut acts);
            now_section(t, ui, &state, view.as_ref(), &mut acts);
            match &view {
                Some(v) => changes(ui, v, undo.as_ref(), busy, &mut acts),
                None => {
                    if section(ui, "changes", crate::text::label(CHANGES), "") {
                        prim::body(ui, crate::text::label(NO_CHANGES), true);
                    }
                }
            }
        });
    });
    for a in acts {
        match a {
            Act::Session(what, from) => t.agent_run_session(what, from),
            Act::Select(seq) => t.agent_select(seq),
            Act::Show(seq) => t.agent_panel_command(&format!("{} {{\"show\":{seq}}}", crate::shell::AGENT_PANEL_COMMAND)),
            Act::DismissRefusal => t.agent_dismiss_refusal(),
            Act::Close => t.set_agent_panel(false),
            Act::Help => {
                t.cad.session.echo(crate::text::label(GUIDE).to_string());
                t.dialogs.notice = Some(crate::text::label(GUIDE).to_string());
            }
            Act::Settings => t.open_settings(crate::settings::Section::AgentAccess),
            Act::History(seq) => t.open_history_at(seq),
        }
    }
}

/// The Status section: the switch, the state, and what an agent may do. What listens and on which port is in
/// Settings \u{25b8} Agent access, a link away.
fn status_section(t: &mut App, ui: &mut egui::Ui, state: &AgentState, v: Option<&AgentView>, acts: &mut Vec<Act>) {
    if !section(ui, "status", crate::text::label(STATUS), "") {
        return;
    }
    controls::switch(t, ui);
    // The state is the head's pill: not said twice.
    if let AgentState::Stopped { .. } = state {
        prim::note(ui, &state.words(), Tone::Warning);
    }
    // What an agent may do: with access off, what the switch turns on.
    let shown = if t.agent.on() { t.agent.pref.mode } else { t.agent.last_on };
    let now = controls::CARD_MODES.iter().position(|m| *m == shown).unwrap_or(0);
    let mut i = now;
    // On a line of its own: beside a label the two words do not fit the panel.
    prim::caption(ui, tr!("agent.panel.an_agent_may"));
    prim::Segmented::new(&mut i, &[tr!("agent.mode.read_only"), tr!("agent.mode.read_and_change")]).name(MAY).show(ui);
    if i != now
        && let Some(mode) = controls::CARD_MODES.get(i).copied()
    {
        t.agent_choose(mode);
    }
    if v.is_some_and(|v| !v.live()) && ui.add(prim::Button::new(crate::text::label(DISMISS)).kind(Kind::Quiet).small()).clicked() {
        acts.push(Act::Session(SessionDo::Dismiss, None));
    }
    if ecad_widgets::control::link(ui, crate::text::label(controls::SETTINGS)).clicked() {
        acts.push(Act::Settings);
    }
}

/// The Now section: one line from the live state (or the finished record's), how to connect an
/// agent while none is connected, and the last refusal under it.
fn now_section(t: &App, ui: &mut egui::Ui, state: &AgentState, v: Option<&AgentView>, acts: &mut Vec<Act>) {
    if !section(ui, "now", crate::text::label(NOW), "") {
        return;
    }
    if let Some(v) = v {
        prim::body(ui, &now_line(state, v), false);
        if let Some(note) = &v.role_note {
            prim::body(ui, note, true);
        }
        // Pause holds its changes back; Stop disconnects it.
        if v.live() {
            ui.horizontal_wrapped(|ui| {
                let (label, what) = if t.agent.paused {
                    (crate::text::label(controls::RESUME), SessionDo::Resume)
                } else {
                    (crate::text::label(controls::PAUSE), SessionDo::Pause)
                };
                if ui.add(prim::Button::new(label).small()).clicked() {
                    acts.push(Act::Session(what, None));
                }
                let stop = ui
                    .add(prim::Button::new(crate::text::label(controls::STOP)).kind(Kind::Quiet).small())
                    .on_hover_text(crate::text::label(controls::DISCONNECT));
                if stop.clicked() {
                    acts.push(Act::Session(SessionDo::Disconnect, None));
                }
            });
        }
    }
    if !v.is_some_and(AgentView::live) {
        let words = if matches!(state, AgentState::Off) { crate::text::label(NO_AGENT_OFF) } else { crate::text::label(NO_AGENT_ON) };
        prim::body(ui, words, true);
        if ecad_widgets::control::link(ui, crate::text::label(HOW_TO)).clicked() {
            acts.push(Act::Help);
        }
    }
    if let Some(r) = v.and_then(|v| v.refusal.as_ref()) {
        ui.horizontal(|ui| {
            let words = match r.kind {
                RefusalKind::Busy(_) => format!("{} · {}", status::clock(r.time_ms), r.shown()),
                RefusalKind::Other => format!("{} · {}", status::clock(r.time_ms), r.text),
            };
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - size::ICON_BUTTON - space::S).max(0.0));
                prim::note(ui, &words, Tone::Warning);
            });
            if ui.add(prim::IconButton::new(Icon::Close, crate::text::label(DISMISS_REFUSAL))).clicked() {
                acts.push(Act::DismissRefusal);
            }
        });
    }
}

/// The Changes section: the rows, the keyboard, Show, Undo to here, and Undo session in its foot.
fn changes(ui: &mut egui::Ui, v: &AgentView, undo: Option<&(String, Option<&'static str>)>, busy: bool, acts: &mut Vec<Act>) {
    if !section(ui, "changes", crate::text::label(CHANGES), &v.summary()) {
        return;
    }
    let rows = v.rows();
    let selected = v.selected.or_else(|| v.live().then(|| v.newest().map(|c| c.seq)).flatten());
    // The selectable rows, in order (the keyboard moves among them).
    let order: Vec<u64> = rows.iter().filter_map(|r| if let Row::Change(c) = r { (c.elsewhere.is_none()).then_some(c.seq) } else { None }).collect();
    let mut focus_row: Option<u64> = None;
    for row in &rows {
        match row {
            Row::Change(c) => {
                let text = change_text(c);
                let on = selected == Some(c.seq) && c.elsewhere.is_none();
                let time = c.time_ms.map(status::clock).unwrap_or_default();
                let page = c.page.clone().unwrap_or_else(|| "\u{2014}".into());
                let name = format!("{text} · {time} · {page}");
                let r = prim::ListRow::new(&text).name(&name).selected(on).dim(c.undone || c.elsewhere.is_some()).show_with(ui, |ui| {
                    prim::caption(ui, &time);
                    if c.elsewhere.is_none() && c.page.is_some() {
                        let l = ecad_widgets::control::link(ui, &format!("\u{2192} {page}"));
                        if l.clicked() {
                            acts.push(Act::Show(c.seq));
                        }
                    } else {
                        prim::caption(ui, &page);
                    }
                });
                if c.undone {
                    ui.ctx().accesskit_node_builder(r.id, |n| n.set_disabled());
                }
                // The keyboard moved here last frame.
                if ui.ctx().data(|d| d.get_temp::<u64>(focus_id())) == Some(c.seq) {
                    ui.ctx().data_mut(|d| d.remove::<u64>(focus_id()));
                    r.request_focus();
                }
                if c.elsewhere.is_some() {
                    continue;
                }
                if r.clicked() {
                    acts.push(Act::Select(Some(c.seq)));
                    r.request_focus();
                }
                if r.has_focus() {
                    focus_row = Some(c.seq);
                }
                if on && !c.undone {
                    let why = if busy { Some(crate::text::label(status::FINISH_FIRST)) } else { None };
                    let mut b = prim::Button::new(crate::text::label(UNDO_TO_HERE)).kind(Kind::Danger).small();
                    if let Some(why) = why {
                        b = b.disabled(why);
                    }
                    if ui.add(b).clicked() && why.is_none() {
                        acts.push(Act::Session(SessionDo::Undo, Some(c.seq)));
                    }
                }
            }
            Row::Refused { text, time_ms } => {
                let words = format!("{} · {} · {}", tr!("agent.panel.refused"), text, status::clock(*time_ms));
                ui.horizontal(|ui| {
                    prim::mark(ui, prim::Mark::Alert, ecad_widgets::SHELL.warning, tr!("agent.panel.refused"));
                    prim::note(ui, &words, Tone::Warning);
                });
            }
        }
    }
    if rows.len() >= status::MAX_LISTED
        && let Some(first) = v.changes.last().map(|c| c.seq)
        && ecad_widgets::control::link(ui, crate::text::label(OLDER)).clicked()
    {
        acts.push(Act::History(first));
    }
    // The keyboard, while a row has focus.
    if let Some(at) = focus_row.and_then(|seq| order.iter().position(|s| *s == seq)) {
        let (up, down, home, end, enter) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::Home),
                i.key_pressed(egui::Key::End),
                i.key_pressed(egui::Key::Enter),
            )
        });
        let to = if up {
            at.checked_sub(1)
        } else if down {
            Some((at + 1).min(order.len().saturating_sub(1)))
        } else if home {
            Some(0)
        } else if end {
            Some(order.len().saturating_sub(1))
        } else {
            None
        };
        if let Some(seq) = to.and_then(|i| order.get(i)) {
            acts.push(Act::Select(Some(*seq)));
            ui.ctx().data_mut(|d| d.insert_temp(focus_id(), *seq));
        }
        if enter && let Some(seq) = order.get(at) {
            acts.push(Act::Show(*seq));
        }
    }
    if let Some((label, why)) = undo {
        let mut b = prim::Button::new(label).kind(Kind::Danger).small();
        if let Some(why) = why {
            b = b.disabled(why);
        }
        if ui.add(b).clicked() && why.is_none() {
            acts.push(Act::Session(SessionDo::Undo, None));
        }
    }
    // An agent on its own branch, reviewed and merged, is placed and not built: it changes the project itself.
    ui.horizontal_wrapped(|ui| {
        ui.add(prim::Button::new(tr!("agent.panel.review")).small().disabled(crate::text::label(BRANCH_LATER)));
        ui.add(prim::Button::new(tr!("agent.panel.merge_into_main")).small().disabled(crate::text::label(BRANCH_LATER)));
    });
}

/// Whether `line` is the `ui.agentpanel` command.
pub(crate) fn is_agent_panel(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(crate::shell::AGENT_PANEL_COMMAND))
}

impl App {
    /// Whether the Agent panel is open: the right rail's Agent tab in Draw and Lists, drawn over the
    /// right column in Library and Publish.
    pub fn agent_panel_open(&self) -> bool {
        use crate::shell::RightTab;
        if self.shell.state.own_right() {
            self.shell.state.agent_over
        } else {
            self.card_is_open(crate::shell::cards::Card::Device) && self.shell.state.right_tab == RightTab::Agent
        }
    }

    /// Open or close the Agent panel (`ui.agentpanel on|off`).
    pub fn set_agent_panel(&mut self, on: bool) {
        use crate::shell::RightTab;
        if on {
            if self.shell.state.own_right() {
                self.shell.state.agent_over = true;
            } else {
                // Opening the Agent panel is opening a panel: with Auto-collapse on, the Device card it opens in
                // folds its unpinned neighbours, so the panel has the column's room.
                self.shell.state.right_tab = RightTab::Agent;
                self.open_card(crate::shell::cards::Card::Device);
            }
            self.shell.state.text_panel = false;
            self.developer.open = false;
        } else {
            self.shell.state.agent_over = false;
            if self.shell.state.right_tab == RightTab::Agent {
                self.close_card(crate::shell::cards::Card::Device);
            }
        }
    }

    /// `ui.agentpanel [on|off|{"show": seq}]`: open, close or flip the panel, or select change `seq`
    /// and show it. Window view state only; the reply says what it did.
    pub fn agent_panel_command(&mut self, line: &str) {
        let rest = line.split_once(char::is_whitespace).map_or("", |(_, r)| r).trim();
        let reply = if rest.starts_with('{') {
            match serde_json::from_str::<serde_json::Value>(rest).ok().and_then(|v| v.get("show").and_then(serde_json::Value::as_u64)) {
                Some(seq) => match self.agent_show_change(seq) {
                    Ok(()) => tr!("agent.panel.showing_change_seq", seq = seq.to_string()),
                    Err(e) => e.to_string(),
                },
                None => crate::text::label(AGENT_PANEL_USAGE).to_string(),
            }
        } else {
            let on = match ecad_model::naming::words::flag(&rest.to_ascii_lowercase()) {
                Some(on) => on,
                None if rest.is_empty() => !self.agent_panel_open(),
                None => {
                    self.developer.reply = vec![tr!("agent.panel.ui_agentpanel_takes_on_or_off", other = format!("{rest:?}"))];
                    return;
                }
            };
            self.set_agent_panel(on);
            if on { tr!("agent.panel.the_agent_panel_is_open").to_string() } else { tr!("agent.panel.the_agent_panel_is_closed").to_string() }
        };
        self.developer.reply = vec![reply];
    }

    /// Select change `seq` of the session shown, open the panel, go to its page and frame what it
    /// touched there. Nothing is recorded.
    ///
    /// # Errors
    /// No session shown, `seq` not one of its changes on the branch shown, or a page that cannot be
    /// shown; in words.
    pub fn agent_show_change(&mut self, seq: u64) -> Result<(), crate::AppError> {
        let change = self
            .agent
            .view
            .as_ref()
            .and_then(|v| v.changes.iter().find(|c| c.seq == seq && c.elsewhere.is_none()).cloned())
            .ok_or_else(|| crate::AppError::refused(tr!("agent.panel.seq_is_not_a_change_of", seq = seq.to_string())))?;
        self.agent_select(Some(seq));
        if !self.agent_panel_open() {
            self.set_agent_panel(true);
        }
        let Some(page) = change.page_id else { return Ok(()) };
        if self.shell.state.workspace != crate::shell::Workspace::Draw {
            self.set_workspace(crate::shell::Workspace::Draw);
        }
        self.show_page(page)?;
        let Some(p) = self.project.clone() else { return Ok(()) };
        let boxes = p.read(&mut self.cad.session, |p, pages| crate::agent::last_write::boxes_of(p, pages, seq, page))?;
        let mut all = ecad_engine::cad::Bounds2::EMPTY;
        for b in &boxes {
            all = all.union(b);
        }
        if !all.is_empty()
            && let Ok(st) = self.cad.session.state_mut()
        {
            let center = (all.min + all.max) * 0.5;
            let height = ((all.max.y - all.min.y).max(all.max.x - all.min.x) * 1.5)
                .clamp(crate::shell::app::GOTO_MIN_HEIGHT, crate::shell::app::GOTO_MAX_HEIGHT);
            let _ = st.set_view(ecad_engine::cad::View { center, height, twist: 0.0 });
        }
        Ok(())
    }
}
