//! Which way the wires run at a T: the short slanted stroke between a T's line and the side of the line it lands on that a
//! wire turns into, so a page says which two ends share a terminal.
//!
//! # Semantics
//! - A T has three ways: its own line, and the two ways along the line it lands on. A wire that passes the T from its own
//!   line into one of the two gets a stroke across that corner. Strokes on both sides: the wire goes out to the T's end
//!   and back. A wire that runs straight past has none.
//! - It is worked out from the lines and the stored wires, never stored. The way between a wire's two ends is walked over
//!   the lines, through T's, continuation arrows and cable references, and never past another device's point.
//! - Where the drawing leaves the way open (lines in a loop, two T's in one place, a point several of the joined lines
//!   land on) there is no stroke: none is better than a wrong one.
//! - `wiring.tee_direction` turns the strokes off.
//!
//! The cost grows with the nets of the page's T's, each net's lines and wires read once.

use std::collections::{BTreeSet, HashMap, HashSet};

use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, Document, PageId, Pt, Route, RouteId, WireId};

/// How far from the T a stroke's ends are, in millimetres.
const REACH: f64 = 2.0;
/// Places along a line nearer than this are one.
const NEAR: f64 = 1e-6;

/// One stroke of the T at end `end` of route `route`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeeStroke {
    pub route: RouteId,
    pub end: u8,
    /// The end of the line it lands on that the wire turns to: 0 its start, 1 its end.
    pub towards: u8,
    pub from: Pt,
    pub to: Pt,
}

/// Which way of a node an edge leaves by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// A T's own line, or the only way of any other node.
    Own,
    /// Along the line a T lands on, towards its start or its end.
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Node {
    Tee(RouteId, u8),
    /// A line's end on a device's point.
    Land(RouteId, u8),
    /// The arrows of one name, or a cable's references of one core, by the first met of its points.
    Named(ConnectionPointId),
}

/// The joined lines reached from one line, as a tree with its loops marked.
#[derive(Default)]
struct Lines {
    index: HashMap<Node, usize>,
    nodes: Vec<Node>,
    edges: Vec<Vec<(usize, Way, Way)>>,
    /// The nodes where the way is open.
    open: Vec<bool>,
    /// Each named point met, and its node.
    named: HashMap<ConnectionPointId, usize>,
    landed: HashMap<ConnectionPointId, Vec<usize>>,
}

impl Lines {
    fn node(&mut self, n: Node) -> usize {
        *self.index.entry(n).or_insert_with(|| {
            self.nodes.push(n);
            self.edges.push(Vec::new());
            self.open.push(false);
            self.nodes.len() - 1
        })
    }

    fn join(&mut self, (a, way_a): (usize, Way), (b, way_b): (usize, Way)) {
        if let Some(e) = self.edges.get_mut(a) {
            e.push((b, way_a, way_b));
        }
        if let Some(e) = self.edges.get_mut(b) {
            e.push((a, way_b, way_a));
        }
    }

    fn mark_open(&mut self, n: usize) {
        if let Some(o) = self.open.get_mut(n) {
            *o = true;
        }
    }

    /// The node of end `i` of `route`, adding to `todo` the lines met there.
    fn end(&mut self, doc: &Document, r: RouteId, route: &Route, i: u8, todo: &mut Vec<RouteId>) -> Option<usize> {
        match *route.ends.get(usize::from(i))? {
            RouteEnd::Free => None,
            RouteEnd::On { route: on, .. } => {
                todo.push(on);
                Some(self.node(Node::Tee(r, i)))
            }
            RouteEnd::Point(t) => {
                if let Some(n) = self.named.get(&t) {
                    return Some(*n);
                }
                let Some(points) = doc.named_points(t) else {
                    let n = self.node(Node::Land(r, i));
                    self.landed.entry(t).or_default().push(n);
                    return Some(n);
                };
                let n = self.node(Node::Named(t));
                for p in points.into_iter().chain([t]) {
                    self.named.insert(p, n);
                    todo.extend(doc.routes_at(p));
                }
                Some(n)
            }
        }
    }

