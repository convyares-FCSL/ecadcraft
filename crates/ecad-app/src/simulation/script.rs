//! The tests a person has for the circuit, the one that is open step by step, and what came of it when it ran.
//!
//! # Semantics
//! - **There is one place for them** ([`Editor`]): the section **Script** of Live and **Tests** of Manage show the same test.
//! - They are kept for the project as the window's own state, each as the text of its file, and are there again next time. One
//!   can be in the project as well ([`super::in_project`]), or in a file. A test says whether it is as those have it.
//! - A test is read and written by [`Script::from_json`] and [`Script::to_json`] alone, several by [`TestSet`]. Text that is no test is
//!   refused with each thing that is wrong at its step, and the test there was stays.
//! - A step whose thing the circuit does not have, or does not fit, is said at that step as soon as a circuit is tried. The test does not
//!   run then.
//! - The things of every test are held by their ids ([`App::hold_tests`]), so that a test follows a device that is called otherwise. They are
//!   filled in when a test comes in, before a circuit is tried or after.
//! - The settings of the project hold for a test where it does not say otherwise itself.
//! - While it runs on the page it is not changed, and the page is the test's ([`ecad_engine::simulation::tests`]).

use std::sync::Arc;

use ecad_engine::Project;
use ecad_engine::export::dxf;
use ecad_engine::simulation::drawn::refused_kinds;
use ecad_engine::simulation::results::{Mark, RanOn, TestAt};
use ecad_engine::simulation::{STEP_MS, Trial, tests};
use ecad_model::AttachmentId;
use ecad_model::objects::attachment::Attachment;
use ecad_simulation::script::{self, MOST_TESTS, Noted, Outcome, Refusal, Script, StepResult, TestSet};
use ecad_simulation::setup::Setup;
use ecad_text_macros::tr;
use serde::{Deserialize, Serialize};

use super::graph_time::Time;
use super::in_project::InProject;
use super::pickers::Picker;
use super::step_list::{List, Slot};
use super::words;
use crate::shell::app::App;
use crate::text::said;

/// What of a test goes into a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Test,
    /// What came of it.
    Outcome,
    /// Every test there is, with the settings.
    All,
    /// What Results shows: a run, or the last one of each test.
    Ran,
}

/// The tests of a project between two sessions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTests {
    pub tests: Vec<KeptTest>,
    /// The one that is open, by its place.
    pub open: usize,
}

impl KeptTests {
    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.tests.is_empty()
    }
}

/// A test as it is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptTest {
    /// The text of its file.
    pub text: String,
    /// A file has it like this.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub saved: bool,
    /// The project has it, as it is or otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_project: Option<InProject>,
    /// Its last run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ran: Option<KeptRan>,
}

/// How a test went, and on what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptRan {
    pub on: TestAt,
    /// The step that failed. `None`: it passed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed_at: Option<usize>,
}

/// What the section shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Steps,
    Json,
    Outcome,
}

/// Something wrong with a test, at a step of it or in the whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Wrong {
    pub(super) step: Option<usize>,
    pub(super) why: String,
    /// The drawing has no more what the step is about.
    pub(super) is_gone: bool,
    /// Nothing was picked for it yet.
    pub(super) is_open: bool,
}

impl Wrong {
    fn of(step: Option<usize>, why: String) -> Wrong {
        Wrong { step, why, is_gone: false, is_open: false }
    }
}

/// One of the tests.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Entry {
    pub(super) script: Script,
    pub(super) kept: KeptTest,
    /// The test as the project has it, once that is read.
    pub(super) theirs: Option<Script>,
    /// What its steps do ([`Mark::of_test`]).
    pub(super) mark: Mark,
    /// What came of it last, where that is known.
    pub(super) outcome: Option<Arc<Outcome>>,
    /// The step it was stopped at.
    pub(super) stopped: Option<usize>,
    /// Why it did not run with the others.
    pub(super) not_run: Option<String>,
    /// A person took its tick off in Results: it does not go into the PDF.
    pub(super) is_left_out: bool,
}

impl Entry {
    pub(super) fn new(script: Script, saved: bool) -> Entry {
        let text = script.to_json().unwrap_or_default();
        Entry::of(script, KeptTest { text, saved, ..KeptTest::default() })
    }

