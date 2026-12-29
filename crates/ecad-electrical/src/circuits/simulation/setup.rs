//! How a circuit is set up for a trial: what a person gives beside the drawing.
//!
//! # Semantics
//! - **The supply** that comes in where the drawing does not say it ([`Assumed`](super::read::Assumed)).
//! - **What a device is** where the drawing does not say it ([`kinds::GivenKind`]), for one device or for all with a symbol.
//! - **It begins in the default state,** in which a drawing is drawn: breakers, disconnects and fuses closed, nothing tripped or pressed, coils
//!   dropped, switches in their first position. One word has every breaker and disconnect ([`Device::is_switched_on`]) off instead
//!   ([`Breakers`]), and the start goes over it device by device.
//! - **How devices stand at the start,** each as the step of a test that puts it so: a breaker off, a switch in its second position, an
//!   output at 1, a sensor at 5 bar.
//! - **The figures** a simulation works with ([`Setting`]), only those that are to differ, each within a range that makes sense.
//! - **The sensors that follow a device** ([`Follower`]).
//! - It is JSON too ([`Setup::to_json`], [`Setup::from_json`]), without what is as usual. A word that is not known is refused.
//! - Its names are those of the drawing. All that is wrong with it is said at once, before anything runs.
//! - One setup goes over another ([`Setup::over`]): where both say the same thing the upper one is heard.
//!
//! Nothing of it is stored in the project.
//!
//! # Example
//! ```
//! use ecad_electrical::circuits::simulation::setup::{Setting, Setup};
//!
//! let setup = Setup::from_json(r#"{ "supply": "24 V DC", "start": [{ "do": "off", "what": "-Q1" }], "figures": { "motor_runs_up_ms": 3000 },
//!     "sensors": [{ "sensor": "-B2", "follows": "-M1", "after_ms": 2000, "then": "on" }] }"#).unwrap();
//! assert_eq!(setup.figures[&Setting::MotorRunsUpMs], 3000.0);
//! assert_eq!(setup.sensors[0].to_string(), "-B2 goes on 2000 ms after -M1 runs");
//! ```
//!
//! Excluded: what follows from it while the circuit runs ([`super::run`]).
//!
//! [`Device::is_switched_on`]: super::model::Device::is_switched_on

mod figures;
mod json;
pub mod kinds;

pub use figures::Setting;
pub use json::GivenSetup;

use std::collections::BTreeMap;
use std::fmt;

use ecad_model::connectivity::supply::Supply;

use super::model::{Circuit, Names, Part, Thing};
use super::run::{Act, Begins, Follow, Run, Then};
use super::script::plan::{Planned, is_put, plan};
use kinds::GivenKind;

use super::script::{Action, Expect, Ground, Is, Refusal, Step, Wrong, looks};

/// What a person gives beside the drawing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Setup {
    /// What comes in where nothing feeds a line. `None`: what the drawing says.
    pub supply: Option<Supply>,
    /// What devices are where the drawing does not say it, or says it wrong.
    pub kinds: Vec<GivenKind>,
    /// How breakers and disconnects stand before the start. `None`: on.
    pub breakers: Option<Breakers>,
    /// Steps that do something and take no time.
    pub start: Vec<Step>,
    /// In the unit of each.
    pub figures: BTreeMap<Setting, f64>,
    pub sensors: Vec<Follower>,
}

ecad_model::word_enum! {
    /// How all breakers and disconnects stand at the start.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Breakers {
        On,
        Off,
    }
}

/// The part of a setup that says what the circuit is. The rest says how it begins.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Basis {
    pub(super) supply: Option<Supply>,
    pub(super) kinds: Vec<GivenKind>,
}

impl Basis {
    /// This one with what `under` says of the things it is silent about.
    pub(super) fn over(mut self, under: Basis) -> Basis {
        self.supply = self.supply.or(under.supply);
        let more: Vec<GivenKind> = under.kinds.into_iter().filter(|kind| !self.kinds.iter().any(|own| own.of.is(&kind.of))).collect();
        self.kinds.extend(more);
        self
    }
}

/// A sensor that follows a device. It reads as a sentence.
#[derive(Debug, Clone, PartialEq)]
pub struct Follower {
    /// The sensor's name.
    pub sensor: String,
    /// The name of the device it follows.
    pub follows: String,
    pub after_ms: u32,
    pub then: Then,
}

