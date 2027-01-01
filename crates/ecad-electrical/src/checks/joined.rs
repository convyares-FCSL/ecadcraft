//! Two potentials joined on a terminal strip: by a jumper bar, by a wire bridge, or by a terminal that joins its levels
//! inside.
//!
//! # Semantics
//! - A net is taken apart at its strips ([`Parts`]): its wires, arrows and plain terminals make parts, and the bars,
//!   bridges and joined levels put them together again, one by one. The one that puts two potentials together has the
//!   row, so a row names the place to change, and one bar has one row. Bars that meet are one conductor, so one row.
//! - What a potential is comes from the potentials table (its kind, else a supply typed), never from its name.
//!   - A line with a return or an earth: a **short circuit**.
//!   - Two lines ([`lines`]): a short circuit, unless the circuit or the table shows they may be one supply: both are
//!     DC of one voltage, both come from one line through fuses, breakers or contacts, or each is behind a
//!     contactor of its own (a reversing starter's motor side). Those are **to check**.
//!   - A potential with no kind and no supply, with any other: to check.
//!   - A neutral with an earth: a row, but at the project's one neutral and earth bond ([`Bonds`]).
//!   - Neutrals and returns with each other, or a return with an earth: said by the net's own note, not here.
//! - A potential left out of the checks is read as not named: what joins it to another has no row, and what joins two
//!   others through it still has.
//! - A bar straight across a pole of a device is that device's row ([`super::miswired`]), not one here.

use crate::circuits::paths::Paths;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind};
use ecad_model::naming::id::PotentialId;
use ecad_model::{DeviceType, connectivity};

use super::miswired::{self, net_of, on_twice};
use super::nets::names_in_order;
use super::places::connection_point_place;
use super::*;
use crate::circuits::load_tree::fed_at;
use crate::circuits::trace::{MAX_TRACE_NETS, Step, step};
use crate::devices::poles::Poles;
use crate::terminal_strips::{bridge_of, strip_of_connection_point, terminal_blocks};

/// What joins terminals on a strip.
#[derive(Clone, Copy, PartialEq)]
enum By {
    /// The terminal itself: levels joined inside it.
    Inside,
    Bridge,
    Bar,
}

/// How serious two potentials on one conductor are.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Verdict {
    /// The same, or returns and earths.
    Fine,
    /// A neutral with an earth.
    Bond,
    /// A pole of a device is bypassed: that device's row says it.
    Said,
    ToCheck,
    Short,
}

/// What a net's strips join.
#[derive(Default)]
pub(super) struct Joined {
    pub(super) rows: Vec<Check>,
    /// The nets read to tell, besides the net itself.
    pub(super) nets: BTreeSet<NetKey>,
    /// The potentials of each part that has two or more with nothing joined on a strip.
    pub(super) apart: Vec<BTreeSet<PotentialId>>,
    /// Whether another row says it already.
    pub(super) said: bool,
    /// Whether a strip joins a line to a return or an earth.
    pub(super) shorts_a_line: bool,
    /// Whether a strip joins neutral to earth, at the marked bond or not.
    pub(super) bonds: bool,
    /// Whether one of those is the marked bond.
    pub(super) at_bond: bool,
}

/// The project's one neutral and earth bond, as the rows about neutral on earth speak of it.
pub(super) struct Bonds<'a> {
    doc: &'a Document,
    marked: Option<ConnectionPointId>,
    /// The mark is used up by another place of the net asked about.
    elsewhere: bool,
}

impl<'a> Bonds<'a> {
    pub(super) fn of(doc: &'a Document) -> Bonds<'a> {
        Bonds { doc, marked: doc.settings().wiring.bond(doc), elsewhere: false }
    }

    /// The same, of a net that has the marked bond at another place than the ones asked about.
    pub(super) fn elsewhere(self) -> Bonds<'a> {
        Bonds { elsewhere: true, ..self }
    }