    fn of(script: Script, kept: KeptTest) -> Entry {
        Entry { mark: Mark::of_test(&script), script, kept, theirs: None, outcome: None, stopped: None, not_run: None, is_left_out: false }
    }

    /// The item of the project it is, where that was read.
    pub(super) fn known(&self) -> Option<(AttachmentId, Attachment)> {
        self.theirs.as_ref()?;
        self.kept.in_project.as_ref().map(|there| (there.id, there.kept.clone()))
    }

    /// Has it say `script`. What came of the one before stays, and counts again if that is put back; so does its place in the project.
    pub(super) fn put(&mut self, script: Script, saved: bool) {
        let was = std::mem::replace(self, Entry::new(script, saved));
        (self.kept.ran, self.outcome, self.is_left_out) = (was.kept.ran, was.outcome, was.is_left_out);
        (self.kept.in_project, self.theirs) = (was.kept.in_project, was.theirs);
        if was.mark == self.mark {
            (self.stopped, self.not_run) = (was.stopped, was.not_run);
        }
        self.compare();
    }

    /// Notes how it went, or that it came to nothing.
    pub(super) fn went(&mut self, ran: Option<KeptRan>, outcome: Option<Arc<Outcome>>) {
        (self.kept.ran, self.outcome, self.stopped, self.not_run) = (ran, outcome, None, None);
    }
}

/// The tests, and how the open one is shown.
#[derive(Debug)]
pub(crate) struct Editor {
    /// The project they are for.
    pub(super) of: Option<String>,
    /// At least one.
    pub(super) tests: Vec<Entry>,
    /// The one that is open, by its place.
    pub(super) open: usize,
    /// One with nothing in it.
    pub(super) none: Script,
    /// What a person is asked before a test is lost.
    pub(super) asking: Option<super::load::Asking>,
    /// The test as text, as a person may be changing it.
    pub(super) text: String,
    /// The text is not that of the test.
    pub(super) is_changed: bool,
    /// What the circuit does not have or does not take of the test.
    pub(super) wrong: Vec<Wrong>,
    /// Why the text was refused.
    pub(super) refused: Vec<Wrong>,
    /// Why a file was not read or written.
    pub(super) failed: Option<String>,
    /// What comes of the test that runs on the page, and what that runs on.
    pub(super) outcome: Option<Arc<Outcome>>,
    pub(super) runs_on: Option<RanOn>,
    /// How many of its steps are over, while it runs.
    pub(super) done: usize,
    /// The step it is at while it runs.
    pub(super) at: Option<usize>,
    pub(super) tab: Tab,
    /// The steps as they are shown.
    pub(super) list: List,
    /// The step that waits for what it is about.
    pub(super) slot: Option<Slot>,
    /// The blocks to add one from, while they are open.
    pub(super) picker: Option<Picker>,
    /// The steps before some were taken off, and how many those are, until something else is changed.
    pub(super) taken: Option<(Vec<Noted>, usize)>,
    /// The height of what stood under the steps in the last picture.
    pub(super) foot: f32,
}

impl Default for Editor {
    fn default() -> Editor {
        Editor {
            of: None,
            tests: vec![Entry::new(empty(), false)],
            open: 0,
            none: empty(),
            asking: None,
            text: String::new(),
            is_changed: false,
            wrong: Vec::new(),
            refused: Vec::new(),
            failed: None,
            outcome: None,
            runs_on: None,
            done: 0,
            at: None,
            tab: Tab::Steps,
            list: List::default(),
            slot: None,
            picker: None,
            taken: None,
            foot: 0.0,
        }
    }
}

pub(super) fn empty() -> Script {
    Script { test: String::new(), notes: None, repeat: 1, setup: Setup::default(), steps: Vec::new() }
}

