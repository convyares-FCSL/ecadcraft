//! Test pulses that meet, a test pulse at an input that expects another or at one that is no safety input, and an input that
//! expects one and is fed from a plain supply.
//!
//! # Semantics
//! - A pulse comes from a connection point or a PLC channel that says it **gives** one, or from a safety potential that names
//!   one, on a net with no such point ([`ecad_model::objects::test_pulse`]). An input **expects** one when it says so. Nothing
//!   is read from a tag or a label.
//! - What joins without a break is a [`Region`]: wires, cable cores, arrows, terminals with their jumper bars and fuses, and
//!   plugs with their mates. A pulse goes on from one to the next through a contact ([`contacts`]), open or closed; not
//!   from one way out of a change-over to the other, nor through a normally open and a normally closed contact of one
//!   device, which are never closed together.
//! - Two pulses are other pulses when their names differ, or the devices they come from do. Where a device is not said, or is
//!   no longer in the project, only the names are compared.
//! - Two other pulses in one region, or with only contacts between them, are one row, at the point that gives the first of them.
//!   What lies past the place they meet has no row of its own.
//! - An input that one pulse comes to, another than it expects, is a row; one that nothing comes to is not.
//! - An input that expects a pulse and has a way to a supply (a line, or either side of a DC one that is no 0 V) with no pulse
//!   on that way is a row, whatever else comes to it.
//! - A pulse that comes to the input of a PLC channel stated to be a standard one, which expects no pulse, is a row at that
//!   input, unless it meets another pulse. Of a channel that states nothing, and of any other device's point, nobody knows.
//! - A pulse is not followed through a contact onto a supply, a return or an earth, nor onto a net with a potential left out of
//!   the checks.
//!
//! This module reads the document; it changes nothing.

use std::collections::VecDeque;

use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::plc::ChannelSafety;
use ecad_model::objects::test_pulse::{PulseUse, TestPulse};
use ecad_model::{DeviceType, PotentialId, connectivity};

use super::places::connection_point_place;
use super::signals::{carried, is_output, kind_of};
use super::*;
use crate::circuits::paths::Paths;
use crate::circuits::trace::{Step, step};
use crate::devices::poles::{Pole, Use};
use crate::wires::pulses::said;

/// Most nets one pulse is followed through.
const MAX_NETS: usize = 256;

/// Where a pulse comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Point(ConnectionPointId),
    /// A safety potential, by a point of the net that carries it.
    Potential(PotentialId, ConnectionPointId),
}

impl Source {
    fn point(self) -> ConnectionPointId {
        match self {
            Source::Point(t) | Source::Potential(_, t) => t,
        }
    }
}

/// How a point was come to from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Bar,
    Other,
}

/// The contact a region was entered through.
struct Via {
    /// The region it leads from, and its point there.
    region: usize,
    out: ConnectionPointId,
    device: DeviceId,
    /// Which of the device's contacts.
    contact: usize,
    kind: Option<PoleKind>,
}

/// The points joined without a break, from the one it was entered at.
struct Region {
    entry: ConnectionPointId,
    via: Option<Via>,
    /// Each point with the one it was come to from.
    reached: BTreeMap<ConnectionPointId, (ConnectionPointId, By)>,
    /// The pulses on it.
    pulses: Vec<(TestPulse, Source)>,
    /// The supply that feeds it, where no pulse is on it. Nothing is followed past one.
    fed_from: Option<PotentialId>,
}

/// A pulse with its device left out when that is no longer in the project.
fn known(doc: &Document, p: TestPulse) -> TestPulse {
    TestPulse { from: p.from.filter(|d| doc.devices().contains_key(d)), ..p }
}

