//! A test run on the circuit in the open project, and its file.
//!
//! # Semantics
//! - A test ([`Script`]) begins with the circuit as drawn, at time 0. While it runs its circuit is the one the trial shows, so the pages,
//!   the lists and why something is off are read as ever, and its time is the trial's: it goes slower, faster, step by step or stands still.
//! - When it is over, or is stopped, the circuit stands as it left it and goes on from there.
//! - The setup of the project goes under that of a test ([`Trial::over`]): where both say the same thing the test is heard.
//! - What came of its steps is followed while it runs, however long it is ([`Trial::results_since`]). All of it is told at its end.
//! - Nothing of a test is kept in the project. Its file, and that of its [`Outcome`], are text that whoever shows it hands over.

use std::path::Path;
use std::sync::Arc;

use ecad_electrical::circuits::simulation::model::{Kind, Thing};
use ecad_electrical::circuits::simulation::run::{Run, Source};
use ecad_electrical::circuits::simulation::script::{Action, Outcome, Refusal, Runner, Script, Step, StepResult, steps_for};
use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_store::disk;

use super::Trial;
use super::beside::{Beside, Follow};
use crate::ProjectError;

/// The largest file of a test that is read.
const MOST_BYTES: u64 = 4 << 20;

/// A test that drives the circuit.
pub(super) struct Test {
    runner: Runner,
    follow: Follow,
    script: Script,
    /// How many of its results were read for the faults they made.
    read: usize,
}

impl Test {
    pub(super) fn run(&self) -> &Run {
        self.runner.run()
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

    /// `script` with the id and the name each of its things has in the circuit that is tried. What is not found, and what its kinds are given
    /// for, stays as it is.
    pub fn held(&self, script: &Script) -> Script {
        script.held(&self.named)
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
        let follow = Follow::new(script.clone(), runner.run(), &self.named, &self.rows);
        self.beside = None;
        self.test = Some(Box::new(Test { read: 0, runner, follow, script: script.clone() }));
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

    /// What came of the last test, while nothing was done since. Of one that runs it has the steps, and [`Trial::results_since`] what came of them.
    pub fn outcome(&self) -> Option<&Arc<Outcome>> {
        self.outcome.as_ref()
    }

    /// What is kept beside the outcome of the last test that was over.
    pub fn beside(&self) -> Option<&Beside> {
        self.beside.as_ref()
    }

    /// What came of the steps of the test that runs from the one at place `from` on, over all repeats. None: none runs.
    pub fn results_since(&self, from: usize) -> &[StepResult] {
        self.test.as_ref().map(|test| test.runner.results_since(from)).unwrap_or_default()
    }

    /// Ends the test where it is.
    pub fn end_test(&mut self) {
        if let Some(mut test) = self.test.take() {
            self.follow(&mut test);
            let outcome = test.runner.outcome();
            self.beside = Some(test.follow.beside(&outcome, 1));
            self.outcome = Some(Arc::new(outcome));
            self.run = test.runner.run().clone();
            self.moved += 1;
        }
    }

    pub(super) fn advance_test(&mut self, ms: u32) {
        let Some(mut test) = self.test.take() else { return };
        let Trial { record, wrongs, .. } = self;
        let is_recorded = !record.rows().is_empty();
        let Test { runner, follow, .. } = test.as_mut();
        runner.advance_with(ms, |now| {
            follow.take(now);
            if is_recorded {
                record.take(now);
            }
            wrongs.take(now);
        });
        self.follow(&mut test);
        let is_over = test.runner.is_over();
        self.test = Some(test);
        if is_over {
            self.end_test();
        }
    }

    /// Notes the faults that the steps made or took away which are over since the last time.
    fn follow(&mut self, test: &mut Test) {
        let new = test.runner.results_since(test.read);
        for (i, result) in (test.read..).zip(new) {
            let step = i.checked_rem(test.script.steps.len()).and_then(|place| test.script.steps.get(place));
            if let Some(Step::Do { action, what }) = step.map(|noted| &noted.step).filter(|_| result.ok == Some(true))
                && let Ok(thing) = what.thing(&self.named)
            {
                self.note_fault(*action, thing);
            }
        }
        test.read += new.len();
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
            (Action::Fail { fault }, ..) => self.note_failed(thing, fault),
            (Action::Mend | Action::Set { .. } | Action::Ramp { .. }, ..) => self.note_mended(thing),
            (
                Action::On
                | Action::Off
                | Action::Press
                | Action::LetGo
                | Action::Trip
                | Action::Reset
                | Action::Turn { .. }
                | Action::Cut
                | Action::Lose
                | Action::GiveBack
                | Action::Force { .. },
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
