//! What opens and takes nothing away, because a name joins what is at its two sides.
//!
//! # Semantics
//! - It is asked of the reading that was made, whatever rule made it: would the two ends of a way still be one with it open, by something that
//!   is no drawn wire? Then opening it does nothing, and that is told ([`Past`]).
//! - **Drawn** are the lines of a page and what a device joins inside: a terminal, a jumper bar, a plugged connector. A bridge that is drawn
//!   past a fuse is there for all to see, and is not told.
//! - **With nothing that opens:** the two ends are joined, and not by what is drawn alone. Here the name of an arrow counts as a name.
//! - **Through other things that open,** taken as closed: the two ends come together only by way of a join that the reading made, between places
//!   where a supply comes in or nets of a potential that no arrow joins. Here arrows of one name count as drawn: two feeders from one line that
//!   meet at a change-over are right.
//! - For the second a forest is made of the circuit, the joins of the reading last. A way is told when the only loops it lies in are closed by such
//!   a join. Each part of the forest is gone along once, so it takes as long as the circuit is large.
//! - **Behind two breakers** ([`behind_two`]): a name that stands at the load sides of two breakers has either of them feed what is behind the
//!   other. It is told where both come from one supply, by breakers and disconnects alone, and no line is drawn between the two places. Two that
//!   a line joins are there for all to see. Two supplies onto one name are two supplies, a contact on the way is there to choose, and so is a
//!   disconnect as the one of the two; none of these is told, nor is a way back.
//! - The poles of a device open together: two side by side between the same two places are one. Where a way round one pole goes through another
//!   of the same device it is none, so of a device with several poles in a loop that a name closes the rest of that loop is looked at without it.
//! - **One row for a device.** Of a device that opens a line and its way back together, the way back alone is not told; of one that has nothing but
//!   a way back it is.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::connectivity::wiring::PotentialDef;
use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, NetKey, PotentialId, RouteId};

use super::super::model::{Circuit, Kind, Moves, Part, Point, Way};
use super::steps::{Step, count};
use super::{Doubt, Is, Source};

/// A device that takes nothing away when it opens.
pub(super) struct Past {
    pub(super) by: Part,
    /// The potential whose name leads past it; none for an arrow with another name.
    pub(super) line: Option<PotentialId>,
    /// The two places that the name joins.
    pub(super) at: [ConnectionPointId; 2],
}

/// The joins of a circuit, by what they were made from.
pub(super) struct Made {
    /// What the devices join inside them.
    pub(super) inside: Vec<[Point; 2]>,
    /// What the arrows are joined to.
    pub(super) arrows: Vec<[Point; 2]>,
    /// What the names of the potentials join.
    pub(super) names: Vec<[Point; 2]>,
}

/// What is joined to what: each has the number of one of its group. It is found in a few steps however many there are, as the smaller group always
/// goes under the larger: a question counts as one.
pub(super) struct Groups {
    up: Vec<usize>,
    /// Of the one that stands for a group, how many are in it.
    size: Vec<usize>,
}

impl Groups {
    pub(super) fn new(size: usize) -> Groups {
        Groups { up: (0..size).collect(), size: vec![1; size] }
    }

    pub(super) fn of(&mut self, x: usize) -> usize {
        let mut at = x;
        count(Step::Past, 1);
        while let Some(up) = self.up.get(at).copied().filter(|up| *up != at) {
            let next = self.up.get(up).copied().unwrap_or(up);
            if let Some(own) = self.up.get_mut(at) {
                *own = next;
            }
            at = next;
        }
        at
    }

    /// Joins the two. Whether they were apart.
    pub(super) fn join(&mut self, [a, b]: [usize; 2]) -> bool {
        let (a, b) = (self.of(a), self.of(b));
        if a == b {
            return false;
        }
        // The smaller goes under the larger, so that none is far from what stands for it.
        let size = |x: usize| self.size.get(x).copied().unwrap_or(1);
        let (all, [under, over]) = (size(a) + size(b), if size(a) > size(b) { [b, a] } else { [a, b] });
        self.up.get_mut(under).into_iter().for_each(|own| *own = over);
        self.size.get_mut(over).into_iter().for_each(|own| *own = all);
        true
    }

