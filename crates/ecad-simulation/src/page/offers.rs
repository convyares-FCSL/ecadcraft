//! What a person can do to a thing of a circuit at this moment.
//!
//! # Semantics
//! - Every offer can be done: the run takes its act.
//! - What works a device comes first, and a plain click does it ([`Offer::on_click`]). A click never makes a fault, never cuts a wire and
//!   never takes a supply away. Nor does it have an input of a PLC read what it does not have, which would hide the very mistake a person
//!   looks for: it only stops that.
//! - Of what has a value the offers are its two ends; [`Circuit::takes`](super::super::model::Circuit::takes) says what lies between.
//! - A device that nothing can be done to has no offers: a terminal, or one that nothing says the kind of.

use std::collections::BTreeSet;
use std::fmt;

use super::super::model::{Hand, Kind, Moves, Part, Shows, Thing};
use super::super::run::{Act, Fault, Run, Source, State};
use super::super::signals::Side;

/// Something a person can do now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Offer {
    pub act: Act,
    /// It is held for as long as the button of the mouse is, and this is done when that is let go.
    pub let_go: Option<Act>,
    /// A plain click does it. Only the first of the offers can.
    pub on_click: bool,
}

/// `Switch on`, `Press and hold`, `Cut`.
impl fmt::Display for Offer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.act {
            Act::Press(_) if self.let_go.is_some() => write!(f, "Press and hold"),
            Act::Press(_) => write!(f, "Press"),
            Act::LetGo(_) => write!(f, "Let go"),
            Act::Switch { on, .. } | Act::Sense { on, .. } => write!(f, "Switch {}", if on { "on" } else { "off" }),
            Act::Trip(_) => write!(f, "Trip"),
            Act::Reset(_) => write!(f, "Reset"),
            Act::Turn { position, .. } if self.let_go.is_some() => write!(f, "Turn to position {position} and let go"),
            Act::Turn { position, .. } => write!(f, "Turn to position {position}"),
            Act::Output { on, .. } => write!(f, "Set to {}", u8::from(on)),
            Act::Force { value: Some(on), .. } => write!(f, "Force to {}", u8::from(on)),
            Act::Force { value: None, .. } => write!(f, "Stop forcing"),
            Act::Set { to, .. } => write!(f, "Set to {to}"),
            Act::ForceValue { to, .. } => write!(f, "Force to {to}"),
            Act::Cut(_) => write!(f, "Cut"),
            Act::MendWire(_) | Act::Mend(_) => write!(f, "Mend"),
            Act::Lose(_) => write!(f, "Take the supply away"),
            Act::GiveBack(_) => write!(f, "Give the supply back"),
            Act::Fail { fault: Fault::Welded, .. } => write!(f, "Weld its contacts"),
            Act::Fail { fault: Fault::CoilStuck, .. } => write!(f, "Have its contacts stick"),
            Act::Fail { fault: Fault::Jammed, .. } => write!(f, "Jam it"),
            Act::Fail { fault: Fault::BurntOut, .. } => write!(f, "Burn it out"),
            Act::Fail { fault: Fault::Under, .. } => write!(f, "Under range"),
            Act::Fail { fault: Fault::Over, .. } => write!(f, "Over range"),
        }
    }
}

/// The offers for one thing, as they are found.
#[derive(Default)]
struct Offers(Vec<Offer>);

impl Offers {
    fn click(&mut self, act: Act) {
        self.0.push(Offer { act, let_go: None, on_click: self.0.is_empty() });
    }

    fn add(&mut self, act: Act) {
        self.0.push(Offer { act, let_go: None, on_click: false });
    }
}

/// What can be done to `thing` now. `failed`: what a person made a fault in.
pub fn offers(run: &Run, thing: Thing, failed: &BTreeSet<Thing>) -> Vec<Offer> {
    let mut out = Offers::default();
    if let Some(takes) = run.circuit().takes(thing) {
        let ends = [takes.low, takes.high];
        if let Thing::Input(device, channel) = thing {
            let forced = run.forced_to(device, channel);
            if forced.is_some() {
                out.click(Act::Force { device, channel, value: None });
            }
            ends.into_iter().filter(|to| forced != Some(*to)).for_each(|to| out.add(Act::ForceValue { device, channel, to }));
        } else {
            ends.into_iter().filter(|to| run.set_to(thing) != Some(*to)).for_each(|to| out.add(Act::Set { thing, to }));
        }
    }
    match thing {
        Thing::Part(part) => of_part(run, part, failed.contains(&thing), &mut out),
        Thing::Output(device, channel) => {
            if let Some(on) = run.output(device, channel) {
                out.click(Act::Output { device, channel, on: !on });
            }
            beyond(run, thing, &mut out);
        }
        Thing::Input(device, channel) => {
            if let Some(reads) = run.input(device, channel) {
                match run.forced(device, channel) {
                    Some(to) => {
                        out.click(Act::Force { device, channel, value: None });
                        out.add(Act::Force { device, channel, value: Some(!to) });
                    }
                    None => {
                        out.add(Act::Force { device, channel, value: Some(!reads) });
                        out.add(Act::Force { device, channel, value: Some(reads) });
                    }
                }
            }
        }
        Thing::Wire(id) => {
            if run.wire(id).is_some() {
                out.add(if run.is_cut(id) { Act::MendWire(id) } else { Act::Cut(id) });
            }
        }
        Thing::Mains(m) => {
            if run.circuit().mains.get(m).is_some() {
                let source = Source::Mains(m);
                out.add(if run.has_mains(m) { Act::Lose(source) } else { Act::GiveBack(source) });
            }
        }
    }
    out.0
}

