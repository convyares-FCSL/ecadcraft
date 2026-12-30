//! Signals between two supplies whose 0 V are not joined: a PLC input on one supply reads nothing from a sensor on another.
//!
//! # Semantics
//! - A signal runs from a PLC slot's channel, through terminals, plugs, contacts and fuses, to a sensor, another slot's
//!   output, a device whose - is marked, or for an output a coil, a lamp or another load. A relay output is a contact, and a
//!   thermocouple and a resistance thermometer have no supply: none of their channels is read.
//! - The 0 V of each end is the return potential its own - comes to, through terminals, plugs, fuses and breakers
//!   ([`zero`]): of a channel its own return point where that is wired, else the commons its slot's terminals say serve it,
//!   else the slot's -; of a sensor or another device its -; of a load its other side.
//! - An end that comes to no return potential, or to one left out of the checks, is not known: nothing is said.
//! - Two returns are one where they are joined anywhere in the project ([`Zeros`]): on one net, by a terminal, plug, fuse or
//!   breaker, at one power supply's -, or both to one earth. Potentials are told by what they are, never by their names.
//! - Signals between the same two supplies are one row, at the first of them.
//! - A project with fewer than two return potentials has none of this to look at.

use std::cell::RefCell;

use ecad_model::connectivity::source::supply_output;
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::objects::devices::{Operator, PowerSupply};
use ecad_model::objects::slot_terminals::TerminalRole;
use ecad_model::{ChannelRole, DeviceType, Node, PointKey, Polarity, PotentialId};

use super::miswired::{coil_sides, sides_of_load, supplied_at};
use super::places::connection_point_place;
use super::*;
use crate::circuits::paths::Paths;
use crate::circuits::trace::{MAX_TRACE_NETS, across_pole};
use crate::devices::traits::Protects;
use crate::plc::points::{Wiring, wiring_of};

/// The most signals a row names.
const NAMED: usize = 6;

/// A signal between two ends that share no return potential.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Signal {
    /// The end that gives it, and the end that takes it.
    pub(super) from: ConnectionPointId,
    pub(super) to: ConnectionPointId,
    /// The return of each.
    from_zero: PotentialId,
    to_zero: PotentialId,
}

impl Signal {
    /// The devices it runs between.
    pub(super) fn devices(&self, doc: &Document) -> impl Iterator<Item = DeviceId> {
        [self.from, self.to].into_iter().filter_map(|t| doc.connection_points().get(&t)?.device())
    }
}

/// Whether the project has two returns that signals could run between.
fn several_returns(doc: &Document) -> bool {
    doc.settings().wiring.potentials.iter().filter(|p| p.checked && p.kind == Some(PotentialKind::Dc0V)).nth(1).is_some()
}

/// The nets on the other side of what always conducts at net `n`: its terminals, plugs, fuses and breakers.
fn passes(doc: &Paths<'_>, n: NetKey) -> Vec<NetKey> {
    let conn = doc.connectivity();
    let leads = doc.leads(n);
    let device = |t: &ConnectionPointId| {
        let c = doc.connection_points().get(t)?.device()?;
        Some((c, &doc.devices().get(&c)?.device_type))
    };
    let mut to: Vec<ConnectionPointId> = Vec::new();
    for (t, over) in &leads.cross {
        if matches!(device(t), Some((_, DeviceType::TerminalStrip(_) | DeviceType::Connector(_)))) {
            to.extend(over);
        }
    }
    for t in leads.stop.iter().chain(leads.found.iter().map(|(t, ..)| t)) {
        match device(t) {
            Some((c, DeviceType::TerminalStrip(_))) => {
                let strip = doc.strip(c);
                let fuse = strip.as_ref().and_then(|s| s.positions.get(&s.fuses.get(t)?.0));
                to.extend(fuse.into_iter().flatten().map(|(x, _)| *x));
            }
            Some((c, DeviceType::Protection(p))) if p.overcurrent() && !p.kind().by_output() => to.extend(across_pole(doc, c, *t)),
            _ => {}
        }
    }
    to.into_iter().filter_map(|t| conn.net_of(&Node::ConnectionPoint(t))).filter(|m| *m != n).collect()
}

