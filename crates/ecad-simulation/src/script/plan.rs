//! A step with its names looked up: what it does to a circuit.
//!
//! # Semantics
//! - What does not fit is found here, before the test runs: a coil that is to be switched by hand, the speed of a lamp. Only what
//!   hangs on the moment is left to the run, as tripping a breaker that is off.

use super::super::model::{Device, Hand, Kind, Moves, Names, Part, Shows, Thing};
use super::super::run::{Act, Fault, Refused, Run, Source, State};
use super::super::signals::Side;
use super::looks::can_look;
use super::{Action, Check, Expect, Step, Wrong};

/// A step that is ready to be done.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) enum Planned {
    Act(Act),
    /// Puts a switch that stays in one of its two positions.
    Put {
        device: Part,
        on: bool,
    },
    /// Moves a value evenly to another.
    Ramp {
        thing: Thing,
        to: f64,
        over_ms: u32,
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

/// Whether a switch that stays is in this position already.
pub(in super::super) fn is_put(run: &Run, device: Part, on: bool) -> bool {
    run.state(device).and_then(State::is_on) == Some(on)
}

pub(in super::super) fn plan(step: &Step, run: &Run, names: &dyn Names) -> Result<Planned, Wrong> {
    match step {
        Step::Do { action, what } => {
            let thing = what.thing(names)?;
            let planned = deed(*action, thing, run).ok_or_else(|| Wrong::DoesNotFit(Box::new(step.clone())))?;
            if let Planned::Act(Act::Fail { thing, fault: Fault::Under }) = planned
                && !run.circuit().has_side(thing, Side::Under)
            {
                return Err(Wrong::NotThen { step: Box::new(step.clone()), why: Refused::NothingUnder });
            }
            let to = match planned {
                Planned::Act(Act::Set { to, .. } | Act::ForceValue { to, .. }) | Planned::Ramp { to, .. } => Some(to),
                Planned::Act(_) | Planned::Put { .. } | Planned::Wait { .. } | Planned::Look { .. } => None,
            };
            match run.circuit().takes(thing).filter(|takes| to.is_some_and(|to| !takes.holds(to))) {
                Some(takes) => Err(Wrong::Outside { step: Box::new(step.clone()), takes: takes.to_string() }),
                None => Ok(planned),
            }
        }
        Step::Wait { ms } => Ok(Planned::Wait { ms: *ms }),
        Step::Check(Check { what, expect, within_ms, for_ms }) => {
            let thing = what.thing(names)?;
            if !can_look(run, thing, *expect) {
                return Err(Wrong::DoesNotFit(Box::new(step.clone())));
            }
            Ok(Planned::Look { thing, expect: *expect, within_ms: within_ms.unwrap_or(0), for_ms: for_ms.unwrap_or(0) })
        }
    }
}

/// What `action` does to `thing`. `None`: it does not fit.
fn deed(action: Action, thing: Thing, run: &Run) -> Option<Planned> {
    // What has a value is set, and only its input forced.
    let has_value = run.circuit().takes(thing).is_some();
    let can_be_set = has_value && !matches!(thing, Thing::Input(..));
    if let Action::Set { to } = action {
        return can_be_set.then_some(Planned::Act(Act::Set { thing, to }));
    }
    if let Action::Ramp { to, over_ms } = action {
        return can_be_set.then_some(Planned::Ramp { thing, to, over_ms });
    }
    if let Action::Fail { fault: fault @ (Fault::Under | Fault::Over) } = action {
        return can_be_set.then_some(Planned::Act(Act::Fail { thing, fault }));
    }
    let act = match thing {
        Thing::Output(..) if has_value && action == Action::Mend => Act::Mend(thing),
        Thing::Output(..) if has_value => return None,
        Thing::Input(device, channel) if has_value => match action {
            Action::Force { to: Some(to) } => Act::ForceValue { device, channel, to },
            Action::Force { to: None } => Act::Force { device, channel, value: None },
            Action::On
            | Action::Off
            | Action::Press
            | Action::LetGo
            | Action::Trip
            | Action::Reset
            | Action::Turn { .. }
            | Action::Cut
            | Action::Mend
            | Action::Lose
            | Action::GiveBack
            | Action::Fail { .. }
            | Action::Set { .. }
            | Action::Ramp { .. } => return None,
        },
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
            | Action::Force { .. }
            | Action::Set { .. }
            | Action::Ramp { .. } => return None,
        },
        Thing::Input(device, channel) => {
            let Action::Force { to } = action else { return None };
            let value = match to {
                None => None,
                Some(1.0) => Some(true),
                Some(0.0) => Some(false),
                Some(_) => return None,
            };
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
            | Action::Force { .. }
            | Action::Set { .. }
            | Action::Ramp { .. } => return None,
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
        | Action::Force { .. }
        | Action::Set { .. }
        | Action::Ramp { .. } => None,
    }
}

/// How a person can get at a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Worked {
    SpringsBack,
    Stays,
    Turns {
        positions: u32,
        /// It goes back from some of them when it is let go.
        springs: bool,
    },
    /// A disconnect, or a breaker that opens its own poles.
    Switched {
        trips: bool,
    },
    /// An overload relay: it is always on.
    TripsOnly,
    /// A drive: it trips and is reset, and its inputs do the rest.
    Drive,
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

pub(super) fn worked(device: &Device) -> Worked {
    match &device.kind {
        Some(Kind::Hand(Hand::SpringsBack)) => Worked::SpringsBack,
        Some(Kind::Hand(Hand::Stays)) => Worked::Stays,
        Some(Kind::Hand(Hand::Turns { positions, springs, .. })) => Worked::Turns { positions: *positions, springs: !springs.back().is_empty() },
        Some(Kind::Disconnect) => Worked::Switched { trips: false },
        Some(Kind::Breaker(_)) if device.ways.iter().any(|w| w.moves == Moves::WithDevice) => Worked::Switched { trips: true },
        Some(Kind::Breaker(_)) => Worked::TripsOnly,
        Some(Kind::Sensor) => Worked::Sensed { fed: false },
        Some(Kind::FedSensor(_)) => Worked::Sensed { fed: true },
        Some(Kind::Supply(_)) => Worked::Supply,
        Some(Kind::Coil(_) | Kind::Impulse(_) | Kind::Latching(_) | Kind::Timer(_)) => Worked::Coil,
        Some(Kind::Load(load)) => Worked::Load { jams: load.shows != Shows::Lights },
        Some(Kind::Drive(_)) => Worked::Drive,
        Some(Kind::SafetyRelay(_) | Kind::Card(_) | Kind::Transmitter(_) | Kind::Release(_)) => Worked::Electronics,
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
        Action::LetGo => act(by_hand || matches!(is, Worked::Turns { springs: true, .. }), Act::LetGo(device)),
        Action::Trip => act(matches!(is, Worked::Switched { trips: true } | Worked::TripsOnly | Worked::Drive), Act::Trip(device)),
        Action::Reset => act(matches!(is, Worked::Switched { trips: true } | Worked::TripsOnly | Worked::Drive), Act::Reset(device)),
        Action::Turn { to } => act(matches!(is, Worked::Turns { positions, .. } if to < positions), Act::Turn { device, position: to }),
        Action::Lose | Action::GiveBack if is == Worked::Supply => source(action, Source::Supply(device)).map(Planned::Act),
        Action::Fail { fault } => {
            let fits = match fault {
                Fault::Welded | Fault::CoilStuck => is == Worked::Coil,
                Fault::Jammed => is == Worked::Load { jams: true },
                Fault::BurntOut => matches!(is, Worked::Load { .. }),
                // Of what has a value, which was looked at before.
                Fault::Under | Fault::Over => false,
            };
            act(fits, Act::Fail { thing: Thing::Part(device), fault })
        }
        Action::Mend => {
            let breaks = matches!(
                is,
                Worked::Supply | Worked::Coil | Worked::Load { .. } | Worked::Electronics | Worked::Drive | Worked::Sensed { fed: true }
            );
            act(breaks, Act::Mend(Thing::Part(device)))
        }
        Action::Lose | Action::GiveBack | Action::Cut | Action::Force { .. } | Action::Set { .. } | Action::Ramp { .. } => None,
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
        Worked::Turns { .. } | Worked::TripsOnly | Worked::Coil | Worked::Load { .. } | Worked::Electronics | Worked::Drive | Worked::Nothing => {
            return None;
        }
    })
}
