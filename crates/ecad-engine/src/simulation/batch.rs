//! Tests run without a page, a little at a time.
//!
//! # Semantics
//! - They run on the drawing as it was when they were begun ([`Drawn`]), whatever is shown or changed meanwhile.
//! - Whoever shows them gives them some time in each frame ([`Batch::go_on`]). Dropped, they stop, and nothing came of them.
//! - The setup of the project goes under that of each test: where both say the same thing the test is heard.
//! - **Of several every one runs that can.** Of each other one is said why it did not ([`NotRun`]); it holds up none of the rest.
//! - A test that takes longer than [`LIMIT_MS`] fails, as everywhere.
//! - What is kept beside each outcome, its graph above all, is recorded as it runs ([`Batch::take_beside`]).

use std::time::{Duration, Instant};

use ecad_electrical::checks::Sentence;
use ecad_electrical::circuits::simulation::script::{Ground, LIMIT_MS, NotRun, Outcome, Refusal, Runner, Script, SetOutcome, SetOutcomeFormat};
use ecad_electrical::circuits::simulation::setup::Setup;

use super::beside::{Beside, Follow};
use super::drawn::Drawn;
use super::graph::GraphRow;
use super::results::Came;

/// The time of the circuit that passes between two looks at the clock.
const STEP_MS: u32 = 5;

/// One test, or several one after the other, being run.
#[derive(Debug)]
pub struct Batch {
    ground: Drawn,
    settings: Setup,
    tests: Vec<Script>,
    not_run: Vec<NotRun>,
    outcomes: Vec<Outcome>,
    beside: Vec<Beside>,
    /// The rows of the graph the person has.
    rows: Vec<GraphRow>,
    /// The one that runs, and what it does.
    runner: Option<(Runner, Follow)>,
    /// It is a single one, that was asked for alone.
    is_one: bool,
}

impl Batch {
    /// `script` with `settings` under its own setup, and `rows` for its graph.
    ///
    /// # Errors
    /// [`Refusal`] with everything in it that the drawing does not have or take.
    pub fn one(mut ground: Drawn, script: &Script, settings: &Setup, rows: &[GraphRow]) -> Result<Batch, Refusal> {
        let runner = Some(begin(&mut ground, script, settings, rows)?);
        let (tests, rows) = (vec![script.clone()], rows.to_vec());
        let (not_run, outcomes, beside) = (Vec::new(), Vec::new(), Vec::new());
        Ok(Batch { ground, settings: settings.clone(), tests, not_run, outcomes, beside, rows, runner, is_one: true })
    }

    /// Those of `tests` that can run, each with `settings` under its own setup, and `rows` for its graph.
    pub fn all(mut ground: Drawn, tests: &[Script], settings: &Setup, rows: &[GraphRow]) -> Batch {
        let (mut can, mut not_run) = (Vec::new(), Vec::new());
        for test in tests {
            let has_twin = tests.iter().filter(|other| other.test == test.test).count() > 1;
            let why = cannot_run(&mut ground, test, has_twin, settings);
            if why.is_empty() { can.push(test.clone()) } else { not_run.push(NotRun::new(&test.test, why)) }
        }
        let (settings, rows, outcomes, beside) = (settings.clone(), rows.to_vec(), Vec::new(), Vec::new());
        Batch { ground, settings, tests: can, not_run, outcomes, beside, rows, runner: None, is_one: false }
    }

    /// Those that can run, in their order.
    pub fn tests(&self) -> &[Script] {
        &self.tests
    }

    /// Those that cannot, and why.
    pub fn not_run(&self) -> &[NotRun] {
        &self.not_run
    }

    /// How many are done, and how many there are.
    pub fn count(&self) -> [usize; 2] {
        [self.outcomes.len(), self.tests.len()]
    }

    /// The one that runs.
    pub fn name(&self) -> &str {
        self.tests.get(self.outcomes.len()).map_or("", |test| test.test.as_str())
    }

    /// Goes on for about `slice`. What came of them, once all are done.
    ///
    /// # Errors
    /// None on the drawing they were held against.
    pub fn go_on(&mut self, slice: Duration) -> Result<Option<Came>, Refusal> {
        let since = Instant::now();
        loop {
            if self.runner.is_none() {
                let Some(next) = self.tests.get(self.outcomes.len()) else { return Ok(Some(self.came())) };
                self.runner = Some(begin(&mut self.ground, next, &self.settings, &self.rows)?);
            }
            if let Some(outcome) = self.step() {
                let of = self.tests.len();
                self.beside.extend(self.runner.take().map(|(_, follow)| follow.beside(&outcome, of)));
                if self.is_one {
                    return Ok(Some(Came::One(outcome)));
                }
                self.outcomes.push(outcome);
            }
            if since.elapsed() >= slice {
                return Ok(None);
            }
        }
    }

    /// What is kept beside each outcome, in their order, once all are done.
    pub fn take_beside(&mut self) -> Vec<Beside> {
        std::mem::take(&mut self.beside)
    }

    /// What came of several.
    fn came(&self) -> Came {
        let mut tests = self.outcomes.clone();
        for test in &mut tests {
            // What they share is said once.
            test.setup.take_if(|own| *own == self.settings);
        }
        let passed = tests.iter().filter(|test| test.passed).count();
        Came::Set(SetOutcome { format: SetOutcomeFormat::One, passed, setup: self.settings.clone(), tests, not_run: self.not_run.clone() })
    }

    /// Lets the one that runs go on a little. What came of it, once it is over.
    fn step(&mut self) -> Option<Outcome> {
        let (runner, follow) = self.runner.as_mut()?;
        if runner.run().now_ms() >= LIMIT_MS {
            return Some(runner.run_to_end());
        }
        runner.advance_with(STEP_MS, |now| follow.take(now));
        runner.is_over().then(|| runner.outcome())
    }
}

/// All that keeps `test` from running on `ground`, with `settings` under its own setup. None: it can run.
pub fn cannot_run(ground: &mut Drawn, test: &Script, has_twin: bool, settings: &Setup) -> Vec<Sentence> {
    if test.steps.is_empty() {
        vec![Sentence::new("it has no steps yet")]
    } else if has_twin {
        vec![Sentence::new("another test has this name")]
    } else {
        begin(ground, test, settings, &[]).err().map(|refusal| refusal.sentences()).unwrap_or_default()
    }
}

/// `script` ready to run on `ground`, with `settings` under its own setup, and what follows it for its graph.
fn begin(ground: &mut Drawn, script: &Script, settings: &Setup, rows: &[GraphRow]) -> Result<(Runner, Follow), Refusal> {
    let whole = ground.over(script, settings);
    ground.check_kinds(&whole.setup.kinds)?;
    let (circuit, names) = ground.with(whole.setup.supply, &whole.setup.kinds);
    let runner = Runner::new(circuit, &Setup::default(), whole.clone(), names)?;
    let follow = Follow::new(whole, runner.run(), names, rows);
    Ok((runner, follow))
}
