//! Which wires run along each part of a net's lines.
//!
//! # Semantics
//! - A line is cut into **runs** at the T's on it. A wire runs along the way through the lines from one of its points to
//!   the other, so the short run from a joint down to a pin carries every wire that ends on that pin, and each run on the
//!   other side of the joint only its own.
//! - Where the lines form a loop the way is not known, so the runs of the loop say nothing.
//! - The cost follows the lines and wires of the net, never their product: each run's wires are counted from the ends
//!   that lie beyond it, less those of the wires that have both ends there.
//!
//! This module reads lines and wires; which wire a line prints is the caller's.

use std::collections::BTreeMap;

use super::wire_order::{Along, joined_lines};
use crate::Document;
use crate::naming::id::{ConnectionPointId, RouteId, WireId};
use crate::objects::route::RouteEnd;

/// T's nearer than this along a line are one, mm.
const SAME_PLACE: f64 = 1e-6;

/// What is known of the wires along a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    Nothing,
    One(WireId),
    Several,
    /// It is part of a loop.
    Loop,
}

/// One run of a line: from and to in millimetres along the line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineRun {
    pub from: f64,
    pub to: f64,
    pub through: Through,
}

/// A run between two places of the net.
struct Edge {
    line: RouteId,
    from: f64,
    to: f64,
    ends: [usize; 2],
}

/// Which places are one.
#[derive(Default)]
struct Same(Vec<usize>);

impl Same {
    fn fresh(&mut self) -> usize {
        self.0.push(self.0.len());
        self.0.len() - 1
    }

    fn of(&mut self, i: usize) -> usize {
        let mut top = i;
        while let Some(up) = self.0.get(top).copied().filter(|up| *up != top) {
            top = up;
        }
        let mut at = i;
        while at != top {
            let Some(up) = self.0.get_mut(at) else { break };
            at = std::mem::replace(up, top);
        }
        top
    }

    /// Makes `a` and `b` one, named as `b`.
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        if let Some(up) = self.0.get_mut(a) {
            *up = b;
        }
    }
}

/// The runs of every line joined to one that lands on an end of `wires`, each with which of `wires` run along it.
pub fn runs_of_net(doc: &Document, wires: &[(WireId, [ConnectionPointId; 2])]) -> BTreeMap<RouteId, Vec<LineRun>> {
    let mut out: BTreeMap<RouteId, Vec<LineRun>> = BTreeMap::new();
    for start in wires.iter().flat_map(|(_, ends)| ends).flat_map(|t| doc.routes_at(*t)) {
        if !out.contains_key(&start) {
            let lines: Vec<RouteId> =
                joined_lines(doc, start).into_keys().filter_map(|a| if let Along::Line(r) = a { Some(r) } else { None }).collect();
            read(doc, &lines, wires, &mut out);
        }
    }
    out
}

/// The runs of `lines`, all joined to each other.
fn read(doc: &Document, lines: &[RouteId], wires: &[(WireId, [ConnectionPointId; 2])], out: &mut BTreeMap<RouteId, Vec<LineRun>>) {
    let mut same = Same::default();
    let mut points: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
    let mut edges: Vec<Edge> = Vec::new();
    // Where each line lands on another: its end's place, and the T's place on the other.
    let (mut landing, mut landed) = (BTreeMap::new(), BTreeMap::new());
    for r in lines {
        out.entry(*r).or_default();
        let Some(route) = doc.routes.get(r) else { continue };
        let length: f64 = route.legs().iter().map(|(a, b, _)| a.dist(*b)).sum();
        let mut places = vec![(0.0, same.fresh())];
        let mut tees: Vec<(f64, RouteId, usize)> = Vec::new();
        for o in doc.tees_of(*r) {
            for (e, end) in doc.routes.get(&o).map(|x| x.ends).into_iter().flatten().enumerate() {
                if let RouteEnd::On { route: on, at } = end
                    && on == *r
                    && let Some((s, _)) = route.along(at)
                {
                    tees.push((s, o, e));
                }
            }
        }
        tees.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        for (s, o, e) in tees {
            let last = places.last().copied().unwrap_or((0.0, 0));
            let here = if s - last.0 <= SAME_PLACE { last.1 } else { same.fresh() };
            if here != last.1 {
                places.push((s, here));
            }
            landed.insert((o, e), here);
        }
        match places.last().copied() {
            Some((s, _)) if places.len() > 1 && length - s <= SAME_PLACE => {}
            _ => places.push((length, same.fresh())),
        }
        for w in places.windows(2) {
            if let [(from, a), (to, b)] = w {
                edges.push(Edge { line: *r, from: *from, to: *to, ends: [*a, *b] });
            }
        }
        for (e, end) in route.ends.iter().enumerate() {
            let Some((_, here)) = (if e == 0 { places.first() } else { places.last() }).copied() else { continue };
            match end {
                RouteEnd::Free => {}
                RouteEnd::On { .. } => _ = landing.insert((*r, e), here),
                RouteEnd::Point(t) => {
                    // Arrows and cable references of one name are one place.
                    let name = doc.named_points(*t).map_or(*t, |group| group.into_iter().chain([*t]).min().unwrap_or(*t));
                    let place = *points.entry(name).or_insert_with(|| same.fresh());
                    same.join(here, place);
                }
            }
        }
    }
    for (end, here) in landing {
        if let Some(there) = landed.get(&end) {
            same.join(here, *there);
        }
    }
    let tree = Walked::of(&mut same, &edges);
    let place = |t: &ConnectionPointId, same: &mut Same| points.get(t).map(|i| same.of(*i));
    let mut pairs = Vec::with_capacity(wires.len());
    for (k, (_, [a, b])) in wires.iter().enumerate() {
        if let (Some(a), Some(b)) = (place(a, &mut same), place(b, &mut same)) {
            pairs.push((k, [a, b]));
        }
    }
    let along = tree.tally(&pairs);
    let loops = tree.tally(&tree.closing);
    for (i, e) in edges.iter().enumerate() {
        let through = match tree.below.get(i).copied().flatten() {
            None => Through::Loop,
            Some(below) if loops.get(&below).is_some_and(|(n, _)| *n > 0) => Through::Loop,
            Some(below) => match along.get(&below).copied().unwrap_or_default() {
                (0, _) => Through::Nothing,
                (1, k) => usize::try_from(k).ok().and_then(|k| wires.get(k)).map_or(Through::Nothing, |(w, _)| Through::One(*w)),
                _ => Through::Several,
            },
        };
        out.entry(e.line).or_default().push(LineRun { from: e.from, to: e.to, through });
    }
}