/// Something wrong in a setup.
#[derive(Debug, Clone, PartialEq)]
pub struct WrongSetup {
    /// Where, as `start 2`, counted from 1. [`Setup::wrongs`] has it as a [`Place`].
    pub at: String,
    pub why: Wrong,
}

/// A place in a setup. Those of a list are counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// The setup as a whole.
    All,
    Supply,
    /// The kinds, the start or the sensors as a list.
    Kinds,
    Kind(usize),
    Breakers,
    Starts,
    Start(usize),
    Figures,
    Sensors,
    Sensor(usize),
}

/// As [`WrongSetup::at`] has it.
impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::All => write!(f, "all of it"),
            Place::Supply => write!(f, "supply"),
            Place::Kinds => write!(f, "kinds"),
            Place::Kind(place) => write!(f, "kinds {}", place + 1),
            Place::Breakers => write!(f, "breakers"),
            Place::Starts => write!(f, "start"),
            Place::Start(place) => write!(f, "start {}", place + 1),
            Place::Figures => write!(f, "figures"),
            Place::Sensors => write!(f, "sensors"),
            Place::Sensor(place) => write!(f, "sensors {}", place + 1),
        }
    }
}

/// Something wrong at a place of a setup.
pub(super) type Placed = (Place, Wrong);

/// The refusal of a setup with all of this wrong.
pub(super) fn refused(wrong: Vec<Placed>) -> Refusal {
    Refusal::Setup(wrong.into_iter().map(|(at, why)| WrongSetup { at: at.to_string(), why }).collect())
}

impl fmt::Display for Follower {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Follower { sensor, follows, after_ms, then } = self;
        match then {
            Then::On => write!(f, "{sensor} goes on {after_ms} ms after {follows} runs"),
            Then::Off => write!(f, "{sensor} goes off {after_ms} ms after {follows} runs"),
            Then::To(to) => write!(f, "{sensor} goes to {to} in {after_ms} ms while {follows} runs"),
        }
    }
}

impl Follower {
    /// The two parts it is about.
    fn follow(&self, run: &Run, names: &dyn Names) -> Result<Follow, Wrong> {
        let action = match self.then {
            Then::On => Action::On,
            Then::Off => Action::Off,
            Then::To(to) => Action::Set { to },
        };
        let no_sensor = || Wrong::NoSuchSensor(self.sensor.clone());
        // What a step can do to the sensor it can do by itself.
        let sensor = match plan(&Step::Do { action, what: self.sensor.clone() }, run, names) {
            Ok(Planned::Act(Act::Sense { device, .. } | Act::Set { thing: Thing::Part(device), .. })) => device,
            Ok(Planned::Act(_) | Planned::Put { .. } | Planned::Ramp { .. } | Planned::Wait { .. } | Planned::Look { .. })
            | Err(Wrong::DoesNotFit(_)) => {
                return Err(no_sensor());
            }
            Err(wrong) => return Err(wrong),
        };
        match names.find(&self.follows) {
            Some(thing @ Thing::Part(device)) if looks::can_look(run, thing, Expect::Is(Is::On)) => {
                Ok(Follow { sensor, device, after_ms: self.after_ms, then: self.then })
            }
            Some(_) => Err(Wrong::NeverRuns(self.follows.clone())),
            None => Err(Wrong::Name(self.follows.clone())),
        }
    }
}

/// Whether a circuit can begin with this step.
fn is_a_start(step: &Step) -> Result<(), Wrong> {
    match step {
        Step::Do { action: Action::Ramp { .. }, .. } | Step::Wait { .. } | Step::Check(_) => Err(Wrong::TakesTime(Box::new(step.clone()))),
        Step::Do { .. } => Ok(()),
    }
}

/// Whether two names are of one thing.
fn is_same(names: &dyn Names, a: &str, b: &str) -> bool {
    a == b || names.find(a).is_some_and(|thing| names.find(b) == Some(thing))
}

impl Setup {
    /// Whether it says nothing: the circuit begins as drawn.
    pub fn is_usual(&self) -> bool {
        *self == Setup::default()
    }

    pub(super) fn basis(&self) -> Basis {
        Basis { supply: self.supply, kinds: self.kinds.clone() }
    }

