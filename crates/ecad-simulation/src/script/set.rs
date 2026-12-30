//! Several tests in one file, and what comes of them.
//!
//! # Semantics
//! - They share a setup. What is given beside them comes first, then what a test says itself, then what they share.
//! - Everything in it is held against the circuit before the first test runs.
//! - Each test begins anew. One that fails does not stop the rest.
//! - A test is known by its name, so that no two have the same.
//! - Whoever runs those that can run of several says of each other one why it did not ([`NotRun`]). It never counts as passed.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::super::model::Figures;
use super::super::run::Run;
use super::super::said::Said;
use super::super::setup::{Basis, GivenSetup, Setup};
use super::json::{Read, Written};
use super::strict;
use super::{Given, Ground, Outcome, Refusal, Runner, Script, both};
use ecad_electrical::checks::Sentence;

/// The most tests in one file.
pub const MOST_TESTS: usize = 200;

/// Several tests of a circuit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TestSet {
    /// Of them all.
    pub setup: Setup,
    pub tests: Vec<Script>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Format {
    #[serde(rename = "ecad-tests/1")]
    One,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadSet {
    #[serde(rename = "format")]
    _format: Format,
    #[serde(default)]
    setup: GivenSetup,
    tests: Vec<Value>,
}

#[derive(Serialize)]
struct WrittenSet<'s> {
    format: Format,
    #[serde(skip_serializing_if = "Setup::is_usual")]
    setup: &'s Setup,
    tests: Vec<Written<'s>>,
}

/// What came of several tests.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetOutcome {
    pub format: SetOutcomeFormat,
    /// How many passed.
    pub passed: usize,
    /// How the circuit began, but for what a test says itself ([`Outcome::setup`]).
    #[serde(default, skip_serializing_if = "Setup::is_usual")]
    pub setup: Setup,
    pub tests: Vec<Outcome>,
    /// Those that were to run with them and could not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_run: Vec<NotRun>,
}

/// A test that was to run with others and could not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotRun {
    /// Its name.
    pub test: String,
    /// All that is in its way.
    pub why: Vec<String>,
    /// What each of `why` says, for a screen in another language.
    #[serde(skip)]
    pub said: Vec<Said>,
}

impl NotRun {
    pub fn new(test: &str, why: Vec<Sentence>) -> NotRun {
        NotRun { test: test.to_string(), why: why.iter().map(Sentence::english).collect(), said: why.into_iter().map(Said::from).collect() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetOutcomeFormat {
    #[serde(rename = "ecad-tests-result/1")]
    One,
}

impl TestSet {
    /// Reads several tests.
    ///
    /// # Errors
    /// [`Refusal`] when it is no JSON of tests, or with all that has something in it that is not known.
    pub fn from_json(text: &str) -> Result<TestSet, Refusal> {
        let whole = strict::read(text)?;
        let set = read(&whole.value)?;
        whole.refuse_twice()?;
        let (setup, tests) = both(set.setup.read(), set.each(Read::script))?;
        Ok(TestSet { setup, tests })
    }

    /// The tests as a person reads them.
    ///
    /// # Errors
    /// None that a test can cause; it is passed on as `serde_json` gives it.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(&self.written())
    }

    /// The file of `test` alone, for a place that has its name beside it: in the file that is blank, so that it stands once.
    ///
    /// # Errors
    /// As [`TestSet::to_json`].
    pub fn to_keep(test: &Script) -> serde_json::Result<String> {
        TestSet { setup: Setup::default(), tests: vec![Script { test: String::new(), ..test.clone() }] }.to_json()
    }

    fn written(&self) -> WrittenSet<'_> {
        WrittenSet { format: Format::One, setup: &self.setup, tests: self.tests.iter().map(Script::written_in_a_set).collect() }
    }
}

fn read(value: &Value) -> Result<ReadSet, Refusal> {
    let set = ReadSet::deserialize(value).map_err(|e| Refusal::NotATest(e.to_string()))?;
    if set.tests.len() > MOST_TESTS {
        return Err(Refusal::TooManyTests(set.tests.len()));
    }
    let (mut names, mut twice) = (BTreeSet::new(), BTreeSet::new());
    for name in set.tests.iter().filter_map(|t| t.get("test")?.as_str()) {
        if !names.insert(name) {
            twice.insert(name.to_string());
        }
    }
    if twice.is_empty() { Ok(set) } else { Err(Refusal::Twice(twice.into_iter().collect())) }
}

impl ReadSet {
    /// Something made of each test, or what is wrong with them.
    fn each<T>(&self, mut make: impl FnMut(&Read) -> Result<T, Refusal>) -> Result<Vec<T>, Refusal> {
        let (mut out, mut wrong) = (Vec::new(), Vec::new());
        for (i, test) in self.tests.iter().enumerate() {
            match Read::of_a_set(test).and_then(|test| make(&test)) {
                Ok(made) => out.push(made),
                Err(why) => {
                    let name = test.get("test").and_then(Value::as_str);
                    wrong.push((name.map_or_else(|| (i + 1).to_string(), str::to_string), why));
                }
            }
        }
        if wrong.is_empty() { Ok(out) } else { Err(Refusal::Tests(wrong)) }
    }
}

impl Given {
    /// `set` to be given to a command.
    ///
    /// # Errors
    /// None that a test can cause; it is passed on as `serde_json` gives it.
    pub fn of_set(set: &TestSet) -> serde_json::Result<Given> {
        serde_json::to_value(set.written()).map(Given)
    }

