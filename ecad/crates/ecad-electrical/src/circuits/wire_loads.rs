//! What each wire of a net carries: the loads past it, by the drawn wires, not all the net's.
//!
//! # Semantics
//! - Current comes into a net at one connection point: the source's own output, or the point it was crossed to from the
//!   net before ([`To::Output`]…). It leaves at the points of its loads, of the sources under it and of what is crossed to
//!   the next net.
//! - A net's points are joined by its wires, by a jumper bar, by a bridge inside a device and by a device that is crossed
//!   back to the same net. A wire that is the only way to some points carries what leaves at them, on the side away from
//!   where the current comes in: the first wire of a loop from terminal to terminal carries all, the last its own load's.
//! - **Not known**, so the whole net's current, which is never less than the wire's: a wire in a ring; a wire with current
//!   coming in on both its sides; every wire of a net fed by two sources, of one reached through a potential only, of one
//!   whose lines are drawn in a ring, of one that something past it leads back to by another way, and of one whose points
//!   are not all joined by what is listed here.
//!
//! Excludes: what a load draws and what a net carries ([`super::load`]).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, RouteId, WireId};

use super::load_tree::{LoadTree, SourceKey, To, Walk};

/// A net's wires with what is past each: the places in `out` of what leaves there. A wire that is not there may carry all
/// the net does.
pub(super) struct Sides<'a> {
    /// What leaves the net, in the order the wires lead to it.
    pub(super) out: Vec<&'a To>,
    pub(super) past: BTreeMap<WireId, Range<usize>>,
}

/// The nets of the load tree whose wires have a direction, and the jumper bars that join their points.
pub(super) struct Directions<'a> {
    doc: &'a Document,
    tree: &'a LoadTree,
    /// The nets where the way from the source is not one way.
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
                continue;
            }
            for (n, at) in &walk.at {
                for (_, to) in at {
                    let To::Net(m) = to else { continue };
                    if walk.parent.get(m) != Some(n) && walk.parent.get(n) != Some(m) {
                        // Two ways to one net: what is past it may come by either.
                        unclear.extend(walk.chain(*n).chain(walk.chain(*m)));
                    }
                }
            }
        }
        Directions { doc, tree, unclear, bars: BTreeMap::new() }
    }

    /// What is past each wire of net `n`, which source `key` walked; none when no wire of it has a direction.
    pub(super) fn sides(&mut self, key: &SourceKey, n: NetKey) -> Option<Sides<'a>> {
        let (_, walk) = self.tree.sources.get(key)?;
        let net = self.doc.connectivity().net(n)?;
        if self.unclear.contains(&n) || drawn_in_a_ring(self.doc, &net.routes) {
            return None;
        }
        let at = walk.at.get(&n)?;
        let mut g = Graph::default();
        for t in &net.connection_points {
            g.node(Node::Point(*t));
        }
        let mut wires: Vec<(usize, WireId)> = Vec::new();
        for w in &net.wires {
            let [a, b] = self.doc.wires().get(w)?.ends;
            wires.push((g.join(Node::Point(a), Node::Point(b)), *w));
        }
        for t in &net.connection_points {
            let inside = ecad_model::connectivity::bridged(self.doc, *t);
            if let Some(first) = inside.iter().min() {
                g.join(Node::Point(*t), Node::Bridge(*first.min(t)));
            }
            for (strip, bar) in self.bars_of(*t) {
                g.join(Node::Point(*t), Node::Bar(strip, bar));
            }
        }
        for (t, to) in at {
            // Crossed back to its own net, said from both its points.
            if let To::Point(x) = to
                && t < x
            {
                g.join(Node::Point(*t), Node::Point(*x));
            }
        }
        let (ins, outs): (Vec<_>, Vec<_>) = at.iter().filter(|(_, to)| !matches!(to, To::Point(_))).partition(|(_, to)| comes_in(walk, n, to));
        let ins: Vec<usize> = ins.into_iter().map(|(t, _)| g.node(Node::Point(*t))).collect();
        let outs: Vec<(usize, &To)> = outs.into_iter().map(|(t, to)| (g.node(Node::Point(*t)), to)).collect();
        let found = g.search(*ins.first()?);
        // Something the wires and joins do not lead to: joined in a way that is not known here.
        let mut order: Vec<(usize, &To)> = outs.into_iter().map(|(x, to)| Some((found.place(x)?, to))).collect::<Option<_>>()?;
        let ins: Vec<usize> = ins.into_iter().map(|x| found.place(x)).collect::<Option<_>>()?;
        order.sort_by_key(|(place, _)| *place);
        let past = wires
            .into_iter()
            .filter_map(|(edge, w)| {
                let far = found.far.get(&edge)?;
                if ins.iter().any(|x| far.contains(x)) {
                    return None;
                }
                let upto = |end: usize| order.partition_point(|(place, _)| *place < end);
                Some((w, upto(far.start)..upto(far.end)))
            })
            .collect();
        Some(Sides { out: order.into_iter().map(|(_, to)| to).collect(), past })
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

