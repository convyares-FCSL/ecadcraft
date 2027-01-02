//! Where a circuit has a device, or a part of one, that nothing is known of.
//!
//! # Semantics
//! - **A gap** is the points of one device of which it is not known what they do ([`Circuit::not_known`]). Any of them can lead to any other,
//!   so none of it is taken as joined and none as apart.
//! - Where the electronics of a device are known and something at its edge is not, what comes out there can come from its supply.
//! - A gap lets nothing through. It is told as what lies in the way: of one device that is off ([`super::run::Run::why_off`]), and of all
//!   that is dead behind it ([`super::read::Read::behind`]).

use std::collections::{BTreeMap, BTreeSet};

use super::model::{Circuit, Device, Kind, Moves, Part, Point, Wired, reads_at, signal_points};
use super::solve::drawing;

/// The points of a device that nothing is known of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Gap {
    pub(super) part: Part,
    pub(super) points: BTreeSet<Point>,
    /// Where the device is fed, when that is known: what comes out at one of its points can come from here.
    pub(super) from: BTreeSet<Point>,
}

impl Gap {
    pub(super) fn all(&self) -> impl Iterator<Item = Point> + '_ {
        self.points.iter().chain(&self.from).copied()
    }

    /// The pairs of its points of which the first can lead to the second.
    pub(super) fn pairs(&self) -> impl Iterator<Item = [Point; 2]> + '_ {
        self.all().flat_map(|a| self.points.iter().filter(move |b| **b != a).map(move |b| [a, *b]))
    }
}

/// The gaps of `circuit`, in the order of its devices.
pub(super) fn gaps(circuit: &Circuit) -> Vec<Gap> {
    let mut by_part: BTreeMap<Part, BTreeSet<Point>> = BTreeMap::new();
    for (point, part) in &circuit.not_known {
        by_part.entry(*part).or_default().insert(*point);
    }
    let fed = |part: Part| circuit.devices.get(part.0).map(fed_at).unwrap_or_default();
    by_part.into_iter().map(|(part, points)| Gap { from: fed(part).difference(&points).copied().collect(), part, points }).collect()
}

/// Where the electronics of `device` are fed.
fn fed_at(device: &Device) -> BTreeSet<Point> {
    match &device.kind {
        Some(Kind::FedSensor(feed)) => feed.ends.into(),
        Some(Kind::SafetyRelay(relay)) => relay.feed.ends.into(),
        Some(Kind::Transmitter(made)) => match &made.wired {
            Wired::Loop(feed) | Wired::Fed { feed, .. } => feed.ends.into(),
            Wired::Thermometer(_) => BTreeSet::new(),
        },
        Some(Kind::Card(card)) => {
            let outputs = device.ways.iter().filter(|w| matches!(w.moves, Moves::Channel(_))).map(|w| w.ends[0]);
            card.feed.iter().flat_map(|feed| feed.ends).chain(outputs).collect()
        }
        Some(Kind::Drive(drive)) => drive.input.iter().copied().collect(),
        Some(
            Kind::Passthrough
            | Kind::Disconnect
            | Kind::Breaker(_)
            | Kind::Hand(_)
            | Kind::Sensor
            | Kind::Coil(_)
            | Kind::Impulse(_)
            | Kind::Latching(_)
            | Kind::Timer(_)
            | Kind::Supply(_)
            | Kind::Load(_)
            | Kind::Release(_),
        )
        | None => BTreeSet::new(),
    }
}

/// Every point of the circuit that `device` does something at.
pub(super) fn points_of(device: &Device) -> BTreeSet<Point> {
    let mut out: BTreeSet<Point> = device.ways.iter().flat_map(|w| w.ends).collect();
    out.extend(drawing(device).into_iter().flat_map(|(_, pairs)| pairs).flatten());
    match &device.kind {
        Some(Kind::Supply(supply)) => out.extend(supply.input.into_iter().flatten().chain(supply.output)),
        Some(Kind::Drive(drive)) => out.extend(drive.input.iter().chain(&drive.output)),
        Some(Kind::SafetyRelay(relay)) => out.extend(relay.contacts().flatten().chain(relay.reset_fed_at())),
        Some(Kind::Transmitter(made)) => out.extend(signal_points(made)),
        Some(Kind::Card(card)) => {
            out.extend(card.value_outputs.iter().flat_map(|x| x.ends));
            out.extend(card.value_inputs.iter().flat_map(reads_at));
        }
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
            | Kind::Load(_)
            | Kind::Release(_),
        )
        | None => {}
    }
    out
}

/// The points at which electronics of `device` put a voltage of their own, or look for one of their own that comes back: the channels, the
/// feedback loop and the reset of a safety relay, the signal of a sensor or of an analogue output.
pub(super) fn own_voltage_at(device: &Device) -> BTreeSet<Point> {
    let out: BTreeSet<Point> = match &device.kind {
        Some(Kind::SafetyRelay(relay)) => relay.contacts().flatten().collect(),
        Some(Kind::Transmitter(made)) => match &made.wired {
            Wired::Loop(feed) => [feed.ends[1]].into(),
            Wired::Fed { ends, .. } => [ends[0]].into(),
            Wired::Thermometer(probe) => probe.points.iter().copied().collect(),
        },
        Some(Kind::Card(card)) => card.value_outputs.iter().map(|x| x.ends[0]).collect(),
        // Whether what switches a drive has its voltage or another is not known: a name can feed it.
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
            | Kind::Supply(_)
            | Kind::Load(_)
            | Kind::Release(_)
            | Kind::Drive(_),
        )
        | None => BTreeSet::new(),
    };
    // Where it is fed it takes what it finds.
    let feed = if let Some(Kind::SafetyRelay(relay)) = &device.kind { relay.feed.ends.into() } else { BTreeSet::new() };
    out.difference(&feed).copied().collect()
}
