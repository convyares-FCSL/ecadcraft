//! The order a net is wired in, read from its lines as they are drawn.
//!
//! # Semantics
//! - The net is walked along its lines from one end to the other, and each connection point is wired to the one met
//!   before it, as an electrician links terminals from one to the next.
//! - **Where the walk starts:** at the device that feeds the net, so a run reads from the source outwards
//!   ([`super::source`]). With none on the net, or several devices that do, at an end of the longest way through the net, counted in the T's and points passed. Of
//!   several, at the one that joins the lines first (page, top to bottom, left to right).
//! - **At a T** the walk takes the way that leads to fewer points first and comes back for the other, so a coil hung
//!   from a long line is met before the line goes on. Ways that lead to equally many go left, up, down, right; in a
//!   run from its source the way straight on comes last of them, so it reads outwards whichever way it is drawn. At an
//!   arrow it goes on in the order of the pages.
//! - **Through a point** the walk goes on along the other lines that land on it.
//! - **A line from one point straight to another is the wire between them,** also where others land on it. Those that
//!   land nearer to one end are linked to that end, the nearest first, or all to the other end where that one has no room.
//!   Only where neither end has room for one more does the wire go by way of what lands on the line; never a cable's
//!   core, which is one conductor.
//! - **An earth point that takes more than two** (an earth bar) has the points it shares lines with wired to it one by
//!   one, when it has room for all of them: taking one device out must not break the earth of the next.
//! - **An earth point on the lines of a return** (`0V` earthed at a terminal) is the end of one wire from there: the return goes on past it,
//!   so that taking the earth off breaks nothing else.
//! - **Lines in a loop** are walked round once: the line back to where the loop began carries no wire.
//! - **How many a point takes** ([`super::wire_order::accepts`]): a point with room for one wire only, beside those its
//!   other lines bring, is linked to the nearest point in the walk that has room, and the walk goes past it. A point gets
//!   more than it takes only where the lines leave no other way.
//! - It depends on the lines alone: not on when each was drawn, nor on which way. It also goes by where they stand on the
//!   page, for a tie and for the end of a line another lands nearer to, so it is asked for only when what the lines meet has
//!   changed ([`super::wire_shape`]).
//!
//! The cost is n log n for a net of n lines.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::earthing::is_earth_point;
use super::source::source_at;
use super::wire_order::{Place, UNDRAWN, accepts, walked};
use super::wiring::PotentialDef;
use crate::Document;
use crate::geometry::geom::Pt;
use crate::naming::id::{ConnectionPointId, DeviceId, PageId, RouteId, WireId};
use crate::objects::route::{Route, RouteEnd};

/// Places along a line nearer than this are one.
pub(super) const NEAR: f64 = 1e-6;

/// A net's wires in the order they are met, each from the point met first, and which points a line joins without
/// passing another.
#[derive(Default)]
pub(super) struct Walk {
    pub(super) wires: Vec<[ConnectionPointId; 2]>,
    /// The runs each point is on: a run is the lines met between one point and the next ones.
    runs: BTreeMap<ConnectionPointId, BTreeSet<usize>>,
}

impl Walk {
    /// The walk of the net made of `routes`. `place`: where a point of a page is, in reading order.
    pub(super) fn of(doc: &Document, routes: &BTreeSet<RouteId>, place: &dyn Fn(PageId, Pt) -> Place) -> Walk {
        let graph = Graph::of(doc, routes, place);
        let fed = graph.fed(doc);
        let Some(start) = fed.or_else(|| graph.start()) else { return Walk::default() };
        let mut tree = graph.tree(start, fed.is_some());
        let goes_back = std::cell::LazyCell::new(|| carries_a_return(doc, routes));
        for run in &mut tree.runs {
            let earths = std::iter::once(&run.from).chain(&run.to).filter(|t| is_earth_point(doc, **t)).count();
            run.is_earthing = earths > 0 && earths <= run.to.len() && *goes_back;
        }
        let core = |a: ConnectionPointId, b: ConnectionPointId| {
            let between = |w: &WireId| doc.wires.get(w).is_some_and(|x| x.ends.contains(&b));
            doc.ends_at(a).into_iter().map(|(w, _)| w).filter(between).any(|w| !doc.cables_of(w).is_empty())
        };
        let mut out = Walk::default();
        for (i, run) in tree.runs.iter().enumerate() {
            for t in std::iter::once(run.from).chain(run.to.iter().copied()) {
                out.runs.entry(t).or_default().insert(i);
            }
        }
        // Where a return is earthed no more than one wire goes to the earth point.
        let units = |run: &Run, room: &dyn Fn(ConnectionPointId) -> usize| {
            let left = |t: ConnectionPointId| if run.is_earthing && is_earth_point(doc, t) { 0 } else { room(t) };
            graph.units(&tree, run, &left, &core)
        };
        let bar = |t: ConnectionPointId| accepts(doc, t) > 2 && doc.connection_points.get(&t).is_some_and(|x| x.protective_earth);
        out.wires = link(&tree.runs, &|t| accepts(doc, t).max(1), &bar, &units);
        out
    }