/// The potentials net `n` carries.
pub(super) fn carried(doc: &Document, n: NetKey) -> BTreeSet<PotentialId> {
    let Some(net) = doc.connectivity().net(n) else { return BTreeSet::new() };
    net.potentials.keys().copied().chain(wiring::net_potential(doc, net).id).collect()
}

/// What potential `id` is; none for one left out of the checks.
pub(super) fn kind_of(doc: &Document, id: PotentialId) -> Option<PotentialKind> {
    doc.settings().wiring.potentials.iter().find(|p| p.id == id && p.checked)?.kind
}

/// The return potentials the points `points` come to; none when one of them comes to something else, or to nothing named.
/// The nets read are added to `nets`.
fn zero(doc: &Paths<'_>, points: &[ConnectionPointId], nets: &mut BTreeSet<NetKey>) -> BTreeSet<PotentialId> {
    let mut next: Vec<NetKey> = points.iter().filter_map(|t| doc.connectivity().net_of_connection_point(*t)).collect();
    let mut seen: BTreeSet<NetKey> = next.iter().copied().collect();
    let mut found = BTreeSet::new();
    while let Some(n) = next.pop() {
        nets.insert(n);
        let on = carried(doc, n);
        if on.is_empty() {
            next.extend(passes(doc, n).into_iter().filter(|m| seen.insert(*m)));
            if seen.len() > MAX_TRACE_NETS {
                return BTreeSet::new();
            }
            continue;
        }
        let returns: Vec<PotentialId> = on.into_iter().filter(|id| kind_of(doc, *id) == Some(PotentialKind::Dc0V)).collect();
        if returns.is_empty() {
            return BTreeSet::new();
        }
        found.extend(returns);
    }
    found
}

/// The points of a slot, by what they are for.
struct Points {
    channels: Vec<(ConnectionPointId, u32, ChannelRole)>,
    commons: Vec<(ConnectionPointId, String)>,
    minus: Vec<ConnectionPointId>,
}

impl Points {
    fn of(doc: &Document, c: DeviceId) -> Points {
        let mut p = Points { channels: Vec::new(), commons: Vec::new(), minus: Vec::new() };
        for (t, x) in doc.connection_points_of(c) {
            if let Some((i, role)) = crate::plc::channels::point_of(doc, t) {
                p.channels.push((t, i, role));
            } else if x.key.as_ref().and_then(PointKey::slot) == Some(TerminalRole::Common) {
                p.commons.push((t, x.label.as_ref().map(ToString::to_string).unwrap_or_default()));
            } else if x.polarity == Some(Polarity::Minus) && supplied_at(x) {
                p.minus.push(t);
            }
        }
        p
    }

    /// The points that are the return of channel `i` of slot `c`; empty when nothing drawn says.
    fn returns(&self, doc: &Document, c: DeviceId, i: u32) -> Vec<ConnectionPointId> {
        let wired = |t: &ConnectionPointId| {
            let conn = doc.connectivity();
            conn.net_of_connection_point(*t).and_then(|n| conn.net(n)).is_some_and(|n| !n.wires.is_empty())
        };
        let own = self.channels.iter().filter(|(_, of, role)| {
            use ChannelRole as R;
            *of == i && matches!(role, R::Minus | R::VoltageMinus | R::CurrentMinus | R::SupplyMinus | R::Ground)
        });
        let own: Vec<ConnectionPointId> = own.map(|(t, ..)| *t).filter(wired).collect();
        if !own.is_empty() {
            return own;
        }
        let terminals = crate::plc::terminals::of(doc, c).map(|(t, _)| t);
        let names: Vec<&str> =
            terminals.into_iter().flat_map(|t| t.of_channel(i)).filter(|x| x.role == TerminalRole::Common).map(|x| x.name.as_str()).collect();
        if names.is_empty() {
            return self.minus.clone();
        }
        self.commons.iter().filter(|(_, l)| names.contains(&l.as_str())).map(|(t, _)| *t).collect()
    }
}