    /// Whether the marked point is one of `points` (a terminal's sides are one point).
    pub(super) fn at(&self, points: &[ConnectionPointId]) -> bool {
        !self.elsewhere && self.marked.is_some_and(|b| super::nets::one_point(self.doc, b).iter().any(|t| points.contains(t)))
    }

    /// `first`, what neutral and earth joined at a place says, or `second` when the project's bond is at another.
    pub(super) fn said(&self, first: Sentence, second: Sentence) -> Sentence {
        match self.marked {
            None => first,
            Some(b) => second.with("bond", Fill::name(About::ConnectionPoint(b), wires::words::point_words(self.doc, b))),
        }
    }
}

/// Whether `potentials` have a neutral and an earth.
pub(super) fn neutral_and_earth<'a>(potentials: impl IntoIterator<Item = &'a PotentialDef>) -> bool {
    let kinds: BTreeSet<PotentialKind> = potentials.into_iter().filter_map(|p| p.kind).collect();
    kinds.contains(&PotentialKind::Neutral) && kinds.iter().any(|k| k.is_earth())
}

/// A net's connection points in parts, each with the potentials its wires and arrows name.
struct Parts {
    of: BTreeMap<ConnectionPointId, usize>,
    potentials: Vec<BTreeSet<PotentialId>>,
}

impl Parts {
    /// The parts of `net` with nothing joined on its strips.
    fn new(doc: &Document, net: &NetData) -> Parts {
        let w = &doc.settings().wiring;
        let mut parts = Parts { of: BTreeMap::new(), potentials: Vec::new() };
        for start in &net.connection_points {
            if parts.of.contains_key(start) {
                continue;
            }
            let part = parts.potentials.len();
            let mut named = BTreeSet::new();
            let mut next = vec![*start];
            while let Some(t) = next.pop() {
                if parts.of.insert(t, part).is_some() {
                    continue;
                }
                for (id, _) in doc.ends_at(t) {
                    if let Some(wire) = doc.wires().get(&id).filter(|_| bridge_of(doc, id).is_none()) {
                        named.extend(wire.potential.filter(|p| w.by_id(*p).is_some_and(|p| p.checked)));
                        next.extend(wire.ends);
                    }
                }
                if let Some(key) = doc.connection_points().get(&t).and_then(|x| x.owner.aid()).and_then(|a| crate::continuations::name_of(doc, a)) {
                    named.extend(w.potential(&key).filter(|p| p.checked).map(|p| p.id));
                }
                next.extend(doc.named_points(t).into_iter().flatten());
                next.extend(connectivity::bridged(doc, t).into_iter().filter(|x| !other_level(doc, t, *x)));
                next.retain(|x| !parts.of.contains_key(x) && net.connection_points.contains(x));
            }
            parts.potentials.push(named);
        }
        parts
    }

    fn put_together(&mut self, parts: &BTreeSet<usize>) {
        let Some(first) = parts.first().copied() else { return };
        let all = parts.iter().filter_map(|p| self.potentials.get(*p)).flatten().copied().collect();
        if let Some(p) = self.potentials.get_mut(first) {
            *p = all;
        }
        for p in self.of.values_mut().filter(|p| parts.contains(p)) {
            *p = first;
        }
    }

    fn points(&self, part: usize) -> Vec<ConnectionPointId> {
        self.of.iter().filter(|(_, p)| **p == part).map(|(t, _)| *t).collect()
    }
}

/// Whether `a` and `b` are on two levels of a strip's terminal.
fn other_level(doc: &Document, a: ConnectionPointId, b: ConnectionPointId) -> bool {
    strip_of_connection_point(doc, a).is_some() && terminal_blocks::level_of(doc, a).0 != terminal_blocks::level_of(doc, b).0
}