    /// Whether lines join `a` and `b` without passing another point.
    pub(super) fn together(&self, a: ConnectionPointId, b: ConnectionPointId) -> bool {
        self.runs.get(&a).zip(self.runs.get(&b)).is_some_and(|(x, y)| !x.is_disjoint(y))
    }
}

/// Whether a return is typed on a wire, a line or an arrow of `routes`.
fn carries_a_return(doc: &Document, routes: &BTreeSet<RouteId>) -> bool {
    let table = &doc.settings.wiring;
    let goes_back = |p: Option<&PotentialDef>| p.and_then(|p| p.kind).is_some_and(|k| k.goes_back() && !k.is_earth());
    let on_arrow = |t: ConnectionPointId| {
        let aid = doc.connection_points.get(&t).and_then(|x| x.owner.aid()).and_then(|a| doc.aids.get(&a));
        goes_back(aid.and_then(|a| a.continuation_name()).and_then(|name| table.potential(name.as_str())))
    };
    let on_wire =
        |t: ConnectionPointId| doc.ends_at(t).iter().any(|(w, _)| goes_back(doc.wires.get(w).and_then(|w| w.potential).and_then(|p| table.by_id(p))));
    routes.iter().filter_map(|r| doc.routes.get(r)).any(|route| {
        goes_back(route.potential.and_then(|p| table.by_id(p))) || route.ends.iter().filter_map(|e| e.point()).any(|t| on_arrow(t) || on_wire(t))
    })
}

/// The way a line leaves a place: left, up, down, right.
fn way(from: Pt, to: Pt) -> u8 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    match (dx.abs() >= dy.abs(), dx < 0.0, dy > 0.0) {
        (true, true, _) => 0,
        (false, _, true) => 1,
        (false, _, false) => 2,
        (true, false, _) => 3,
    }
}

/// What tells the ways out of a place apart, in the order they are taken.
type WayOrder = (Place, u8, Place, RouteId);

struct Edge {
    to: usize,
    order: WayOrder,
}

#[derive(Default)]
struct Node {
    /// The device point it is; `None` for a T, a name and a free end.
    point: Option<ConnectionPointId>,
    /// In the order they are taken ([`WayOrder`]).
    edges: Vec<Edge>,
}

/// A line from one point straight to another, with others landing on it.
struct Straight {
    /// The places at its ends, the one first in reading order first.
    ends: [usize; 2],
    /// Where others land on it, from the first end on, and whether that is nearer to the first end.
    met: Vec<(usize, bool)>,
}

/// The lines of a net between the places where they meet.
struct Graph {
    nodes: Vec<Node>,
    straight: Vec<Straight>,
    /// The straight line each place where another lands is on.
    line_at: BTreeMap<usize, usize>,
}

/// The lines from one point to the next ones, in the order they are met.
struct Run {
    from: ConnectionPointId,
    to: Vec<ConnectionPointId>,
    /// The places of its first line.
    first: [usize; 2],
    /// Whether it joins a return to an earth point.
    is_earthing: bool,
}

/// The net as walked: each place is reached from one other.
struct Tree {
    runs: Vec<Run>,
    from: Vec<Option<usize>>,
    /// The places that lead on to points, in the order they are taken.
    next: Vec<Vec<usize>>,
}

/// What is linked as one: a point, or the two at the ends of a straight line. `room`: how many more wires each has room
/// for.
#[derive(Debug, Clone, Copy)]
struct Unit {
    points: [ConnectionPointId; 2],
    room: [usize; 2],
}

impl Unit {
    fn point(t: ConnectionPointId, room: usize) -> Unit {
        Unit { points: [t, t], room: [room, 0] }
    }

    fn total(&self) -> usize {
        self.room[0] + self.room[1]
    }

    /// Take a wire at its first point (`side` 0) or its second, or at the other where that one alone has room.
    fn take(&mut self, side: usize) -> ConnectionPointId {
        let side = if self.room[side] == 0 && self.room[1 - side] > 0 { 1 - side } else { side };
        self.room[side] = self.room[side].saturating_sub(1);
        self.points[side]
    }
}

