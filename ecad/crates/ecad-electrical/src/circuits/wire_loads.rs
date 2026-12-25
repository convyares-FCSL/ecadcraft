//! What each wire of a net carries: the loads past it, by the drawn wires, not all the net's.
//!
//! # Semantics
//! - Current comes into a net at the source's own output, or where a device is crossed from another net on a way to a load
//!   ([`super::ways`]). It leaves at the points of its loads, of the sources under it and of what is crossed to the next net.
//! - A net's points are joined by its wires, by a jumper bar, by a bridge inside a device and by a device that is crossed
//!   back to the same net. A wire that is the only join between two parts of a net carries what leaves on one side when
//!   current comes in on the other: the first wire of a loop from terminal to terminal carries all, the last its own load's.
//! - Between two contacts in parallel current can come in on both sides of a wire. It carries all it can by any of the
//!   contacts being closed.
//! - The lines of a net can be drawn in a ring its wires do not show, as the wires join the points without one. A wire that
//!   runs along such a ring is in it; one that hangs from it, a lamp's own lead, is not.
//! - **Not known**, so the whole net's current, which is never less than the wire's: a wire in a ring of the net's own joins
//!   or of its lines; every wire of a net fed by two sources, of one reached through a potential only, and of one whose
//!   points are not all joined by what is listed here.
//! - A ring of lines can go on by an arrow and come back by another of its name. Arrows of one name with only lines between
//!   them, as at the two ends of a rail, are one place of it, so a rail is no ring by itself.
//!
//! - Each pole of a breaker is a place of its own: the lead to one of them carries what that pole feeds.
//!
//! Excludes: what a load draws and what a net carries ([`super::load`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetData, NetKey, RouteId, WireId};

use super::graph::Graph;
use super::load_tree::{LoadTree, SourceKey, To};
use super::ways::{Around, Exit, Place, Reached, Ways};

/// The most joins of one ring that is looked at for each net on it. The wires on a larger one count all their net's.
const MOST_ROUND: usize = 512;

/// What each wire of a net carries. A wire that is not there may carry all the net does.
#[derive(Default)]
pub(super) struct Carried<'a> {
    pub(super) wires: BTreeMap<WireId, usize>,
    /// What several wires carry is there once.
    pub(super) reached: Vec<Reached<'a>>,
}

/// The nets of the load tree whose wires have a direction, and the jumper bars that join their points.
pub(super) struct Directions<'a> {
    doc: &'a Document,
    tree: &'a LoadTree,
    /// The nets where the way from the source is not known.
    unclear: BTreeSet<NetKey>,
    /// The jumper bars of the strips asked for so far: the joined groups of each, by point.
    bars: BTreeMap<DeviceId, BTreeMap<ConnectionPointId, Vec<usize>>>,
}

impl<'a> Directions<'a> {
    pub(super) fn new(doc: &'a Document, tree: &'a LoadTree) -> Self {
        let mut walked: BTreeSet<NetKey> = BTreeSet::new();
        let mut unclear: BTreeSet<NetKey> = BTreeSet::new();
        for (_, walk) in tree.sources.values() {
            unclear.extend(walk.nets.iter().filter(|n| !walked.insert(**n)));
            if walk.bounded {
                unclear.extend(&walk.nets);
            }
        }
        Directions { doc, tree, unclear, bars: BTreeMap::new() }
    }

