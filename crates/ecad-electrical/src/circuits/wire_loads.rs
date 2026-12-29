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
//! - Contacts in parallel that are fed from two points of a net are a second way beside its wire between those points. What
//!   that wire carries is told as above, and beside it the most that can come round by the contacts ([`Directions::beside`]).
//! - Each pole of a breaker is a place of its own: the lead to one of them carries what that pole feeds.
//!
//! Excludes: what a load draws and what a net carries ([`super::load`]).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::rc::Rc;

use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetData, NetKey, RouteId, WireId};

use super::graph::Graph;
use super::links::Links;
use super::load_tree::{LoadTree, To, Walk};
use super::ways::{Around, Exit, Place, Reached, Ways};

/// The most joins of one ring that is looked at for each net on it. The wires on a larger one count all their net's.
const MOST_ROUND: usize = 512;

/// What each wire of a net carries. A wire that is not there may carry all the net does.
pub(super) struct Carried<'a> {
    /// Each wire with the number of what is past it.
    pub(super) wires: BTreeMap<WireId, usize>,
    pub(super) past: PastWires<'a>,
}

/// What is past the wires of a net; what several of them have past them is there once.
pub(super) enum PastWires<'a> {
    /// All that leaves the net, and the part of it that is past each wire. Of two parts one is in the other, or they are apart.
    Nested {
        leaves: Vec<Reached<'a>>,
        parts: Vec<Range<usize>>,
    },
    Each(Vec<Reached<'a>>),
}

/// The points of a net and what joins them, and its wires, each with its join and whether it lies on no ring of the net.
type Inside = (Graph<Node>, Vec<(WireId, usize, bool)>);

/// The wires of a net that share a second way beside a net's own wires, and all that can flow there.
struct Part<'a> {
    /// The ring that comes back to the net, by its number; none for the ring the net is on.
    ring: Option<usize>,
    wires: BTreeSet<WireId>,
    reached: Reached<'a>,
}

/// The nets of the load tree whose wires have a direction, and the jumper bars that join their points.
pub(super) struct Directions<'a> {
    doc: &'a Document,
    tree: &'a LoadTree,
    links: &'a Links,
    /// The jumper bars of the strips asked for so far: the joined groups of each, by point.
    bars: BTreeMap<DeviceId, BTreeMap<ConnectionPointId, Vec<usize>>>,
}

impl<'a> Directions<'a> {
    pub(super) fn new(doc: &'a Document, tree: &'a LoadTree, links: &'a Links) -> Self {
        Directions { doc, tree, links, bars: BTreeMap::new() }
    }

    /// Whether the way from the source to net `n` is not known: several walks come to it, or one that stopped at its bound.
    fn is_unclear(&self, n: NetKey) -> bool {
        let own = self.links.on(n).filter_map(|k| Some(&self.tree.sources.get(k)?.1));
        let mut walks = own.chain(self.links.incoming_on(n).filter_map(|e| self.tree.incoming.get(&e)));
        walks.next().is_some_and(|w| w.bounded || walks.next().is_some())
    }

