//! A circuit tried over time: what a person does to it, what moves, and what goes wrong.
//!
//! # Semantics
//! - It goes in steps of at most 5 ms, or as long as the caller says ([`Run::advance_by`]): the volts, then what they move, then the volts again. A relay that switches itself off
//!   moves at each of its times and is said to chatter; it never holds the program up.
//! - It begins in the default state, as drawn: breakers, disconnects and supplies on, switches at rest, nothing cut and no fault, but for what
//!   it is given ([`Begins::acts`]).
//! - **Too much current:** a breaker trips after its time, or at once. Of several at the same moment one trips: after its time the one that is
//!   most over its rating, at once the one with the smallest rating. Of two that are alike the one nearest the load does. The others that
//!   carry less once that one is off begin their time again, as they lie in the same way; what runs in another circuit runs on. A supply shuts
//!   down in the same way.
//! - **A short circuit** trips the smallest breaker that carries it, or its share of it where several lie side by side. With none that
//!   can open, the source itself shuts down.
//! - What tripped, shut down or broke stays so until a person puts it right.
//! - A device is named by its place in the circuit ([`Part`]).
//! - A device with electronics in it feels its supply, its inputs and its channels at the next step.
//! - DC the wrong way round does nothing for a device whose points are marked + and -, and is said; a motor turns the other way.
//! - A motor with six ends has three windings, each between its own two: in star it turns and draws a third, in delta it has its
//!   rated current, and joined wrongly it is what that makes of it.
//! - What a sensor senses and an analogue output gives is a value a person sets ([`values`]).
//! - How it begins, beside the circuit as drawn, and the sensors that follow a device are told once ([`Begins`]) and hold after a reset.
//! - Of two functions of one device on the same two points, as a contactor and the timer block on it, the first draws the current for both.
//! - A motor with a phase missing does not start, and one that loses a phase runs down: it is no picture of the hum and the heat.

mod coils;
mod drive;
mod fed;
mod felt;
mod follows;
mod notices;
mod order;
mod parts;
mod safety;
mod values;
mod why;

pub(super) use follows::EVENLY_MS;
pub use follows::{Begins, Follow, Then};
pub use notices::{About, Notice, Trip, What};
pub use why::{Open, Why};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ecad_model::WireId;

use super::model::{Circuit, Device, Figures, Hand, Kind, Part, Point, Thing, Volts};
use super::names::PositionNames;
use super::signals::{Side, Span};
use super::solve::shape::Shape;
use super::solve::{CLEAR_VOLTS, Current, Drawn, Setting, Solution, drawing, solve_on};
use ecad_electrical::checks::{Fill, Sentence};
use fed::CardPart;
use follows::Following;
use parts::{BreakerPart, Standing, Tripped};
use values::Paths;

/// The longest step where the caller says no other, in milliseconds: half of the shortest time that a device here has, the 10 ms in which a
/// relay lets go, and half of the usual cycle of a PLC. So what comes and goes between two devices is seen.
pub const STEP_MS: u32 = 5;
/// What carries this part of a short circuit lies in its way: over three phases, or beside others, a pole has less than the whole of it. A load
/// draws far less.
const OF_A_SHORT: f64 = 0.05;
/// A current that keeps this part of it when something is off does not come from there: it moves by the rounding and the source alone.
const KEPT: f64 = 0.99;

/// What a person or a test does to a circuit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Act {
    /// Works a switch: one that springs back is held, one that stays goes over to its other position.
    Press(Part),
    /// Lets a switch go. One that stays does not move.
    LetGo(Part),
    /// Switches a disconnect or a breaker. Switching on a breaker that tripped is how it comes back.
    Switch {
        device: Part,
        on: bool,
    },
    /// Trips a breaker, a fuse or an overload relay.
    Trip(Part),
    /// Resets what tripped. A breaker is then off; an overload relay is as before.
    Reset(Part),
    /// Switches a sensor.
    Sense {
        device: Part,
        on: bool,
    },
    /// Turns a switch to a position, counted from 0.
    Turn {
        device: Part,
        position: u32,
    },
    /// Sets an output of a PLC card to 1 or 0.
    Output {
        device: Part,
        channel: u32,
        on: bool,
    },
    /// Has an input of a PLC card read this value whatever its voltage. `None`: what it has again, of an analogue one too.
    Force {
        device: Part,
        channel: u32,
        value: Option<bool>,
    },
    /// Sets a sensor that gives a value, or an analogue output, to one of the values it takes ([`Circuit::takes`]).
    Set {
        thing: Thing,
        to: f64,
    },
    /// Has an analogue input read this value, whatever it has.
    ForceValue {
        device: Part,
        channel: u32,
        to: f64,
    },
    Cut(WireId),
    MendWire(WireId),
    Lose(Source),
    /// Gives back a source that was lost or that shut down.
    GiveBack(Source),
    Fail {
        thing: Thing,
        fault: Fault,
    },
    /// Takes the fault of a device or an analogue output away, and makes a broken device whole.
    Mend(Thing),
}