/// The contacts of device `c` that a pulse goes on through: the poles of a breaker, an RCD and an overload relay are none.
pub(super) fn contacts(doc: &Paths<'_>, c: DeviceId) -> Vec<Pole> {
    let protects = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Protection(_)));
    let is_contact = |p: &&Pole| p.used == Use::Contact || p.used == Use::Main && !protects;
    // None of those drawn on a page whose type has checks off.
    let on_a_list = |p: &&Pole| {
        let page = p.drawn_by.and_then(|r| doc.representations().get(&r)).map(|r| r.page);
        page.is_none_or(|page| ecad_model::document::sheet::page_checks(doc, page))
    };
    doc.poles(c).iter().filter(is_contact).filter(on_a_list).cloned().collect()
}

/// Whether `a` and `b` are certainly two pulses.
fn differ(a: &TestPulse, b: &TestPulse) -> bool {
    a.name != b.name || matches!((a.from, b.from), (Some(x), Some(y)) if x != y)
}

/// The rows of the pulses device `c` gives and expects, and the nets they were followed through.
pub(super) fn of_device(doc: &Paths<'_>, c: DeviceId) -> (Vec<Check>, BTreeSet<NetKey>) {
    let (mut rows, mut nets) = (Vec::new(), BTreeSet::new());
    for (pulse, pulse_use, at) in said(doc, c) {
        let Some(at) = at else { continue };
        let pulse = known(doc, pulse);
        let walk = Walk::from(doc, at, (pulse_use == PulseUse::Gives).then_some(&pulse));
        match pulse_use {
            PulseUse::Gives => {
                rows.extend(walk.met(at, &pulse));
                rows.extend(walk.at_standard_inputs(at, &pulse));
            }
            PulseUse::Expects => {
                rows.extend(walk.wrong_at(at, &pulse));
                rows.extend(walk.fed_with_none(at, &pulse));
            }
        }
        nets.extend(walk.nets);
    }
    (rows, nets)
}

/// The regions a pulse comes to from one point, those with the fewest contacts between first.
struct Walk<'a, 'd> {
    doc: &'a Paths<'d>,
    regions: Vec<Region>,
    nets: BTreeSet<NetKey>,
    /// It stopped at its bound, so something may lie beyond.
    bounded: bool,
    contacts: BTreeMap<DeviceId, Vec<Pole>>,
    slots: BTreeMap<DeviceId, Vec<(ConnectionPointId, TestPulse)>>,
}

impl<'a, 'd> Walk<'a, 'd> {
    /// Follow from point `start`: outwards with the pulse it gives, or back from an input to the pulses that come to it.
    fn from(doc: &'a Paths<'d>, start: ConnectionPointId, gives: Option<&TestPulse>) -> Self {
        let mut walk = Walk { doc, regions: Vec::new(), nets: BTreeSet::new(), bounded: false, contacts: BTreeMap::new(), slots: BTreeMap::new() };
        let mut seen = BTreeSet::new();
        let mut next: VecDeque<(ConnectionPointId, Option<Via>)> = [(start, None)].into();
        while let Some((entry, via)) = next.pop_front() {
            if seen.contains(&entry) {
                continue;
            }
            if walk.nets.len() >= MAX_NETS {
                walk.bounded = true;
                break;
            }
            let (reached, nets) = walk.joined(entry);
            seen.extend(reached.keys().copied());
            walk.nets.extend(&nets);
            let conn = doc.connectivity();
            let left_out = nets.iter().filter_map(|n| conn.net(*n)).any(|n| choice::carries_left_out(doc, n));
            let supply = nets.iter().any(|n| carries_supply(doc, *n));
            let first = via.is_none();
            if left_out {
                continue;
            }
            let pulses = walk.pulses_on(&reached, &nets);
            let fed_from = if pulses.is_empty() { nets.iter().find_map(|n| fed_from(doc, *n)) } else { None };
            if supply && !first {
                if fed_from.is_some() {
                    walk.regions.push(Region { entry, via, reached: BTreeMap::new(), pulses: Vec::new(), fed_from });
                }
                continue;
            }
            // An output joined straight to the input may be the wrong one: what comes by its contacts tells.
            let on = pulses.is_empty() || first && gives.is_none_or(|own| pulses.iter().all(|(p, _)| !differ(p, own)));
            walk.regions.push(Region { entry, via, reached, pulses, fed_from });
            if on && !supply {
                next.extend(walk.ways_out(walk.regions.len() - 1));
            }
        }
        walk
    }

