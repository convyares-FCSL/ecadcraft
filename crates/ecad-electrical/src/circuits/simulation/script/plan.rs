//! A step with its names looked up: what it does to a circuit.
//!
//! # Semantics
//! - What does not fit is found here, before the test runs: a coil that is to be switched by hand, the speed of a lamp. Only what
//!   hangs on the moment is left to the run, as tripping a breaker that is off.

use super::super::model::{Device, Hand, Kind, Moves, Names, Part, Shows, Thing};
use super::super::run::{Act, Fault, Run, Source};
use super::looks::can_look;
use super::{Action, Check, Expect, Step, Wrong};

/// A step that is ready to be done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Planned {
    Act(Act),
    /// Puts a switch that stays in one of its two positions.
    Put {
        device: Part,
        on: bool,
    },
    Wait {
        ms: u32,
    },
    Look {
        thing: Thing,
        expect: Expect,
        within_ms: u32,
        for_ms: u32,
    },
}

pub(super) fn plan(step: &Step, run: &Run, names: &dyn Names) -> Result<Planned, Wrong> {
    let find = |name: &str| names.find(name).ok_or_else(|| Wrong::Name(name.to_string()));
    match step {
        Step::Do { action, what } => {
            let thing = find(what)?;
            deed(*action, thing, run).ok_or_else(|| Wrong::DoesNotFit(step.to_string()))
        }
        Step::Wait { ms } => Ok(Planned::Wait { ms: *ms }),
        Step::Check(Check { what, expect, within_ms, for_ms }) => {
            let thing = find(what)?;
            if !can_look(run, thing, *expect) {
                return Err(Wrong::DoesNotFit(step.to_string()));
            }
            Ok(Planned::Look { thing, expect: *expect, within_ms: within_ms.unwrap_or(0), for_ms: for_ms.unwrap_or(0) })
        }
    }
}

/// What `action` does to `thing`. `None`: it does not fit.
fn deed(action: Action, thing: Thing, run: &Run) -> Option<Planned> {
    let act = match thing {
        Thing::Part(device) => return on_part(action, device, run),
        Thing::Output(device, channel) => match action {
            Action::On | Action::Press => Act::Output { device, channel, on: true },
            Action::Off | Action::LetGo => Act::Output { device, channel, on: false },
            Action::Trip
            | Action::Reset
            | Action::Turn { .. }
            | Action::Cut
            | Action::Mend
            | Action::Lose
            | Action::GiveBack
            | Action::Fail { .. }
            | Action::Force { .. } => return None,
        },
        Thing::Input(device, channel) => {
            let Action::Force { to: value } = action else { return None };
            Act::Force { device, channel, value }
        }
        Thing::Wire(id) => match action {
            Action::Cut => Act::Cut(id),
            Action::Mend => Act::MendWire(id),
            Action::On
            | Action::Off
            | Action::Press
            | Action::LetGo
            | Action::Trip
            | Action::Reset
            | Action::Turn { .. }
            | Action::Lose
            | Action::GiveBack
            | Action::Fail { .. }
            | Action::Force { .. } => return None,
        },
        Thing::Mains(mains) => source(action, Source::Mains(mains))?,
    };
    Some(Planned::Act(act))
}

fn source(action: Action, source: Source) -> Option<Act> {
    match action {
        Action::On | Action::GiveBack => Some(Act::GiveBack(source)),
        Action::Off | Action::Lose => Some(Act::Lose(source)),
        Action::Press
        | Action::LetGo
        | Action::Trip
        | Action::Reset
        | Action::Turn { .. }
        | Action::Cut
        | Action::Mend
        | Action::Fail { .. }
        | Action::Force { .. } => None,
    }
}

/// How a person can get at a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Worked {
    SpringsBack,
    Stays,
    Turns {
        positions: u32,
    },
    /// A disconnect, or a breaker that opens its own poles.
    Switched {
        trips: bool,
    },
    /// An overload relay: it is always on.
    TripsOnly,
    Sensed {
        fed: bool,
    },
    Supply,
    /// By a fault alone.
    Coil,
    Load {
        jams: bool,
    },
    /// Not at all, but it can break.
    Electronics,
    Nothing,
}