/// Something that feeds the circuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// By its place in the circuit.
    Mains(usize),
    Supply(Part),
}

ecad_model::word_enum! {
    /// A fault a person can make.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Fault {
        /// Once pulled in, the contacts of a coil never let go again.
        Welded,
        /// A coil's contacts stay where they are.
        #[strum(serialize = "stuck")]
        CoilStuck,
        /// A motor does not turn and draws six times its current; a valve does not move.
        Jammed,
        /// A load draws nothing any more.
        BurntOut,
        /// A sensor with a signal or an analogue output gives less than its range: 3.5 mA of 4 to 20. A thermometer is shorted.
        Under,
        /// It gives more than its range: 22 mA. A thermometer is broken.
        Over,
    }
}

/// Why something cannot be done. Nothing has changed then.
#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
    NoSuchDevice,
    NoSuchWire,
    NoSuchMains,
    UnknownKind,
    NotThisKind,
    IsOff,
    NoSuchChannel,
    NoSuchPosition,
    Outside {
        value: f64,
        takes: Span,
    },
    /// A signal that begins at 0 is to be under its range.
    NothingUnder,
}

impl Refused {
    /// It in words.
    pub fn sentence(&self) -> Sentence {
        match self {
            Refused::NoSuchDevice => Sentence::new("the circuit has no such device"),
            Refused::NoSuchWire => Sentence::new("the circuit has no such wire"),
            Refused::NoSuchMains => Sentence::new("the circuit has no such mains"),
            Refused::UnknownKind => Sentence::new("nothing says what this device is"),
            Refused::NotThisKind => Sentence::new("that cannot be done to a device of this kind"),
            Refused::IsOff => Sentence::new("it is off, so it cannot trip"),
            Refused::NoSuchChannel => Sentence::new("the slot has no such channel"),
            Refused::NoSuchPosition => Sentence::new("the switch has no such position"),
            Refused::NothingUnder => Sentence::new("its signal begins at 0, and 0 is a real value: there is nothing under it"),
            Refused::Outside { value, takes } => {
                Sentence::new("{value} is not one of its values: it takes {takes}").with("value", value.to_string()).with("takes", takes.to_string())
            }
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.sentence().fmt(f)
    }
}

impl std::error::Error for Refused {}

/// How a device stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    /// Nothing says what it is.
    Unknown,
    /// It only joins its points.
    Joined,
    /// Not worked, switched off, or without the voltage it needs.
    Off,
    /// Worked, switched on, or giving its voltage.
    On,
    /// A breaker that tripped, or a supply that shut down.
    Tripped,
    PulledIn,
    Lit,
    Working,
    /// `speed` from 0 to 1.
    Turning {
        forward: bool,
        speed: f64,
    },
    Jammed,
    Broken,
    /// A switch that turns.
    At {
        position: u32,
    },
    /// A safety relay with its channels made, whose reset has not come.
    WaitsForReset,
    /// A safety relay with its channels made, whose reset came while its feedback loop was open. It is open still.
    WaitsForFeedback,
    /// A safety relay with one channel open, or one that stays off until both have been open.
    WaitsForChannel,
    /// A safety relay that a wrong test pulse came to. It stays off until its reset or its supply clears that.
    InFault,
}

impl State {
    /// It in words.
    pub fn sentence(self) -> Sentence {
        match self {
            State::Unknown => Sentence::new("nothing says what it is"),
            State::Joined => Sentence::new("joined"),
            State::Off => Sentence::new("off"),
            State::On => Sentence::new("on"),
            State::Tripped => Sentence::new("tripped"),
            State::PulledIn => Sentence::new("pulled in"),
            State::Lit => Sentence::new("lit"),
            State::Working => Sentence::new("working"),
            State::Turning { forward: true, speed } => Sentence::new("turning forward at {speed} %").with("speed", Fill::digits(speed * 100.0, 0)),
            State::Turning { forward: false, speed } => Sentence::new("turning backward at {speed} %").with("speed", Fill::digits(speed * 100.0, 0)),
            State::Jammed => Sentence::new("jammed"),
            State::Broken => Sentence::new("broken"),
            State::At { position } => Sentence::new("in position {position}").with("position", position),
            State::WaitsForReset => Sentence::new("off, and waits for its reset"),
            State::WaitsForFeedback => Sentence::new("off, and waits for its feedback loop"),
            State::WaitsForChannel => Sentence::new("off, and waits for a channel"),
            State::InFault => Sentence::new("off, and in fault"),
        }
    }

