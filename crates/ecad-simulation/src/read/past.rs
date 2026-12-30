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
//! - The poles of a device open together: two side by side between the same two places are one. Where a way round one pole goes through another
//!   of the same device it is none, so of a device with several poles in a loop that a name closes the rest of that loop is looked at without it.
//! - **One row for a device.** Of a device that opens a line and its way back together, the way back alone is not told; of one that has nothing but
//!   a way back it is.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wiring::PotentialDef;
use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, NetKey, PotentialId, RouteId};

use super::super::model::{Circuit, Part, Point, Way};
use super::{Is, Source};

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

/// What is joined to what: each has the number of one of its group.
pub(super) struct Groups(Vec<usize>);

impl Groups {
    pub(super) fn new(size: usize) -> Groups {
        Groups((0..size).collect())
    }

    pub(super) fn of(&mut self, x: usize) -> usize {
        let mut at = x;
        while let Some(up) = self.0.get(at).copied().filter(|up| *up != at) {
            let next = self.0.get(up).copied().unwrap_or(up);
            if let Some(own) = self.0.get_mut(at) {
                *own = next;
            }
            at = next;
        }
        at
    }

    /// Joins the two. Whether they were apart.
    pub(super) fn join(&mut self, [a, b]: [usize; 2]) -> bool {
        let (a, b) = (self.of(a), self.of(b));
        if a != b
            && let Some(own) = self.0.get_mut(a)
        {
            *own = b;
        }
        a != b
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

/// The ways whose ends are joined with everything open, and not by what is drawn alone.
fn through_nothing(source: &Source<'_>, circuit: &Circuit, points: &[Is], made: &Made) -> Told {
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

/// Goes from the places `ends` to where they meet in the forest, over each part of it that was not gone along before. `gone` has those.
fn between(ends: [usize; 2], up: &BTreeMap<usize, Up>, gone: &mut Groups, mut over: impl FnMut(WayAt)) {
    let [mut a, mut b] = ends.map(|x| gone.of(x));
    while a != b {
        let depth = |x: usize| up.get(&x).map_or(0, |up| up.depth);
        if depth(a) < depth(b) {
            std::mem::swap(&mut a, &mut b);
        }
        let Some(Up { to, way, .. }) = up.get(&a) else { return };
        way.iter().for_each(|way| over(*way));
        gone.join([a, *to]);
        a = gone.of(a);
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

/// Adds to `found` the ways of those devices that have several in one of the `loops` `of_names`, where all their poles open together.
fn with_all_poles_open(same: &SideBySide, by_names: &[ByName], of_names: &BTreeSet<usize>, loops: &mut Groups, found: &mut Told) {
    let mut in_loop: BTreeMap<usize, Vec<(usize, [usize; 2], WayAt)>> = BTreeMap::new();
    let mut of_device: BTreeMap<(usize, usize), Vec<([usize; 2], WayAt)>> = BTreeMap::new();
    for ((part, ends), ways) in same {
        let own = loops.of(ends[0]);
        if let Some(way) = ways.first().filter(|_| loops.are_one(*ends) && of_names.contains(&own)) {
            in_loop.entry(own).or_default().push((*part, *ends, *way));
            of_device.entry((*part, own)).or_default().push((*ends, *way));
        }
    }
    for ((part, own), ways) in of_device.into_iter().filter(|(_, ways)| ways.len() > 1) {
        let mut rest: BTreeMap<usize, usize> = BTreeMap::new();
        let mut number = |x: usize| {
            let next = rest.len();
            *rest.entry(x).or_insert(next)
        };
        let others = in_loop
            .get(&own)
            .into_iter()
            .flatten()
            .filter(|(other, ..)| *other != part)
            .map(|(_, ends, _)| ends.map(&mut number))
            .collect::<Vec<_>>();
        let names: Vec<([usize; 2], &ByName)> =
            by_names.iter().filter(|x| loops.of(x.ends[0]) == own).map(|x| (x.ends.map(&mut number), x)).collect();
        let mut left: Vec<([usize; 2], WayAt)> = ways.into_iter().map(|(ends, way)| (ends.map(&mut number), way)).collect();
        let mut one = Groups::new(rest.len());
        others.into_iter().for_each(|ends| _ = one.join(ends));
        left.retain(|(ends, way)| !found.contains_key(way) && !one.are_one(*ends));
        for (ends, name) in names {
            one.join(ends);
            left.retain(|(ends, way)| {
                let is_past = one.are_one(*ends);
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
    let mut forest = Groups::new(circuit.points);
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
    let mut by_ways: Vec<[usize; 2]> = Vec::new();
    for ((_, ends), of) in &same {
        if forest.join(*ends) { hang(*ends, of.first().copied()) } else { by_ways.push(*ends) }
    }
    let mut by_names: Vec<ByName> = Vec::new();
    let mut closing: Vec<ByName> = Vec::new();
    for name in names {
        let Some((first, rest)) = name.at.split_first() else { continue };
        for other in rest {
            let ends = [first.0, other.0].map(|p| one.of(p));
            let own = ByName { ends, line: name.potential, at: [first.1, other.1] };
            by_names.push(own);
            if forest.join(ends) { hang(ends, None) } else { closing.push(own) }
        }
    }

    let mut up: BTreeMap<usize, Up> = BTreeMap::new();
    for root in beside.keys().copied() {
        if up.contains_key(&root) {
            continue;
        }
        up.insert(root, Up { to: root, depth: 0, way: None });
        let mut open = vec![(root, 0)];
        while let Some((at, depth)) = open.pop() {
            for (to, way) in beside.get(&at).into_iter().flatten() {
                if let std::collections::btree_map::Entry::Vacant(e) = up.entry(*to) {
                    e.insert(Up { to: at, depth: depth + 1, way: *way });
                    open.push((*to, depth + 1));
                }
            }
        }
    }

    let mut found = Told::new();
    let mut gone = Groups::new(circuit.points);
    for ByName { ends, line, at } in &closing {
        between(*ends, &up, &mut gone, |way| _ = found.insert(way, (*line, *at)));
    }
    let mut gone = Groups::new(circuit.points);
    for ends in &by_ways {
        between(*ends, &up, &mut gone, |way| _ = found.remove(&way));
    }
    // What lies in one loop or in several that meet, and which of these a name closes.
    let mut loops = Groups::new(circuit.points);
    by_ways.iter().chain(closing.iter().map(|x| &x.ends)).for_each(|ends| between(*ends, &up, &mut loops, |_| {}));
    let of_names: BTreeSet<usize> = closing.iter().map(|x| loops.of(x.ends[0])).collect();
    if !of_names.is_empty() {
        with_all_poles_open(&same, &by_names, &of_names, &mut loops, &mut found);
    }
    // What holds for one of several side by side holds for all.
    for of in same.values() {
        if let Some(own) = of.first().and_then(|way| found.get(way).copied()) {
            found.extend(of.iter().map(|way| (*way, own)));
        }
    }
    found
}
