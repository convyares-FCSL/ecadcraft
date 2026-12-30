//! What is different from an earlier result.
//!
//! # Semantics
//! - A test is the same as before when it has the same name.
//! - A test that fails in both fails at the same step when that says the same and is as many times that step from the beginning: a step
//!   put in before it is no difference, nor is another name for the same device.

use super::super::held::Kept;
use super::{Outcome, StepResult};

/// The step a test failed at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// Counted from 1, over all repeats.
    pub step: usize,
    pub result: StepResult,
}

/// A test that failed before and fails now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StillFails {
    pub test: String,
    pub before: Option<Failed>,
    pub now: Option<Failed>,
    /// It fails at another step than before.
    pub elsewhere: bool,
}

/// The tests that are not as they were, by name, in the order of the later result; those that are gone in the order of the earlier one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Compared {
    /// Those that were not there, whether or not they pass.
    pub new: Vec<String>,
    pub gone: Vec<String>,
    pub now_pass: Vec<String>,
    pub now_fail: Vec<String>,
    pub still_fail: Vec<StillFails>,
}

/// Compares two results: the tests of a [`SetOutcome`](super::SetOutcome), or a single one.
pub fn compare(before: &[Outcome], now: &[Outcome]) -> Compared {
    let mut out = Compared::default();
    for outcome in now {
        let test = outcome.test.clone();
        let Some(earlier) = before.iter().find(|o| o.test == test) else {
            out.new.push(test);
            continue;
        };
        match (earlier.passed, outcome.passed) {
            (true, true) => {}
            (false, true) => out.now_pass.push(test),
            (true, false) => out.now_fail.push(test),
            (false, false) => {
                let elsewhere = place(earlier) != place(outcome);
                out.still_fail.push(StillFails { test, before: failed(earlier), now: failed(outcome), elsewhere });
            }
        }
    }
    let is_gone = |o: &&Outcome| !now.iter().any(|n| n.test == o.test);
    out.gone = before.iter().filter(is_gone).map(|o| o.test.clone()).collect();
    out
}

fn failed(of: &Outcome) -> Option<Failed> {
    let place = of.steps.iter().position(|s| s.ok == Some(false))?;
    Some(Failed { step: place + 1, result: of.steps.get(place)?.clone() })
}

/// What a step says without the name of what it is about, and that: its id, or its name where it has none.
#[derive(PartialEq)]
struct Meant<'s> {
    says: String,
    id: Option<&'s Kept>,
    name: Option<&'s str>,
}

impl Meant<'_> {
    fn of(step: &StepResult) -> Meant<'_> {
        let name = step.what.as_deref();
        let says = name.map_or_else(|| step.step.clone(), |name| step.step.replacen(name, "", 1));
        Meant { says, id: step.id.as_ref(), name: name.filter(|_| step.id.is_none()) }
    }
}

/// The step it failed at, and how many like it came before.
fn place(of: &Outcome) -> Option<(Meant<'_>, usize)> {
    let place = of.steps.iter().position(|s| s.ok == Some(false))?;
    let step = Meant::of(of.steps.get(place)?);
    let before = of.steps.iter().take(place).filter(|s| Meant::of(s) == step).count();
    Some((step, before))
}
