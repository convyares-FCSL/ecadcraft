//! The analogue channels of a slot.
//!
//! # Semantics
//! - **An input for a current** reads between its point for a current and its minus, **one for a voltage** between its point for a voltage
//!   and that. When only the point for the other sort has a wire, that is told while it is tried.
//! - **Its minus** is the channel's own point when that has a wire. Else its signal goes back by its common, as that of a digital input
//!   does, and only when there is none by its own point after all.
//! - **An input for a thermometer** has all the points of its channel.
//! - **The supply for a sensor** at a channel is the supply of the channel's group.
//! - **An output** gives its signal between its plus and its minus, which is found as that of an input.
//! - A signal of the person's own is [`Unknown::Signal`]; a channel drawn for another sort of signal, or with no way back,
//!   [`Unknown::Channel`].

use ecad_model::objects::plc::AnalogSignal;

use super::*;
use crate::circuits::simulation::model::{Probe, ReadsAt, ValueInput, ValueOutput};
use crate::circuits::simulation::signals::{Carries, carries};

/// The drawn points of a slot's channels, by the channel's index and what they are for.
pub(super) type ByChannel = BTreeMap<(u32, ChannelRole), Vec<ConnectionPointId>>;

/// What is found of the analogue channels of a slot.
#[derive(Default)]
pub(super) struct Values {
    pub(super) inputs: Vec<ValueInput>,
    pub(super) outputs: Vec<ValueOutput>,
    /// The commons that serve one channel, for each.
    pub(super) commons: BTreeSet<Vec<ConnectionPointId>>,
    pub(super) unknown: Vec<Unknown>,
}

/// One channel of a slot.
struct OfSlot<'x, 's, 'd> {
    edge: &'x Edge<'s, 'd>,
    points: &'x ByChannel,
    index: u32,
}

impl OfSlot<'_, '_, '_> {
    /// Its point for `role`: of one that is drawn twice, the one with a wire.
    fn at(&self, role: ChannelRole) -> Option<ConnectionPointId> {
        let points = self.points.get(&(self.index, role))?;
        points.iter().copied().find(|t| self.has_wire(*t)).or_else(|| points.first().copied())
    }

    fn has_wire(&self, t: ConnectionPointId) -> bool {
        let conn = self.edge.source.doc.connectivity();
        conn.net_of_connection_point(t).and_then(|net| conn.net(net)).is_some_and(|net| !net.wires.is_empty())
    }

    /// From `plus` to where its current goes back: its point `minus`, or its common.
    fn ends(&self, plus: ConnectionPointId, minus: ChannelRole, out: &mut Values) -> Option<[Point; 2]> {
        let own = self.at(minus);
        let back = own.filter(|t| self.has_wire(*t)).or_else(|| {
            let of = self.edge.commons_of(self.index);
            let first = of.first().copied();
            out.commons.insert(of);
            first
        });
        self.edge.source.both([plus, back.or(own)?])
    }

    fn input(&self, signal: &AnalogSignal, channel: u32, out: &mut Values) -> Option<ValueInput> {
        use ChannelRole::{CurrentMinus, CurrentPlus, Minus, Plus, SenseMinus, SensePlus, VoltageMinus, VoltagePlus};
        let mut between = |own: ChannelRole, other: ChannelRole| {
            let plus = self.at(own)?;
            let at_other_point = !self.has_wire(plus) && self.at(other).is_some_and(|t| self.has_wire(t));
            Some((ReadsAt::Ends(self.ends(plus, VoltageMinus, out)?), at_other_point))
        };
        let (at, at_other_point) = match carries(signal)? {
            Carries::Current => between(CurrentPlus, VoltagePlus)?,
            Carries::Voltage => between(VoltagePlus, CurrentPlus)?,
            Carries::Temperature => {
                let of = |roles: &[ChannelRole]| {
                    let points: Option<Vec<ConnectionPointId>> = roles.iter().map(|role| self.at(*role)).collect();
                    self.edge.source.all(&points?).collect::<Vec<Point>>().into()
                };
                let points: Option<Vec<Point>> = of(&[CurrentPlus, SensePlus, SenseMinus, CurrentMinus]);
                let marked = points.is_none();
                (ReadsAt::Thermometer(Probe { points: points.or_else(|| of(&[Plus, Minus]))?, marked }), false)
            }
        };
        Some(ValueInput { channel, signal: signal.clone(), at, at_other_point })
    }

    fn output(&self, signal: &AnalogSignal, channel: u32, out: &mut Values) -> Option<ValueOutput> {
        let ends = self.ends(self.at(ChannelRole::Plus)?, ChannelRole::Minus, out)?;
        Some(ValueOutput { channel, signal: signal.clone(), ends })
    }
}

/// The analogue channels of slot `m` that are drawn, the first with number `first`.
pub(super) fn read(m: &PlcSlot, edge: &Edge<'_, '_>, points: &ByChannel, first: u32, joins: &mut Joins, inside: &mut Vec<[Point; 2]>) -> Values {
    let mut out = Values::default();
    let drawn: BTreeSet<u32> = points.keys().map(|(i, _)| *i).collect();
    for index in drawn {
        let of = OfSlot { edge, points, index };
        let channel = index.saturating_add(first);
        let (signal, is_input) = match m.signal_of(index) {
            Some(Signal::AnalogIn(signal)) => (signal, true),
            Some(Signal::AnalogOut(signal)) => (signal, false),
            Some(Signal::DigitalIn(_) | Signal::DigitalOut(_) | Signal::IoLink | Signal::Position(_) | Signal::Measurement(_)) | None => continue,
        };
        if carries(signal).is_none() {
            out.unknown.push(Unknown::Signal);
            continue;
        }
        let is_read = if is_input {
            let input = of.input(signal, channel, &mut out);
            input.map(|input| out.inputs.push(input)).is_some()
        } else {
            let output = of.output(signal, channel, &mut out);
            output.map(|output| out.outputs.push(output)).is_some()
        };
        // What it feeds its sensor with.
        let supply = of.at(ChannelRole::SensorSupply).filter(|t| of.has_wire(*t));
        let fed = supply.map(|to| edge.supply_of(index).and_then(|from| edge.source.both([from, to])));
        if let Some(Some([from, to])) = fed {
            joins.join(from, to);
            inside.push([from, to]);
        }
        if !is_read || fed == Some(None) {
            out.unknown.push(Unknown::Channel(channel));
        }
    }
    out
}
