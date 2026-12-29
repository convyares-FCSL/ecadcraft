//! A circuit tried over time: what a person does to it, what moves, and what goes wrong.
//!
//! # Semantics
//! - It goes in steps of at most 5 ms: the volts, then what they move, then the volts again. A relay that switches itself off
//!   moves at each of its times and is said to chatter; it never holds the program up.
//! - It begins as drawn: breakers, disconnects and supplies on, switches at rest, nothing cut and no fault.
//! - **Too much current:** a breaker trips after its time, or at once. Of several at the same moment one trips, and the
//!   others begin their time again: after its time the one that is most over its rating, at once the one with the smallest
//!   rating. A supply shuts down in the same way.
//! - **A short circuit** trips the smallest breaker that carries it. With none that can open, the source itself shuts down.
//! - What tripped, shut down or broke stays so until a person puts it right.
//! - A motor with a phase missing does not start, and one that loses a phase runs down: it is no picture of the hum and the heat.

mod notices;
mod parts;

pub use notices::{About, Notice, Trip, What};

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{DeviceId, WireId};

use super::model::{Circuit, Device, Figures, Hand, Kind, Point, Volts};
use super::solve::{CLEAR_VOLTS, Current, Drawn, Setting, Solution, solve};
use parts::{BreakerPart, Part, Tripped};

/// The longest step, in milliseconds.
const STEP_MS: u32 = 5;

/// What a person or a test does to a circuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Works a switch: one that springs back is held, one that stays goes over to its other position.
    Press(DeviceId),
    /// Lets a switch go. One that stays does not move.
    LetGo(DeviceId),
    /// Switches a disconnect or a breaker. Switching on a breaker that tripped is how it comes back.
    Switch {
        device: DeviceId,
        on: bool,
    },
    /// Trips a breaker, a fuse or an overload relay.
    Trip(DeviceId),
    /// Resets what tripped. A breaker is then off; an overload relay is as before.
    Reset(DeviceId),
    /// Switches a sensor.
    Sense {
        device: DeviceId,
        on: bool,
    },
    Cut(WireId),
    MendWire(WireId),
    Lose(Source),
    /// Gives back a source that was lost or that shut down.
    GiveBack(Source),
    Fail {
        device: DeviceId,
        fault: Fault,
    },
    /// Takes the fault away, and makes a broken device whole.
    Mend(DeviceId),
}

/// Something that feeds the circuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// By its place in the circuit.
    Mains(usize),
    Supply(DeviceId),
}

/// A fault a person can make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Once pulled in, the contacts of a coil never let go again.
    Welded,
    /// A coil's contacts stay where they are.
    CoilStuck,
    /// A motor does not turn and draws six times its current; a valve does not move.
    Jammed,
    /// A load draws nothing any more.
    BurntOut,
}

/// Why something cannot be done. Nothing has changed then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("the circuit has no such device")]
    NoSuchDevice,
    #[error("the circuit has no such wire")]
    NoSuchWire,
    #[error("the circuit has no such mains")]
    NoSuchMains,
    #[error("nothing says what this device is")]
    UnknownKind,
    #[error("that cannot be done to a device of this kind")]
    NotThisKind,
    #[error("it is off, so it cannot trip")]
    IsOff,
}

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

/// A circuit being tried.
///
/// # Example
/// ```
/// use ecad_electrical::circuits::simulation::{model::{Circuit, Figures}, run::Run};
///
/// let mut run = Run::new(Circuit::default(), Figures::default());
/// run.advance(20);
/// assert_eq!(run.now_ms(), 20);
/// assert!(run.notices().is_empty());
/// ```
#[derive(Debug, Clone)]
pub struct Run {
    circuit: Circuit,
    figures: Figures,
    devices: BTreeMap<DeviceId, usize>,
    wires: BTreeMap<WireId, usize>,
    now_ms: u64,
    parts: Vec<Part>,
    mains: Vec<MainsPart>,
    cut: Vec<bool>,
    solution: Solution,
    notices: Vec<Notice>,
}

impl Run {
    pub fn new(circuit: Circuit, figures: Figures) -> Run {
        let mut run = Run {
            devices: circuit.devices.iter().enumerate().map(|(i, d)| (d.id, i)).collect(),
            wires: circuit.wires.iter().enumerate().map(|(i, w)| (w.id, i)).collect(),
            circuit,
            figures,
            now_ms: 0,
            parts: Vec::new(),
            mains: Vec::new(),
            cut: Vec::new(),
            solution: Solution::default(),
            notices: Vec::new(),
        };
        run.reset();
        run
    }