/// Which way the signal at point `role` of channel `i` of slot `c` runs: true for an output, none for no signal of a supply.
pub(super) fn is_output(doc: &Document, c: DeviceId, i: u32, role: ChannelRole) -> Option<bool> {
    use ChannelRole as R;
    if u16::try_from(i).is_ok_and(|i| crate::plc::terminals::is_relay(doc, c, i)) {
        return None;
    }
    match (wiring_of(doc, c, i)?, role) {
        (Wiring::Dq, R::Out) | (Wiring::Ao, R::Plus) => Some(true),
        (Wiring::Di, R::In) | (Wiring::Ai, R::VoltagePlus | R::CurrentPlus) | (Wiring::Iol, R::Cq | R::Comm) => Some(false),
        _ => None,
    }
}

/// The return points of what is at point `t`, the other end of a signal that runs from a channel (`output`) or to one; none
/// when it gives or takes no signal there.
fn other_end(doc: &Document, t: ConnectionPointId, output: bool) -> Option<Vec<ConnectionPointId>> {
    let x = doc.connection_points().get(&t)?;
    let c = x.device()?;
    let minus = || -> Vec<ConnectionPointId> {
        doc.connection_points_of(c).filter(|(_, y)| y.polarity == Some(Polarity::Minus) && !y.protective_earth).map(|(y, _)| y).collect()
    };
    let points = match &doc.devices().get(&c)?.device_type {
        DeviceType::Sensor(_) if !output && !supplied_at(x) => minus(),
        DeviceType::General if x.polarity.is_none() && !x.protective_earth => minus(),
        DeviceType::PlcSlot(_) if !output => {
            let (i, role) = crate::plc::channels::point_of(doc, t)?;
            is_output(doc, c, i, role).filter(|out| *out)?;
            Points::of(doc, c).returns(doc, c, i)
        }
        DeviceType::Switching(s) if output && s.operator != Operator::Manual => {
            coil_sides(doc, c).into_iter().find_map(|(a, b)| if a == t { Some(b) } else { (b == t).then_some(a) }).into_iter().collect()
        }
        DeviceType::Load(_) | DeviceType::Indicator(_) if output => match sides_of_load(doc, c).as_slice() {
            [a, b] => vec![if *a == t { *b } else { *a }],
            _ => return None,
        },
        _ => return None,
    };
    Some(points)
}

/// The ends of the signal on net `n`, but for channel `i` of slot `c` it starts at, each with its return points.
fn ends(
    doc: &Paths<'_>, n: NetKey, (c, i): (DeviceId, u32), output: bool, nets: &mut BTreeSet<NetKey>,
) -> Vec<(ConnectionPointId, Vec<ConnectionPointId>)> {
    let conn = doc.connectivity();
    let mut seen = BTreeSet::from([n]);
    let mut came_by: BTreeSet<ConnectionPointId> = BTreeSet::new();
    let (mut next, mut out) = (vec![n], Vec::new());
    while let Some(n) = next.pop() {
        nets.insert(n);
        // A net with a potential is a supply's, not a signal's.
        if !carried(doc, n).is_empty() {
            continue;
        }
        let leads = doc.leads(n);
        for t in &leads.stop {
            let own = || {
                crate::plc::channels::point_of(doc, *t).is_some_and(|(j, _)| j == i)
                    && doc.connection_points().get(t).and_then(|x| x.device()) == Some(c)
            };
            if !own()
                && let Some(points) = other_end(doc, *t, output)
            {
                out.push((*t, points));
            }
        }
        for (t, to) in &leads.cross {
            // Not back, nor from one way out of a change-over to the other.
            if came_by.contains(t) {
                continue;
            }
            for x in to {
                if let Some(m) = conn.net_of(&Node::ConnectionPoint(*x)).filter(|m| seen.len() < MAX_TRACE_NETS && seen.insert(*m)) {
                    came_by.insert(*x);
                    next.push(m);
                }
            }
        }
    }
    out
}