    fn are_one(&mut self, [a, b]: [usize; 2]) -> bool {
        self.of(a) == self.of(b)
    }
}

/// A way by its device and its place there.
type WayAt = (usize, usize);

/// What a way was found to be: the potential and the two places that a name joins past it.
type Told = BTreeMap<WayAt, (Option<PotentialId>, [ConnectionPointId; 2])>;

/// The devices of `circuit` that a name leads past. `points` says what each point is.
pub(super) fn past(source: &Source<'_>, circuit: &Circuit, points: &[Is], made: &Made) -> Vec<Past> {
    let names = named(source, points, made);
    let mut told = through_nothing(source, circuit, points, made);
    for (way, found) in through_others(circuit, made, &names) {
        told.entry(way).or_insert(found);
    }
    let on = |p: Point| net_at(source, points, p);
    let is_wired = |w: &Way| {
        w.ends
            .iter()
            .any(|p| on(*p).and_then(|n| source.doc.connectivity().net(n)).is_some_and(|net| !net.routes.is_empty() || !net.wires.is_empty()))
    };
    let goes_back = |w: &Way| {
        let mut all = w.ends.iter().flat_map(|p| source.table.carried(on(*p))).peekable();
        all.peek().is_some() && all.all(PotentialDef::goes_back)
    };
    let mut out = Vec::new();
    for (i, d) in circuit.devices.iter().enumerate() {
        let found = || told.range((i, 0)..=(i, usize::MAX)).filter_map(|((_, way), found)| Some((d.ways.get(*way)?, found)));
        let Some((first, back)) = found().next() else { continue };
        let of_line = found().find(|(w, _)| !goes_back(w)).map(|(_, found)| found);
        let is_beside_a_line = || d.ways.iter().any(|w| w.power == first.power && is_wired(w) && !goes_back(w));
        let Some((line, at)) = of_line.or_else(|| (!is_beside_a_line()).then_some(back)) else { continue };
        out.push(Past { by: Part(i), line: *line, at: *at });
    }
    out
}

fn net_at(source: &Source<'_>, points: &[Is], p: Point) -> Option<NetKey> {
    if let Some(Is::Point(t)) = points.get(p) { source.doc.connectivity().net_of_connection_point(*t) } else { None }
}

/// The potential that is on one of the points `of`: a line before a way back.
fn potential_at(source: &Source<'_>, points: &[Is], of: &[Point]) -> Option<PotentialId> {
    let on: Vec<&PotentialDef> = of.iter().flat_map(|p| source.table.carried(net_at(source, points, *p))).collect();
    on.iter().find(|p| p.may_feed()).or(on.first()).map(|p| p.id)
}

/// Every way that something is known of, with its ends.
fn ways(circuit: &Circuit) -> impl Iterator<Item = (WayAt, [Point; 2])> + '_ {
    let known = circuit.devices.iter().enumerate().filter(|(_, d)| d.kind.is_some());
    known.flat_map(|(i, d)| d.ways.iter().enumerate().map(move |(n, w)| ((i, n), w.ends)))
}

/// The points of connection points that one name joins, in the order of the points, with its potential.
struct Named {
    potential: Option<PotentialId>,
    at: Vec<(Point, ConnectionPointId)>,
}

