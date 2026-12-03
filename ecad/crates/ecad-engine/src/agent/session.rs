//! `agentsession`: the person's controls of the agent session the ECAD window shows.
//!
//! # Semantics
//! - No fields reads the session as the window last reported it ([`SessionStatus`], in
//!   `agent_session_status` of [`Project::asks`]): its state, agent, since, writes, others, the
//!   current refusal and its Changes rows.
//! - `{"do": "pause"|"resume"|"disconnect"|"dismiss"}` acts on it; `{"do": "undo"}` is Undo
//!   session; `{"do": "undo", "from": 57}` undoes back to and including change 57. The command
//!   asks the window (`agent_session_request`), which applies it at the top of the next frame;
//!   the undo itself is the person's ordinary undos.
//! - The person only: agents are refused it in every form, its read included (`policy`'s
//!   never-list), as for `agentaccess`.
//!
//! Excluded: the window's own checks of the request (a change that is not this session's, or is
//! undone: the window says so), and drawing.

use cadcraft_engine::{CommandSpec, Session};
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
    /// Refuse its writes until Resume.
    Pause,
    Resume,
    /// End the session; its record is kept until Dismiss.
    Disconnect,
    /// Clear a finished session's record.
    Dismiss,
    /// Undo session, or back to a change (`from`).
    Undo,
}

impl SessionDo {
    pub const ALL: [SessionDo; 5] = [SessionDo::Pause, SessionDo::Resume, SessionDo::Disconnect, SessionDo::Dismiss, SessionDo::Undo];
}

impl ecad_model::Word for SessionDo {
    const ALL: &'static [SessionDo] = &SessionDo::ALL;
    const WORDS: &'static [&'static str] = &["pause", "resume", "disconnect", "dismiss", "undo"];

    fn word(self) -> &'static str {
        match self {
            SessionDo::Pause => "pause",
            SessionDo::Resume => "resume",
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
    const WORDS: &'static [&'static str] = &["pause", "resume", "disconnect", "dismiss", "undo"];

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
    /// Its writes are paused.
    pub paused: bool,
    /// `Read and change`, `Read only`, or why writes are off.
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

impl Command for Agentsession {
    fn run(p: AgentsessionParams, s: &mut Session) -> Result<AgentsessionReply, CmdError> {
        let what = p.what.map(|w| w.0);
        if p.from.is_some() && what != Some(SessionDo::Undo) {
            return Err(CmdError::input(FROM_WITH_UNDO));
        }
        in_any_page(s, |pr: &mut Project, _| {
            let session = pr.asks.agent_session_status.clone().unwrap_or_default();
            if let Some(what) = what {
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
        assert_eq!(<SessionDo as ecad_model::Word>::parse(" Pause "), Some(SessionDo::Pause));
        assert_eq!(<SessionDo as ecad_model::Word>::parse("stop"), None);
    }
}