/// What is wrong, step by step.
pub(super) fn wrongs(refusal: &Refusal) -> Vec<Wrong> {
    match refusal {
        Refusal::Several(all) => all.iter().flat_map(wrongs).collect(),
        Refusal::Steps(steps) => steps
            .iter()
            .map(|w| Wrong {
                step: w.step.checked_sub(1),
                why: said(&w.why.sentence()),
                is_gone: matches!(w.why, script::Wrong::Gone(_)),
                is_open: matches!(w.why, script::Wrong::NoThing),
            })
            .collect(),
        Refusal::Setup(_)
        | Refusal::NotATest(_)
        | Refusal::Repeats(_)
        | Refusal::TooMany(_)
        | Refusal::Twice(_)
        | Refusal::TooManyTests(_)
        | Refusal::Tests(_) => refusal.sentences().iter().map(|why| Wrong::of(None, said(why))).collect(),
    }
}

impl Editor {
    /// Writes what came of the steps from the one at place `from` on.
    pub(super) fn go_on(&mut self, from: usize, new: Vec<StepResult>) {
        if new.is_empty() {
            return;
        }
        self.done = from + new.len();
        if let Some(outcome) = &mut self.outcome {
            // Nobody else has it, so that nothing is copied but the first time.
            let steps = &mut Arc::make_mut(outcome).steps;
            steps.iter_mut().skip(from).zip(new).for_each(|(step, now)| *step = now);
        }
    }

    /// The test that is open.
    pub(super) fn script(&self) -> &Script {
        self.tests.get(self.open).map_or(&self.none, |t| &t.script)
    }

    /// Shows the test that is open as it is.
    fn show(&mut self) {
        self.text = self.tests.get(self.open).map(|t| t.kept.text.clone()).unwrap_or_default();
        (self.is_changed, self.failed, self.slot, self.picker) = (false, None, None, None);
        self.refused.clear();
    }

    /// A name that no test has: `name`, or that with a number.
    pub(super) fn free_name(&self, name: &str) -> String {
        let is_free = |name: &str| self.tests.iter().all(|t| t.script.test != name);
        if is_free(name) {
            return name.to_string();
        }
        // One of so many is free.
        (2..=self.tests.len() + 2).map(|n| format!("{name} ({n})")).find(|n| is_free(n)).unwrap_or_default()
    }

    /// The name offered for a file of it.
    pub(crate) fn file_name(&self, kept: Kept) -> String {
        let name = Some(self.script().test.trim()).filter(|n| !n.is_empty()).unwrap_or(tr!("simulation.script.file"));
        let name = match kept {
            Kept::Test => name.to_string(),
            Kept::All => tr!("simulation.tests.all_file").to_string(),
            Kept::Ran => tr!("simulation.results.file").to_string(),
            Kept::Outcome => tr!("simulation.script.result_file", name = name),
        };
        format!("{}.json", dxf::file_name("", "", &name).trim_end_matches(".dxf"))
    }
}

impl App {
    /// Reads what is kept for the project, where another project was before.
    pub(super) fn read_kept(&mut self) {
        let key = self.project_key();
        if self.simulation.script.of == key {
            return;
        }
        let views = key.as_ref().and_then(|k| self.shell.views.projects.get(k));
        let kept = views.map(|v| v.simulated_tests.clone()).unwrap_or_default();
        let read = |t: KeptTest| Some(Entry::of(Script::from_json(&t.text).ok()?, t));
        let mut editor = Editor { of: key, open: kept.open, ..Editor::default() };
        let tests: Vec<Entry> = kept.tests.into_iter().filter_map(read).collect();
        if !tests.is_empty() {
            editor.open = editor.open.min(tests.len() - 1);
            editor.tests = tests;
        } else {
            editor.open = 0;
        }
        editor.show();
        self.simulation.script = editor;
        let view = self.simulation_view();
        let s = &mut self.simulation;
        s.speed = view.speed.unwrap_or(1.0);
        s.step_ms = view.step_ms.unwrap_or(STEP_MS);
        s.shows = view.shows.unwrap_or_default();
        s.graph.time = Time::new(view.graph_time.unwrap_or_default());
        s.manage.forget();
        (s.giving, s.graph.over, s.check) = (None, None, Default::default());
        self.read_results();
    }

