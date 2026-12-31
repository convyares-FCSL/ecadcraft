//! Live agent access to the app: an agent drives the running ECAD
//! window over a loopback port while the person watches.
//!
//! - **Preference** ([`ecad_engine::agent::access`]): Off (default), Read only, Change the drawing,
//!   and a port; `--control PORT` turns it on (Change the drawing) for one run. When off, nothing
//!   listens.
//! - **Transport** ([`ecad_engine::agent::channel`]): bounded, token-checked, loopback only. The app answers
//!   ECAD's methods (`ecad.hello`, `ecad.execute`, `ecad.tool`, `ecad.bye`) and a short allowlist of reads, has
//!   `CadApp` take the screenshot, and refuses everything else unrun.
//! - **The gate** ([`ecad_engine::agent::gate`]): the same policy, caps and roll-back as headless, run on the
//!   person's own session between two frames, with `Author::Agent(<name>)` set for that one call
//!   and the person restored after it, also on refusal, error or panic, and checked again at the
//!   top of every frame.
//! - **Control** ([`ecad_engine::agent::control`]): one at a time changes the project, the person or one agent. An agent's
//!   first write takes control; the person's edits are then refused by the project until they take control back
//!   ([`control_bar`], the panel or its key), or the agent is done, quiet for a minute or gone.
//! - **The busy rule**: a call that may change the project waits (up to [`AGENT_HOLD`]) while the
//!   person is in the middle of a command, a dialog, a drag or typing, then is refused unrun.
//! - **Folders** ([`ecad_engine::agent::folders`]): the folders the person set are held at every request that reaches the project, and
//!   at every file it opens. No command reaches the list; the Settings page alone changes it.
//! - **Lately** ([`ecad_engine::agent::lately`]): each session's row in the list of what agents did on this computer.
//! - **Status** ([`status`]): the record of the session shown ([`AgentView`]) and its state
//!   ([`AgentState`]), which the top-bar icon and the Agent panel ([`panel`]) show; the icon
//!   opens and closes the panel. The panel and Settings ▸ Agent share the access controls
//!   ([`controls`]): the switch, the port and what an agent may do. Every control runs a command: `agentsession` (the person's controls of the
//!   session, [`ecad_engine::agent::session`]) and `ui.agentpanel` (the panel, view state).
//! - **Undo session** ([`undo_session`]): the person takes back an agent session's steps, all of
//!   them or back to a chosen change.
//!
//! Excluded: proposals outside the log, anything beyond loopback, and a
//! chat.

pub mod busy;
pub mod control_bar;
pub mod controls;
pub mod last_write;
mod lately;
pub mod panel;
pub mod status;
pub mod undo_session;

use crate::AppError;
use ecad_electrical::ErrorKind;
use ecad_engine::Keeping;
use ecad_text_macros::tr;
use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{SyncSender, TryRecvError};
use std::time::{Duration, Instant};

use ecad_canvas::view::{ControlRequest, PendingReply};
use ecad_engine::agent::access::{self, Mode, Preference, Status};
use ecad_engine::agent::channel::{self, Listener, Request, failed, not_run};
use ecad_engine::agent::folders::{self, Folders};
use ecad_engine::agent::gate::{self, Call, OwnedSteps};
use ecad_engine::agent::{Refused, agent_name, bridge, drawing, policy, tools};
use ecad_engine::cables::views::Settings;
use eframe::egui;
use serde_json::{Value, json};

use crate::shell::app::App;
pub use busy::{Busy, Dialog, held_refusal};
pub use ecad_engine::agent::clock::Clock;
use ecad_engine::agent::control::{Control, another_has_control};
pub use ecad_engine::agent::session::SessionDo;
pub use status::{AgentState, AgentView, Change, Refusal, RefusalKind, Row};

/// How long a call that may change the project waits while the person is busy.
pub(crate) const AGENT_HOLD: Duration = Duration::from_secs(5);
/// How soon to look again whether an agent's change is on the disk.
const LOOK_AGAIN: Duration = Duration::from_millis(2);
/// Most agent requests answered in one frame, so a burst cannot freeze the window.
pub(crate) const MAX_AGENT_CALLS_PER_FRAME: usize = 8;
/// A bridge session without a call for this long is finished.
pub(crate) const SESSION_IDLE: Duration = Duration::from_secs(600);
/// Most bridge sessions remembered at once; the oldest finished one is forgotten first.
pub(crate) const MAX_SESSIONS: usize = 64;
/// Requests waiting in the app at once (the listener's own queue holds 64 more).
pub(crate) const MAX_WAITING: usize = 256;
/// Longest agent name accepted, in bytes, before it is cleaned (larger is refused).
const MAX_NAME_BYTES: usize = 1024;

/// Said when access is off or was turned off.
pub(crate) const ACCESS_OFF: &str = "agent access is off in the ECAD window; the person turns it on in Settings ▸ Agent";
/// Said for a write under the Read only preference.
pub const READ_ONLY: &str = "Agent access in the ECAD window is Read only.";
/// Said to a session the designer disconnected.
pub const DISCONNECTED: &str = "the designer disconnected this agent; restart the MCP server to connect again";
/// Said to agent calls while the person is not yet the author again (the project stayed busy
/// through every attempt after the last call; the next frames keep trying).
pub(crate) const RESETTING: &str =
    "Refused: ECAD is still making the designer the author again after the last agent call; nothing was changed. Try again.";
/// Said for a screenshot of Home while folders are set.
const HOME_SHOWN: &str = "Refused: the window shows Home, which lists projects outside the folders an agent may use, set under Settings ▸ Agent.";
/// Logged once when the reset has to wait.
pub(crate) const RESETTING_LOG: &str =
    "Agent access: the project was busy, so you are not yet the author again; ECAD keeps trying, and agent calls wait.";

/// One bridge session (one `ecad-mcp` process), from `ecad.hello` to `ecad.bye` or idle.
#[derive(Debug)]
pub struct BridgeSession {
    pub name: String,
    /// The server allows writes (`--write`).
    pub write: bool,
    pub owned: OwnedSteps,
    pub last_call: Instant,
    /// The request line being answered and what it recorded so far.
    line: u64,
    line_used: usize,
    pub disconnected: bool,
    pub finished: bool,
    /// When the session said hello, wall clock ms (the panel shows the latest).
    pub since_ms: u64,
    /// The project its `owned` steps belong to (the app's project serial when it last called).
    serial: u64,
    /// Its row in the list of what agents did lately.
    pub(crate) visit: lately::Kept,
}

/// A request waiting in the app: not begun yet, so the client's own wait still applies.
struct Waiting {
    req: Request,
    /// When it arrived, on [`Agent::clock`].
    since: Instant,
}

/// A screenshot asked of `CadApp`, waiting for its reply.
struct Forwarded {
    req: Request,
    pending: PendingReply,
}

/// An answered call whose change is not on the disk yet: its reply goes out once it is.
struct Unkept {
    req: Request,
    reply: Value,
}

/// What the ECAD Dev row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listen {
    Off,
    Listening(u16),
    InUse(u16),
}

/// `mode` when it is on, else `was`.
fn on_mode(mode: Mode, was: Mode) -> Mode {
    if mode == Mode::Off { was } else { mode }
}

/// The app's agent access state.
pub struct Agent {
    /// The preference in effect (the file's, or `--control`'s for this run).
    pub pref: Preference,
    /// `--control` turned access on for this run: the mode is never written, and a change of it
    /// holds for this run.
    pub this_run: bool,
    /// What the switch turns on: the last mode other than Off (Read only at first).
    pub last_on: Mode,
    /// The folders an agent may use, as the file holds them, or as chosen when it could not be written ([`Self::folders_said`]).
    folders: Folders,
    /// Why the folders chosen could not be saved: they hold for this run.
    pub folders_said: Option<String>,
    /// Why an agent may not use the project open now, when it lies outside the folders.
    outside: Option<Refused>,
    settings: Settings,
    listener: Option<Listener>,
    /// The port the listener was started on (it keeps it until the app exits).
    listen_port: Option<u16>,
    bind_failed: bool,
    /// Into `CadApp`'s own control channel (screenshots only).
    cad_tx: Option<SyncSender<ControlRequest>>,
    waiting: VecDeque<Waiting>,
    forwarded: Vec<Forwarded>,
    unkept: Vec<Unkept>,
    pub sessions: BTreeMap<String, BridgeSession>,
    /// Who has control of the project: the open project's own, shared.
    pub control: Control,
    /// The serial of the project [`Self::control`] is given to.
    control_on: Option<u64>,
    /// The person is not yet the author again (the reset met a busy project); retried at the top
    /// of every frame, and agent calls are refused unrun until it worked.
    pub author_pending: bool,
    /// The record of the session shown (live, or finished and kept until dismissed).
    pub view: Option<AgentView>,
    /// How many times the frame check found the author not reset (tests read it; 0 normally).
    pub frame_fixes: u64,
    /// Remember this choice: on, the mode is saved for the next start; off (the default, and
    /// whenever the file holds Off), it holds for this run and `mode: off` is saved, so ECAD
    /// starts with Off next time.
    pub remember: bool,
    /// The Port field's text, the field's warning, and the restart note.
    pub port_text: String,
    pub port_warning: bool,
    pub restart_note: bool,
    /// Undo session's confirmation, when open.
    pub undo_confirm: Option<undo_session::Confirm>,
    /// The (project serial, branch, log length) last seen, to read the view's rows again only
    /// after an undo, redo, branch switch or another project.
    seen_log: Option<(u64, String, usize)>,
    /// The project serial, state and view last reported to `agentsession` (reported again only
    /// when one of them changes).
    synced: Option<(u64, AgentState, Option<AgentView>)>,
    /// Words to announce at the next frame (the result of Undo session or Undo to here).
    pub(crate) say: Option<String>,
    /// A warning about the preference file, said once.
    pending_warning: Option<&'static str>,
    /// How long a write waits while the person is busy ([`AGENT_HOLD`]; tests shorten it).
    pub hold: Duration,
    /// The clock the waits are measured on ([`Agent::use_clock`]).
    clock: Clock,
}

