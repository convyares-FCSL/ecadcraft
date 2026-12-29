//! A test run on the circuit in the open project, and its file.
//!
//! # Semantics
//! - A test ([`Script`]) begins with the circuit as drawn, at time 0. While it runs its circuit is the one the trial shows, so the pages,
//!   the lists and why something is off are read as ever, and its time is the trial's: it goes slower, faster, step by step or stands still.
//! - When it is over, or is stopped, the circuit stands as it left it and goes on from there.
//! - The setup of the project goes under that of a test ([`Trial::over`]): where both say the same thing the test is heard.
//! - What came of its steps is followed while it runs, but for one with more than [`FOLLOWED`] steps in all: of that it is told at its end.
//! - Nothing of a test is kept in the project. Its file, and that of its [`Outcome`], are text that whoever shows it hands over.

use std::path::Path;
use std::sync::Arc;

use ecad_electrical::circuits::simulation::model::{Kind, Names, Thing};
use ecad_electrical::circuits::simulation::run::{Run, Source};
use ecad_electrical::circuits::simulation::script::{Action, Outcome, Refusal, Runner, Script, Step, steps_for};
use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_store::disk;

use super::Trial;
use crate::ProjectError;

/// The most steps, with all repeats, of a test whose results are read while it runs.
pub const FOLLOWED: usize = 2_000;
/// The largest file of a test that is read.
const MOST_BYTES: u64 = 4 << 20;

/// A test that drives the circuit.
pub(super) struct Test {
    runner: Runner,
    script: Script,
    /// The step it was at when its results were read last.
    read_at: Option<usize>,
}

impl Test {
    pub(super) fn run(&self) -> &Run {
        self.runner.run()
    }

    fn is_followed(&self) -> bool {
        self.script.steps.len().saturating_mul(self.script.repeat as usize) <= FOLLOWED
    }
}

impl Trial {
    /// Whether every step of `script` names something of this circuit and fits it.
    ///
    /// # Errors
    /// [`Refusal`] with every step that does not.
    pub fn check_test(&self, script: &Script) -> Result<(), Refusal> {
        self.runner(script).map(|_| ())
    }

    /// `script` with `settings` under its own setup.
    pub fn over(&self, script: &Script, settings: &Setup) -> Script {
        Script { setup: script.setup.over(settings, &self.named), ..script.clone() }
    }

    fn runner(&self, script: &Script) -> Result<Runner, Refusal> {
        Runner::new(self.run.circuit(), &Setup::default(), script.clone(), &self.named)
    }

    /// Begins `script` on the circuit as drawn, in place of a test that runs. Its first steps are done when time passes.
    ///
    /// # Errors
    /// As [`Trial::check_test`]; nothing has changed then.
    pub fn begin_test(&mut self, script: &Script) -> Result<(), Refusal> {
        let runner = self.runner(script)?;
        self.outcome = Some(Arc::new(runner.outcome()));
        self.test = Some(Box::new(Test { read_at: runner.at_step(), runner, script: script.clone() }));
        self.begin_anew();
        Ok(())
    }

    /// The steps that can be added to a test for `thing`, the best first.
    pub fn steps_for(&self, thing: Thing) -> Vec<Step> {
        steps_for(self.run(), &self.named, thing)
    }

    /// Whether a test drives the circuit.
    pub fn is_testing(&self) -> bool {
        self.test.is_some()
    }

    /// The step the test is at, by its place in its script. `None`: none runs.
    pub fn test_step(&self) -> Option<usize> {
        self.test.as_ref()?.runner.at_step()
    }

    /// What came of the test that runs so far, or of the last one while nothing was done since.
    pub fn outcome(&self) -> Option<&Arc<Outcome>> {
        self.outcome.as_ref()
    }

    /// Ends the test where it is.
    pub fn end_test(&mut self) {
        if let Some(test) = self.test.take() {
            self.follow(&test);
            self.run = test.runner.run().clone();
            self.moved += 1;
        }
    }