    /// Keeps the tests for the project as they are now.
    pub(super) fn keep_tests(&mut self) {
        let editor = &self.simulation.script;
        let is_none = editor.tests.iter().all(|t| t.script == editor.none);
        let kept = KeptTests { tests: editor.tests.iter().map(|t| t.kept.clone()).collect(), open: editor.open };
        if let Some(key) = self.project_key() {
            self.shell.views.projects.entry(key).or_default().simulated_tests = if is_none { KeptTests::default() } else { kept };
        }
    }

    /// `tests` with the id and the name each thing in them has now, in the drawing and in the circuit that is tried: that can have a supply
    /// which the drawing does not say.
    pub(super) fn held_tests(&mut self, tests: Vec<Script>) -> Vec<Script> {
        let settings = self.simulation_view().setup;
        let Some(reading) = self.drawn() else { return tests };
        let held = reading.drawn.held(&tests, &settings);
        if !self.simulation.is_on {
            return held;
        }
        self.trial(|_, t| held.iter().map(|test| t.held(test)).collect()).unwrap_or(held)
    }

    /// Holds the tests and the settings against the drawing, where that is another than last time or a trial began: each thing has its id from
    /// then on, and the name it has now. A test that says the same as before is as its file has it still, and so is what came of it.
    pub(super) fn hold_tests(&mut self) {
        if self.simulation.script.at.is_some() {
            return;
        }
        let Some(reading) = self.drawn() else { return };
        let trial = self.simulation.is_on.then_some(self.simulation.serial);
        let is_manage = self.manage_shown();
        if let Some((on, of, was_manage)) = &mut self.simulation.manage.held_on
            && Arc::ptr_eq(on, &reading)
            && *of == trial
        {
            // While nothing runs only Manage says what is wrong with a test.
            if std::mem::replace(was_manage, is_manage) != is_manage {
                self.check_script();
            }
            return;
        }
        let texts = |app: &App| app.simulation.script.tests.get(app.simulation.script.open).map(|t| t.kept.text.clone());
        let was_open = texts(self);
        self.follow_project_tests();
        let settings = self.simulation_view().setup;
        let held = reading.drawn.held_setup(&settings);
        if let Some(shared) = &mut self.simulation.manage.shared {
            shared.setup = reading.drawn.held_setup(&shared.setup);
        }
        if held != settings {
            if self.simulation.began == settings {
                self.simulation.began.clone_from(&held);
            }
            self.keep_simulation_view(|v| v.setup = held);
        }
        self.simulation.manage.held_on = Some((reading, trial, is_manage));
        let tests = self.simulation.script.tests.iter().map(|t| t.script.clone()).collect();
        let tests = self.held_tests(tests);
        let theirs = self.simulation.script.tests.iter().filter_map(|t| t.theirs.clone()).collect();
        let mut theirs = self.held_tests(theirs).into_iter();
        let editor = &mut self.simulation.script;
        for (entry, held) in editor.tests.iter_mut().zip(tests) {
            if entry.theirs.is_some() {
                entry.theirs = theirs.next();
            }
            if entry.script == held {
                continue;
            }
            // Ids alone are no change of a test, another name is.
            let saved = entry.kept.saved && entry.script.without_ids() == held.without_ids();
            (entry.kept.text, entry.kept.saved) = (held.to_json().unwrap_or_default(), saved);
            (entry.mark, entry.script) = (Mark::of_test(&held), held);
        }
        editor.tests.iter_mut().for_each(Entry::compare);
        let is_new = editor.tests.get(editor.open).map(|t| &t.kept.text) != was_open.as_ref();
        // Text that a person is changing stays.
        if is_new && !editor.is_changed {
            editor.text = editor.tests.get(editor.open).map(|t| t.kept.text.clone()).unwrap_or_default();
        }
        self.keep_tests();
        self.check_script();
    }

    /// Shows `script` in place of the test that is open, and keeps it. What came of that one stays, and counts again if it is put back.
    pub(super) fn set_script(&mut self, script: Script) {
        let script = self.held_tests(vec![script.clone()]).pop().unwrap_or(script);
        let editor = &mut self.simulation.script;
        let Some(entry) = editor.tests.get_mut(editor.open) else { return };
        if entry.script != script {
            entry.put(script, false);
        }
        editor.taken = None;
        editor.show();
        self.keep_tests();
        self.check_script();
    }

