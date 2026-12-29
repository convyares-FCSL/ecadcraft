//! Tests a person builds step by step, and what comes of them.
//!
//! # Semantics
//! - A test is a list of steps: do something to a thing, wait, or check how a thing stands. The same test is built by clicking,
//!   written by hand, and run by the screen, an agent or the command line.
//! - It is saved as JSON ([`Script::from_json`], [`Script::to_json`]), each step one flat object, and so is its [`Outcome`].
//! - The things are named as on the drawing ([`Names`](super::model::Names)). A name nobody knows, and a step that does not fit
//!   its thing, are said before anything runs.
//! - A check with no time looks at once. `within_ms` gives it so long to come true, `for_ms` has it stay true that long, and with
//!   both it comes true in the first and then stays for the second.
//! - The test stops at the first step that fails. Repeated, it goes on from where the circuit stands, not from the beginning.
//! - It begins at time 0 with the circuit as drawn, or as its [`Setup`] has it. What is given beside a test ([`Setup::over`]) comes
//!   before what the test says itself.
//! - Several tests are a [`TestSet`], in one file with the setup they share. Each begins anew, and one that fails does not stop the rest.
//! - [`compare`] tells what is different from an earlier result, and [`steps_for`] which steps fit a thing.
//!
//! # Example
//! ```
//! use ecad_electrical::circuits::simulation::script::Script;
//!
//! let test = r#"{ "format": "ecad-test/1", "test": "start", "steps": [
//!     { "do": "press", "what": "-S1" }, { "check": "-K1", "is": "on", "within_ms": 200 } ] }"#;
//! let script = Script::from_json(test).unwrap();
//! assert_eq!(script.steps[1].step.to_string(), "check -K1 is on within 200 ms");
//! ```
//!
//! Excluded: the program of a PLC. A test sets its outputs.

mod additions;
mod compare;
mod ground;
mod json;
pub(super) mod looks;
pub(super) mod plan;
mod runner;
pub(super) mod schema;
mod set;
mod words;

pub use additions::steps_for;
pub use compare::{Compared, Failed, StillFails, compare};
pub use ground::{Drawing, Fixed, Ground};
pub use json::Given;
pub(super) use json::{Words, plain, step as read_step};
pub use runner::{LIMIT_MS, Outcome, OutcomeFormat, Runner, StepResult, Told};
pub use set::{MOST_TESTS, SetOutcome, SetOutcomeFormat, SetRunner, TestSet};

use std::fmt;

use serde::Serialize;

use ecad_model::naming::words::unknown_word_message;

use super::run::Fault;
use super::setup::{Setup, WrongSetup};

/// The most times a test is repeated.
pub const MOST_REPEATS: u32 = 1_000;
/// The most steps a test goes through, with all its repeats.
pub const MOST_STEPS: usize = 100_000;

/// A test.
#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    /// Its name.
    pub test: String,
    pub notes: Option<String>,
    /// How many times its steps are gone through, from 1 to [`MOST_REPEATS`].
    pub repeat: u32,
    /// How the circuit begins, where that is not as drawn.
    pub setup: Setup,
    pub steps: Vec<Noted>,
}

/// A step with a person's note on it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Noted {
    #[serde(flatten)]
    pub step: Step,
    /// It is given back with what came of the step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl From<Step> for Noted {
    fn from(step: Step) -> Noted {
        Noted { step, note: None }
    }
}

/// One step of a test. It reads as a sentence.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Do { action: Action, what: String },
    Wait { ms: u32 },
    Check(Check),
}

