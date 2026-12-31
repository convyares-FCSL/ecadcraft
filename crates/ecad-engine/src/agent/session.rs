//! `agentsession`: the person's controls of the agent session the ECAD window shows.
//!
//! # Semantics
//! - No fields reads the session as the window last reported it ([`SessionStatus`], in
//!   `agent_session_status` of [`Project::asks`]): its state, agent, since, writes, others, the
//!   current refusal and its Changes rows.
//! - `{"do": "take_back"|"go_on"|"disconnect"|"dismiss"}` acts on it; `{"do": "undo"}` is Undo
//!   session; `{"do": "undo", "from": 57}` undoes back to and including change 57. The command
//!   asks the window (`agent_session_request`), which applies it at the top of the next frame;
//!   the undo itself is the person's ordinary undos.
//! - The person only: agents are refused it in every form, its read included (`policy`'s
//!   never-list), as for `agentaccess`.
//!
//! - A request the window would refuse on the session as last reported (Take back control, Let it go on or
//!   Disconnect with no agent connected, Dismiss while connected or with nothing kept, Undo with
//!   no session, `from` not one of its changes or already undone) is refused here in the same
//!   words ([`refusal`]); the window checks again when it applies it.
//!
//! Excluded: drawing.

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::Said;
use ecad_electrical::commands::run::{Reply, Request};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed};
use crate::project::Project;

/// What the person does to the session shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionDo {
    /// Take back control: agents' writes are refused until [`SessionDo::GoOn`].
    TakeBack,
    /// Let the agent go on.
    GoOn,
    /// End the session; its record is kept until Dismiss.
    Disconnect,
    /// Clear a finished session's record.
    Dismiss,
    /// Undo session, or back to a change (`from`).
    Undo,
}

impl SessionDo {
    pub const ALL: [SessionDo; 5] = [SessionDo::TakeBack, SessionDo::GoOn, SessionDo::Disconnect, SessionDo::Dismiss, SessionDo::Undo];
}

impl ecad_model::Word for SessionDo {
    const ALL: &'static [SessionDo] = &SessionDo::ALL;
    const WORDS: &'static [&'static str] = &["take_back", "go_on", "disconnect", "dismiss", "undo"];

    fn word(self) -> &'static str {
        match self {
            SessionDo::TakeBack => "take_back",
            SessionDo::GoOn => "go_on",
            SessionDo::Disconnect => "disconnect",
            SessionDo::Dismiss => "dismiss",
            SessionDo::Undo => "undo",
        }
    }

    fn parse(text: &str) -> Option<SessionDo> {
        let t = text.trim();
        SessionDo::ALL.into_iter().find(|d| ecad_model::Word::word(*d).eq_ignore_ascii_case(t))
    }
}

impl ecad_electrical::commands::input::Words for SessionDo {
    const WORDS: &'static [&'static str] = &["take_back", "go_on", "disconnect", "dismiss", "undo"];

    fn read(text: &str) -> Option<SessionDo> {
        <SessionDo as ecad_model::Word>::parse(text)
    }
}

/// What the person asked of the session (applied by the window).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionRequest {
    pub what: SessionDo,
    /// With Undo: back to and including this change.
    pub from: Option<u64>,
}

/// One change of the session, as `agentsession` reports it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionChange {
    /// Its sequence number.
    pub seq: u64,
    /// Its label (`Wire W12`).
    pub label: String,
    /// The page number it touched, if any.
    pub page: Option<String>,
    /// Taken back.
    pub undone: bool,
}

/// The session shown, as the window reports it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionStatus {
    /// The state in words (`claude-code connected, waiting`, `Agent access available`).
    pub state: String,
    /// The agent's name, when a session is shown.
    pub agent: Option<String>,
    /// When it said hello, local time (`14:02`).
    pub since: Option<String>,
    /// The session is still connected.
    pub live: bool,
    /// The agent has control of the project: the person looks on.
    pub in_control: bool,
    /// The person took back control: agents' writes are refused until they let the agent go on.
    pub taken_back: bool,
    /// `Change the drawing`, `Read only`, or why writes are off.
    pub writes: Option<String>,
    /// Other connected agents (reading only).
    pub others: usize,
    /// The current refusal's words.
    pub refusal: Option<String>,
    /// Its changes still on the branch shown's undo stack (what Undo session takes back).
    pub steps: usize,
    /// Its changes, newest first.
    pub changes: Vec<SessionChange>,
}

/// The commands of this module with a typed input.
pub const TYPED: &[Typed] = &[Typed::of::<Agentsession>()];

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(Agentsession::ID, "Agent Session", crate::commands::input::typed::<Agentsession>).noundo()]
}

/// What `agentsession` answers: the session as the window last reported it (before a request is
/// applied), and what was asked, if anything.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentsessionReply {
    /// The session shown.
    pub session: SessionStatus,
    /// What was asked of the window, which applies it at its next frame.
    pub asked: Option<Said<SessionDo>>,
}
impl Reply for AgentsessionReply {}

