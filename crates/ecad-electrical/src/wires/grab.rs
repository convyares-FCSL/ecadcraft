//! Grab: what happens to the wires on a page when symbols are moved with their wires joined.
//!
//! # Semantics
//! - A line between two moved points moves whole. A line with one end on a moved point is drawn again, and keeps the shape
//!   it has where that fits: its corners slide, so it stays square and straight where it can.
//! - Where the shape does not fit (it would run through a symbol, along another wire or back over itself), the line takes
//!   the run a new wire would ([`super::router`]), with as few crossings as there is a choice of.
//! - A line that other lines land on is drawn again only as far as the first T, so the lines beyond it stay. A T goes with
//!   the moved symbol when everything behind it moved too, and slides along its line when that keeps its branch straight, or
//!   to a corner of it when that saves the branch a bend; a middle leg of the line goes in line with a branch the same way. The T's of a line keep their order, and after a small move each is
//!   still nearer to the end of the line it was nearer to, so the wires between the connection points stay the ones they
//!   were ([`ecad_model::connectivity`]).
//! - Every line keeps its ends: a grab joins and parts nothing. A label or a cable length moved by hand stays on its leg.
//!
//! # Cost
//! In proportion to the lines that follow and what is drawn near them, with the page read once.
//!
//! Excludes: moving the symbols themselves, cutting or joining lines, and tidying lines nothing moved ([`super::tidy`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use ecad_model::{ConnectionPointId, Document, PageId, Pt, RepresentationId, Route, RouteEnd, RouteId};

use super::placing::CLEAR_OF_BODY;
use super::router::{self, Obstacles};

/// Within this distance two coordinates are one.
const EPS: f64 = 1e-6;
/// The least space kept between two T's that move along a line, and between one and a corner, in millimetres.
pub(super) const TEE_SPACE: f64 = CLEAR_OF_BODY / 2.0;
/// A run that crosses another wire counts this many millimetres longer.
pub(super) const CROSSING_MM: f64 = 15.0;
/// Leaving a connection point the way the line left it counts as this much run, in millimetres: two corners.
const AS_BEFORE_MM: f64 = 2.0 * router::CORNER_MM;
/// Moving T's that could stay where they are counts as this much run, in millimetres.
const MOVED_TEES_MM: f64 = 30.0;
/// Up to this far, across and up, a move is small: the T's of the lines it draws again stay nearer to the same end.
const SMALL_MOVE_MM: f64 = 10.0;
/// A run through a symbol or along a wire is taken only when there is no other.
const NOT_CLEAR_MM: f64 = 1e6;
/// A line with more T's than this is not tried with its middle legs in line with their branches.
const MOST_LINED_UP: usize = 8;
/// The size of a cell of the page the lines and symbols are filed in, in millimetres.
const CELL_MM: f64 = 20.0;
/// Most cells one thing is filed in, or one look goes through.
const MAX_CELLS: usize = 4096;

/// What is moved on a page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Carried {
    /// How far each moved connection point goes.
    pub points: BTreeMap<ConnectionPointId, Pt>,
    /// The symbols that move, and how far.
    pub symbols: BTreeMap<RepresentationId, Pt>,
}

/// The lines of `page` in `doc` that change when `carried` moves, as they are afterwards.
pub fn plan(doc: &Document, page: PageId, carried: &Carried) -> BTreeMap<RouteId, Route> {
    let moving = |t: &ConnectionPointId| carried.points.get(t).is_some_and(|d| !still(*d));
    let first: BTreeSet<RouteId> = carried
        .points
        .keys()
        .filter(|t| moving(t))
        .flat_map(|t| doc.routes_at(*t))
        .filter(|r| doc.routes().get(r).is_some_and(|x| x.page == page))
        .collect();
    if first.is_empty() {
        return BTreeMap::new();
    }
    let (field, body) = read_page(doc, page, carried, &first);
    let mut p = Planner { doc, page, carried, after: BTreeMap::new(), tee_at: HashMap::new(), wants: HashMap::new(), field, body };
    for r in p.order(&first) {
        p.route(r, &first);
    }
    p.after
}

/// The lines of `page` that change when `carried` slides along them: each keeps every corner, and only the ends on moved
/// points go. A number or a length placed by hand keeps its place on the page where its line still reaches it, else it
/// goes to the nearest place on the line. The caller keeps the slide short of the first corner and junction.
pub fn slide(doc: &Document, page: PageId, carried: &Carried) -> BTreeMap<RouteId, Route> {
    let lines: BTreeSet<RouteId> = carried.points.iter().filter(|(_, d)| !still(**d)).flat_map(|(t, _)| doc.routes_at(*t)).collect();
    let mut out = BTreeMap::new();
    for (r, was) in lines.into_iter().filter_map(|r| Some((r, doc.routes().get(&r).filter(|x| x.page == page)?))) {
        let mut now = was.clone();
        now.points = simple(&was.points);
        let by = |i: usize| was.ends.get(i).and_then(|e| e.point()).and_then(|t| carried.points.get(&t).copied()).unwrap_or_default();
        let (a, b) = (by(0), by(1));
        if let Some(p) = now.points.first_mut() {
            *p = add(*p, a);
        }
        if let Some(p) = now.points.last_mut() {
            *p = add(*p, b);
        }
        let kept = |s: f64| was.point_at(s).and_then(|(_, _, p)| now.along(p)).map_or(s, |(s, _)| s);
        let (labels, cable) = (was.label_at.iter().map(|s| kept(*s)).collect(), was.length_at.map(kept));
        (now.label_at, now.length_at) = (labels, cable);
        if now != *was {
            out.insert(r, now);
        }
    }
    out
}

fn add(p: Pt, d: Pt) -> Pt {
    Pt::new(p.x + d.x, p.y + d.y)
}

fn minus(a: Pt, b: Pt) -> Pt {
    Pt::new(a.x - b.x, a.y - b.y)
}

fn still(d: Pt) -> bool {
    d.x.abs() < EPS && d.y.abs() < EPS
}

pub(super) fn same(a: Pt, b: Pt) -> bool {
    still(minus(a, b))
}

