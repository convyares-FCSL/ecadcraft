//! The agent's status: what the top-bar icon and the Agent panel show, kept as one
//! copy ([`AgentView`]) and read as one state ([`AgentState`]).
//!
//! # Semantics
//! - [`AgentView`] is the record of the session shown: its agent, writes, current refusal,
//!   what holds its write, and its Changes rows (newest first). It is kept on
//!   [`crate::agent::Agent::view`] and drawing reads only it, never the project.
//! - [`AgentState`] is worked out from the access preference, the listener and the view
//!   ([`crate::agent::Agent::state`]); each state has its words (the icon's accessible name and
//!   tooltip), a short form (the panel's pill), a status [`Mark`] and a colour, so a state never
//!   reads by colour alone. The colours: grey when off, blue when available, green while an agent
//!   is connected (waiting, stopped by the person or changing; changing also pulses), yellow only for a problem
//!   (stopped, a refusal). Waiting for the person is green: it is not a warning.
//! - Changing lasts [`ACTIVE_FOR`] after the last accepted write, so a run of writes reads as one
//!   spell.
//! - A refusal carries its kind ([`RefusalKind`]): one that came from the person being busy leaves
//!   as soon as they are no longer busy; any other stays until the agent's next accepted call, the
//!   session ends, or the person dismisses it. Both stay as rows in the Changes list.
//! - **Update map**: the copy changes only on `ecad.hello`, an accepted or refused agent call, hold
//!   start and end, the busy state ending, Take back control and Let it go on, Disconnect, `ecad.bye`, idle, access
//!   turned off, Undo session, and an undo, redo or branch switch by anyone (which re-reads the
//!   rows: at most [`MAX_LISTED`] of the session's own transactions). A person's ordinary edit
//!   changes nothing in it.
//!
//! Excluded: drawing (the icon, the panel), the gate and the busy rule.

use ecad_text_macros::tr;
use std::time::{Duration, Instant};

use ecad_model::palette::Color;
use ecad_widgets::prim::{Mark, Tone};

use crate::agent::Busy;

/// How long the agent reads as Changing after its last accepted write.
pub const ACTIVE_FOR: Duration = Duration::from_secs(3);
/// Most rows in the Changes list; past that, the rest are in History.
pub const MAX_LISTED: usize = 500;
/// The Undo session button's tooltip when nothing is left to undo.
pub(crate) const NOTHING_TO_UNDO: &str = "Nothing of this session is left to undo";
/// The Undo session button's reason while the person is in the middle of a command.
pub(crate) const FINISH_FIRST: &str = "Finish the command first";

/// What a refusal came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefusalKind {
    /// The person was busy (a command, a dialog, a drag, typing): it leaves when they are not.
    Busy(Busy),
    /// Anything else (policy, the one-transaction cap, read only, control taken back, a command error).
    Other,
}

/// The current refusal of the session shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub kind: RefusalKind,
    /// The first line the agent got.
    pub text: String,
    /// Wall clock, ms since the epoch.
    pub time_ms: u64,
}

impl Refusal {
    /// The words the panel shows: a busy refusal in the past tense, in the language shown
    /// (`Refused while you were in COPYCLIP; nothing was changed`), else the agent's first line.
    pub fn shown(&self) -> String {
        match &self.kind {
            RefusalKind::Busy(Busy::Running(id)) => tr!("agent.status.refused_while_you_were_in_id", id = id.clone()),
            RefusalKind::Busy(b) => tr!("agent.status.refused_while_you_were_busy_what", what = b.shown()),
            RefusalKind::Other => self.text.clone(),
        }
    }
}

/// One accepted change of the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub seq: u64,
    pub label: String,
    /// Wall clock, ms since the epoch, when known.
    pub time_ms: Option<u64>,
    /// The page it touched, when it touched a page.
    pub page_id: Option<ecad_model::PageId>,
    /// That page's number.
    pub page: Option<String>,
    /// Taken back (no longer on the branch shown's undo stack, but on its log).
    pub undone: bool,
    /// Recorded on another branch than the one shown (`on Option B`), by its name.
    pub elsewhere: Option<String>,
}

/// One row of the Changes list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Change(Change),
    Refused { text: String, time_ms: u64 },
}

impl Row {
    fn time(&self) -> u64 {
        match self {
            Row::Change(c) => c.time_ms.unwrap_or(0),
            Row::Refused { time_ms, .. } => *time_ms,
        }
    }
}