/// Places that turn out to be one.
struct Same(Vec<usize>);

impl Same {
    fn new_node(&mut self) -> usize {
        self.0.push(self.0.len());
        self.0.len() - 1
    }

    fn of(&mut self, mut i: usize) -> usize {
        while let Some(&up) = self.0.get(i).filter(|up| **up != i) {
            let over = self.0.get(up).copied().unwrap_or(up);
            if let Some(x) = self.0.get_mut(i) {
                *x = over;
            }
            i = over;
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        if let Some(x) = self.0.get_mut(b) {
            *x = a;
        }
    }
}

impl Graph {
    fn of(doc: &Document, routes: &BTreeSet<RouteId>, place: &dyn Fn(PageId, Pt) -> Place) -> Graph {
        let lines: BTreeMap<RouteId, &Route> = routes.iter().filter_map(|r| Some((*r, doc.routes.get(r)?))).collect();
        walked(lines.len());
        let mut same = Same(Vec::new());
        let mut points: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
        let mut names: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
        // The place at each end of each line; those of one name are one.
        let mut ends: BTreeMap<RouteId, [usize; 2]> = BTreeMap::new();
        for (r, route) in &lines {
            let at = route.ends.map(|e| {
                let Some(t) = e.point() else { return same.new_node() };
                if let Some(i) = points.get(&t).or_else(|| names.get(&t)) {
                    return *i;
                }
                let i = same.new_node();
                match doc.named_points(t) {
                    Some(group) => names.extend(group.into_iter().chain([t]).map(|g| (g, i))),
                    // An end at a point that is gone is free, as it is for the net.
                    None if !doc.connection_points.contains_key(&t) => {}
                    None => {
                        points.insert(t, i);
                    }
                }
                i
            });
            ends.insert(*r, at);
        }
        let is_point: BTreeSet<usize> = points.values().copied().collect();
        // Where other lines land along each line.
        let mut landed: BTreeMap<RouteId, Vec<(f64, usize)>> = BTreeMap::new();
        for (r, route) in &lines {
            for (e, i) in route.ends.iter().zip(ends.get(r).copied().unwrap_or_default()) {
                let RouteEnd::On { route: on, at } = e else { continue };
                let (Some(host), Some([first, last])) = (lines.get(on), ends.get(on).copied()) else { continue };
                match host.along(*at) {
                    Some((s, len)) if s > NEAR && s < len - NEAR => landed.entry(*on).or_default().push((s, i)),
                    Some((s, _)) if s > NEAR => same.join(last, i),
                    _ => same.join(first, i),
                }
            }
        }
        let mut nodes: Vec<Node> = Vec::new();
        let mut found: Vec<(usize, usize, WayOrder)> = Vec::new();
        let mut straight: Vec<Straight> = Vec::new();
        for (r, route) in &lines {
            let Some([first, last]) = ends.get(r).copied() else { continue };
            let legs = route.legs();
            let Some(len) = legs.last().map(|(a, b, s)| s + a.dist(*b)) else {
                let at = route.points.first().map_or(UNDRAWN, |p| place(route.page, *p));
                found.extend([(first, last, (at, 0, at, *r)), (last, first, (at, 0, at, *r))]);
                continue;
            };
            let mut stops = landed.remove(r).unwrap_or_default();
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
            // Two lines that land at one place meet there.
            for w in stops.windows(2) {
                if let [(s, a), (t, b)] = w
                    && t - s <= NEAR
                {
                    same.join(*a, *b);
                }
            }
            let stops: Vec<(f64, usize)> = std::iter::once((0.0, first)).chain(stops).chain([(len, last)]).collect();
            if stops.len() > 2 && [first, last].iter().all(|i| is_point.contains(i)) && first != last {
                let turned = route.end_points().is_some_and(|[a, b]| place(route.page, b) < place(route.page, a));
                let mut met: Vec<(usize, bool)> =
                    stops.iter().map(|(s, i)| (*i, if turned { len - s <= s + NEAR } else { *s <= len - s + NEAR })).collect();
                met.pop();
                met.remove(0);
                if turned {
                    met.reverse();
                }
                straight.push(Straight { ends: if turned { [last, first] } else { [first, last] }, met });
            }
            for w in stops.windows(2) {
                let [(s, a), (t, b)] = w else { continue };
                // The legs it leaves by at each end.
                let out = legs.partition_point(|(_, _, start)| *start <= s + NEAR).saturating_sub(1);
                let back = legs.partition_point(|(_, _, start)| *start < t - NEAR).saturating_sub(1);
                let (Some((p, q, ps)), Some((x, y, xs))) = (legs.get(out), legs.get(back)) else { continue };
                let on = |a: &Pt, b: &Pt, d: f64| {
                    let k = d / a.dist(*b);
                    Pt::new(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k)
                };
                let (from, to) = (place(route.page, on(p, q, s - ps)), place(route.page, on(x, y, t - xs)));
                found.push((*a, *b, (from, way(*p, *q), to, *r)));
                found.push((*b, *a, (to, way(*y, *x), from, *r)));
            }
        }
        nodes.resize_with(same.0.len(), Node::default);
        for (t, i) in points {
            if let Some(n) = nodes.get_mut(same.of(i)) {
                n.point = Some(t);
            }
        }
        for (a, b, order) in found {
            let (a, to) = (same.of(a), same.of(b));
            if a != to
                && let Some(n) = nodes.get_mut(a)
            {
                n.edges.push(Edge { to, order });
            }
        }
        for n in &mut nodes {
            n.edges.sort_by_key(|e| e.order);
        }
        let mut line_at = BTreeMap::new();
        for (k, line) in straight.iter_mut().enumerate() {
            line.ends = line.ends.map(|i| same.of(i));
            line.met.iter_mut().for_each(|(i, _)| *i = same.of(*i));
            line.met.dedup_by_key(|(i, _)| *i);
            line_at.extend(line.met.iter().map(|(i, _)| (*i, k)));
        }
        Graph { nodes, straight, line_at }
    }

