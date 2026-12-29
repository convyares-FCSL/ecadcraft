//! What a check sees: how a thing stands, and its figures.
//!
//! # Semantics
//! - An output of a PLC is on when its way is closed, so not when its card has no supply, whatever the program set it to.
//! - Of a breaker, a switch or a contact the amps are those of the way that carries most; of everything else what it draws, or
//!   a supply gives.
//! - Amps that are not all known are at least so much: they can be above a figure, and are never said to be below one.

use super::super::model::{Device, Hand, Kind, Moves, Part, Point, ReadsAt, Shows, Thing, Transmitter, ValueInput, Volts, Wired};
use super::super::run::{About, Run, State};
use super::{Expect, Is, Measure};

/// Whether a check holds, and what it found.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Seen {
    pub(super) holds: bool,
    pub(super) found: String,
}

/// A figure, and whether all of it is known.
pub(in super::super) type Figure = (f64, bool);

/// Whether a thing can be looked at so at all.
pub(in super::super) fn can_look(run: &Run, thing: Thing, expect: Expect) -> bool {
    let is = match expect {
        Expect::Is(is) => is,
        // It can have none at this moment.
        Expect::Above { of: Measure::Value, .. } | Expect::Below { of: Measure::Value, .. } => return run.value(thing).is_some(),
        Expect::Above { of, .. } | Expect::Below { of, .. } => return measured(run, thing, of).is_some(),
    };
    match thing {
        Thing::Part(part) => run.circuit().devices.get(part.0).and_then(|d| d.kind.as_ref()).is_some_and(|kind| can_be(kind, is)),
        Thing::Output(..) => matches!(is, Is::On | Is::Off) && output(run, thing).is_some(),
        Thing::Input(part, channel) => matches!(is, Is::On | Is::Off) && run.input(part, channel).is_some(),
        Thing::Wire(id) => matches!(is, Is::On | Is::Off | Is::Broken | Is::NoNotice) && run.wire(id).is_some(),
        Thing::Mains(mains) => matches!(is, Is::On | Is::Off | Is::NoNotice) && mains < run.circuit().mains.len(),
    }
}

/// Whether a device of this kind can ever be so.
fn can_be(kind: &Kind, is: Is) -> bool {
    let turns = matches!(kind, Kind::Load(load) if load.shows == Shows::Turns);
    match is {
        Is::On | Is::Off => !matches!(kind, Kind::Passthrough | Kind::Hand(Hand::Turns { .. })),
        Is::Tripped => matches!(kind, Kind::Breaker(_) | Kind::Supply(_)),
        Is::Broken => !matches!(kind, Kind::Passthrough | Kind::Disconnect | Kind::Breaker(_) | Kind::Hand(_) | Kind::Sensor),
        Is::Jammed => matches!(kind, Kind::Load(load) if load.shows != Shows::Lights),
        Is::Forward | Is::Backward => turns,
        Is::NoNotice => true,
    }
}

pub(super) fn look(run: &Run, thing: Thing, expect: Expect) -> Seen {
    match expect {
        Expect::Is(is) => stands(run, thing, is),
        Expect::Above { of, than } => figure(run, thing, of, |(value, _)| value > than),
        Expect::Below { of, than } => figure(run, thing, of, |(value, complete)| complete && value < than),
    }
}

fn figure(run: &Run, thing: Thing, of: Measure, holds: impl Fn(Figure) -> bool) -> Seen {
    let Some((value, complete)) = measured(run, thing, of) else {
        let found = run.value(thing).filter(|_| of == Measure::Value).map_or_else(|| "nothing to measure".to_string(), |v| v.to_string());
        return Seen { holds: false, found };
    };
    let least = if complete { "" } else { "at least " };
    let found = match of {
        Measure::Amps => format!("{least}{value:.3} A"),
        Measure::Volts => format!("{least}{value:.1} V"),
        Measure::Speed => format!("{least}{value:.0} %"),
        Measure::Value => run.value(thing).map_or_else(String::new, |v| v.to_string()),
    };
    Seen { holds: holds((value, complete)), found }
}

