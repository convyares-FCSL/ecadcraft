//! How each test stands: the one place that says it, for the card Script, for Manage ▸ Tests and for Results.
//!
//! # Semantics
//! - **A result counts while nothing was changed.** Changed since it came, the drawing, the test or the settings make it outdated
//!   ([`TestAt::changed`]): that is not run, whatever came of it then. The steps show no marks of it either.
//! - A test that a person stopped came to nothing, and one that could not run with the others says why until something is changed.
//! - What the last run was of is kept with the test, so that it stands the same after the program was closed.
//! - A test of an earlier run stands as it went then, and is outdated by the same rule ([`TestsNow`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_engine::simulation::results::{DrawingAt, Mark, Ran, RanOn, Since, TestAt};
use ecad_simulation::script::Outcome;
use ecad_simulation::setup::Setup;
use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;
use ecad_widgets::table::Cell;

use super::script::Entry;
use super::words;
use crate::shell::app::App;

/// How a test stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Stands {
    /// `why`: it was to run with the others and could not.
    NotRun {
        why: Option<String>,
    },
    /// On the page, at this step.
    Running {
        at: usize,
    },
    Passed,
    Failed {
        at: usize,
    },
    Stopped {
        at: usize,
    },
    /// It ran before this was changed.
    Outdated {
        since: Since,
        passed: bool,
    },
}

impl Stands {
    /// In a word or two.
    pub(super) fn word(&self) -> &'static str {
        match self {
            Stands::NotRun { .. } => tr!("simulation.script.not_run"),
            Stands::Running { .. } => tr!("simulation.tests.at_work"),
            Stands::Passed => passed_word(true),
            Stands::Failed { .. } => passed_word(false),
            Stands::Stopped { .. } => tr!("simulation.tests.stopped"),
            Stands::Outdated { .. } => tr!("simulation.tests.outdated"),
        }
    }

    /// Why it stands so, where the word does not say it.
    pub(super) fn why(&self) -> Option<String> {
        match self {
            Stands::NotRun { why } => why.clone(),
            Stands::Outdated { since, passed } => Some(outdated(*since, passed_word(*passed))),
            Stands::Failed { at } => Some(tr!("simulation.script.failed_at", step = at + 1)),
            Stands::Stopped { at } => Some(tr!("simulation.script.stopped", step = at + 1)),
            Stands::Running { .. } | Stands::Passed => None,
        }
    }

    /// It in a table. Only a result that counts has a colour.
    pub(super) fn cell(&self) -> Cell {
        match self {
            Stands::Passed => Cell::Badge(self.word().into(), Tone::Ok),
            Stands::Failed { .. } => Cell::Badge(self.word().into(), Tone::Error),
            Stands::NotRun { .. } | Stands::Running { .. } | Stands::Stopped { .. } | Stands::Outdated { .. } => Cell::read(self.word()),
        }
    }
}

pub(super) fn passed_word(is: bool) -> &'static str {
    if is { tr!("simulation.results.passed") } else { tr!("simulation.script.not_ok") }
}

/// Why a result does not count any more.
pub(super) fn outdated(since: Since, result: &str) -> String {
    match since {
        Since::Drawing => tr!("simulation.tests.since_drawing", result = result),
        Since::Test => tr!("simulation.tests.since_test", result = result),
        Since::Settings => tr!("simulation.tests.since_settings", result = result),
    }
}

/// The drawing and the settings as they are now.
#[derive(Debug, Clone)]
pub(super) struct Today {
    pub(super) drawing: DrawingAt,
    setup: Setup,
    settings: Mark,
}

impl Today {
    /// What a test marked `test` would run on.
    pub(super) fn test(&self, test: Mark) -> TestAt {
        TestAt { drawing: self.drawing.clone(), settings: self.settings, test }
    }
}

/// What each test of the project does now, by its name, and what it would run on: what the runs that are kept are held against.
pub(super) struct TestsNow<'t> {
    marks: BTreeMap<&'t str, Vec<Mark>>,
    today: Option<&'t Today>,
}