    /// What is joined to point `entry` without a break, and the nets it is on.
    fn joined(&self, entry: ConnectionPointId) -> (BTreeMap<ConnectionPointId, (ConnectionPointId, By)>, BTreeSet<NetKey>) {
        let conn = self.doc.connectivity();
        let mut reached = BTreeMap::from([(entry, (entry, By::Other))]);
        let mut nets = BTreeSet::new();
        let mut whole: Vec<(NetKey, ConnectionPointId)> = Vec::new();
        let mut next = VecDeque::from([entry]);
        loop {
            while let Some(t) = next.pop_front() {
                if let Some(n) = conn.net_of_connection_point(t).filter(|n| nets.insert(*n)) {
                    whole.push((n, t));
                }
                for (x, by) in self.beside(t) {
                    reached.entry(x).or_insert_with(|| {
                        next.push_back(x);
                        (t, by)
                    });
                }
            }
            // A net is one conductor, whatever drew it.
            let Some((n, t)) = whole.pop() else { break };
            for x in conn.net(n).into_iter().flat_map(|n| &n.connection_points) {
                reached.entry(*x).or_insert_with(|| {
                    next.push_back(*x);
                    (t, By::Other)
                });
            }
        }
        (reached, nets)
    }

    /// The points joined straight to `t`.
    fn beside(&self, t: ConnectionPointId) -> Vec<(ConnectionPointId, By)> {
        let doc = self.doc;
        let mut to: Vec<ConnectionPointId> = doc.ends_at(t).into_iter().filter_map(|(w, _)| doc.wires().get(&w)).flat_map(|w| w.ends).collect();
        to.extend(doc.named_points(t).into_iter().flatten());
        to.extend(connectivity::bridged(doc, t));
        let mut bars: Vec<ConnectionPointId> = Vec::new();
        let device = doc.connection_points().get(&t).and_then(|x| x.device());
        match device.and_then(|c| Some((c, &doc.devices().get(&c)?.device_type))) {
            Some((c, DeviceType::TerminalStrip(_))) => {
                if let Some(strip) = doc.strip(c) {
                    let fuse = strip.fuses.get(&t).and_then(|(position, _)| strip.positions.get(position));
                    to.extend(fuse.into_iter().flatten().map(|(x, _)| *x));
                    to.extend(strip.levels.get(&t).into_iter().flat_map(|l| l.iter().copied()));
                    bars.extend(strip.on.get(&t).into_iter().flatten().filter_map(|i| strip.bars.get(*i)).flatten());
                }
            }
            Some((_, DeviceType::Connector(_))) => {
                if let Step::Cross(mates) = step(doc, t) {
                    to.extend(mates);
                }
            }
            _ => {}
        }
        to.into_iter().map(|x| (x, By::Other)).chain(bars.into_iter().map(|x| (x, By::Bar))).collect()
    }

    /// The pulses the points `reached` give, and those of the safety potentials on the `nets` where none is given.
    fn pulses_on(&mut self, reached: &BTreeMap<ConnectionPointId, (ConnectionPointId, By)>, nets: &BTreeSet<NetKey>) -> Vec<(TestPulse, Source)> {
        let doc = self.doc;
        let conn = doc.connectivity();
        let mut out = Vec::new();
        let mut given_on = BTreeSet::new();
        for t in reached.keys() {
            if let Some(p) = self.given_at(*t) {
                given_on.extend(conn.net_of_connection_point(*t));
                out.push((known(doc, p), Source::Point(*t)));
            }
        }
        for net in nets.difference(&given_on).filter_map(|n| conn.net(*n)) {
            let Some(id) = wiring::net_potential(doc, net).id else { continue };
            let Some(p) = doc.settings().wiring.by_id(id).and_then(|p| p.test_pulse.clone()) else { continue };
            out.extend(net.connection_points.first().map(|t| (known(doc, p), Source::Potential(id, *t))));
        }
        out
    }

