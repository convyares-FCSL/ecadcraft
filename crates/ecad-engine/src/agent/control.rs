//! Who may change the open project now: the person, or one agent ([`Control`]).
//!
//! # Semantics
//! - **The person has control** until an agent's first write arrives. Connecting and reading take nothing.
//! - **The agent has control** from that write on. The person looks on: what they do that would change the project is
//!   refused in one sentence ([`Control::person_refusal`]), and so is another agent's write. Control goes back to the
//!   person when the agent has written nothing for [`QUIET`], hands it back or leaves ([`Control::hand_back`]).
//! - **Taken back** ([`Control::take_back`]): every agent's write is refused ([`TAKEN_BACK`]) until the person lets the
//!   agent go on ([`Control::go_on`]). This never runs out by itself.
//! - An agent that finds another one changed the project since its own last write is told so once ([`READ_AGAIN`]).
//!
//! The project holds it (`caller.control`) and its commits ask it; whoever hosts the agents (the ECAD window, the headless
//! server) keeps a clone, which is the same one. A headless project has no person at it, and the agent's calls go by the
//! same rule.
//!
//! Excluded: whether the agent may write at all (access, `--write`: [`super::policy`] and the host), and the wait while
//! the person is in the middle of something (the window).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ecad_electrical::ErrorKind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Refused;
use super::clock::Clock;

/// An agent that has written nothing for this long has no control any more.
pub const QUIET: Duration = Duration::from_secs(60);

/// The button that takes control back, as the refusal names it.
pub const TAKE_BACK: &str = "Take back control";

/// Said to an agent's write after the person took back control.
pub const TAKEN_BACK: &str = "Refused: the designer took back control of the project; nothing was changed. Stop here and do not try again \
     until they let you go on (ecad_connection says when). Then read the project again before changing it.";
/// Said once to an agent's write when another agent changed the project since its last one.
pub const READ_AGAIN: &str = "Refused: another agent has changed the project since your last change. Read the project again before changing \
     it; nothing was changed.";

/// The agent that has control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    /// Its session.
    pub session: String,
    /// Its name (`claude-code`).
    pub name: String,
}

/// Who has control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Who {
    /// The person; an agent's write takes it.
    #[default]
    Person,
    Agent(Holder),
    /// The person, who took it back or kept it: no agent's write takes it. The agent it was taken from.
    TakenBack(Option<Holder>),
}

/// Who has control, as an agent is told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Seen {
    /// This agent.
    You,
    /// The person; this agent's next change takes it.
    Person,
    /// The person took it back: stop until they let the agent go on.
    TakenBack,
    AnotherAgent,
}

#[derive(Debug, Default)]
struct State {
    who: Who,
    /// When the agent that has control last wrote.
    wrote: Option<Instant>,
    /// The session that last wrote.
    last: Option<String>,
    /// Sessions that wrote before another one did, not told yet.
    behind: BTreeSet<String>,
    /// When an edit of the person's was last refused.
    refused: Option<Instant>,
}

/// Who has control of a project. Clones share it.
#[derive(Debug, Clone, Default)]
pub struct Control {
    state: Arc<Mutex<State>>,
    clock: Clock,
}

/// Said to the write of an agent while another one has control.
pub fn another_has_control(name: &str) -> String {
    format!("another agent ({name}) is changing this project; this session can read")
}

impl Control {
    /// Control measured on `clock`.
    pub fn on(clock: Clock) -> Self {
        Control { clock, ..Control::default() }
    }

