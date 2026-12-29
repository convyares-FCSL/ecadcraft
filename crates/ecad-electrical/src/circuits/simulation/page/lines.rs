//! The drawn lines of a page cut into pieces, with what runs along each.
//!
//! # Semantics
//! - A **piece** is what lies between two joints of a line. The wires along it are those whose way through the lines, from one of
//!   their points to the other, goes over it.
//! - An arrow that brings a potential in from elsewhere has no wire of its own. What comes in by the name of the potential is drawn
//!   along the way from the arrow to the point the potential comes in at.
//! - Where the lines go round in a loop it is not known which way a wire goes: nothing is said to run along those pieces.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::connectivity::line_runs::{Through, runs_of_net};
use ecad_model::{ConnectionPointId, Document, NetKey, PageId, Pt, Route, RouteEnd, RouteId, WireId};

use super::super::model::Point;
use super::super::read::{Is, Read};
use super::{Box2, Index};

/// How far from a line its label keeps clear of what else is drawn, in millimetres.
const LABEL_ROOM: f64 = 4.0;

/// What a current runs through: by its place among the wires or the joins of the circuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Via {
    Wire(usize),
    Join(usize),
}

/// Something that runs along a piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Along {
    pub(super) via: Via,
    /// It goes over the piece from its first point to its last, seen from the first end of what it is.
    pub(super) ahead: bool,
    /// Which of the steps of its way the piece is.
    pub(super) step: usize,
}

/// Where a label on a piece has the most room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Spot {
    pub(super) at: Pt,
    pub(super) upright: bool,
    /// The length of line that is free there.
    pub(super) free: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Piece {
    pub(super) route: RouteId,
    /// The same number for all lines that are joined to one another.
    pub(super) web: usize,
    pub(super) points: Vec<Pt>,
    pub(super) along: Vec<Along>,
    /// It is part of a loop.
    pub(super) looped: bool,
    /// The point of the circuit nearest along the lines. `None`: they lead to none.
    pub(super) near: Option<Point>,
    pub(super) net: Option<NetKey>,
    pub(super) spot: Option<Spot>,
}

/// One piece on the way of a wire, on whichever page.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Step {
    page: PageId,
    points: Vec<Pt>,
    /// No other wire goes along it, and it is no part of a loop.
    alone: bool,
    looped: bool,
}

/// The step of `way` where the wire shows that it is cut: the longest it has to itself, on page `on` when it is drawn there.
pub(super) fn cut_step(way: &[Step], on: Option<PageId>) -> Option<usize> {
    let mut best: Option<(usize, (bool, bool, f64))> = None;
    for (i, step) in way.iter().enumerate().filter(|(_, s)| !s.looped) {
        let rank = (Some(step.page) == on, step.alone, length(&step.points));
        let is_better = |(_, b): &(usize, (bool, bool, f64))| (rank.0, rank.1).cmp(&(b.0, b.1)).then(rank.2.total_cmp(&b.2)).is_gt();
        if best.as_ref().is_none_or(is_better) {
            best = Some((i, rank));
        }
    }
    best.map(|(i, _)| i)
}

fn length(points: &[Pt]) -> f64 {
    legs(points).map(|(a, b)| a.dist(b)).sum()
}

fn legs(points: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    points.iter().copied().zip(points.iter().copied().skip(1))
}

/// `points` in two halves of the same length, which meet at the place between them.
pub(super) fn halves(points: &[Pt]) -> Option<[Vec<Pt>; 2]> {
    let half = length(points) / 2.0;
    let mut walked = 0.0;
    for (i, (a, b)) in legs(points).enumerate() {
        let leg = a.dist(b);
        if leg > 0.0 && walked + leg >= half {
            let t = ((half - walked) / leg).clamp(0.0, 1.0);
            let middle = Pt::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
            let first = points.iter().copied().take(i + 1).chain([middle]).collect();
            return Some([first, [middle].into_iter().chain(points.iter().copied().skip(i + 1)).collect()]);
        }
        walked += leg;
    }
    None
}

