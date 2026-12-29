//! The slots of a PLC: its cards with their digital and analogue channels, its CPU and couplers, its own power supply.
//!
//! # Semantics
//! - **A slot with digital or analogue channels** is a card, on however many pages these are drawn: each digital output that is drawn is a
//!   way, each input that is drawn an input, by the number the slot shows for it. A channel drawn twice is one terminal. The analogue ones
//!   are in [`values`]. IO-Link, position and measurement are not tried, and that is said ([`Unknown::NotTried`]).
//! - **An output** goes from the supply of its group to its point; a relay output from the common of its contact. A group with no
//!   terminals of its own is fed through the rail, from the slot before it that has them ([`crate::plc::rail`]).
//! - **An input** is between its point and the common that lists it. Where that common is wired to a line, the input is worked by the
//!   minus: the common is its positive side.
//! - A slot with one supply terminal, and no group that names it, feeds its channels from there, as Calculations has it
//!   ([`crate::circuits::load_tree`]). In the same way the one return of a slot is that of its inputs when no common lists a channel.
//!   With more than one it is not known which: the channel is left out, and said ([`Unknown::Channel`]).
//! - **What a supply out gives** is the supply of the channels it lists, a test pulse too. One that lists none gives nothing
//!   ([`Unknown::Output`]).
//! - **A card is fed** between its supply and its return when it has one of each. With several supplies nothing says which of them its
//!   electronics are on, and it counts as fed. The same is so when its return is on a line, as the common of inputs worked by the minus
//!   is; but with its supply on a return it is connected the wrong way round.
//! - **A CPU or a coupler** with no such channels is a load. **The PLC's own power supply** is a supply: what is marked + and - is
//!   its output. Any other slot is [`Unknown::Kind`].

mod values;

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::plc::{DigitalSignal, PlcSlot, PlcType, Signal, SystemKind};
use ecad_model::objects::slot_terminals::{GroupName, SlotTerminal, SupplyGroup, TerminalRole};
use ecad_model::{ChannelRole, DeviceId, PointKey};

use super::*;
use crate::circuits::simulation::model::{Card, Input};
use crate::plc::{channels, rail, terminals};

/// What an input that carries `signal` is made for.
fn input_volts(signal: &DigitalSignal) -> Volts {
    let (size, dc) = match signal {
        DigitalSignal::Dc24v => (Some(24.0), Some(true)),
        DigitalSignal::Dc48v => (Some(48.0), Some(true)),
        DigitalSignal::Ac120v => (Some(120.0), Some(false)),
        DigitalSignal::Ac230v => (Some(230.0), Some(false)),
        DigitalSignal::Relay | DigitalSignal::Custom(_) => (None, None),
    };
    Volts { size, dc }
}

/// The points of a slot, without its channels, by what they are for.
struct Edge<'s, 'd> {
    source: &'s Source<'d>,
    id: DeviceId,
    /// Where a supply is wired in.
    supplies: Vec<ConnectionPointId>,
    /// Marked as the minus of the supply.
    minus: Vec<ConnectionPointId>,
    commons: Vec<ConnectionPointId>,
    outs: Vec<ConnectionPointId>,
    /// Neither marked nor a terminal with a role.
    other: Vec<ConnectionPointId>,
    /// The supply groups of its terminals, with the points each is fed at.
    groups: Vec<(&'s SupplyGroup, Vec<ConnectionPointId>)>,
}

impl<'s, 'd> Edge<'s, 'd> {
    fn of(source: &'s Source<'d>, id: DeviceId, own: &[ConnectionPointId]) -> Edge<'s, 'd> {
        let mut out = Edge {
            source,
            id,
            supplies: Vec::new(),
            minus: Vec::new(),
            commons: Vec::new(),
            outs: Vec::new(),
            other: Vec::new(),
            groups: Vec::new(),
        };
        for t in own {
            let Some(x) = source.doc.connection_points().get(t) else { continue };
            let of = match (x.key.as_ref().and_then(PointKey::slot), x.polarity) {
                _ if channels::point_of(&source.doc, *t).is_some() => continue,
                (Some(TerminalRole::Signal | TerminalRole::Shield), _) => continue,
                (Some(TerminalRole::SupplyIn), _) | (None, Some(Polarity::Plus)) => &mut out.supplies,
                (Some(TerminalRole::SupplyOut), _) => &mut out.outs,
                (Some(TerminalRole::Common), _) => &mut out.commons,
                (None, Some(Polarity::Minus)) => &mut out.minus,
                (None, None) => &mut out.other,
            };
            of.push(*t);
        }
        let groups = terminals::of(&source.doc, id).map(|(t, _)| t.supply_groups()).unwrap_or_default();
        out.groups = groups.iter().map(|g| (g, out.fed_at(g))).collect();
        out
    }