impl Agent {
    /// The preference read from the user's settings folder (Off when missing or unreadable).
    pub fn from_settings(settings: Settings) -> Self {
        let loaded = access::load(&settings);
        Agent {
            pref: loaded.preference,
            this_run: false,
            last_on: on_mode(loaded.preference.mode, Mode::Read),
            folders: loaded.folders,
            folders_said: None,
            outside: None,
            settings,
            listener: None,
            listen_port: None,
            bind_failed: false,
            cad_tx: None,
            waiting: VecDeque::new(),
            forwarded: Vec::new(),
            unkept: Vec::new(),
            sessions: BTreeMap::new(),
            control: Control::default(),
            control_on: None,
            author_pending: false,
            view: None,
            frame_fixes: 0,
            remember: loaded.preference.mode != Mode::Off,
            port_text: loaded.preference.port.to_string(),
            port_warning: false,
            restart_note: false,
            undo_confirm: None,
            seen_log: None,
            synced: None,
            say: None,
            pending_warning: loaded.warning,
            hold: AGENT_HOLD,
            clock: Clock::default(),
        }
    }

    /// Read the preference from `settings` instead (tests keep their own folder).
    pub fn use_settings(&mut self, settings: Settings) {
        let loaded = access::load(&settings);
        self.settings = settings;
        self.folders = loaded.folders;
        self.folders_said = None;
        if !self.this_run {
            self.pref = loaded.preference;
            self.port_text = loaded.preference.port.to_string();
            self.last_on = on_mode(loaded.preference.mode, self.last_on);
            self.remember = loaded.preference.mode != Mode::Off;
        }
        self.pending_warning = loaded.warning;
    }

    /// Measure every wait on `clock` (tests give a simulated one, before any agent connects).
    pub fn use_clock(&mut self, clock: Clock) {
        self.control = Control::on(clock.clone());
        self.control_on = None;
        self.clock = clock;
    }

    /// The folders an agent may use.
    pub fn folders(&self) -> &Folders {
        &self.folders
    }

    /// The person set the folders an agent may use, on the Settings page. They are kept whether or not the mode is remembered. When
    /// they cannot be saved they hold for this run, and [`Self::folders_said`] says why.
    pub fn set_folders(&mut self, folders: Folders) {
        self.folders_said = access::store_folders(&self.settings, &folders).err().map(|e| e.to_string());
        self.folders = folders;
    }

    /// Read the folders again: another window may have set them. A list that could not be saved stays.
    fn refresh_folders(&mut self) {
        if self.folders_said.is_none() {
            let loaded = access::load(&self.settings);
            if loaded.found {
                self.folders = loaded.folders;
            }
        }
    }

    /// Why an agent may not use the project open now, if it lies outside the folders.
    pub fn outside(&self) -> Option<&str> {
        self.outside.as_ref().map(|r| r.error.as_str())
    }

    /// Give `CadApp`'s channel's sender (screenshots are asked there).
    pub fn set_cad_channel(&mut self, tx: SyncSender<ControlRequest>) {
        self.cad_tx = Some(tx);
    }

    /// `--control PORT`: on, Change the drawing, on `port`, for this run only.
    pub fn control_flag(&mut self, port: u16) {
        self.pref = Preference { mode: Mode::Write, port };
        self.last_on = Mode::Write;
        self.this_run = true;
        self.port_text = port.to_string();
    }

    /// The port the listener runs on, once started.
    pub fn listen_port(&self) -> Option<u16> {
        self.listen_port
    }

    /// Whether access is on now.
    pub fn on(&self) -> bool {
        self.pref.mode != Mode::Off
    }

    /// What the ECAD Dev row's status says.
    pub fn listen(&self) -> Listen {
        match self.listen_port {
            Some(p) if self.bind_failed => Listen::InUse(p),
            Some(p) if self.on() => Listen::Listening(p),
            _ => Listen::Off,
        }
    }

    /// The status text: what listens (Settings ▸ Agent and `agentaccess` say it).
    pub fn status_text(&self) -> String {
        match self.listen() {
            Listen::Off => tr!("agent.off_nothing_listens").into(),
            Listen::InUse(p) => tr!("agent.port_p_is_in_use", p = p.to_string()),
            Listen::Listening(p) if self.this_run => tr!("agent.on_for_this_run_control_p", p = p.to_string()),
            Listen::Listening(p) => tr!("agent.listening_on_port_p", p = p.to_string()),
        }
    }

    /// The state the icon and the panel show.
    pub fn state(&self) -> AgentState {
        let stopped = match self.listen() {
            Listen::InUse(p) => Some(p),
            _ => None,
        };
        AgentState::of(self.on(), stopped, self.control.taken_back(), self.view.as_ref(), self.clock.now())
    }

    /// Whether the Agent tab is on the right rail by itself: while access is on, or a finished
    /// session's record is kept. Opened from the icon, it stays while it is open.
    pub fn tab_shown(&self) -> bool {
        self.on() || self.view.is_some()
    }

    fn status(&self) -> Status {
        Status { preference: self.pref, listening: matches!(self.listen(), Listen::Listening(_)), text: self.status_text(), this_run: self.this_run }
    }

    /// The person chose a mode (the switch, a card, or `agentaccess {mode}`). Saved, except under
    /// `--control`, where it holds for this run.
    pub fn set_mode(&mut self, mode: Mode) -> Result<(), AppError> {
        self.pref.mode = mode;
        self.last_on = on_mode(mode, self.last_on);
        if mode == Mode::Off {
            self.end_all_sessions();
        }
        if self.this_run {
            return Ok(());
        }
        self.store()
    }

    /// Turn Remember this choice on or off; the file is written again either way.
    pub fn set_remember(&mut self, on: bool) -> Result<(), AppError> {
        if self.this_run {
            return Err(AppError::refused("Set by --control for this run."));
        }
        self.remember = on;
        self.store()
    }

    /// Write the preference: the mode in effect when remembered, else Off. Under `--control` only
    /// the port is written, beside the mode the file already holds.
    fn store(&self) -> Result<(), AppError> {
        if self.this_run {
            let mut saved = access::load(&self.settings).preference;
            saved.port = self.pref.port;
            return access::store(&self.settings, &saved).map_err(AppError::from);
        }
        let saved = if self.remember { self.pref } else { Preference { mode: Mode::Off, ..self.pref } };
        access::store(&self.settings, &saved).map_err(AppError::from)
    }

    /// The person typed a port (applied on Enter or focus loss). Saved; used at the next start
    /// when the listener is already running on another port (under `--control`, at the next start
    /// without it).
    pub fn set_port_text(&mut self) -> Result<(), AppError> {
        let Some(port) = access::parse_port(&self.port_text) else {
            self.port_warning = true;
            self.port_text = self.pref.port.to_string();
            return Ok(());
        };
        self.port_warning = false;
        if port == self.pref.port {
            return Ok(());
        }
        self.pref.port = port;
        self.restart_note = self.listen_port.is_some_and(|p| p != port);
        self.store()
    }

    /// Access turned off (or stopped): every bridge session ends and control is the person's; the
    /// session shown is kept as a finished record until dismissed.
    fn end_all_sessions(&mut self) {
        for s in self.sessions.values_mut() {
            s.finished = true;
        }
        self.control.release();
        self.finish_view(None);
        self.undo_confirm = None;
    }