/// What is done to a thing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// What fits the thing: an output of a PLC is set, a breaker switched, a sensor sensed, a button held, a supply given back.
    On,
    Off,
    /// As on, but a switch that stays goes over to its other position.
    Press,
    LetGo,
    Trip,
    Reset,
    /// Turns a switch to a position, counted from 0.
    Turn {
        to: u32,
    },
    Cut,
    /// Mends a wire that was cut, or a device that failed or broke.
    Mend,
    Lose,
    GiveBack,
    Fail {
        fault: Fault,
    },
    /// Has an input of a PLC read this: 1 or 0, or a value of an analogue one. `None`: what it has again.
    Force {
        to: Option<f64>,
    },
    /// Sets a sensor that gives a value, or an analogue output.
    Set {
        to: f64,
    },
    /// Moves such a value from where it is to another, evenly over some time.
    Ramp {
        to: f64,
        over_ms: u32,
    },
}

/// A look at a thing.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub what: String,
    pub expect: Expect,
    /// It has so long to come true. `None`: it is to be true at once.
    pub within_ms: Option<u32>,
    /// It is to stay true for so long.
    pub for_ms: Option<u32>,
}

/// What a check expects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Expect {
    Is(Is),
    Above { of: Measure, than: f64 },
    Below { of: Measure, than: f64 },
}

ecad_model::word_enum! {
    /// How a thing is to stand.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Is {
        /// It is switched on or pulled in, it lights, works or turns. An output or an input is 1, a wire has a voltage.
        On,
        /// It is none of that, also when it tripped, broke or waits. A wire has no voltage at either end.
        Off,
        /// A breaker tripped, or a supply shut down.
        Tripped,
        /// Broken or burnt out. A wire: cut.
        Broken,
        Jammed,
        Forward,
        Backward,
        /// Nothing is wrong with it at that moment.
        NoNotice,
    }
}

ecad_model::word_enum! {
    /// A figure of a thing.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Measure {
        /// What it draws, gives or carries.
        Amps,
        /// Between its two points, the highest of three phases; of a wire or a mains, against the return.
        Volts,
        /// Of a motor, in percent.
        Speed,
        /// What a sensor or an analogue output gives, or an analogue input reads, in the unit it has there. A check that names no figure
        /// looks at this.
        Value,
    }
}

/// Why a test cannot be read or begun. Nothing ran.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// It is no JSON, or not that of a test.
    #[error("this is not a test: {0}")]
    NotATest(String),
    #[error("a test is repeated 1 to {MOST_REPEATS} times, not {0}")]
    Repeats(u32),
    #[error("a test goes through at most {MOST_STEPS} steps with all its repeats, not {0}")]
    TooMany(usize),
    /// Every step with something wrong.
    #[error("{}", listed(.0))]
    Steps(Vec<WrongStep>),
    /// All that is wrong with how it is to begin.
    #[error("{}", listed(.0))]
    Setup(Vec<WrongSetup>),
    #[error("several tests are called {}", .0.join(", "))]
    Twice(Vec<String>),
    #[error("one file has at most {MOST_TESTS} tests, not {0}")]
    TooManyTests(usize),
    /// Of several tests, each with something wrong by its name.
    #[error("{}", .0.iter().map(|(test, why)| format!("test \"{test}\": {why}")).collect::<Vec<_>>().join("; "))]
    Tests(Vec<(String, Refusal)>),
    /// More than one of these.
    #[error("{}", listed(.0))]
    Several(Vec<Refusal>),
}

impl Refusal {
    /// Whether nothing is wrong but names that nothing has.
    pub fn is_of_names(&self) -> bool {
        match self {
            Refusal::Steps(wrong) => wrong.iter().all(|w| matches!(w.why, Wrong::Name(_))),
            Refusal::Setup(wrong) => wrong.iter().all(|w| matches!(w.why, Wrong::Name(_) | Wrong::NoSymbol(_))),
            Refusal::Tests(wrong) => wrong.iter().all(|(_, why)| why.is_of_names()),
            Refusal::Several(wrong) => wrong.iter().all(Refusal::is_of_names),
            Refusal::NotATest(_) | Refusal::Repeats(_) | Refusal::TooMany(_) | Refusal::Twice(_) | Refusal::TooManyTests(_) => false,
        }
    }
}