fn named(source: &Source<'_>, points: &[Is], made: &Made) -> Vec<Named> {
    let mut groups = Groups::new(points.len());
    made.names.iter().for_each(|ends| _ = groups.join(*ends));
    let mut members: BTreeMap<usize, Vec<Point>> = BTreeMap::new();
    let mut all: Vec<Point> = made.names.iter().flatten().copied().collect();
    all.sort_unstable();
    all.dedup();
    for p in all {
        members.entry(groups.of(p)).or_default().push(p);
    }
    let of = |members: Vec<Point>| {
        let comes_in = members.iter().find_map(|p| if let Some(Is::Potential(id)) = points.get(*p) { Some(*id) } else { None });
        let at = members.iter().filter_map(|p| if let Some(Is::Point(t)) = points.get(*p) { Some((*p, *t)) } else { None }).collect();
        Named { potential: comes_in.or_else(|| potential_at(source, points, &members)), at }
    };
    members.into_values().map(of).collect()
}

/// What the lines of the pages and the devices join, with no name.
fn drawn(source: &Source<'_>, circuit: &Circuit, made: &Made) -> Groups {
    let doc = &source.doc;
    let routes: BTreeMap<RouteId, usize> = doc.routes().keys().enumerate().map(|(i, r)| (*r, circuit.points + i)).collect();
    let mut drawn = Groups::new(circuit.points + routes.len());
    made.inside.iter().for_each(|ends| _ = drawn.join(*ends));
    for (id, route) in doc.routes() {
        let Some(own) = routes.get(id) else { continue };
        for end in route.ends {
            let to = match end {
                RouteEnd::Point(t) => source.at(t),
                RouteEnd::On { route, .. } => routes.get(&route).copied(),
                RouteEnd::Free => None,
            };
            to.into_iter().for_each(|to| _ = drawn.join([*own, to]));
        }
    }
    // Where no arrow comes to a net its wires are what is drawn.
    for (_, net) in doc.connectivity().nets() {
        if net.connection_points.iter().all(|t| doc.connection_points().get(t).is_some_and(|x| x.device().is_some())) {
            net.wires.iter().filter_map(|w| source.both(doc.wires().get(w)?.ends)).for_each(|ends| _ = drawn.join(ends));
        }
    }
    drawn
}

/// The ways whose ends are joined with everything open, and not by what is drawn alone.
fn through_nothing(source: &Source<'_>, circuit: &Circuit, points: &[Is], made: &Made) -> Told {
    let mut drawn = drawn(source, circuit, made);
    let mut all = Groups::new(circuit.points);
    circuit.wires.iter().map(|w| w.ends).chain(circuit.joins.iter().copied()).for_each(|ends| _ = all.join(ends));
    let mut out = Told::new();
    for (way, ends) in ways(circuit) {
        if all.are_one(ends)
            && !drawn.are_one(ends)
            && let (Some(Is::Point(a)), Some(Is::Point(b))) = (points.get(ends[0]), points.get(ends[1]))
        {
            out.insert(way, (potential_at(source, points, &ends), [*a, *b]));
        }
    }
    out
}

/// Where a place of the forest hangs.
#[derive(Clone, Copy)]
struct Up {
    to: usize,
    depth: usize,
    /// The way that leads there; none for a join of the reading.
    way: Option<WayAt>,
}

/// The parts of a forest that were gone along, each with its place nearest the root.
struct Gone {
    one: Groups,
    tops: BTreeMap<usize, usize>,
}

impl Gone {
    fn new(size: usize) -> Gone {
        Gone { one: Groups::new(size), tops: BTreeMap::new() }
    }

    fn top(&mut self, x: usize) -> usize {
        let own = self.one.of(x);
        self.tops.get(&own).copied().unwrap_or(own)
    }

    /// Goes from `x` to the place `to` above it. The top of what is gone along there.
    fn go(&mut self, x: usize, to: usize) -> usize {
        let top = self.top(to);
        self.one.join([x, to]);
        let own = self.one.of(x);
        self.tops.insert(own, top);
        top
    }
}

/// Two places that a name joins.
#[derive(Clone, Copy)]
struct ByName {
    ends: [usize; 2],
    line: Option<PotentialId>,
    at: [ConnectionPointId; 2],
}

/// The ways of each device between two places.
type SideBySide = BTreeMap<(usize, [usize; 2]), Vec<WayAt>>;