    /// The pulse point `t` gives, its own or its channel's.
    fn given_at(&mut self, t: ConnectionPointId) -> Option<TestPulse> {
        let doc = self.doc;
        let x = doc.connection_points().get(&t)?;
        let c = x.device()?;
        if let Some(p) = &x.test_pulse {
            return (p.pulse_use == PulseUse::Gives).then(|| p.pulse(c));
        }
        if !matches!(doc.devices().get(&c)?.device_type, DeviceType::PlcSlot(_)) {
            return None;
        }
        let gives = self
            .slots
            .entry(c)
            .or_insert_with(|| said(doc, c).into_iter().filter(|(_, u, _)| *u == PulseUse::Gives).filter_map(|(p, _, t)| Some((t?, p))).collect());
        gives.iter().find(|(at, _)| *at == t).map(|(_, p)| p.clone())
    }

    /// The contacts that lead out of region `i`, each with the point past it.
    fn ways_out(&mut self, i: usize) -> Vec<(ConnectionPointId, Option<Via>)> {
        let doc = self.doc;
        let Some(region) = self.regions.get(i) else { return Vec::new() };
        let mut out = Vec::new();
        for t in region.reached.keys() {
            let Some(device) = doc.connection_points().get(t).and_then(|x| x.device()) else { continue };
            let of = self.contacts.entry(device).or_insert_with(|| contacts(doc, device));
            for (contact, x) in of.iter().enumerate().filter(|(_, x)| x.points().any(|p| p == *t)) {
                let mut before =
                    std::iter::successors(region.via.as_ref(), |v| self.regions.get(v.region)?.via.as_ref()).filter(|v| v.device == device);
                if before.any(|v| v.contact == contact || never_together(v.kind, x.kind)) {
                    continue;
                }
                let past = if *t == x.a { x.others.as_slice() } else { std::slice::from_ref(&x.a) };
                out.extend(past.iter().map(|to| (*to, Some(Via { region: i, out: *t, device, contact, kind: x.kind }))));
            }
        }
        out
    }

    /// The contacts between the start and region `i`, the first of them first.
    fn contacts_to(&self, i: usize) -> Vec<(usize, &Via)> {
        let via = |i: usize| self.regions.get(i)?.via.as_ref().map(|v| (i, v));
        let mut all: Vec<(usize, &Via)> = std::iter::successors(via(i), |(_, v)| via(v.region)).collect();
        all.reverse();
        all
    }

    /// Contacts in words, `-S1:11-12, -S2:21-22`, each by its points in its symbol's order.
    fn contact_words(&self, contacts: &[(usize, &Via)]) -> Fill {
        let ends = contacts.iter().filter_map(|(i, v)| {
            let (a, b) = (v.out, self.regions.get(*i)?.entry);
            let common = self.contacts.get(&v.device)?.get(v.contact)?.a;
            Some(if common == b { (b, a) } else { (a, b) })
        });
        let ends: Vec<(ConnectionPointId, ConnectionPointId)> = ends.collect();
        let words = |(a, b): &(ConnectionPointId, ConnectionPointId)| {
            format!("{}-{}", wires::words::point_words(self.doc, *a), crate::devices::merge::label_of(self.doc, *b))
        };
        let text = ends.iter().map(words).collect::<Vec<_>>().join(", ");
        Fill::names(ends.iter().flat_map(|(a, b)| [About::ConnectionPoint(*a), About::ConnectionPoint(*b)]), text)
    }

