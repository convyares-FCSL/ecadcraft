//! The test pulses of a drawing: which points give one, by what way it comes out there, and which expect one.
//!
//! # Semantics
//! - A connection point and a channel of a slot say so themselves, and nothing is guessed. A channel's is at its first point, as Checks has it.
//! - **What gives one** gives what leads to it: an output what it is fed with, while it is on; a supply out what its channels are fed with. A
//!   point nothing leads to, as `S11` of a safety relay, gives it out of the electronics of its device.
//! - **A potential that names one** gives it where no point drawn on the net does. With a supply of its own it comes in. Else it is what an output
//!   of a slot, or a safety relay, has on that net without saying so.
//! - A device that is no longer in the project sends nothing: its pulse has a name alone.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::plc::channels;
use ecad_model::objects::test_pulse::{PulseUse, TestPulse};
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, NetKey, PotentialId};

use super::super::gaps::own_voltage_at;
use super::super::model::{Circuit, Device, Kind, Moves, Part, Point};
use super::super::pulses::{Expected, Given, Pulse, Pulses};
use super::Source;
use super::potentials::{is_said_line, is_said_minus};

/// What the drawing says of test pulses. `inside` are the pairs of points that a slot joins inside it, from the one that is fed.
pub(super) fn read(source: &Source<'_>, circuit: &Circuit, inside: &[[Point; 2]], by_potential: &BTreeMap<PotentialId, Point>) -> Pulses {
    let said = said(source);
    let named = source.doc.settings().wiring.potentials.iter().any(|p| p.test_pulse.is_some());
    if said.is_empty() && !named {
        return Pulses::default();
    }
    let reading = Reading { source, circuit, inside, ids: source.doc.connection_points().keys().copied().collect() };
    let mut out = Pulses::default();
    let mut given_on: BTreeSet<NetKey> = BTreeSet::new();
    for (t, pulse_use, pulse) in said {
        let (Some(at), Some(own)) = (source.at(t), source.doc.connection_points().get(&t).and_then(|x| x.device())) else { continue };
        let pulse = reading.pulse(&pulse);
        match pulse_use {
            PulseUse::Expects => _ = out.expects.insert(at, Expected { pulse, own }),
            PulseUse::Gives => {
                given_on.extend(reading.net_at(at));
                let by = reading.ways_to(|to| to == at);
                let out_of = if by.is_empty() { reading.out_of(at, |d| d.id == own) } else { None };
                out.gives.push(Given { pulse, at, by, out_of });
            }
        }
    }
    if named {
        reading.by_name(by_potential, &given_on, &mut out);
    }
    out
}

/// Each point that says something of a pulse.
fn said(source: &Source<'_>) -> Vec<(ConnectionPointId, PulseUse, TestPulse)> {
    let doc = &source.doc;
    let of_points =
        doc.connection_points().iter().filter_map(|(t, x)| x.test_pulse.as_ref().zip(x.device()).map(|(p, own)| (*t, p.pulse_use, p.pulse(own))));
    let mut out: Vec<_> = of_points.collect();
    for (c, device) in doc.devices() {
        let DeviceType::PlcSlot(slot) = &device.device_type else { continue };
        let said: Vec<_> = slot.channels().into_iter().filter_map(|(i, channel)| Some((i, channel.test_pulse.as_ref()?))).collect();
        if said.is_empty() {
            continue;
        }
        let drawn = channels::points(doc, *c);
        let first = |i: &u32| drawn.get(i).and_then(|of| of.first()).map(|(_, t, _)| *t);
        out.extend(said.into_iter().filter_map(|(i, p)| Some((first(&i)?, p.pulse_use, p.pulse(*c)))));
    }
    out
}

struct Reading<'s, 'd> {
    source: &'s Source<'d>,
    circuit: &'s Circuit,
    inside: &'s [[Point; 2]],
    ids: Vec<ConnectionPointId>,
}

impl Reading<'_, '_> {
    fn net_at(&self, p: Point) -> Option<NetKey> {
        self.source.doc.connectivity().net_of_connection_point(*self.ids.get(p)?)
    }

    fn pulse(&self, p: &TestPulse) -> Pulse {
        let doc = &self.source.doc;
        let from = p.from.filter(|d| doc.devices().contains_key(d));
        let tag = |d: DeviceId| (d, ecad_electrical::devices::tags::tag_words(doc, d).into());
        Pulse { name: p.name.as_str().into(), from: from.map(tag) }
    }