    /// Every line reached from `first`, each read once; `seen` holds the lines read for this page.
    fn from(doc: &Document, first: RouteId, seen: &mut HashSet<RouteId>) -> Lines {
        let mut out = Lines::default();
        let mut todo = vec![first];
        while let Some(r) = todo.pop() {
            if !seen.insert(r) {
                continue;
            }
            let Some(route) = doc.routes().get(&r) else { continue };
            // What is on the line, in order along it: its start, the T's landing on it, its end.
            let mut on: Vec<(f64, usize)> = Vec::new();
            for t in doc.tees_of(r) {
                todo.push(t);
                let Some(tee) = doc.routes().get(&t) else { continue };
                for (i, e) in (0u8..).zip(tee.ends) {
                    if let RouteEnd::On { route: x, at } = e
                        && x == r
                        && let Some((s, _)) = route.along(at)
                    {
                        on.push((s, out.node(Node::Tee(t, i))));
                    }
                }
            }
            on.sort_by(|a, b| a.0.total_cmp(&b.0));
            for w in on.windows(2) {
                if let [(s, a), (t, b)] = w
                    && t - s < NEAR
                {
                    out.mark_open(*a);
                    out.mark_open(*b);
                }
            }
            let mut last = out.end(doc, r, route, 0, &mut todo).map(|n| (n, Way::Own));
            for (_, n) in on {
                if let Some(l) = last {
                    out.join(l, (n, Way::Start));
                }
                last = Some((n, Way::End));
            }
            if let (Some(l), Some(n)) = (last, out.end(doc, r, route, 1, &mut todo)) {
                out.join(l, (n, Way::Own));
            }
        }
        out
    }

    /// The T's the document's wires turn at, each with the way they turn to.
    fn turns(&mut self, doc: &Document) -> Vec<(RouteId, u8, Way)> {
        // A tree over the lines: each node's parent, the ways the edge between them leaves by, and its depth.
        let n = self.nodes.len();
        let mut up: Vec<Option<(usize, Way, Way)>> = vec![None; n];
        let mut depth: Vec<Option<usize>> = vec![None; n];
        let mut loops: Vec<(usize, usize)> = Vec::new();
        // The lines are joined, but a line with a free end can leave a part on its own.
        for root in 0..n {
            if depth.get(root).copied().flatten().is_some() {
                continue;
            }
            if let Some(d) = depth.get_mut(root) {
                *d = Some(0);
            }
            let mut todo = vec![root];
            while let Some(x) = todo.pop() {
                let dx = depth.get(x).copied().flatten().unwrap_or(0);
                let mut to_parent = 0;
                for &(y, way_x, way_y) in self.edges.get(x).into_iter().flatten() {
                    if up.get(x).copied().flatten().is_some_and(|(p, _, _)| p == y) && to_parent == 0 {
                        to_parent = 1;
                        continue;
                    }
                    match depth.get(y).copied().flatten() {
                        Some(_) => loops.push((x, y)),
                        None => {
                            if let (Some(d), Some(u)) = (depth.get_mut(y), up.get_mut(y)) {
                                *d = Some(dx + 1);
                                *u = Some((x, way_y, way_x));
                            }
                            todo.push(y);
                        }
                    }
                }
            }
        }
        let depth: Vec<usize> = depth.into_iter().map(|d| d.unwrap_or(0)).collect();
        // The steps from `a` and from `b` up to where they meet; `None` when they do not.
        let climb = |mut a: usize, mut b: usize| -> Option<[Vec<(usize, Way, Way)>; 2]> {
            let mut steps = [vec![(a, Way::Own, Way::Own)], vec![(b, Way::Own, Way::Own)]];
            let [from_a, from_b] = &mut steps;
            while a != b {
                let a_up = depth.get(a) >= depth.get(b);
                let (at, list) = if a_up { (&mut a, &mut *from_a) } else { (&mut b, &mut *from_b) };
                let (p, way_child, way_parent) = up.get(*at).copied().flatten()?;
                if let Some(l) = list.last_mut() {
                    l.2 = way_child;
                }
                list.push((p, way_parent, Way::Own));
                *at = p;
            }
            Some(steps)
        };
        for (a, b) in loops {
            for (x, _, _) in climb(a, b).into_iter().flatten().flatten() {
                if let Some(o) = self.open.get_mut(x) {
                    *o = true;
                }
            }
        }
        let mut out = Vec::new();
        let mut done: BTreeSet<WireId> = BTreeSet::new();
        for t in self.landed.keys() {
            for (w, _) in doc.ends_at(*t) {
                let Some(ends) = doc.wires().get(&w).map(|x| x.ends).filter(|_| done.insert(w)) else { continue };
                let [Some([a]), Some([b])] = ends.map(|e| self.landed.get(&e).map(Vec::as_slice)) else { continue };
                let Some([from_a, from_b]) = climb(*a, *b) else { continue };
                // The way through each node: in by one, out by the other. Where the two meet, one from each side.
                let (Some(top_a), Some(top_b)) = (from_a.last().copied(), from_b.last().copied()) else { continue };
                let passed = from_a.iter().rev().skip(1).chain(from_b.iter().rev().skip(1)).copied().chain([(top_a.0, top_a.1, top_b.1)]);
                for (x, one, other) in passed {
                    let Some(Node::Tee(r, i)) = self.nodes.get(x).copied().filter(|_| self.open.get(x) == Some(&false)) else { continue };
                    match (one, other) {
                        (Way::Own, way) | (way, Way::Own) if way != Way::Own => out.push((r, i, way)),
                        _ => {}
                    }
                }
            }
        }
        out
    }
}