/// The forest that the ways and the names make, with what is under each place.
struct Forest {
    up: BTreeMap<usize, Up>,
    /// Of each place its number in an order in which all that is under it comes right after it, and how many that are, with itself.
    under: BTreeMap<usize, (usize, usize)>,
}

impl Forest {
    fn of(beside: &BTreeMap<usize, Vec<(usize, Option<WayAt>)>>) -> Forest {
        let mut up: BTreeMap<usize, Up> = BTreeMap::new();
        let mut order: Vec<usize> = Vec::new();
        for root in beside.keys().copied() {
            if up.contains_key(&root) {
                continue;
            }
            up.insert(root, Up { to: root, depth: 0, way: None });
            let mut open = vec![(root, 0)];
            while let Some((at, depth)) = open.pop() {
                order.push(at);
                for (to, way) in beside.get(&at).into_iter().flatten() {
                    count(Step::Past, 1);
                    if let Entry::Vacant(e) = up.entry(*to) {
                        e.insert(Up { to: at, depth: depth + 1, way: *way });
                        open.push((*to, depth + 1));
                    }
                }
            }
        }
        let mut under: BTreeMap<usize, (usize, usize)> = order.iter().enumerate().map(|(n, place)| (*place, (n, 1))).collect();
        for place in order.iter().rev() {
            let all = under.get(place).map_or(0, |(_, all)| *all);
            let above = up.get(place).filter(|up| up.to != *place).and_then(|up| under.get_mut(&up.to));
            above.into_iter().for_each(|(_, own)| *own += all);
        }
        Forest { up, under }
    }

    fn is_under(&self, place: usize, top: usize) -> bool {
        let (Some((own, _)), Some((first, all))) = (self.under.get(&place), self.under.get(&top)) else { return false };
        (*first..first + all).contains(own)
    }

    /// Goes from the places `ends` to where they meet, over each part that was not gone along before. `gone` has those.
    fn between(&self, ends: [usize; 2], gone: &mut Gone, mut over: impl FnMut(WayAt)) {
        let [mut a, mut b] = ends.map(|x| gone.top(x));
        let depth = |x: usize| self.up.get(&x).map_or(0, |up| up.depth);
        while a != b {
            if depth(a) < depth(b) {
                std::mem::swap(&mut a, &mut b);
            }
            let Some(Up { to, way, .. }) = self.up.get(&a) else { return };
            way.iter().for_each(|way| over(*way));
            a = gone.go(a, *to);
        }
    }

    /// Goes from the places `ends` to where they meet.
    fn along(&self, [mut a, mut b]: [usize; 2], mut over: impl FnMut(WayAt)) {
        let depth = |x: usize| self.up.get(&x).map_or(0, |up| up.depth);
        while a != b {
            if depth(a) < depth(b) {
                std::mem::swap(&mut a, &mut b);
            }
            count(Step::Past, 1);
            let Some(Up { to, way, .. }) = self.up.get(&a) else { return };
            way.iter().for_each(|way| over(*way));
            a = *to;
        }
    }
}

/// What closes a loop with the forest: a way of a device, or a name.
#[derive(Clone, Copy)]
enum Closes<'n> {
    Way(usize, [usize; 2]),
    Name(&'n ByName),
}