/// The agent session the window shows: no fields reads it; `do` acts on it. The person's own controls: agents are
/// refused it, also its read.
///
/// `from` goes with `do: undo` only: it undoes back to and including that change, with the Undo agent session
/// dialog when your own steps lie among the agent's.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AgentsessionParams {
    /// What to do with the session.
    #[serde(default, rename = "do", skip_serializing_if = "Option::is_none")]
    pub what: Option<Said<SessionDo>>,
    /// With `do: undo`: undo back to and including this change (its sequence number).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<u64>,
}

/// `agentsession`.
pub enum Agentsession {}
impl Request for Agentsession {
    const ID: &'static str = "agentsession";
    type Params = AgentsessionParams;
    type Reply = AgentsessionReply;
}

/// Said when `from` comes without `do: undo`.
pub const FROM_WITH_UNDO: &str = "`from` goes with `do: undo`";
/// Said for Take back control, Let it go on or Disconnect with no agent connected.
pub const NO_AGENT: &str = "No agent is connected.";
/// Said for Dismiss while the agent is connected.
pub const STILL_CONNECTED: &str = "The agent is still connected; disconnect it first.";
/// Said for Dismiss with no record kept.
pub const NOTHING_TO_DISMISS: &str = "There is no finished agent session to dismiss.";
/// Said for Undo with no session shown.
pub const NO_SESSION: &str = "No agent session to undo.";

/// Why the window would refuse `what` (with `from`) on the session as it last reported it, in
/// words; `None` when it may go ahead.
pub fn refusal(status: &SessionStatus, what: SessionDo, from: Option<u64>) -> Option<String> {
    let shown = status.agent.is_some();
    match what {
        SessionDo::GoOn if status.taken_back => None,
        SessionDo::TakeBack | SessionDo::GoOn | SessionDo::Disconnect if !status.live => Some(NO_AGENT.into()),
        SessionDo::Dismiss if status.live => Some(STILL_CONNECTED.into()),
        SessionDo::Dismiss if !shown => Some(NOTHING_TO_DISMISS.into()),
        SessionDo::Undo if !shown => Some(NO_SESSION.into()),
        SessionDo::Undo => {
            let seq = from?;
            match status.changes.iter().find(|c| c.seq == seq) {
                None => Some(format!("#{seq} is not a change of this agent session on the branch shown.")),
                Some(c) if c.undone => Some(format!("#{seq} is already undone.")),
                Some(_) => None,
            }
        }
        _ => None,
    }
}

impl Command for Agentsession {
    fn run(p: AgentsessionParams, s: &mut Session) -> Result<AgentsessionReply, CmdError> {
        let what = p.what.map(|w| w.0);
        if p.from.is_some() && what != Some(SessionDo::Undo) {
            return Err(CmdError::input(FROM_WITH_UNDO));
        }
        in_any_page(s, |pr: &mut Project, _| {
            let session = pr.asks.agent_session_status.clone().unwrap_or_default();
            if let Some(what) = what {
                if let Some(why) = refusal(&session, what, p.from) {
                    return Err(CmdError::refused(why));
                }
                pr.asks.agent_session_request = Some(SessionRequest { what, from: p.from });
            }
            Ok(AgentsessionReply { session, asked: what.map(Said) })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_do_read_back() {
        for d in SessionDo::ALL {
            assert_eq!(<SessionDo as ecad_model::Word>::parse(ecad_model::Word::word(d)), Some(d));
        }
        assert_eq!(<SessionDo as ecad_model::Word>::parse(" Take_back "), Some(SessionDo::TakeBack));
        assert_eq!(<SessionDo as ecad_model::Word>::parse("stop"), None);
    }

    #[test]
    fn a_request_the_window_would_refuse_is_refused_in_its_words() {
        let none = SessionStatus::default();
        assert_eq!(refusal(&none, SessionDo::TakeBack, None).as_deref(), Some(NO_AGENT));
        assert_eq!(refusal(&none, SessionDo::Dismiss, None).as_deref(), Some(NOTHING_TO_DISMISS));
        assert_eq!(refusal(&none, SessionDo::Undo, None).as_deref(), Some(NO_SESSION));
        let change = |seq, undone| SessionChange { seq, label: "Wire".into(), page: None, undone };
        let live =
            SessionStatus { agent: Some("a".into()), live: true, changes: vec![change(5, false), change(4, true)], ..SessionStatus::default() };
        assert_eq!(refusal(&live, SessionDo::TakeBack, None), None);
        assert_eq!(refusal(&live, SessionDo::Dismiss, None).as_deref(), Some(STILL_CONNECTED));
        assert_eq!(refusal(&live, SessionDo::Undo, Some(5)), None);
        assert_eq!(refusal(&live, SessionDo::Undo, Some(4)).as_deref(), Some("#4 is already undone."));
        assert_eq!(refusal(&live, SessionDo::Undo, Some(9)).as_deref(), Some("#9 is not a change of this agent session on the branch shown."));
        let finished = SessionStatus { live: false, ..live };
        assert_eq!(refusal(&finished, SessionDo::Disconnect, None).as_deref(), Some(NO_AGENT));
        assert_eq!(refusal(&finished, SessionDo::Dismiss, None), None);
        // What was taken back can be given back, also when the agent it was taken from is no longer connected.
        assert_eq!(refusal(&finished, SessionDo::GoOn, None).as_deref(), Some(NO_AGENT));
        assert_eq!(refusal(&SessionStatus { taken_back: true, ..finished }, SessionDo::GoOn, None), None);
    }
}