/// The signals of slot `c` whose ends come to different returns, and the nets read to tell; none for any other device.
pub(super) fn of_slot(doc: &Paths<'_>, c: DeviceId) -> (Vec<Signal>, BTreeSet<NetKey>) {
    let (mut out, mut nets) = (Vec::<Signal>::new(), BTreeSet::new());
    if !matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::PlcSlot(_))) || !several_returns(doc) {
        return (out, nets);
    }
    let points = Points::of(doc, c);
    // Channels share their returns: each set of points is followed once.
    let mut zeros: BTreeMap<Vec<ConnectionPointId>, BTreeSet<PotentialId>> = BTreeMap::new();
    for (t, i, role) in &points.channels {
        let Some(output) = is_output(doc, c, *i, *role) else { continue };
        let Some(n) = doc.connectivity().net_of_connection_point(*t) else { continue };
        for (other, back) in ends(doc, n, (c, *i), output, &mut nets) {
            let mut zero_of = |p: Vec<ConnectionPointId>| {
                if !zeros.contains_key(&p) {
                    let z = zero(doc, &p, &mut nets);
                    zeros.insert(p.clone(), z);
                }
                zeros.get(&p).cloned().unwrap_or_default()
            };
            let (here, there) = (zero_of(points.returns(doc, c, *i)), zero_of(back));
            let (Some(a), Some(b)) = (here.first(), there.first()) else { continue };
            if !here.is_disjoint(&there) {
                continue;
            }
            let signal = if output {
                Signal { from: *t, to: other, from_zero: *a, to_zero: *b }
            } else {
                Signal { from: other, to: *t, from_zero: *b, to_zero: *a }
            };
            if !out.contains(&signal) {
                out.push(signal);
            }
        }
    }
    (out, nets)
}

/// The returns of the project that are one, followed from a potential when it is asked for.
struct Zeros<'a, 'd> {
    doc: &'a Paths<'d>,
    /// The nets that carry each potential.
    on: BTreeMap<PotentialId, Vec<NetKey>>,
    /// Each return followed, with the first potential of those it is joined to.
    first: RefCell<BTreeMap<PotentialId, PotentialId>>,
    nets: RefCell<BTreeSet<NetKey>>,
    met: RefCell<BTreeSet<PotentialId>>,
}

impl<'a, 'd> Zeros<'a, 'd> {
    fn new(doc: &'a Paths<'d>) -> Zeros<'a, 'd> {
        let mut on: BTreeMap<PotentialId, Vec<NetKey>> = BTreeMap::new();
        for (n, _) in doc.connectivity().nets() {
            for id in carried(doc, n) {
                on.entry(id).or_default().push(n);
            }
        }
        Zeros { doc, on, first: RefCell::default(), nets: RefCell::default(), met: RefCell::default() }
    }

    /// The first of the returns and earths `p` is joined to, the same for each of them.
    fn first(&self, p: PotentialId) -> PotentialId {
        if let Some(f) = self.first.borrow().get(&p) {
            return *f;
        }
        let doc = self.doc;
        let joins = |id: &PotentialId| matches!(kind_of(doc, *id), Some(PotentialKind::Dc0V | PotentialKind::Earth | PotentialKind::Pen));
        let mut met = BTreeSet::from([p]);
        let mut next: Vec<NetKey> = self.on.get(&p).cloned().unwrap_or_default();
        let mut seen: BTreeSet<NetKey> = next.iter().copied().collect();
        while let Some(n) = next.pop() {
            let carries = carried(doc, n);
            // A line on the way is a fault of its own, and no way to another return.
            if !carries.is_empty() && !carries.iter().any(joins) {
                continue;
            }
            for id in carries.into_iter().filter(|id| joins(id)) {
                if met.insert(id) {
                    next.extend(self.on.get(&id).into_iter().flatten().filter(|m| seen.insert(**m)));
                }
            }
            let through = passes(doc, n).into_iter().chain(self.at_supplies(n));
            next.extend(through.filter(|m| seen.insert(*m)));
        }
        let f = met.first().copied().unwrap_or(p);
        self.first.borrow_mut().extend(met.iter().map(|id| (*id, f)));
        self.nets.borrow_mut().extend(seen);
        self.met.borrow_mut().extend(met);
        f
    }

    /// The nets at the other - points of the power supplies with a - on net `n`.
    fn at_supplies(&self, n: NetKey) -> Vec<NetKey> {
        let doc = self.doc;
        let conn = doc.connectivity();
        let minus = |t: &ConnectionPointId| {
            let (c, supply) = supply_output(doc, *t)?;
            let is = matches!(supply, PowerSupply::Psu(_)) && doc.connection_points().get(t)?.polarity == Some(Polarity::Minus);
            is.then_some(c)
        };
        let leads = doc.leads(n);
        let supplies: BTreeSet<DeviceId> = leads.stop.iter().filter_map(minus).collect();
        let points = supplies.into_iter().flat_map(|c| doc.connection_points_of(c)).map(|(t, _)| t);
        points.filter(|t| minus(t).is_some()).filter_map(|t| conn.net_of_connection_point(t)).collect()
    }
}