/// The points of `route` from `from` to `to`, in millimetres along it.
fn stretch(route: &Route, from: f64, to: f64) -> Vec<Pt> {
    let at = |s: f64| route.point_at(s).map(|(.., p)| p);
    let mut out: Vec<Pt> = at(from).or(route.points.first().copied()).into_iter().collect();
    let mut walked = 0.0;
    for (a, b) in legs(&route.points) {
        walked += a.dist(b);
        if walked > from && walked < to {
            out.push(b);
        }
    }
    out.extend(at(to).or(route.points.last().copied()));
    out
}

/// The pieces of the lines on a page, and the way of each wire that goes along one of them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Lines {
    pub(super) pieces: Vec<Piece>,
    /// By the number of the lines it is drawn with ([`Piece::web`]) and its place in the circuit: a wire can be drawn twice.
    pub(super) ways: BTreeMap<(usize, usize), Vec<Step>>,
}

impl Lines {
    /// Those of `page`. A label keeps clear of `taken`.
    pub(super) fn of(doc: &Document, read: &Read, index: &Index, page: PageId, taken: &[Box2]) -> Lines {
        let mut out = Lines::default();
        let mut seen: BTreeSet<RouteId> = BTreeSet::new();
        let mut webs = 0;
        for r in doc.routes_on(page) {
            if seen.contains(&r) {
                continue;
            }
            let web = Web::of(doc, r);
            seen.extend(web.edges.iter().filter_map(|e| Some(e.drawn.as_ref()?.route)));
            webs += 1;
            if seen.insert(r) {
                // It leads to no point at all.
                let points = doc.routes().get(&r).map(|x| x.points.clone()).unwrap_or_default();
                out.pieces.push(Piece { route: r, web: webs, points, along: Vec::new(), looped: false, near: None, net: None, spot: None });
            }
            web.read_into(doc, read, index, (webs, page), &mut out);
        }
        for piece in &mut out.pieces {
            piece.spot = spot(&piece.points, taken);
        }
        out
    }
}

/// A piece of a drawn line, between two places.
struct Edge {
    ends: [usize; 2],
    /// `None`: its two ends are one place.
    drawn: Option<Drawn>,
}

struct Drawn {
    route: RouteId,
    from: f64,
    to: f64,
    looped: bool,
}

/// All lines joined to one another, on whichever pages, as places and what lies between them.
#[derive(Default)]
struct Web {
    edges: Vec<Edge>,
    places: usize,
    /// The place of each connection point the lines land on.
    at: BTreeMap<ConnectionPointId, usize>,
    /// How each place is reached from the one the walk began at: from where, over which edge, and how many edges away it is.
    from: Vec<Option<(usize, usize)>>,
    far: Vec<usize>,
}

impl Web {
    fn of(doc: &Document, start: RouteId) -> Web {
        let (joined, point) = joined(doc, start);
        let mut web = Web::default();
        let Some(point) = point else { return web };
        // With one point given as both ends of a wire, only the lines are read, and no wire along them.
        let runs = runs_of_net(doc, &[(WireId::from(0), [point, point])]);
        // Where each line is cut, with the place there.
        let mut cuts: BTreeMap<RouteId, Vec<(f64, usize)>> = BTreeMap::new();
        for (r, runs) in runs.iter().filter(|(r, _)| joined.contains(r)) {
            let Some(start) = runs.first() else { continue };
            let mut last = web.place();
            let places = cuts.entry(*r).or_default();
            places.push((start.from, last));
            for run in runs {
                let next = web.place();
                let drawn = Drawn { route: *r, from: run.from, to: run.to, looped: run.through == Through::Loop };
                web.edges.push(Edge { ends: [last, next], drawn: Some(drawn) });
                places.push((run.to, next));
                last = next;
            }
        }
        for (r, places) in &cuts {
            let Some(route) = doc.routes().get(r) else { continue };
            for (end, place) in route.ends.iter().zip([places.first(), places.last()]) {
                let Some((_, here)) = place else { continue };
                let there = match end {
                    RouteEnd::Free => None,
                    RouteEnd::Point(t) => Some(web.place_of(doc, *t)),
                    RouteEnd::On { route: on, at } => {
                        let along = doc.routes().get(on).and_then(|x| x.along(*at)).map(|(s, _)| s);
                        let near = |s: f64| cuts.get(on)?.iter().min_by(|a, b| (a.0 - s).abs().total_cmp(&(b.0 - s).abs())).map(|(_, p)| *p);
                        along.and_then(near)
                    }
                };
                web.edges.extend(there.map(|there| Edge { ends: [*here, there], drawn: None }));
            }
        }
        web.walk();
        web
    }