fn level(a: Pt, b: Pt) -> bool {
    (a.y - b.y).abs() < EPS
}

fn upright(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() < EPS
}

/// The way from `a` to `b`, as -1, 0 or 1 across and up.
pub(super) fn way(a: Pt, b: Pt) -> (i8, i8) {
    let sign = |v: f64| if v > EPS { 1 } else { -i8::from(v < -EPS) };
    (sign(b.x - a.x), sign(b.y - a.y))
}

/// `path` without points that are no corner.
pub fn simple(path: &[Pt]) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::with_capacity(path.len());
    for p in path {
        if out.last().is_some_and(|q| same(*q, *p)) {
            continue;
        }
        if let [.., a, b] = out.as_slice()
            && ((level(*a, *b) && level(*b, *p)) || (upright(*a, *b) && upright(*b, *p)))
            && way(*a, *b) == way(*b, *p)
        {
            out.pop();
        }
        out.push(*p);
    }
    out
}

pub(super) fn length(path: &[Pt]) -> f64 {
    path.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// How far along `path` its place nearest `at` is.
pub(super) fn along(path: &[Pt], at: Pt) -> f64 {
    let (mut walked, mut best) = (0.0, (f64::INFINITY, 0.0));
    for w in path.windows(2) {
        let (q, d) = super::placing::on_segment(at, w[0], w[1]);
        if d < best.0 - 1e-9 {
            best = (d, walked + w[0].dist(q));
        }
        walked += w[0].dist(w[1]);
    }
    best.1
}

/// The ways `path` leaves its place `at`: back along it and on.
fn ways(path: &[Pt], at: Pt) -> Option<[(i8, i8); 2]> {
    let s = along(path, at);
    let near = |d: f64| place(path, s + d).map(|p| way(at, p));
    near(-10.0 * EPS).zip(near(10.0 * EPS)).map(|(a, b)| [a, b])
}

/// The place `s` along `path`.
pub(super) fn place(path: &[Pt], s: f64) -> Option<Pt> {
    let mut left = s.max(0.0);
    for w in path.windows(2) {
        let len = w[0].dist(w[1]);
        if len > 0.0 && left <= len {
            let k = left / len;
            return Some(Pt::new(w[0].x + (w[1].x - w[0].x) * k, w[0].y + (w[1].y - w[0].y) * k));
        }
        left -= len;
    }
    path.last().copied()
}

/// The part of `path` between the places `from` and `to` along it.
pub(super) fn part(path: &[Pt], from: f64, to: f64) -> Vec<Pt> {
    let mut out: Vec<Pt> = place(path, from).into_iter().collect();
    let mut walked = 0.0;
    for w in path.windows(2) {
        walked += w[0].dist(w[1]);
        if walked > from + EPS && walked < to - EPS {
            out.push(w[1]);
        }
    }
    out.extend(place(path, to));
    out
}

/// `path` with its ends moved by `da` and `db` and its corners slid so that every piece stays level or upright.
fn slid(path: &[Pt], da: Pt, db: Pt) -> Vec<Pt> {
    let mut v = path.to_vec();
    let n = v.len();
    let mut take = |i: usize, end: usize, d: Pt| {
        let (Some(p), Some(q)) = (path.get(end), path.get(i)) else { return };
        let is_level = level(*p, *q);
        if let Some(c) = v.get_mut(i) {
            if is_level { c.y = p.y + d.y } else { c.x = p.x + d.x }
        }
    };
    if n > 2 {
        take(1, 0, da);
        take(n - 2, n - 1, db);
    }
    if let Some(p) = v.first_mut() {
        *p = add(*p, da);
    }
    if let Some(p) = v.last_mut() {
        *p = add(*p, db);
    }
    simple(&v)
}

/// A thing on the page a line keeps clear of.
#[derive(Debug, Clone, Copy)]
enum Thing {
    Body(Pt, Pt),
    /// A straight piece of a line.
    Run(RouteId, Pt, Pt),
    /// A corner or an end of a line; for an end on another line, that line.
    Vertex(RouteId, Pt, Option<RouteId>),
}

/// The symbols and lines of the page, filed by where they are.
#[derive(Default)]
pub(super) struct Field {
    things: Vec<Option<Thing>>,
    cells: HashMap<(i64, i64), Vec<usize>>,
    of_route: HashMap<RouteId, Vec<usize>>,
}

/// The cells the box from `a` to `b` covers.
fn cells(a: Pt, b: Pt) -> impl Iterator<Item = (i64, i64)> {
    let cell = |v: f64| (v / CELL_MM).floor() as i64;
    let (x0, x1, y0, y1) = (cell(a.x.min(b.x)), cell(a.x.max(b.x)), cell(a.y.min(b.y)), cell(a.y.max(b.y)));
    (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y))).take(MAX_CELLS)
}

impl Field {
    fn file(&mut self, t: Thing) {
        let (a, b) = match t {
            Thing::Body(a, b) | Thing::Run(_, a, b) => (a, b),
            Thing::Vertex(_, p, _) => (p, p),
        };
        if !a.is_finite() || !b.is_finite() {
            return;
        }
        let i = self.things.len();
        if let Thing::Run(r, ..) | Thing::Vertex(r, ..) = t {
            self.of_route.entry(r).or_default().push(i);
        }
        for c in cells(a, b) {
            self.cells.entry(c).or_default().push(i);
        }
        self.things.push(Some(t));
    }

    /// Files line `r` as it is now, in place of what was filed of it.
    pub(super) fn file_route(&mut self, r: RouteId, route: &Route) {
        for i in self.of_route.remove(&r).unwrap_or_default() {
            if let Some(t) = self.things.get_mut(i) {
                *t = None;
            }
        }
        for w in route.points.windows(2) {
            self.file(Thing::Run(r, w[0], w[1]));
        }
        let last = route.points.len().saturating_sub(1);
        for (i, p) in route.points.iter().enumerate() {
            let end = if i == 0 {
                route.ends[0]
            } else if i == last {
                route.ends[1]
            } else {
                RouteEnd::Free
            };
            self.file(Thing::Vertex(r, *p, end.route()));
        }
    }

