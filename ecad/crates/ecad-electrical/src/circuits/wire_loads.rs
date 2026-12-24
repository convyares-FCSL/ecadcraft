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
//! - **Not known**, so the whole net's current, which is never less than the wire's: a wire in a ring of the net's own joins;
//!   every wire of a net fed by two sources, of one reached through a potential only, of one whose lines are drawn in a
//!   ring, and of one whose points are not all joined by what is listed here.
//!
//! Excludes: what a load draws and what a net carries ([`super::load`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, RouteId, WireId};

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
        let net = self.doc.connectivity().net(n)?;
        if self.unclear.contains(&n) || drawn_in_a_ring(self.doc, &net.routes) {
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
                            Leaves::By(To::Load(d)) => {
                                r.loads.insert(*d);
                            }
                            Leaves::By(To::Source(k)) => r.source(k, n),
                            Leaves::By(_) => {}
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
    By(&'a To),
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
    out.extend(at.iter().filter(|(_, to)| matches!(to, To::Load(_) | To::Source(_))).map(|(t, to)| (Node::Point(*t), Leaves::By(to))));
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

/// What the wires and joins of a net run between: its points, what joins several of them at once, and what is around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    Point(ConnectionPointId),
    /// The points a device bridges inside, by the first of them.
    Bridge(ConnectionPointId),
    /// A strip's jumper bar.
    Bar(DeviceId, usize),
    /// The source itself, behind its outputs.
    Output,
    /// Another net of a ring this one is on.
    Net(NetKey),
    /// A device crossed, by one of its points.
    Cross(ConnectionPointId),
}