    /// The session shown finished (when it is `session`, or any when `None`): its record is kept,
    /// the hold, the refusal and the person's selection go.
    fn finish_view(&mut self, session: Option<&str>) {
        let now = (crate::shell::host::host().now_ms)();
        if let Some(v) = &mut self.view
            && v.live()
            && session.is_none_or(|s| s == v.session)
        {
            v.finished_ms = Some(now);
            v.held = None;
            v.refusal = None;
            v.selected = None;
            v.active_until = None;
        }
    }

    /// Start the listener the first time access is on. It keeps its port until the app exits, running nothing while
    /// access is off.
    fn ensure_listener(&mut self, ctx: &egui::Context) {
        if self.listener.is_some() || !self.on() {
            return;
        }
        let port = self.pref.port;
        let ctx = ctx.clone();
        self.listener = Some(channel::listen(port, move || ctx.request_repaint()));
        self.listen_port = Some(port);
    }

    /// Revoke the token file (the app is exiting), and answer the calls that never began: they changed nothing.
    pub fn shut_down(&mut self) {
        self.note_lately(true);
        let Some(port) = self.listen_port else { return };
        self.take_arrivals();
        let unbegun = self.waiting.drain(..).map(|w| w.req).filter(Request::begin);
        for req in unbegun.chain(self.forwarded.drain(..).map(|f| f.req)) {
            req.reply(channel::closed(port));
        }
        if let Some(l) = &self.listener {
            l.revoke();
        }
    }

    /// Take what arrived from the listener into the waiting queue (bounded).
    fn take_arrivals(&mut self) {
        let Some(rx) = self.listener.as_ref().map(|l| &l.requests) else { return };
        loop {
            match rx.try_recv() {
                Ok(req) => {
                    if self.waiting.len() >= MAX_WAITING {
                        if req.begin() {
                            req.reply(not_run("busy: too many waiting agent requests", ErrorKind::Busy));
                        }
                        continue;
                    }
                    self.waiting.push_back(Waiting { req, since: self.clock.now() });
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // Nothing listens: the port is taken, or the token file could not be written.
                    self.bind_failed = true;
                    break;
                }
            }
        }
    }

    /// Answer the screenshots that came back from `CadApp`.
    fn finish_forwarded(&mut self) {
        let mut i = 0;
        while i < self.forwarded.len() {
            let Some(f) = self.forwarded.get(i) else { break };
            match f.pending.try_reply() {
                None => i += 1,
                Some(v) => {
                    let f = self.forwarded.swap_remove(i);
                    f.req.reply(ecad_engine::agent::inline_screenshot(v));
                }
            }
        }
    }

    /// Sessions idle for [`SESSION_IDLE`] (on [`Agent::clock`]) are finished; the oldest finished
    /// ones are forgotten, never the one shown (its record still offers Undo session).
    fn expire_sessions(&mut self) {
        let now = self.clock.now();
        for s in self.sessions.values_mut() {
            s.finished |= now.saturating_duration_since(s.last_call) >= SESSION_IDLE;
        }
        if let Some(id) = self.view.as_ref().filter(|v| v.live()).map(|v| v.session.clone())
            && self.sessions.get(&id).is_some_and(|s| s.finished)
        {
            self.finish_view(Some(&id));
        }
        let shown = self.view.as_ref().map(|v| v.session.clone());
        while self.sessions.len() > MAX_SESSIONS {
            let oldest = self
                .sessions
                .iter()
                .filter(|(k, s)| s.finished && shown.as_deref() != Some(k.as_str()))
                .min_by_key(|(_, s)| s.last_call)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => {
                    self.sessions.remove(&k);
                }
                None => break,
            }
        }
    }

    /// Whether the session may write at all, or the refusal said instead of `WRITES_OFF` (Read only; without `--write` the
    /// gate's own text). Who has control is the project's to say, when the call writes.
    fn write_gate(&self, session: &str) -> (bool, Option<Refused>) {
        if self.pref.mode != Mode::Write {
            return (false, Some(Refused::new(ErrorKind::ReadOnly, crate::text::label(READ_ONLY))));
        }
        if let Some(why) = &self.outside {
            return (false, Some(why.clone()));
        }
        (self.sessions.get(session).is_some_and(|s| s.write), None)
    }

    /// Whether a call of `session` would change the project and is refused now for want of control: it is answered at once,
    /// whatever the person is doing.
    fn refused_at_once(&self, session: Option<&str>, method: &str, params: &Value) -> bool {
        let edits = || {
            let id = params.get("command").and_then(Value::as_str).and_then(ecad_canvas::find_command).map(|c| c.id);
            method == "ecad.execute" && id.is_some_and(|id| policy::edits(id, params.get("params")))
        };
        session.is_some_and(|s| self.control.agent_refusal(s).is_some()) && edits()
    }

    /// Other connected sessions than the one shown.
    fn others(&self, session: &str) -> usize {
        self.sessions.iter().filter(|(k, s)| k.as_str() != session && !s.finished && !s.disconnected).count()
    }

    /// Why `session` may not write now, apart from the person having taken back control (which has a state of its own):
    /// Read only, a server without `--write`, or another agent in control. `None` when it may write.
    fn writes_off(&self, session: &str) -> Option<String> {
        if self.pref.mode != Mode::Write {
            return Some(crate::text::label(READ_ONLY).into());
        }
        if let Some(why) = &self.outside {
            return Some(why.error.clone());
        }
        let s = self.sessions.get(session)?;
        if !s.write {
            return Some(policy::WRITES_OFF.to_string());
        }
        self.control.holder().filter(|h| h.session != session).map(|h| another_has_control(&h.name))
    }

    /// Work the shown session's Writes and its count of other readers out again (the
    /// preference, who has control or the sessions changed since).
    fn refresh_view(&mut self) {
        let Some(session) = self.view.as_ref().filter(|v| v.live()).map(|v| v.session.clone()) else { return };
        let off = self.writes_off(&session);
        let others = self.others(&session);
        if let Some(v) = &mut self.view {
            if v.writes_off != off {
                v.writes_off = off;
            }
            v.others = others;
        }
    }

    /// `session`'s own steps when they belong to the project open now (`serial`); `None` when the
    /// session is forgotten or its steps are another project's.
    pub(crate) fn owned_here(&self, session: &str, serial: u64) -> Option<OwnedSteps> {
        self.sessions.get(session).filter(|s| s.serial == serial).map(|s| s.owned.clone())
    }

    /// The live session to show when the one shown has ended: the one in control if it is live, else the newest.
    fn next_live(&self) -> Option<String> {
        let live = |s: &BridgeSession| !s.finished && !s.disconnected;
        if let Some(h) = self.control.holder().filter(|h| self.sessions.get(&h.session).is_some_and(live)) {
            return Some(h.session);
        }
        self.sessions.iter().filter(|(_, s)| live(s)).max_by_key(|(_, s)| s.since_ms).map(|(k, _)| k.clone())
    }
}

/// What `agentsession` reports for `agent` in `state`.
fn session_status(agent: &Agent, state: &AgentState) -> ecad_engine::agent::session::SessionStatus {
    use ecad_engine::agent::session::{SessionChange, SessionStatus};
    let Some(v) = &agent.view else {
        return SessionStatus { state: state.words(), taken_back: agent.control.taken_back(), ..SessionStatus::default() };
    };
    SessionStatus {
        state: state.words(),
        agent: Some(v.agent.clone()),
        since: Some(status::clock_short(v.since_ms)),
        live: v.live(),
        in_control: agent.control.holder().is_some_and(|h| h.session == v.session),
        taken_back: agent.control.taken_back(),
        writes: Some(v.writes_off.clone().unwrap_or_else(|| crate::text::label(agent.pref.mode.label()).to_string())),
        others: v.others,
        refusal: v.refusal.as_ref().map(Refusal::shown),
        steps: v.steps,
        changes: v
            .changes
            .iter()
            .filter(|c| c.elsewhere.is_none())
            .map(|c| SessionChange { seq: c.seq, label: c.label.clone(), page: c.page.clone(), undone: c.undone })
            .collect(),
    }
}

/// The key of what was last announced (egui's memory).
const ANNOUNCED: &str = "ecad.agent.announced";

/// What an announcement is keyed on: the state's kind (its short words, what a held write waits
/// for, and whether the record is finished), not the Now line, which names each new change.
fn announce_kind(state: &AgentState, v: &AgentView) -> String {
    let busy = match state {
        AgentState::Waiting { busy, .. } => busy.shown(),
        _ => String::new(),
    };
    format!("{}{busy}{}", state.short(), if v.live() { "" } else { " ·" })
}