/// The record of the session shown: the copy the icon and the panel draw from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentView {
    /// The bridge session shown.
    pub session: String,
    /// The agent's name (`claude-code`).
    pub agent: String,
    /// When it said hello, wall clock ms.
    pub since_ms: u64,
    /// When it finished (`ecad.bye`, idle, disconnected), wall clock ms; `None` while live.
    pub finished_ms: Option<u64>,
    /// Why writes are off for this session, when they are.
    pub writes_off: Option<String>,
    /// This session's transactions still on the branch shown's undo stack.
    pub steps: usize,
    /// The current refusal.
    pub refusal: Option<Refusal>,
    /// Other connected sessions (read only).
    pub others: usize,
    /// What a held write waits for.
    pub held: Option<Busy>,
    /// Changing until then (the last accepted write plus [`ACTIVE_FOR`]).
    pub active_until: Option<Instant>,
    /// When the last accepted call was, wall clock ms (the Now line's `Idle since`).
    pub last_call_ms: Option<u64>,
    /// The accepted changes, newest first, read from the ledger.
    pub changes: Vec<Change>,
    /// The refusals of this session, newest first (at most [`MAX_LISTED`]).
    pub refusals: Vec<(String, u64)>,
    /// The change the person selected in the Changes list; `None` follows the newest.
    pub selected: Option<u64>,
    /// Said under the Now line: control passed to this session from another agent.
    pub role_note: Option<String>,
}

impl AgentView {
    /// The record of a session that just said hello.
    pub fn new(session: &str, agent: &str, since_ms: u64) -> Self {
        AgentView {
            session: session.to_string(),
            agent: agent.to_string(),
            since_ms,
            finished_ms: None,
            writes_off: None,
            steps: 0,
            refusal: None,
            others: 0,
            held: None,
            active_until: None,
            last_call_ms: None,
            changes: Vec::new(),
            refusals: Vec::new(),
            selected: None,
            role_note: None,
        }
    }

    /// Whether the session is still connected.
    pub fn live(&self) -> bool {
        self.finished_ms.is_none()
    }

    /// The newest accepted change still in effect on the branch shown.
    pub fn newest(&self) -> Option<&Change> {
        self.changes.iter().find(|c| !c.undone && c.elsewhere.is_none())
    }

    /// The change outlined on the page: the selected one, else (while live) the newest; never an
    /// undone one or one on another branch.
    pub fn outlined(&self) -> Option<&Change> {
        let c = match self.selected {
            Some(seq) => self.changes.iter().find(|c| c.seq == seq),
            None if self.live() => self.newest(),
            None => None,
        }?;
        (!c.undone && c.elsewhere.is_none()).then_some(c)
    }

    /// The Changes list's rows, newest first: changes and refusals by time, at most
    /// [`MAX_LISTED`].
    pub fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = self.changes.iter().cloned().map(Row::Change).collect();
        rows.extend(self.refusals.iter().map(|(text, time_ms)| Row::Refused { text: text.clone(), time_ms: *time_ms }));
        // Stable: changes keep their seq order among equal times.
        rows.sort_by_key(|r| std::cmp::Reverse(r.time()));
        rows.truncate(MAX_LISTED);
        rows
    }

    /// Note a refusal: it becomes the current one and a row of the list.
    pub(crate) fn refuse(&mut self, kind: RefusalKind, text: &str, time_ms: u64) {
        let first = text.lines().next().unwrap_or(text).to_string();
        self.refusals.insert(0, (first.clone(), time_ms));
        self.refusals.truncate(MAX_LISTED);
        self.refusal = Some(Refusal { kind, text: first, time_ms });
    }

    /// The summary of the Changes section: `12 changes · 3 undone`.
    pub fn summary(&self) -> String {
        let undone = self.changes.iter().filter(|c| c.undone).count();
        let n = self.changes.len();
        if undone == 0 {
            tr!("agent.status.n_changes", n = n.to_string())
        } else {
            tr!("agent.status.n_changes_undone_undone", n = n.to_string(), undone = undone.to_string())
        }
    }
}

/// The agent's state as the icon and the panel show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentState {
    /// Access is Off.
    Off,
    /// Access is on and listening; no agent connected.
    Available,
    /// An agent is connected and not writing just now; `reading_only` when its writes are off.
    Connected { agent: String, reading_only: bool },
    /// The agent's last accepted write was less than [`ACTIVE_FOR`] ago.
    Changing { agent: String },
    /// A write of the agent waits because the person is busy.
    Waiting { agent: String, busy: Busy },
    /// The person took back control: its writes are refused.
    TakenBack { agent: String },
    /// Access stopped (the port is in use).
    Stopped { port: u16 },
}