    /// What line `r` keeps clear of in the box from `lo` to `hi`: lines are given as far as they lie in it. The leg by which
    /// each of `tees` comes to the line goes where the line goes, so it is not in the way.
    pub(super) fn near(&self, r: RouteId, tees: &[Tee], lo: Pt, hi: Pt) -> Obstacles {
        let lands: HashMap<RouteId, Pt> = tees.iter().map(|t| (t.route, t.at)).collect();
        let mut o = Obstacles::default();
        let mut seen: HashSet<usize> = HashSet::new();
        let inside = |p: Pt| Pt::new(p.x.clamp(lo.x, hi.x), p.y.clamp(lo.y, hi.y));
        for i in cells(lo, hi).filter_map(|c| self.cells.get(&c)).flatten() {
            if !seen.insert(*i) {
                continue;
            }
            #[cfg(feature = "test-counts")]
            crate::dev::count_box();
            match self.things.get(*i).copied().flatten() {
                Some(Thing::Body(a, b)) => o.bodies.push((a, b)),
                Some(Thing::Run(x, a, b)) if x != r && lands.get(&x).is_none_or(|at| !same(*at, a) && !same(*at, b)) => {
                    if level(a, b) || upright(a, b) {
                        let (c, d) = (inside(a), inside(b));
                        // A piece beside the box has no part in it.
                        if (level(a, b) && level(a, c)) || (upright(a, b) && upright(a, c)) {
                            o.runs.push((c, d));
                        }
                    } else {
                        o.runs.push((a, b));
                    }
                }
                Some(Thing::Vertex(x, p, on)) if x != r && on != Some(r) => o.vertices.push(p),
                _ => {}
            }
        }
        o
    }
}

/// One end of a stretch of line that is drawn again.
#[derive(Clone, Copy, Default)]
struct Stop {
    by: Pt,
    /// The symbol its point is on, where it is afterwards.
    body: Option<(Pt, Pt)>,
    /// The line runs on through this end, so it reaches it the way it did.
    runs_on: bool,
}

/// A line that lands on the one being planned.
#[derive(Clone, Copy)]
pub(super) struct Tee {
    route: RouteId,
    end: usize,
    pub(super) at: Pt,
    /// How far along the line it lands.
    pub(super) s: f64,
}

/// The symbols of `page`, those `carried` where they are afterwards, and its lines but `moving`, filed; and the symbol each
/// point is on.
pub(super) fn read_page(
    doc: &Document, page: PageId, carried: &Carried, moving: &BTreeSet<RouteId>,
) -> (Field, HashMap<ConnectionPointId, (Pt, Pt)>) {
    let (mut field, mut body) = (Field::default(), HashMap::new());
    let mut boxes: HashMap<RepresentationId, (Pt, Pt)> = HashMap::new();
    for (id, r) in doc.representations_on(page) {
        if let Some((def, placement)) = crate::devices::tags::rep_definition(doc, r)
            && let Some((a, b)) = crate::devices::texts::placed_box(def, &placement)
        {
            let by = carried.symbols.get(&id).copied().unwrap_or_default();
            let now = (add(a, by), add(b, by));
            boxes.insert(id, now);
            field.file(Thing::Body(now.0, now.1));
        }
    }
    for (t, rep, _) in ecad_model::connectivity::derive::connection_point_positions(doc, page) {
        if let Some(b) = boxes.get(&rep) {
            body.entry(t).or_insert(*b);
        }
    }
    for r in doc.routes_on(page).filter(|r| !moving.contains(r)) {
        if let Some(route) = doc.routes().get(&r) {
            field.file_route(r, route);
        }
    }
    (field, body)
}

/// The ends that land on line `r`, drawn along `path`, from its first point on.
pub(super) fn tees_on(doc: &Document, r: RouteId, path: &[Pt]) -> Vec<Tee> {
    let mut out = Vec::new();
    for t in doc.tees_of(r) {
        let Some(route) = doc.routes().get(&t) else { continue };
        for (end, e) in route.ends.iter().enumerate() {
            if let RouteEnd::On { route: h, at } = e
                && *h == r
            {
                out.push(Tee { route: t, end, at: *at, s: along(path, *at) });
            }
        }
    }
    out.sort_by(|a, b| a.s.total_cmp(&b.s).then(a.route.cmp(&b.route)));
    out
}

struct Planner<'a> {
    doc: &'a Document,
    page: PageId,
    carried: &'a Carried,
    after: BTreeMap<RouteId, Route>,
    /// Where an end that lands on a line lies now, for the lines gone through.
    tee_at: HashMap<(RouteId, usize), Pt>,
    /// Whether everything behind an end that lands on a line moved.
    wants: HashMap<(RouteId, usize), bool>,
    field: Field,
    /// The symbol each point is on, where it is afterwards.
    body: HashMap<ConnectionPointId, (Pt, Pt)>,
}

impl<'a> Planner<'a> {
    /// The lines to go through, each after the lines it lands on: the ones on moved points, the lines they land on, and the
    /// lines that land on any that may change.
    fn order(&self, first: &BTreeSet<RouteId>) -> Vec<RouteId> {
        let mut all = first.clone();
        let mut todo: Vec<RouteId> = first.iter().copied().collect();
        while let Some(r) = todo.pop() {
            for t in self.doc.tees_of(r) {
                if all.insert(t) {
                    todo.push(t);
                }
            }
        }
        let hosts = |r: &RouteId| self.doc.routes().get(r).into_iter().flat_map(|x| x.ends.iter().filter_map(|e| e.route()));
        all.extend(first.iter().flat_map(hosts).collect::<Vec<_>>());
        let mut waits: BTreeMap<RouteId, usize> = all.iter().map(|r| (*r, hosts(r).filter(|h| all.contains(h)).count())).collect();
        // From the left and the top, so that lines side by side are given their places in the order they lie.
        let mut ready: Vec<RouteId> = waits.iter().filter(|(_, n)| **n == 0).map(|(r, _)| *r).collect();
        let from = |r: &RouteId| self.doc.routes().get(r).and_then(|x| x.points.first().copied()).unwrap_or_default();
        ready.sort_by(|a, b| from(a).x.total_cmp(&from(b).x).then(from(b).y.total_cmp(&from(a).y)).then(a.cmp(b)));
        let mut ready: VecDeque<RouteId> = ready.into();
        let mut out = Vec::with_capacity(all.len());
        while let Some(r) = ready.pop_front() {
            waits.remove(&r);
            out.push(r);
            for t in self.doc.tees_of(r) {
                let lands = hosts(&t).filter(|h| *h == r).count();
                if let Some(n) = waits.get_mut(&t)
                    && *n > 0
                {
                    *n = n.saturating_sub(lands);
                    if *n == 0 {
                        ready.push_back(t);
                    }
                }
            }
        }
        // Lines that land on each other in a ring have no first one.
        out.extend(waits.into_keys());
        out
    }

