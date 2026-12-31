//! Test pulses in a circuit: which points give one, and which must see just theirs.
//!
//! # Semantics
//! - **A pulse is a name** and the device that sends it, as [`ecad_model::objects::test_pulse`] has it. There is no wave form and no time: it goes
//!   wherever its 24 V go over wires, joins and closed ways.
//! - What gives one is a supply of its own voltage: of what a slot of a PLC is fed with, or out of the electronics of a safety relay.
//! - **What expects one** has it when that comes and nothing else does: no other pulse, no plain supply and no way back of one ([`Got`]).
//! - Two pulses are others when their names differ, or their devices do. Where a device is not said only the names count.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_electrical::checks::Sentence;
use ecad_model::DeviceId;

use super::model::{Part, Point};

/// A test pulse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pulse {
    pub name: Arc<str>,
    /// The device that sends it, with its tag, when it is said and in the project.
    pub from: Option<(DeviceId, Arc<str>)>,
}

impl Pulse {
    /// Whether the two are certainly not one.
    pub fn differs(&self, other: &Pulse) -> bool {
        self.name != other.name || matches!((&self.from, &other.from), (Some((a, _)), Some((b, _))) if a != b)
    }

    /// It in words beside something of device `own`: `T1`, or `T1 of -K5` when it is not of that.
    fn beside(&self, own: Option<DeviceId>) -> PulseName {
        PulseName { name: self.name.clone(), of: self.from.as_ref().filter(|(d, _)| Some(*d) != own).map(|(_, tag)| tag.clone()) }
    }
}

/// How a pulse is called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulseName {
    name: Arc<str>,
    of: Option<Arc<str>>,
}

impl PulseName {
    pub fn new(name: &str, of: Option<&str>) -> PulseName {
        PulseName { name: name.into(), of: of.map(Arc::from) }
    }

    pub fn sentence(&self) -> Sentence {
        match &self.of {
            Some(of) => Sentence::new("{pulse} of {device}").with("pulse", &*self.name).with("device", &**of),
            None => Sentence::subject(&*self.name),
        }
    }
}

/// A point that gives a pulse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Given {
    pub pulse: Pulse,
    pub at: Point,
    /// What leads to it inside its device, each from where that is fed: the ways of an output, the joins of a supply out.
    pub by: Vec<[Point; 2]>,
    /// The device whose electronics give it, with where its current goes back. `None`: something leads to it, or it is a line that comes in.
    pub out_of: Option<(Part, Point)>,
}

/// What a point expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub pulse: Pulse,
    /// The device the point is of.
    pub own: DeviceId,
}

/// The pulses of a circuit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pulses {
    pub gives: Vec<Given>,
    pub expects: BTreeMap<Point, Expected>,
}

impl Pulses {
    pub fn is_empty(&self) -> bool {
        self.gives.is_empty() && self.expects.is_empty()
    }

    /// Everything that leads a pulse out of its device, the lower point first.
    pub(super) fn ways_out(&self) -> BTreeSet<[Point; 2]> {
        self.gives.iter().flat_map(|given| &given.by).map(|ends| lower_first(*ends)).collect()
    }
}

pub(super) fn lower_first([a, b]: [Point; 2]) -> [Point; 2] {
    [a.min(b), a.max(b)]
}

/// What comes to a point that expects a pulse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Got {
    Nothing,
    ItsOwn,
    Wrong(WrongPulse),
}

/// Why a point does not have just the pulse it expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrongPulse {
    Other(PulseName),
    /// It has its own as well.
    OtherToo(PulseName),
    /// A supply that carries no pulse.
    Supply,
    /// The 0 V, the N or the like.
    WayBack,
    /// Nothing comes, and nothing on the drawing says that it gives it.
    NotGiven,
}

/// What a point expects, and what comes to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Sees {
    pub(super) expects: PulseName,
    pub(super) got: Got,
}

impl Expected {
    /// What it sees where these pulses come and `supply` says of a plain one whether it is a line (`Some(true)`) or a way back.
    pub(super) fn sees<'p>(&self, came: impl Iterator<Item = &'p Pulse>, supply: Option<bool>, is_given: bool) -> Sees {
        let (mut own, mut other) = (false, None);
        for pulse in came {
            if self.pulse.differs(pulse) { _ = other.get_or_insert(pulse) } else { own = true }
        }
        let sender = self.pulse.from.as_ref().map(|(d, _)| *d);
        let got = match (other.map(|pulse| pulse.beside(sender)), supply) {
            (Some(other), _) if own => Got::Wrong(WrongPulse::OtherToo(other)),
            (Some(other), _) => Got::Wrong(WrongPulse::Other(other)),
            (None, Some(true)) => Got::Wrong(WrongPulse::Supply),
            (None, Some(false)) => Got::Wrong(WrongPulse::WayBack),
            (None, None) if own => Got::ItsOwn,
            (None, None) if is_given => Got::Nothing,
            (None, None) => Got::Wrong(WrongPulse::NotGiven),
        };
        Sees { expects: self.pulse.beside(Some(self.own)), got }
    }
}

/// Which of its inputs a device tells something of a pulse of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PulseAt {
    /// Of a safety relay, 1 or 2.
    Channel(u32),
    /// Of a slot of a PLC, by the number it has there.
    Input(u32),
    Feedback,
    Reset,
    SafeStop,
    Enable,
    Direction,
}

impl PulseAt {
    fn sentence(self) -> Sentence {
        match self {
            PulseAt::Channel(channel) => Sentence::new("channel {channel}").with("channel", channel),
            PulseAt::Input(channel) => Sentence::new("input {channel}").with("channel", channel),
            PulseAt::Feedback => Sentence::new("its feedback loop"),
            PulseAt::Reset => Sentence::new("its reset"),
            PulseAt::SafeStop => Sentence::new("its safe stop"),
            PulseAt::Enable => Sentence::new("its enable"),
            PulseAt::Direction => Sentence::new("its direction"),
        }
    }
}

impl WrongPulse {
    /// It in words: `channel 2 expects T2 and gets T1`.
    pub(super) fn sentence(&self, at: PulseAt, expects: &PulseName) -> Sentence {
        let said = match self {
            WrongPulse::Other(got) => Sentence::new("{input} expects {expected} and gets {got}").with("got", got.sentence()),
            WrongPulse::OtherToo(got) => Sentence::new("{input} expects {expected} and gets {got} as well").with("got", got.sentence()),
            WrongPulse::Supply => Sentence::new("{input} expects {expected} and has a supply with no test pulse"),
            WrongPulse::WayBack => Sentence::new("{input} expects {expected} and is joined to the way back of a supply"),
            WrongPulse::NotGiven => Sentence::new(
                "{input} expects {expected}, and nothing on the drawing says that it gives it: say so under Test pulse of the point it comes from",
            ),
        };
        said.with("input", at.sentence()).with("expected", expects.sentence())
    }
}
