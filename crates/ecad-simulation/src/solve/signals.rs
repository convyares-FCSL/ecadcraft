//! The sources of analogue signals: a voltage behind a small resistance, and a current as far as its loop lets it.
//!
//! # Semantics
//! - **A current** goes through a resistance that is set until the amps are right. A sensor with its supply at the loop lets it through
//!   from its plus; one that is fed apart, and an output of a PLC, drive it with [`DRIVES`] behind that resistance. So nothing pushes without
//!   end: in a loop with too much resistance, less flows, and in an open one nothing does.
//! - **The resistance** is found from two solutions of the circuit: they tell what the rest of the loop is, seen from here, as one voltage
//!   behind one resistance. A loop alone is right after the second.
//! - **A sensor with two wires** keeps [`KEEPS`] for itself. While it does not work it lets through only so much that a voltage is felt.

use super::super::model::{Circuit, Kind, Point, Wired};
use super::super::signals::{Carries, carries};
use super::Setting;
use super::network::Parts;

/// What the source of a voltage has inside it, in siemens: ten ohms.
const VOLTS_SOURCE: f64 = 0.1;
/// The volts behind a current that is not fed by its loop.
const DRIVES: f64 = 24.0;
/// The volts a sensor with two wires needs to work.
const KEEPS: f64 = 10.0;
/// The least and the most a loop is held back with, in ohms.
const LEAST: f64 = 1.0;
const MOST: f64 = 1e7;
/// Where the search begins.
const FIRST: f64 = 1000.0;
/// Under this two currents tell nothing apart, in amperes, nor does a voltage.
const SAME: f64 = 1e-9;

/// A source of a signal, by its device and its place among the sources of that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) struct Source {
    pub(in super::super) device: usize,
    pub(in super::super) nth: usize,
    /// It comes out of the first and goes back into the second.
    pub(in super::super) ends: [Point; 2],
    pub(in super::super) gives: Gives,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) enum Gives {
    Volts,
    /// A current it drives itself.
    Drives,
    /// A current it lets through from this point, which is fed. `alone`: it has no other supply.
    Lets {
        from: Point,
        alone: bool,
    },
}

impl Source {
    /// The two points its branch lies between.
    pub(in super::super) fn branch_ends(&self) -> [Point; 2] {
        match self.gives {
            Gives::Volts | Gives::Drives => self.ends,
            Gives::Lets { alone: true, .. } => self.ends,
            Gives::Lets { from, alone: false } => [from, self.ends[0]],
        }
    }

    /// Whether it puts a voltage of its own into the circuit.
    pub(super) fn is_source(&self) -> bool {
        match self.gives {
            Gives::Volts | Gives::Drives => true,
            Gives::Lets { .. } => false,
        }
    }

    pub(in super::super) fn is_current(&self) -> bool {
        self.gives != Gives::Volts
    }

    /// The amperes or volts it is to give; none while it gives nothing.
    fn wanted(&self, setting: &Setting) -> Option<f64> {
        setting.gives.get(self.device)?.get(self.nth).copied().flatten()
    }

    /// The siemens of its branch, and the voltage in it. `None`: it is not there.
    pub(super) fn branch(&self, setting: &Setting, now: &Loop) -> Option<(f64, Parts)> {
        let siemens = if now.siemens > 0.0 { now.siemens } else { 1.0 / FIRST };
        match (self.gives, self.wanted(setting)) {
            (Gives::Volts, Some(volts)) => Some((VOLTS_SOURCE, [0.0, 0.0, volts])),
            (Gives::Drives, Some(_)) => Some((siemens, [0.0, 0.0, DRIVES])),
            (Gives::Lets { .. }, Some(_)) => Some((siemens, [0.0; 3])),
            (Gives::Lets { alone: true, .. }, None) => Some((1.0 / MOST, [0.0; 3])),
            (Gives::Volts | Gives::Drives | Gives::Lets { alone: false, .. }, None) => None,
        }
    }
}