/// Adds to `found` the ways of those devices that have several poles, where all of these open together.
///
/// Without its ways in the forest the part around a device falls into pieces: what is under each of them, and the rest. What closes a loop over
/// one of its ways joins two of the pieces: first the ways of others, by which nothing is told, and then the names.
fn with_all_poles_open(same: &SideBySide, forest: &Forest, by_ways: &[(usize, [usize; 2])], closing: &[ByName], found: &mut Told) {
    let mut poles: BTreeMap<usize, Vec<([usize; 2], WayAt)>> = BTreeMap::new();
    for ((part, ends), ways) in same {
        poles.entry(*part).or_default().extend(ways.first().map(|way| (*ends, *way)));
    }
    poles.retain(|_, poles| poles.len() > 1);
    if poles.is_empty() {
        return;
    }
    let mut over: BTreeMap<usize, Vec<Closes<'_>>> = BTreeMap::new();
    let all = by_ways.iter().map(|(part, ends)| Closes::Way(*part, *ends)).chain(closing.iter().map(Closes::Name));
    for closes in all {
        let (own, ends) = match closes {
            Closes::Way(part, ends) => (Some(part), ends),
            Closes::Name(name) => (None, name.ends),
        };
        let mut on: BTreeSet<usize> = BTreeSet::new();
        forest.along(ends, |(part, _)| _ = (Some(part) != own && poles.contains_key(&part)).then(|| on.insert(part)));
        on.into_iter().for_each(|part| over.entry(part).or_default().push(closes));
    }
    for (part, over) in over {
        let mut left = poles.remove(&part).unwrap_or_default();
        // The places right under its ways of the forest, the deepest last.
        let is_of_it = |place: &usize, other: usize| forest.up.get(place).is_some_and(|up| up.to == other && up.way.is_some_and(|way| way.0 == part));
        let mut tops: Vec<usize> =
            left.iter().filter_map(|([a, b], _)| if is_of_it(a, *b) { Some(*a) } else { Some(*b).filter(|b| is_of_it(b, *a)) }).collect();
        tops.sort_by_key(|place| forest.up.get(place).map(|up| up.depth));
        let piece = |place: usize| tops.iter().rposition(|top| forest.is_under(place, *top)).map_or(0, |n| n + 1);
        let mut one = Groups::new(tops.len() + 1);
        for closes in &over {
            if let Closes::Way(_, ends) = closes {
                one.join(ends.map(piece));
            }
        }
        left.retain(|(ends, way)| !found.contains_key(way) && !one.are_one(ends.map(piece)));
        for closes in over {
            let Closes::Name(name) = closes else { continue };
            one.join(name.ends.map(piece));
            left.retain(|(ends, way)| {
                let is_past = one.are_one(ends.map(piece));
                if is_past {
                    found.insert(*way, (name.line, name.at));
                }
                !is_past
            });
        }
    }
}

/// The ways whose ends come together again only by what the names of potentials join.
fn through_others(circuit: &Circuit, made: &Made, names: &[Named]) -> Told {
    let mut one = Groups::new(circuit.points);
    let wires = circuit.wires.iter().map(|w| w.ends);
    wires.chain(made.inside.iter().copied()).chain(made.arrows.iter().copied()).for_each(|ends| _ = one.join(ends));

    // The forest: first every way, then the names. What closes a loop is kept apart.
    let mut hangs = Groups::new(circuit.points);
    let mut beside: BTreeMap<usize, Vec<(usize, Option<WayAt>)>> = BTreeMap::new();
    let mut hang = |[a, b]: [usize; 2], way: Option<WayAt>| {
        beside.entry(a).or_default().push((b, way));
        beside.entry(b).or_default().push((a, way));
    };
    let mut same = SideBySide::new();
    for (way, ends) in ways(circuit) {
        let [a, b] = ends.map(|p| one.of(p));
        if a != b {
            same.entry((way.0, [a.min(b), a.max(b)])).or_default().push(way);
        }
    }
    let mut by_ways: Vec<(usize, [usize; 2])> = Vec::new();
    for ((part, ends), of) in &same {
        if hangs.join(*ends) { hang(*ends, of.first().copied()) } else { by_ways.push((*part, *ends)) }
    }
    let mut closing: Vec<ByName> = Vec::new();
    for name in names {
        let Some((first, rest)) = name.at.split_first() else { continue };
        for other in rest {
            let ends = [first.0, other.0].map(|p| one.of(p));
            let own = ByName { ends, line: name.potential, at: [first.1, other.1] };
            if hangs.join(ends) { hang(ends, None) } else { closing.push(own) }
        }
    }

    let forest = Forest::of(&beside);
    let mut found = Told::new();
    let mut gone = Gone::new(circuit.points);
    for ByName { ends, line, at } in &closing {
        forest.between(*ends, &mut gone, |way| _ = found.insert(way, (*line, *at)));
    }
    let mut gone = Gone::new(circuit.points);
    for (_, ends) in &by_ways {
        forest.between(*ends, &mut gone, |way| _ = found.remove(&way));
    }
    if !closing.is_empty() {
        with_all_poles_open(&same, &forest, &by_ways, &closing, &mut found);
    }
    // What holds for one of several side by side holds for all.
    for of in same.values() {
        if let Some(own) = of.first().and_then(|way| found.get(way).copied()) {
            found.extend(of.iter().map(|way| (*way, own)));
        }
    }
    found
}