impl AgentState {
    /// The state of `view` (the session shown, if any) with access `on` and `stopped` on a port.
    pub fn of(on: bool, stopped: Option<u16>, taken_back: bool, view: Option<&AgentView>, now: Instant) -> AgentState {
        if let Some(port) = stopped {
            return AgentState::Stopped { port };
        }
        if !on {
            return AgentState::Off;
        }
        let Some(v) = view.filter(|v| v.live()) else { return AgentState::Available };
        let agent = v.agent.clone();
        if taken_back {
            AgentState::TakenBack { agent }
        } else if let Some(busy) = &v.held {
            AgentState::Waiting { agent, busy: busy.clone() }
        } else if v.active_until.is_some_and(|t| t > now) {
            AgentState::Changing { agent }
        } else {
            AgentState::Connected { agent, reading_only: v.writes_off.is_some() }
        }
    }

    /// Its words: the icon's accessible name and tooltip.
    pub fn words(&self) -> String {
        match self {
            AgentState::Off => tr!("agent.status.agent_access_off").into(),
            AgentState::Available => tr!("agent.status.agent_access_available").into(),
            AgentState::Connected { agent, reading_only: false } => tr!("agent.status.agent_connected_waiting", agent = agent.clone()),
            AgentState::Connected { agent, reading_only: true } => tr!("agent.status.agent_connected_reading_only", agent = agent.clone()),
            AgentState::Changing { agent } => tr!("agent.status.agent_changing", agent = agent.clone()),
            AgentState::Waiting { agent, busy } => {
                tr!("agent.status.agent_waiting_for_you_to_finish", agent = agent.clone(), what = busy.shown())
            }
            AgentState::TakenBack { agent } => tr!("agent.status.agent_waits_you_have_control", agent = agent.clone()),
            AgentState::Stopped { port } => tr!("agent.status.agent_access_stopped_port_port_is", port = port.to_string()),
        }
    }

    /// The short form, for the panel's pill.
    pub fn short(&self) -> String {
        match self {
            AgentState::Off => tr!("agent.off").into(),
            AgentState::Available => tr!("agent.status.available").into(),
            AgentState::Connected { reading_only: false, .. } => tr!("agent.status.connected").into(),
            AgentState::Connected { reading_only: true, .. } => tr!("agent.status.reading_only").into(),
            AgentState::Changing { .. } => tr!("agent.panel.changing").into(),
            AgentState::Waiting { .. } => tr!("agent.status.waiting_for_you").into(),
            AgentState::TakenBack { .. } => tr!("agent.status.you_have_control").into(),
            AgentState::Stopped { .. } => tr!("agent.status.stopped").into(),
        }
    }

    /// Its mark.
    pub fn mark(&self) -> Mark {
        match self {
            AgentState::Off => Mark::Slash,
            AgentState::Available => Mark::Ring,
            AgentState::Connected { .. } => Mark::Dot,
            AgentState::Changing { .. } => Mark::DotInRing,
            AgentState::Waiting { .. } => Mark::Dots,
            AgentState::TakenBack { .. } => Mark::Bars,
            AgentState::Stopped { .. } => Mark::Alert,
        }
    }

    /// Its tone: neutral when off or available, ok while an agent is connected, warning when
    /// stopped.
    pub fn tone(&self) -> Tone {
        match self {
            AgentState::Off | AgentState::Available => Tone::Neutral,
            AgentState::Connected { .. } | AgentState::Changing { .. } | AgentState::Waiting { .. } | AgentState::TakenBack { .. } => Tone::Ok,
            AgentState::Stopped { .. } => Tone::Warning,
        }
    }

    /// Its colour, the icon's and the mark's: `text_3` (grey) when off, `accent_text` (blue) when
    /// available, else the tone's text colour (`ok` green, `warning` yellow).
    pub fn color(&self) -> Color {
        let s = ecad_widgets::SHELL;
        match self {
            AgentState::Off => s.text_3,
            AgentState::Available => s.accent_text,
            _ => self.tone().text(),
        }
    }

    /// Whether an agent is connected.
    pub fn connected(&self) -> bool {
        matches!(self, AgentState::Connected { .. } | AgentState::Changing { .. } | AgentState::Waiting { .. } | AgentState::TakenBack { .. })
    }
}

/// `HH:MM:SS` local time of `ms` since the epoch.
pub(crate) fn clock(ms: u64) -> String {
    (crate::shell::host::host().local_time)(ms, true)
}

/// `HH:MM` local time of `ms` since the epoch.
pub(crate) fn clock_short(ms: u64) -> String {
    let t = clock(ms);
    t.get(..5).unwrap_or(&t).to_string()
}

