//! All that went wrong in a trial, and when: what is wrong now, and what was and is over.
//!
//! # Semantics
//! - It is written at every step of the circuit, so that a short that trips its breaker at once is there to be read.
//! - What a person did is there too, and says so ([`Wrong::by_hand`]): a wire cut, a supply taken away, a fault made, a breaker tripped.
//! - One that is over stays with its times until [`Trial::clear_wrongs`], or until the circuit begins anew. The last [`MOST`] stay.
//! - A cause that comes back is a new one, but for one that was away for less than [`FLICKER_MS`]: that goes on.
//!
//! Excluded: what the drawing does not say, which is no matter of time ([`super::Trial::read`]).

use std::mem::{Discriminant, discriminant};

use ecad_electrical::checks::Severity;
use ecad_electrical::circuits::simulation::model::{Kind, Part, Thing};
use ecad_electrical::circuits::simulation::run::{About, Fault, Notice, Run, Source, State, What};

use super::Trial;

/// The most that are kept.
pub const MOST: usize = 200;
/// A cause away for less than this goes on, in milliseconds of the circuit.
pub const FLICKER_MS: u64 = 200;

/// Why something is wrong.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cause {
    ByItself(What),
    /// It carries more than it does for good, and trips if that lasts.
    TooMuch {
        amps: f64,
        rated: f64,
    },
    /// A person tripped it.
    Tripped,
    /// A person cut the wire.
    Cut,
    /// A person took the supply away.
    Lost,
    /// A person made this fault.
    Fault(Fault),
}

/// One thing that is or was wrong.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wrong {
    pub thing: Thing,
    pub cause: Cause,
    pub from_ms: u64,
    /// Since when it is over.
    pub to_ms: Option<u64>,
}

impl Wrong {
    /// What the circuit noticed by itself.
    fn noticed(n: &Notice) -> Wrong {
        let thing = match n.about {
            About::Device(part) => Thing::Part(part),
            About::Wire(wire) => Thing::Wire(wire),
            About::Mains(mains) => Thing::Mains(mains),
        };
        Wrong { thing, cause: Cause::ByItself(n.what), from_ms: n.at_ms, to_ms: None }
    }
}

impl Cause {
    /// Whether a person did it.
    pub fn by_hand(&self) -> bool {
        match self {
            Cause::ByItself(_) | Cause::TooMuch { .. } => false,
            Cause::Tripped | Cause::Cut | Cause::Lost | Cause::Fault(_) => true,
        }
    }

    pub fn severity(&self) -> Severity {
        match self {
            Cause::ByItself(what) => severity(what),
            Cause::TooMuch { .. } => Severity::Warning,
            Cause::Tripped | Cause::Cut | Cause::Lost | Cause::Fault(_) => Severity::Note,
        }
    }

    /// What sort it is, whatever its figures.
    fn sort(&self) -> (Discriminant<Cause>, Option<Discriminant<What>>, Option<Fault>) {
        let (what, fault) = match self {
            Cause::ByItself(what) => (Some(discriminant(what)), None),
            Cause::Fault(fault) => (None, Some(*fault)),
            Cause::TooMuch { .. } | Cause::Tripped | Cause::Cut | Cause::Lost => (None, None),
        };
        (discriminant(self), what, fault)
    }
}

/// An error where something stopped, broke or cannot work as it is drawn; a warning where it may do otherwise than was meant.
fn severity(what: &What) -> Severity {
    match what {
        What::Tripped(_)
        | What::Overloaded { .. }
        | What::Shorted { .. }
        | What::TooHigh { .. }
        | What::TooLow { .. }
        | What::Broken { .. }
        | What::WrongSort { .. }
        | What::Reversed
        | What::PhaseMissing
        | What::WindingsWrong
        | What::Chatters
        | What::Mixed { .. }
        | What::ChannelsJoined
        | What::OutputSwapped
        | What::SignalShorted { .. }
        | What::LoopBroken { .. }
        | What::InputReversed { .. }
        | What::OtherSignal { .. }
        | What::TwoSensors { .. }
        | What::OtherPoint { .. } => Severity::Error,
        What::InputUnclear { .. }
        | What::ChannelStayed { .. }
        | What::FeedbackOpen
        | What::GoesNowhere { .. }
        | What::NotDriven { .. }
        | What::NoSignal { .. }
        | What::OverEnd { .. } => Severity::Warning,
    }
}