    /// What each wire of net `n`, which source `key` walked by `ways`, carries; none when no wire of it has a direction.
    pub(super) fn carried(&mut self, ways: &Ways<'a>, key: &SourceKey, n: NetKey) -> Option<Carried<'a>> {
        let (_, walk) = self.tree.sources.get(key)?;
        if self.unclear.contains(&n) {
            return None;
        }
        let at = walk.at.get(&n)?;
        let outputs: Vec<ConnectionPointId> = at.iter().filter(|(_, to)| matches!(to, To::Output)).map(|(t, _)| *t).collect();
        let (inside, wires) = self.inside(n, at, &outputs)?;
        let mut on: BTreeMap<WireId, Vec<usize>> = BTreeMap::new();
        let mut reached: Vec<Reached<'a>> = Vec::new();
        let around = ways.around(n);
        for a in &around {
            if a.ring.len() > MOST_ROUND {
                return None;
            }
            let from = match a.from {
                Some(Place::Net(m)) => Node::Net(m),
                Some(Place::Cross(t)) => Node::Cross(t),
                None if outputs.is_empty() => return None,
                None => Node::Output,
            };
            let (graph, exits) = with_surroundings(inside.clone(), n, a, at);
            let found = graph.search(graph.get(from)?, &BTreeSet::new());
            // Something the wires and joins do not lead to is joined in a way that is not known here.
            let number = |p: Node| found.number(graph.get(p)?);
            let mut out: Vec<(usize, &Leaves<'_, '_>)> = exits.iter().map(|(p, to)| Some((number(*p)?, to))).collect::<Option<_>>()?;
            out.sort_by_key(|(at, _)| *at);
            // Wires one after the other often have the same past them.
            let mut known: BTreeMap<(usize, usize), usize> = BTreeMap::new();
            for (w, join) in &wires {
                let past = found.over(*join)?.past;
                let upto = |end: usize| out.partition_point(|(at, _)| *at < end);
                let part = (upto(past.start), upto(past.end));
                let i = *known.entry(part).or_insert_with(|| {
                    let mut r = Reached::default();
                    for (_, to) in out.get(part.0..part.1).unwrap_or_default() {
                        match to {
                            Leaves::By(_, To::Load(d)) => {
                                r.loads.insert(*d);
                            }
                            Leaves::By(t, To::Source(k)) => r.source(k, Some(*t)),
                            Leaves::By(_, To::LeftOut) => r.left_out = true,
                            Leaves::By(..) => {}
                            Leaves::On(exit) => ways.add(a.of, exit, &mut r),
                        }
                    }
                    reached.push(r);
                    reached.len() - 1
                });
                on.entry(*w).or_default().push(i);
            }
        }
        if around.len() < 2 {
            let wires = on.into_iter().filter_map(|(w, i)| Some((w, *i.first()?))).collect();
            return Some(Carried { wires, reached });
        }
        // By the ways from each output, together.
        let mut out = Carried::default();
        let mut known: BTreeMap<Vec<usize>, usize> = BTreeMap::new();
        for (w, by) in on {
            let i = *known.entry(by).or_insert_with_key(|by| {
                let mut all = Reached::default();
                by.iter().filter_map(|i| reached.get(*i)).for_each(|r| all.add(r));
                out.reached.push(all);
                out.reached.len() - 1
            });
            out.wires.insert(w, i);
        }
        Some(out)
    }

    /// The points of net `n` and what joins them, with the source's `outputs` on it, and its wires that lie on no ring
    /// of it, each with its join. None when it is joined in a way that is not known here.
    fn inside(&mut self, n: NetKey, at: &[(ConnectionPointId, To)], outputs: &[ConnectionPointId]) -> Option<(Graph<Node>, Vec<(WireId, usize)>)> {
        let net = self.doc.connectivity().net(n)?;
        let mut g: Graph<Node> = Graph::default();
        for t in &net.connection_points {
            g.place(Node::Point(*t));
        }
        let mut wires: Vec<(WireId, usize)> = Vec::new();
        for w in &net.wires {
            let [a, b] = self.doc.wires().get(w)?.ends;
            wires.push((*w, g.join(Node::Point(a), Node::Point(b))));
        }
        // What joins its points beside the wires.
        let mut beside: Vec<(Node, Node)> = Vec::new();
        for t in &net.connection_points {
            let inside = ecad_model::connectivity::bridged(self.doc, *t);
            if let Some(first) = inside.iter().min() {
                beside.push((Node::Point(*t), Node::Bridge(*first.min(t))));
            }
            for (strip, bar) in self.bars_of(*t) {
                beside.push((Node::Point(*t), Node::Bar(strip, bar)));
            }
        }
        for (t, to) in at {
            // Crossed back to its own net, said from both its points.
            if let To::Point(x) = to
                && t < x
            {
                beside.push((Node::Point(*t), Node::Point(*x)));
            }
        }
        for (a, b) in drawn_rings(self.doc, net, &beside)?.into_iter().chain(beside) {
            g.join(a, b);
        }
        for t in outputs {
            g.join(Node::Output, Node::Point(*t));
        }
        let first = at.first().map(|(t, _)| *t)?;
        let found = g.search(g.get(Node::Point(first))?, &BTreeSet::new());
        wires.retain(|(_, join)| found.over(*join).is_some_and(|o| o.alone));
        Some((g, wires))
    }

    /// The jumper bars that name connection point `t`.
    fn bars_of(&mut self, t: ConnectionPointId) -> Vec<(DeviceId, usize)> {
        let doc = self.doc;
        let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) else { return Vec::new() };
        let Some(d) = doc.devices().get(&c).filter(|d| matches!(d.device_type, DeviceType::TerminalStrip(_))) else { return Vec::new() };
        let bars = self.bars.entry(c).or_insert_with(|| {
            let mut by: BTreeMap<ConnectionPointId, Vec<usize>> = BTreeMap::new();
            for (i, points) in ecad_model::connectivity::jumper_bars::joined(doc, c, d).into_iter().enumerate() {
                for t in points {
                    by.entry(t).or_default().push(i);
                }
            }
            by
        });
        bars.get(&t).into_iter().flatten().map(|i| (c, *i)).collect()
    }
}