    /// How far end `i` of `route` (line `r`) goes; `None` for a free end, which goes with the rest.
    fn moved_end(&self, r: RouteId, route: &Route, i: usize) -> Option<Pt> {
        let end = if i == 0 { route.points.first() } else { route.points.last() };
        match route.ends.get(i)? {
            RouteEnd::Point(t) => Some(self.carried.points.get(t).copied().unwrap_or_default()),
            RouteEnd::On { .. } => Some(self.tee_at.get(&(r, i)).zip(end).map_or_else(Pt::default, |(now, was)| minus(*now, *was))),
            RouteEnd::Free => None,
        }
    }

    fn tees(&self, r: RouteId, path: &[Pt]) -> Vec<Tee> {
        tees_on(self.doc, r, path)
    }

    /// Whether every connection point behind the landing of line `r`'s end `end` moved, and there is one.
    fn all_moved(&mut self, r: RouteId, end: usize) -> bool {
        if let Some(w) = self.wants.get(&(r, end)) {
            return *w;
        }
        // The lines met on the way, each known only when what is behind it is.
        let mut todo = vec![(r, end, false)];
        let mut found: HashMap<(RouteId, usize), Option<bool>> = HashMap::new();
        while let Some((x, from, back)) = todo.pop() {
            let Some(route) = self.doc.routes().get(&x) else { continue };
            let behind: Vec<(RouteId, usize)> = self
                .doc
                .tees_of(x)
                .flat_map(|t| {
                    self.doc
                        .routes()
                        .get(&t)
                        .into_iter()
                        .flat_map(move |y| (0..2).filter(move |i| y.ends[*i].route() == Some(x)).map(move |i| (t, i)))
                })
                .collect();
            if !back {
                if found.contains_key(&(x, from)) {
                    continue;
                }
                found.insert((x, from), None);
                todo.push((x, from, true));
                todo.extend(behind.iter().map(|(t, i)| (*t, *i, false)));
                continue;
            }
            // The far end: a point that moved or not, a line it lands on (which stays), or nothing.
            let far = match route.ends.get(1 - from.min(1)) {
                Some(RouteEnd::Point(t)) => Some(self.carried.points.get(t).is_some_and(|d| !still(*d))),
                Some(RouteEnd::On { .. }) => Some(false),
                _ => None,
            };
            let known = std::iter::once(far).chain(behind.iter().map(|b| found.get(b).copied().flatten())).flatten();
            let all = known.fold(None, |all: Option<bool>, w| Some(all.unwrap_or(true) && w));
            found.insert((x, from), all);
        }
        self.wants.extend(found.into_iter().map(|(k, w)| (k, w.unwrap_or(false))));
        self.wants.get(&(r, end)).copied().unwrap_or(false)
    }

    /// Plans line `r`: its path, and where the lines on it land.
    fn route(&mut self, r: RouteId, first: &BTreeSet<RouteId>) {
        let Some(route) = self.doc.routes().get(&r).filter(|x| x.page == self.page) else { return };
        let old = simple(&route.points);
        let tees = self.tees(r, &old);
        let ends = [self.moved_end(r, route, 0), self.moved_end(r, route, 1)];
        let by = [ends[0].or(ends[1]).unwrap_or_default(), ends[1].or(ends[0]).unwrap_or_default()];
        let changed = by.iter().any(|d| !still(*d));
        let (mut path, mut at) = if !changed || old.len() < 2 {
            (old.clone(), tees.iter().map(|t| t.s).collect())
        } else if same(by[0], by[1]) {
            (old.iter().map(|p| add(*p, by[0])).collect(), tees.iter().map(|t| t.s).collect())
        } else {
            self.redrawn(r, route, &old, by, &tees)
        };
        if changed || tees.iter().any(|t| first.contains(&t.route)) {
            self.settle(&old, &path, &tees, &mut at, changed);
        }
        if changed && !tees.is_empty() {
            let mut now = route.clone();
            now.points.clone_from(&path);
            self.field.file_route(r, &now);
            let small = by.iter().all(|d| d.x.abs().max(d.y.abs()) <= SMALL_MOVE_MM + EPS);
            let sides = |path: &[Pt], at: Vec<f64>| if small { keep_sides(route, &old, path, &tees, at) } else { at };
            at = on_their_corners(&old, &path, &tees, at);
            self.to_corners(&sides, &old, &path, &tees, &mut at);
            self.lined_up(r, route, &old, by, &tees, &sides, &mut path, &mut at);
        }
        // Its two points at one place: a line of no length.
        if let [p] = path[..] {
            path.push(p);
        }
        for (t, s) in tees.iter().zip(&at) {
            // One that keeps its place keeps it to the last digit.
            let now = place(&path, *s).unwrap_or(t.at);
            self.tee_at.insert((t.route, t.end), if same(now, t.at) { t.at } else { now });
        }
        let mut after = route.clone();
        if changed {
            after.points = path;
            for (i, e) in after.ends.iter_mut().enumerate() {
                if let RouteEnd::On { at, .. } = e
                    && let Some(now) = self.tee_at.get(&(r, i))
                {
                    *at = *now;
                }
            }
            keep_places(route, &mut after);
        }
        if first.contains(&r) || changed {
            self.field.file_route(r, &after);
        }
        if after != *route {
            self.after.insert(r, after);
        }
    }