/// The page `ops` touched first, when one names a page.
fn page_of(ops: &[ecad_model::Op]) -> Option<ecad_model::PageId> {
    use ecad_model::Op;
    ops.iter().find_map(|op| match op {
        Op::AddItem { item, .. } | Op::RemoveItem { item, .. } | Op::ModifyItem { after: item, .. } => Some(item.page),
        Op::LinkRepresentation { rep, .. } | Op::UnlinkRepresentation { rep, .. } | Op::ModifyRepresentation { after: rep, .. } => Some(rep.page),
        Op::AddRoute { route, .. } | Op::RemoveRoute { route, .. } | Op::ModifyRoute { after: route, .. } => Some(route.page),
        Op::AddPage { id, .. } | Op::ModifyPage { id, .. } => Some(*id),
        _ => None,
    })
}

fn ok(v: Value) -> Value {
    json!({"ok": true, "result": v})
}

/// What `control.methods` answers over ECAD's port.
fn methods() -> Value {
    json!([
        {"method": "ecad.hello", "params": "{session, name, write, client_version}", "description": "Start a bridge session."},
        {"method": "ecad.execute", "params": "{session, name, line, command, params, dry_run?}", "description": "One command through ECAD's gate; with dry_run, a generic command answers what it would record and records nothing."},
        {"method": "ecad.tool", "params": "{session, name, line, tool, arguments}", "description": "ecad_project, ecad_history, ecad_inspect, describe_command, save or hand_back."},
        {"method": "ecad.bye", "params": "{session}", "description": "End the bridge session."},
        {"method": "drawing.inspect", "params": "{entities?, limit?}", "description": "The active page's drawing."},
        {"method": "engine.commands", "params": "", "description": "Every command."},
        {"method": "ui.render", "params": "{width?, height?, fit?, window?, background?}", "description": "Render the active page (pngBase64)."},
        {"method": "ui.screenshot", "params": "", "description": "PNG of the window, inline."},
        {"method": "ping", "params": "", "description": "pong"},
        {"method": "control.methods", "params": "", "description": "This list."},
        {"method": "control.pending", "params": "", "description": "The reply to this connection's request that outlasted its wait."},
        {"method": "control.cancel", "params": "{id?}", "description": "Take back this connection's request that outlasted its wait, unless the window has begun it."},
    ])
}

/// A request's kind for the busy rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Answered at once.
    Read,
    /// Held while the person is busy.
    Write,
}

fn kind(method: &str, params: &Value) -> Kind {
    match method {
        "ecad.execute" => Kind::Write,
        "ecad.tool" if params.get("tool").and_then(Value::as_str).is_some_and(tools::is_write_tool) => Kind::Write,
        _ => Kind::Read,
    }
}

fn session_of(params: &Value) -> Option<String> {
    params.get("session").and_then(Value::as_str).filter(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_ascii_lowercase)
}

impl App {
    /// At the top of every frame before any input of the frame is handled: the author
    /// check, the preference's requests, the listener, and the agent requests that may be
    /// answered now.
    pub fn agent_frame(&mut self, ctx: &egui::Context) {
        self.agent_author_check();
        self.agent_share_control();
        self.agent_apply_request();
        self.agent_apply_session_request();
        if let Some(w) = self.agent.pending_warning.take() {
            self.cad.session.echo(w.to_string());
        }
        self.agent.ensure_listener(ctx);
        self.agent.take_arrivals();
        self.agent.finish_forwarded();
        self.agent.expire_sessions();
        self.agent_show_next_live();
        self.agent.refresh_view();
        self.agent_sync_status();
        self.agent_steps_after_change();
        let busy = self.agent_busy(ctx);
        let mut answered = 0usize;
        let mut kept: VecDeque<Waiting> = VecDeque::new();
        // Sessions with a request held this frame: their later requests keep their order.
        let mut blocked: Vec<String> = Vec::new();
        let mut held_by: Option<Busy> = None;
        while let Some(w) = self.agent.waiting.pop_front() {
            if answered >= MAX_AGENT_CALLS_PER_FRAME {
                kept.push_back(w);
                continue;
            }
            let session = session_of(&w.req.params);
            if session.as_ref().is_some_and(|s| blocked.contains(s)) {
                kept.push_back(w);
                continue;
            }
            let k = kind(&w.req.method, &w.req.params);
            if k == Kind::Write
                && self.agent.on()
                && let Some(said) = &busy
                && !self.agent.refused_at_once(session.as_deref(), &w.req.method, &w.req.params)
            {
                if self.agent.clock.since(w.since) < self.agent.hold {
                    if let Some(s) = session {
                        blocked.push(s);
                    }
                    held_by = Some(said.clone());
                    kept.push_back(w);
                    continue;
                }
                if w.req.begin() {
                    let why = held_refusal(said);
                    self.agent_refused(session.as_deref(), &why, RefusalKind::Busy(said.clone()));
                    w.req.reply(not_run(&why, ErrorKind::Busy));
                }
                answered += 1;
                continue;
            }
            if !w.req.begin() {
                // The client gave up on it and was told it did not run.
                continue;
            }
            let reply = self.agent_answer(w.req);
            match reply {
                Some((req, reply)) if k == Kind::Write => self.agent.unkept.push(Unkept { req, reply }),
                Some((req, v)) => req.reply(v),
                None => {}
            }
            answered += 1;
        }
        self.agent.waiting = kept;
        self.agent_reply_kept(ctx);
        if let Some(v) = &mut self.agent.view
            && v.live()
        {
            if v.held != held_by {
                v.held = held_by;
            }
            // A refusal that came from the person being busy leaves once they are not.
            if busy.is_none() && v.refusal.as_ref().is_some_and(|r| matches!(r.kind, RefusalKind::Busy(_))) {
                v.refusal = None;
            }
        }
        if !self.agent.waiting.is_empty() || !self.agent.forwarded.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        // Changing falls back to Connected when its spell runs out.
        let now = self.agent.clock.now();
        if let Some(until) = self.agent.view.as_ref().and_then(|v| v.active_until).filter(|t| *t > now) {
            ctx.request_repaint_after(until.saturating_duration_since(now));
        }
        // Control goes back to the person by itself.
        if let Some(left) = self.agent.control.runs_out_in() {
            ctx.request_repaint_after(left);
        }
        self.agent_sync_session();
        self.agent.note_lately(false);
        self.agent_announce(ctx);
    }