    fn label(&self, t: ConnectionPointId) -> Option<&str> {
        self.source.doc.connection_points().get(&t)?.label.as_deref()
    }

    /// Where supply group `g` is fed: at its own terminals, else at those of the slot the rail brings it from.
    fn fed_at(&self, g: &SupplyGroup) -> Vec<ConnectionPointId> {
        if !g.terminals.is_empty() {
            return self.supplies.iter().copied().filter(|t| g.terminals.iter().any(|n| self.label(*t) == Some(n.as_str()))).collect();
        }
        self.by_rail(&g.name).unwrap_or_default()
    }

    fn by_rail(&self, name: &GroupName) -> Option<Vec<ConnectionPointId>> {
        let doc = &self.source.doc;
        let mut at = self.id;
        // Each step goes to a slot before the last one.
        loop {
            at = rail::feeds(doc, at).into_iter().find(|(n, _)| *n == name)?.1?;
            let group = terminals::of(doc, at)?.0.supply_groups().iter().find(|g| g.name == *name)?;
            if !group.terminals.is_empty() {
                let named = |x: &ecad_model::ConnectionPoint| {
                    x.key.as_ref().and_then(PointKey::slot) == Some(TerminalRole::SupplyIn)
                        && group.terminals.iter().any(|n| x.label.as_deref() == Some(n.as_str()))
                };
                return Some(doc.connection_points_of(at).filter(|(_, x)| named(x)).map(|(t, _)| t).collect());
            }
        }
    }

    /// The one terminal `points` are, whatever symbols draw it.
    fn one(&self, points: &[ConnectionPointId]) -> Option<ConnectionPointId> {
        let first = points.first()?;
        points.iter().all(|t| self.label(*t) == self.label(*first)).then_some(*first)
    }

    /// Where the supply of channel `i` comes in.
    fn supply_of(&self, i: u32) -> Option<ConnectionPointId> {
        if let Some((_, at)) = self.groups.iter().find(|(g, _)| g.channels.iter().any(|c| u32::from(*c) == i)) {
            return at.first().copied();
        }
        // A supply terminal of a group is that group's alone.
        let grouped = self.groups.iter().any(|(g, at)| !g.terminals.is_empty() && !at.is_empty());
        self.one(&self.supplies).filter(|_| !grouped)
    }

    /// The commons that list channel `i`; else the one return of the slot, when no common lists a channel.
    fn commons_of(&self, i: u32) -> Vec<ConnectionPointId> {
        let known = terminals::of(&self.source.doc, self.id).map(|(t, _)| t.terminals()).unwrap_or_default();
        let listed = || known.iter().filter(|x| x.role == TerminalRole::Common && !x.channels.is_empty());
        if listed().next().is_none() {
            return self.one(&self.returns()).into_iter().collect();
        }
        let of_it = |x: &&SlotTerminal| x.channels.iter().any(|c| u32::from(*c) == i);
        let serves = |t: &ConnectionPointId| listed().filter(of_it).any(|x| self.label(*t) == Some(x.name.as_str()));
        self.commons.iter().chain(&self.minus).copied().filter(serves).collect()
    }

