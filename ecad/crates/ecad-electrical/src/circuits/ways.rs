//! The ways of a source's walk to its loads: what is past each net, and past each way out of one.
//!
//! # Semantics
//! - A **way** runs from an output of the source from net to net, across the devices between them, and is in each net once: a
//!   net's own wires hold all of it at one voltage, so nothing leaves it to come back to it. For the same reason a way
//!   from one output does not go through the net of another, nor through the net the output is fed on.
//! - Which contacts are closed is not known. A load is **past** a net when some way to it goes through the net, so each of
//!   two contacts in parallel, and each net between contacts beside another, carries all of the load.
//! - Each load counts once however many ways lead to it.
//! - Excludes: what a wire of a net carries ([`super::wire_loads`]) and what a load draws ([`super::load`]).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use ecad_model::{ConnectionPointId, DeviceId, NetKey};

use super::graph::{Found, Graph};
use super::load_tree::{SourceKey, To, Walk};

/// What a way runs through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Place {
    Net(NetKey),
    /// The connection points a device is crossed between, by one of them.
    Cross(ConnectionPointId),
}

/// The loads and the sources reached past some place, each source with the points of it that were reached: the poles that are fed
/// there. None of them when only the net is known.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Reached<'a> {
    pub(super) loads: BTreeSet<DeviceId>,
    pub(super) branches: BTreeMap<&'a SourceKey, BTreeSet<ConnectionPointId>>,
    /// Some of it is past a net or a device, not at a point its own wires lead to.
    pub(super) further: bool,
    /// Something past it is counted by no source.
    pub(super) left_out: bool,
    /// Something its source feeds through a potential only may come by it.
    pub(super) elsewhere: bool,
}

impl<'a> Reached<'a> {
    /// All that `walk` reached.
    pub(super) fn all(walk: &'a Walk) -> Self {
        let loads = walk.loads.keys().copied().collect();
        let mut all = Reached { loads, further: true, left_out: !walk.left_out.is_empty(), ..Reached::default() };
        sources_on(walk).for_each(|(_, k, at)| all.source(k, at));
        all
    }

    pub(super) fn add(&mut self, other: &Reached<'a>) {
        self.loads.extend(&other.loads);
        self.further |= other.further;
        self.left_out |= other.left_out;
        self.elsewhere |= other.elsewhere;
        for (k, at) in &other.branches {
            self.branches.entry(*k).or_default().extend(at);
        }
    }

    pub(super) fn source(&mut self, k: &'a SourceKey, at: Option<ConnectionPointId>) {
        self.branches.entry(k).or_default().extend(at);
    }
}

/// Each source `walk` reached, with the net and, where the walk has it, the point.
fn sources_on(walk: &Walk) -> impl Iterator<Item = (NetKey, &SourceKey, Option<ConnectionPointId>)> {
    let nets = walk.branch_nets.iter().flat_map(|(k, nets)| nets.iter().map(move |n| (*n, k, None)));
    let points =
        walk.at.iter().flat_map(|(n, at)| at.iter().filter_map(move |(t, to)| if let To::Source(k) = to { Some((*n, k, Some(*t))) } else { None }));
    nets.chain(points)
}

/// The net and the point of it that a join leads from, and the device crossed there.
#[derive(Debug, Clone, Copy)]
pub(super) struct Port {
    pub(super) net: NetKey,
    pub(super) point: ConnectionPointId,
    pub(super) cross: ConnectionPointId,
}

/// The ways from one output's net.
struct From {
    found: Found<Place>,
    /// The joins of each ring, or the single join, by its first place.
    joins: BTreeMap<usize, Vec<Port>>,
    /// The first places of the rings and single joins entered at each place.
    rings: BTreeMap<usize, Vec<usize>>,
}

impl From {
    /// All that is past each ring or single join entered at place `at`, with its joins.
    fn entered_at(&self, at: usize) -> impl Iterator<Item = (Range<usize>, &[Port])> {
        let tops = self.rings.get(&at).into_iter().flatten();
        tops.filter_map(|top| Some((self.found.beyond(*top)?.1, self.joins.get(top)?.as_slice())))
    }

    /// The rings entered at net `n`, which is place `at`, that leave it at several points.
    fn back_to(&self, at: usize, n: NetKey) -> Vec<(usize, Vec<ConnectionPointId>)> {
        let of = |top: &usize| {
            let points: BTreeSet<ConnectionPointId> = self.joins.get(top)?.iter().filter(|p| p.net == n).map(|p| p.point).collect();
            (points.len() > 1).then(|| (*top, points.into_iter().collect()))
        };
        self.rings.get(&at).into_iter().flatten().filter_map(of).collect()
    }
}