/// What was written of a trial.
#[derive(Debug, Default)]
pub(super) struct Wrongs {
    /// In the order they came.
    all: Vec<Wrong>,
    /// The notices of the run when they were read last.
    seen: Vec<Notice>,
    changed: u64,
}

impl Wrongs {
    fn anew(&mut self) {
        self.all.clear();
        self.seen.clear();
        self.changed += 1;
    }

    /// Reads what the circuit found by itself.
    pub(super) fn take(&mut self, run: &Run) {
        if run.notices() == self.seen {
            return;
        }
        self.seen = run.notices().to_vec();
        let now = self.seen.iter().map(Wrong::noticed).collect();
        self.write(now, run.now_ms(), |cause| matches!(cause, Cause::ByItself(_)));
    }

    /// Has those `of` a sort that are there `now` go on or begin, and the others of it end.
    fn write(&mut self, now: Vec<Wrong>, now_ms: u64, of: impl Fn(&Cause) -> bool) {
        let mut goes_on = vec![false; self.all.len()];
        for new in now {
            let is_it = |w: &Wrong| w.thing == new.thing && w.cause.sort() == new.cause.sort() && w.to_ms.is_none_or(|to| now_ms < to + FLICKER_MS);
            let same = self.all.iter_mut().zip(&mut goes_on).rev().find(|(w, on)| !**on && is_it(w));
            if let Some((w, on)) = same {
                *on = true;
                let next = Wrong { cause: new.cause, to_ms: None, ..*w };
                self.changed += u64::from(*w != next);
                *w = next;
            } else {
                self.all.push(new);
                goes_on.push(true);
                self.changed += 1;
            }
        }
        for (w, _) in self.all.iter_mut().zip(goes_on).filter(|(w, on)| !on && w.to_ms.is_none() && of(&w.cause)) {
            w.to_ms = Some(now_ms);
            self.changed += 1;
        }
        while self.all.len() > MOST {
            // What is still wrong stays longest.
            let oldest = self.all.iter().position(|w| w.to_ms.is_some()).unwrap_or(0);
            self.all.remove(oldest);
        }
    }
}

impl Trial {
    /// What is and what was wrong since the circuit began, in the order it came.
    pub fn wrongs(&self) -> &[Wrong] {
        &self.wrongs.all
    }

    /// Counts the changes of [`Trial::wrongs`].
    pub fn wrongs_changed(&self) -> u64 {
        self.wrongs.changed
    }

    /// Forgets what is over.
    pub fn clear_wrongs(&mut self) {
        self.wrongs.all.retain(|w| w.to_ms.is_none());
        self.wrongs.changed += 1;
    }

    pub(super) fn wrongs_anew(&mut self) {
        self.wrongs.anew();
        self.note_wrongs();
    }

    /// Writes what is wrong at this moment.
    pub(super) fn note_wrongs(&mut self) {
        let mut wrongs = std::mem::take(&mut self.wrongs);
        let run = self.run();
        wrongs.take(run);
        let now_ms = run.now_ms();
        let now = self.made().into_iter().map(|(thing, cause)| Wrong { thing, cause, from_ms: now_ms, to_ms: None }).collect();
        wrongs.write(now, now_ms, |cause| !matches!(cause, Cause::ByItself(_)));
        self.wrongs = wrongs;
    }