    /// End `i` of `route`, whose ends move `by`.
    fn stop(&self, route: &Route, by: [Pt; 2], i: usize) -> Stop {
        Stop {
            by: by.get(i).copied().unwrap_or_default(),
            body: route.ends.get(i).and_then(|e| e.point()).and_then(|t| self.body.get(&t).copied()),
            runs_on: false,
        }
    }

    /// Slides a middle leg of `path` in line with the last leg of a branch that needs more bends than it had, where that
    /// makes the branches shorter or straighter and the leg stays clear.
    #[allow(clippy::too_many_arguments)]
    fn lined_up(
        &mut self, r: RouteId, route: &Route, old: &[Pt], by: [Pt; 2], tees: &[Tee], sides: &dyn Fn(&[Pt], Vec<f64>) -> Vec<f64>, path: &mut Vec<Pt>,
        at: &mut Vec<f64>,
    ) {
        if path.len() < 4 || tees.len() > MOST_LINED_UP {
            return;
        }
        let stops = [0, 1].map(|i| self.stop(route, by, i));
        let total = |p: &Self, path: &[Pt], at: &[f64]| {
            let each = tees.iter().zip(at).map(|(t, s)| place(path, *s).and_then(|to| p.branch_cost(t, to)));
            each.sum::<Option<f64>>().map(|k| k + length(path))
        };
        let Some(mut best) = total(self, path, at) else { return };
        let (was, were) = (path.clone(), at.clone());
        let mut filed = route.clone();
        for (t, s) in tees.iter().zip(&were) {
            let Some(line) = self.doc.routes().get(&t.route).map(|b| simple(&b.points)) else { continue };
            let had = router::CORNER_MM * line.len().saturating_sub(2) as f64 + length(&line);
            if place(&was, *s).and_then(|p| self.branch_cost(t, p)).is_none_or(|k| k < had + router::CORNER_MM - EPS) {
                continue;
            }
            let leg = if t.end == 0 { line.first().zip(line.get(1)) } else { line.last().zip(line.iter().rev().nth(1)) };
            let Some((p, q)) = leg else { continue };
            for j in 1..was.len().saturating_sub(2) {
                let mut slid = was.clone();
                let Some([a, b]) = slid.get_mut(j..j + 2) else { continue };
                if level(*p, *q) && level(*a, *b) {
                    (a.y, b.y) = (p.y, p.y);
                } else if upright(*p, *q) && upright(*a, *b) {
                    (a.x, b.x) = (p.x, p.x);
                } else {
                    continue;
                }
                if simple(&slid).len() != slid.len()
                    || router::doubles_back(&slid)
                    || !router::is_clear(&slid, &self.obstacles(r, tees, old, stops, &slid))
                {
                    continue;
                }
                // A T on a corner stays on it, the others where they are nearest.
                let on_leg = |x: &f64| {
                    let here = place(&was, *x)?;
                    let corner = (1..was.len().saturating_sub(1)).find(|i| was.get(*i).is_some_and(|c| same(*c, here)));
                    Some(along(&slid, corner.and_then(|i| slid.get(i).copied()).unwrap_or(here)))
                };
                let Some(mut trial) = were.iter().map(on_leg).collect::<Option<Vec<_>>>() else { continue };
                filed.points.clone_from(&slid);
                self.field.file_route(r, &filed);
                self.settle(old, &slid, tees, &mut trial, true);
                self.to_corners(sides, old, &slid, tees, &mut trial);
                if in_order(tees, &trial, length(old), length(&slid))
                    && sides(&slid, trial.clone()) == trial
                    && let Some(cost) = total(self, &slid, &trial).filter(|c| *c < best - EPS)
                {
                    best = cost;
                    (*path, *at) = (slid, trial);
                }
            }
        }
        filed.points.clone_from(path);
        self.field.file_route(r, &filed);
    }

    /// Line `r` with its ends moved by different ways, and where the lines on it land along it.
    fn redrawn(&mut self, r: RouteId, route: &Route, old: &[Pt], by: [Pt; 2], tees: &[Tee]) -> (Vec<Pt>, Vec<f64>) {
        let stops = [0, 1].map(|i| self.stop(route, by, i));
        let (whole, whole_cost) = self.stretch(r, tees, old, stops[0], stops[1]);
        if tees.is_empty() {
            return (whole, Vec::new());
        }
        // Piece by piece: from each end the T's that go with it do, and the others stay.
        let goes: Vec<bool> = tees.iter().map(|t| self.all_moved(t.route, t.end)).collect();
        let mut shift = vec![Pt::default(); tees.len()];
        for (d, _) in shift.iter_mut().zip(&goes).take_while(|(_, g)| **g) {
            *d = by[0];
        }
        if !still(by[1]) {
            for (d, _) in shift.iter_mut().zip(&goes).rev().take_while(|(_, g)| **g) {
                *d = by[1];
            }
        }
        let mut path: Vec<Pt> = Vec::new();
        let mut cost = 0.0;
        let (mut s, mut from) = (0.0, stops[0]);
        let inner = tees.iter().zip(&shift).map(|(t, d)| (t.s, Stop { by: *d, body: None, runs_on: true }));
        for (to_s, to) in inner.chain(std::iter::once((length(old), stops[1]))) {
            if to_s - s > EPS {
                let was = part(old, s, to_s);
                let now = if same(from.by, to.by) {
                    was.iter().map(|p| add(*p, from.by)).collect()
                } else {
                    let (now, k) = self.stretch(r, tees, &was, from, to);
                    cost += k - router::CORNER_MM * was.len().saturating_sub(2) as f64;
                    now
                };
                path.extend(now);
            }
            (s, from) = (to_s, to);
        }
        let path = simple(&path);
        let at: Vec<f64> = tees.iter().zip(&shift).map(|(t, d)| along(&path, add(t.at, *d))).collect();
        let whole_cost = whole_cost - router::CORNER_MM * old.len().saturating_sub(2) as f64 - length(old);
        let cost = cost + length(&path) - length(old);
        if !router::doubles_back(&path) && cost <= whole_cost + MOVED_TEES_MM && in_order(tees, &at, length(old), length(&path)) {
            return (path, at);
        }
        let at = spread(&whole, tees);
        (whole, at)
    }

