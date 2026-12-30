//! How a run begins, and the sensors that follow a device.
//!
//! # Semantics
//! - **How it begins** is done to the circuit as drawn at time 0, one act after the other, and again at each reset. An act the circuit
//!   refuses is left out; whoever takes them from a person looks first ([`Setup::begins`](super::super::setup::Setup::begins)).
//! - **A sensor that follows a device** moves so long after the device began to run, and goes back at once when it stops. A device runs
//!   while it is on ([`State::is_on`](super::State::is_on)): a motor until it stands still. One that is on from the beginning
//!   begins to run with the first step.
//! - One that gives a value goes evenly to it in that time while the device runs, and as fast back to its low end when it stops.
//! - What a person or a test does to the sensor wins, until the device starts or stops the next time.
//! - A sensor may follow itself through the circuit. It looks once in each step, so it never holds the program up.

use super::super::model::{Figures, Part, Thing};
use super::{Act, Run};

/// The milliseconds between two values of one that moves evenly.
pub(in super::super) const EVENLY_MS: u32 = 50;

/// All that a run is given beside its circuit. The figures alone will do.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Begins {
    pub figures: Figures,
    /// What is done at time 0, in order.
    pub acts: Vec<Act>,
    pub follows: Vec<Follow>,
}

impl From<Figures> for Begins {
    fn from(figures: Figures) -> Begins {
        Begins { figures, ..Begins::default() }
    }
}

/// A sensor that follows a device.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    pub sensor: Part,
    pub device: Part,
    /// How long the device has to run until the sensor has moved.
    pub after_ms: u32,
    pub then: Then,
}

/// Where a sensor goes while its device runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Then {
    /// It senses something: its contact open at rest closes. It senses nothing while the device stands.
    On,
    /// It senses nothing any more. It senses something while the device stands.
    Off,
    /// To this value, from its low end.
    To(f64),
}

/// A sensor that follows, as it stands.
#[derive(Debug, Clone)]
pub(super) struct Following {
    made: Follow,
    runs: bool,
    /// How long it has not moved, though it is to: since the device began to run, or since its last value.
    ran_ms: u32,
    /// There is nothing left to do until the device starts or stops: it is where it is to be, or a person put it elsewhere.
    rests: bool,
}

impl Following {
    pub(super) fn new(made: Follow) -> Following {
        Following { made, runs: false, ran_ms: 0, rests: true }
    }

    fn sense(&self, on: bool) -> Act {
        Act::Sense { device: self.made.sensor, on }
    }

    /// Lets the time pass. What the sensor does now.
    fn pass(&mut self, run: &Run, ms: u32) -> Option<Act> {
        let runs = run.state(self.made.device).and_then(super::State::is_on) == Some(true);
        if runs == self.runs {
            self.ran_ms = self.ran_ms.saturating_add(ms);
        } else {
            (self.runs, self.ran_ms, self.rests) = (runs, 0, false);
        }
        if self.rests {
            return None;
        }
        let to = match self.made.then {
            Then::On | Then::Off => {
                self.rests = !runs || self.ran_ms >= self.made.after_ms;
                return self.rests.then(|| self.sense(runs == (self.made.then == Then::On)));
            }
            Then::To(to) => to,
        };
        let thing = Thing::Part(self.made.sensor);
        let (is, low) = (run.set_to(thing)?, run.circuit().takes(thing)?.low);
        let wanted = if runs { to } else { low };
        let way = (to - low).abs() * f64::from(self.ran_ms) / f64::from(self.made.after_ms.max(1));
        // A crumb more, for the rounding of all the steps before.
        self.rests = self.made.after_ms == 0 || (wanted - is).abs() <= way * (1.0 + 1e-6);
        if !self.rests && self.ran_ms < EVENLY_MS {
            return None;
        }
        self.ran_ms = 0;
        let to = if self.rests { wanted } else { is + (wanted - is).clamp(-way, way) };
        (to != is).then_some(Act::Set { thing, to })
    }
}

impl Run {
    /// Puts everything where it is to begin.
    pub(super) fn begin(&mut self) {
        let mut acts = Vec::new();
        for following in &mut self.follows {
            *following = Following::new(following.made);
            acts.extend((following.made.then == Then::Off).then(|| following.sense(true)));
        }
        acts.extend(self.first.iter().copied());
        for act in acts {
            // One that is refused has changed nothing.
            if self.perform(act).is_ok() {
                self.by_hand(act);
            }
        }
    }

    /// A sensor that a person works follows no more, until its device starts or stops. One that is set is whole again, and so is an output.
    /// The coils move after what was switched; a value that is set, often many times in a second, switches nothing.
    pub(super) fn by_hand(&mut self, act: Act) {
        if !matches!(act, Act::Set { .. } | Act::ForceValue { .. }) {
            for part in &mut self.parts {
                if let super::parts::Standing::Coil(coil) = part {
                    coil.led();
                }
            }
        }
        if let Act::Set { thing, .. } = act {
            // It was set just now, so it is one that can fail.
            let _ = self.set_beyond(thing, None);
        }
        let (Act::Sense { device, .. } | Act::Set { thing: Thing::Part(device), .. }) = act else { return };
        self.follows.iter_mut().filter(|f| f.made.sensor == device).for_each(|f| f.rests = true);
    }

    /// Has each sensor follow its device. Whether one moved.
    pub(super) fn follow(&mut self, ms: u32) -> bool {
        let mut follows = std::mem::take(&mut self.follows);
        let acts: Vec<Act> = follows.iter_mut().filter_map(|f| f.pass(self, ms)).collect();
        self.follows = follows;
        // Each is done, and not only the first.
        acts.into_iter().filter(|act| self.perform(*act).is_ok()).count() > 0
    }
}
