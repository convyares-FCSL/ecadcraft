//! What came of the tests that were run: every run that is kept, for the tab **Results** ([`super::export`]) and for the marks at the steps.
//!
//! # Semantics
//! - A run is kept when it is over, on the page or without it. One that was stopped is none.
//! - The last ones are kept for the project in a file on this computer ([`ecad_engine::simulation::results`]), written off the frame.
//! - What a run says of how things are now is said by [`crate::simulation::stands`].

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ecad_engine::simulation::beside::Beside;
use ecad_engine::simulation::results::{Came, MOST_RESULTS, News, Ran, RanOn, Store};
use ecad_simulation::printed::{never_ran, not_kept, stopped};
use ecad_simulation::script::{NotRun, Outcome, SetOutcome, SetOutcomeFormat};
use ecad_text_macros::tr;
use eframe::egui;

use super::export::InRun;
use super::tests_part::named;
use crate::shell::app::App;
use crate::simulation::script::KeptRan;
use crate::simulation::stands::{Stands, of_result, passed_word};

/// The folder of the results in the program's settings folder.
const FOLDER: &str = "simulation-results";
/// How long the program waits for the last one as it ends.
const LAST: Duration = Duration::from_secs(2);
/// How soon it looks again for results that are being read.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// How a run went, in words.
pub(super) fn went(came: &Came) -> String {
    let (all, not_run) = (came.tests(), came.not_run().len());
    let failed = all.iter().filter(|t| !t.passed).count();
    let of = all.len() + not_run;
    match (failed, not_run) {
        (0, 0) => passed_word(true).to_string(),
        (0, n) => tr!("simulation.results.n_not_run", n = n, of = of),
        (_, _) if of == 1 => passed_word(false).to_string(),
        (n, _) => tr!("simulation.results.n_failed", n = n, of = of),
    }
}

/// What was run, in words.
pub(super) fn what(ran: &Ran) -> String {
    match (ran.came.tests(), ran.came.not_run()) {
        ([one], []) => named(&one.test).to_string(),
        (all, not_run) => tr!("simulation.results.n_tests", n = all.len() + not_run.len()),
    }
}

/// The runs that are kept, between frames.
#[derive(Default)]
pub(crate) struct Results {
    /// The project they are of.
    of: Option<String>,
    /// The newest first.
    pub(super) runs: Vec<Arc<Ran>>,
    /// `None` until something is read or kept, then the store if this computer has a folder for it.
    store: Option<Option<Store>>,
    /// They are being read.
    is_reading: bool,
    /// Why they were not written.
    pub(super) failed: Option<String>,
}

impl Results {
    /// What came of the test called `name` when it `ran`.
    fn outcome_of(&self, name: &str, ran: &KeptRan) -> Option<Arc<Outcome>> {
        let of = |run: &Arc<Ran>| {
            let own = run.came.tests().iter().enumerate().find(|(i, o)| o.test == name && run.on.test(*i).as_ref() == Some(&ran.on));
            own.map(|(_, outcome)| Arc::new(outcome.clone()))
        };
        self.runs.iter().find_map(of)
    }

    /// The run in which the test called `name` `ran`, and its place there. One that was called otherwise then is found by what it does.
    pub(super) fn run_of(&self, name: &str, ran: &KeptRan) -> Option<InRun> {
        let of = |run: &Arc<Ran>, any_name: bool| {
            let mut all = run.came.tests().iter().enumerate();
            let place = all.position(|(i, o)| (any_name || o.test == name) && run.on.test(i).as_ref() == Some(&ran.on))?;
            Some((run.clone(), place))
        };
        [false, true].into_iter().find_map(|any_name| self.runs.iter().find_map(|run| of(run, any_name)))
    }
}

impl App {
    /// The store of the results. `None` on a computer with no folder for them.
    fn result_store(&mut self) -> Option<&Store> {
        let store = self.simulation.manage.results.store.get_or_insert_with(|| {
            let host = crate::shell::host::host();
            let folder: PathBuf = host.settings.dir()?.join(FOLDER);
            Store::new(folder, host.keep_private)
        });
        store.as_ref()
    }