    /// Whether it says that it is several tests.
    pub fn is_set(&self) -> bool {
        self.0.get("format").is_some_and(|format| Format::deserialize(format).is_ok())
    }

    /// Reads several tests and holds them against the circuit, with what is given `beside` them.
    ///
    /// # Errors
    /// [`Refusal`] when it is not that, or with everything in it and beside it that is not known, names nothing, or does not fit what
    /// it names.
    pub fn begin_set(&self, on: &mut dyn Ground, beside: &GivenSetup) -> Result<SetRunner, Refusal> {
        let set = read(&self.0)?;
        let basis = match (beside.basis(on), set.setup.basis(on)) {
            (Some(first), Some(shared)) => first.over(shared),
            (None, _) | (_, None) => {
                let setups = both(beside.read_on(on), set.setup.read_on(on));
                both(setups, set.each(Read::script)).map(|_| Basis::default())?
            }
        };
        let setup = shared(on, &basis, beside, &set.setup);
        // A test is no worse for what is wrong with the setup of them all.
        let least = Setup { supply: basis.supply, kinds: basis.kinds, ..Setup::default() };
        let (above, under) = if let Ok(setup) = &setup { (beside, setup) } else { (&GivenSetup::default(), &least) };
        let tests = set.each(|test| test.begin(on, above, under).map(|_| ()));
        let (setup, _) = both(setup, tests)?;
        Ok(SetRunner { set, beside: beside.clone(), setup, outcomes: Vec::new() })
    }
}

/// The setup of them all with what is beside it, held against the circuit.
fn shared(on: &mut dyn Ground, basis: &Basis, beside: &GivenSetup, own: &GivenSetup) -> Result<Setup, Refusal> {
    let (circuit, names) = on.with(basis.supply, &basis.kinds);
    let run = Run::new(circuit.clone(), Figures::default());
    let (beside, own) = both(beside.read_for(&run, names), own.read_for(&run, names))?;
    let setup = Setup { kinds: basis.kinds.clone(), ..beside.over(&own, names) }.held(names);
    setup.begins(circuit, names).map(|_| setup)
}

/// Several tests being run, one after the other. A screen begins each, lets it run as it likes and says what came of it; else
/// [`SetRunner::run_to_end`] does all that.
#[derive(Debug, Clone)]
pub struct SetRunner {
    set: ReadSet,
    beside: GivenSetup,
    /// Of them all, with what is beside them.
    setup: Setup,
    outcomes: Vec<Outcome>,
}

impl SetRunner {
    /// The names of the tests, in order.
    pub fn names(&self) -> Vec<&str> {
        self.set.tests.iter().filter_map(|t| t.get("test")?.as_str()).collect()
    }

    /// The test after those that are [done](SetRunner::done). `None`: every one is.
    ///
    /// # Errors
    /// None on the ground they were held against.
    pub fn begin_next(&self, on: &mut dyn Ground) -> Result<Option<Runner>, Refusal> {
        let Some(test) = self.set.tests.get(self.outcomes.len()) else { return Ok(None) };
        Read::of_a_set(test)?.begin(on, &self.beside, &self.setup).map(Some)
    }

    /// Keeps what came of the test that was begun last.
    pub fn done(&mut self, mut outcome: Outcome) {
        if outcome.setup.as_ref() == Some(&self.setup) {
            outcome.setup = None;
        }
        self.outcomes.push(outcome);
    }

    /// What came of those that are done.
    pub fn outcome(&self) -> SetOutcome {
        let passed = self.outcomes.iter().filter(|o| o.passed).count();
        SetOutcome { format: SetOutcomeFormat::One, passed, setup: self.setup.clone(), tests: self.outcomes.clone(), not_run: Vec::new() }
    }

    /// Runs the rest of them.
    ///
    /// # Errors
    /// None on the ground they were held against.
    pub fn run_to_end(&mut self, on: &mut dyn Ground) -> Result<SetOutcome, Refusal> {
        while let Some(mut runner) = self.begin_next(on)? {
            self.done(runner.run_to_end());
        }
        Ok(self.outcome())
    }
}