/// What joins terminals of `net` on its strips: joined levels first, then wire bridges, then jumper bars.
fn joins(doc: &Document, net: &NetData) -> Vec<(By, DeviceId, Vec<ConnectionPointId>)> {
    let mut out = Vec::new();
    let mut levels: BTreeSet<Vec<ConnectionPointId>> = BTreeSet::new();
    let mut strips = BTreeSet::new();
    for t in &net.connection_points {
        let Some(strip) = strip_of_connection_point(doc, *t) else { continue };
        strips.insert(strip);
        let mut inside = connectivity::bridged(doc, *t);
        if inside.iter().any(|x| other_level(doc, *t, *x)) {
            inside.push(*t);
            inside.sort();
            if levels.insert(inside.clone()) {
                out.push((By::Inside, strip, inside));
            }
        }
    }
    out.extend(net.wires.iter().filter_map(|w| Some((By::Bridge, bridge_of(doc, *w)?, doc.wires().get(w)?.ends.to_vec()))));
    for (strip, d) in strips.iter().filter_map(|c| Some((*c, doc.devices().get(c)?))) {
        let bars = connectivity::jumper_bars::joined(doc, strip, d);
        out.extend(bars.into_iter().filter(|b| b.first().is_some_and(|t| net.connection_points.contains(t))).map(|b| (By::Bar, strip, b)));
    }
    out
}

/// The rows of net `id` for what its strips join, and what the net's own rows need to know.
pub(super) fn joined_on_strips(doc: &Document, id: NetKey, net: &NetData) -> Joined {
    let mut out = Joined::default();
    let mut parts = Parts::new(doc, net);
    let bonds = Bonds::of(doc);
    out.apart = parts.potentials.iter().filter(|p| p.len() > 1).cloned().collect();
    for (by, strip, points) in joins(doc, net) {
        let met: BTreeSet<usize> = points.iter().filter_map(|t| parts.of.get(t).copied()).collect();
        let mut worst = Verdict::Fine;
        for (i, a) in met.iter().enumerate() {
            for b in met.iter().skip(i + 1) {
                worst = worst.max(between(doc, id, net, &parts, (*a, *b), &mut out));
            }
        }
        let bond = worst == Verdict::Bond;
        out.bonds |= bond;
        if bond && bonds.at(&points) {
            out.at_bond = true;
        } else if bond || worst >= Verdict::ToCheck {
            out.rows.extend(row(doc, by, strip, &points, &parts, worst, &bonds));
        }
        out.said |= worst == Verdict::Said;
        // What a bar joins wrongly stays apart, so that a second bar over the same terminals has its row too. A
        // terminal's own levels can't be taken apart.
        if worst == Verdict::Fine || by == By::Inside {
            parts.put_together(&met);
        }
    }
    out
}

/// What joining parts `a` and `b` of net `id` is: the worst of their potentials, two by two.
fn between(doc: &Document, id: NetKey, net: &NetData, parts: &Parts, (a, b): (usize, usize), out: &mut Joined) -> Verdict {
    let (Some(pa), Some(pb)) = (parts.potentials.get(a), parts.potentials.get(b)) else { return Verdict::Fine };
    let w = &doc.settings().wiring;
    let mut worst = Verdict::Fine;
    // One both have joins nothing new.
    for x in pa.difference(pb).filter_map(|p| w.by_id(*p)) {
        for y in pb.difference(pa).filter_map(|p| w.by_id(*p)) {
            let v = match (joins_as(x), joins_as(y)) {
                (Some(Joins::Line), Some(Joins::Line)) => lines(doc, id, net, (x, &parts.points(a)), (y, &parts.points(b)), &mut out.nets),
                (Some(Joins::Line), Some(_)) | (Some(_), Some(Joins::Line)) => {
                    out.shorts_a_line = true;
                    Verdict::Short
                }
                (Some(Joins::Neutral), Some(Joins::Earth)) | (Some(Joins::Earth), Some(Joins::Neutral)) => Verdict::Bond,
                (Some(_), Some(_)) => Verdict::Fine,
                (None, _) | (_, None) => Verdict::ToCheck,
            };
            worst = worst.max(v);
        }
    }
    worst
}