/// What the rows of [`rows`] were worked out from.
#[derive(Debug, Clone, Default)]
pub(super) struct Read {
    pub(super) nets: BTreeSet<NetKey>,
    pub(super) potentials: BTreeSet<PotentialId>,
}

/// The row of each two supplies that `signals` run between and whose returns are joined nowhere, and what was read to tell.
pub(super) fn rows<'s>(doc: &Paths<'_>, signals: impl IntoIterator<Item = &'s Signal>) -> (Vec<Check>, Read) {
    let mut signals = signals.into_iter().peekable();
    if signals.peek().is_none() {
        return Default::default();
    }
    let zeros = Zeros::new(doc);
    let mut between: BTreeMap<[PotentialId; 2], Vec<&Signal>> = BTreeMap::new();
    for s in signals {
        let mut pair = [zeros.first(s.from_zero), zeros.first(s.to_zero)];
        pair.sort_unstable();
        if pair[0] != pair[1] {
            between.entry(pair).or_default().push(s);
        }
    }
    let order = book_order(doc);
    let out = between.into_values().filter_map(|signals| row(doc, &order, signals)).collect();
    (out, Read { nets: zeros.nets.into_inner(), potentials: zeros.met.into_inner() })
}

/// The row of `signals`, all between the same two supplies.
fn row(doc: &Document, order: &HashMap<PageId, usize>, signals: Vec<&Signal>) -> Option<Check> {
    // At the channel's end, in book order.
    let channel = |s: &Signal| if crate::plc::channels::point_of(doc, s.to).is_some() { s.to } else { s.from };
    let mut placed: Vec<_> = signals.into_iter().map(|s| (connection_point_place(doc, channel(s)), s)).collect();
    placed.sort_by_key(|((page, at), s)| {
        let at = at.map_or((0, 0), |a| ((-a.y * 1000.0) as i64, (a.x * 1000.0) as i64));
        (page.and_then(|p| order.get(&p).copied()).unwrap_or(usize::MAX), at, s.from, s.to)
    });
    let ((page, at), first) = *placed.first()?;
    let name = |id: PotentialId| {
        let named = doc.settings().wiring.potentials.iter().find(|p| p.id == id).map(|p| p.name.to_string()).unwrap_or_default();
        Fill::name(About::Potential(id), named)
    };
    let point = |t: ConnectionPointId| {
        let of = doc.connection_points().get(&t).and_then(|x| x.device()).map(|c| crate::devices::tags::tag_words(doc, c)).unwrap_or_default();
        Fill::name(About::ConnectionPoint(t), format!("{of}:{}", crate::devices::merge::label_of(doc, t)))
    };
    let mut named: Vec<Sentence> =
        placed.iter().take(NAMED).map(|(_, s)| Sentence::new("{from} to {to}").with("from", point(s.from)).with("to", point(s.to))).collect();
    if placed.len() > NAMED {
        named.push(Sentence::new("and {n} more").with("n", placed.len() - NAMED));
    }
    let said = match placed.len() {
        1 => Sentence::new("{first} and {second} are not joined, so this signal between the two supplies has no way back: {signals}"),
        _ => Sentence::new("{first} and {second} are not joined, so these signals between the two supplies have no way back: {signals}"),
    };
    let beyond = placed.iter().skip(NAMED).flat_map(|(_, s)| [About::ConnectionPoint(s.from), About::ConnectionPoint(s.to)]);
    let said = said.with("first", name(first.from_zero)).with("second", name(first.to_zero)).with("signals", Fill::Saids(named));
    let beyond: Vec<About> = beyond.collect();
    let said = if beyond.is_empty() { said } else { said.also(Fill::names(beyond, "")) };
    Some(Check { kind: Kind::SignalNoReturn, page, at, object: Object::ConnectionPoint(channel(first)), said, fix: None })
}