/// The ways of one walk.
pub(super) struct Ways<'a> {
    /// What is reached on each net itself.
    own: BTreeMap<NetKey, Reached<'a>>,
    graph: Graph<Place>,
    from: Vec<From>,
}

/// What leaves a net or a place beside it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Exit {
    /// What is reached on this net.
    Own(NetKey),
    /// All that these places of the ways reach.
    Past(Range<usize>),
}

/// The surroundings of a net on the ways from one output.
pub(super) struct Around {
    /// Which output's ways they are.
    pub(super) of: usize,
    /// Where current comes from; none for the output's own net.
    pub(super) from: Option<Place>,
    /// The joins of the ring the net is on, or the one that leads to it.
    pub(super) ring: Vec<Port>,
    /// What leaves the ring at its other places.
    pub(super) beside: Vec<(Place, Exit)>,
    /// What leaves the net by crossing a device, by the point it leaves at.
    pub(super) out: Vec<(ConnectionPointId, Exit)>,
    /// The number of the ring the net is on, or of the join that leads to it; none for the output's own net.
    pub(super) on: Option<usize>,
    /// Each ring that leaves the net at several of its points and so comes back to it, by its number, with the points.
    pub(super) back: Vec<(usize, Vec<ConnectionPointId>)>,
}

impl<'a> Ways<'a> {
    pub(super) fn of(walk: &'a Walk) -> Ways<'a> {
        let mut own: BTreeMap<NetKey, Reached<'a>> = BTreeMap::new();
        for (d, nets) in &walk.loads {
            for n in nets {
                own.entry(*n).or_default().loads.insert(*d);
            }
        }
        for (n, k, at) in sources_on(walk) {
            own.entry(n).or_default().source(k, at);
        }
        walk.left_out.iter().for_each(|n| own.entry(*n).or_default().left_out = true);
        walk.elsewhere.iter().for_each(|n| own.entry(*n).or_default().elsewhere = true);
        let mut graph: Graph<Place> = Graph::default();
        for n in &walk.nets {
            graph.place(Place::Net(*n));
        }
        let ports: Vec<(usize, Port)> = crossings(walk)
            .into_iter()
            .map(|((cross, point), net)| (graph.join(Place::Net(net), Place::Cross(cross)), Port { net, point, cross }))
            .collect();
        let starts: Vec<usize> = walk.starts().filter_map(|n| graph.get(Place::Net(n))).collect();
        let fed_on: BTreeMap<usize, usize> =
            walk.fed_on.iter().filter_map(|(n, on)| Some((graph.get(Place::Net(*n))?, graph.get(Place::Net(*on))?))).collect();
        let from = starts
            .iter()
            .map(|s| {
                let shut: BTreeSet<usize> = starts.iter().copied().filter(|x| x != s).chain(fed_on.get(s).copied()).collect();
                let found = graph.search(*s, &shut);
                let mut joins: BTreeMap<usize, Vec<Port>> = BTreeMap::new();
                for (join, port) in &ports {
                    if let Some(top) = found.top_of(*join) {
                        joins.entry(top).or_default().push(*port);
                    }
                }
                let mut rings: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
                for top in joins.keys() {
                    if let Some((at, _)) = found.beyond(*top) {
                        rings.entry(at).or_default().push(*top);
                    }
                }
                From { found, joins, rings }
            })
            .collect();
        Ways { own, graph, from }
    }

    /// What is past each net.
    pub(super) fn nets(&self) -> BTreeMap<NetKey, Reached<'a>> {
        let mut out: BTreeMap<NetKey, Reached<'a>> = BTreeMap::new();
        for (of, f) in self.from.iter().enumerate() {
            // The nets of a ring have the same past them.
            let mut known: BTreeMap<Option<usize>, Reached<'a>> = BTreeMap::new();
            for (i, name) in f.found.names_in(&(0..usize::MAX)).enumerate() {
                let Place::Net(n) = name else { continue };
                let top = f.found.top(i);
                let past = known.entry(top).or_insert_with(|| {
                    let mut r = Reached::default();
                    let all = top.and_then(|t| f.found.beyond(t)).map_or(0..usize::MAX, |(_, past)| past);
                    self.add(of, &Exit::Past(all), &mut r);
                    r
                });
                out.entry(n).or_default().add(past);
            }
        }
        out
    }

    /// Add what leaves by `exit`, on the ways of output `of`, to `to`.
    pub(super) fn add(&self, of: usize, exit: &Exit, to: &mut Reached<'a>) {
        to.further = true;
        let mut own = |n: &NetKey| {
            if let Some(r) = self.own.get(n) {
                to.add(r);
            }
        };
        match exit {
            Exit::Own(n) => own(n),
            Exit::Past(places) => {
                let Some(f) = self.from.get(of) else { return };
                for name in f.found.names_in(places) {
                    if let Place::Net(n) = name {
                        own(&n);
                    }
                }
            }
        }
    }