    fn edges(&self, i: usize) -> &[Edge] {
        self.nodes.get(i).map(|n| n.edges.as_slice()).unwrap_or_default()
    }

    fn point(&self, i: usize) -> Option<ConnectionPointId> {
        self.nodes.get(i)?.point
    }

    /// How many places on each place is from `start`; `None` where no line leads.
    fn far(&self, start: usize) -> Vec<Option<usize>> {
        let mut out = vec![None; self.nodes.len()];
        let mut todo = VecDeque::from([(start, 0)]);
        while let Some((i, d)) = todo.pop_front() {
            let Some(x) = out.get_mut(i).filter(|x| x.is_none()) else { continue };
            *x = Some(d);
            todo.extend(self.edges(i).iter().map(|e| (e.to, d + 1)));
        }
        out
    }

    /// Where point `i` joins the lines: the T its one line comes to, else itself.
    fn joins_at(&self, i: usize) -> Option<(Place, u8, Place)> {
        let edges = self.edges(i);
        let first = edges.first()?;
        let own = first.order.0;
        if edges.len() == 1
            && self.point(first.to).is_none()
            && let Some(back) = self.edges(first.to).iter().find(|e| e.to == i)
        {
            return Some((back.order.0, back.order.1, own));
        }
        Some((own, 0, own))
    }

    /// The point the net is fed from, when one device feeds it; of several of that device's points, the one that joins
    /// the lines first.
    fn fed(&self, doc: &Document) -> Option<usize> {
        let found = self.nodes.iter().enumerate().filter_map(|(i, n)| Some((i, source_at(doc, n.point?)?)));
        let found: Vec<(usize, DeviceId)> = found.collect();
        let (_, only) = found.first()?;
        if found.iter().any(|(_, d)| d != only) {
            return None;
        }
        found.iter().filter_map(|(i, _)| Some((self.joins_at(*i)?, *i))).min().map(|(_, i)| i)
    }

    /// The point the walk of a net with no one source starts at.
    fn start(&self) -> Option<usize> {
        let points: Vec<(usize, _)> =
            self.nodes.iter().enumerate().filter(|(_, n)| n.point.is_some()).filter_map(|(i, _)| Some((i, self.joins_at(i)?))).collect();
        // The farthest point from any point is an end of the longest way.
        let farthest = |from: &[Option<usize>]| {
            let far = |i: usize| from.get(i).copied().flatten();
            points.iter().max_by(|(a, x), (b, y)| far(*a).cmp(&far(*b)).then(y.cmp(x))).map(|(i, _)| *i)
        };
        let any = points.iter().min_by_key(|(_, o)| *o)?.0;
        let one = self.far(farthest(&self.far(any))?);
        let other = self.far(farthest(&one)?);
        let away = |i: usize| one.get(i).copied().flatten().max(other.get(i).copied().flatten());
        let longest = points.iter().map(|(i, _)| away(*i)).max()?;
        points.iter().filter(|(i, _)| away(*i) == longest).min_by_key(|(_, o)| *o).map(|(i, _)| *i)
    }