    /// The rows of the pulse `own`, given at `at`, with each other pulse it meets. Of two outputs with one pulse in the region
    /// the first has them, and of two pulses that meet the first.
    fn met(&self, at: ConnectionPointId, own: &TestPulse) -> Vec<Check> {
        let Some(first) = self.regions.first() else { return Vec::new() };
        if first.pulses.iter().any(|(p, s)| !differ(p, own) && matches!(s, Source::Point(t) if *t < at)) {
            return Vec::new();
        }
        let mut told: Vec<&TestPulse> = Vec::new();
        let mut out = Vec::new();
        for (i, region) in self.regions.iter().enumerate() {
            for (p, source) in region.pulses.iter().filter(|(p, _)| differ(p, own)) {
                if told.iter().any(|x| !differ(x, p)) {
                    continue;
                }
                told.push(p);
                // The other output has the row; a potential has none of its own.
                if !matches!(source, Source::Point(_)) || own < p {
                    out.push(self.met_row((own, Source::Point(at)), (p, *source), i));
                }
            }
        }
        out
    }

    fn met_row(&self, (own, at): (&TestPulse, Source), (other, source): (&TestPulse, Source), i: usize) -> Check {
        let between = self.contacts_to(i);
        let words = |p: &TestPulse, s: Source| from_words(self.doc, p, s);
        // As many contacts on each side: where the two meet is in the region between.
        let (said, place) = if between.len() % 2 == 1 {
            let said = Sentence::new("Two test pulses are joined through {contacts}: {first} and {second}");
            (said, between.get(between.len() / 2).map_or(at.point(), |(_, v)| v.out))
        } else {
            let middle = between.len() / 2;
            let region = middle.checked_sub(1).and_then(|m| between.get(m)).map_or(0, |(i, _)| *i);
            let to = between.get(middle).map_or(source.point(), |(_, v)| v.out);
            let (by, p, q) = self.place(region, to);
            let through = !between.is_empty();
            let said = match (by, q) {
                (By::Bar, Some(_)) if through => {
                    Sentence::new("Two test pulses are joined by a jumper bar, {p} to {q}: {first} and {second}, through {contacts}")
                }
                (By::Bar, Some(_)) => Sentence::new("Two test pulses are joined by a jumper bar, {p} to {q}: {first} and {second}"),
                (_, Some(_)) if through => Sentence::new("Two test pulses are joined between {p} and {q}: {first} and {second}, through {contacts}"),
                (_, Some(_)) => Sentence::new("Two test pulses are joined between {p} and {q}: {first} and {second}"),
                (_, None) if through => Sentence::new("Two test pulses are joined at {p}: {first} and {second}, through {contacts}"),
                (_, None) => Sentence::new("Two test pulses are joined at {p}: {first} and {second}"),
            };
            let point = |t| Fill::own(wires::words::point_words(self.doc, t));
            let said = said.with("p", point(p));
            (if let Some(q) = q { said.with("q", point(q)) } else { said }, p)
        };
        let said = said.with("first", words(own, at)).with("second", words(other, source));
        let said = if between.is_empty() { said } else { said.with("contacts", self.contact_words(&between)) };
        let (page, at_place) = connection_point_place(self.doc, place);
        Check { kind: Kind::PulsesJoined, page, at: at_place, object: Object::ConnectionPoint(at.point()), said, fix: None }
    }

    /// What joins the entry of region `i` to point `to` of it: the jumper bar on the way, else the middle of the way, which is
    /// one point or the two beside it.
    fn place(&self, i: usize, to: ConnectionPointId) -> (By, ConnectionPointId, Option<ConnectionPointId>) {
        let Some(region) = self.regions.get(i) else { return (By::Other, to, None) };
        // From `to` back to the entry, by device points; a terminal's clamps are one place.
        let mut way: Vec<(ConnectionPointId, By)> = Vec::new();
        let mut words = String::new();
        let mut by = By::Other;
        let mut at = to;
        loop {
            let is_device = self.doc.connection_points().get(&at).is_some_and(|x| x.device().is_some());
            let here = wires::words::point_words(self.doc, at);
            if is_device && here != words {
                way.push((at, by));
                by = By::Other;
                words = here;
            }
            let Some((from, how)) = region.reached.get(&at).filter(|(from, _)| *from != at) else { break };
            if *how == By::Bar {
                by = By::Bar;
            }
            at = *from;
        }
        way.reverse();
        // Each now holds how it is joined to the one after it.
        if let Some(b) = way.iter().zip(way.iter().skip(1)).find_map(|(a, b)| (a.1 == By::Bar).then_some((a.0, b.0))) {
            return (By::Bar, b.0, Some(b.1));
        }
        let middle = way.len() / 2;
        let point = |i: usize| way.get(i).map(|(t, _)| *t);
        match (way.len() % 2, middle.checked_sub(1).and_then(point), point(middle)) {
            (0, Some(p), Some(q)) => (By::Other, p, Some(q)),
            (_, _, p) => (By::Other, p.unwrap_or(to), None),
        }
    }

