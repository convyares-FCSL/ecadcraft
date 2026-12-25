//! The kept lists built off the caller's thread, on the background pool ([`crate::background`]): the Checks list's first
//! build (with the rating results and the load tree its rows read), and the report models each time a list or a page that
//! is on screen is behind the project.
//!
//! # Semantics
//! - **Read, share, release.** [`Project::pump_checks`] and [`Project::pump_reports`] run inside the caller's one project
//!   call: they put in what finished, start a build on the pool when one is needed and return. The build reads the document
//!   of that state without a copy ([`ecad_model::Ledger::shared`]): only an edit made while it runs copies it.
//! - **The Checks list is built once.** What changes while it is built is noted and caught up with when it is put in
//!   ([`ecad_electrical::views::Views::start_checks`]), so editing never holds it up. The window starts it when a project is
//!   shown, an agent's session when it opens one; an agent's reply says so while it is not there yet
//!   ([`crate::agent::gate`]).
//! - **The report models are of one state.** A build whose head moved while it ran (a commit, an undo), or whose views were
//!   built again (a branch switch), is dropped; the next call starts it again. One build runs at a time.
//! - **No crash.** A build that panics leaves the list unbuilt; the next state starts it again, and a call that needs it at
//!   once ([`Project::reports`], [`Project::checks`]) builds it as before.

use std::time::Duration;

use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::views::ChecksBuild;

use crate::background::{At, Jobs};
use crate::project::Project;

/// The builds a project started, and their results not yet put in.
#[derive(Debug, Default)]
pub struct Warm {
    /// Each with the views' [`ecad_electrical::views::Views::epoch`] it was copied at.
    checks: Jobs<(u64, Box<ChecksBuild>)>,
    reports: Jobs<(u64, Box<ReportModels>)>,
    /// The state each was last started for, so a state is started once.
    checks_asked: Option<(At, u64)>,
    reports_asked: Option<(At, u64)>,
    /// Build on the calling thread instead (a headless run that has no frame to wait for).
    pub inline: bool,
}

impl Warm {
    /// Builds started and not yet taken.
    pub fn running(&self) -> usize {
        self.checks.running() + self.reports.running()
    }

    /// Builds dropped because the project had moved on when they were taken.
    pub fn dropped(&self) -> u64 {
        self.checks.dropped() + self.reports.dropped()
    }

    /// Wait for the running builds, at most `timeout` (tests and headless runs; the app never waits); the next call that
    /// asks for them puts them in. Whether all finished.
    pub fn wait(&mut self, timeout: Duration) -> bool {
        self.checks.wait(timeout) && self.reports.wait(timeout)
    }
}

impl Project {
    /// Put in the Checks list when its build finished, and start the build when there is none. Whether the list is there;
    /// it follows what changed since when it is read or caught up with ([`Project::catch_up`]).
    pub fn pump_checks(&mut self) -> bool {
        for (_, r) in self.warm.checks.take_any() {
            if let Ok((epoch, built)) = r {
                self.derived.install_checks(epoch, *built);
            }
        }
        if self.kept_checks().is_some() {
            return true;
        }
        if self.warm.inline {
            self.checks();
            return true;
        }
        let asked = (self.at(), self.derived.epoch());
        if self.warm.checks.running() > 0 || self.warm.checks_asked == Some(asked) {
            return false;
        }
        self.warm.checks_asked = Some(asked);
        self.derived.start_checks();
        let (at, epoch) = asked;
        let (doc, inputs, tol) = (self.ledger.shared(), self.derived.inputs().clone(), self.tolerance);
        self.warm.checks.spawn(at, move || (epoch, Box::new(ChecksBuild::of(&doc, tol, &inputs))));
        false
    }

    /// Put in the report models when a build of them as the project is now finished, and start one when they are behind.
    /// Whether they are up to date.
    pub fn pump_reports(&mut self) -> bool {
        let (now, epoch) = (self.at(), self.derived.epoch());
        for (built_at, models) in self.warm.reports.take(now).into_iter().flatten() {
            if built_at == epoch {
                self.derived.install_reports(*models);
            }
        }
        if self.derived.reports_current() {
            return true;
        }
        if self.warm.inline {
            self.reports();
            return true;
        }
        if self.warm.reports.running() > 0 || self.warm.reports_asked == Some((now, epoch)) {
            return false;
        }
        self.warm.reports_asked = Some((now, epoch));
        let (doc, look) = (self.ledger.shared(), self.derived.look());
        self.warm.reports.spawn(now, move || (epoch, Box::new(ReportModels::build_with(&doc, &*look))));
        false
    }
}