impl TestsNow<'_> {
    /// What was changed since the test at `place` of `ran` ran. A test that the project has no more was not changed itself.
    fn changed(&self, ran: &Ran, place: usize) -> Option<Since> {
        let (on, outcome) = (ran.on.test(place)?, ran.came.tests().get(place)?);
        let own = self.marks.get(outcome.test.as_str()).filter(|marks| !marks.contains(&on.test)).and_then(|marks| marks.first());
        on.changed(&self.today?.test(own.copied().unwrap_or(on.test)))
    }

    /// What was changed since `ran`, the drawing or something of one of its tests.
    pub(super) fn since(&self, ran: &Ran) -> Option<Since> {
        let drawing = (ran.on.drawing != self.today?.drawing).then_some(Since::Drawing);
        drawing.or_else(|| (0..ran.came.tests().len()).find_map(|place| self.changed(ran, place)))
    }

    /// How the test at `place` of `ran` stands, those that could not run after those that did. `steps`: how many it has.
    pub(super) fn stood(&self, ran: &Ran, place: usize, steps: usize) -> Stands {
        let Some(outcome) = ran.came.tests().get(place) else {
            let not_run = place.checked_sub(ran.came.tests().len()).and_then(|i| ran.came.not_run().get(i));
            return Stands::NotRun { why: not_run.map(words::not_run) };
        };
        if self.today.is_none() {
            return Stands::NotRun { why: None };
        }
        let failed = outcome.steps.iter().position(|s| s.ok == Some(false)).unwrap_or_default();
        match self.changed(ran, place) {
            Some(since) => Stands::Outdated { since, passed: outcome.passed },
            None if outcome.passed => Stands::Passed,
            None => Stands::Failed { at: failed.checked_rem(steps).unwrap_or(failed) },
        }
    }
}

impl App {
    /// The tests of the project as they are now.
    pub(super) fn tests_now(&self) -> TestsNow<'_> {
        let mut marks: BTreeMap<&str, Vec<Mark>> = BTreeMap::new();
        for Entry { script, mark, .. } in &self.simulation.script.tests {
            marks.entry(script.test.as_str()).or_default().push(*mark);
        }
        TestsNow { marks, today: self.simulation.today.as_ref() }
    }

    /// Reads how the drawing and the settings are now.
    pub(super) fn read_today(&mut self) {
        let Some(drawing) = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.drawing_at()).ok()) else { return };
        let setup = self.simulation_view().setup;
        let settings = match &self.simulation.today {
            Some(was) if was.setup == setup => was.settings,
            Some(_) | None => Mark::of_settings(&setup),
        };
        self.simulation.today = Some(Today { drawing, setup, settings });
    }

    /// How the test at `place` stands.
    pub(super) fn stands(&self, place: usize) -> Stands {
        let editor = &self.simulation.script;
        let Some(entry) = editor.tests.get(place) else { return Stands::NotRun { why: None } };
        if let Some(at) = editor.at.filter(|_| place == editor.open) {
            return Stands::Running { at };
        }
        if let Some(at) = entry.stopped {
            return Stands::Stopped { at };
        }
        let (Some(ran), Some(today)) = (&entry.kept.ran, &self.simulation.today) else { return Stands::NotRun { why: entry.not_run.clone() } };
        let is_passed = ran.failed_at.is_none();
        match (ran.on.changed(&today.test(entry.mark)), ran.failed_at) {
            (Some(since), _) => Stands::Outdated { since, passed: is_passed },
            (None, None) => Stands::Passed,
            (None, Some(at)) => Stands::Failed { at },
        }
    }

    /// How the test that is open stands.
    pub(super) fn open_stands(&self) -> Stands {
        self.stands(self.simulation.script.open)
    }

    /// What came of the steps of the test that is open, or comes of them now. `None` too where that does not count any more.
    pub(super) fn open_outcome(&self) -> Option<Arc<Outcome>> {
        let editor = &self.simulation.script;
        match self.open_stands() {
            Stands::Running { .. } => editor.outcome.clone(),
            Stands::Passed | Stands::Failed { .. } | Stands::Stopped { .. } => editor.tests.get(editor.open)?.outcome.clone(),
            Stands::NotRun { .. } | Stands::Outdated { .. } => None,
        }
    }

    /// What `tests` run on now.
    pub(super) fn tests_on(&mut self, tests: &[ecad_simulation::script::Script]) -> Option<RanOn> {
        let settings = self.simulation_view().setup;
        self.project.clone()?.read(&mut self.cad.session, |p, _| p.tests_on(tests, &settings)).ok()
    }
}

/// Those of `tests` that a result of one called `name` and marked `mark` is of: where several are called so, the one that did run.
pub(super) fn of_result<'t>(tests: &'t mut [Entry], name: &str, mark: Mark) -> impl Iterator<Item = &'t mut Entry> {
    let is_it = tests.iter().any(|t| t.script.test == name && t.mark == mark);
    tests.iter_mut().filter(move |t| t.script.test == name && (!is_it || t.mark == mark))
}