    /// The points the current of the slot goes back by: marked -, else its commons but those that feed a relay's contacts.
    fn returns(&self) -> Vec<ConnectionPointId> {
        if !self.minus.is_empty() {
            return self.minus.clone();
        }
        self.commons.iter().copied().filter(|t| terminals::return_of(&self.source.doc, *t)).collect()
    }
}

impl Drawn<'_, '_> {
    pub(super) fn slot(&self, m: &PlcSlot, joins: &mut Joins, found: &mut Found) {
        let own = self.own_points();
        let edge = Edge::of(self.source, self.id, &own);
        for (_, at) in &edge.groups {
            // The terminals one supply is wired to.
            joins.chain(self.source.all(at));
            let points: Vec<Point> = self.source.all(at).collect();
            found.inside.extend(points.windows(2).filter_map(|w| <[Point; 2]>::try_from(w).ok()).flat_map(|[a, b]| [[a, b], [b, a]]));
        }
        let mut unknown = Vec::new();
        let first = channels::first_number(&self.source.doc, self.id);
        for out in &edge.outs {
            let serves = terminals::serving(&self.source.doc, self.id, *out).and_then(<[u16]>::first).map(|i| u32::from(*i));
            let from = serves.and_then(|i| edge.supply_of(i));
            match from.and_then(|from| self.source.both([from, *out])) {
                Some([from, to]) => {
                    joins.join(from, to);
                    found.inside.push([from, to]);
                }
                None => unknown.push(serves.map_or(Unknown::Output, |i| Unknown::Channel(i.saturating_add(first)))),
            }
        }
        let is_tried = |i: u32| match m.signal_of(i) {
            Some(Signal::DigitalIn(_) | Signal::DigitalOut(_) | Signal::AnalogIn(_) | Signal::AnalogOut(_)) => Some(true),
            Some(Signal::IoLink | Signal::Position(_) | Signal::Measurement(_)) => Some(false),
            None => None,
        };
        let drawn = own.iter().filter_map(|t| channels::point_of(&self.source.doc, *t)).map(|(i, _)| i);
        let signals: BTreeSet<bool> = (0..m.channel_count()).chain(drawn).filter_map(is_tried).collect();
        let (is_card, not_tried) = (signals.contains(&true), signals.contains(&false));
        unknown.extend(not_tried.then_some(Unknown::NotTried));
        found.devices.push(match &m.plc_type {
            PlcType::System(SystemKind::PowerSupply) => self.own_supply(m, &edge),
            _ if is_card => self.card(m, &own, &edge, joins, &mut found.inside, unknown),
            PlcType::Cpu(_) | PlcType::Coupler => {
                let mut unknown: Vec<Unknown> = not_tried.then_some(Unknown::NotTried).into_iter().collect();
                match self.slot_feed(m, &edge, &mut unknown) {
                    Some(Feed { ends, rated }) => {
                        self.whole(Some(Kind::Load(Load { shows: Shows::Works, ends: ends.to_vec(), rated })), Vec::new(), unknown)
                    }
                    None => self.whole(None, Vec::new(), Vec::new()),
                }
            }
            PlcType::DigitalIn
            | PlcType::DigitalOut
            | PlcType::AnalogIn
            | PlcType::AnalogOut
            | PlcType::Mixed
            | PlcType::IoLink
            | PlcType::Position
            | PlcType::Drive(_)
            | PlcType::Communication(_)
            | PlcType::Measurement
            | PlcType::SafetyLogic
            | PlcType::System(
                SystemKind::PowerFeed | SystemKind::PotentialDistribution | SystemKind::Fusing | SystemKind::EndCap | SystemKind::Shield,
            )
            | PlcType::Custom(_) => self.whole(None, Vec::new(), not_tried.then_some(Unknown::NotTried).into_iter().collect()),
        });
    }

    /// Where the electronics of a slot are fed, and what they draw there; what is not known of it is added to `unknown`.
    fn slot_feed(&self, m: &PlcSlot, edge: &Edge<'_, '_>, unknown: &mut Vec<Unknown>) -> Option<Feed> {
        let one_group = edge.groups.iter().any(|(_, at)| edge.supplies.iter().all(|t| at.contains(t)));
        let plus = edge.one(&edge.supplies).or_else(|| edge.supplies.first().copied().filter(|_| one_group))?;
        let reversed = self.potential(plus).is_some_and(|p| p.kind == Some(PotentialKind::Return));
        let minus = edge.one(&edge.returns()).filter(|t| reversed || self.polarity(*t) == Some(Polarity::Minus) || !self.is_positive(*t))?;
        let ends = self.source.both([plus, minus])?;
        let volts = Volts::rated(m.supply);
        // On the net of its supply: with none it would be what it draws from its neighbours.
        let net = self.source.doc.connectivity().net_of_connection_point(plus);
        let (amps, from) = budget::current_on(&self.source.doc, self.id, net);
        let amps = (net.is_some() && !from.is_missing()).then_some(amps);
        unknown.extend(volts.size.is_none().then_some(Unknown::Volts));
        unknown.extend(amps.is_none().then_some(Unknown::Amps));
        Some(Feed { ends, rated: Rated { volts: volts.size, dc: volts.dc, amps } })
    }