fn worked(device: &Device) -> Worked {
    match &device.kind {
        Some(Kind::Hand(Hand::SpringsBack)) => Worked::SpringsBack,
        Some(Kind::Hand(Hand::Stays)) => Worked::Stays,
        Some(Kind::Hand(Hand::Turns { positions })) => Worked::Turns { positions: *positions },
        Some(Kind::Disconnect) => Worked::Switched { trips: false },
        Some(Kind::Breaker(_)) if device.ways.iter().any(|w| w.moves == Moves::WithDevice) => Worked::Switched { trips: true },
        Some(Kind::Breaker(_)) => Worked::TripsOnly,
        Some(Kind::Sensor) => Worked::Sensed { fed: false },
        Some(Kind::FedSensor(_)) => Worked::Sensed { fed: true },
        Some(Kind::Supply(_)) => Worked::Supply,
        Some(Kind::Coil(_) | Kind::Impulse(_) | Kind::Latching(_) | Kind::Timer(_)) => Worked::Coil,
        Some(Kind::Load(load)) => Worked::Load { jams: load.shows != Shows::Lights },
        Some(Kind::SafetyRelay(_) | Kind::Card(_)) => Worked::Electronics,
        Some(Kind::Passthrough) | None => Worked::Nothing,
    }
}

fn on_part(action: Action, device: Part, run: &Run) -> Option<Planned> {
    let is = worked(run.circuit().devices.get(device.0)?);
    let act = |fits: bool, act: Act| fits.then_some(Planned::Act(act));
    let by_hand = matches!(is, Worked::SpringsBack | Worked::Stays);
    match action {
        Action::On => put(is, device, true),
        Action::Off => put(is, device, false),
        Action::Press | Action::LetGo if matches!(is, Worked::Sensed { .. }) => put(is, device, action == Action::Press),
        Action::Press => act(by_hand, Act::Press(device)),
        Action::LetGo => act(by_hand, Act::LetGo(device)),
        Action::Trip => act(matches!(is, Worked::Switched { trips: true } | Worked::TripsOnly), Act::Trip(device)),
        Action::Reset => act(matches!(is, Worked::Switched { trips: true } | Worked::TripsOnly), Act::Reset(device)),
        Action::Turn { to } => act(matches!(is, Worked::Turns { positions } if to < positions), Act::Turn { device, position: to }),
        Action::Lose | Action::GiveBack if is == Worked::Supply => source(action, Source::Supply(device)).map(Planned::Act),
        Action::Fail { fault } => {
            let fits = match fault {
                Fault::Welded | Fault::CoilStuck => is == Worked::Coil,
                Fault::Jammed => is == Worked::Load { jams: true },
                Fault::BurntOut => matches!(is, Worked::Load { .. }),
            };
            act(fits, Act::Fail { device, fault })
        }
        Action::Mend => {
            let breaks = matches!(is, Worked::Supply | Worked::Coil | Worked::Load { .. } | Worked::Electronics | Worked::Sensed { fed: true });
            act(breaks, Act::Mend(device))
        }
        Action::Lose | Action::GiveBack | Action::Cut | Action::Force { .. } => None,
    }
}

/// Turns a device on or off as it is done to one like it.
fn put(is: Worked, device: Part, on: bool) -> Option<Planned> {
    Some(match is {
        Worked::SpringsBack => Planned::Act(if on { Act::Press(device) } else { Act::LetGo(device) }),
        Worked::Stays => Planned::Put { device, on },
        Worked::Switched { .. } => Planned::Act(Act::Switch { device, on }),
        Worked::Sensed { .. } => Planned::Act(Act::Sense { device, on }),
        Worked::Supply => {
            let source = Source::Supply(device);
            Planned::Act(if on { Act::GiveBack(source) } else { Act::Lose(source) })
        }
        Worked::Turns { .. } | Worked::TripsOnly | Worked::Coil | Worked::Load { .. } | Worked::Electronics | Worked::Nothing => return None,
    })
}