/// Every source of a signal in a circuit, those of a device in the order its kind has them.
pub(in super::super) fn sources(circuit: &Circuit) -> Vec<Source> {
    let mut out = Vec::new();
    for (device, d) in circuit.devices.iter().enumerate() {
        match &d.kind {
            Some(Kind::Transmitter(made)) => {
                let is_current = carries(&made.signal) == Some(Carries::Current);
                let (ends, gives) = match &made.wired {
                    Wired::Loop(feed) => (feed.ends, Gives::Lets { from: feed.ends[0], alone: true }),
                    Wired::Fed { ends, .. } if !is_current => (*ends, Gives::Volts),
                    // Its signal goes back by the minus of its supply, so it comes from the plus of it.
                    Wired::Fed { feed, ends } if ends[1] == feed.ends[1] => (*ends, Gives::Lets { from: feed.ends[0], alone: false }),
                    Wired::Fed { ends, .. } => (*ends, Gives::Drives),
                    Wired::Thermometer(_) => continue,
                };
                out.push(Source { device, nth: 0, ends, gives });
            }
            Some(Kind::Card(card)) => out.extend(card.value_outputs.iter().enumerate().map(|(nth, x)| {
                let gives = if carries(&x.signal) == Some(Carries::Current) { Gives::Drives } else { Gives::Volts };
                Source { device, nth, ends: x.ends, gives }
            })),
            Some(
                Kind::Passthrough
                | Kind::Disconnect
                | Kind::Breaker(_)
                | Kind::Hand(_)
                | Kind::Sensor
                | Kind::FedSensor(_)
                | Kind::Coil(_)
                | Kind::Impulse(_)
                | Kind::Latching(_)
                | Kind::Timer(_)
                | Kind::SafetyRelay(_)
                | Kind::Supply(_)
                | Kind::Load(_)
                | Kind::Release(_)
                | Kind::Drive(_),
            )
            | None => {}
        }
    }
    out
}

/// How a current is held back.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Loop {
    /// 0: the search has not begun.
    siemens: f64,
    /// The rest of the loop as one resistance, as far as it is known.
    rest: Option<f64>,
    /// The volts over it and its amps one turn before, in this search.
    was: Option<(f64, f64)>,
    /// What goes through it.
    pub(super) amps: f64,
}

impl Loop {
    /// To begin a new search from where the last one ended.
    pub(super) fn again(self) -> Loop {
        Loop { was: None, ..self }
    }
}

/// How `source` is held back in the next turn. `current`: what goes through its branch, from its first end to its second, when it has one.
pub(super) fn next(source: &Source, setting: &Setting, now: &Loop, current: Option<Parts>) -> Loop {
    let along = current.map_or(0.0, |c| c[2]);
    let amps = if source.is_source() { -along } else { along };
    let (Some(wanted), Some((siemens, _)), true) = (source.wanted(setting), source.branch(setting, now), source.is_current()) else {
        return Loop { amps, ..Loop::default() };
    };
    let volts = amps / siemens;
    let rest = now.was.and_then(|(v, a)| ((amps - a).abs() > SAME).then(|| (v - volts) / (amps - a))).filter(|r| r.is_finite() && *r >= 0.0);
    let rest = rest.or(now.rest);
    let ohms = if volts <= SAME || wanted <= SAME {
        MOST
    } else if let Some(rest) = rest {
        let open = volts + amps * rest;
        let right = open / wanted - rest;
        match source.gives {
            Gives::Lets { alone: true, .. } if open > KEEPS => right.max(KEEPS * rest / (open - KEEPS)),
            Gives::Lets { alone: true, .. } => MOST,
            Gives::Lets { alone: false, .. } | Gives::Drives | Gives::Volts => right,
        }
    } else {
        volts / wanted
    };
    Loop { siemens: 1.0 / ohms.clamp(LEAST, MOST), rest, was: Some((volts, amps)), amps }
}

/// Whether another turn would show the same.
pub(super) fn settled(now: &[Loop], before: &[Loop]) -> bool {
    now.iter().zip(before).all(|(a, b)| (a.siemens - b.siemens).abs() <= 1e-6 * a.siemens)
}