/// What a potential is where another joins it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Joins {
    /// One that feeds.
    Line,
    Neutral,
    Dc0V,
    Earth,
}

/// What potential `p` is where another joins it: by its kind, or a line when it has none and a supply is typed. `None` when
/// that is not known, and for a signal, which may be at any voltage.
fn joins_as(p: &PotentialDef) -> Option<Joins> {
    match p.kind {
        Some(PotentialKind::Neutral) => Some(Joins::Neutral),
        Some(PotentialKind::Dc0V) => Some(Joins::Dc0V),
        Some(PotentialKind::Earth | PotentialKind::Pen) => Some(Joins::Earth),
        Some(PotentialKind::Signal) => None,
        Some(PotentialKind::Phase | PotentialKind::DcPlus | PotentialKind::DcMinus | PotentialKind::Control | PotentialKind::Safety) => {
            Some(Joins::Line)
        }
        Some(PotentialKind::Custom) | None => p.supply.is_some().then_some(Joins::Line),
    }
}

/// What joining two lines of net `id` is, each given with the points of its part.
fn lines(
    doc: &Document, id: NetKey, net: &NetData, a: (&PotentialDef, &[ConnectionPointId]), b: (&PotentialDef, &[ConnectionPointId]),
    nets: &mut BTreeSet<NetKey>,
) -> Verdict {
    let across = |c: DeviceId| {
        let on = |t: &ConnectionPointId, one: &[ConnectionPointId], other: &[ConnectionPointId], far: &[ConnectionPointId]| {
            one.contains(t) && far.iter().any(|x| other.contains(x))
        };
        miswired::contacts(&Poles::of(doc, c)).any(|p| on(&p.a, a.1, b.1, &p.others) || on(&p.a, b.1, a.1, &p.others))
    };
    if on_twice(doc, net).into_iter().any(across) {
        return Verdict::Said;
    }
    if let (Some(Supply::Dc { nominal: x }), Some(Supply::Dc { nominal: y })) = (a.0.supply, b.0.supply)
        && x == y
    {
        return Verdict::ToCheck;
    }
    let (from_a, from_b) = (upstream(doc, id, a.1), upstream(doc, id, b.1));
    nets.extend(from_a.nets.iter().chain(&from_b.nets).copied());
    let one_line =
        !from_a.nets.is_disjoint(&from_b.nets) || from_a.back.iter().any(|t| b.1.contains(t)) || from_b.back.iter().any(|t| a.1.contains(t));
    let own_contacts = from_a.contacts.difference(&from_b.contacts).next().is_some() && from_b.contacts.difference(&from_a.contacts).next().is_some();
    if one_line || own_contacts { Verdict::ToCheck } else { Verdict::Short }
}

/// What `potentials` on the wires and arrows of net `id` are when it is lines that no strip joins: the worst of them, two by
/// two. `None` with fewer than two lines, or a potential among them that is no line.
pub(super) fn lines_off_strips(
    doc: &Document, id: NetKey, net: &NetData, potentials: &BTreeSet<PotentialId>, nets: &mut BTreeSet<NetKey>,
) -> Option<Verdict> {
    let w = &doc.settings().wiring;
    // Each line with the points its wires land on and its arrows' own.
    let named = |t: &ConnectionPointId| {
        let arrow = doc.connection_points().get(t)?.owner.aid()?;
        Some((*t, w.potential(&crate::continuations::name_of(doc, arrow)?)?.id))
    };
    let arrows: Vec<(ConnectionPointId, PotentialId)> = net.connection_points.iter().filter_map(named).collect();
    let mut on: Vec<(&PotentialDef, Vec<ConnectionPointId>)> = Vec::new();
    for p in potentials {
        let p = w.by_id(*p).filter(|p| joins_as(p) == Some(Joins::Line))?;
        let wires = net.wires.iter().filter_map(|x| doc.wires().get(x)).filter(|x| x.potential == Some(p.id));
        let arrows = arrows.iter().filter(|(_, x)| *x == p.id).map(|(t, _)| *t);
        on.push((p, wires.flat_map(|x| x.ends).chain(arrows).collect::<BTreeSet<_>>().into_iter().collect()));
    }
    let pairs = on.iter().enumerate().flat_map(|(i, a)| on.iter().skip(i + 1).map(move |b| (a, b)));
    pairs.map(|(a, b)| lines(doc, id, net, (a.0, &a.1), (b.0, &b.1), nets)).max()
}