    fn place(&mut self) -> usize {
        self.places += 1;
        self.places - 1
    }

    /// The place of point `t`: all points of one name are one.
    fn place_of(&mut self, doc: &Document, t: ConnectionPointId) -> usize {
        if let Some(place) = self.at.get(&t) {
            return *place;
        }
        let place = self.place();
        self.at.insert(t, place);
        for other in doc.named_points(t).into_iter().flatten() {
            self.at.insert(other, place);
        }
        place
    }

    fn around(&self) -> Vec<Vec<(usize, usize)>> {
        let mut around = vec![Vec::new(); self.places];
        for (i, e) in self.edges.iter().enumerate() {
            let [a, b] = e.ends;
            for (here, there) in [(a, b), (b, a)] {
                if let Some(x) = around.get_mut(here) {
                    x.push((there, i));
                }
            }
        }
        around
    }

    fn walk(&mut self) {
        let around = self.around();
        self.from = vec![None; self.places];
        self.far = vec![0; self.places];
        let mut seen = vec![false; self.places];
        for root in 0..self.places {
            let mut next = VecDeque::from([(root, None, 0)]);
            while let Some((here, from, far)) = next.pop_front() {
                match seen.get_mut(here) {
                    Some(seen) if !*seen => *seen = true,
                    _ => continue,
                }
                if let (Some(f), Some(d)) = (self.from.get_mut(here), self.far.get_mut(here)) {
                    (*f, *d) = (from, far);
                }
                next.extend(around.get(here).into_iter().flatten().map(|(there, edge)| (*there, Some((here, *edge)), far + 1)));
            }
        }
    }

    /// The drawn edges from place `a` to place `b` in order, and whether each is gone over from its first end to its second.
    /// Nothing when no line joins them.
    fn way(&self, a: usize, b: usize) -> Vec<(usize, bool)> {
        let (mut up, mut down) = (Vec::new(), Vec::new());
        let (mut x, mut y) = (a, b);
        while x != y {
            let far = |p: usize| self.far.get(p).copied().unwrap_or_default();
            let is_x = far(x) >= far(y);
            let Some((to, edge)) = self.from.get(if is_x { x } else { y }).copied().flatten() else { return Vec::new() };
            let Some(e) = self.edges.get(edge) else { return Vec::new() };
            if is_x {
                up.push((edge, e.ends[0] == x));
                x = to;
            } else {
                down.push((edge, e.ends[1] == y));
                y = to;
            }
        }
        up.extend(down.into_iter().rev());
        up.retain(|(edge, _)| self.edges.get(*edge).is_some_and(|e| e.drawn.is_some()));
        up
    }

    /// The point of the circuit nearest to each place.
    fn near(&self, doc: &Document, read: &Read) -> Vec<Option<Point>> {
        let is_device = |t: ConnectionPointId| doc.connection_points().get(&t).is_some_and(|x| x.device().is_some());
        let has_device = self.at.keys().any(|t| is_device(*t));
        let of = self.at.iter().filter(|(t, _)| !has_device || is_device(**t));
        let mut next: VecDeque<(usize, Point)> = of.filter_map(|(t, place)| Some((*place, read.point_of(*t)?))).collect();
        let around = self.around();
        let mut near = vec![None; self.places];
        while let Some((here, point)) = next.pop_front() {
            if let Some(x) = near.get_mut(here).filter(|x| x.is_none()) {
                *x = Some(point);
                next.extend(around.get(here).into_iter().flatten().map(|(there, _)| (*there, point)));
            }
        }
        near
    }

