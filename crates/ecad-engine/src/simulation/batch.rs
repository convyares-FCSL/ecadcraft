//! Tests run without a page, a little at a time.
//!
//! # Semantics
//! - They run on the drawing as it was when they were begun ([`Drawn`]), whatever is shown or changed meanwhile.
//! - Whoever shows them gives them some time in each frame ([`Batch::go_on`]). Dropped, they stop, and nothing came of them.
//! - The setup of the project goes under that of each test: where both say the same thing the test is heard.
//! - A test that takes longer than [`LIMIT_MS`] fails, as everywhere.

use std::time::{Duration, Instant};

use ecad_electrical::circuits::simulation::script::{Given, Ground, LIMIT_MS, Outcome, Refusal, Runner, Script, SetRunner, TestSet};
use ecad_electrical::circuits::simulation::setup::{GivenSetup, Setup};

use super::drawn::Drawn;
use super::results::Came;

/// The time of the circuit that passes between two looks at the clock.
const STEP_MS: u32 = 5;

/// One test, or several one after the other, being run.
#[derive(Debug)]
pub struct Batch {
    ground: Drawn,
    /// `None`: a single one.
    set: Option<SetRunner>,
    runner: Option<Runner>,
    names: Vec<String>,
    done: usize,
}

impl Batch {
    /// `script` with `settings` under its own setup.
    ///
    /// # Errors
    /// [`Refusal`] with everything in it that the drawing does not have or take.
    pub fn one(mut ground: Drawn, script: &Script, settings: &Setup) -> Result<Batch, Refusal> {
        let supply = script.setup.supply.or(settings.supply);
        ground.with(supply);
        let whole = ground.over(script, settings);
        let (circuit, names) = ground.with(supply);
        let runner = Runner::new(circuit, &Setup::default(), whole, names)?;
        Ok(Batch { ground, set: None, runner: Some(runner), names: vec![script.test.clone()], done: 0 })
    }

    /// Every test of `set`.
    ///
    /// # Errors
    /// As [`Batch::one`], and two tests with one name.
    pub fn all(mut ground: Drawn, set: &TestSet) -> Result<Batch, Refusal> {
        let given = Given::of_set(set).map_err(|e| Refusal::NotATest(e.to_string()))?;
        let runner = given.begin_set(&mut ground, &GivenSetup::default())?;
        let names = runner.names().into_iter().map(str::to_string).collect();
        Ok(Batch { ground, set: Some(runner), runner: None, names, done: 0 })
    }

    /// How many are done, and how many there are.
    pub fn count(&self) -> [usize; 2] {
        [self.done, self.names.len()]
    }

    /// The one that runs.
    pub fn name(&self) -> &str {
        self.names.get(self.done).map_or("", String::as_str)
    }

    /// Goes on for about `slice`. What came of them, once all are done.
    ///
    /// # Errors
    /// None on the drawing they were held against.
    pub fn go_on(&mut self, slice: Duration) -> Result<Option<Came>, Refusal> {
        let since = Instant::now();
        loop {
            if self.runner.is_none() {
                let next = if let Some(set) = &self.set { set.begin_next(&mut self.ground)? } else { None };
                let Some(next) = next else { return Ok(self.set.as_ref().map(|set| Came::Set(set.outcome()))) };
                self.runner = Some(next);
            }
            if let Some(outcome) = self.step() {
                self.done += 1;
                self.runner = None;
                match &mut self.set {
                    Some(set) => set.done(outcome),
                    None => return Ok(Some(Came::One(outcome))),
                }
            }
            if since.elapsed() >= slice {
                return Ok(None);
            }
        }
    }

    /// Lets the one that runs go on a little. What came of it, once it is over.
    fn step(&mut self) -> Option<Outcome> {
        let runner = self.runner.as_mut()?;
        if runner.run().now_ms() >= LIMIT_MS {
            return Some(runner.run_to_end());
        }
        runner.advance(STEP_MS);
        runner.is_over().then(|| runner.outcome())
    }
}