/// Where a line comes from.
#[derive(Default)]
struct Upstream {
    nets: BTreeSet<NetKey>,
    /// The contactors, relays and switches it comes through.
    contacts: BTreeSet<DeviceId>,
    /// The points of the net it started on that it comes back to.
    back: BTreeSet<ConnectionPointId>,
}

/// Trace from `points` of net `id` towards the supply: from the load side of a fuse, breaker or contact to its line side,
/// and through terminals and plugs.
fn upstream(doc: &Document, id: NetKey, points: &[ConnectionPointId]) -> Upstream {
    let doc = &Paths::new(doc);
    let mut up = Upstream::default();
    let mut next = points.to_vec();
    while let Some(t) = next.pop() {
        for x in supply_side(doc, t, &mut up.contacts) {
            match net_of(doc, x) {
                Some((n, _)) if n == id => {
                    up.back.insert(x);
                }
                Some((n, net)) if up.nets.len() < MAX_TRACE_NETS && up.nets.insert(n) => next.extend(net.connection_points.iter().copied()),
                _ => {}
            }
        }
    }
    up
}

/// The points that feed point `t` through its device: the line side of its pole, a fuse bank's supply, a terminal's or a
/// plug's other side. A contact crossed is added to `contacts`.
fn supply_side(doc: &Paths<'_>, t: ConnectionPointId, contacts: &mut BTreeSet<DeviceId>) -> Vec<ConnectionPointId> {
    let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) else { return Vec::new() };
    match doc.devices().get(&c).map(|d| &d.device_type) {
        Some(DeviceType::TerminalStrip(_)) => match step(doc, t) {
            Step::Cross(ts) => ts,
            // A fuse terminal's load side: its other clamp.
            Step::Found(..) => {
                let level = |x: ConnectionPointId| terminal_blocks::level_of(doc, x);
                let label = terminal_blocks::position_label(doc, t);
                let same = |x: ConnectionPointId| level(x).0 == level(t).0 && level(x).1 == 1 && terminal_blocks::position_label(doc, x) == label;
                doc.connection_points_of(c).map(|(x, _)| x).filter(|x| same(*x)).collect()
            }
            Step::Stop => Vec::new(),
        },
        Some(DeviceType::Connector(_)) => match step(doc, t) {
            Step::Cross(ts) => ts,
            Step::Found(..) | Step::Stop => Vec::new(),
        },
        Some(DeviceType::Protection(p)) if p.kind().by_output() => {
            // At its own feed, not at its minus, which banks of different supplies share.
            if let Step::Found(c, output) = step(doc, t) { fed_at(doc, t, c, output) } else { Vec::new() }
        }
        d => {
            let from: Vec<ConnectionPointId> = miswired::contacts(&Poles::of(doc, c)).filter(|p| p.others.contains(&t)).map(|p| p.a).collect();
            if !from.is_empty() && matches!(d, Some(DeviceType::Switching(_))) {
                contacts.insert(c);
            }
            from
        }
    }
}