    /// Give the project open now the window's [`Control`], so that its commits ask it. `false`: it could not be reached (it is
    /// tried again), and no agent may write.
    fn agent_share_control(&mut self) -> bool {
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            if self.agent.control_on.take().is_some() {
                self.agent.control.another_project();
            }
            return false;
        };
        let serial = self.seen.project_serial;
        if self.agent.control_on == Some(serial) {
            return true;
        }
        self.agent_look_at_folders();
        let control = self.agent.control.clone();
        if p.configure(&mut self.cad.session, |p| p.caller.control = control).is_err() {
            return false;
        }
        if self.agent.control_on.replace(serial).is_some() {
            self.agent.control.another_project();
        }
        true
    }

    /// Send the replies of the calls whose changes are on the disk now. The frame does not wait for the others: they are looked
    /// at again in a moment.
    fn agent_reply_kept(&mut self, ctx: &egui::Context) {
        if self.agent.unkept.is_empty() {
            return;
        }
        let keeping = self.project.clone().map_or(Keeping::Kept, |p| p.keeping(&mut self.cad.session));
        let why = match keeping {
            Keeping::Coming => return ctx.request_repaint_after(LOOK_AGAIN),
            Keeping::Kept => None,
            Keeping::Nowhere(why) => Some(why),
        };
        for Unkept { req, mut reply } in std::mem::take(&mut self.agent.unkept) {
            if let Some(why) = &why {
                tools::say_not_kept(&mut reply, why);
            }
            req.reply(reply);
        }
    }

    /// The window is closing and has written what it could: the calls whose changes are kept get their replies. Another's is
    /// let go, so its client hears that the window closed and the change may be lost.
    pub(crate) fn agent_reply_last(&mut self) {
        let kept = self.project.clone().is_none_or(|p| p.keeping(&mut self.cad.session) == Keeping::Kept);
        for Unkept { req, reply } in std::mem::take(&mut self.agent.unkept) {
            if kept {
                req.reply(reply);
            }
        }
    }

    /// The frame invariant: the person is the author and no budget is set.
    fn agent_author_check(&mut self) {
        let Some(p) = self.project.clone() else { return };
        if !p.is_attached(&self.cad.session) {
            return;
        }
        let pending = self.agent.author_pending;
        match gate::author_is_user(&mut self.cad.session, &p) {
            Some(true) => {
                self.agent.author_pending = false;
                return;
            }
            // The project is busy just now: only a pending reset needs another try.
            None if !pending => return,
            Some(false) if !pending => self.agent.frame_fixes = self.agent.frame_fixes.saturating_add(1),
            None | Some(false) => {}
        }
        if gate::restore_user_retrying(&mut self.cad.session, &p) {
            self.agent.author_pending = false;
            if !pending {
                self.cad.session.echo(tr!("agent.agent_access_the_author_was_found").to_string());
            }
        } else {
            self.agent_reset_pending();
        }
    }

    /// The reset met a busy project: keep agent access on, refuse agent calls and try again at the
    /// top of every frame (never turn access off for the run).
    fn agent_reset_pending(&mut self) {
        if !self.agent.author_pending {
            self.cad.session.echo(crate::text::label(RESETTING_LOG).to_string());
        }
        self.agent.author_pending = true;
    }

    /// Apply what `agentaccess {mode?, port?}` asked for.
    fn agent_apply_request(&mut self) {
        let Some(p) = self.project.clone() else { return };
        if !p.is_attached(&self.cad.session) {
            return;
        }
        let Ok(Some(want)) = p.configure(&mut self.cad.session, |p| p.asks.agent_access_request.take()) else { return };
        if want.port != self.agent.pref.port {
            self.agent.port_text = want.port.to_string();
            if let Err(e) = self.agent.set_port_text() {
                self.cad.session.echo(tr!("agent.agent_access_the_port_could_not", e = e.to_string()));
            }
        }
        if want.mode != self.agent.pref.mode
            && let Err(e) = self.agent.set_mode(want.mode)
        {
            self.cad.session.echo(tr!("agent.agent_access_e", e = e.to_string()));
        }
    }

    /// Apply what `agentsession {do, from?}` asked for; a refusal is said in the command history.
    fn agent_apply_session_request(&mut self) {
        let Some(p) = self.project.clone() else { return };
        if !p.is_attached(&self.cad.session) {
            return;
        }
        let Ok(Some(want)) = p.configure(&mut self.cad.session, |p| p.asks.agent_session_request.take()) else { return };
        if let Err(e) = self.agent_session_do(want.what, want.from) {
            self.cad.session.echo(tr!("agent.agent_session_e", e = e.to_string()));
        }
    }

    /// A control of the panel: runs `agentsession` as the person, as typing it does,
    /// and applies it at once. With no project open the command cannot run (it needs one), so the
    /// control acts on the session directly.
    pub fn agent_run_session(&mut self, what: SessionDo, from: Option<u64>) {
        let open = self.project.as_ref().is_some_and(|p| p.is_attached(&self.cad.session));
        if !open {
            if let Err(e) = self.agent_session_do(what, from) {
                self.cad.session.echo(tr!("agent.agent_session_e", e = e.to_string()));
            }
            return;
        }
        let mut params = json!({"do": ecad_model::Word::word(what)});
        if let Some(seq) = from {
            params["from"] = json!(seq);
        }
        match self.cad.run("agentsession", params) {
            Ok(_) => self.agent_apply_session_request(),
            Err(e) => self.cad.session.echo(tr!("agent.agent_session_e", e = e.to_string())),
        }
    }

    /// Tell the project what `agentsession` reports (only when the project, the view or the state
    /// changed; compared in place, copied only when it changed).
    fn agent_sync_session(&mut self) {
        let Some(p) = self.project.clone() else { return };
        if !p.is_attached(&self.cad.session) {
            return;
        }
        let serial = self.seen.project_serial;
        let state = self.agent.state();
        let same = self.agent.synced.as_ref().is_some_and(|(n, s, v)| *n == serial && *s == state && v.as_ref() == self.agent.view.as_ref());
        if same {
            return;
        }
        let st = session_status(&self.agent, &state);
        if p.configure(&mut self.cad.session, |p| p.asks.agent_session_status = Some(st)).is_ok() {
            self.agent.synced = Some((serial, state, self.agent.view.clone()));
        }
    }

    /// The session shown has ended while another is still connected: show that one (the one in control,
    /// else the newest), so the state never reads Available while an agent is connected.
    fn agent_show_next_live(&mut self) {
        if self.agent.view.as_ref().is_some_and(AgentView::live) {
            return;
        }
        let Some(session) = self.agent.next_live() else { return };
        let Some(s) = self.agent.sessions.get(&session) else { return };
        let mut v = AgentView::new(&session, &s.name, s.since_ms);
        v.writes_off = self.agent.writes_off(&session);
        self.agent.view = Some(v);
        self.agent_refresh_others();
        self.agent_rows();
    }

    /// Tell the project what `agentaccess` reports (only when it changed).
    fn agent_sync_status(&mut self) {
        let Some(p) = self.project.clone() else { return };
        if !p.is_attached(&self.cad.session) {
            return;
        }
        let st = self.agent.status();
        let _ = p.configure(&mut self.cad.session, |p| {
            if p.asks.agent_access_status.as_ref() != Some(&st) {
                p.asks.agent_access_status = Some(st);
            }
        });
    }

    /// What the person is doing that holds an agent's write, or `None`.
    pub fn agent_busy(&self, ctx: &egui::Context) -> Option<Busy> {
        let s = &self.cad.session;
        if let Some(r) = s.running.as_ref().or(s.suspended.as_ref()) {
            return Some(Busy::Running(r.id.to_ascii_uppercase()));
        }
        if let Some(d) = self.open_agent_hold_dialog() {
            return Some(Busy::Dialog(d));
        }
        let dragging =
            ctx.input(|i| i.pointer.any_down() && i.pointer.interact_pos().is_some_and(|at| self.cad.canvas.rect.is_some_and(|r| r.contains(at))));
        if dragging {
            return Some(Busy::Dragging);
        }
        if !self.command.text.trim().is_empty() || !self.cad.cmd.buffer.trim().is_empty() {
            return Some(Busy::Typing);
        }
        ecad_widgets::table::cell_being_edited(ctx).then_some(Busy::Cell)
    }

    /// The app dialog that is open, if any.
    fn open_agent_hold_dialog(&self) -> Option<Dialog> {
        if let Some(d) = &self.files.dialog {
            use crate::shell::app::DialogKind;
            return Some(match d.kind {
                DialogKind::Open | DialogKind::FindProject | DialogKind::OpenOwnSettings => Dialog::Open,
                DialogKind::SaveAs | DialogKind::SaveOwnSettings => Dialog::SaveAs,
            });
        }
        if self.files.held.is_some() || self.cad.closing.is_some() {
            return Some(Dialog::CloseLosingWork);
        }
        let open = [
            (self.dialogs.merge.is_some(), Dialog::Merge),
            (self.dialogs.renumber.is_some(), Dialog::Renumber),
            (self.dialogs.take_off.is_some(), Dialog::TakeNumbersOff),
            (self.dialogs.import_list.is_some(), Dialog::ImportList),
            (self.dialogs.release.is_some(), Dialog::Release),
            (self.dialogs.project_props.is_some(), Dialog::ProjectProperties),
            (self.dialogs.name_box.is_some(), Dialog::PageName),
            (self.dialogs.new_page.is_some(), Dialog::NewPage),
            (self.dialogs.issue_prompt.is_some(), Dialog::IssueRevision),
            (self.agent.undo_confirm.is_some(), Dialog::UndoAgentSession),
            (self.shell.panels.from_3d.questions.is_some(), Dialog::UpdateFrom3d),
            (self.shell.panels.delete.is_some(), Dialog::DeleteEnclosure),
        ];
        open.into_iter().find_map(|(is, d)| is.then_some(d))
    }

    /// Look again whether an agent may use the project open now.
    pub(crate) fn agent_look_at_folders(&mut self) {
        self.agent.refresh_folders();
        let project = self.project.clone().filter(|p| p.is_attached(&self.cad.session));
        self.agent.outside = folders::check_project(&[&self.agent.folders], &mut self.cad.session, project.as_ref()).err();
    }

    /// Answer one begun request. Returns the request and its reply, or `None` when it was
    /// forwarded to `CadApp` (answered later).
    fn agent_answer(&mut self, req: Request) -> Option<(Request, Value)> {
        let method = req.method.clone();
        let params = req.params.clone();
        if !self.agent.on() {
            return Some((req, not_run(ACCESS_OFF, ErrorKind::NotAllowed)));
        }
        if self.agent.author_pending && matches!(method.as_str(), "ecad.execute" | "ecad.tool") {
            return Some((req, not_run(RESETTING, ErrorKind::Busy)));
        }
        self.agent_look_at_folders();
        // A project outside the folders is neither changed nor shown.
        if !matches!(method.as_str(), "ecad.hello" | "ecad.bye" | "control.methods")
            && (matches!(method.as_str(), "ecad.execute" | "ecad.tool") || bridge::ALLOWED_METHODS.contains(&method.as_str()))
            && let Some(why) = self.agent.outside.clone()
        {
            self.agent_refused(session_of(&params).as_deref(), &why.error, RefusalKind::Other);
            return Some((req, not_run(&why.error, why.kind)));
        }
        let v = match method.as_str() {
            "ecad.hello" => self.agent_hello(&params),
            "ecad.execute" | "ecad.tool" => self.agent_call(&method, &params),
            "ecad.bye" => self.agent_bye(&params),
            "control.methods" => ok(methods()),
            m if bridge::ALLOWED_METHODS.contains(&m) => {
                if matches!(m, "ui.render" | "ui.screenshot") && params.get("path").is_some_and(|v| !v.is_null()) {
                    not_run("not offered over ECAD's port: the image comes back in the reply; agents cannot write files", ErrorKind::NotAllowed)
                } else if m == "ui.screenshot" && !self.agent.folders.open() && self.home_shown() {
                    // Home lists projects wherever they lie.
                    not_run(HOME_SHOWN, ErrorKind::NotAllowed)
                } else if m == "ui.screenshot" {
                    return self.agent_screenshot(req);
                } else {
                    let folders = self.agent.folders.clone();
                    match folders::confined(&[&folders], None, || drawing::read(&mut self.cad.session, m, &params)) {
                        Ok(v) => ok(v),
                        Err(e) => failed(&e.to_string(), e.kind()),
                    }
                }
            }
            other => not_run(&bridge::not_offered(other), ErrorKind::NotAllowed),
        };
        Some((req, v))
    }

    /// Ask `CadApp` for a screenshot: it takes one after a frame is shown. A page or a preview drawn from the reports
    /// shows them as the project is now first: an agent has no next frame to see them follow in.
    fn agent_screenshot(&mut self, req: Request) -> Option<(Request, Value)> {
        let previewed = self.dialogs.preview.as_ref().filter(|v| v.revision.is_none()).map(|v| v.page);
        if let Some(p) = self.project.clone() {
            let _ = p.read(&mut self.cad.session, |p, _| {
                if previewed.is_some_and(|page| p.page_behind(page)) {
                    p.reports();
                }
            });
            p.follow_reports(&mut self.cad.session, true);
        }
        if let Some(v) = &mut self.dialogs.preview {
            v.at_once = true;
        }
        let Some(tx) = &self.agent.cad_tx else { return Some((req, not_run("the window cannot answer this just now", ErrorKind::Failed))) };
        let (fwd, pending) = ControlRequest::new("ui.screenshot", json!({}));
        match tx.try_send(fwd) {
            Ok(()) => {
                self.agent.forwarded.push(Forwarded { req, pending });
                None
            }
            Err(_) => Some((req, not_run("busy: too many queued requests", ErrorKind::Busy))),
        }
    }

    /// `ecad.hello {session, name, write, client_version}`.
    fn agent_hello(&mut self, params: &Value) -> Value {
        let Some(session) = session_of(params) else { return not_run("`session` must be 16 hex digits", ErrorKind::NeedsValue) };
        let given = params.get("name").and_then(Value::as_str).unwrap_or("");
        if given.len() > MAX_NAME_BYTES {
            return not_run("the agent name is too long", ErrorKind::NeedsValue);
        }
        let name = agent_name(given);
        let write = params.get("write").and_then(Value::as_bool).unwrap_or(false);
        let now = self.agent.clock.now();
        let wall = (crate::shell::host::host().now_ms)();
        let serial = self.seen.project_serial;
        let known = self.agent.sessions.get(&session).map(|s| (s.disconnected, s.name.clone()));
        match known {
            Some((true, _)) => return not_run(DISCONNECTED, ErrorKind::NotAllowed),
            Some((false, n)) if n != name => return not_run("this session said hello with another name", ErrorKind::NotAllowed),
            Some(_) => {
                if let Some(s) = self.agent.sessions.get_mut(&session) {
                    // One still connected only asks who has control; one that comes back reads the project again.
                    if s.finished {
                        self.agent.control.up_to_date(&session);
                    }
                    s.write = write;
                    s.finished = false;
                    s.last_call = now;
                }
            }
            None => {
                self.agent.sessions.insert(
                    session.clone(),
                    BridgeSession {
                        name: name.clone(),
                        write,
                        owned: OwnedSteps::default(),
                        last_call: now,
                        line: 0,
                        line_used: 0,
                        disconnected: false,
                        finished: false,
                        since_ms: wall,
                        serial,
                        visit: lately::Kept::default(),
                    },
                );
            }
        }
        // Whether its next write would be accepted. Saying hello takes no control.
        let why = match self.agent.write_gate(&session) {
            (true, _) => self.agent.control.agent_refusal(&session).map(|r| r.error),
            (false, why) => Some(why.map_or_else(|| policy::WRITES_OFF.to_string(), |r| r.error)),
        };
        // Of a project outside the folders, not even its name.
        let (project, file) = if self.agent.outside.is_none() { self.agent_project_facts() } else { Default::default() };
        self.agent.visited(&session, &project, 0);
        // The panel shows the session in control, else the newest.
        let replace = match &self.agent.view {
            None => true,
            Some(v) => v.session != session && (!v.live() || self.agent.control.holder().is_none_or(|h| h.session != v.session)),
        };
        if replace {
            self.agent.view = Some(AgentView::new(&session, &name, wall));
        }
        let off = self.agent.writes_off(&session);
        if let Some(v) = &mut self.agent.view
            && v.session == session
        {
            v.finished_ms = None;
            v.writes_off = off;
        }
        self.agent_refresh_others();
        if replace {
            self.agent_rows();
        }
        ok(json!({
            "writes": why.is_none(),
            "why": why,
            "project": {"name": project, "file": file},
            "folders": self.agent.folders.json(),
            "control": self.agent.control.seen_by(&session),
            "app_version": env!("CARGO_PKG_VERSION"),
        }))
    }

    fn agent_refresh_others(&mut self) {
        if let Some(session) = self.agent.view.as_ref().map(|v| v.session.clone()) {
            let n = self.agent.others(&session);
            if let Some(v) = &mut self.agent.view {
                v.others = n;
            }
        }
    }

    fn agent_project_facts(&mut self) -> (String, Option<String>) {
        let Some(p) = self.project.clone() else { return (String::new(), None) };
        p.read(&mut self.cad.session, |p, _| (p.name.clone(), p.file_status().path.clone())).unwrap_or_default()
    }

    /// `ecad.bye {session}`.
    fn agent_bye(&mut self, params: &Value) -> Value {
        let Some(session) = session_of(params) else { return ok(json!({})) };
        if let Some(s) = self.agent.sessions.get_mut(&session) {
            s.finished = true;
        }
        self.agent_left(&session);
        ok(json!({}))
    }

    /// `session` is not connected any more: it has no control, and what the person took back ends with the last agent.
    fn agent_left(&mut self, session: &str) {
        self.agent.control.hand_back(session);
        self.agent.finish_view(Some(session));
        self.agent_show_next_live();
        if !self.agent.sessions.values().any(|s| !s.finished && !s.disconnected) {
            self.agent.control.release();
        }
        self.agent_refresh_others();
    }

    /// The session's checks for `ecad.execute` and `ecad.tool`: known, same name, not
    /// disconnected, not finished. `Err` is the reply. A finished session (idle, or access was
    /// turned off and on) is asked to say hello again, which the bridge does and then sends the
    /// call once more, so the window shows it connected again before anything is written.
    fn agent_session_check(&mut self, params: &Value) -> Result<(String, String), Value> {
        let Some(session) = session_of(params) else { return Err(not_run("`session` must be 16 hex digits", ErrorKind::NeedsValue)) };
        let Some(s) = self.agent.sessions.get_mut(&session) else { return Err(not_run(bridge::SAY_HELLO, ErrorKind::not_found("session"))) };
        if s.disconnected {
            return Err(not_run(DISCONNECTED, ErrorKind::NotAllowed));
        }
        if s.finished {
            return Err(not_run(bridge::SAY_HELLO, ErrorKind::not_found("session")));
        }
        let given = params.get("name").and_then(Value::as_str).unwrap_or("");
        if given.len() > MAX_NAME_BYTES || agent_name(given) != s.name {
            return Err(not_run("this call's agent name is not the one this session said hello with", ErrorKind::NotAllowed));
        }
        let Some(line) = params.get("line").and_then(Value::as_u64) else {
            return Err(not_run("`line` must be a whole number (the request line's counter)", ErrorKind::NeedsValue));
        };
        s.last_call = self.agent.clock.now();
        // Steps of another project than the one open now are not this project's to show or undo.
        if s.serial != self.seen.project_serial {
            s.serial = self.seen.project_serial;
            s.owned = OwnedSteps::default();
        }
        if line != s.line {
            s.line = line;
            s.line_used = 0;
        }
        Ok((session, s.name.clone()))
    }

    /// `ecad.execute` and `ecad.tool` through the gate, as the agent, for this call only.
    fn agent_call(&mut self, method: &str, params: &Value) -> Value {
        if method == "ecad.execute" && !params.get("command").is_some_and(Value::is_string) {
            return not_run("`command` must be a command name (text)", ErrorKind::NeedsValue);
        }
        if method == "ecad.tool" && !params.get("tool").is_some_and(Value::is_string) {
            return not_run("`tool` must be a tool name (text)", ErrorKind::NeedsValue);
        }
        let (session, name) = match self.agent_session_check(params) {
            Ok(x) => x,
            Err(v) => return v,
        };
        let Some(p) = self.project.clone() else { return failed("no ECAD project is open", ErrorKind::not_found("project")) };
        if !self.agent_share_control() {
            return not_run(ecad_engine::agent::UNREADABLE, ErrorKind::Busy);
        }
        let wrote_before = self.agent.control.last_writer();
        let (write, refusal) = self.agent.write_gate(&session);
        let Some(bs) = self.agent.sessions.get_mut(&session) else { return not_run(bridge::SAY_HELLO, ErrorKind::not_found("session")) };
        let mut line_used = bs.line_used;
        let mut owned = std::mem::take(&mut bs.owned);
        let folders = self.agent.folders.clone();
        let tool = (method == "ecad.tool").then(|| params.get("tool").and_then(Value::as_str).unwrap_or("").to_string());
        let args = params.get("arguments").cloned().unwrap_or(Value::Null);
        let before = owned.len();
        let mut run = |s: &mut ecad_canvas::Session| {
            let call =
                Call { session: &session, name: &name, write, refusal: refusal.as_ref(), line_transactions: &mut line_used, owned: Some(&mut owned) };
            match &tool {
                Some(t) if !matches!(t.as_str(), "ecad_connection" | "screenshot") && tools::is_ecad_tool(t) => {
                    let mut host = tools::Host { session: s, project: &p, call, agent: &name };
                    match tools::call(&mut host, t, &args) {
                        Ok(v) => Ok(v),
                        Err(m) => Ok(json!({"protocolError": Refused::from(m).json()})),
                    }
                }
                Some(t) => Ok(json!({"protocolError": Refused::new(ErrorKind::not_found("tool"), ecad_engine::agent::not_offered(t)).json()})),
                None => {
                    let mut call = call;
                    gate::execute(s, &p, &mut call, params)
                }
            }
        };
        let scoped = gate::as_agent(&mut self.cad.session, &p, &name, |s| folders::confined(&[&folders], None, || run(s)));
        let changes = owned.len().saturating_sub(before);
        if let Some(bs) = self.agent.sessions.get_mut(&session) {
            bs.line_used = line_used;
            bs.owned = owned;
        }
        let project = self.agent_project_facts().0;
        self.agent.visited(&session, &project, changes);
        if self.agent.control.last_writer().as_deref() == Some(session.as_str()) && wrote_before.as_deref() != Some(session.as_str()) {
            self.agent_control_passed(wrote_before.as_deref(), &session);
        }
        let r = match scoped {
            Err(e) => Err(e),
            Ok(sc) => {
                if !sc.restored {
                    self.agent_reset_pending();
                }
                sc.result.unwrap_or_else(|| Err(gate::caught()))
            }
        };
        let what = tool.clone().unwrap_or_else(|| params.get("command").and_then(Value::as_str).unwrap_or("").to_ascii_uppercase());
        match r {
            Ok(v) => {
                let refused_tool = v.get("isError").and_then(Value::as_bool) == Some(true);
                if refused_tool {
                    let text = v.pointer("/content/0/text").and_then(Value::as_str).unwrap_or("refused").to_string();
                    self.agent_refused(Some(&session), &text, RefusalKind::Other);
                    self.agent_echo(&name, &what, None, Some(&text));
                } else {
                    let last = v.get("ecadTransactions").and_then(Value::as_array).and_then(|a| a.last()).cloned();
                    self.agent_accepted(&session, last.as_ref());
                    self.agent_echo(&name, &what, last.as_ref(), None);
                }
                ok(v)
            }
            Err(e) => {
                self.agent_refused(Some(&session), &e.to_string(), RefusalKind::Other);
                self.agent_echo(&name, &what, None, Some(&e.to_string()));
                failed(&e.to_string(), e.kind())
            }
        }
    }

    /// `new` wrote, and has control: the panel shows it, with a line when another agent (`old`) wrote before it, which the
    /// command history says too.
    fn agent_control_passed(&mut self, old: Option<&str>, new: &str) {
        let name = |s: &str| self.agent.sessions.get(s).map_or_else(|| s.to_string(), |b| b.name.clone());
        let to = name(new);
        let note = old.map(|old| tr!("agent.control.passed_from_to", from = name(old), to = to.clone()));
        let since = self.agent.sessions.get(new).map_or(0, |b| b.since_ms);
        if self.agent.view.as_ref().is_none_or(|v| v.session != new) {
            self.agent.view = Some(AgentView::new(new, &to, since));
            self.agent_rows();
        }
        if let Some(v) = &mut self.agent.view {
            v.role_note.clone_from(&note);
        }
        self.agent_refresh_others();
        if let Some(note) = note {
            self.cad.session.echo(note);
        }
    }

    /// One command-history line per agent call.
    fn agent_echo(&mut self, name: &str, what: &str, last: Option<&Value>, refused: Option<&str>) {
        let line = match (last, refused) {
            (_, Some(e)) => tr!(
                "agent.agent_name_what_refused_e",
                name = name.to_string(),
                what = what.to_string(),
                e = (e.lines().next().unwrap_or("")).to_string()
            ),
            (Some(t), None) => tr!(
                "agent.agent_name_what_seq_label",
                name = name.to_string(),
                what = what.to_string(),
                seq = (t.get("seq").and_then(Value::as_u64).unwrap_or(0)).to_string(),
                label = (t.get("label").and_then(Value::as_str).unwrap_or("")).to_string()
            ),
            (None, None) => tr!("agent.agent_name_what", name = name.to_string(), what = what.to_string()),
        };
        self.cad.session.echo(line);
    }

    /// An agent call was accepted: the refusal clears; a call that recorded something starts the
    /// Changing spell and reads the rows again.
    fn agent_accepted(&mut self, session: &str, last: Option<&Value>) {
        let now = self.agent.clock.now();
        let wall = (crate::shell::host::host().now_ms)();
        let Some(v) = self.agent.view.as_mut().filter(|v| v.session == session) else { return };
        v.refusal = None;
        v.last_call_ms = Some(wall);
        if last.is_some() {
            v.active_until = Some(now + status::ACTIVE_FOR);
            self.agent_rows();
        }
    }

    /// An agent call was refused: the current refusal and a row of the list.
    fn agent_refused(&mut self, session: Option<&str>, why: &str, kind: RefusalKind) {
        let wall = (crate::shell::host::host().now_ms)();
        if let Some(v) = &mut self.agent.view
            && session.is_some_and(|s| s == v.session)
        {
            v.refuse(kind, why, wall);
        }
    }

    /// Read the view's Changes rows and step count again from the ledger: the session's own
    /// transactions (at most [`status::MAX_LISTED`]), newest first, each with its page and whether
    /// it is undone; the session's changes on another branch as one row.
    pub(crate) fn agent_rows(&mut self) {
        let Some(session) = self.agent.view.as_ref().map(|v| v.session.clone()) else { return };
        let Some(p) = self.project.clone() else { return };
        // Only steps recorded in the project open now: another project's are not on any of its
        // branches.
        let serial = self.seen.project_serial;
        let owned = self.agent.owned_here(&session, serial).unwrap_or_default();
        let read = p.read(&mut self.cad.session, |p, _| {
            let stack: std::collections::BTreeSet<ecad_model::TxId> = p.ledger.undo_stack().iter().map(|(_, id)| *id).collect();
            let log = p.ledger.log();
            let doc = p.ledger.document();
            let on_log = log.iter().filter(|t| owned.contains(&t.id)).count();
            let mut changes: Vec<Change> = log
                .iter()
                .rev()
                .filter(|t| owned.contains(&t.id))
                .take(status::MAX_LISTED)
                .map(|t| {
                    let page_id = page_of(&t.ops).filter(|pg| doc.pages().contains_key(pg));
                    Change {
                        seq: t.seq,
                        label: t.label.to_string(),
                        time_ms: t.time_ms,
                        page_id,
                        page: page_id.map(|pg| ecad_model::document::book::page_number(doc, pg)),
                        undone: !stack.contains(&t.id),
                        elsewhere: None,
                    }
                })
                .collect();
            let elsewhere = owned.len().saturating_sub(on_log);
            if elsewhere > 0 {
                changes.push(Change {
                    seq: 0,
                    label: tr!("agent.n_changes_on_another_branch", n = elsewhere.to_string()),
                    time_ms: None,
                    page_id: None,
                    page: None,
                    undone: false,
                    elsewhere: Some(String::new()),
                });
            }
            let steps = changes.iter().filter(|c| !c.undone && c.elsewhere.is_none()).count();
            (changes, steps)
        });
        let Ok((changes, steps)) = read else { return };
        if let Some(v) = &mut self.agent.view {
            v.changes = changes;
            v.steps = steps;
            if v.selected.is_some_and(|s| !v.changes.iter().any(|c| c.seq == s)) {
                v.selected = None;
            }
        }
    }

    /// The view's update map: its rows are read again only after an undo, redo or branch switch
    /// by anyone; a person's ordinary edit changes nothing in it.
    fn agent_steps_after_change(&mut self) {
        if self.agent.view.is_none() {
            return;
        }
        let Some(p) = self.project.clone() else { return };
        let seen = self.agent.seen_log.clone();
        let serial = self.seen.project_serial;
        let Ok((now, step_changed)) = p.read(&mut self.cad.session, |p, _| {
            let log = p.ledger.log();
            let now = (serial, ecad_engine::history::current(p).hex(), log.len());
            let changed = match &seen {
                Some((s, b, n)) if *s == now.0 && *b == now.1 => {
                    log.get(*n..).is_some_and(|new| new.iter().any(|t| !matches!(t.kind, ecad_model::TxKind::Edit | ecad_model::TxKind::Restore)))
                }
                _ => true,
            };
            (now, changed)
        }) else {
            return;
        };
        if seen.as_ref() == Some(&now) {
            return;
        }
        self.agent.seen_log = Some(now);
        if step_changed {
            self.agent_rows();
        }
    }

    /// The record of the session shown, for the UI; `None` when no agent was shown.
    pub fn agent_view(&self) -> Option<&AgentView> {
        self.agent.view.as_ref()
    }

    /// The person's control of the session shown (`agentsession {do}` and the panel).
    /// `from`: with Undo, undo back to and including that change.
    ///
    /// # Errors
    /// Nothing to act on, or `from` not one of this session's changes in effect on the branch shown;
    /// in words.
    pub fn agent_session_do(&mut self, what: SessionDo, from: Option<u64>) -> Result<(), AppError> {
        let live = self.agent.view.as_ref().is_some_and(AgentView::live);
        match what {
            // What was taken back is given again also after the agent has gone.
            SessionDo::GoOn if self.agent.control.taken_back() => {
                self.agent.control.go_on(self.cad.session.running.is_some());
                self.agent_dismiss_refusal();
            }
            SessionDo::TakeBack | SessionDo::GoOn | SessionDo::Disconnect if !live => {
                return Err(AppError::refused(crate::text::label(ecad_engine::agent::session::NO_AGENT)));
            }
            SessionDo::TakeBack => self.agent.control.take_back(),
            SessionDo::GoOn => {}
            SessionDo::Disconnect => {
                let Some(session) = self.agent.view.as_ref().map(|v| v.session.clone()) else { return Ok(()) };
                if let Some(s) = self.agent.sessions.get_mut(&session) {
                    s.disconnected = true;
                    s.finished = true;
                }
                self.agent_left(&session);
            }
            SessionDo::Dismiss => {
                if live {
                    return Err(AppError::refused(crate::text::label(ecad_engine::agent::session::STILL_CONNECTED)));
                }
                if self.agent.view.take().is_none() {
                    return Err(AppError::refused(crate::text::label(ecad_engine::agent::session::NOTHING_TO_DISMISS)));
                }
            }
            SessionDo::Undo => {
                if self.agent.view.is_none() {
                    return Err(AppError::refused(crate::text::label(ecad_engine::agent::session::NO_SESSION)));
                }
                if self.cad.session.running.is_some() {
                    return Err(AppError::refused(crate::text::label(status::FINISH_FIRST)));
                }
                if let Some(seq) = from {
                    let found = self.agent.view.as_ref().and_then(|v| v.changes.iter().find(|c| c.seq == seq && c.elsewhere.is_none()).cloned());
                    match found {
                        None => {
                            return Err(AppError::refused(tr!("agent.seq_is_not_a_change_of", seq = seq.to_string())));
                        }
                        Some(c) if c.undone => return Err(AppError::refused(tr!("agent.seq_is_already_undone", seq = seq.to_string()))),
                        Some(_) => {}
                    }
                }
                // The undo is the person's: the agent waits until they let it go on.
                if self.agent.control.holder().is_some() {
                    self.agent.control.take_back();
                }
                self.agent_undo_session(from);
            }
        }
        Ok(())
    }

    /// The person's key and button: take control back from the agent, or let it go on.
    pub fn agent_control_toggle(&mut self) {
        self.agent_run_session(if self.agent.control.taken_back() { SessionDo::GoOn } else { SessionDo::TakeBack }, None);
    }

    /// Dismiss the current refusal (the panel's ×; view state only).
    pub fn agent_dismiss_refusal(&mut self) {
        if let Some(v) = &mut self.agent.view {
            v.refusal = None;
        }
    }

    /// Select change `seq` in the Changes list; `None`, or the newest while live, follows the newest
    /// again.
    pub fn agent_select(&mut self, seq: Option<u64>) {
        if let Some(v) = &mut self.agent.view {
            let newest = v.newest().map(|c| c.seq);
            v.selected = match seq {
                Some(s) if v.live() && newest == Some(s) => None,
                other => other,
            };
        }
    }

    /// Say a change of the agent's state once, politely: the Now line when the state's kind
    /// changes (never once per write while Changing), or a refusal when it arrives. The panel's
    /// live region says it while the panel is open, else the icon's.
    fn agent_announce(&mut self, ctx: &egui::Context) {
        if let Some(words) = self.agent.say.take() {
            ecad_widgets::live::announce(ctx, &words);
        }
        let state = self.agent.state();
        let now = self.agent.view.as_ref().map(|v| (announce_kind(&state, v), v.refusal.clone()));
        let id = egui::Id::unique(ANNOUNCED);
        let said = ctx.data(|d| d.get_temp::<Option<(String, Option<Refusal>)>>(id));
        if said.as_ref() == Some(&now) {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(id, now.clone()));
        let (Some(said), Some((kind, refusal)), Some(v)) = (said, now, self.agent.view.as_ref()) else { return };
        let (old_kind, old_refusal) = said.map_or((None, None), |(k, r)| (Some(k), r));
        let text = match refusal.filter(|r| old_refusal.as_ref() != Some(r)) {
            Some(r) => r.shown(),
            None if old_kind.as_deref() != Some(kind.as_str()) => panel::now_line(&state, v),
            None => return,
        };
        ecad_widgets::live::announce(ctx, &text);
    }

    /// A card of Settings ▸ Agent: runs `agentaccess {"mode": …}` as the person, as typing
    /// it does, and applies it at once. With no project open the command cannot run (it needs
    /// one), so the card sets the mode directly.
    pub fn agent_run_access(&mut self, mode: Mode) {
        let open = self.project.as_ref().is_some_and(|p| p.is_attached(&self.cad.session));
        if !open {
            return self.agent_set_mode(mode);
        }
        match self.cad.run("agentaccess", json!({"mode": mode.word()})) {
            Ok(_) => self.agent_apply_request(),
            Err(e) => self.cad.session.echo(tr!("agent.agent_access_e", e = e.to_string())),
        }
    }

    /// Remember this choice was turned on or off.
    pub fn agent_set_remember(&mut self, on: bool) {
        if let Err(e) = self.agent.set_remember(on) {
            self.cad.session.echo(tr!("agent.agent_access_e", e = e.to_string()));
        }
    }

    /// The person chose a mode with no project open.
    pub fn agent_set_mode(&mut self, mode: Mode) {
        if let Err(e) = self.agent.set_mode(mode) {
            self.cad.session.echo(tr!("agent.agent_access_e", e = e.to_string()));
        }
    }

    /// The port field of Settings ▸ Agent was applied (Enter or focus loss).
    pub fn agent_run_port(&mut self) {
        if let Err(e) = self.agent.set_port_text() {
            self.cad.session.echo(tr!("agent.agent_access_the_port_could_not", e = e.to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_that_may_change_the_project_are_held() {
        assert_eq!(kind("ecad.execute", &json!({})), Kind::Write);
        assert_eq!(kind("ecad.tool", &json!({"tool": "save"})), Kind::Write);
        assert_eq!(kind("ecad.tool", &json!({"tool": "ecad_project"})), Kind::Read);
        assert_eq!(kind("ui.render", &json!({})), Kind::Read);
        assert_eq!(session_of(&json!({"session": "00112233AABBCCDD"})).as_deref(), Some("00112233aabbccdd"));
        assert_eq!(session_of(&json!({"session": "xyz"})), None);
    }
}