    /// Add all that is past net `n`, on the ways of output `of`, to `to`.
    pub(super) fn past_net(&self, of: usize, n: NetKey, to: &mut Reached<'a>) {
        let Some(f) = self.from.get(of) else { return };
        let past = self.graph.get(Place::Net(n)).and_then(|p| f.found.number(p)).and_then(|i| f.found.beyond(f.found.top(i)?));
        self.add(of, &Exit::Past(past.map_or(0..usize::MAX, |(_, past)| past)), to);
    }

    /// The surroundings of net `n` on the ways from each output that lead to it.
    pub(super) fn around(&self, n: NetKey) -> Vec<Around> {
        let mut out = Vec::new();
        for (of, f) in self.from.iter().enumerate() {
            let number = |p: Place| f.found.number(self.graph.get(p)?);
            let Some(i) = number(Place::Net(n)) else { continue };
            let top = f.found.top(i);
            let entry = top.and_then(|t| f.found.beyond(t)).map(|(from, _)| from);
            let ring = top.and_then(|t| f.joins.get(&t)).cloned().unwrap_or_default();
            // Each place of the ring but the net and the one it is entered at.
            let places: BTreeSet<Place> = ring.iter().flat_map(|p| [Place::Net(p.net), Place::Cross(p.cross)]).collect();
            let mut beside = Vec::new();
            for name in places {
                let Some(v) = number(name).filter(|v| *v != i && Some(*v) != entry) else { continue };
                if let Place::Net(m) = name {
                    beside.push((name, Exit::Own(m)));
                }
                beside.extend(f.entered_at(v).map(|(past, _)| (name, Exit::Past(past))));
            }
            let own = f.entered_at(i).flat_map(|(past, joins)| {
                let here = joins.iter().filter(|p| p.net == n);
                here.map(move |p| (p.point, Exit::Past(past.clone())))
            });
            let out_by = own.collect();
            out.push(Around { of, from: entry.and_then(|e| f.found.name(e)), ring, beside, out: out_by, on: top, back: f.back_to(i, n) });
        }
        out
    }

    /// The nets on the ways of each output that lie on a ring which comes back to a net at another of its points, that net
    /// first, each with the number of the output.
    pub(super) fn beside_a_net(&self) -> Vec<(usize, NetKey)> {
        let mut out = Vec::new();
        for (of, f) in self.from.iter().enumerate() {
            let mut back: BTreeSet<usize> = BTreeSet::new();
            for (i, name) in f.found.names_in(&(0..usize::MAX)).enumerate() {
                let Place::Net(n) = name else { continue };
                let own = f.back_to(i, n);
                if !own.is_empty() || f.found.top(i).is_some_and(|t| back.contains(&t)) {
                    out.push((of, n));
                }
                back.extend(own.into_iter().map(|(ring, _)| ring));
            }
        }
        out
    }
}

/// Each connection point a way crosses a device at, after the first point of those joined there, with its net.
fn crossings(walk: &Walk) -> BTreeMap<(ConnectionPointId, ConnectionPointId), NetKey> {
    fn first(of: &BTreeMap<ConnectionPointId, ConnectionPointId>, mut t: ConnectionPointId) -> ConnectionPointId {
        while let Some(up) = of.get(&t) {
            t = *up;
        }
        t
    }
    let mut of: BTreeMap<ConnectionPointId, ConnectionPointId> = BTreeMap::new();
    let mut net: BTreeMap<ConnectionPointId, NetKey> = BTreeMap::new();
    // A device that gives out at several points, a PLC slot at its channels, does not lead from one of them to another: each
    // point that leads nowhere is a crossing of its own.
    let back: BTreeSet<ConnectionPointId> =
        walk.at.values().flatten().filter_map(|(t, to)| if let To::Net(..) = to { Some(*t) } else { None }).collect();
    let mut out: BTreeMap<(ConnectionPointId, ConnectionPointId), NetKey> = BTreeMap::new();
    for (n, at) in &walk.at {
        for (t, to) in at {
            let To::Net(m, x) = to else { continue };
            if !back.contains(x) {
                out.insert((*x, *t), *n);
                out.insert((*x, *x), *m);
                continue;
            }
            net.insert(*t, *n);
            net.insert(*x, *m);
            let (a, b) = (first(&of, *t), first(&of, *x));
            if a != b {
                of.insert(a.max(b), a.min(b));
            }
        }
    }
    out.extend(net.into_iter().map(|(t, n)| ((first(&of, t), t), n)));
    out
}