    /// The row of the input at `at` that expects `expected`, when the one pulse that comes to it is another.
    fn wrong_at(&self, at: ConnectionPointId, expected: &TestPulse) -> Option<Check> {
        let came = || self.regions.iter().enumerate().flat_map(|(i, r)| r.pulses.iter().map(move |(p, s)| (i, p, *s)));
        let (i, got, source) = came().next()?;
        // Of several, where they meet has the row.
        if self.bounded || !differ(got, expected) || came().any(|(_, p, _)| differ(p, got)) {
            return None;
        }
        let mut between = self.contacts_to(i);
        between.reverse();
        let said = if between.is_empty() {
            Sentence::new("{input} expects {expected} and gets {got}")
        } else {
            Sentence::new("{input} expects {expected} and gets {got}, through {contacts}").with("contacts", self.contact_words(&between))
        };
        let said = said
            .with("input", Fill::own(wires::words::point_words(self.doc, at)))
            .with("expected", pulse_words(self.doc, expected))
            .with("got", from_words(self.doc, got, source));
        let (page, place) = connection_point_place(self.doc, at);
        Some(Check { kind: Kind::PulseUnexpected, page, at: place, object: Object::ConnectionPoint(at), said, fix: None })
    }

    /// The row of the input at `at` that expects `expected`, when a supply comes to it with no pulse on the way.
    fn fed_with_none(&self, at: ConnectionPointId, expected: &TestPulse) -> Option<Check> {
        let (i, supply) = self.regions.iter().enumerate().find_map(|(i, r)| Some((i, r.fed_from?)))?;
        let mut between = self.contacts_to(i);
        between.reverse();
        let said = if between.is_empty() {
            Sentence::new("{input} expects {expected} and is fed from {potential} with no test pulse")
        } else {
            Sentence::new("{input} expects {expected} and is fed from {potential} with no test pulse, through {contacts}")
                .with("contacts", self.contact_words(&between))
        };
        let name = self.doc.settings().wiring.by_id(supply).map(|p| p.name.to_string()).unwrap_or_default();
        let said = said
            .with("input", Fill::own(wires::words::point_words(self.doc, at)))
            .with("expected", pulse_words(self.doc, expected))
            .with("potential", Fill::name(About::Potential(supply), name));
        let (page, place) = connection_point_place(self.doc, at);
        Some(Check { kind: Kind::PulseMissing, page, at: place, object: Object::ConnectionPoint(at), said, fix: None })
    }

    /// The rows of the standard inputs that the pulse `own`, given at `at`, comes to. Of two outputs with one pulse in the
    /// region the first has them; where it meets another pulse, that row says it.
    fn at_standard_inputs(&self, at: ConnectionPointId, own: &TestPulse) -> Vec<Check> {
        let Some(first) = self.regions.first() else { return Vec::new() };
        if first.pulses.iter().any(|(_, s)| matches!(s, Source::Point(t) if *t < at))
            || self.regions.iter().flat_map(|r| &r.pulses).any(|(p, _)| differ(p, own))
        {
            return Vec::new();
        }
        let mut told = BTreeSet::new();
        let mut out = Vec::new();
        for (i, region) in self.regions.iter().enumerate() {
            for t in region.reached.keys() {
                if standard_input(self.doc, *t).is_some_and(|channel| told.insert(channel)) {
                    out.push(self.standard_row(*t, (own, Source::Point(at)), i));
                }
            }
        }
        out
    }

