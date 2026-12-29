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
mod wrongs;

pub use additions::steps_for;
pub use compare::{Compared, Failed, StillFails, compare};
pub use ground::{Drawing, Fixed, Ground};
pub use json::Given;
pub(super) use json::{Words, plain, step as read_step};
pub use runner::{LIMIT_MS, Outcome, OutcomeFormat, Runner, StepResult, Told};
pub use set::{MOST_TESTS, SetOutcome, SetOutcomeFormat, SetRunner, TestSet};

use serde::Serialize;

use super::run::{Fault, Refused};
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
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    /// It is no JSON, or not that of a test.
    NotATest(String),
    Repeats(u32),
    TooMany(usize),
    /// Every step with something wrong.
    Steps(Vec<WrongStep>),
    /// All that is wrong with how it is to begin.
    Setup(Vec<WrongSetup>),
    Twice(Vec<String>),
    TooManyTests(usize),
    /// Of several tests, each with something wrong by its name.
    Tests(Vec<(String, Refusal)>),
    /// More than one of these.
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
#[derive(Debug, Clone, PartialEq)]
pub struct WrongStep {
    /// Counted from 1.
    pub step: usize,
    pub why: Wrong,
}

/// What is wrong with a step.
#[derive(Debug, Clone, PartialEq)]
pub enum Wrong {
    NoObject(String),
    NoStep,
    NoExpectation,
    Missing {
        word: &'static str,
        needs: &'static str,
    },
    Unfit {
        word: &'static str,
        needs: &'static str,
        found: String,
    },
    /// A word that this step does not have.
    Stray(String),
    Unknown {
        word: String,
        what: &'static str,
        allowed: &'static [&'static str],
    },
    /// The step, and the values its thing takes.
    Outside {
        step: Box<Step>,
        takes: String,
    },
    Name(String),
    DoesNotFit(Box<Step>),
    /// A kind, of which nothing can be made with what is given for it.
    NotMade(&'static str),
    /// The step, and why it cannot be done as the circuit stands then.
    NotThen {
        step: Box<Step>,
        why: Refused,
    },
    TakesTime(Box<Step>),
    NoSuchSensor(String),
    NeverRuns(String),
    FollowsAlready(String),
    Order {
        low: &'static str,
        high: &'static str,
    },
    Supply(String),
    /// Of a kind that is given.
    OneOf {
        one: &'static str,
        other: &'static str,
    },
    TwiceGiven(String),
    /// A way by its points, and a movement its device does not have.
    MovesNot {
        way: String,
        moves: &'static str,
        is: &'static str,
    },
    NoSymbol(String),
    NoPoint {
        device: String,
        point: String,
    },
    IsSlot(String),
    OfDevice {
        device: String,
        why: Box<Wrong>,
    },
    /// Of a further function, by its place in `also`.
    InAlso {
        place: usize,
        why: Box<Wrong>,
    },
    /// A release that is given for no breaker.
    NoBreaker(&'static str),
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