    /// What leads to the points that are `to`, inside a device: the ways of the outputs, and what a slot joins.
    fn ways_to(&self, to: impl Fn(Point) -> bool) -> Vec<[Point; 2]> {
        let gives = |d: &&Device| matches!(d.kind, Some(Kind::Card(_) | Kind::FedSensor(_) | Kind::SafetyRelay(_)));
        let ways = self.circuit.devices.iter().filter(gives).flat_map(|d| &d.ways).filter(|w| w.moves != Moves::Never).map(|w| w.ends);
        // The contact of a safety relay can be fed at either end.
        let relays = self.circuit.devices.iter().filter(|d| matches!(d.kind, Some(Kind::SafetyRelay(_))));
        let turned = relays.flat_map(|d| &d.ways).map(|w| [w.ends[1], w.ends[0]]);
        ways.chain(turned).chain(self.inside.iter().copied()).filter(|[from, end]| to(*end) && !to(*from)).collect()
    }

    /// The device `of` those with electronics that gives a pulse at point `at` itself, with where its current goes back.
    fn out_of(&self, at: Point, of: impl Fn(&Device) -> bool) -> Option<(Part, Point)> {
        let devices = self.circuit.devices.iter().enumerate().filter(|(_, d)| of(d));
        devices.into_iter().find_map(|(i, d)| {
            let ends = match &d.kind {
                Some(Kind::SafetyRelay(relay)) => relay.feed.ends,
                Some(Kind::Card(card)) => card.feed?.ends,
                Some(Kind::FedSensor(feed)) => feed.ends,
                Some(
                    Kind::Passthrough
                    | Kind::Disconnect
                    | Kind::Breaker(_)
                    | Kind::Hand(_)
                    | Kind::Sensor
                    | Kind::Transmitter(_)
                    | Kind::Coil(_)
                    | Kind::Impulse(_)
                    | Kind::Latching(_)
                    | Kind::Timer(_)
                    | Kind::Supply(_)
                    | Kind::Load(_)
                    | Kind::Release(_)
                    | Kind::Drive(_),
                )
                | None => return None,
            };
            let net = |p: Point| self.source.doc.connectivity().net(self.net_at(p)?);
            let is_plus = |p: Point| net(p).and_then(|net| self.source.table.on(net)).is_some_and(|x| is_said_line(x) && !is_said_minus(x));
            let back = if is_plus(ends[1]) { ends[0] } else { ends[1] };
            (back != at).then_some((Part(i), back))
        })
    }

    /// The potentials that name a pulse, but on the nets `given_on` where a point gives one.
    fn by_name(&self, by_potential: &BTreeMap<PotentialId, Point>, given_on: &BTreeSet<NetKey>, out: &mut Pulses) {
        let mut comes_in: BTreeSet<PotentialId> = BTreeSet::new();
        let expects: BTreeSet<Point> = out.expects.keys().copied().collect();
        for (n, net) in self.source.doc.connectivity().nets().filter(|(n, _)| !given_on.contains(n)) {
            let Some((id, named)) = self.source.table.on(net).and_then(|p| Some((p.id, p.test_pulse.as_ref()?))) else { continue };
            let pulse = self.pulse(named);
            if let Some(at) = by_potential.get(&id) {
                if comes_in.insert(id) {
                    out.gives.push(Given { pulse, at: *at, by: Vec::new(), out_of: None });
                }
                continue;
            }
            let on: Vec<Point> = self.source.all(&net.connection_points).collect();
            let by = self.ways_to(|p| on.contains(&p) && self.net_at(p) == Some(n));
            let sent = by.is_empty().then(|| {
                let is_sent =
                    |d: &Device, p: &Point| matches!(d.kind, Some(Kind::SafetyRelay(_))) && !expects.contains(p) && own_voltage_at(d).contains(p);
                on.iter().find_map(|p| Some((*p, self.out_of(*p, |d| is_sent(d, p))?)))
            });
            let sent = sent.flatten();
            let Some(at) = sent.map(|(at, _)| at).or_else(|| by.first().map(|ends| ends[1])).or(on.first().copied()) else { continue };
            out.gives.push(Given { pulse, at, by, out_of: sent.map(|(_, out_of)| out_of) });
        }
    }
}