    /// The state, with control back at the person when the agent has been quiet for [`QUIET`].
    fn state(&self) -> MutexGuard<'_, State> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(s.who, Who::Agent(_)) && s.wrote.is_none_or(|t| self.clock.since(t) >= QUIET) {
            s.who = Who::Person;
        }
        s
    }

    /// Who has control now.
    pub fn who(&self) -> Who {
        self.state().who.clone()
    }

    /// The agent that has control now.
    pub fn holder(&self) -> Option<Holder> {
        match self.who() {
            Who::Agent(h) => Some(h),
            _ => None,
        }
    }

    /// Whether the person took control back, or kept it.
    pub fn taken_back(&self) -> bool {
        matches!(self.state().who, Who::TakenBack(_))
    }

    /// How long until the agent's control runs out, unless it writes.
    pub fn runs_out_in(&self) -> Option<Duration> {
        let s = self.state();
        s.wrote.filter(|_| matches!(s.who, Who::Agent(_))).map(|t| QUIET.saturating_sub(self.clock.since(t)))
    }

    /// The session that last wrote.
    pub fn last_writer(&self) -> Option<String> {
        self.state().last.clone()
    }

    /// Who has control, as `session` is told it.
    pub fn seen_by(&self, session: &str) -> Seen {
        match self.who() {
            Who::Person => Seen::Person,
            Who::TakenBack(_) => Seen::TakenBack,
            Who::Agent(h) if h.session == session => Seen::You,
            Who::Agent(_) => Seen::AnotherAgent,
        }
    }

    /// Why a write of `session` would be refused now, if it would.
    pub fn agent_refusal(&self, session: &str) -> Option<Refused> {
        match self.who() {
            Who::TakenBack(_) => Some(Refused::new(ErrorKind::ReadOnly, TAKEN_BACK)),
            Who::Agent(h) if h.session != session => Some(Refused::new(ErrorKind::Busy, another_has_control(&h.name))),
            _ => None,
        }
    }

    /// A write of `session`, the agent `name`, has arrived: it has control from now on.
    ///
    /// # Errors
    /// The person took control back, another agent has it, or another agent has written since (said once). It must not run.
    pub fn begin_write(&self, session: &str, name: &str) -> Result<(), Refused> {
        if let Some(why) = self.agent_refusal(session) {
            return Err(why);
        }
        let mut s = self.state();
        if s.behind.remove(session) {
            return Err(Refused::new(ErrorKind::Busy, READ_AGAIN));
        }
        if let Some(before) = s.last.replace(session.to_string()).filter(|l| l != session) {
            s.behind.insert(before);
        }
        s.who = Who::Agent(Holder { session: session.to_string(), name: name.to_string() });
        s.wrote = Some(self.clock.now());
        Ok(())
    }

    /// An edit of the person's was refused just now, for whoever shows who has control to say it there.
    pub fn note_refused(&self) {
        self.state().refused = Some(self.clock.now());
    }

    /// How long ago an edit of the person's was last refused under the agent that has control now.
    pub fn refused_since(&self) -> Option<Duration> {
        let s = self.state();
        s.refused.filter(|_| matches!(s.who, Who::Agent(_))).map(|t| self.clock.since(t))
    }

    /// Why the person's edit is refused now, if it is.
    pub fn person_refusal(&self) -> Option<String> {
        self.holder().map(|h| format!("{} is changing this project. Press {TAKE_BACK} at the top to change it yourself.", h.name))
    }

    /// The person takes control back, or keeps it before an agent has it.
    pub fn take_back(&self) {
        let mut s = self.state();
        s.who = match std::mem::take(&mut s.who) {
            Who::Agent(h) => Who::TakenBack(Some(h)),
            Who::Person => Who::TakenBack(None),
            taken => taken,
        };
    }

    /// The person lets the agent go on: the one control was taken from has it again. While the person is in the middle of
    /// something (`busy`) nobody has it: they finish that, and the agent's next write, which waits for them, takes it.
    pub fn go_on(&self, busy: bool) {
        let mut s = self.state();
        if let Who::TakenBack(from) = &mut s.who {
            s.who = from.take().filter(|_| !busy).map_or(Who::Person, Who::Agent);
            s.wrote = Some(self.clock.now());
        }
    }

    /// `session` is done, or has left. What the person took back stays theirs.
    pub fn hand_back(&self, session: &str) {
        let mut s = self.state();
        s.who = match std::mem::take(&mut s.who) {
            Who::Agent(h) if h.session == session => Who::Person,
            Who::TakenBack(Some(h)) if h.session == session => Who::TakenBack(None),
            other => other,
        };
    }

    /// `session` reads the project again from here (its hello): what others changed before is not told.
    pub fn up_to_date(&self, session: &str) {
        self.state().behind.remove(session);
    }

    /// Nobody but the person is there any more: no agent is connected.
    pub fn release(&self) {
        *self.state() = State::default();
    }

    /// Another project is open: no agent has control of it. What the person took back stays theirs.
    pub fn another_project(&self) {
        let mut s = self.state();
        let who = if matches!(s.who, Who::TakenBack(_)) { Who::TakenBack(None) } else { Who::Person };
        *s = State { who, ..State::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control() -> (Control, Clock) {
        let clock = Clock::simulated();
        (Control::on(clock.clone()), clock)
    }

    #[test]
    fn control_passes_with_the_first_write_and_goes_back_after_a_quiet_minute() {
        let (c, clock) = control();
        assert_eq!((c.seen_by("a"), c.person_refusal()), (Seen::Person, None));
        c.begin_write("a", "one").unwrap();
        assert_eq!((c.seen_by("a"), c.seen_by("b")), (Seen::You, Seen::AnotherAgent));
        assert!(c.person_refusal().is_some_and(|w| w.starts_with("one ") && w.contains(TAKE_BACK)));
        clock.advance(QUIET / 2);
        c.begin_write("a", "one").unwrap();
        clock.advance(QUIET / 2);
        assert!(c.holder().is_some(), "each write starts the minute again");
        clock.advance(QUIET / 2);
        assert_eq!((c.who(), c.person_refusal(), c.runs_out_in()), (Who::Person, None, None));
    }

    #[test]
    fn taken_back_it_stays_so_until_the_person_lets_the_agent_go_on() {
        let (c, clock) = control();
        c.begin_write("a", "one").unwrap();
        c.take_back();
        clock.advance(QUIET * 100);
        assert_eq!(c.person_refusal(), None);
        for s in ["a", "b"] {
            assert_eq!(c.begin_write(s, "x").unwrap_err(), Refused::new(ErrorKind::ReadOnly, TAKEN_BACK), "{s}");
        }
        c.go_on(true);
        assert_eq!(c.who(), Who::Person, "the person finishes what they are in");
        c.begin_write("a", "one").unwrap();
        c.take_back();
        c.go_on(false);
        assert_eq!(c.seen_by("a"), Seen::You);
        c.begin_write("a", "one").unwrap();
        // Kept before any write, there is no agent to give it back to.
        c.release();
        c.take_back();
        assert!(c.agent_refusal("a").is_some());
        c.go_on(false);
        assert_eq!(c.who(), Who::Person);
    }

    #[test]
    fn an_agent_that_leaves_hands_control_back_but_not_what_was_taken_back() {
        let (c, _) = control();
        c.begin_write("a", "one").unwrap();
        c.hand_back("b");
        assert_eq!(c.seen_by("a"), Seen::You, "only its own");
        c.hand_back("a");
        assert_eq!(c.who(), Who::Person);
        c.begin_write("a", "one").unwrap();
        c.take_back();
        c.hand_back("a");
        assert_eq!(c.who(), Who::TakenBack(None));
    }

    #[test]
    fn an_agent_is_told_once_that_another_changed_the_project() {
        let (c, clock) = control();
        c.begin_write("a", "one").unwrap();
        assert_eq!(c.begin_write("b", "two").unwrap_err().kind, ErrorKind::Busy);
        clock.advance(QUIET);
        c.begin_write("b", "two").unwrap();
        c.hand_back("b");
        assert_eq!(c.begin_write("a", "one").unwrap_err().error, READ_AGAIN);
        c.begin_write("a", "one").unwrap();
        // A new hello reads the project again.
        c.hand_back("a");
        c.up_to_date("b");
        c.begin_write("b", "two").unwrap();
    }
}