/// A step with something wrong in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrongStep {
    /// Counted from 1.
    pub step: usize,
    pub why: Wrong,
}

/// What is wrong with a step.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Wrong {
    #[error("a step is an object, not {0}")]
    NoObject(String),
    #[error("it says neither \"do\", \"wait_ms\" nor \"check\"")]
    NoStep,
    #[error("a check says one of \"is\", \"above\" and \"below\"")]
    NoExpectation,
    #[error("\"{word}\" is missing: {needs}")]
    Missing { word: &'static str, needs: &'static str },
    #[error("\"{word}\" is to be {needs}, not {found}")]
    Unfit { word: &'static str, needs: &'static str, found: String },
    /// A word that this step does not have.
    #[error("\"{0}\" does not belong here")]
    Stray(String),
    #[error("{}", unknown_word_message(.word, .what, .allowed))]
    Unknown { word: String, what: &'static str, allowed: &'static [&'static str] },
    /// The step as a sentence, and the values its thing takes.
    #[error("cannot {step}: it takes {takes}")]
    Outside { step: String, takes: String },
    #[error("nothing is called {0}, or more than one thing is")]
    Name(String),
    /// The step as a sentence.
    #[error("cannot {0}: that does not fit what it is")]
    DoesNotFit(String),
    /// The step as a sentence, and why it cannot be done as the circuit stands then.
    #[error("cannot {step}: {why}")]
    NotThen { step: String, why: String },
    #[error("{0} takes time, and a circuit begins at once: put it in the test")]
    TakesTime(String),
    #[error("{0} is no sensor that can go there")]
    NoSuchSensor(String),
    #[error("{0} is never on or off, so no sensor can follow it")]
    NeverRuns(String),
    #[error("{0} follows one device already")]
    FollowsAlready(String),
    #[error("{low} is to be no more than {high}")]
    Order { low: &'static str, high: &'static str },
    #[error("{0}")]
    Supply(String),
    /// Of a kind that is given.
    #[error("give \"{one}\" or \"{other}\", one of the two")]
    OneOf { one: &'static str, other: &'static str },
    #[error("{0} is given twice")]
    TwiceGiven(String),
    /// A way by its points, and a movement its device does not have.
    #[error("{way} cannot move {moves}: a {is} has nothing like that")]
    MovesNot { way: String, moves: &'static str, is: &'static str },
    #[error("nothing in the circuit is drawn with a symbol called {0}")]
    NoSymbol(String),
    #[error("{device} has no point {point}, or more than one")]
    NoPoint { device: String, point: String },
    #[error("{0} is a slot of a PLC: what it is is known from the slot")]
    IsSlot(String),
    #[error("{device}: {why}")]
    OfDevice { device: String, why: Box<Wrong> },
}

impl fmt::Display for WrongStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "step {}: {}", self.step, self.why)
    }
}

fn listed(wrong: &[impl fmt::Display]) -> String {
    wrong.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
}

/// Each step made into something else, or all that is wrong with them.
fn each<T, U>(steps: &[T], mut make: impl FnMut(&T) -> Result<U, Wrong>) -> Result<Vec<U>, Refusal> {
    let (mut out, mut wrong) = (Vec::new(), Vec::new());
    for (i, step) in steps.iter().enumerate() {
        match make(step) {
            Ok(made) => out.push(made),
            Err(why) => wrong.push(WrongStep { step: i + 1, why }),
        }
    }
    if wrong.is_empty() { Ok(out) } else { Err(Refusal::Steps(wrong)) }
}

/// The two, or all that is wrong with either.
fn both<A, B>(one: Result<A, Refusal>, other: Result<B, Refusal>) -> Result<(A, B), Refusal> {
    match (one, other) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        (Err(a), Err(b)) => Err(Refusal::Several(vec![a, b])),
        (Err(wrong), Ok(_)) | (Ok(_), Err(wrong)) => Err(wrong),
    }
}