    /// Everything as drawn, at time 0.
    pub fn reset(&mut self) {
        self.now_ms = 0;
        self.parts = self.circuit.devices.iter().map(Part::new).collect();
        self.mains = vec![MainsPart::There; self.circuit.mains.len()];
        self.cut = vec![false; self.circuit.wires.len()];
        self.solution = Solution::default();
        self.notices.clear();
        self.settle();
    }

    /// Lets time pass.
    pub fn advance(&mut self, ms: u32) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(STEP_MS);
            self.step(step);
            left -= step;
        }
    }

    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    pub fn circuit(&self) -> &Circuit {
        &self.circuit
    }

    /// Does something to the circuit. Volts and amps follow at once; what they move takes its time.
    ///
    /// # Errors
    /// [`Refused`] when the circuit has no such thing, or it cannot be done to it.
    pub fn act(&mut self, act: Act) -> Result<(), Refused> {
        match act {
            Act::Press(id) => self.press(id, true)?,
            Act::LetGo(id) => self.press(id, false)?,
            Act::Switch { device, on } => self.switch(device, on)?,
            Act::Trip(id) => {
                let breaker = self.breaker(id)?;
                if breaker.may_trip() {
                    breaker.trip(Tripped::ByHand);
                } else if breaker.tripped.is_none() {
                    return Err(Refused::IsOff);
                }
            }
            Act::Reset(id) => self.breaker(id)?.tripped = None,
            Act::Sense { device, on } => {
                let (Kind::Sensor, Part::Switch { on: is }) = self.part(device)? else { return Err(Refused::NotThisKind) };
                *is = on;
            }
            Act::Cut(id) => *self.cut_of(id)? = true,
            Act::MendWire(id) => *self.cut_of(id)? = false,
            Act::Lose(source) => self.set_source(source, true)?,
            Act::GiveBack(source) => self.set_source(source, false)?,
            Act::Fail { device, fault } => self.part(device)?.1.fail(fault)?,
            Act::Mend(id) => self.part(id)?.1.mend()?,
        }
        self.settle();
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
    pub fn way(&self, id: DeviceId, way: usize) -> Option<Current> {
        let device = self.devices.get(&id)?;
        self.circuit.devices.get(*device)?.ways.get(way)?;
        Some(self.solution.way(*device, way))
    }

    /// Whether a way is closed. `None`: the circuit has no such way.
    pub fn is_closed(&self, id: DeviceId, way: usize) -> Option<bool> {
        let device = *self.devices.get(&id)?;
        let way = self.circuit.devices.get(device)?.ways.get(way)?;
        Some(self.parts.get(device)?.closes(way))
    }

    /// What a load or a coil draws in each line, or a supply gives. `None`: the circuit has no such device.
    pub fn drawn(&self, id: DeviceId) -> Option<Drawn> {
        self.devices.get(&id).map(|d| self.solution.drawn(*d))
    }

    /// How a device stands. `None`: the circuit has no such device.
    pub fn state(&self, id: DeviceId) -> Option<State> {
        let part = self.parts.get(*self.devices.get(&id)?)?;
        Some(part.state(&self.solution, &self.figures))
    }

    /// Whether a mains is there: neither lost nor shut down.
    pub fn has_mains(&self, mains: usize) -> bool {
        self.mains.get(mains) == Some(&MainsPart::There)
    }

    /// What is wrong at this moment, the oldest first.
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    /// A device's kind and how it stands.
    fn part(&mut self, id: DeviceId) -> Result<(&Kind, &mut Part), Refused> {
        let device = *self.devices.get(&id).ok_or(Refused::NoSuchDevice)?;
        let kind = self.circuit.devices.get(device).ok_or(Refused::NoSuchDevice)?.kind.as_ref().ok_or(Refused::UnknownKind)?;
        Ok((kind, self.parts.get_mut(device).ok_or(Refused::NoSuchDevice)?))
    }

    fn press(&mut self, id: DeviceId, down: bool) -> Result<(), Refused> {
        let (Kind::Hand(hand), Part::Switch { on }) = self.part(id)? else { return Err(Refused::NotThisKind) };
        match hand {
            Hand::SpringsBack => *on = down,
            Hand::Stays => *on ^= down,
        }
        Ok(())
    }

    fn breaker(&mut self, id: DeviceId) -> Result<&mut BreakerPart, Refused> {
        let Part::Breaker(breaker) = self.part(id)?.1 else { return Err(Refused::NotThisKind) };
        Ok(breaker)
    }

    fn switch(&mut self, id: DeviceId, on: bool) -> Result<(), Refused> {
        if let (Kind::Disconnect, Part::Switch { on: is }) = self.part(id)? {
            *is = on;
            return Ok(());
        }
        let breaker = self.breaker(id)?;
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
            Source::Supply(id) => {
                let Part::Supply(supply) = self.part(id)?.1 else { return Err(Refused::NotThisKind) };
                supply.lost = lost;
                supply.shut = None;
            }
        }
        Ok(())
    }

    fn step(&mut self, ms: u32) {
        self.now_ms += u64::from(ms);
        let mut changed = false;
        for (device, part) in self.parts.iter_mut().enumerate() {
            changed |= part.pass(device, &self.solution, &self.figures, ms, self.now_ms);
        }
        let due = self.parts.iter().enumerate().filter_map(|(d, p)| Some((p.is_due(d, &self.solution, &self.figures)?, d)));
        if let Some((_, worst)) = due.max_by(|a, b| a.0.total_cmp(&b.0)) {
            for (device, part) in self.parts.iter_mut().enumerate() {
                if device == worst {
                    part.trip_after_its_time(device, &self.solution);
                } else {
                    part.starts_anew();
                }
            }
            changed = true;
        }
        if changed {
            self.settle();
        } else if self.notices.iter().any(|n| n.what == What::Chatters) {
            self.tell();
        }
    }

    /// Volts and amps for how everything stands now, with all that happens at once. Each turn opens, shuts or breaks something for
    /// good, so it comes to an end.
    fn settle(&mut self) {
        loop {
            self.feed_supplies();
            if !self.clear_a_short() && !self.break_what_is_over() {
                break;
            }
        }
        self.tell();
    }

    fn solve(&mut self) {
        let ways = |(device, part): (&Device, &Part)| device.ways.iter().map(|w| part.closes(w)).collect();
        let setting = Setting {
            cut: self.cut.clone(),
            closed: self.circuit.devices.iter().zip(&self.parts).map(ways).collect(),
            mains: self.mains.iter().map(|m| *m == MainsPart::There).collect(),
            supplies: self.parts.iter().map(|p| matches!(p, Part::Supply(s) if s.gives)).collect(),
            takes: self.parts.iter().map(Part::takes).collect(),
        };
        self.solution = solve(&self.circuit, &setting, Some(&self.solution));
    }

    /// Solves, and has each supply give its output or not by what it has at its input. One that stops does not start again in the same
    /// moment, so a supply that takes away its own input comes to rest.
    fn feed_supplies(&mut self) {
        let mut stopped = BTreeSet::new();
        loop {
            self.solve();
            let mut changed = false;
            for (device, part) in self.parts.iter_mut().enumerate() {
                if let Part::Supply(supply) = part {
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
        let shorted_supply = shorted_supplies.min_by(|a, b| a.1.total_cmp(&b.1));
        let shorted_mains = (0..self.mains.len()).find_map(|m| Some((m, self.solution.shorted_mains(m)?)));
        let short = [shorted_supply, shorted_mains].into_iter().flatten().map(|(_, amps)| amps).min_by(f64::total_cmp);

        let mut smallest: Option<(f64, usize, Trip)> = None;
        for (device, part) in self.parts.iter().enumerate() {
            let Part::Breaker(b) = part else { continue };
            let Some(rated) = b.made.rated.filter(|_| b.may_trip()) else { continue };
            let amps = b.amps(device, &self.solution);
            // Over three phases a pole carries less than the whole of it.
            let trip = if b.switches && short.is_some_and(|short| amps >= short / 2.0) {
                Trip::Short { amps, rated }
            } else if b.made.at_once.is_some_and(|times| amps > 0.0 && amps >= times * rated) {
                Trip::AtOnce { amps, rated }
            } else {
                continue;
            };
            if smallest.is_none_or(|(least, _, _)| rated < least) {
                smallest = Some((rated, device, trip));
            }
        }
        if let Some((_, device, trip)) = smallest {
            if let Some(Part::Breaker(b)) = self.parts.get_mut(device) {
                b.trip(Tripped::ByItself(trip));
            }
            return true;
        }
        if let Some((device, amps)) = shorted_supply {
            if let Some(Part::Supply(s)) = self.parts.get_mut(device) {
                s.shut(What::Shorted { amps });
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
        for (device, part) in self.circuit.devices.iter().zip(&self.parts) {
            out.extend(part.wrongs(&self.solution, &self.figures).into_iter().map(|what| (About::Device(device.id), what)));
        }
        out.extend(self.mixed());
        out
    }

    /// AC and DC on one point: said once for all that hangs together, about the first wire that has both, else the first device.
    fn mixed(&self) -> Vec<(About, What)> {
        let wires = self.circuit.wires.iter().flat_map(|w| w.ends.map(|p| (About::Wire(w.id), p)));
        let ways = self.circuit.devices.iter().flat_map(|d| d.ways.iter().flat_map(|w| w.ends.map(|p| (About::Device(d.id), p))));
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