    /// Opens the test at `place`.
    pub(super) fn open_test(&mut self, place: usize) {
        let editor = &mut self.simulation.script;
        if place >= editor.tests.len() || editor.at.is_some() {
            return;
        }
        (editor.open, editor.taken, editor.tab) = (place, None, Tab::Steps);
        editor.list.forget();
        editor.show();
        self.keep_tests();
        self.check_script();
    }

    /// Adds `script` after the others and opens it. Whether there was room for it.
    pub(super) fn add_test(&mut self, script: Script, saved: bool) -> bool {
        self.simulation.manage.export.show_summary();
        let editor = &mut self.simulation.script;
        // One with nothing in it makes room.
        editor.tests.retain(|t| t.script != editor.none);
        if editor.tests.len() >= MOST_TESTS {
            editor.failed = Some(words::refusal(&Refusal::TooManyTests(editor.tests.len() + 1)));
            return false;
        }
        editor.tests.push(Entry::new(script, saved));
        self.open_test(self.simulation.script.tests.len() - 1);
        true
    }

    /// Drops the test at `place`.
    pub(super) fn drop_test(&mut self, place: usize) {
        // Those after it have another place then.
        self.simulation.manage.export.show_summary();
        let editor = &mut self.simulation.script;
        if place < editor.tests.len() {
            editor.tests.remove(place);
        }
        if editor.tests.is_empty() {
            editor.tests.push(Entry::new(empty(), false));
        }
        let open = editor.open.saturating_sub(usize::from(place < editor.open)).min(editor.tests.len() - 1);
        self.open_test(open);
    }

    /// Says at each step what the circuit tried does not have or take.
    pub(super) fn check_script(&mut self) {
        let (script, settings) = (self.simulation.script.script().clone(), self.simulation_view().setup);
        let on_trial = |p: &Project, t: &Trial| {
            let whole = t.over(&script, &settings);
            (p.wrong_kinds(&whole.setup.kinds), t.check_test(&whole))
        };
        let checked = match self.trial(on_trial) {
            Some(checked) => Some(checked),
            None => self.drawn().map(|d| (Vec::new(), d.drawn.check_test(&script, &settings))),
        };
        // Where nothing runs and nobody asked, only what is gone is said, and what is not picked yet: a supply can still come in.
        let is_quiet = !self.simulation.is_on && !self.manage_shown();
        let (kinds, checked) = checked.unwrap_or((Vec::new(), Ok(())));
        let steps = checked.err().map(|e| wrongs(&e)).unwrap_or_default();
        let is_mains = |w: &Wrong| {
            let id = w.step.and_then(|i| script.steps.get(i)?.step.what()?.id.as_ref());
            matches!(id, Some(ecad_engine::simulation::things::Kept::Mains(_)))
        };
        let is_told = |w: &Wrong| !is_quiet || w.is_open || (w.is_gone && !is_mains(w));
        self.simulation.script.wrong = wrongs(&refused_kinds(kinds)).into_iter().chain(steps).filter(is_told).collect();
    }

    /// Takes `text` as the test that is open. Whether it is one: else what is wrong is said and the test there was stays.
    pub fn take_test(&mut self, text: &str) -> bool {
        match Script::from_json(text) {
            Ok(script) => {
                // Whoever changed a name there and left its id means the name.
                let script = script.changed_from(self.simulation.script.script());
                self.set_script(script);
                self.simulation.script.tab = Tab::Steps;
                true
            }
            Err(refusal) => {
                let editor = &mut self.simulation.script;
                (editor.text, editor.is_changed, editor.tab) = (text.to_string(), true, Tab::Json);
                editor.refused = wrongs(&refusal);
                false
            }
        }
    }