    /// What a stretch of line `r` that ran along `old` keeps clear of between `stops`, near `shape`.
    fn obstacles(&self, r: RouteId, tees: &[Tee], old: &[Pt], [a, b]: [Stop; 2], shape: &[Pt]) -> Obstacles {
        let end = |p: Option<&Pt>, s: Stop| add(p.copied().unwrap_or_default(), s.by);
        let (from, to) = (end(old.first(), a), end(old.last(), b));
        let reach = (from.x - to.x).abs().max((from.y - to.y).abs()) + 4.0 * CLEAR_OF_BODY;
        let (mut lo, mut hi) = (Pt::new(from.x.min(to.x), from.y.min(to.y)), Pt::new(from.x.max(to.x), from.y.max(to.y)));
        for p in shape {
            (lo, hi) = (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)));
        }
        let mut o = self.field.near(r, tees, Pt::new(lo.x - reach, lo.y - reach), Pt::new(hi.x + reach, hi.y + reach));
        // What the line did already it may go on doing: a point inside its symbol's box, or a run along another line.
        let was = |f: &dyn Fn(Pt, Pt) -> bool| old.windows(2).any(|w| f(w[0], w[1]));
        o.runs.retain(|x| !was(&|p, q| router::along(p, q, *x)));
        o.vertices.retain(|v| !was(&|p, q| router::inside(p, q, *v)));
        let entered = |s: Stop| {
            s.body.filter(|(lo, hi)| {
                let before = (minus(*lo, s.by), minus(*hi, s.by));
                was(&|p, q| router::through(p, q, before, router::BODY_MARGIN))
            })
        };
        for own in [entered(a), entered(b)].into_iter().flatten() {
            o.bodies.retain(|x| *x != own);
        }
        o
    }

    /// One stretch of line `r` with its ends moved, and what it costs: its corners, and more when it is not clear.
    fn stretch(&self, r: RouteId, tees: &[Tee], old: &[Pt], a: Stop, b: Stop) -> (Vec<Pt>, f64) {
        let (Some(first), Some(last)) = (old.first().copied(), old.last().copied()) else { return (old.to_vec(), 0.0) };
        let (from, to) = (add(first, a.by), add(last, b.by));
        if same(from, to) {
            return (vec![from], 0.0);
        }
        let shape = slid(old, a.by, b.by);
        let o = self.obstacles(r, tees, old, [a, b], &shape);
        let leaves = |p: &[Pt]| p.get(..2).map(|w| way(w[0], w[1]));
        let arrives = |p: &[Pt]| p.len().checked_sub(2).and_then(|i| p.get(i..)).map(|w| way(w[0], w[1]));
        let wanted = |p: &[Pt]| (!a.runs_on || leaves(p) == leaves(old)) && (!b.runs_on || arrives(p) == arrives(old));
        let square = shape.len() > 1 && router::orthogonal(&shape) && !router::doubles_back(&shape) && wanted(&shape);
        let corners = |p: &[Pt]| router::CORNER_MM * p.len().saturating_sub(2) as f64;
        if square && router::is_clear(&shape, &o) {
            let k = corners(&shape);
            return (shape, k);
        }
        // Across first where it went across first.
        let across = old.get(1).is_some_and(|p| (p.x - first.x).abs() >= (p.y - first.y).abs());
        let mouse = if across { Pt::new(from.x + 1.0, from.y) } else { Pt::new(from.x, from.y + 1.0) };
        let ends = |c: Vec<Pt>| simple(&std::iter::once(from).chain(c).chain(std::iter::once(to)).collect::<Vec<_>>());
        // The shortest run, and the one that leaves both ends the way the line did: that one unless it goes far round.
        let run = |wanted: &dyn Fn(&[Pt]) -> bool| router::clear_corners(from, to, mouse, a.body, b.body, &o, CROSSING_MM, 0.0, wanted).map(ends);
        let short = run(&wanted);
        let as_before = short.as_ref().filter(|p| leaves(p) != leaves(old) || arrives(p) != arrives(old)).and_then(|p| {
            let most = corners(p) + length(p) + AS_BEFORE_MM;
            run(&|p| leaves(p) == leaves(old) && arrives(p) == arrives(old)).filter(|p| corners(p) + length(p) <= most)
        });
        if let Some(path) = as_before.or(short) {
            let k = corners(&path);
            return (path, k);
        }
        let path = if square { shape } else { ends(super::placing::elbow(from, to, mouse).into_iter().collect()) };
        let k = corners(&path) + NOT_CLEAR_MM;
        (path, k)
    }

    /// How long and how bent the branch of `t` is when it lands at `at`.
    fn branch_cost(&self, t: &Tee, at: Pt) -> Option<f64> {
        let branch = self.doc.routes().get(&t.route)?;
        let line = simple(&branch.points);
        let stop = |i: usize| Stop {
            by: if i == t.end { minus(at, t.at) } else { self.moved_end(t.route, branch, i).unwrap_or_default() },
            body: branch.ends.get(i).and_then(|e| e.point()).and_then(|p| self.body.get(&p).copied()),
            runs_on: false,
        };
        let (path, cost) = self.stretch(t.route, &self.tees(t.route, &line), &line, stop(0), stop(1));
        Some(cost + length(&path))
    }

    /// Puts the T's by `sides`, then moves those that lost their place on `path` to a corner of it, or to where the last leg
    /// of their branch would meet it, where that saves the branch a bend or some length.
    fn to_corners(&self, sides: &dyn Fn(&[Pt], Vec<f64>) -> Vec<f64>, old: &[Pt], path: &[Pt], tees: &[Tee], at: &mut Vec<f64>) {
        *at = sides(path, std::mem::take(at));
        // Each piece of the path, and how far along it starts.
        let mut pieces = Vec::new();
        let mut walked = 0.0;
        for w in path.windows(2) {
            pieces.push((walked, w[0], w[1]));
            walked += w[0].dist(w[1]);
        }
        for (i, t) in tees.iter().enumerate() {
            let Some(now) = at.get(i).and_then(|s| place(path, *s)).filter(|p| !same(*p, t.at)) else { continue };
            if corner_of(old, path, t).is_some_and(|p| same(p, now)) {
                continue;
            }
            let Some(mut best) = self.branch_cost(t, now) else { continue };
            let leg = self.doc.routes().get(&t.route).and_then(|b| {
                let line = simple(&b.points);
                if t.end == 0 { line.first().copied().zip(line.get(1).copied()) } else { line.last().copied().zip(line.iter().rev().nth(1).copied()) }
            });
            let mut places: Vec<(f64, Pt)> = pieces.iter().skip(1).map(|(s, a, _)| (*s, *a)).collect();
            places.extend(pieces.iter().filter_map(|(s, a, b)| {
                let (p, q) = leg?;
                let to = if level(p, q) && upright(*a, *b) {
                    Pt::new(a.x, p.y)
                } else if upright(p, q) && level(*a, *b) {
                    Pt::new(p.x, a.y)
                } else {
                    return None;
                };
                (a.dist(to) + to.dist(*b) <= a.dist(*b) + EPS).then_some((s + a.dist(to), to))
            }));
            for (s, to) in &places {
                // The order of the wires at a T goes by the ways its lines leave it: kept where they are the same.
                if ways(path, now) == ways(old, t.at) && ways(path, *to) != ways(old, t.at) {
                    continue;
                }
                // Those that landed at one place go together.
                let trial: Vec<f64> = tees.iter().zip(at.iter()).map(|(x, k)| if (x.s - t.s).abs() < EPS { *s } else { *k }).collect();
                if !in_order(tees, &trial, length(old), length(path)) || sides(path, trial.clone()) != trial {
                    continue;
                }
                if let Some(cost) = self.branch_cost(t, *to).filter(|c| *c < best - EPS) {
                    best = cost;
                    *at = trial;
                }
            }
        }
    }

    /// Slides the T's of straight branches along `path` to where the branches stay straight, when all of them can and the
    /// T's stay in their order.
    fn settle(&self, old: &[Pt], path: &[Pt], tees: &[Tee], at: &mut Vec<f64>, changed: bool) {
        let mut slid = at.clone();
        for (t, s) in tees.iter().zip(slid.iter_mut()) {
            let Some(branch) = self.doc.routes().get(&t.route) else { continue };
            let line = simple(&branch.points);
            let [p, q] = line.as_slice() else { continue };
            let (near, far) = if t.end == 0 { (*p, *q) } else { (*q, *p) };
            let Some(RouteEnd::Point(point)) = branch.ends.get(1 - t.end.min(1)) else { continue };
            let by = self.carried.points.get(point).copied().unwrap_or_default();
            if (still(by) && !changed) || self.doc.tees_of(t.route).next().is_some() {
                continue;
            }
            let (far_now, across) = (add(far, by), level(near, far));
            let Some(now) = place(path, *s) else { continue };
            let mut walked = 0.0;
            let mut best: Option<(f64, f64)> = None;
            for w in path.windows(2) {
                let len = w[0].dist(w[1]);
                let to = if across && upright(w[0], w[1]) {
                    Some(Pt::new(w[0].x, far_now.y))
                } else if !across && level(w[0], w[1]) && upright(near, far) {
                    Some(Pt::new(far_now.x, w[0].y))
                } else {
                    None
                };
                if let Some(to) = to {
                    let k = w[0].dist(to);
                    let on = same(now, to) || (k >= TEE_SPACE && w[1].dist(to) >= TEE_SPACE && k + w[1].dist(to) <= len + EPS);
                    let d = to.dist(now);
                    if on && way(to, far_now) == way(near, far) && best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, walked + k));
                    }
                }
                walked += len;
            }
            if let Some((_, k)) = best {
                *s = k;
            }
        }
        if in_order(tees, &slid, length(old), length(path)) {
            *at = slid;
        }
    }
}