    pub(super) fn advance_test(&mut self, ms: u32) {
        let Some(mut test) = self.test.take() else { return };
        let Trial { record, wrongs, .. } = self;
        let is_recorded = !record.rows().is_empty();
        test.runner.advance_with(ms, |now| {
            if is_recorded {
                record.take(now);
            }
            wrongs.take(now);
        });
        let at = test.runner.at_step();
        if at.is_none() {
            self.test = Some(test);
            self.end_test();
            return;
        }
        if at != test.read_at && test.is_followed() {
            test.read_at = at;
            self.follow(&test);
        }
        self.test = Some(test);
    }

    /// Reads what came of the steps done, and which faults they made that are there still.
    fn follow(&mut self, test: &Test) {
        let outcome = test.runner.outcome();
        self.failed.clear();
        self.faults.clear();
        self.lost.clear();
        let done = outcome.steps.iter().take_while(|s| s.ok == Some(true)).count();
        for step in test.script.steps.iter().cycle().take(done) {
            if let Step::Do { action, what } = &step.step
                && let Some(thing) = self.named.find(what)
            {
                self.note_fault(*action, thing);
            }
        }
        self.outcome = Some(Arc::new(outcome));
    }

    fn note_fault(&mut self, action: Action, thing: Thing) {
        let source = match thing {
            Thing::Mains(mains) => Some(Source::Mains(mains)),
            Thing::Part(part) => {
                let kind = self.run.circuit().devices.get(part.0).and_then(|d| d.kind.as_ref());
                matches!(kind, Some(Kind::Supply(_))).then_some(Source::Supply(part))
            }
            Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) => None,
        };
        match (action, thing, source) {
            (Action::Lose | Action::Off, _, Some(source)) => {
                if !self.lost.contains(&source) {
                    self.lost.push(source);
                }
            }
            (Action::GiveBack | Action::On, _, Some(source)) => self.lost.retain(|s| *s != source),
            (Action::Fail { fault }, Thing::Part(part), _) => {
                self.failed.insert(part);
                self.faults.retain(|made| *made != (part, fault));
                self.faults.push((part, fault));
            }
            (Action::Mend, Thing::Part(part), _) => {
                self.failed.remove(&part);
                self.faults.retain(|(of, _)| *of != part);
            }
            (
                Action::On
                | Action::Off
                | Action::Press
                | Action::LetGo
                | Action::Trip
                | Action::Reset
                | Action::Turn { .. }
                | Action::Cut
                | Action::Mend
                | Action::Lose
                | Action::GiveBack
                | Action::Fail { .. }
                | Action::Force { .. }
                | Action::Set { .. }
                | Action::Ramp { .. },
                _,
                _,
            ) => {}
        }
    }
}

/// The text of the test in the file at `path`.
///
/// # Errors
/// The file cannot be read, is far too large, or is no text.
pub fn read_file(path: &str) -> Result<String, ProjectError> {
    let bytes = disk::read_all(Path::new(path), MOST_BYTES).map_err(|e| ProjectError::refused(format!("{path}: {e}")))?;
    let text = String::from_utf8(bytes).map_err(|_| ProjectError::refused(format!("{path}: this is no text")))?;
    Ok(text.trim_start_matches('\u{feff}').to_string())
}

/// Writes `text` as the file at `path`, in place of one there is.
///
/// # Errors
/// The file system's error, naming the file.
pub fn write_file(path: &str, text: &str) -> Result<(), ProjectError> {
    write_bytes(path, text.as_bytes())
}

/// Writes `bytes` as the file at `path`, in place of one there is.
///
/// # Errors
/// The file system's error, naming the file.
pub fn write_bytes(path: &str, bytes: &[u8]) -> Result<(), ProjectError> {
    disk::write_replacing(Path::new(path), bytes).map_err(|e| ProjectError::refused(format!("{path}: {e}")))
}