/// The unit direction from `a` to `b`, and how far apart they are; `None` when they are in one place.
fn direction(a: Pt, b: Pt) -> Option<(Pt, f64)> {
    let d = a.dist(b);
    (d.is_finite() && d > NEAR).then(|| (Pt { x: (b.x - a.x) / d, y: (b.y - a.y) / d }, d))
}

/// The way along `route` from place `at` towards its start or its end.
fn along(route: &Route, at: Pt, towards_end: bool) -> Option<(Pt, f64)> {
    let (s, _) = route.along(at)?;
    let mut walked = 0.0;
    let mut before = None;
    let mut last: Option<Pt> = None;
    for p in &route.points {
        walked += last.map_or(0.0, |l| l.dist(*p));
        last = Some(*p);
        if walked < s - NEAR {
            before = Some(*p);
        } else if walked > s + NEAR && towards_end {
            return direction(at, *p);
        }
    }
    if towards_end { None } else { direction(at, before?) }
}

/// Whether the project's pages show the strokes.
fn shown(doc: &Document) -> bool {
    ecad_model::registry::resolve(doc, &crate::defaults::wires::WIRING_TEE_DIRECTION, ecad_model::registry::Scope::project()).flag()
}

/// The strokes at the T's of `page`, in the order [`super::routes::tees_on_page`] gives the T's; none when they are
/// turned off.
pub fn strokes_on_page(doc: &Document, page: PageId) -> Vec<TeeStroke> {
    let tees = super::routes::tees_on_page(doc, page);
    if tees.is_empty() || !shown(doc) {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut turned: HashSet<(RouteId, u8, bool)> = HashSet::new();
    for (r, _, _) in &tees {
        if !seen.contains(r) {
            let turns = Lines::from(doc, *r, &mut seen).turns(doc);
            turned.extend(turns.into_iter().map(|(r, i, way)| (r, i, way == Way::End)));
        }
    }
    let mut out = Vec::new();
    for (r, end, at) in tees {
        let Some(route) = doc.routes().get(&r) else { continue };
        let Some(on) = route.ends.get(usize::from(end)).and_then(|e| e.route()).and_then(|x| doc.routes().get(&x)) else { continue };
        let inward =
            if end == 0 { route.points.iter().find_map(|p| direction(at, *p)) } else { route.points.iter().rev().find_map(|p| direction(at, *p)) };
        let Some((own, own_len)) = inward else { continue };
        for towards in [0u8, 1] {
            if !turned.contains(&(r, end, towards == 1)) {
                continue;
            }
            let Some((way, len)) = along(on, at, towards == 1) else { continue };
            let reach = REACH.min(own_len / 2.0).min(len / 2.0);
            let place = |d: Pt| Pt { x: at.x + d.x * reach, y: at.y + d.y * reach };
            out.push(TeeStroke { route: r, end, towards, from: place(own), to: place(way) });
        }
    }
    out
}