fn stands(run: &Run, thing: Thing, is: Is) -> Seen {
    if is == Is::NoNotice {
        let about = match thing {
            Thing::Part(part) | Thing::Output(part, _) | Thing::Input(part, _) => About::Device(part),
            Thing::Wire(id) => About::Wire(id),
            Thing::Mains(mains) => About::Mains(mains),
        };
        let said: Vec<String> = run.notices().iter().filter(|n| n.about == about).map(|n| n.what.to_string()).collect();
        let found = if said.is_empty() { "no notice".to_string() } else { said.join("; ") };
        return Seen { holds: said.is_empty(), found };
    }
    let on = is_on(run, thing);
    let found = match thing {
        Thing::Part(part) => {
            let Some(state) = run.state(part) else { return Seen { holds: false, found: "nothing".to_string() } };
            return Seen { holds: is_so(state, is), found: said(state) };
        }
        Thing::Output(part, channel) if on == Some(false) && run.output(part, channel) == Some(true) => "off, though it is set to 1".to_string(),
        Thing::Wire(id) if run.is_cut(id) => {
            if is == Is::Broken {
                return Seen { holds: true, found: "cut".to_string() };
            }
            if on.is_none() { "cut, with a voltage at one end".to_string() } else { "cut".to_string() }
        }
        Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => on_or_off(on == Some(true)),
    };
    let holds = match is {
        Is::On => on == Some(true),
        Is::Off => on == Some(false),
        Is::Tripped | Is::Broken | Is::Jammed | Is::Forward | Is::Backward | Is::NoNotice => false,
    };
    Seen { holds, found }
}

/// Whether a thing is on: a device by its state, a channel when it is 1, a wire when it has a voltage, a mains when it is there. `None`:
/// it is neither on nor off, as a jammed motor and a cut wire with a voltage at one end, or there is no such thing.
pub(in super::super) fn is_on(run: &Run, thing: Thing) -> Option<bool> {
    match thing {
        Thing::Part(part) => run.state(part)?.is_on(),
        Thing::Output(..) => output(run, thing),
        Thing::Input(part, channel) => run.input(part, channel),
        Thing::Wire(id) => {
            run.wire(id)?;
            let live = ends_of(run, thing).into_iter().any(|p| run.is_live(p));
            (!(live && run.is_cut(id))).then_some(live)
        }
        Thing::Mains(mains) => (mains < run.circuit().mains.len()).then(|| run.has_mains(mains)),
    }
}

fn on_or_off(on: bool) -> String {
    if on { "on".to_string() } else { "off".to_string() }
}

fn is_so(state: State, is: Is) -> bool {
    match is {
        Is::On => state.is_on() == Some(true),
        Is::Off => state.is_on() == Some(false),
        Is::Tripped => state == State::Tripped,
        Is::Broken => state == State::Broken,
        Is::Jammed => state == State::Jammed,
        Is::Forward => matches!(state, State::Turning { forward: true, .. }),
        Is::Backward => matches!(state, State::Turning { forward: false, .. }),
        Is::NoNotice => false,
    }
}

/// How a device stands, in words.
pub(in super::super) fn said(state: State) -> String {
    let words = match state {
        State::Unknown => "nothing says what it is",
        State::Joined => "joined",
        State::Off => "off",
        State::On => "on",
        State::Tripped => "tripped",
        State::PulledIn => "pulled in",
        State::Lit => "lit",
        State::Working => "working",
        State::Turning { forward, speed } => {
            let way = if forward { "forward" } else { "backward" };
            return format!("turning {way} at {:.0} %", speed * 100.0);
        }
        State::Jammed => "jammed",
        State::Broken => "broken",
        State::At { position } => return format!("in position {position}"),
        State::WaitsForReset => "off, and waits for its reset",
        State::WaitsForFeedback => "off, and waits for its feedback loop",
        State::WaitsForChannel => "off, and waits for a channel",
    };
    words.to_string()
}

/// Whether the ways of an output are closed. `None`: there is no such output.
fn output(run: &Run, thing: Thing) -> Option<bool> {
    let Thing::Output(part, channel) = thing else { return None };
    run.output(part, channel)?;
    let ways = &run.circuit().devices.get(part.0)?.ways;
    let its = ways.iter().enumerate().filter(|(_, w)| w.moves == Moves::Channel(channel));
    let mut moved = its.map(|(i, w)| run.is_closed(part, i) == Some(!w.closed_at_rest));
    Some(moved.any(|moved| moved))
}

fn ends_of(run: &Run, thing: Thing) -> Vec<Point> {
    let Thing::Wire(id) = thing else { return Vec::new() };
    run.circuit().wires.iter().find(|w| w.id == id).map(|w| w.ends.to_vec()).unwrap_or_default()
}