    /// Asks for the results of the project shown, where another was before.
    pub(in crate::simulation) fn read_results(&mut self) {
        let key = self.project_key();
        if self.simulation.manage.results.of == key {
            return;
        }
        let results = &mut self.simulation.manage.results;
        (results.of, results.failed, results.is_reading) = (key.clone(), None, false);
        results.runs.clear();
        if let Some(key) = key
            && let Some(store) = self.result_store()
        {
            store.read(&key);
            self.simulation.manage.results.is_reading = true;
        }
    }

    /// Takes what the store has to say.
    pub(super) fn take_results(&mut self, ctx: &egui::Context) {
        let news = self.simulation.manage.results.store.as_ref().and_then(Option::as_ref).map(Store::take).unwrap_or_default();
        let results = &mut self.simulation.manage.results;
        for one in news {
            match one {
                News::Read(project, read) if Some(&project) == results.of.as_ref() => {
                    results.is_reading = false;
                    // What was run meanwhile is newer.
                    let mut all = results.runs.clone();
                    let is_new = !all.is_empty();
                    all.extend(read.into_iter().map(Arc::new));
                    all.truncate(MOST_RESULTS);
                    results.runs.clone_from(&all);
                    // The steps of a test have the marks again that they had when the program was closed.
                    for entry in self.simulation.script.tests.iter_mut().filter(|t| t.outcome.is_none()) {
                        entry.outcome = entry.kept.ran.as_ref().and_then(|ran| results.outcome_of(&entry.script.test, ran));
                    }
                    if is_new && let Some(Some(store)) = &results.store {
                        store.write(&project, all);
                    }
                }
                News::NotWritten(project, why) if Some(&project) == results.of.as_ref() => results.failed = Some(why),
                // Of another project.
                News::Read(..) | News::NotWritten(..) => {}
            }
        }
        if results.is_reading {
            ctx.request_repaint_after(LOOK_AGAIN);
        }
    }

    /// What Results shows, for a file: the run that is picked there, else what came last of each test. A result that does not count any more is
    /// none, and is said to be why its test did not run.
    pub(in crate::simulation) fn came_shown(&mut self) -> Option<Came> {
        if let Some(ran) = self.run_shown() {
            return Some(ran.came.clone());
        }
        let setup = self.simulation_view().setup;
        let (mut tests, mut not_run) = (Vec::new(), Vec::new());
        for place in self.tests_there() {
            let Some(entry) = self.simulation.script.tests.get(place) else { continue };
            let name = &entry.script.test;
            let ran = entry.kept.ran.as_ref().and_then(|ran| self.simulation.manage.results.run_of(name, ran));
            let outcome = ran.and_then(|(ran, at)| ran.came.tests().get(at).cloned());
            let why = match (self.stands(place), outcome) {
                (Stands::Passed | Stands::Failed { .. }, Some(outcome)) => {
                    tests.push(Outcome { test: name.clone(), ..outcome });
                    continue;
                }
                (Stands::Passed | Stands::Failed { .. }, None) => not_kept(),
                (Stands::Stopped { at }, _) => stopped(at + 1),
                (Stands::Outdated { since, .. }, _) => since.sentence(),
                (Stands::NotRun { .. } | Stands::Running { .. }, _) => {
                    let mut all = self.simulation.manage.results.runs.iter().flat_map(|run| run.came.not_run());
                    let said = all.find(|of| of.test == *name).filter(|_| entry.not_run.is_some());
                    not_run.push(said.cloned().unwrap_or_else(|| NotRun::new(name, vec![never_ran()])));
                    continue;
                }
            };
            not_run.push(NotRun::new(name, vec![why]));
        }
        let passed = tests.iter().filter(|test| test.passed).count();
        self.has_result().then_some(Came::Set(SetOutcome { format: SetOutcomeFormat::One, passed, setup, tests, not_run }))
    }

    /// Whether something was run that Results shows.
    pub(super) fn has_result(&self) -> bool {
        self.run_shown().is_some() || self.simulation.script.tests.iter().any(|test| test.kept.ran.is_some())
    }

    /// Waits for the last result to be written, as the program ends.
    pub(crate) fn settle_results(&self) {
        if let Some(Some(store)) = &self.simulation.manage.results.store {
            store.settle(LAST);
        }
    }