/// The Undo session button's text: `Undo session (12)`.
pub(crate) fn undo_text(steps: usize) -> String {
    tr!("agent.banner.undo_session_steps", steps = steps.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> AgentView {
        AgentView::new("0011223344556677", "claude-code", 0)
    }

    #[test]
    fn each_state_from_its_conditions_with_words_and_mark() {
        let now = Instant::now();
        let mut v = view();
        assert_eq!(AgentState::of(false, None, false, Some(&v), now), AgentState::Off);
        assert_eq!(AgentState::of(true, Some(47823), false, Some(&v), now).words(), "Agent access stopped: port 47823 is in use");
        assert_eq!(AgentState::of(true, None, false, None, now), AgentState::Available);
        let s = AgentState::of(true, None, false, Some(&v), now);
        assert_eq!((s.words().as_str(), s.mark()), ("claude-code connected, waiting", Mark::Dot));
        v.writes_off = Some("Read only".into());
        assert_eq!(AgentState::of(true, None, false, Some(&v), now).words(), "claude-code connected, reading only");
        v.writes_off = None;
        v.active_until = Some(now + ACTIVE_FOR);
        let s = AgentState::of(true, None, false, Some(&v), now);
        assert_eq!((s.words().as_str(), s.mark(), s.tone()), ("claude-code changing", Mark::DotInRing, Tone::Ok));
        // Changing lasts ACTIVE_FOR, then falls back to Connected.
        assert!(matches!(AgentState::of(true, None, false, Some(&v), now + ACTIVE_FOR), AgentState::Connected { .. }));
        v.held = Some(Busy::Running("COPYCLIP".into()));
        assert_eq!(AgentState::of(true, None, false, Some(&v), now).words(), "claude-code waiting for you to finish COPYCLIP");
        assert_eq!(AgentState::of(true, None, true, Some(&v), now).mark(), Mark::Bars);
        // A finished session gives Available.
        v.finished_ms = Some(1);
        assert_eq!(AgentState::of(true, None, false, Some(&v), now), AgentState::Available);
    }

    #[test]
    fn available_differs_from_the_active_states_by_mark_and_colour() {
        let now = Instant::now();
        let available = AgentState::of(true, None, false, None, now);
        let v = view();
        let connected = AgentState::of(true, None, false, Some(&v), now);
        assert_ne!(available.mark(), connected.mark());
        assert_ne!(available.color(), connected.color());
    }

    /// Each state's colour token: grey off, blue available, green while connected (waiting is not
    /// a warning), yellow only when stopped; and every state keeps its own mark.
    #[test]
    fn each_state_maps_to_its_colour_token() {
        let s = ecad_widgets::SHELL;
        let agent = || "claude-code".to_string();
        let table = [
            (AgentState::Off, s.text_3, Mark::Slash),
            (AgentState::Available, s.accent_text, Mark::Ring),
            (AgentState::Connected { agent: agent(), reading_only: false }, s.ok, Mark::Dot),
            (AgentState::Connected { agent: agent(), reading_only: true }, s.ok, Mark::Dot),
            (AgentState::Changing { agent: agent() }, s.ok, Mark::DotInRing),
            (AgentState::Waiting { agent: agent(), busy: Busy::Running("WIRE".into()) }, s.ok, Mark::Dots),
            (AgentState::TakenBack { agent: agent() }, s.ok, Mark::Bars),
            (AgentState::Stopped { port: 47823 }, s.warning, Mark::Alert),
        ];
        for (state, ink, mark) in table {
            assert_eq!((state.color(), state.mark()), (ink, mark), "{state:?}");
        }
        let waiting = AgentState::Waiting { agent: agent(), busy: Busy::Running("WIRE".into()) };
        assert_ne!(waiting.tone(), Tone::Warning, "waiting is not a warning");
    }

    #[test]
    fn the_outline_follows_the_selection_and_never_an_undone_change() {
        let mut v = view();
        let ch = |seq, undone| Change { seq, label: format!("#{seq}"), time_ms: Some(seq), page_id: None, page: None, undone, elsewhere: None };
        v.changes = vec![ch(3, false), ch(2, false), ch(1, false)];
        assert_eq!(v.outlined().map(|c| c.seq), Some(3));
        v.selected = Some(2);
        assert_eq!(v.outlined().map(|c| c.seq), Some(2));
        v.changes.insert(0, ch(4, false));
        assert_eq!(v.outlined().map(|c| c.seq), Some(2), "a new change does not move the selection");
        v.changes[2].undone = true;
        assert_eq!(v.outlined(), None);
        v.selected = None;
        v.finished_ms = Some(9);
        assert_eq!(v.outlined(), None, "the outline goes when the session ends");
        v.refuse(RefusalKind::Other, "policy\nmore", 10);
        assert!(matches!(v.rows().first(), Some(Row::Refused { text, .. }) if text == "policy"));
    }
}