/// How many pairs have one end beyond a run, and their numbers added up: with one pair, its number.
type Tally = (i64, i64);

/// The places of the net as a tree, and the runs that close a loop in it.
#[derive(Default)]
struct Walked {
    /// Each place after all those reached through it, with the one it is reached from.
    order: Vec<(usize, usize)>,
    /// For each run, the place reached along it; none for one that closes a loop.
    below: Vec<Option<usize>>,
    /// The two places of each run that closes a loop.
    closing: Vec<(usize, [usize; 2])>,
}

impl Walked {
    fn of(same: &mut Same, edges: &[Edge]) -> Walked {
        let mut around: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (i, e) in edges.iter().enumerate() {
            let [a, b] = e.ends.map(|x| same.of(x));
            around.entry(a).or_default().push((i, b));
            around.entry(b).or_default().push((i, a));
        }
        let mut out = Walked { below: vec![None; edges.len()], ..Walked::default() };
        let mut seen: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
        let mut used = vec![false; edges.len()];
        for root in around.keys() {
            if !seen.insert(*root) {
                continue;
            }
            let mut open = vec![(*root, *root, 0)];
            while let Some((at, from, next)) = open.last_mut() {
                let Some((i, to)) = around.get(at).and_then(|v| v.get(*next)).copied() else {
                    out.order.push((*at, *from));
                    open.pop();
                    continue;
                };
                *next += 1;
                let here = *at;
                if used.get_mut(i).is_none_or(|u| std::mem::replace(u, true)) {
                    continue;
                }
                if seen.insert(to) {
                    if let Some(b) = out.below.get_mut(i) {
                        *b = Some(to);
                    }
                    open.push((to, here, 0));
                } else {
                    out.closing.push((0, [here, to]));
                }
            }
        }
        out
    }

    /// For each place, the pairs that go in or out of what is reached through it.
    fn tally(&self, pairs: &[(usize, [usize; 2])]) -> BTreeMap<usize, Tally> {
        let mut sums: BTreeMap<usize, Tally> = BTreeMap::new();
        let mut add = |at: usize, n: i64, k: usize| {
            let x = sums.entry(at).or_default();
            *x = (x.0 + n, x.1 + n * i64::try_from(k).unwrap_or(0));
        };
        let mut at: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
        for (k, [a, b]) in pairs.iter().filter(|(_, [a, b])| a != b) {
            add(*a, 1, *k);
            add(*b, 1, *k);
            at.entry(*a).or_default().push((*k, *b));
            at.entry(*b).or_default().push((*k, *a));
        }
        // Where the ways from a pair's two ends meet: the nearest place still open when the second is done.
        let mut up = Same((0..self.order.iter().map(|(p, _)| p + 1).max().unwrap_or(0)).collect());
        let mut done = std::collections::BTreeSet::new();
        for (p, from) in &self.order {
            done.insert(*p);
            for (k, other) in at.get(p).into_iter().flatten() {
                if done.contains(other) {
                    add(up.of(*other), -2, *k);
                }
            }
            up.join(*p, *from);
        }
        for (p, from) in &self.order {
            if p != from {
                let (n, k) = sums.get(p).copied().unwrap_or_default();
                let x = sums.entry(*from).or_default();
                *x = (x.0 + n, x.1 + k);
            }
        }
        sums
    }
}