/// Whether current comes into net `n` there: the source's output, or the net it was crossed from.
fn comes_in(walk: &Walk, n: NetKey, to: &To) -> bool {
    match to {
        To::Output => true,
        To::Net(m) => walk.parent.get(m) != Some(&n),
        To::Load(_) | To::Source(_) | To::Point(_) => false,
    }
}

/// Whether the lines `routes` of a net are drawn in a ring. Arrows of one name are no line: they do not close one.
fn drawn_in_a_ring(doc: &Document, routes: &BTreeSet<RouteId>) -> bool {
    #[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
    enum At {
        Line(RouteId),
        Point(ConnectionPointId),
    }
    fn top(of: &mut BTreeMap<At, At>, mut x: At) -> At {
        while let Some(up) = of.get(&x).copied() {
            // Halve the way up for the next one that asks.
            if let Some(above) = of.get(&up).copied() {
                of.insert(x, above);
            }
            x = up;
        }
        x
    }
    let mut of: BTreeMap<At, At> = BTreeMap::new();
    for r in routes {
        for e in doc.routes().get(r).into_iter().flat_map(|r| r.ends) {
            let other = match e {
                RouteEnd::Point(t) => At::Point(t),
                RouteEnd::On { route, .. } => At::Line(route),
                RouteEnd::Free => continue,
            };
            let (a, b) = (top(&mut of, At::Line(*r)), top(&mut of, other));
            if a == b {
                return true;
            }
            of.insert(a, b);
        }
    }
    false
}

/// What the wires and joins of a net run between: its points, and what joins several of them at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Point(ConnectionPointId),
    /// The points a device bridges inside, by the first of them.
    Bridge(ConnectionPointId),
    /// A strip's jumper bar.
    Bar(DeviceId, usize),
}

/// The points of a net and what joins them.
#[derive(Default)]
struct Graph {
    places: BTreeMap<Node, usize>,
    /// Each node's joins: the other node and the join's number.
    next: Vec<Vec<(usize, usize)>>,
    joins: usize,
}

/// A search from where the current comes in: each node's place in the order it was found, and what is past each join
/// that is the only way there, as places.
struct Found {
    place: Vec<Option<usize>>,
    far: BTreeMap<usize, Range<usize>>,
}

impl Found {
    fn place(&self, node: usize) -> Option<usize> {
        self.place.get(node).copied().flatten()
    }
}

impl Graph {
    fn node(&mut self, n: Node) -> usize {
        let next = &mut self.next;
        *self.places.entry(n).or_insert_with(|| {
            next.push(Vec::new());
            next.len() - 1
        })
    }

    /// Join `a` and `b`; the join's number.
    fn join(&mut self, a: Node, b: Node) -> usize {
        let (a, b, edge) = (self.node(a), self.node(b), self.joins);
        self.joins += 1;
        for (x, y) in [(a, b), (b, a)] {
            if let Some(v) = self.next.get_mut(x) {
                v.push((y, edge));
            }
        }
        edge
    }

    /// Search depth-first from `from`. What is found past a join has its places in one run; the join is the only way
    /// there when nothing found past it is joined to a node found before.
    fn search(&self, from: usize) -> Found {
        struct Step {
            node: usize,
            /// The join it was found by.
            by: Option<usize>,
            place: usize,
            /// The earliest place reached from here or past here.
            back: usize,
            tried: usize,
        }
        let mut found = Found { place: vec![None; self.next.len()], far: BTreeMap::new() };
        let mut count = 0;
        let mut open = |place: &mut Vec<Option<usize>>, node: usize, by: Option<usize>| {
            let at = count;
            count += 1;
            if let Some(p) = place.get_mut(node) {
                *p = Some(at);
            }
            Step { node, by, place: at, back: at, tried: 0 }
        };
        let mut way = vec![open(&mut found.place, from, None)];
        let mut last = 0;
        while let Some(here) = way.last_mut() {
            if let Some((to, edge)) = self.next.get(here.node).and_then(|v| v.get(here.tried)).copied() {
                here.tried += 1;
                if here.by == Some(edge) {
                    continue;
                }
                match found.place(to) {
                    Some(p) => here.back = here.back.min(p),
                    None => {
                        let step = open(&mut found.place, to, Some(edge));
                        last = step.place;
                        way.push(step);
                    }
                }
                continue;
            }
            let Some(done) = way.pop() else { break };
            if let Some(up) = way.last_mut() {
                up.back = up.back.min(done.back);
                if let Some(edge) = done.by.filter(|_| done.back == done.place) {
                    found.far.insert(edge, done.place..last + 1);
                }
            }
        }
        found
    }
}