    /// What each wire of net `n`, which `walk` came to by `ways`, carries; none when no wire of it has a direction.
    pub(super) fn carried(&mut self, ways: &Ways<'a>, walk: &'a Walk, n: NetKey) -> Option<Carried<'a>> {
        if self.is_unclear(n) {
            return None;
        }
        let at = walk.at.get(&n)?;
        let outputs: Vec<ConnectionPointId> = at.iter().filter(|(_, to)| matches!(to, To::Output)).map(|(t, _)| *t).collect();
        let (inside, wires) = self.inside(n, at, &outputs)?;
        // By the ways from each output: what leaves the net, the parts of it, and the part past each wire.
        let mut by_output: Vec<(Vec<Reached<'a>>, Vec<Range<usize>>, BTreeMap<WireId, usize>)> = Vec::new();
        for a in &ways.around(n) {
            if a.ring.len() > MOST_ROUND {
                return None;
            }
            let from = entry(a, &outputs)?;
            let (graph, exits) = with_surroundings(inside.clone(), n, a, at);
            let found = graph.search(graph.get(from)?, &BTreeSet::new());
            // Something the wires and joins do not lead to is joined in a way that is not known here.
            let number = |p: Node| found.number(graph.get(p)?);
            let mut out: Vec<(usize, &Leaves<'_, '_, '_>)> = exits.iter().map(|(p, to)| Some((number(*p)?, to))).collect::<Option<_>>()?;
            out.sort_by_key(|(at, _)| *at);
            let mut parts: Vec<Range<usize>> = Vec::new();
            // Wires one after the other often have the same past them.
            let mut known: BTreeMap<(usize, usize), usize> = BTreeMap::new();
            let mut on: BTreeMap<WireId, usize> = BTreeMap::new();
            for (w, join, _) in wires.iter().filter(|(.., alone)| *alone) {
                let past = found.over(*join)?.past;
                let upto = |end: usize| out.partition_point(|(at, _)| *at < end);
                let part = upto(past.start)..upto(past.end);
                let i = *known.entry((part.start, part.end)).or_insert_with(|| {
                    parts.push(part);
                    parts.len() - 1
                });
                on.insert(*w, i);
            }
            let leaves = out.iter().map(|leaf| gather(ways, a.of, std::slice::from_ref(leaf))).collect();
            by_output.push((leaves, parts, on));
        }
        if by_output.len() < 2 {
            let (leaves, parts, wires) = by_output.pop().unwrap_or_default();
            return Some(Carried { wires, past: PastWires::Nested { leaves, parts } });
        }
        // By the ways from each output, together.
        let mut out: BTreeMap<WireId, usize> = BTreeMap::new();
        let mut reached: Vec<Reached<'a>> = Vec::new();
        let mut known: BTreeMap<Vec<Option<usize>>, usize> = BTreeMap::new();
        for (w, ..) in wires.iter().filter(|(.., alone)| *alone) {
            let by: Vec<Option<usize>> = by_output.iter().map(|(.., on)| on.get(w).copied()).collect();
            let i = *known.entry(by).or_insert_with_key(|by| {
                let mut all = Reached::default();
                for ((leaves, parts, _), i) in by_output.iter().zip(by) {
                    let part = i.and_then(|i| parts.get(i)).cloned().unwrap_or_default();
                    leaves.get(part).unwrap_or_default().iter().for_each(|r| all.add(r));
                }
                reached.push(all);
                reached.len() - 1
            });
            out.insert(*w, i);
        }
        Some(Carried { wires: out, past: PastWires::Each(reached) })
    }

    /// The most that can flow in each wire on a second way beside a net's own wires, by the wires that share it: contacts in
    /// parallel that leave a net at two of its points and meet again take a part of what the net's wire between those points
    /// carries, and what comes back by them goes on past it. The part depends on the resistances, which are not known, so it
    /// is all that is past either. Where the wires of a net have no direction it is said of all of them.
    pub(super) fn beside(&mut self, ways: &Ways<'a>, walk: &'a Walk) -> Vec<(BTreeSet<WireId>, Rc<Reached<'a>>)> {
        let doc = self.doc;
        let mut out: Vec<(BTreeSet<WireId>, Rc<Reached<'a>>)> = Vec::new();
        // By each ring that comes back to a net, all that can flow round it.
        let mut round: BTreeMap<(usize, usize), Rc<Reached<'a>>> = BTreeMap::new();
        for (of, n) in ways.beside_a_net() {
            let Some(a) = ways.around(n).into_iter().find(|a| a.of == of) else { continue };
            let on = a.on.and_then(|ring| round.get(&(of, ring)).cloned());
            match self.beside_in(ways, walk.at.get(&n), n, &a, on.as_deref()) {
                Some(parts) => {
                    for Part { ring, wires, reached } in parts {
                        let reached = Rc::new(reached);
                        if let Some(ring) = ring {
                            round.insert((of, ring), reached.clone());
                        }
                        out.push((wires, reached));
                    }
                }
                None => {
                    // All its net carries, and all that comes back to it.
                    let mut all = on.as_deref().cloned().unwrap_or_default();
                    ways.past_net(of, n, &mut all);
                    let all = Rc::new(all);
                    a.back.iter().for_each(|(ring, _)| {
                        round.insert((of, *ring), all.clone());
                    });
                    out.push((doc.connectivity().net(n).map(|net| net.wires.iter().copied().collect()).unwrap_or_default(), all));
                }
            }
        }
        out
    }

    /// [`Self::beside`] in net `n`: for each ring that comes back to it, by its number, and for the ring it is on, which
    /// `on` can flow round, the wires that share it and all that is past them. None when the net's wires have no direction.
    fn beside_in(
        &mut self, ways: &Ways<'a>, at: Option<&'a Vec<(ConnectionPointId, To)>>, n: NetKey, a: &Around, on: Option<&Reached<'a>>,
    ) -> Option<Vec<Part<'a>>> {
        let at = at.filter(|_| !self.is_unclear(n) && a.ring.len() <= MOST_ROUND)?;
        let outputs: Vec<ConnectionPointId> = at.iter().filter(|(_, to)| matches!(to, To::Output)).map(|(t, _)| *t).collect();
        let (inside, wires) = self.inside(n, at, &outputs)?;
        let (mut graph, mut exits) = with_surroundings(inside, n, a, at);
        let mut joins: Vec<(Option<usize>, usize)> = Vec::new();
        if let Some(on) = on {
            exits.push((Node::Back(None), Leaves::Round(on)));
            let ports = a.ring.iter().filter(|p| a.from == Some(Place::Net(p.net)));
            let join = ports.map(|p| graph.join(Node::Back(None), Node::Cross(p.cross))).min()?;
            joins.push((None, join));
        }
        for (ring, points) in &a.back {
            let join = points.iter().map(|t| graph.join(Node::Back(Some(*ring)), Node::Point(*t))).min()?;
            joins.push((Some(*ring), join));
        }
        let found = graph.search(graph.get(entry(a, &outputs)?)?, &BTreeSet::new());
        let number = |p: Node| found.number(graph.get(p)?);
        let mut out: Vec<(usize, &Leaves<'_, '_, '_>)> = exits.iter().map(|(p, to)| Some((number(*p)?, to))).collect::<Option<_>>()?;
        out.sort_by_key(|(at, _)| *at);
        let mut parts = Vec::new();
        for (ring, join) in joins {
            let (top, past) = (found.top_of(join)?, found.over(join)?.past);
            let upto = |end: usize| out.partition_point(|(at, _)| *at < end);
            let reached = gather(ways, a.of, out.get(upto(past.start)..upto(past.end)).unwrap_or_default());
            let wires = wires.iter().filter(|(_, w, _)| found.top_of(*w) == Some(top)).map(|(w, ..)| *w).collect();
            parts.push(Part { ring, wires, reached });
        }
        Some(parts)
    }

    /// The points of net `n` and what joins them, with the source's `outputs` on it, and its wires. None when it is joined in a
    /// way that is not known here.
    fn inside(&mut self, n: NetKey, at: &[(ConnectionPointId, To)], outputs: &[ConnectionPointId]) -> Option<Inside> {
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
        let beside = self.without_wire(net, at);
        for (a, b) in drawn_rings(self.doc, net, &beside)?.into_iter().chain(beside) {
            g.join(a, b);
        }
        for t in outputs {
            g.join(Node::Output, Node::Point(*t));
        }
        let first = at.first().map(|(t, _)| *t)?;
        let found = g.search(g.get(Node::Point(first))?, &BTreeSet::new());
        let alone = |join: usize| found.over(join).is_some_and(|o| o.alone);
        Some((g, wires.into_iter().map(|(w, join)| (w, join, alone(join))).collect()))
    }

    /// What joins the points of `net` beside its wires, with what leads on from it `at` each.
    pub(super) fn without_wire(&mut self, net: &NetData, at: &[(ConnectionPointId, To)]) -> Vec<(Node, Node)> {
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
        beside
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
enum Leaves<'a, 'x, 'r> {
    By(ConnectionPointId, &'a To),
    On(&'x Exit),
    /// What can flow round the ring the net is on.
    Round(&'r Reached<'a>),
}

/// Where current comes into a net with `outputs` on it, by the ways around it.
fn entry(a: &Around, outputs: &[ConnectionPointId]) -> Option<Node> {
    match a.from {
        Some(Place::Net(m)) => Some(Node::Net(m)),
        Some(Place::Cross(t)) => Some(Node::Cross(t)),
        None => (!outputs.is_empty()).then_some(Node::Output),
    }
}

/// All that leaves by `exits`, on the ways of output `of`.
fn gather<'a>(ways: &Ways<'a>, of: usize, exits: &[(usize, &Leaves<'a, '_, '_>)]) -> Reached<'a> {
    let mut r = Reached::default();
    for (_, to) in exits {
        match to {
            Leaves::By(_, To::Load(d)) => {
                r.loads.insert(*d);
            }
            Leaves::By(t, To::Source(k)) => r.source(k, Some(*t)),
            Leaves::By(_, To::LeftOut) => r.left_out = true,
            Leaves::By(..) => {}
            Leaves::On(exit) => ways.add(of, exit, &mut r),
            Leaves::Round(on) => r.add(on),
        }
    }
    r
}

/// `inside`, the points of net `n`, with the ring around it, and what leaves at each place.
fn with_surroundings<'a, 'x, 'r>(
    mut inside: Graph<Node>, n: NetKey, around: &'x Around, at: &'a [(ConnectionPointId, To)],
) -> (Graph<Node>, Vec<(Node, Leaves<'a, 'x, 'r>)>) {
    for p in &around.ring {
        let here = if p.net == n { Node::Point(p.point) } else { Node::Net(p.net) };
        inside.join(here, Node::Cross(p.cross));
    }
    let mut out: Vec<(Node, Leaves<'a, 'x, 'r>)> = Vec::new();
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
pub(super) enum Node {
    Point(ConnectionPointId),
    /// Where a ring outside a net comes back to the net it left, by the ring's number; none for the ring the net is on.
    Back(Option<usize>),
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