/// The row of what joins `points` of strip `strip`: its terminals by potential, at the first of them.
fn row(doc: &Document, by: By, strip: DeviceId, points: &[ConnectionPointId], parts: &Parts, verdict: Verdict, bonds: &Bonds<'_>) -> Option<Check> {
    // Potential words -> the terminals carrying them, in the strip's order.
    let mut named: Vec<(String, ConnectionPointId, String)> = points
        .iter()
        .filter_map(|t| {
            let on = parts.potentials.get(*parts.of.get(t)?).filter(|p| !p.is_empty())?;
            let words = names_in_order(doc, on).join(" + ");
            Some((terminal_blocks::connection_point_name(doc, *t), *t, words))
        })
        .collect();
    named.sort_by(|a, b| crate::locations::natural_cmp(&a.0, &b.0).then(a.1.cmp(&b.1)));
    // A terminal's sides are one terminal.
    named.dedup_by(|a, b| a.0 == b.0 && a.2 == b.2);
    let first = named.first()?.1;
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for (terminal, _, words) in named {
        match groups.iter_mut().find(|g| g.0 == words) {
            Some(g) => g.1.push(terminal),
            None => groups.push((words, vec![terminal])),
        }
    }
    let short = verdict == Verdict::Short;
    // What is joined, by id: the terminals and their potentials.
    let on = points.iter().filter_map(|t| Some((t, parts.potentials.get(*parts.of.get(t)?)?))).filter(|(_, p)| !p.is_empty());
    let joined: BTreeSet<About> = on.flat_map(|(t, p)| p.iter().map(|p| About::Potential(*p)).chain([About::ConnectionPoint(*t)])).collect();
    let bond = verdict == Verdict::Bond;
    let said = match (by, short) {
        (By::Bar, _) if bond => bonds.said(
            Sentence::new("{strip}: a jumper bar joins {first} to {others}: neutral joined to earth"),
            Sentence::new("{strip}: a jumper bar joins {first} to {others}: neutral joined to earth, a second time (the bond is at {bond})"),
        ),
        (By::Bridge, _) if bond => bonds.said(
            Sentence::new("{strip}: a wire bridge joins {first} to {others}: neutral joined to earth"),
            Sentence::new("{strip}: a wire bridge joins {first} to {others}: neutral joined to earth, a second time (the bond is at {bond})"),
        ),
        (By::Inside, _) if bond => bonds.said(
            Sentence::new("{strip}: a terminal joins its own levels {first} to {others}: neutral joined to earth"),
            Sentence::new(
                "{strip}: a terminal joins its own levels {first} to {others}: neutral joined to earth, a second time (the bond is at {bond})",
            ),
        ),
        (By::Bar, true) => Sentence::new("{strip}: a jumper bar joins {first} to {others}: a short circuit"),
        (By::Bar, false) => Sentence::new("{strip}: a jumper bar joins {first} to {others}: check that it is meant"),
        (By::Bridge, true) => Sentence::new("{strip}: a wire bridge joins {first} to {others}: a short circuit"),
        (By::Bridge, false) => Sentence::new("{strip}: a wire bridge joins {first} to {others}: check that it is meant"),
        (By::Inside, true) => Sentence::new("{strip}: a terminal joins its own levels {first} to {others}: a short circuit"),
        (By::Inside, false) => Sentence::new("{strip}: a terminal joins its own levels {first} to {others}: check that it is meant"),
    };
    let mut terminals = groups.into_iter().map(|(words, ts)| format!("{} ({words})", ts.join(", ")));
    let said = said
        .with("strip", Fill::own(crate::devices::tags::tag_words(doc, strip)))
        .with("first", Fill::own(terminals.next()?))
        .with("others", Fill::names(joined, terminals.collect::<Vec<_>>().join(", ")));
    let (page, at) = connection_point_place(doc, first);
    let kind = match verdict {
        Verdict::Short => Kind::JoinsPotentials,
        Verdict::Bond => Kind::NeutralEarth,
        Verdict::Fine | Verdict::Said | Verdict::ToCheck => Kind::PotentialsToCheck,
    };
    Some(Check { kind, page, at, object: Object::ConnectionPoint(first), said, fix: bond.then_some(Fix::MarkBond(first)) })
}
