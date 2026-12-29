//! The test a person builds for the circuit, step by step, and what came of it when it ran.
//!
//! # Semantics
//! - The test last open is kept for the project as the window's own state, as the text of its file, and is there again next time. The
//!   project knows nothing of it: a file is how it is given to someone else.
//! - It is read and written by [`Script::from_json`] and [`Script::to_json`] alone. Text that is no test is refused with each thing that
//!   is wrong at its step, and the test there was stays.
//! - A step whose thing the circuit does not have, or does not fit, is said at that step as soon as a circuit is tried. The test does not
//!   run then.
//! - While it runs it is not changed, and the page is the test's ([`ecad_engine::simulation::tests`]).

use std::sync::Arc;

use ecad_electrical::circuits::simulation::script::{Outcome, Refusal, Script, Step};
use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_engine::export::dxf;
use ecad_engine::simulation::{Trial, tests};
use ecad_text_macros::tr;

use crate::shell::app::App;

/// How long a step waits that was just added.
const WAIT_MS: u32 = 500;

/// What of a test goes into a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Test,
    /// What came of it.
    Outcome,
}

/// What the section shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Steps,
    Json,
    Outcome,
}

/// How the note is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Note {
    /// In one line.
    #[default]
    Shown,
    /// To be typed in from now on.
    Opened,
    Typed,
}

/// Something wrong with a test, at a step of it or in the whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Wrong {
    pub(super) step: Option<usize>,
    pub(super) why: String,
}

/// The test and how it is shown.
#[derive(Debug)]
pub(crate) struct Editor {
    /// The project it is for.
    pub(super) of: Option<String>,
    pub(super) script: Script,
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
    pub(super) outcome: Option<Arc<Outcome>>,
    /// The step it is at while it runs.
    pub(super) at: Option<usize>,
    pub(super) tab: Tab,
    /// The number being typed over: its step, its place there and the text so far.
    pub(super) typing: Option<(usize, usize, String)>,
    /// The step that was brought into sight last.
    pub(super) seen: Option<usize>,
    pub(super) note: Note,
    /// Where the steps ended in the last picture, and the height of what stood under them.
    pub(super) grown_to: f32,
    pub(super) foot: f32,
}

impl Default for Editor {
    fn default() -> Editor {
        Editor {
            of: None,
            script: empty(),
            text: String::new(),
            is_changed: false,
            wrong: Vec::new(),
            refused: Vec::new(),
            failed: None,
            outcome: None,
            at: None,
            tab: Tab::Steps,
            typing: None,
            seen: None,
            note: Note::Shown,
            grown_to: 0.0,
            foot: 0.0,
        }
    }
}

fn empty() -> Script {
    Script { test: String::new(), notes: None, repeat: 1, setup: Setup::default(), steps: Vec::new() }
}

/// What is wrong, step by step.
fn wrongs(refusal: &Refusal) -> Vec<Wrong> {
    match refusal {
        Refusal::Several(all) => all.iter().flat_map(wrongs).collect(),
        Refusal::Steps(steps) => steps.iter().map(|w| Wrong { step: w.step.checked_sub(1), why: w.why.to_string() }).collect(),
        Refusal::Setup(all) => all.iter().map(|w| Wrong { step: None, why: w.to_string() }).collect(),
        Refusal::NotATest(_) | Refusal::Repeats(_) | Refusal::TooMany(_) | Refusal::Twice(_) | Refusal::TooManyTests(_) | Refusal::Tests(_) => {
            vec![Wrong { step: None, why: refusal.to_string() }]
        }
    }
}

impl Editor {
    fn show(&mut self, script: Script) {
        self.text = script.to_json().unwrap_or_default();
        self.script = script;
        (self.is_changed, self.typing, self.failed) = (false, None, None);
        self.refused.clear();
    }

    /// The name offered for a file of it.
    pub(crate) fn file_name(&self, kept: Kept) -> String {
        let name = Some(self.script.test.trim()).filter(|n| !n.is_empty()).unwrap_or(tr!("simulation.script.file"));
        let name = match kept {
            Kept::Test => name.to_string(),
            Kept::Outcome => tr!("simulation.script.result_file", name = name),
        };
        format!("{}.json", dxf::file_name("", "", &name).trim_end_matches(".dxf"))
    }
}

impl App {
    /// Has the test of the project shown, where another project was before.
    pub(super) fn read_script(&mut self) {
        let key = self.project_key();
        if self.simulation.script.of == key {
            return;
        }
        let kept = key.as_ref().and_then(|k| self.shell.views.projects.get(k)?.simulated_test.clone());
        let mut editor = Editor { of: key, ..Editor::default() };
        editor.show(kept.and_then(|text| Script::from_json(&text).ok()).unwrap_or_else(empty));
        self.simulation.script = editor;
    }