/// How far two breakers are followed back to find that they come from one supply, in places. Few lie behind more than that in a row, and a name
/// that many breakers feed is not gone over for each of them.
const PLACES_UP: usize = 4;

/// The load side of a pole that lies on a conductor with others.
struct LoadSide {
    part: Part,
    at: ConnectionPointId,
    /// The places it is fed from, by breakers and disconnects alone, the nearest first: no more than [`PLACES_UP`].
    from: BTreeSet<usize>,
    /// What lines alone join it to.
    drawn: usize,
}

/// How many things that open lie between each place and the nearest one a supply comes out at.
fn far_from_supplies(circuit: &Circuit, one: &mut Groups) -> BTreeMap<usize, usize> {
    let mut beside: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (_, ends) in ways(circuit) {
        let [a, b] = ends.map(|p| one.of(p));
        beside.entry(a).or_default().push(b);
        beside.entry(b).or_default().push(a);
    }
    let mains = circuit.mains.iter().flat_map(|m| &m.lines).filter(|line| line.volts.size() > 0.0).map(|line| line.point);
    let supplies = circuit.devices.iter().filter_map(|d| if let Some(Kind::Supply(supply)) = &d.kind { Some(supply.output[0]) } else { None });
    let starts: Vec<Point> = mains.chain(supplies).collect();
    let mut far: BTreeMap<usize, usize> = starts.into_iter().map(|p| (one.of(p), 0)).collect();
    let mut open: VecDeque<(usize, usize)> = far.iter().map(|(place, far)| (*place, *far)).collect();
    while let Some((place, own)) = open.pop_front() {
        for to in beside.get(&place).into_iter().flatten() {
            count(Step::Past, 1);
            if let Entry::Vacant(e) = far.entry(*to) {
                e.insert(own + 1);
                open.push_back((*to, own + 1));
            }
        }
    }
    far
}