/// Whether the T's at `at` along a line lie in the order they had, apart where they were apart, and clear of its ends.
fn in_order(tees: &[Tee], at: &[f64], was: f64, now: f64) -> bool {
    let space = TEE_SPACE.min(now / (2 * (tees.len() + 1)) as f64);
    let apart = |before: f64, after: f64| if before < EPS { after.abs() < EPS } else { after >= before.min(space) - EPS };
    let pairs = tees.windows(2).zip(at.windows(2)).all(|(t, s)| apart(t[1].s - t[0].s, s[1] - s[0]));
    let ends = tees.first().zip(at.first()).is_none_or(|(t, s)| apart(t.s, *s))
        && tees.last().zip(at.last()).is_none_or(|(t, s)| apart(was - t.s, now - *s));
    pairs && ends
}

/// The corner of `path` that was the corner of `old` that `t` lands on, when the line has the corners it had.
fn corner_of(old: &[Pt], path: &[Pt], t: &Tee) -> Option<Pt> {
    let i = (1..old.len().saturating_sub(1)).find(|i| old.get(*i).is_some_and(|p| same(*p, t.at)))?;
    path.get(i).copied().filter(|_| old.len() == path.len())
}

/// `at` with the T's on a corner of the line still on that corner, where the T's keep their order so.
fn on_their_corners(old: &[Pt], path: &[Pt], tees: &[Tee], at: Vec<f64>) -> Vec<f64> {
    let there = tees.iter().zip(&at).map(|(t, s)| corner_of(old, path, t).map_or(*s, |p| along(path, p))).collect::<Vec<_>>();
    if in_order(tees, &there, length(old), length(path)) { there } else { at }
}

/// Whether the last end of `path` is read before its first: it is higher, or level and further left.
fn last_reads_first(path: &[Pt]) -> bool {
    path.first().zip(path.last()).is_some_and(|(a, b)| b.y > a.y + EPS || (level(*a, *b) && b.x < a.x))
}