    /// What runs along these lines, each with the places it goes from and to.
    fn runs(&self, doc: &Document, read: &Read, index: &Index) -> BTreeMap<Via, [usize; 2]> {
        let mut out = BTreeMap::new();
        let place = |p: Point| if let Some(Is::Point(t)) = read.points.get(p) { self.at.get(t).copied() } else { None };
        for (t, here) in &self.at {
            let Some(p) = read.point_of(*t) else { continue };
            for w in index.wires_at(p) {
                if let Some([Some(a), Some(b)]) = read.circuit.wires.get(*w).map(|x| x.ends.map(place)) {
                    out.insert(Via::Wire(*w), [a, b]);
                }
            }
            for j in index.joins_at(p) {
                let Some(ends) = read.circuit.joins.get(*j) else { continue };
                if index.is_busbar(*j) {
                    if let [Some(a), Some(b)] = ends.map(place) {
                        out.insert(Via::Join(*j), [a, b]);
                    }
                    continue;
                }
                let other = if ends[0] == p { ends[1] } else { ends[0] };
                if !comes_by_name(doc, read, p, other) {
                    continue;
                }
                let arrow = index.joins_at(p).iter().filter_map(|k| {
                    let [a, b] = *read.circuit.joins.get(*k)?;
                    let Some(Is::Point(x)) = read.points.get(if a == p { b } else { a }) else { return None };
                    doc.connection_points().get(x)?.device().is_none().then(|| self.at.get(x).copied())?
                });
                if let Some(arrow) = arrow.min() {
                    out.insert(Via::Join(*j), if ends[0] == p { [*here, arrow] } else { [arrow, *here] });
                }
            }
        }
        out
    }

    fn read_into(&self, doc: &Document, read: &Read, index: &Index, (web, page): (usize, PageId), out: &mut Lines) {
        let net = self.at.keys().find_map(|t| doc.connectivity().net_of_connection_point(*t));
        let mut along: BTreeMap<usize, Vec<Along>> = BTreeMap::new();
        let mut ways = Vec::new();
        for (via, [a, b]) in self.runs(doc, read, index) {
            let way = self.way(a, b);
            for (step, (edge, ahead)) in way.iter().enumerate() {
                along.entry(*edge).or_default().push(Along { via, ahead: *ahead, step });
            }
            if let Via::Wire(w) = via {
                ways.push((w, way));
            }
        }
        let is_wire = |a: &&Along| matches!(a.via, Via::Wire(_));
        let route = |d: &Drawn| doc.routes().get(&d.route);
        for (w, way) in ways {
            let steps: Vec<Step> = way
                .iter()
                .filter_map(|(edge, _)| {
                    let d = self.edges.get(*edge)?.drawn.as_ref()?;
                    let points = stretch(route(d)?, d.from, d.to);
                    let alone = along.get(edge).is_some_and(|a| a.iter().filter(is_wire).count() == 1);
                    Some(Step { page: route(d)?.page, points, alone, looped: d.looped })
                })
                .collect();
            if steps.iter().any(|s| s.page == page) {
                out.ways.insert((web, w), steps);
            }
        }
        let near = self.near(doc, read);
        for (i, e) in self.edges.iter().enumerate() {
            let Some(d) = &e.drawn else { continue };
            let Some(route) = route(d).filter(|r| r.page == page) else { continue };
            out.pieces.push(Piece {
                route: d.route,
                web,
                points: stretch(route, d.from, d.to),
                along: if d.looped { Vec::new() } else { along.remove(&i).unwrap_or_default() },
                looped: d.looped,
                near: near.get(e.ends[0]).copied().flatten(),
                net,
                spot: None,
            });
        }
    }
}