/// A figure of a thing. `None`: it has no such figure.
pub(in super::super) fn measured(run: &Run, thing: Thing, of: Measure) -> Option<Figure> {
    let volts = |v: Option<Volts>| (v.map_or(0.0, Volts::size), true);
    let highest = |points: Vec<Point>| points.into_iter().map(|p| run.volts(p).size()).fold(0.0, f64::max);
    match (thing, of) {
        (_, Measure::Value) => Some((run.value(thing)?.is?, true)),
        (Thing::Part(part), _) => {
            let device = run.circuit().devices.get(part.0)?;
            match of {
                Measure::Amps => amps(run, part, device),
                Measure::Volts => {
                    let pairs = pairs(device);
                    let all = pairs.iter().map(|[a, b]| volts(run.between(*a, *b)).0).fold(0.0, f64::max);
                    (!pairs.is_empty()).then_some((all, true))
                }
                Measure::Value => None,
                Measure::Speed => {
                    let Some(Kind::Load(load)) = &device.kind else { return None };
                    let speed = if let Some(State::Turning { speed, .. }) = run.state(part) { speed } else { 0.0 };
                    (load.shows == Shows::Turns).then_some((speed * 100.0, true))
                }
            }
        }
        (Thing::Input(part, channel), Measure::Volts) => {
            let Some(Kind::Card(card)) = &run.circuit().devices.get(part.0)?.kind else { return None };
            let of_value = |i: &ValueInput| if let ReadsAt::Ends(ends) = i.at { (i.channel == channel).then_some(ends) } else { None };
            let digital = card.inputs.iter().find(|i| i.channel == channel).map(|i| i.ends);
            let [a, b] = digital.or_else(|| card.value_inputs.iter().find_map(of_value))?;
            Some(volts(run.between(a, b)))
        }
        (Thing::Output(part, channel), Measure::Volts) => {
            let Some(Kind::Card(card)) = &run.circuit().devices.get(part.0)?.kind else { return None };
            let [a, b] = card.value_outputs.iter().find(|o| o.channel == channel)?.ends;
            Some(volts(run.between(a, b)))
        }
        (Thing::Wire(id), Measure::Amps) => run.wire(id).map(|current| (current.amps(), current.complete)),
        (Thing::Wire(id), Measure::Volts) => run.wire(id).map(|_| (highest(ends_of(run, thing)), true)),
        (Thing::Mains(mains), Measure::Volts) => {
            let lines = &run.circuit().mains.get(mains)?.lines;
            Some((highest(lines.iter().map(|l| l.point).collect()), true))
        }
        (Thing::Output(..) | Thing::Input(..), Measure::Amps | Measure::Speed) => None,
        (Thing::Wire(_), Measure::Speed) | (Thing::Mains(_), Measure::Amps | Measure::Speed) => None,
    }
}

fn amps(run: &Run, part: Part, device: &Device) -> Option<Figure> {
    match device.kind.as_ref()? {
        Kind::Passthrough | Kind::Transmitter(Transmitter { wired: Wired::Thermometer(_), .. }) => None,
        Kind::Disconnect | Kind::Breaker(_) | Kind::Hand(_) | Kind::Sensor => {
            let ways = (0..device.ways.len()).filter_map(|way| run.way(part, way)).map(|c| (c.amps(), c.complete));
            ways.max_by(|a, b| a.0.total_cmp(&b.0))
        }
        Kind::FedSensor(_)
        | Kind::Transmitter(Transmitter { wired: Wired::Loop(_) | Wired::Fed { .. }, .. })
        | Kind::Coil(_)
        | Kind::Impulse(_)
        | Kind::Latching(_)
        | Kind::Timer(_)
        | Kind::SafetyRelay(_)
        | Kind::Card(_)
        | Kind::Supply(_)
        | Kind::Load(_) => run.drawn(part).map(|drawn| (drawn.amps, drawn.complete)),
    }
}

/// The points a device has its voltage between, or a supply gives it at.
fn pairs(device: &Device) -> Vec<[Point; 2]> {
    match &device.kind {
        Some(Kind::Coil(coil) | Kind::Impulse(coil)) => vec![coil.ends],
        Some(Kind::Latching(latching)) => vec![latching.set.ends, latching.reset.ends],
        Some(Kind::Timer(timer)) => vec![timer.coil.ends],
        Some(Kind::FedSensor(feed)) => vec![feed.ends],
        Some(Kind::Transmitter(made)) => match &made.wired {
            Wired::Loop(feed) | Wired::Fed { feed, .. } => vec![feed.ends],
            Wired::Thermometer(_) => Vec::new(),
        },
        Some(Kind::SafetyRelay(relay)) => vec![relay.feed.ends],
        Some(Kind::Card(card)) => card.feed.iter().map(|feed| feed.ends).collect(),
        Some(Kind::Supply(supply)) => vec![supply.output],
        Some(Kind::Load(load)) => match load.ends[..] {
            [a, b] => vec![[a, b]],
            [u, v, w] => vec![[u, v], [v, w], [w, u]],
            [u1, v1, w1, u2, v2, w2] => vec![[u1, u2], [v1, v2], [w1, w2]],
            _ => Vec::new(),
        },
        Some(Kind::Passthrough | Kind::Disconnect | Kind::Breaker(_) | Kind::Hand(_) | Kind::Sensor) | None => Vec::new(),
    }
}