    /// What a person did that is there still, and what is on its way to a trip.
    fn made(&self) -> Vec<(Thing, Cause)> {
        let run = self.run();
        let mut out: Vec<(Thing, Cause)> = self.cut_wires().into_iter().map(|w| (Thing::Wire(w), Cause::Cut)).collect();
        out.extend(self.lost.iter().map(|source| {
            let thing = match source {
                Source::Mains(mains) => Thing::Mains(*mains),
                Source::Supply(part) => Thing::Part(*part),
            };
            (thing, Cause::Lost)
        }));
        out.extend(self.faults.iter().map(|(part, fault)| (Thing::Part(*part), Cause::Fault(*fault))));
        let holds = self.begins.figures.holds;
        for (i, device) in run.circuit().devices.iter().enumerate() {
            let Some(Kind::Breaker(made)) = &device.kind else { continue };
            let (part, thing) = (Part(i), Thing::Part(Part(i)));
            if run.state(part) == Some(State::Tripped) {
                let by_itself = run.notices().iter().any(|n| n.about == About::Device(part) && matches!(n.what, What::Tripped(_)));
                out.extend((!by_itself).then_some((thing, Cause::Tripped)));
                continue;
            }
            let amps = (0..device.ways.len()).filter_map(|w| run.way(part, w)).map(|c| c.amps()).fold(0.0, f64::max);
            out.extend(made.rated.filter(|rated| amps > rated * holds).map(|rated| (thing, Cause::TooMuch { amps, rated })));
        }
        out
    }

    /// The devices a person switches by hand, but for those that only trip.
    fn switched(&self) -> Vec<Part> {
        let parts = (0..self.run().circuit().devices.len()).map(Part);
        parts.filter(|part| self.is_switched_on(*part).is_some()).collect()
    }

    /// Whether a breaker or a disconnect is on. `None`: it is neither, or cannot be switched.
    fn is_switched_on(&self, part: Part) -> Option<bool> {
        use ecad_electrical::circuits::simulation::model::Moves;
        let device = self.run().circuit().devices.get(part.0)?;
        let switches = match device.kind.as_ref()? {
            Kind::Disconnect => true,
            Kind::Breaker(_) => device.ways.iter().any(|w| w.moves == Moves::WithDevice),
            Kind::Passthrough
            | Kind::Hand(_)
            | Kind::Sensor
            | Kind::FedSensor(_)
            | Kind::Transmitter(_)
            | Kind::Coil(_)
            | Kind::Impulse(_)
            | Kind::Latching(_)
            | Kind::Timer(_)
            | Kind::SafetyRelay(_)
            | Kind::Card(_)
            | Kind::Supply(_)
            | Kind::Load(_) => false,
        };
        switches.then(|| self.run().state(part) == Some(State::On))
    }

    /// Whether the circuit has breakers or disconnects and each of them is off.
    pub fn is_all_off(&self) -> bool {
        let all = self.switched();
        !all.is_empty() && all.iter().all(|part| self.is_switched_on(*part) == Some(false))
    }

    /// Switches every breaker and disconnect of the project on, from the incoming one down, or off, in the other direction.
    ///
    /// # Errors
    /// A test runs.
    pub fn switch_all(&mut self, on: bool) -> Result<(), super::NotDone> {
        use ecad_electrical::circuits::simulation::run::Act;
        if self.is_testing() {
            return Err(super::NotDone::TestRuns);
        }
        let mut left = self.switched();
        left.retain(|part| self.is_switched_on(*part) == Some(!on));
        if !on {
            left.reverse();
        }
        while !left.is_empty() {
            let is_fed = |part: &Part| {
                let ways = self.run().circuit().devices.get(part.0).map(|d| d.ways.as_slice()).unwrap_or_default();
                ways.iter().flat_map(|w| w.ends).any(|p| self.run().is_live(p))
            };
            // With nothing more that is fed, the rest as they come.
            let mut now: Vec<Part> = left.iter().copied().filter(|part| on && is_fed(part)).collect();
            if now.is_empty() {
                now.clone_from(&left);
            }
            left.retain(|part| !now.contains(part));
            for device in now {
                self.act(Act::Switch { device, on })?;
            }
        }
        Ok(())
    }
}