    fn standard_row(&self, input: ConnectionPointId, (own, source): (&TestPulse, Source), i: usize) -> Check {
        let between = self.contacts_to(i);
        let said = if between.is_empty() {
            Sentence::new("{input} is a standard input and gets {got}")
        } else {
            Sentence::new("{input} is a standard input and gets {got}, through {contacts}").with("contacts", self.contact_words(&between))
        };
        let said = said.with("input", Fill::own(wires::words::point_words(self.doc, input))).with("got", from_words(self.doc, own, source));
        let (page, place) = connection_point_place(self.doc, input);
        Check { kind: Kind::PulseAtStandardInput, page, at: place, object: Object::ConnectionPoint(input), said, fix: None }
    }
}

/// The slot and channel point `t` is the input of, when that channel is stated to be a standard one and says nothing of a pulse.
fn standard_input(doc: &Document, t: ConnectionPointId) -> Option<(DeviceId, u32)> {
    let x = doc.connection_points().get(&t)?;
    let c = x.device()?;
    let slot = crate::plc::edit::slot_of(doc, c)?;
    let (i, role) = crate::plc::channels::point_of(doc, t)?;
    let says = x.test_pulse.is_some() || slot.channel(i).is_some_and(|ch| ch.test_pulse.is_some());
    let rated = crate::plc::signals::safety_of(doc, c).is_rated();
    let is_one = !says && slot.safety_of(i, rated) == Some(ChannelSafety::Standard) && is_output(doc, c, i, role) == Some(false);
    is_one.then_some((c, i))
}

/// Whether contacts of kinds `a` and `b` of one device are never closed together.
fn never_together(a: Option<PoleKind>, b: Option<PoleKind>) -> bool {
    matches!((a, b), (Some(PoleKind::No), Some(PoleKind::Nc)) | (Some(PoleKind::Nc), Some(PoleKind::No)))
}

/// Whether net `n` carries a supply, a return or an earth.
fn carries_supply(doc: &Document, n: NetKey) -> bool {
    use PotentialKind as K;
    let kinds = carried(doc, n).into_iter().filter_map(|id| kind_of(doc, id));
    kinds.into_iter().any(|k| !matches!(k, K::Control | K::Signal | K::Safety))
}

/// The supply that feeds net `n`: a line, or either side of a DC supply that is no 0 V. None where a return or an earth is on it too.
fn fed_from(doc: &Document, n: NetKey) -> Option<PotentialId> {
    use PotentialKind as K;
    let on: Vec<(PotentialId, K)> = carried(doc, n).into_iter().filter_map(|id| Some((id, kind_of(doc, id)?))).collect();
    if on.iter().any(|(_, k)| k.goes_back() || k.is_earth()) {
        return None;
    }
    on.into_iter().find(|(_, k)| matches!(k, K::Phase | K::DcPlus | K::DcMinus)).map(|(id, _)| id)
}

/// A pulse and the device it is of: `T1 of -K3`.
fn pulse_words(doc: &Document, p: &TestPulse) -> Sentence {
    match p.from {
        Some(d) => {
            let device = Fill::name(About::Device(d), crate::devices::tags::tag_words(doc, d));
            Sentence::new("{pulse} of {device}").with("pulse", p.name.to_string()).with("device", device)
        }
        None => Sentence::subject(p.name.to_string()),
    }
}

/// A pulse and where it comes from: `T1 from -K3:S11`.
fn from_words(doc: &Document, p: &TestPulse, source: Source) -> Sentence {
    match source {
        Source::Point(t) => Sentence::new("{pulse} from {point}")
            .with("pulse", p.name.to_string())
            .with("point", Fill::name(About::ConnectionPoint(t), wires::words::point_words(doc, t))),
        Source::Potential(id, _) => {
            let name = doc.settings().wiring.by_id(id).map(|p| p.name.to_string()).unwrap_or_default();
            Sentence::new("{pulse} from potential {potential}")
                .with("pulse", p.name.to_string())
                .with("potential", Fill::name(About::Potential(id), name))
        }
    }
}