/// Whether the place `s` along `path` is nearer to its first end. Halfway counts to the end that is read first.
pub(super) fn to_first(path: &[Pt], s: f64) -> bool {
    let len = length(path);
    if last_reads_first(path) { s < len - s - EPS } else { s <= len - s + EPS }
}

/// `at` with the T's of a line between two points nearer to the end they were nearer to, where there is room. One on a
/// corner the line still has stays there: the lines leave it the way they did.
fn keep_sides(route: &Route, old: &[Pt], path: &[Pt], tees: &[Tee], mut at: Vec<f64>) -> Vec<f64> {
    if route.ends.iter().any(|e| e.point().is_none()) {
        return at;
    }
    let len = length(path);
    // The places next to the middle, whole steps from the first end where there is room.
    let steps = len / 2.0 / TEE_SPACE;
    let (before, after) = if last_reads_first(path) {
        (((steps - EPS).ceil() - 1.0) * TEE_SPACE, (steps - EPS).ceil() * TEE_SPACE)
    } else {
        ((steps + EPS).floor() * TEE_SPACE, ((steps + EPS).floor() + 1.0) * TEE_SPACE)
    };
    let (before, after) = (if before > EPS { before } else { len / 4.0 }, if after < len - EPS { after } else { len * 0.75 });
    let kept = at.clone();
    let on_corner = |t: &Tee, s: f64| corner_of(old, path, t).zip(place(path, s)).is_some_and(|(p, now)| same(p, now));
    let mut limit = (f64::INFINITY, f64::INFINITY);
    for (t, s) in tees.iter().zip(at.iter_mut()).rev().filter(|(t, s)| to_first(old, t.s) && !on_corner(t, **s)) {
        let most = if t.s < limit.0 - EPS { limit.1 - TEE_SPACE } else { limit.1 };
        *s = s.min(if to_first(path, *s) { most } else { most.min(before) });
        limit = (t.s, *s);
    }
    let mut limit = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (t, s) in tees.iter().zip(at.iter_mut()).filter(|(t, s)| !to_first(old, t.s) && !on_corner(t, **s)) {
        let least = if t.s > limit.0 + EPS { limit.1 + TEE_SPACE } else { limit.1 };
        *s = s.max(if to_first(path, *s) { least.max(after) } else { least });
        limit = (t.s, *s);
    }
    if in_order(tees, &at, length(old), len) { at } else { kept }
}

/// Where the T's go along `path`, a line drawn again from end to end: the nearest place to where each was, in the order
/// they had and apart where they were apart.
fn spread(path: &[Pt], tees: &[Tee]) -> Vec<f64> {
    let len = length(path);
    // Which of the places on the line, counted from its first end, each T is at.
    let mut place_of: Vec<usize> = Vec::with_capacity(tees.len());
    let mut n = 0;
    for (i, t) in tees.iter().enumerate() {
        let before = i.checked_sub(1).and_then(|k| tees.get(k));
        if before.is_none_or(|b| t.s - b.s >= EPS) {
            n += 1;
        }
        place_of.push(n);
    }
    let space = TEE_SPACE.min(len / (n + 1) as f64);
    let mut out: Vec<f64> = Vec::with_capacity(tees.len());
    let mut last = (0, 0.0);
    for (t, k) in tees.iter().zip(&place_of) {
        let s = if *k == last.0 {
            last.1
        } else {
            let after = last.1 + space;
            along(path, t.at).clamp(after, (len - space * (n + 1 - k) as f64).max(after))
        };
        last = (*k, s);
        out.push(s);
    }
    out
}

/// The places along `was` a person moved a label or a cable length to, on the same legs of `now`.
pub(super) fn keep_places(was: &Route, now: &mut Route) {
    let (old, new) = (was.legs(), now.legs());
    let kept = |s: f64| -> f64 {
        let leg = was.leg_of(s).and_then(|i| old.get(i).copied().zip(new.get(i).copied()).filter(|_| old.len() == new.len()));
        match leg {
            Some(((a, b, from), (c, d, to))) => to + (s - from) / a.dist(b) * c.dist(d),
            None => was.point_at(s).and_then(|(_, _, p)| now.along(p)).map_or(s, |(s, _)| s),
        }
    };
    let (labels, cable) = (was.label_at.iter().map(|s| kept(*s)).collect(), was.length_at.map(kept));
    (now.label_at, now.length_at) = (labels, cable);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Pt {
        Pt::new(x, y)
    }

    #[test]
    fn corners_slide_and_straighten() {
        let z = [p(0.0, 100.0), p(0.0, 50.0), p(10.0, 50.0), p(10.0, 0.0)];
        assert_eq!(slid(&z, p(5.0, 0.0), Pt::default()), vec![p(5.0, 100.0), p(5.0, 50.0), p(10.0, 50.0), p(10.0, 0.0)]);
        assert_eq!(slid(&z, p(10.0, 0.0), Pt::default()), vec![p(10.0, 100.0), p(10.0, 0.0)], "in line again: straight");
        let l = [p(0.0, 0.0), p(20.0, 0.0), p(20.0, 30.0)];
        assert_eq!(slid(&l, p(0.0, 5.0), p(5.0, 0.0)), vec![p(0.0, 5.0), p(25.0, 5.0), p(25.0, 30.0)]);
    }

    #[test]
    fn tees_keep_their_order_and_their_space_on_a_shorter_line() {
        let tee = |s: f64| Tee { route: RouteId(1), end: 0, at: p(s, 0.0), s };
        let tees = [tee(10.0), tee(20.0), tee(20.0), tee(90.0)];
        let at = spread(&[p(0.0, 0.0), p(12.0, 0.0)], &tees);
        assert!(at[0] < at[1] && at[1] == at[2] && at[2] < at[3] && at[3] < 12.0, "{at:?}");
        assert!(in_order(&tees, &[10.0, 20.0, 20.0, 90.0], 100.0, 100.0));
        assert!(!in_order(&tees, &[10.0, 20.0, 21.0, 90.0], 100.0, 100.0), "two at one place stay at one place");
    }
}
