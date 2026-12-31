//! The rows of the list of what agents did lately ([`ecad_engine::agent::lately`]) that this window's sessions make.
//!
//! A row is written when the session ends, and at most every [`EVERY`] while it works, so that a call never waits for it.

use std::time::{Duration, Instant};

use ecad_engine::agent::lately::{self, Visit};

use super::Agent;

/// The shortest time between two writes of one session's row.
const EVERY: Duration = Duration::from_secs(10);

/// A session's row, and what of it is written.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// The project it works on and the changes it made there.
    project: String,
    changes: usize,
    last_ms: u64,
    written: Option<Instant>,
    waits: bool,
}

impl Agent {
    /// `session` called just now, on the project named `project`, and made `changes` more changes.
    pub(super) fn visited(&mut self, session: &str, project: &str, changes: usize) {
        let now = (crate::shell::host::host().now_ms)();
        if self.sessions.get(session).is_some_and(|s| s.visit.last_ms > 0 && s.visit.project != project) {
            // Another project has a row of its own.
            self.write_row(session);
        }
        let Some(s) = self.sessions.get_mut(session) else { return };
        if s.visit.project != project {
            s.visit = Kept { project: project.to_string(), ..Kept::default() };
        }
        s.visit.changes += changes;
        s.visit.last_ms = now;
        s.visit.waits = true;
    }

    /// Write the rows that are due: of sessions that ended, and of the others now and then; `all` of them when the window closes.
    pub(super) fn note_lately(&mut self, all: bool) {
        let now = self.clock.now();
        let due = |s: &super::BridgeSession| {
            s.visit.waits && (all || s.finished || s.disconnected || s.visit.written.is_none_or(|w| now.saturating_duration_since(w) >= EVERY))
        };
        let due: Vec<String> = self.sessions.iter().filter(|(_, s)| due(s)).map(|(k, _)| k.clone()).collect();
        for session in due {
            self.write_row(&session);
        }
    }

    fn write_row(&mut self, session: &str) {
        let now = self.clock.now();
        let Some(s) = self.sessions.get_mut(session) else { return };
        let v = &mut s.visit;
        let row = Visit { agent: s.name.clone(), project: v.project.clone(), changes: v.changes, began_ms: s.since_ms, last_ms: v.last_ms };
        (v.waits, v.written) = (false, Some(now));
        // A list that cannot be written is not worth a word to the person: the project's own History has every change.
        let _ = lately::note(&self.settings, row);
    }

    /// What agents did lately on this computer, the newest first.
    pub(crate) fn lately(&self) -> Vec<Visit> {
        lately::load(&self.settings)
    }
}