    /// [`State::sentence`], with the position of a selector by what the drawing calls it.
    pub fn sentence_at(self, positions: Option<&PositionNames>) -> Sentence {
        let own = if let State::At { position } = self { positions.and_then(|names| names.own(position)) } else { None };
        own.map_or_else(|| self.sentence(), |name| Sentence::new("at {position}").with("position", name))
    }

    /// Whether the device is on: switched on, pulled in, lit, working or turning. `None`: it is neither on nor off.
    pub fn is_on(self) -> Option<bool> {
        match self {
            State::On | State::PulledIn | State::Lit | State::Working | State::Turning { .. } => Some(true),
            State::Off
            | State::Tripped
            | State::Broken
            | State::WaitsForReset
            | State::WaitsForFeedback
            | State::WaitsForChannel
            | State::InFault => Some(false),
            State::Unknown | State::Joined | State::Jammed | State::At { .. } => None,
        }
    }
}

/// How far a time is that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    pub ran_ms: u32,
    pub of_ms: u32,
}

/// How a mains stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum MainsPart {
    There,
    Lost,
    /// It shut down on a short circuit.
    Shorted {
        amps: f64,
    },
}

/// Of each device of `circuit`, whether one before it is a part of the same that draws a current at the same points.
fn shares(circuit: &Circuit) -> Vec<bool> {
    let mut met = BTreeSet::new();
    let of = |device: &Device| {
        let at: Vec<Vec<[Point; 2]>> = drawing(device).into_iter().map(|(_, pairs)| pairs).collect();
        !at.is_empty() && !met.insert((device.id, at))
    };
    circuit.devices.iter().map(of).collect()
}

/// The releases of `circuit`, each with the breakers of its device.
fn releases(circuit: &Circuit) -> Vec<(usize, Vec<usize>)> {
    let devices = || circuit.devices.iter().enumerate();
    let releases = devices().filter(|(_, d)| matches!(d.kind, Some(Kind::Release(_))));
    let breakers = |of: &Device| devices().filter(|(_, d)| d.id == of.id && matches!(d.kind, Some(Kind::Breaker(_)))).map(|(i, _)| i).collect();
    releases.map(|(i, d)| (i, breakers(d))).collect()
}

/// A circuit being tried.
///
/// # Example
/// ```
/// use ecad_simulation::{model::{Circuit, Figures}, run::Run};
///
/// let mut run = Run::new(Circuit::default(), Figures::default());
/// run.advance(20);
/// assert_eq!(run.now_ms(), 20);
/// assert!(run.notices().is_empty());
/// ```
#[derive(Debug, Clone)]
pub struct Run {
    circuit: Circuit,
    /// What a solve needs of `circuit`, which stays as it is.
    shape: Shape,
    /// What a current can go through, whatever is closed.
    paths: Paths,
    figures: Figures,
    /// What is done to it at time 0.
    first: Vec<Act>,
    follows: Vec<Following>,
    wires: BTreeMap<WireId, usize>,
    /// The points with a wire, cut or not.
    wired: BTreeSet<Point>,
    /// Of each device, whether another part of it draws what it does.
    shares: Vec<bool>,
    /// Each release with the breakers it trips.
    releases: Vec<(usize, Vec<usize>)>,
    has_drives: bool,
    now_ms: u64,
    parts: Vec<Standing>,
    mains: Vec<MainsPart>,
    cut: Vec<bool>,
    solution: Solution,
    solved: u64,
    worked_out: u64,
    notices: Vec<Notice>,
}

impl Run {
    /// `circuit` at time 0. The [`Figures`] alone will do for how it `begins`.
    pub fn new(circuit: Circuit, begins: impl Into<Begins>) -> Run {
        let Begins { figures, acts, follows } = begins.into();
        let shape = Shape::of(&circuit);
        let mut run = Run {
            wires: circuit.wires.iter().enumerate().map(|(i, w)| (w.id, i)).collect(),
            wired: circuit.wires.iter().flat_map(|w| w.ends).collect(),
            shares: shares(&circuit),
            releases: releases(&circuit),
            paths: Paths::of(&circuit, shape.sources()),
            shape,
            has_drives: circuit.devices.iter().any(|d| matches!(d.kind, Some(Kind::Drive(_)))),
            circuit,
            figures,
            first: acts,
            follows: follows.into_iter().map(Following::new).collect(),
            now_ms: 0,
            parts: Vec::new(),
            mains: Vec::new(),
            cut: Vec::new(),
            solution: Solution::default(),
            solved: 0,
            worked_out: 0,
            notices: Vec::new(),
        };
        run.reset();
        run
    }