/// The faults of a signal, and what ends one.
fn beyond(run: &Run, thing: Thing, out: &mut Offers) {
    let failed = run.failed_beyond(thing);
    for (side, fault) in [(Side::Under, Fault::Under), (Side::Over, Fault::Over)] {
        if failed != Some(side) && run.circuit().has_side(thing, side) {
            out.add(Act::Fail { thing, fault });
        }
    }
    if failed.is_some() {
        out.add(Act::Mend(thing));
    }
}

fn of_part(run: &Run, part: Part, has_failed: bool, out: &mut Offers) {
    let Some(device) = run.circuit().devices.get(part.0) else { return };
    let (Some(kind), Some(state)) = (&device.kind, run.state(part)) else { return };
    let is_broken = matches!(state, State::Broken | State::Jammed);
    let fail = |fault: Fault| Act::Fail { thing: Thing::Part(part), fault };
    match kind {
        Kind::Passthrough => {}
        Kind::Disconnect => out.click(Act::Switch { device: part, on: state != State::On }),
        Kind::Breaker(_) => {
            let switches = device.ways.iter().any(|w| w.moves == Moves::WithDevice);
            if switches {
                out.click(Act::Switch { device: part, on: state != State::On });
            }
            if state == State::Tripped {
                out.click(Act::Reset(part));
            } else if state == State::On {
                out.click(Act::Trip(part));
            }
        }
        Kind::Hand(Hand::SpringsBack) => {
            if state == State::On {
                out.click(Act::LetGo(part));
            } else {
                out.0.push(Offer { act: Act::Press(part), let_go: Some(Act::LetGo(part)), on_click: true });
                out.add(Act::Press(part));
            }
        }
        Kind::Hand(Hand::Stays) => out.click(Act::Press(part)),
        Kind::Hand(Hand::Turns { positions, springs, .. }) => {
            let at = if let State::At { position } = state { position } else { 0 };
            if springs.back_from(at).is_some() {
                out.click(Act::LetGo(part));
            }
            // The next one first, and then on round. One it goes back from is held as long as the button of the mouse is, or by itself.
            for step in 1..*positions {
                let position = (at + step) % positions;
                let act = Act::Turn { device: part, position };
                if springs.back_from(position).is_some() {
                    out.0.push(Offer { act, let_go: Some(Act::LetGo(part)), on_click: out.0.is_empty() });
                    out.add(act);
                } else {
                    out.click(act);
                }
            }
        }
        Kind::Sensor => out.click(Act::Sense { device: part, on: state != State::On }),
        Kind::FedSensor(_) => {
            out.click(Act::Sense { device: part, on: state != State::On });
            // Without its supply it is off either way.
            if state != State::On {
                out.add(Act::Sense { device: part, on: false });
            }
        }
        Kind::Coil(_) | Kind::Impulse(_) | Kind::Latching(_) | Kind::Timer(_) => {
            out.add(fail(Fault::Welded));
            out.add(fail(Fault::CoilStuck));
        }
        Kind::Supply(_) => {
            if state == State::Tripped {
                out.click(Act::GiveBack(Source::Supply(part)));
            } else if state != State::On {
                // Off for want of its input or because it was taken away: only the first can be told by looking.
                out.add(Act::GiveBack(Source::Supply(part)));
            }
            out.add(Act::Lose(Source::Supply(part)));
        }
        Kind::Load(load) => {
            match load.shows {
                Shows::Lights => {}
                Shows::Turns | Shows::Works => out.add(fail(Fault::Jammed)),
            }
            out.add(fail(Fault::BurntOut));
        }
        Kind::Drive(_) => {
            if state == State::Tripped {
                out.click(Act::Reset(part));
            } else {
                out.add(Act::Trip(part));
            }
        }
        Kind::Transmitter(_) => beyond(run, Thing::Part(part), out),
        Kind::SafetyRelay(_) | Kind::Card(_) | Kind::Release(_) => {}
    }
    if (is_broken || has_failed) && run.failed_beyond(Thing::Part(part)).is_none() {
        out.add(Act::Mend(Thing::Part(part)));
    }
}