    /// Shows `script` and keeps it for the project. What came of another one is gone.
    pub(super) fn set_script(&mut self, script: Script) {
        let editor = &mut self.simulation.script;
        if editor.script.steps != script.steps || editor.script.repeat != script.repeat {
            editor.outcome = None;
        }
        editor.show(script);
        let text = (editor.script != empty()).then(|| editor.text.clone());
        if let Some(key) = self.project_key() {
            self.shell.views.projects.entry(key).or_default().simulated_test = text;
        }
        self.check_script();
    }

    /// Says at each step what the circuit tried does not have or take.
    pub(super) fn check_script(&mut self) {
        let script = self.simulation.script.script.clone();
        let checked = self.trial(|p, t| (p.wrong_kinds(&script.setup.kinds), t.check_test(&script)));
        let (kinds, checked) = checked.unwrap_or((Vec::new(), Ok(())));
        let steps = checked.err().map(|e| wrongs(&e)).unwrap_or_default();
        self.simulation.script.wrong = kinds.into_iter().map(|why| Wrong { step: None, why }).chain(steps).collect();
    }

    pub(super) fn add_step(&mut self, step: Step) {
        let mut script = self.simulation.script.script.clone();
        script.steps.push(step.into());
        self.set_script(script);
    }

    pub(super) fn add_wait(&mut self) {
        self.add_step(Step::Wait { ms: WAIT_MS });
    }

    /// Takes `text` as the test. Whether it is one: else what is wrong is said and the test there was stays.
    pub fn take_test(&mut self, text: &str) -> bool {
        match Script::from_json(text) {
            Ok(script) => {
                self.set_script(script);
                self.simulation.script.outcome = None;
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

    /// Reads the test in the file at `path`.
    pub fn load_test(&mut self, path: &str) {
        self.simulation.script.failed = None;
        match tests::read_file(path) {
            Ok(text) => _ = self.take_test(&text),
            Err(why) => self.simulation.script.failed = Some(why.to_string()),
        }
    }

    /// Writes the test, or what came of it, as the file at `path`.
    pub fn save_test(&mut self, kept: Kept, path: &str) {
        let editor = &self.simulation.script;
        let text = match (kept, &editor.outcome) {
            (Kept::Test, _) => editor.script.to_json(),
            (Kept::Outcome, Some(outcome)) => serde_json::to_string_pretty(outcome.as_ref()),
            (Kept::Outcome, None) => return,
        };
        let done = text.map_err(|e| e.to_string()).and_then(|text| tests::write_file(path, &text).map_err(|e| e.to_string()));
        self.simulation.script.failed = done.err();
    }

    /// Runs the test on the pages, with the circuit as drawn. Begins a trial where there is none, or with another supply than the test's.
    pub fn run_test(&mut self) {
        // A test that says what comes in, or what a device is, is tried with that.
        let setup = &self.simulation.script.script.setup;
        let has_kinds = self.simulation.kinds == setup.kinds;
        match setup.supply.or(self.simulation.supply) {
            supply if self.simulation.is_on && !(has_kinds && self.simulation.supply == supply) => self.start_simulation_with(true, supply),
            Some(supply) if !self.simulation.is_on => self.start_simulation_with(true, Some(supply)),
            Some(_) | None if !self.simulation.is_on => self.start_simulation(true),
            Some(_) | None => {}
        }
        self.check_script();
        if !self.simulation.script.wrong.is_empty() {
            self.simulation.script.tab = Tab::Steps;
            return;
        }
        self.simulation.held = None;
        self.simulation.mouse.close();
        (self.simulation.is_cutting, self.simulation.sources) = (false, false);
        let script = self.simulation.script.script.clone();
        let begun = self.trial_mut(|p| {
            p.trial_mut().map(|t| {
                t.begin_test(&script)?;
                t.is_running = true;
                Ok::<(), Refusal>(())
            })
        });
        let editor = &mut self.simulation.script;
        editor.seen = None;
        match begun.flatten() {
            Some(Ok(())) => editor.wrong.clear(),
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

    /// Why the test cannot run now.
    pub(super) fn test_cannot_run(&self) -> Option<&'static str> {
        let editor = &self.simulation.script;
        if editor.script.steps.is_empty() {
            Some(tr!("simulation.script.no_steps_to_run"))
        } else if editor.is_changed {
            Some(tr!("simulation.script.text_first"))
        } else {
            None
        }
    }
}