    /// Makes it one that began as `begins` says, with the figures it has, at time 0. One that did stays as it is.
    pub(super) fn begin_as(&mut self, begins: &Begins) {
        if self.first == begins.acts && begins.follows.is_empty() && self.follows.is_empty() {
            return;
        }
        self.first.clone_from(&begins.acts);
        self.follows = begins.follows.iter().cloned().map(Following::new).collect();
        self.reset();
    }

    /// Everything as it began, at time 0.
    pub fn reset(&mut self) {
        self.now_ms = 0;
        self.parts = self.circuit.devices.iter().map(|d| Standing::new(d, &self.circuit.polarised)).collect();
        self.mains = vec![MainsPart::There; self.circuit.mains.len()];
        self.cut = vec![false; self.circuit.wires.len()];
        self.solution = Solution::default();
        self.notices.clear();
        self.begin();
        self.settle();
    }

    /// Lets time pass.
    pub fn advance(&mut self, ms: u32) {
        self.advance_with(ms, |_| {});
    }

    /// Lets time pass, and shows how everything stands after each step of it, so that what comes and goes within `ms` is seen too.
    pub fn advance_with(&mut self, ms: u32, see: impl FnMut(&Run)) {
        self.advance_by(ms, STEP_MS, see);
    }

    /// [`Run::advance_with`] in steps of at most `most` milliseconds. In longer ones each thing moves at the first step at or after its time, and
    /// what comes and goes within a step is not seen.
    pub fn advance_by(&mut self, ms: u32, most: u32, mut see: impl FnMut(&Run)) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(most.max(1));
            self.step(step);
            see(self);
            left -= step;
        }
    }

    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    pub fn circuit(&self) -> &Circuit {
        &self.circuit
    }

    /// Counts how often the volts and amps were worked out. While it stays, so do they, the ways and the cuts; the speed of a motor
    /// and the time of a timer may still move.
    pub fn solved(&self) -> u64 {
        self.solved
    }

    /// Counts the nodes of the circuit that were worked out for its volts and amps, over all solutions: what a move costs.
    pub fn worked_out(&self) -> u64 {
        self.worked_out
    }

    /// It from the beginning, with the whole circuit worked out at every move and not only the parts that something changed in. It comes to the
    /// same: this is what that is held against.
    pub fn whole(mut self) -> Run {
        self.shape = self.shape.whole();
        self.reset();
        self
    }

    /// The volts and amps as they are now.
    pub(super) fn solution(&self) -> &Solution {
        &self.solution
    }

    /// Does something to the circuit. Volts and amps follow at once; what they move takes its time.
    ///
    /// # Errors
    /// [`Refused`] when the circuit has no such thing, or it cannot be done to it.
    pub fn act(&mut self, act: Act) -> Result<(), Refused> {
        self.perform(act)?;
        self.by_hand(act);
        self.settle();
        Ok(())
    }

    /// Does `act`. The volts do not follow yet.
    fn perform(&mut self, act: Act) -> Result<(), Refused> {
        match act {
            Act::Press(device) => self.press(device, true)?,
            Act::LetGo(device) => self.press(device, false)?,
            Act::Switch { device, on } => self.switch(device, on)?,
            Act::Trip(device) if self.is_drive(device) => {
                if let Standing::Drive(drive) = self.part(device)?.1
                    && !drive.tripped
                {
                    drive.trip(None);
                }
            }
            Act::Reset(device) if self.is_drive(device) => {
                if let Standing::Drive(drive) = self.part(device)?.1 {
                    drive.reset();
                }
            }
            Act::Trip(device) => {
                let breaker = self.breaker(device)?;
                if breaker.may_trip() {
                    breaker.trip(Tripped::ByHand);
                } else if breaker.tripped.is_none() {
                    return Err(Refused::IsOff);
                }
            }
            Act::Reset(device) => self.breaker(device)?.tripped = None,
            Act::Sense { device, on } => {
                let (kind, standing) = self.part(device)?;
                if let Standing::Sensor(sensor) = standing {
                    sensor.on = on;
                } else if let (Kind::Sensor, Standing::Switch { on: is }) = (kind, standing) {
                    *is = on;
                } else {
                    return Err(Refused::NotThisKind);
                }
            }
            Act::Turn { device, position } => {
                let Standing::Turns { positions, at, .. } = self.part(device)?.1 else { return Err(Refused::NotThisKind) };
                if position >= *positions {
                    return Err(Refused::NoSuchPosition);
                }
                *at = position;
            }
            Act::Output { device, channel, on } => self.card_of(device)?.set_output(channel, on)?,
            Act::Force { device, channel, value } => self.card_of(device)?.force(channel, value)?,
            Act::Set { thing, to } => self.set(thing, to)?,
            Act::ForceValue { device, channel, to } => self.force_value(device, channel, to)?,
            Act::Cut(id) => *self.cut_of(id)? = true,
            Act::MendWire(id) => *self.cut_of(id)? = false,
            Act::Lose(source) => self.set_source(source, true)?,
            Act::GiveBack(source) => self.set_source(source, false)?,
            Act::Fail { thing, fault: Fault::Under } => self.set_beyond(thing, Some(Side::Under))?,
            Act::Fail { thing, fault: Fault::Over } => self.set_beyond(thing, Some(Side::Over))?,
            Act::Fail { thing: Thing::Part(device), fault } => self.part(device)?.1.fail(fault)?,
            Act::Mend(Thing::Part(device)) => self.part(device)?.1.mend()?,
            Act::Mend(thing @ Thing::Output(..)) => self.set_beyond(thing, None)?,
            Act::Fail { .. } | Act::Mend(Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_)) => return Err(Refused::NotThisKind),
        }
        Ok(())
    }

    /// The volts at a point, against the return of what feeds it.
    pub fn volts(&self, point: Point) -> Volts {
        self.solution.volts(point)
    }

    /// The volts of `a` over `b`. `None`: nothing joins the two, or both are dead.
    pub fn between(&self, a: Point, b: Point) -> Option<Volts> {
        self.solution.between(a, b)
    }

    /// Whether a point has a voltage against the return of what feeds it.
    pub fn is_live(&self, point: Point) -> bool {
        self.solution.live(point)
    }

    /// The current of a wire. `None`: the circuit has no such wire.
    pub fn wire(&self, id: WireId) -> Option<Current> {
        self.wires.get(&id).map(|w| self.solution.wire(*w))
    }

    pub fn is_cut(&self, id: WireId) -> bool {
        self.wires.get(&id).and_then(|w| self.cut.get(*w)).copied().unwrap_or(false)
    }

    /// The current of a way, by its place in its device. `None`: the circuit has no such way.
    pub fn way(&self, device: Part, way: usize) -> Option<Current> {
        self.circuit.devices.get(device.0)?.ways.get(way)?;
        Some(self.solution.way(device.0, way))
    }

    /// Whether a way is closed. `None`: the circuit has no such way.
    pub fn is_closed(&self, device: Part, way: usize) -> Option<bool> {
        let way = self.circuit.devices.get(device.0)?.ways.get(way)?;
        Some(self.parts.get(device.0)?.closes(way))
    }

    /// What a device draws in the line that draws most, or a supply gives. `None`: the circuit has no such device.
    pub fn drawn(&self, device: Part) -> Option<Drawn> {
        self.parts.get(device.0).map(|_| self.solution.drawn(device.0))
    }

    /// How a device stands. `None`: the circuit has no such device.
    pub fn state(&self, device: Part) -> Option<State> {
        Some(self.parts.get(device.0)?.state(&self.solution, &self.figures))
    }

    /// How far the time of a timer or of the delayed outputs of a safety relay is. `None`: no time runs.
    pub fn timing(&self, device: Part) -> Option<Timing> {
        self.parts.get(device.0)?.timing(&self.figures)
    }

    /// The value an output of a PLC card was set to, whether or not the card is fed. `None`: there is no such output.
    pub fn output(&self, device: Part, channel: u32) -> Option<bool> {
        self.card(device)?.output(channel)
    }

    /// What an input of a PLC card reads. `None`: there is no such input.
    pub fn input(&self, device: Part, channel: u32) -> Option<bool> {
        self.card(device)?.input(channel)
    }

    /// What an input of a PLC card is forced to. `None`: it is not forced, or there is no such input.
    pub fn forced(&self, device: Part, channel: u32) -> Option<bool> {
        self.card(device)?.forced(channel)
    }

    /// Whether a mains is there: neither lost nor shut down.
    pub fn has_mains(&self, mains: usize) -> bool {
        self.mains.get(mains) == Some(&MainsPart::There)
    }

    /// What is wrong at this moment, the oldest first.
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    /// Every breaker and disconnect a person switches on, when there are any and all of them are off.
    pub fn all_off(&self) -> Option<Vec<Part>> {
        let devices = self.circuit.devices.iter().enumerate();
        let all: Vec<Part> = devices.filter(|(_, d)| d.is_switched_on()).map(|(i, _)| Part(i)).collect();
        (!all.is_empty() && all.iter().all(|part| self.state(*part) == Some(State::Off))).then_some(all)
    }

    /// A device's kind and how it stands.
    fn part(&mut self, device: Part) -> Result<(&Kind, &mut Standing), Refused> {
        let kind = self.circuit.devices.get(device.0).ok_or(Refused::NoSuchDevice)?.kind.as_ref().ok_or(Refused::UnknownKind)?;
        Ok((kind, self.parts.get_mut(device.0).ok_or(Refused::NoSuchDevice)?))
    }

    fn is_drive(&self, device: Part) -> bool {
        matches!(self.parts.get(device.0), Some(Standing::Drive(_)))
    }

    fn press(&mut self, device: Part, down: bool) -> Result<(), Refused> {
        let (hand, on) = match self.part(device)? {
            (Kind::Hand(hand), Standing::Switch { on }) => (hand, on),
            // Let go it goes back, and one that stays where it is stays.
            (_, Standing::Turns { springs, at, .. }) if !down && !springs.back().is_empty() => {
                *at = springs.back_from(*at).unwrap_or(*at);
                return Ok(());
            }
            _ => return Err(Refused::NotThisKind),
        };
        match hand {
            Hand::SpringsBack => *on = down,
            Hand::Stays => *on ^= down,
            Hand::Turns { .. } => return Err(Refused::NotThisKind),
        }
        Ok(())
    }

    fn breaker(&mut self, device: Part) -> Result<&mut BreakerPart, Refused> {
        let Standing::Breaker(breaker) = self.part(device)?.1 else { return Err(Refused::NotThisKind) };
        Ok(breaker)
    }

    fn card_of(&mut self, device: Part) -> Result<&mut CardPart, Refused> {
        let Standing::Card(card) = self.part(device)?.1 else { return Err(Refused::NotThisKind) };
        Ok(card)
    }

    fn card(&self, device: Part) -> Option<&CardPart> {
        if let Standing::Card(card) = self.parts.get(device.0)? { Some(card) } else { None }
    }

    fn switch(&mut self, device: Part, on: bool) -> Result<(), Refused> {
        if let (Kind::Disconnect, Standing::Switch { on: is }) = self.part(device)? {
            *is = on;
            return Ok(());
        }
        let breaker = self.breaker(device)?;
        if !breaker.switches {
            return Err(Refused::NotThisKind);
        }
        if on {
            breaker.tripped = None;
        }
        breaker.on = on;
        Ok(())
    }

    fn cut_of(&mut self, id: WireId) -> Result<&mut bool, Refused> {
        self.wires.get(&id).and_then(|w| self.cut.get_mut(*w)).ok_or(Refused::NoSuchWire)
    }

    fn set_source(&mut self, source: Source, lost: bool) -> Result<(), Refused> {
        match source {
            Source::Mains(m) => {
                *self.mains.get_mut(m).ok_or(Refused::NoSuchMains)? = if lost { MainsPart::Lost } else { MainsPart::There };
            }
            Source::Supply(device) => {
                let Standing::Supply(supply) = self.part(device)?.1 else { return Err(Refused::NotThisKind) };
                supply.lost = lost;
                supply.shut = None;
            }
        }
        Ok(())
    }

    fn step(&mut self, ms: u32) {
        let is_first = self.now_ms == 0;
        self.now_ms += u64::from(ms);
        let mut changed = false;
        let driven = if self.has_drives { self.driven() } else { Vec::new() };
        for (device, part) in self.parts.iter_mut().enumerate() {
            changed |= part.pass(device, &self.solution, &self.figures, ms, self.now_ms, driven.get(device).copied().flatten());
        }
        changed |= self.release();
        let due = self.parts.iter().enumerate().filter_map(|(d, p)| Some((d, p.is_due(d, &self.solution, &self.figures)?)));
        let due: Vec<(usize, f64)> = due.collect();
        let worst = self.first_to_open(&due);
        if let Some(worst) = worst {
            for device in self.in_one_way_with(worst) {
                self.parts.get_mut(device).into_iter().for_each(Standing::starts_anew);
            }
            self.parts.get_mut(worst).into_iter().for_each(|part| part.trip_after_its_time(worst, &self.solution));
            changed = true;
        }
        if changed {
            self.settle();
        }
        if self.follow(ms) {
            self.settle();
        } else if !changed && (is_first || self.notices.iter().any(|n| n.what == What::Chatters)) {
            self.tell();
        }
    }

    /// What carries too much for some time already and carries less with the poles of `device` open, or its output gone. An overload relay opens
    /// none itself: what it stops is what goes through it.
    fn in_one_way_with(&self, device: usize) -> Vec<usize> {
        let over = |(d, part): (usize, &Standing)| part.over(d, &self.solution).filter(|(ran_ms, _)| *ran_ms > 0).map(|(_, amps)| (d, amps));
        let all: Vec<(usize, f64)> = self.parts.iter().enumerate().filter_map(over).filter(|(d, _)| *d != device).collect();
        if all.is_empty() {
            return Vec::new();
        }
        let mut setting = self.setting();
        setting.closed.get_mut(device).into_iter().flatten().for_each(|closed| *closed = false);
        setting.supplies.get_mut(device).into_iter().for_each(|gives| *gives = false);
        let without = solve_on(&self.shape, &self.circuit, &setting, Some(&self.solution));
        let amps = |d: usize| self.parts.get(d).and_then(|part| part.over(d, &without)).map_or(0.0, |(_, amps)| amps);
        all.into_iter().filter(|(d, was)| amps(*d) < KEPT * was).map(|(d, _)| d).collect()
    }

    /// Has each release that is due trip its breakers. Whether one tripped.
    fn release(&mut self) -> bool {
        let mut tripped = false;
        for (release, breakers) in &self.releases {
            if !matches!(self.parts.get(*release), Some(Standing::Release(r)) if r.is_due) {
                continue;
            }
            for breaker in breakers {
                if let Some(Standing::Breaker(b)) = self.parts.get_mut(*breaker)
                    && b.may_trip()
                {
                    b.trip(Tripped::ByItself(Trip::ByRelease));
                    tripped = true;
                }
            }
        }
        tripped
    }

    /// Volts and amps for how everything stands now, with all that happens at once. Each turn opens, shuts or breaks something for
    /// good, so it comes to an end.
    fn settle(&mut self) {
        self.solved += 1;
        loop {
            self.feed_supplies();
            if !self.clear_a_short() && !self.break_what_is_over() {
                break;
            }
        }
        self.tell();
    }

    /// How the circuit stands now: what is cut, closed and there, and what each device takes and gives.
    pub fn setting(&self) -> Setting {
        let ways = |(device, part): (&Device, &Standing)| device.ways.iter().map(|w| part.closes(w)).collect();
        Setting {
            cut: self.cut.clone(),
            closed: self.circuit.devices.iter().zip(&self.parts).map(ways).collect(),
            mains: self.mains.iter().map(|m| *m == MainsPart::There).collect(),
            supplies: self.parts.iter().map(|p| matches!(p, Standing::Supply(s) if s.gives)).collect(),
            takes: self.parts.iter().zip(&self.shares).map(|(part, shares)| if *shares { 0.0 } else { part.takes() }).collect(),
            gives: self.parts.iter().map(Standing::gives).collect(),
            drives: self.parts.iter().map(|p| if let Standing::Drive(d) = p { d.gives() } else { None }).collect(),
            fed: self.parts.iter().map(|p| p.feed().is_none_or(|feed| feed.is_fed())).collect(),
        }
    }

    /// The volts and amps for how the circuit stands now, as [`solve`](super::solve::solve) gives them, on what is kept of its shape.
    pub fn solve_from(&self, before: Option<&Solution>) -> Solution {
        solve_on(&self.shape, &self.circuit, &self.setting(), before)
    }

    /// Solves, and has each supply give its output or not by what it has at its input. One that stops does not start again in the same
    /// moment, so a supply that takes away its own input comes to rest.
    fn feed_supplies(&mut self) {
        let mut stopped = BTreeSet::new();
        loop {
            self.solution = self.solve_from(Some(&self.solution));
            self.worked_out += self.solution.worked_out() as u64;
            let mut changed = false;
            for (device, part) in self.parts.iter_mut().enumerate() {
                if let Standing::Supply(supply) = part {
                    let fed = supply.is_fed(&self.solution, &self.figures) && !stopped.contains(&device);
                    if fed != supply.gives {
                        supply.gives = fed;
                        changed = true;
                        if !fed {
                            stopped.insert(device);
                        }
                    }
                }
            }
            if !changed {
                return;
            }
        }
    }

    /// Opens one thing that carries far too much. Whether there was one.
    fn clear_a_short(&mut self) -> bool {
        let shorted_supplies = (0..self.parts.len()).filter_map(|d| Some((d, self.solution.shorted_supply(d)?)));
        let shorted_supplies: Vec<(usize, f64)> = shorted_supplies.collect();
        let least: Vec<(usize, f64)> = shorted_supplies.iter().map(|(d, amps)| (*d, 1.0 / amps)).collect();
        let shorted_supply = self.first_to_open(&least).and_then(|first| shorted_supplies.into_iter().find(|(d, _)| *d == first));
        let shorted_mains = (0..self.mains.len()).find_map(|m| Some((m, self.solution.shorted_mains(m)?)));
        let short = [shorted_supply, shorted_mains].into_iter().flatten().map(|(_, amps)| amps).min_by(f64::total_cmp);

        let mut trips: Vec<(usize, Trip)> = Vec::new();
        let mut smallest: Vec<(usize, f64)> = Vec::new();
        for (device, part) in self.parts.iter().enumerate() {
            let Standing::Breaker(b) = part else { continue };
            let Some(rated) = b.made.rated.filter(|_| b.may_trip()) else { continue };
            let amps = b.amps(device, &self.solution);
            let trip = if b.switches && short.is_some_and(|short| amps >= short * OF_A_SHORT) {
                Trip::Short { amps, rated }
            } else if b.made.at_once.is_some_and(|times| amps > 0.0 && amps >= times * rated) {
                Trip::AtOnce { amps, rated }
            } else {
                continue;
            };
            trips.push((device, trip));
            smallest.push((device, 1.0 / rated));
        }
        if let Some((device, trip)) = self.first_to_open(&smallest).and_then(|first| trips.into_iter().find(|(d, _)| *d == first)) {
            if let Some(Standing::Breaker(b)) = self.parts.get_mut(device) {
                b.trip(Tripped::ByItself(trip));
            }
            return true;
        }
        if let Some((device, amps)) = shorted_supply {
            let why = What::Shorted { amps };
            if let Some(Standing::Supply(s)) = self.parts.get_mut(device) {
                s.shut(why);
            } else if let Some(Standing::Drive(d)) = self.parts.get_mut(device) {
                d.trip(Some(why));
            }
            return true;
        }
        if let Some((mains, amps)) = shorted_mains {
            if let Some(part) = self.mains.get_mut(mains) {
                *part = MainsPart::Shorted { amps };
            }
            return true;
        }
        false
    }

    fn break_what_is_over(&mut self) -> bool {
        let mut broke = false;
        for part in &mut self.parts {
            broke |= part.breaks(&self.solution, &self.figures);
        }
        broke
    }

    /// Brings the notices up to what is wrong now: one whose cause is still there stays with its time.
    fn tell(&mut self) {
        let mut wrongs = self.wrongs();
        let mut kept = Vec::new();
        for mut notice in std::mem::take(&mut self.notices) {
            if let Some(same) = wrongs.iter().position(|(about, what)| *about == notice.about && what.is_like(&notice.what)) {
                notice.what = wrongs.remove(same).1;
                kept.push(notice);
            }
        }
        kept.extend(wrongs.into_iter().map(|(about, what)| Notice { at_ms: self.now_ms, about, what }));
        self.notices = kept;
    }

    fn wrongs(&self) -> Vec<(About, What)> {
        let mut out = Vec::new();
        for (mains, part) in self.mains.iter().enumerate() {
            match part {
                MainsPart::Shorted { amps } => out.push((About::Mains(mains), What::Shorted { amps: *amps })),
                MainsPart::There | MainsPart::Lost => {}
            }
        }
        for (device, part) in self.parts.iter().enumerate() {
            out.extend(part.wrongs(&self.solution, &self.figures).into_iter().map(|what| (About::Device(Part(device)), what)));
        }
        out.extend(self.value_wrongs());
        out.extend(self.mixed());
        out
    }

    /// AC and DC on one point: said once for all that hangs together, about the first wire that has both, else the first device.
    fn mixed(&self) -> Vec<(About, What)> {
        let wires = self.circuit.wires.iter().flat_map(|w| w.ends.map(|p| (About::Wire(w.id), p)));
        let ways = self.circuit.devices.iter().enumerate();
        let ways = ways.flat_map(|(d, device)| device.ways.iter().flat_map(move |w| w.ends.map(|p| (About::Device(Part(d)), p))));
        let mut said = BTreeSet::new();
        let mut out = Vec::new();
        for (about, point) in wires.chain(ways) {
            let volts = self.solution.volts(point);
            let (ac, dc) = (volts.ac_size(), volts.dc.abs());
            if ac >= CLEAR_VOLTS && dc >= CLEAR_VOLTS && said.insert(self.solution.island(point)) {
                out.push((about, What::Mixed { ac, dc }));
            }
        }
        out
    }
}