    /// Keeps what came of a run that is over and ran `on` this, and says at each test how it went.
    pub(super) fn note_result(&mut self, came: Came, on: RanOn, beside: Vec<Beside>) {
        let editor = &mut self.simulation.script;
        for (i, outcome) in came.tests().iter().enumerate() {
            let Some(test) = on.test(i) else { continue };
            let failed = outcome.steps.iter().position(|s| s.ok == Some(false)).unwrap_or_default();
            for entry in of_result(&mut editor.tests, &outcome.test, test.test) {
                let failed_at = (!outcome.passed).then(|| failed.checked_rem(entry.script.steps.len()).unwrap_or_default());
                entry.went(Some(KeptRan { on: test.clone(), failed_at }), Some(Arc::new(outcome.clone())));
            }
        }
        self.keep_tests();
        let now = (crate::shell::host::host().now_ms)();
        let results = &mut self.simulation.manage.results;
        // Each has a time of its own.
        let when_ms = results.runs.first().map_or(now, |last| now.max(last.when_ms + 1));
        let mut all = vec![Arc::new(Ran { when_ms, on, came, beside })];
        all.extend(results.runs.iter().cloned());
        all.truncate(MOST_RESULTS);
        results.runs.clone_from(&all);
        let (of, is_reading) = (results.of.clone(), results.is_reading);
        // It is looked at next, and is the last one of its tests.
        self.simulation.manage.export.show_last();
        // Those that are being read are written with it.
        if let Some(of) = of.filter(|_| !is_reading)
            && let Some(store) = self.result_store()
        {
            store.write(&of, all);
        }
    }

    /// Keeps what came of the test that was over on the page just now.
    pub(in crate::simulation) fn note_page_test(&mut self) {
        let editor = &mut self.simulation.script;
        let (Some(outcome), Some(on)) = (editor.outcome.take(), editor.runs_on.take()) else { return };
        if outcome.passed || outcome.steps.iter().any(|s| s.ok == Some(false)) {
            let beside = self.trial(|_, t| t.beside().cloned()).flatten();
            self.note_result(Came::One(outcome.as_ref().clone()), on, beside.into_iter().collect());
            return;
        }
        // One that a person stopped came to nothing.
        let done = outcome.steps.iter().take_while(|s| s.ok.is_some()).count();
        if let Some(entry) = editor.tests.get_mut(editor.open) {
            entry.went(None, Some(outcome));
            entry.stopped = Some(done.checked_rem(entry.script.steps.len()).unwrap_or_default());
        }
        self.keep_tests();
    }
}

#[cfg(test)]
mod tests {
    use ecad_engine::simulation::results::{DrawingAt, Mark};
    use ecad_simulation::script::{OutcomeFormat, Script};
    use ecad_simulation::setup::Setup;

    use super::*;

    /// As after the program was closed: a test finds the marks of its steps in the run that it had, and in no other.
    #[test]
    fn a_test_finds_what_came_of_it_among_the_results() {
        let on = |head: u64| RanOn {
            revision: String::new(),
            drawing: DrawingAt { branch: "main".into(), head },
            settings: Mark::of_settings(&Setup::default()),
            tests: vec![Mark::of_test(&Script { test: String::new(), notes: None, repeat: 1, setup: Setup::default(), steps: Vec::new() })],
        };
        let outcome = |took_ms: u64| Outcome {
            format: OutcomeFormat::One,
            test: "a".into(),
            passed: true,
            took_ms,
            setup: None,
            steps: Vec::new(),
            notices: Vec::new(),
        };
        let runs = [3, 2].map(|n| Arc::new(Ran { when_ms: n, on: on(n), came: Came::One(outcome(n)), beside: Vec::new() })).to_vec();
        let results = Results { runs, ..Results::default() };
        let ran = |head: u64| KeptRan { on: on(head).test(0).unwrap(), failed_at: None };
        assert_eq!(results.outcome_of("a", &ran(2)).map(|o| o.took_ms), Some(2));
        assert_eq!((results.outcome_of("a", &ran(4)), results.outcome_of("b", &ran(2))), (None, None));
    }
}