    /// The net from point `start` on. A loop is walked round once: the line that would close it carries no wire.
    /// `outwards`: it runs from its source, so of ways that lead to equally many points the one straight on comes last.
    fn tree(&self, start: usize, outwards: bool) -> Tree {
        let n = self.nodes.len();
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut seen = vec![false; n];
        let mut met: Vec<(usize, Option<usize>)> = Vec::new();
        // The places being walked, each with how many of its ways are taken.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut enter = Some((start, None));
        loop {
            if let Some((i, from)) = enter.take() {
                if let Some(s) = seen.get_mut(i) {
                    *s = true;
                }
                met.push((i, from));
                open.push((i, 0));
            }
            let Some((i, taken)) = open.last_mut() else { break };
            let Some(e) = self.edges(*i).get(*taken) else {
                open.pop();
                continue;
            };
            *taken += 1;
            if seen.get(e.to) == Some(&false) {
                if let Some(v) = next.get_mut(*i) {
                    v.push(e.to);
                }
                enter = Some((e.to, Some(*i)));
            }
        }
        // How many points each way leads to before it passes one.
        let mut leads = vec![0_usize; n];
        for (i, from) in met.iter().rev() {
            let mine = if self.point(*i).is_some() { 1 } else { leads.get(*i).copied().unwrap_or_default() };
            if let Some(x) = leads.get_mut(*i) {
                *x = mine;
            }
            if let Some(x) = from.and_then(|f| leads.get_mut(f)) {
                *x += mine;
            }
        }
        let count = |i: &usize| leads.get(*i).copied().unwrap_or_default();
        let mut reached = vec![None; n];
        for (i, from) in met {
            if let Some(x) = reached.get_mut(i) {
                *x = from;
            }
        }
        for (i, v) in next.iter_mut().enumerate() {
            v.retain(|c| count(c) > 0);
            // A name joins pages: they stay in their order. At a T, the shorter way first.
            let pages: BTreeSet<usize> = self.edges(i).iter().map(|e| e.order.0.0).collect();
            if self.point(i).is_none() && pages.len() < 2 {
                let leaves = |to: usize| self.edges(i).iter().find(|e| e.to == to).map(|e| e.order.1);
                let back = reached.get(i).copied().flatten().and_then(leaves).filter(|_| outwards);
                // Opposite ways add up to three ([`way`]).
                v.sort_by_cached_key(|c| (count(c), back.zip(leaves(*c)).is_some_and(|(a, b)| a + b == 3)));
            }
        }
        let mut runs = Vec::new();
        let mut from = VecDeque::from([start]);
        while let Some(i) = from.pop_front() {
            let Some(p) = self.point(i) else { continue };
            for first in next.get(i).into_iter().flatten() {
                let mut to = Vec::new();
                let mut open = vec![*first];
                while let Some(x) = open.pop() {
                    match self.point(x) {
                        Some(t) => {
                            to.push(t);
                            from.push_back(x);
                        }
                        None => open.extend(next.get(x).into_iter().flatten().rev()),
                    }
                }
                runs.push(Run { from: p, to, first: [i, *first], is_earthing: false });
            }
        }
        Tree { runs, from: reached, next }
    }