/// Whether what joins point `p` to `other` is the name of a potential, and nothing that is drawn there.
fn comes_by_name(doc: &Document, read: &Read, p: Point, other: Point) -> bool {
    let point = |p: Point| match read.points.get(p) {
        Some(Is::Point(t)) => doc.connection_points().get(t).map(|x| (*t, x.device())),
        Some(Is::Potential(_)) | None => None,
    };
    if let Some(Is::Potential(_)) = read.points.get(other) {
        return true;
    }
    let (Some((a, Some(of_a))), Some((b, Some(of_b)))) = (point(p), point(other)) else { return false };
    let net = |t| doc.connectivity().net_of_connection_point(t);
    of_a != of_b && net(a) != net(b)
}

/// The lines joined to line `start` at a joint or by the name of an arrow, itself included, and a point one of them lands on. Lines that
/// meet at a point of a device are not joined: there one wire ends and another begins.
fn joined(doc: &Document, start: RouteId) -> (BTreeSet<RouteId>, Option<ConnectionPointId>) {
    let (mut open, mut seen, mut point) = (vec![start], BTreeSet::new(), None);
    while let Some(r) = open.pop() {
        if !seen.insert(r) {
            continue;
        }
        for end in doc.routes().get(&r).into_iter().flat_map(|x| x.ends) {
            match end {
                RouteEnd::Point(t) => {
                    point = point.or(Some(t));
                    open.extend(doc.named_points(t).into_iter().flatten().flat_map(|t| doc.routes_at(t)));
                }
                RouteEnd::On { route, .. } => open.push(route),
                RouteEnd::Free => {}
            }
        }
        open.extend(doc.tees_of(r));
    }
    (seen, point)
}

/// Where the line through `points` is free of the boxes `taken` for the longest, and else the middle of its longest leg.
fn spot(points: &[Pt], taken: &[Box2]) -> Option<Spot> {
    let mut best: Option<Spot> = None;
    let mut longest: Option<(f64, Pt, Pt)> = None;
    for (a, b) in legs(points) {
        let leg = a.dist(b);
        if leg.is_nan() || leg <= 0.0 {
            continue;
        }
        if longest.is_none_or(|(l, ..)| leg > l) {
            longest = Some((leg, a, b));
        }
        let on = |s: f64| Pt::new(a.x + (b.x - a.x) * s / leg, a.y + (b.y - a.y) * s / leg);
        // What each box takes of the leg.
        let mut hidden: Vec<(f64, f64)> = taken.iter().filter_map(|x| covered(a, b, leg, *x)).collect();
        hidden.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut free_from = 0.0;
        for (from, to) in hidden.into_iter().chain([(leg, leg)]) {
            if best.is_none_or(|s| from - free_from > s.free) && from > free_from {
                let at = on(f64::midpoint(free_from, from));
                best = Some(Spot { at, upright: (b.y - a.y).abs() > (b.x - a.x).abs(), free: from - free_from });
            }
            free_from = f64::max(free_from, to);
        }
    }
    best.or_else(|| {
        let (_, a, b) = longest?;
        let at = Pt::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y));
        Some(Spot { at, upright: (b.y - a.y).abs() > (b.x - a.x).abs(), free: 0.0 })
    })
}

/// From where to where the leg `a` to `b`, `leg` long, lies in `taken` or too near it for a label.
fn covered(a: Pt, b: Pt, leg: f64, taken: Box2) -> Option<(f64, f64)> {
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (p, d, lo, hi) in [(a.x, b.x - a.x, taken.lo.x, taken.hi.x), (a.y, b.y - a.y, taken.lo.y, taken.hi.y)] {
        let (lo, hi) = (lo - LABEL_ROOM, hi + LABEL_ROOM);
        if d.abs() < 1e-9 {
            if p < lo || p > hi {
                return None;
            }
            continue;
        }
        let (s, t) = ((lo - p) / d, (hi - p) / d);
        (from, to) = (from.max(s.min(t)), to.min(s.max(t)));
    }
    (from < to).then_some((from * leg, to * leg))
}