    /// This setup with what `under` says of the things this one is silent about.
    #[must_use]
    pub fn over(&self, under: &Setup, names: &dyn Names) -> Setup {
        let is_started = |step: &Step| {
            let Step::Do { what, .. } = step else { return false };
            self.start.iter().any(|s| matches!(s, Step::Do { what: own, .. } if is_same(names, own, what)))
        };
        let follows = |f: &Follower| self.sensors.iter().any(|own| is_same(names, &own.sensor, &f.sensor));
        let Basis { supply, kinds } = self.basis().over(under.basis());
        Setup {
            supply,
            kinds,
            breakers: self.breakers.or(under.breakers),
            start: under.start.iter().filter(|s| !is_started(s)).chain(&self.start).cloned().collect(),
            figures: under.figures.iter().chain(&self.figures).map(|(setting, value)| (*setting, *value)).collect(),
            sensors: under.sensors.iter().filter(|f| !follows(f)).chain(&self.sensors).cloned().collect(),
        }
    }

    /// What a run on `circuit` begins with. Its supply and its kinds are for whoever reads the drawing.
    ///
    /// # Errors
    /// [`Refusal::Setup`] with all that names nothing, does not fit what it names, or is outside its range.
    pub fn begins(&self, circuit: &Circuit, names: &dyn Names) -> Result<Begins, Refusal> {
        self.held_on(circuit, names).map_err(refused)
    }

    /// All that is wrong with it on this drawing, each with its place: what [`Setup::begins`] refuses it for, and before that its kinds. While a
    /// kind is wrong it is not known what the circuit is, and the rest is not looked at.
    pub fn wrongs(&self, on: &mut dyn Ground) -> Vec<(Place, Wrong)> {
        let kinds = on.wrong_kinds(&self.kinds);
        if !kinds.is_empty() {
            return kinds.into_iter().map(|(place, why)| (Place::Kind(place), why)).collect();
        }
        let (circuit, names) = on.with(self.supply, &self.kinds);
        self.held_on(circuit, names).err().unwrap_or_default()
    }

    fn held_on(&self, circuit: &Circuit, names: &dyn Names) -> Result<Begins, Vec<Placed>> {
        let mut wrong: Vec<Placed> = Vec::new();
        let figures = figures::made(&self.figures, &mut wrong);
        let devices = circuit.devices.iter().enumerate().filter(|(_, d)| d.is_switched_on() && self.breakers == Some(Breakers::Off));
        let mut acts: Vec<Act> = devices.map(|(i, _)| Act::Switch { device: Part(i), on: false }).collect();
        let mut run = Run::new(circuit.clone(), Begins { figures, acts: acts.clone(), follows: Vec::new() });
        let mut follows: Vec<Follow> = Vec::new();
        for (i, follower) in self.sensors.iter().enumerate() {
            match follower.follow(&run, names) {
                Ok(new) if follows.iter().any(|f| f.sensor == new.sensor) => {
                    wrong.push((Place::Sensor(i), Wrong::FollowsAlready(follower.sensor.clone())));
                }
                Ok(new) => follows.push(new),
                Err(why) => wrong.push((Place::Sensor(i), why)),
            }
        }
        for (i, step) in self.start.iter().enumerate() {
            match started(step, &mut run, names) {
                Ok(act) => acts.extend(act),
                Err(why) => wrong.push((Place::Start(i), why)),
            }
        }
        if wrong.is_empty() { Ok(Begins { figures, acts, follows }) } else { Err(wrong) }
    }
}

/// Does a step of the start to `run`: the act it takes. `None`: what it is about stands so already.
fn started(step: &Step, run: &mut Run, names: &dyn Names) -> Result<Option<Act>, Wrong> {
    is_a_start(step)?;
    let act = match plan(step, run, names)? {
        Planned::Act(act) => act,
        Planned::Put { device, on } => {
            if is_put(run, device, on) {
                return Ok(None);
            }
            Act::Press(device)
        }
        Planned::Ramp { .. } | Planned::Wait { .. } | Planned::Look { .. } => return Err(Wrong::TakesTime(Box::new(step.clone()))),
    };
    run.act(act).map(|()| Some(act)).map_err(|why| Wrong::NotThen { step: Box::new(step.clone()), why })
}