    /// Writes the test, what came of it, or all of them, as the file at `path`.
    pub fn save_test(&mut self, kept: Kept, path: &str) {
        let settings = self.simulation_view().setup;
        // One test goes out with what it needs of the settings, so that it does elsewhere what it does here.
        let reading = if kept == Kept::Test { self.drawn() } else { None };
        let came = if kept == Kept::Ran { self.came_shown() } else { None };
        let editor = &self.simulation.script;
        let text = match kept {
            Kept::Test => match reading {
                Some(reading) => reading.drawn.over(editor.script(), &settings).to_json(),
                None => {
                    self.simulation.script.failed = Some(tr!("simulation.manage.busy").to_string());
                    return;
                }
            },
            Kept::All => {
                let tests: Vec<Script> = editor.tests.iter().map(|t| t.script.clone()).collect();
                let twice = twice(&tests);
                if !twice.is_empty() {
                    self.simulation.script.failed = Some(words::refusal(&Refusal::Twice(twice)));
                    return;
                }
                TestSet { setup: settings, tests }.to_json()
            }
            Kept::Outcome => match editor.tests.get(editor.open).and_then(|t| t.outcome.as_ref()) {
                Some(outcome) => serde_json::to_string_pretty(outcome.as_ref()),
                None => return,
            },
            Kept::Ran => match came {
                Some(came) => came.to_json(),
                None => return,
            },
        };
        let done = text.map_err(|e| e.to_string()).and_then(|text| tests::write_file(path, &text).map_err(|e| e.to_string()));
        let editor = &mut self.simulation.script;
        if done.is_ok() {
            let open = editor.open;
            let is_in = |i: usize| kept == Kept::All || (kept == Kept::Test && i == open);
            editor.tests.iter_mut().enumerate().filter(|(i, _)| is_in(*i)).for_each(|(_, t)| t.kept.saved = true);
        }
        editor.failed = done.err();
        self.keep_tests();
    }

    /// Runs the test on the pages, with the circuit as drawn. Begins a trial where there is none, or with another supply than the test's.
    pub fn run_test(&mut self) {
        let settings = self.simulation_view().setup;
        let script = self.simulation.script.script().clone();
        let test = &script.setup;
        // A test that says what comes in, or what a device is, is tried with that.
        let (supply, kinds) = (test.supply.or(settings.supply), super::kinds_over(&test.kinds, &settings.kinds));
        let is_so = self.simulation.is_on && self.simulation.kinds == kinds && (supply.is_none() || self.simulation.supply == supply);
        if !is_so {
            self.start_simulation_with(true, &Setup { supply, kinds, ..settings.clone() });
        }
        self.check_script();
        if !self.simulation.script.wrong.is_empty() {
            self.simulation.script.tab = Tab::Steps;
            return;
        }
        self.simulation.script.runs_on = self.tests_on(std::slice::from_ref(&script));
        self.simulation.held = None;
        self.simulation.mouse.close();
        (self.simulation.is_cutting, self.simulation.sources) = (false, false);
        let begun = self.trial_mut(|p| {
            p.trial_mut().map(|t| {
                t.begin_test(&t.over(&script, &settings))?;
                t.is_running = true;
                Ok::<(), Refusal>(())
            })
        });
        let editor = &mut self.simulation.script;
        editor.list.seen = None;
        match begun.flatten() {
            Some(Ok(())) => {
                editor.wrong.clear();
                (editor.outcome, editor.done) = (None, 0);
            }
            Some(Err(refusal)) => (editor.wrong, editor.tab) = (wrongs(&refusal), Tab::Steps),
            // The trial did not begin, and that was said.
            None => {}
        }
        self.read_simulation();
    }

    /// Ends the test where it is.
    pub fn stop_test(&mut self) {
        self.trial_mut(|p| p.trial_mut().map(Trial::end_test));
        self.read_simulation();
    }

    /// Why the test at `place` cannot run now.
    pub(super) fn test_cannot_run(&self, place: usize) -> Option<&'static str> {
        let editor = &self.simulation.script;
        if editor.tests.get(place).is_none_or(|t| t.script.steps.is_empty()) {
            Some(tr!("simulation.script.no_steps_to_run"))
        } else if editor.is_changed && place == editor.open {
            Some(tr!("simulation.script.text_first"))
        } else {
            None
        }
    }
}

/// The names that several of `tests` have.
pub(super) fn twice(tests: &[Script]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (i, test) in tests.iter().enumerate() {
        if tests.iter().take(i).any(|t| t.test == test.test) && !out.contains(&test.test) {
            out.push(test.test.clone());
        }
    }
    out
}