/// The names that stand behind two breakers of one supply, with those two. A pole is fed at the end that is nearer to a
/// supply, and at either where both are as near. Where no supply comes `turned` are those that are fed at their second end.
pub(super) fn behind_two(
    source: &Source<'_>, circuit: &Circuit, points: &[Is], made: &Made, turned: &BTreeSet<(Part, usize)>,
) -> Vec<([Part; 2], Doubt)> {
    let mut one = Groups::new(circuit.points);
    circuit.wires.iter().map(|w| w.ends).chain(circuit.joins.iter().copied()).for_each(|ends| _ = one.join(ends));
    let far = far_from_supplies(circuit, &mut one);
    // What opens as a whole, with the place it is fed at and the one behind it.
    let mut fed_from: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut load_sides: BTreeMap<usize, Vec<(Part, Point, usize)>> = BTreeMap::new();
    for ((i, n), _) in ways(circuit) {
        let Some((device, way)) = circuit.devices.get(i).and_then(|d| Some((d, d.ways.get(n)?))) else { continue };
        let is_breaker = matches!(device.kind, Some(Kind::Breaker(_)));
        if !way.power || way.moves != Moves::WithDevice || !(is_breaker || device.kind == Some(Kind::Disconnect)) {
            continue;
        }
        let [a, b] = way.ends;
        let sides = match way.ends.map(|p| far.get(&one.of(p))) {
            [Some(own), Some(other)] if own == other => vec![[a, b], [b, a]],
            [Some(own), Some(other)] => vec![if other < own { [b, a] } else { [a, b] }],
            [_, _] => vec![if turned.contains(&(Part(i), n)) { [b, a] } else { [a, b] }],
        };
        for [feed, load] in sides {
            let (from, to) = (one.of(feed), one.of(load));
            if from != to {
                fed_from.entry(to).or_default().insert(from);
                if is_breaker {
                    load_sides.entry(to).or_default().push((Part(i), load, from));
                }
            }
        }
    }
    let is_of_two = |sides: &[(Part, Point, usize)]| sides.first().is_some_and(|(first, ..)| sides.iter().any(|(part, ..)| part != first));
    load_sides.retain(|_, sides| is_of_two(sides));
    if load_sides.is_empty() {
        return Vec::new();
    }
    let mut drawn = drawn(source, circuit, made);
    let mut out = Vec::new();
    let mut told: BTreeSet<[Part; 2]> = BTreeSet::new();
    for (place, sides) in load_sides {
        let sides = sides.into_iter().filter_map(|(part, load, from)| {
            let Some(Is::Point(at)) = points.get(load).copied() else { return None };
            let mut all = BTreeSet::from([from]);
            let mut open = VecDeque::from([from]);
            while let Some(next) = open.pop_front() {
                for up in fed_from.get(&next).into_iter().flatten().copied().filter(|up| *up != place) {
                    if all.len() >= PLACES_UP {
                        break;
                    }
                    count(Step::Past, 1);
                    if all.insert(up) {
                        open.push_back(up);
                    }
                }
            }
            Some(LoadSide { part, at, from: all, drawn: drawn.of(load) })
        });
        let sides: Vec<LoadSide> = sides.collect();
        // Of each place they come from: what is drawn as one there, with the first two breakers of it.
        let mut by_from: BTreeMap<usize, BTreeMap<usize, Vec<&LoadSide>>> = BTreeMap::new();
        for side in &sides {
            for from in &side.from {
                count(Step::Past, 1);
                let alike = by_from.entry(*from).or_default().entry(side.drawn).or_default();
                if alike.len() < 2 && alike.iter().all(|other| other.part != side.part) {
                    alike.push(side);
                }
            }
        }
        for side in &sides {
            let of = |from: &usize| by_from.get(from);
            let is_drawn_with_another = side.from.iter().filter_map(of).filter_map(|all| all.get(&side.drawn)).any(|alike| alike.len() > 1);
            if is_drawn_with_another {
                continue;
            }
            // Of three on one name each is told with the first, and that with the second.
            let others = side.from.iter().filter_map(of).flat_map(|all| {
                count(Step::Past, 1);
                all.values().filter(|alike| alike.iter().all(|other| other.drawn != side.drawn)).filter_map(|alike| alike.first()).take(1)
            });
            let Some(other) = others.copied().find(|other| other.part != side.part) else { continue };
            if told.insert([side.part.min(other.part), side.part.max(other.part)]) {
                let line = source.at(side.at).and_then(|p| potential_at(source, points, &[p]));
                let both = if side.part < other.part { [side.at, other.at] } else { [other.at, side.at] };
                out.push(([side.part.min(other.part), side.part.max(other.part)], line, both));
            }
        }
    }
    out.sort_by_key(|(parts, ..)| *parts);
    let is_line = |line: Option<PotentialId>| line.and_then(|line| source.table.row(line)).is_none_or(|p| !p.goes_back());
    out.into_iter().filter(|(_, line, _)| is_line(*line)).map(|(parts, line, at)| (parts, Doubt::BehindTwo { line, at })).collect()
}
