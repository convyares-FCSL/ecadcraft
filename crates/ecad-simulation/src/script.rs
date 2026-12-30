//! Tests a person builds step by step, and what comes of them.
//!
//! # Semantics
//! - A test is a list of steps: do something to a thing, wait, or check how a thing stands. The same test is built by clicking,
//!   written by hand, and run by the screen, an agent or the command line.
//! - It is saved as JSON ([`Script::from_json`], [`Script::to_json`]), each step one flat object, and so is its [`Outcome`].
//! - The things are named as on the drawing ([`Names`](super::model::Names)), and once they were looked up each has its id beside its name
//!   ([`Held`], [`Script::held`]). An id or a name nobody knows, and a step that does not fit its thing, are said before anything runs.
//! - A check with no time looks at once. `within_ms` gives it so long to come true, `for_ms` has it stay true that long, and with
//!   both it comes true in the first and then stays for the second.
//! - The test stops at the first step that fails. Repeated, it goes on from where the circuit stands, not from the beginning.
//! - It begins at time 0 with the circuit as drawn, or as its [`Setup`] has it. What is given beside a test ([`Setup::over`]) comes
//!   before what the test says itself.
//! - Several tests are a [`TestSet`], in one file with the setup they share. Each begins anew, and one that fails does not stop the rest.
//! - [`steps_for`] tells which steps fit a thing.
//!
//! # Example
//! ```
//! use ecad_simulation::script::Script;
//!
//! let test = r#"{ "format": "ecad-test/1", "test": "start", "steps": [
//!     { "do": "press", "what": "-S1" }, { "check": "-K1", "is": "on", "within_ms": 200 } ] }"#;
//! let script = Script::from_json(test).unwrap();
//! assert_eq!(script.steps[1].step.to_string(), "check -K1 is on within 200 ms");
//! ```
//!
//! Excluded: the program of a PLC. A test sets its outputs.

mod additions;
mod blocks;
mod ground;
mod json;
pub(super) mod looks;
pub(super) mod plan;
mod runner;
pub(super) mod schema;
mod set;
mod strict;
mod words;
mod wrongs;

pub use additions::steps_for;
pub use blocks::{Block, Group, give};
pub use ground::{Drawing, Fixed, Ground};
pub use json::Given;
pub(super) use json::{ID, Words, plain, step as read_step, write_thing};
pub use runner::{LIMIT_MS, Outcome, OutcomeFormat, Runner, StepResult, Told};
pub use set::{MOST_TESTS, NotRun, SetOutcome, SetOutcomeFormat, SetRunner, TestSet};

use std::collections::BTreeMap;

use ecad_model::DeviceId;
use serde::Serialize;

use super::held::{Held, Kept};
use super::model::Names;
use super::run::{Fault, Refused};
use super::setup::kinds::Of;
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
    Do { action: Action, what: Held },
    Wait { ms: u32 },
    Check(Check),
}

impl Step {
    /// What it is about. `None`: it waits.
    pub fn what(&self) -> Option<&Held> {
        match self {
            Step::Do { what, .. } | Step::Check(Check { what, .. }) => Some(what),
            Step::Wait { .. } => None,
        }
    }

    pub fn what_mut(&mut self) -> Option<&mut Held> {
        match self {
            Step::Do { what, .. } | Step::Check(Check { what, .. }) => Some(what),
            Step::Wait { .. } => None,
        }
    }

    fn held(mut self, names: &dyn Names) -> Step {
        if let Some(what) = self.what_mut() {
            *what = what.held(names);
        }
        self
    }
}

impl Script {
    /// All that its steps and its setup are about, but for the devices its kinds are given for.
    fn things_mut(&mut self) -> impl Iterator<Item = &mut Held> {
        self.setup.things_mut().chain(self.steps.iter_mut().filter_map(|noted| noted.step.what_mut()))
    }

    /// The test with the id and the name each of its things has now ([`Held::held`]). What is not found stays as it is.
    #[must_use]
    pub fn held(&self, names: &dyn Names) -> Script {
        let mut out = self.clone();
        out.things_mut().for_each(|what| *what = what.held(names));
        out
    }