/// What leaves a net at a point of it, or a place beside it.
enum Leaves<'a, 'x> {
    By(ConnectionPointId, &'a To),
    On(&'x Exit),
}

/// `inside`, the points of net `n`, with the ring around it, and what leaves at each place.
fn with_surroundings<'a, 'x>(
    mut inside: Graph<Node>, n: NetKey, around: &'x Around, at: &'a [(ConnectionPointId, To)],
) -> (Graph<Node>, Vec<(Node, Leaves<'a, 'x>)>) {
    for p in &around.ring {
        let here = if p.net == n { Node::Point(p.point) } else { Node::Net(p.net) };
        inside.join(here, Node::Cross(p.cross));
    }
    let mut out: Vec<(Node, Leaves<'a, 'x>)> = Vec::new();
    out.extend(
        at.iter().filter(|(_, to)| matches!(to, To::Load(_) | To::Source(_) | To::LeftOut)).map(|(t, to)| (Node::Point(*t), Leaves::By(*t, to))),
    );
    out.extend(around.out.iter().map(|(t, exit)| (Node::Point(*t), Leaves::On(exit))));
    out.extend(around.beside.iter().map(|(p, exit)| {
        let at = match p {
            Place::Net(m) => Node::Net(*m),
            Place::Cross(t) => Node::Cross(*t),
        };
        (at, Leaves::On(exit))
    }));
    (inside, out)
}

/// The rings the lines of `net` are drawn in, each as joins from the ring to the points on it and to both ends of every wire
/// that runs along it. `beside` is what joins the net's points beside its lines. None when a line cannot be placed.
fn drawn_rings(doc: &Document, net: &NetData, beside: &[(Node, Node)]) -> Option<Vec<(Node, Node)>> {
    let mut joins: Vec<(Node, Node)> = segments(doc, &net.routes)?;
    let pieces = joins.len();
    // A ring of lines often closes through a terminal, from one of its clamps to another, or by arrows of one name.
    let named = arrows(doc, &joins);
    joins.extend(beside);
    joins.extend(named);
    let mut lines: Graph<Node> = Graph::default();
    for (a, b) in &joins {
        lines.join(*a, *b);
    }
    // Each ring's joins, by the search that found it and its first place there.
    let mut rings: BTreeMap<(usize, usize), BTreeSet<usize>> = BTreeMap::new();
    let mut seen: BTreeSet<Node> = BTreeSet::new();
    let mut searches = Vec::new();
    for (a, _) in &joins {
        if seen.contains(a) {
            continue;
        }
        let found = lines.search(lines.get(*a)?, &BTreeSet::new());
        seen.extend(found.names_in(&(0..usize::MAX)));
        searches.push(found);
    }
    for (search, found) in searches.iter().enumerate() {
        for join in 0..joins.len() {
            if found.over(join).is_some_and(|o| !o.alone)
                && let Some(top) = found.top_of(join)
            {
                rings.entry((search, top)).or_default().insert(join);
            }
        }
    }
    // One of joins beside the lines alone is a ring already.
    rings.retain(|_, on| on.first().is_some_and(|j| *j < pieces));
    if rings.is_empty() {
        return Some(Vec::new());
    }
    let mut next: BTreeMap<Node, Vec<(Node, Option<usize>)>> = BTreeMap::new();
    let mut link = |a: Node, b: Node, join: Option<usize>| {
        next.entry(a).or_default().push((b, join));
        next.entry(b).or_default().push((a, join));
    };
    joins.iter().enumerate().for_each(|(i, (a, b))| link(*a, *b, Some(i)));
    let mut out = Vec::new();
    for (ring, on) in rings.values().enumerate() {
        let places: BTreeSet<Node> = on.iter().filter_map(|j| joins.get(*j)).flat_map(|(a, b)| [*a, *b]).collect();
        let from = hangs_from(&places, on, &next);
        let mut hub: BTreeSet<Node> = places.iter().copied().filter(|p| p.point().is_some()).collect();
        for w in &net.wires {
            let [a, b] = doc.wires().get(w)?.ends.map(Node::Point);
            // It leaves the ring where it came to it, so it does not run along it.
            if from.get(&a).is_none_or(|p| from.get(&b) != Some(p)) {
                hub.extend([a, b]);
            }
        }
        out.extend(hub.into_iter().map(|p| (p, Node::Ring(ring))));
    }
    Some(out)
}

/// The arrows among `pieces`, the pieces of a net's lines, each with the place all of its name are. Of those of one name with
/// only lines between them the first alone is there.
fn arrows(doc: &Document, pieces: &[(Node, Node)]) -> Vec<(Node, Node)> {
    // The first point of its name, for each point of a name; the points of devices have none.
    let mut first: BTreeMap<ConnectionPointId, Option<ConnectionPointId>> = BTreeMap::new();
    for t in pieces.iter().flat_map(|(a, b)| [a, b]).filter_map(|n| n.point()) {
        if !first.contains_key(&t) {
            let all = doc.named_points(t).unwrap_or_default();
            let of = all.iter().min().copied();
            first.extend(all.into_iter().chain([t]).map(|x| (x, of)));
        }
    }
    let name = |n: &Node| n.point().and_then(|t| first.get(&t).copied().flatten());
    let of_lines = |n: &Node| n.point().is_none() || name(n).is_some();
    let mut next: BTreeMap<Node, Vec<Node>> = BTreeMap::new();
    for (a, b) in pieces {
        for (x, y) in [(a, b), (b, a)] {
            let to = next.entry(*x).or_default();
            if of_lines(x) && of_lines(y) {
                to.push(*y);
            }
        }
    }
    let mut out = Vec::new();
    let mut seen: BTreeSet<Node> = BTreeSet::new();
    for start in next.keys().filter(|n| name(n).is_some()) {
        let mut here: BTreeSet<ConnectionPointId> = BTreeSet::new();
        let mut left = vec![*start];
        while let Some(x) = left.pop() {
            if !seen.insert(x) {
                continue;
            }
            if let Some(of) = name(&x)
                && here.insert(of)
            {
                out.push((x, Node::Named(of)));
            }
            left.extend(next.get(&x).into_iter().flatten());
        }
    }
    out
}

/// The place of the ring `places` that each thing hangs from, when it is one place only: reached by `next` without the
/// ring's own joins `on`.
fn hangs_from(places: &BTreeSet<Node>, on: &BTreeSet<usize>, next: &BTreeMap<Node, Vec<(Node, Option<usize>)>>) -> BTreeMap<Node, Node> {
    let mut from: BTreeMap<Node, Node> = places.iter().map(|p| (*p, *p)).collect();
    let mut two: BTreeSet<Node> = BTreeSet::new();
    let mut left: Vec<Node> = places.iter().copied().collect();
    while let Some(x) = left.pop() {
        let Some(at) = from.get(&x).copied() else { continue };
        for (y, _) in next.get(&x).into_iter().flatten().filter(|(_, j)| j.is_none_or(|j| !on.contains(&j))) {
            match from.get(y) {
                Some(other) if *other == at => {}
                Some(other) => two.extend([at, *other]),
                None => {
                    from.insert(*y, at);
                    left.push(*y);
                }
            }
        }
    }
    from.retain(|_, at| !two.contains(at));
    from
}

/// The lines of a net cut at each place where another line meets them: what each piece runs between. None when a line
/// meets one that is not there.
fn segments(doc: &Document, routes: &BTreeSet<RouteId>) -> Option<Vec<(Node, Node)>> {
    // How near two places on a line are one (mm).
    const ONE: f64 = 1e-6;
    let ends = |r: &RouteId| doc.routes().get(r).map(|x| x.ends);
    let mut met: BTreeMap<RouteId, Vec<f64>> = BTreeMap::new();
    for r in routes {
        for e in ends(r)? {
            if let RouteEnd::On { route, at } = e {
                routes.get(&route)?;
                met.entry(route).or_default().push(doc.routes().get(&route)?.along(at)?.0);
            }
        }
    }
    met.values_mut().for_each(|at| {
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| (*a - *b).abs() <= ONE);
    });
    // The place `s` along line `r`: its own end's, when it is there.
    let place = |r: RouteId, s: f64| -> Option<Node> {
        let route = doc.routes().get(&r)?;
        let long: f64 = route.points.windows(2).filter_map(|w| Some(w.first()?.dist(*w.get(1)?))).sum();
        let [first, last] = route.ends;
        for (end, at) in [(first, 0.0), (last, long)] {
            if let (RouteEnd::Point(t), true) = (end, (s - at).abs() <= ONE) {
                return Some(Node::Point(t));
            }
        }
        let i = met.get(&r)?.iter().position(|x| (x - s).abs() <= ONE)?;
        Some(Node::Line(r, i))
    };
    let mut out = Vec::new();
    for r in routes {
        let end = |e: RouteEnd| match e {
            RouteEnd::Point(t) => Some(Some(Node::Point(t))),
            RouteEnd::On { route, at } => Some(Some(place(route, doc.routes().get(&route)?.along(at)?.0)?)),
            RouteEnd::Free => Some(None),
        };
        let [first, last] = ends(r)?;
        let mut on: Vec<Node> = Vec::new();
        on.extend(end(first)?);
        for s in met.get(r).into_iter().flatten() {
            on.push(place(*r, *s)?);
        }
        on.extend(end(last)?);
        out.extend(on.windows(2).filter_map(|w| Some((*w.first()?, *w.get(1)?))).filter(|(a, b)| a != b));
    }
    Some(out)
}

/// What the wires and joins of a net run between: its points, what joins several of them at once, and what is around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Point(ConnectionPointId),
    /// The points a device bridges inside, by the first of them.
    Bridge(ConnectionPointId),
    /// A strip's jumper bar.
    Bar(DeviceId, usize),
    /// A place on a line where others meet it, by its order along the line.
    Line(RouteId, usize),
    /// The arrows of one name, or a core's points on its cable's references, by the first of them.
    Named(ConnectionPointId),
    /// A ring the net's lines are drawn in.
    Ring(usize),
    /// The source itself, behind its outputs.
    Output,
    /// Another net of a ring this one is on.
    Net(NetKey),
    /// A device crossed, by one of its points.
    Cross(ConnectionPointId),
}

impl Node {
    fn point(self) -> Option<ConnectionPointId> {
        if let Node::Point(t) = self { Some(t) } else { None }
    }
}
