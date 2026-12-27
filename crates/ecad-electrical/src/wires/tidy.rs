//! Tidy: lines of a page drawn again between the places they are held at.
//!
//! # Semantics
//! - A line is held at its two ends and at every T on it, and none of these moves. Between them it takes the run a new wire
//!   would ([`super::router`]) where that is better than what is there: clear of symbols and lines, apart from the lines beside
//!   it, with fewer corners or shorter. A line that is clear and apart, as short and with as few corners, keeps its shape,
//!   whatever it crosses: wires drawn as a set stay one.
//! - At a T, at a line it lands on and at a connection point it leaves the way it did, and each T stays nearer
//!   to the same end. The order of the wires goes by these, so the circuit and the numbers stay what they are
//!   ([`ecad_model::connectivity`]). A line whose better run would change that is left as it is.
//! - A number or a length placed by hand keeps its place on its leg.
//!
//! # Cost
//! In proportion to the lines asked for and what is drawn near them, with the page read once.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_model::{ConnectionPointId, Document, PageId, Pt, Route, RouteEnd, RouteId};

use super::grab::{self, CROSSING_MM, Carried, Field, Tee, simple, way};
use super::placing::CLEAR_OF_BODY;
use super::router::{self, Obstacles};

const EPS: f64 = 1e-6;

/// What tidying lines comes to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tidied {
    /// The lines that change, as they are afterwards.
    pub lines: BTreeMap<RouteId, Route>,
    /// The lines with a better run that would change the order of their wires.
    pub kept: usize,
}

/// `lines` of `page` drawn again where a better run is found, one after the other from the left and the top, each clear of
/// the ones before it.
pub fn tidy(doc: &Document, page: PageId, lines: &BTreeSet<RouteId>) -> Tidied {
    let (mut field, body) = grab::read_page(doc, page, &Carried::default(), &BTreeSet::new());
    let mut order: Vec<(RouteId, &Route)> =
        lines.iter().filter_map(|r| Some((*r, doc.routes().get(r).filter(|x| x.page == page && x.points.len() > 1)?))).collect();
    let from = |r: &Route| r.points.first().copied().unwrap_or_default();
    order.sort_by(|(i, a), (j, b)| from(a).x.total_cmp(&from(b).x).then(from(b).y.total_cmp(&from(a).y)).then(i.cmp(j)));
    let mut out = Tidied::default();
    for (r, route) in order {
        let old = simple(&route.points);
        let tees = grab::tees_on(doc, r, &old);
        let path = redrawn(r, route, &old, &tees, &field, &body);
        if path == old {
            continue;
        }
        if !tees.iter().all(|t| grab::to_first(&old, t.s) == grab::to_first(&path, grab::along(&path, t.at))) {
            out.kept += 1;
            continue;
        }
        let mut now = route.clone();
        now.points = path;
        grab::keep_places(route, &mut now);
        field.file_route(r, &now);
        out.lines.insert(r, now);
    }
    out
}

/// Line `r` along its best run between its ends and T's.
fn redrawn(r: RouteId, route: &Route, old: &[Pt], tees: &[Tee], field: &Field, body: &HashMap<ConnectionPointId, (Pt, Pt)>) -> Vec<Pt> {
    // Whether an end is held to the way it leaves, and the symbol it is on.
    let [first, last] = route.ends.map(|e| match e {
        RouteEnd::Point(t) => (true, body.get(&t).copied()),
        RouteEnd::On { .. } => (true, None),
        RouteEnd::Free => (false, None),
    });
    let mut path: Vec<Pt> = Vec::new();
    let (mut s, mut from) = (0.0, first);
    let stops = tees.iter().map(|t| (t.s, (true, None))).chain(std::iter::once((grab::length(old), last)));
    for (to_s, to) in stops {
        if to_s - s > EPS {
            path.extend(stretch(r, tees, &grab::part(old, s, to_s), from, to, field));
        }
        (s, from) = (to_s, to);
    }
    let path = simple(&path);
    if router::doubles_back(&path) { old.to_vec() } else { path }
}

/// The best run for one stretch, which runs along `old` now: held at an end where that says so, and on the symbol it names.
fn stretch(r: RouteId, tees: &[Tee], old: &[Pt], a: (bool, Option<(Pt, Pt)>), b: (bool, Option<(Pt, Pt)>), field: &Field) -> Vec<Pt> {
    let (Some(from), Some(to)) = (old.first().copied(), old.last().copied()) else { return old.to_vec() };
    let reach = (from.x - to.x).abs().max((from.y - to.y).abs()) + 4.0 * CLEAR_OF_BODY;
    let (mut lo, mut hi) = (from, from);
    for p in old {
        (lo, hi) = (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)));
    }
    let mut o: Obstacles = field.near(r, tees, Pt::new(lo.x - reach, lo.y - reach), Pt::new(hi.x + reach, hi.y + reach));
    // A point inside its own symbol's box is reached through the box.
    for own in [a.1, b.1].into_iter().flatten() {
        if old.windows(2).any(|w| router::through(w[0], w[1], own, router::BODY_MARGIN)) {
            o.bodies.retain(|x| *x != own);
        }
    }
    let leaves = |p: &[Pt]| p.first().zip(p.get(1)).map(|(p, q)| way(*p, *q));
    let arrives = |p: &[Pt]| p.last().zip(p.iter().rev().nth(1)).map(|(p, q)| way(*p, *q));
    let wanted = |p: &[Pt]| (!a.0 || leaves(p) == leaves(old)) && (!b.0 || arrives(p) == arrives(old));
    let across = old.get(1).is_some_and(|p| (p.x - from.x).abs() >= (p.y - from.y).abs());
    let mouse = if across { Pt::new(from.x + 1.0, from.y) } else { Pt::new(from.x, from.y + 1.0) };
    let Some(corners) = router::clear_corners(from, to, mouse, a.1, b.1, &o, CROSSING_MM, 0.0, &wanted) else { return old.to_vec() };
    let now = simple(&std::iter::once(from).chain(corners).chain(std::iter::once(to)).collect::<Vec<_>>());
    // One as short with as few corners as the best is as its drawer laid it, among the wires it goes with.
    let as_good = old.len() <= now.len() && grab::length(old) <= grab::length(&now) + EPS;
    if router::is_tidy(old, &o) && (as_good || !router::is_tidy(&now, &o)) { old.to_vec() } else { now }
}