    /// [`Script::held`] on `on` as the test has it, with `under` for what its setup leaves open, and so for its kinds too.
    #[must_use]
    pub fn held_on(&self, on: &mut dyn Ground, under: &Setup) -> Script {
        let mut out = self.clone();
        out.setup.kinds = on.held_kinds(&self.setup.kinds);
        if out.things_mut().next().is_none() {
            return out;
        }
        let basis = out.setup.basis().over(under.basis());
        let (_, names) = on.with(basis.supply, &basis.kinds);
        out.held(names)
    }

    fn things(&self) -> impl Iterator<Item = &Held> {
        let sensors = self.setup.sensors.iter().flat_map(|f| [&f.sensor, &f.follows]);
        self.setup.start.iter().filter_map(Step::what).chain(sensors).chain(self.steps.iter().filter_map(|noted| noted.step.what()))
    }

    /// Every id in it, those of its kinds too.
    pub fn ids(&self) -> Vec<Kept> {
        let kinds = self.setup.kinds.iter().filter_map(|kind| if let Of::Device(held) = &kind.of { held.id } else { None });
        let kinds = kinds.map(|device| Kept::Device { device, part: None });
        self.things().filter_map(|what| what.id.clone()).chain(kinds).collect()
    }

    /// The test as a person means it who changed its text from that of `before`: a name that was changed while its id was left is the one that
    /// is meant, so that id goes. A name that is only old, and stands there as before, still goes by its id.
    #[must_use]
    pub fn changed_from(&self, before: &Script) -> Script {
        let mut was: BTreeMap<&Kept, Vec<&str>> = BTreeMap::new();
        for (id, name) in before.things().filter_map(|what| Some((what.id.as_ref()?, what.name.as_str()))) {
            was.entry(id).or_default().push(name);
        }
        let kind_was = |device: DeviceId| {
            let kinds = before.setup.kinds.iter().filter_map(|kind| if let Of::Device(held) = &kind.of { Some(held) } else { None });
            kinds.filter(|held| held.id == Some(device)).map(|held| held.name.clone()).collect::<Vec<_>>()
        };
        let mut out = self.clone();
        for what in out.things_mut() {
            let is_other = what.id.as_ref().and_then(|id| was.get(id)).is_some_and(|names| !names.contains(&what.name.as_str()));
            what.id.take_if(|_| is_other);
        }
        for kind in &mut out.setup.kinds {
            if let Of::Device(held) = &mut kind.of
                && let Some(names) = held.id.map(kind_was)
                && !names.is_empty()
                && !names.contains(&held.name)
            {
                held.id = None;
            }
        }
        out
    }

    /// The test with names alone.
    #[must_use]
    pub fn without_ids(&self) -> Script {
        let mut out = self.clone();
        out.things_mut().for_each(|what| what.id = None);
        for kind in &mut out.setup.kinds {
            kind.of.forget_id();
        }
        out
    }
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
    pub what: Held,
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
        /// An analogue input reads less than a whole source gives, or a thermometer that is shorted.
        UnderRange,
        /// It reads more, or a thermometer that is broken.
        OverRange,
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
            Refusal::Steps(wrong) => wrong.iter().all(|w| matches!(w.why, Wrong::Name(_) | Wrong::Gone(_) | Wrong::NoThing)),
            Refusal::Setup(wrong) => wrong.iter().all(|w| matches!(w.why, Wrong::Name(_) | Wrong::Gone(_) | Wrong::NoSymbol(_))),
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
    /// Nothing was picked for the step yet.
    NoThing,
    /// A word that stands twice in one step.
    Twice(String),
    /// A name alone that nothing has, or more than one thing.
    Name(String),
    /// The last name of what an id stood for that nothing has.
    Gone(String),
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
    /// A label that stands on no point of a symbol, or on several, so that it cannot be stored with it.
    NotOnSymbol {
        symbol: String,
        point: String,
        is_twice: bool,
    },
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