    /// What `run` links, in the order it is linked. `room`: how many wires each point has room for beside its first;
    /// `core`: whether the wire between two points is a cable's core.
    fn units(
        &self, tree: &Tree, run: &Run, room: &dyn Fn(ConnectionPointId) -> usize, core: &dyn Fn(ConnectionPointId, ConnectionPointId) -> bool,
    ) -> Vec<Unit> {
        enum Item {
            /// What is reached at a place, and through it.
            At(usize),
            Unit(Unit),
        }
        let single = |t: ConnectionPointId| Item::Unit(Unit::point(t, 1 + room(t)));
        let next = |i: usize| tree.next.get(i).into_iter().flatten().copied();
        let from = |i: usize| tree.from.get(i).copied().flatten();
        // The straight line place `i` is on, when the walk goes along the whole of it.
        let line = |i: usize| {
            let line = self.straight.get(*self.line_at.get(&i)?)?;
            let ends = line.ends.map(|e| self.point(e));
            let [Some(a), Some(b)] = ends else { return None };
            let along: Vec<usize> = std::iter::once(line.ends[0]).chain(line.met.iter().map(|(i, _)| *i)).chain([line.ends[1]]).collect();
            let whole = along.windows(2).all(|w| matches!(w, [x, y] if from(*x) == Some(*y) || from(*y) == Some(*x)));
            (a != b && whole).then_some((line, along, [a, b]))
        };
        let mut out = Vec::new();
        let [start, first] = run.first;
        let mut open = vec![Item::At(first)];
        // A straight line from the run's own point has that point in its place on the line.
        if !line(first).is_some_and(|(l, _, _)| l.ends.contains(&start)) {
            out.push(Unit::point(run.from, 1 + room(run.from)));
        }
        while let Some(item) = open.pop() {
            let i = match item {
                Item::Unit(u) => {
                    out.push(u);
                    continue;
                }
                Item::At(i) => i,
            };
            if let Some(t) = self.point(i) {
                open.push(single(t));
                continue;
            }
            let Some((line, along, [a, b])) = line(i) else {
                open.extend(next(i).map(Item::At).collect::<Vec<_>>().into_iter().rev());
                continue;
            };
            let on: BTreeSet<usize> = along.into_iter().collect();
            // What lands on the line, from its first end on.
            let lands = |near: Option<bool>| -> Vec<Item> {
                let here = line.met.iter().filter(|(_, first)| near.is_none_or(|n| n == *first));
                here.flat_map(|(m, _)| next(*m)).filter(|c| !on.contains(c)).map(Item::At).collect()
            };
            // As `lands`, from its second end on.
            let back = |near: Option<bool>| -> Vec<Item> {
                let here = line.met.iter().rev().filter(|(_, first)| near.is_none_or(|n| n == *first));
                here.flat_map(|(m, _)| next(*m)).filter(|c| !on.contains(c)).map(Item::At).collect()
            };
            let ab = Item::Unit(Unit { points: [a, b], room: [room(a), room(b)] });
            let ba = Item::Unit(Unit { points: [b, a], room: [room(b), room(a)] });
            // The walk comes from the line's first end, or from what lands nearer to it.
            let from_first = start == line.ends[0] || (start != line.ends[1] && line.met.iter().any(|(m, first)| *m == i && *first));
            let own_end = line.ends.contains(&start);
            let mut items: Vec<Item> = Vec::new();
            match (room(a) > 0, room(b) > 0) {
                (false, false) if !core(a, b) => {
                    items.push(single(a));
                    items.extend(lands(None));
                    items.push(single(b));
                }
                (true, false) if own_end => {
                    items.push(ba);
                    items.extend(lands(None));
                }
                (true, false) => {
                    items.extend(back(None));
                    items.push(ab);
                }
                (false, true) if own_end => {
                    items.push(ab);
                    items.extend(back(None));
                }
                (false, true) => {
                    items.extend(lands(None));
                    items.push(ba);
                }
                _ if from_first => {
                    items.extend(back(Some(true)));
                    items.push(ab);
                    items.extend(back(Some(false)));
                }
                _ => {
                    items.extend(lands(Some(false)));
                    items.push(ba);
                    items.extend(lands(Some(true)));
                }
            }
            open.extend(items.into_iter().rev());
        }
        out
    }
}

/// The wires that link the points of `runs`, each from the point met first. Every run is linked by itself; a point on
/// several has one wire at least from each. `bar`: whether a point is
/// an earth bar; `units`: what a run links ([`Graph::units`]).
fn link(
    runs: &[Run], accepts: &dyn Fn(ConnectionPointId) -> usize, bar: &dyn Fn(ConnectionPointId) -> bool,
    units: &dyn Fn(&Run, &dyn Fn(ConnectionPointId) -> usize) -> Vec<Unit>,
) -> Vec<[ConnectionPointId; 2]> {
    // The room each point has left beside one wire for each of its runs.
    let mut on: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
    // When the walk meets each point.
    let mut rank: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
    for t in runs.iter().flat_map(|r| std::iter::once(r.from).chain(r.to.iter().copied())) {
        *on.entry(t).or_default() += 1;
        let next = rank.len();
        rank.entry(t).or_insert(next);
    }
    // The earth bars that have room for every other point of all their runs.
    let mut others: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
    for r in runs {
        std::iter::once(&r.from).chain(&r.to).for_each(|t| *others.entry(*t).or_default() += r.to.len());
    }
    let stars: BTreeSet<ConnectionPointId> = others.into_iter().filter(|(t, n)| bar(*t) && accepts(*t) >= *n).map(|(t, _)| t).collect();
    let mut room: BTreeMap<ConnectionPointId, usize> = on.iter().map(|(t, n)| (*t, accepts(*t).saturating_sub(*n))).collect();
    let mut wired: BTreeMap<ConnectionPointId, Vec<ConnectionPointId>> = BTreeMap::new();
    let start = runs.first().map(|r| r.from);
    // From the far runs back: what is left at a run's later points is of use to it alone, what is left at its first
    // point is also of use to the runs before.
    for run in runs.iter().rev() {
        let left = |t: &ConnectionPointId| room.get(t).copied().unwrap_or_default();
        let wanted = run.to.len().saturating_sub(1);
        let later: usize = run.to.iter().map(left).sum();
        let spare = left(&run.from);
        // The last run to be linked has no other to leave room for.
        let last = Some(run.from) == start && on.get(&run.from) == Some(&1);
        let first = if last || stars.contains(&run.from) { spare } else { spare.min(wanted.saturating_sub(later)) };
        let star = std::iter::once(&run.from).chain(&run.to).copied().find(|t| run.to.len() > 1 && !run.is_earthing && stars.contains(t));
        for [a, b] in linked(units(run, &|t| if t == run.from { first } else { left(&t) }), star) {
            wired.entry(a).or_default().push(b);
            wired.entry(b).or_default().push(a);
        }
        // This run's first point is a later point of the run before it.
        let here = wired.get(&run.from).map_or(0, Vec::len);
        let after = runs_left(&on, &run.from, here, accepts(run.from));
        room.insert(run.from, after);
        if let Some(n) = on.get_mut(&run.from) {
            *n = n.saturating_sub(1);
        }
    }
    // From the first point on, each wire as it is met.
    let mut out = Vec::new();
    let Some(start) = start else { return out };
    for v in wired.values_mut() {
        v.sort_by_key(|t| std::cmp::Reverse(rank.get(t).copied()));
    }
    let mut open: Vec<(ConnectionPointId, Option<ConnectionPointId>)> = vec![(start, None)];
    while let Some((t, from)) = open.pop() {
        out.extend(from.map(|f| [f, t]));
        open.extend(wired.remove(&t).into_iter().flatten().filter(|n| Some(*n) != from).map(|n| (n, Some(t))));
    }
    out
}

/// The room point `t` has once `wired` wires are on it and one of the runs `on` it is linked: one wire is kept for each
/// of the others.
fn runs_left(on: &BTreeMap<ConnectionPointId, usize>, t: &ConnectionPointId, wired: usize, accepts: usize) -> usize {
    accepts.saturating_sub(wired + on.get(t).map_or(0, |n| n.saturating_sub(1)))
}

/// The wires that link `units`: those with room for two are linked from one to the next; each of the others goes to the
/// nearest that has room left, or to the nearest when none has. With a `star`, every other goes to that point.
fn linked(mut units: Vec<Unit>, star: Option<ConnectionPointId>) -> Vec<[ConnectionPointId; 2]> {
    let mut out: Vec<[ConnectionPointId; 2]> = units.iter().map(|u| u.points).filter(|[a, b]| a != b).collect();
    if let Some((star, at)) = star.and_then(|t| Some((t, units.iter().position(|u| u.points.contains(&t))?))) {
        let to = units.iter_mut().enumerate().filter(|(i, _)| *i != at);
        out.extend(to.map(|(i, u)| [star, u.take(usize::from(i < at && u.points[0] != u.points[1]))]));
        return out;
    }
    let mut chain: BTreeSet<usize> = units.iter().enumerate().filter(|(_, u)| u.total() > 1).map(|(i, _)| i).collect();
    if chain.is_empty() {
        chain = (0..units.len()).collect();
    }
    // A wire between two units, the earlier one first: at its last point and at the other's first.
    let mut wire = |units: &mut [Unit], i: usize, j: usize| {
        let a = units.get_mut(i.min(j)).map(|u| u.take(usize::from(u.points[0] != u.points[1])));
        let b = units.get_mut(i.max(j)).map(|u| u.take(0));
        out.extend(a.zip(b).map(|(a, b)| [a, b]));
    };
    for (i, j) in chain.iter().zip(chain.iter().skip(1)) {
        wire(&mut units, *i, *j);
    }
    let mut open: BTreeSet<usize> = chain.iter().copied().filter(|i| units.get(*i).is_some_and(|u| u.total() > 0)).collect();
    let nearest = |of: &BTreeSet<usize>, i: usize| match (of.range(..i).next_back(), of.range(i..).next()) {
        (Some(a), Some(b)) => Some(if i - a <= b - i { *a } else { *b }),
        (a, b) => a.or(b).copied(),
    };
    for i in (0..units.len()).filter(|i| !chain.contains(i)) {
        let Some(to) = nearest(&open, i).or_else(|| nearest(&chain, i)) else { continue };
        wire(&mut units, i, to);
        if units.get(to).is_some_and(|u| u.total() == 0) {
            open.remove(&to);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(n: u128) -> ConnectionPointId {
        ConnectionPointId(n)
    }

    /// On runs made at random, every point is wired, by one wire fewer than there are points, and no point is over what
    /// it takes when the runs between them have room.
    #[test]
    fn a_point_is_over_only_where_there_is_no_other_way() {
        let (mut fits, mut over) = (0, 0);
        for seed in 1..3000_u64 {
            let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut pick = |n: u64| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state % n
            };
            let mut runs: Vec<Run> = Vec::new();
            let mut points = 1_u128;
            for _ in 0..1 + pick(3) {
                let from = t(1 + u128::from(pick(points as u64)));
                let to: Vec<_> = (0..1 + pick(3)).map(|k| t(points + 1 + u128::from(k))).collect();
                points += to.len() as u128;
                runs.push(Run { from, to, first: [0, 0], is_earthing: false });
            }
            if runs[0].from != t(1) {
                continue;
            }
            // As the walk meets them.
            let mut met: BTreeMap<_, usize> = BTreeMap::from([(t(1), 0)]);
            for r in &runs {
                for x in &r.to {
                    let n = met.len();
                    met.insert(*x, n);
                }
            }
            runs.sort_by_key(|r| met[&r.from]);
            let takes: BTreeMap<_, usize> = (1..=points).map(|p| (t(p), 1 + pick(5) as usize)).collect();
            let units = |r: &Run, room: &dyn Fn(ConnectionPointId) -> usize| {
                std::iter::once(r.from).chain(r.to.iter().copied()).map(|p| Unit::point(p, 1 + room(p))).collect()
            };
            let wires = link(&runs, &|p| takes[&p], &|p| takes[&p] > 2 && p.0 % 3 == 0, &units);
            assert_eq!(wires.len() as u128, points - 1, "seed {seed}");
            let mut joined = BTreeSet::from([t(1)]);
            for [a, b] in &wires {
                assert!(joined.contains(a) && joined.insert(*b), "seed {seed}: each goes on from a point already wired: {wires:?}");
            }
            let count = |wires: &[[ConnectionPointId; 2]]| {
                let mut n: BTreeMap<_, usize> = BTreeMap::new();
                wires.iter().flatten().for_each(|p| *n.entry(*p).or_default() += 1);
                n.iter().all(|(p, n)| *n <= takes[p])
            };
            // Every way to wire the runs, tried one by one.
            let mut ways: Vec<Vec<[ConnectionPointId; 2]>> = vec![Vec::new()];
            for r in &runs {
                let on: Vec<_> = std::iter::once(r.from).chain(r.to.iter().copied()).collect();
                let trees = trees(&on);
                ways = ways.iter().flat_map(|w| trees.iter().map(move |x| w.iter().chain(x).copied().collect())).collect();
            }
            let possible = ways.iter().any(|w| count(w));
            assert_eq!(count(&wires), possible, "seed {seed}: {wires:?} of {takes:?}");
            *(if possible { &mut fits } else { &mut over }) += 1;
        }
        assert!(fits > 100 && over > 100, "{fits} fit, {over} do not");
    }

    /// Every way to wire `on` with one wire fewer than its points.
    fn trees(on: &[ConnectionPointId]) -> Vec<Vec<[ConnectionPointId; 2]>> {
        let pairs: Vec<[ConnectionPointId; 2]> = on.iter().enumerate().flat_map(|(i, a)| on[i + 1..].iter().map(move |b| [*a, *b])).collect();
        (0..1_u32 << pairs.len())
            .filter(|m| m.count_ones() as usize == on.len() - 1)
            .map(|m| pairs.iter().enumerate().filter(|(i, _)| m & (1 << i) != 0).map(|(_, p)| *p).collect::<Vec<_>>())
            .filter(|w| {
                let mut seen = BTreeSet::from([on[0]]);
                for _ in on {
                    for [a, b] in w {
                        if seen.contains(a) || seen.contains(b) {
                            seen.extend([*a, *b]);
                        }
                    }
                }
                seen.len() == on.len()
            })
            .collect()
    }
}