    /// Whether point `t` is on a line, and not one with a negative voltage.
    fn is_positive(&self, t: ConnectionPointId) -> bool {
        let line = self.potential(t).filter(|p| p.kind == Some(PotentialKind::Line));
        line.is_some_and(|p| !matches!(p.supply, Some(Fed::Dc { nominal }) if nominal.0 < 0.0))
    }

    fn card(
        &self, m: &PlcSlot, own: &[ConnectionPointId], edge: &Edge<'_, '_>, joins: &mut Joins, inside: &mut Vec<[Point; 2]>,
        mut unknown: Vec<Unknown>,
    ) -> (Device, Option<String>) {
        let doc = &self.source.doc;
        let first = channels::first_number(doc, self.id);
        let mut by_channel = values::ByChannel::new();
        for t in own {
            if let Some(at) = channels::point_of(doc, *t) {
                by_channel.entry(at).or_default().push(*t);
            }
        }
        let (mut inputs, mut ways) = (Vec::new(), Vec::new());
        let values = values::read(m, edge, &by_channel, first, joins, inside);
        unknown.extend(values.unknown);
        let mut commons = values.commons;
        for ((i, role), points) in by_channel {
            let Some(at) = points.first().copied() else { continue };
            joins.chain(self.source.all(&points));
            let channel = i.saturating_add(first);
            match (m.signal_of(i), role) {
                (Some(Signal::DigitalOut(signal)), ChannelRole::Out) => {
                    let from = if *signal == DigitalSignal::Relay {
                        let of = terminals::relay_contacts(doc, self.id, at);
                        let from = of.first().copied();
                        commons.insert(of);
                        from
                    } else {
                        edge.supply_of(i)
                    };
                    match from.and_then(|from| self.source.both([from, at])) {
                        Some(ends) => ways.push(Way { ends, closed_at_rest: false, moves: Moves::Channel(channel), power: false }),
                        None => unknown.push(Unknown::Channel(channel)),
                    }
                }
                (Some(Signal::DigitalIn(signal)), ChannelRole::In) => {
                    let of = edge.commons_of(i);
                    let Some((common, ends)) = of.first().and_then(|common| Some((*common, self.source.both([at, *common])?))) else {
                        unknown.push(Unknown::Channel(channel));
                        continue;
                    };
                    let [signal_at, common_at] = ends;
                    let ends = if self.is_positive(common) { [common_at, signal_at] } else { ends };
                    commons.insert(of);
                    let volts = input_volts(signal);
                    unknown.extend(volts.size.is_none().then_some(Unknown::Volts));
                    inputs.push(Input { channel, ends, rated: Rated { volts: volts.size, dc: volts.dc, amps: None } });
                }
                // Drawn for another signal than the one it carries now.
                (Some(Signal::DigitalOut(_) | Signal::DigitalIn(_)), _) => unknown.push(Unknown::Channel(channel)),
                (Some(Signal::AnalogIn(_) | Signal::AnalogOut(_) | Signal::IoLink | Signal::Position(_) | Signal::Measurement(_)) | None, _) => {}
            }
        }
        // The commons that serve one channel are one conductor.
        commons.iter().for_each(|of| joins.chain(self.source.all(of)));
        let feed = self.slot_feed(m, edge, &mut unknown);
        self.whole(Some(Kind::Card(Card { feed, inputs, value_inputs: values.inputs, value_outputs: values.outputs })), ways, unknown)
    }

    /// The power supply of a PLC: fed at its two unmarked points.
    fn own_supply(&self, m: &PlcSlot, edge: &Edge<'_, '_>) -> (Device, Option<String>) {
        let outputs = edge.one(&edge.supplies).into_iter().chain(edge.one(&edge.minus)).collect();
        self.makes(&edge.other, outputs, Volts::rated(m.supply).size, Volts::rated(None), None)
    }
}
