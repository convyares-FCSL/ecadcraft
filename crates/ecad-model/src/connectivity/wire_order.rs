//! A net's wire order: which pairs of its connection points the wires join, in order.
//!
//! # Semantics
//! - A net with points P1…Pn has n−1 wires, each between two connection points, in a stored order
//!   (`net_order` 1, 2, …), and after them one more for each cable core whose own line ([`Core::line`]) closes a loop: two cables side
//!   by side between two points, cables in a ring. Lines with no core that close one are wired once.
//! - **The order follows from the lines** as they stand, whatever order they were drawn in: the net is walked along its
//!   lines and each point is wired to the one met before it (`wire_walk` has the rule). A point takes more
//!   wires than it accepts only where the lines leave no other way; the over-count check reports it.
//! - **It is worked out when what the lines meet changes**, and kept otherwise. An edit after which a net has the same lines, and
//!   they meet the same connection points, lines and arrows in the same order (`wire_shape` says exactly what that is),
//!   leaves the net's wires as they were: a symbol, an arrow or a line that moves, turns or is mirrored, a page that gets
//!   another place in the book. So a tie, which goes by where things stand on the page, is settled when the net is wired and
//!   not again when something slides. The order can then be another than the same lines would give drawn anew;
//!   [`Order::Automatic`] always gives that one.
//! - **A net whose order a person chose** ([`Wire::order_from`]) keeps its wires. A point that leaves is cut out, its
//!   neighbours joined to each other (A–X–B becomes A–B); a point that joins is wired as the walk has it.
//! - Every operation costs time in proportion to the one net's wires (n log n), never the project's.
//!
//! - **The rewrite** ([`rewrite`]): after an edit, the nets whose points or lines changed get their
//!   wires worked out again in the same transaction, when what those lines meet changed. A wire whose two points are still wired together stays as it is. A
//!   line that had a free end hands the potential chosen for it to the
//!   wires of the net it joins (when none carries one) and keeps it no longer. A wire net is the connection points joined by routes
//!   (strip jumpers and a device's own bridges join nets but never carry a wire).
//!
//! - **The screens** ([`screens`]): the one pairing that follows a cable and not the drawing alone. A cable's core, its
//!   drain among them, that lands on another line runs between the cable's own two ends.
//!
//! This module excludes where routes are drawn (the planners) and the over-count check's message.

use std::collections::{BTreeMap, BTreeSet};

use super::earthing::{earth_beyond, is_earth_point};
use super::wire_run::Run;
use super::wire_shape::Before;
use super::wire_walk::Walk;
use super::wiring::PotentialKind;
use crate::document::op::Op;
use crate::geometry::geom::Pt;
use crate::naming::id::{CableId, ConductorId, ConnectionPointId, CoreId, DeviceId, IdAllocator, NetId, PotentialId, RouteId, WireId};
use crate::objects::route::RouteEnd;
use crate::objects::wire::End;
use crate::{Cable, Core, CorePosition, Document, Wire};

thread_local! {
    static WALKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many wires and lines of nets this thread has gone through: what a test counts to see that an edit goes through a
/// net a fixed number of times, not once for each of its wires.
pub fn nets_walked() -> u64 {
    WALKED.with(std::cell::Cell::get)
}

/// `n` more wires or lines of a net gone through ([`nets_walked`]).
pub(crate) fn walked(n: usize) {
    WALKED.with(|c| c.set(c.get() + n as u64));
}

/// How many conductors connection point `t` accepts: its stored
/// [`crate::Accepts`]; two for a point that does not exist.
pub fn accepts(doc: &Document, t: ConnectionPointId) -> usize {
    doc.connection_points.get(&t).map_or(2, |x| x.accepts.get())
}

/// The rewrite pass: the ops that bring the wires of every net whose points
/// `ops` changed in line with the routes, on `doc` as `ops` left it. Run in the same transaction
/// (the ledger runs it on every edit). Empty when no net's points changed.
///
/// # Semantics
/// - Seeds: the points and routes of every route `ops` add, remove or change (before and after),
///   the routes they land on, and every connection point `ops` remove.
/// - Each wire net touching a seed is found again over the routes; its id goes to the old net
///   with the most of its points there (ties: the one drawn first), else a new one; an old net keeps
///   its id in one net only, the one holding most of its points.
/// - A line whose end moved keeps its wire: the wire it carried, with its values and its core in a cable, is the one
///   that runs along it now. While the end is free, the core stays on the line.
/// - A net whose lines meet what they met before `ops` (`wire_shape`) keeps its wires, their order and their values.
/// - The wires of any other are the walk's (`wire_walk`), so the same lines give the same wires. Where two old nets are alike, it goes by
///   where things are drawn (page in book order, then top to bottom, then left to right) and then by point key and
///   label, never by an id, which is new each build.
/// - A pair already joined by a wire keeps that wire (its values, number and conductor id); a new
///   pair takes the values of a wire it replaces, else of a wire of its net. Wires of pairs no
///   longer wanted are deleted.
///
/// The cost grows with the nets touched, never with the project.
pub fn rewrite(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let mut seeds = Seeds::default();
    let mut nets: BTreeSet<NetId> = BTreeSet::new();
    for op in ops {
        match op {
            Op::AddRoute { id, route } | Op::RemoveRoute { id, route } => seeds.route(doc, *id, route),
            Op::ModifyRoute { id, before, after } => {
                seeds.route(doc, *id, before);
                seeds.route(doc, *id, after);
            }
            // One put back under its own id in the same edit (a new label, how many wires it takes) stays on its lines.
            Op::RemoveConnectionPoint { id, .. } if !doc.has_point(*id) => {
                seeds.points.insert(*id);
            }
            // A point added to a continuation joins its name group.
            Op::AddConnectionPoint { id, .. } if doc.named_points(*id).is_some() => {
                seeds.points.insert(*id);
            }
            // A continuation joining or leaving a name group: the lines at its partners, old
            // and new, may now run on through it or no longer.
            Op::CreateAid { id, aid } | Op::DeleteAid { id, aid } => seeds.continuation(doc, *id, aid),
            Op::ModifyAid { id, before, after } => {
                seeds.continuation(doc, *id, before);
                seeds.continuation(doc, *id, after);
            }
            // A core off its wire: one that was there for the core alone goes.
            Op::ModifyCable { before, .. } | Op::DeleteCable { cable: before, .. } => {
                for w in off_their_wires(op, before) {
                    let Some(x) = doc.wires.get(&w).filter(|x| nets.insert(x.net)) else { continue };
                    if !beside_the_tree(&in_net_order(doc, x.net), &BTreeSet::new()).is_empty() {
                        seeds.points.extend(x.ends);
                    }
                }
            }
            _ => {}
        }
    }
    if seeds.points.is_empty() && seeds.routes.is_empty() {
        return Vec::new();
    }
    Rewrite::new(doc, ops).run(&seeds, Some(&Before::of(doc, ops)))
}

/// The wires that cores of a cable, as it was `before` `op`, ran along by a line of their own and no longer do.
fn off_their_wires<'o>(op: &'o Op, before: &'o Cable) -> impl Iterator<Item = WireId> + 'o {
    let after = if let Op::ModifyCable { after, .. } = op { after.cores.as_slice() } else { &[] };
    let still: BTreeSet<WireId> = after.iter().filter_map(Core::wire).collect();
    before.cores.iter().filter(|m| m.line.is_some()).filter_map(Core::wire).filter(move |w| !still.contains(w))
}

/// The wires of `net` in its order.
fn in_net_order(doc: &Document, net: NetId) -> Vec<(WireId, &Wire)> {
    let mut out: Vec<(WireId, &Wire)> = doc.wires_of_net(net).filter_map(|w| Some((w, doc.wires.get(&w)?))).collect();
    out.sort_by_key(|(id, w)| (w.net_order, *id));
    out
}

/// Those of a net's `wires` that close a loop with the ones before them, `last` taken after all others.
fn beside_the_tree(wires: &[(WireId, &Wire)], last: &BTreeSet<WireId>) -> BTreeSet<WireId> {
    let mut tree = Tree::default();
    let (after, first): (Vec<_>, Vec<_>) = wires.iter().partition(|(id, _)| last.contains(id));
    first.into_iter().chain(after).filter(|(_, w)| !tree.join(w.ends)).map(|(id, _)| id).collect()
}

/// The order asked for a net ([`reorder`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    /// As the lines have it.
    Automatic,
    /// These pairs, in order, read from `first`. One that joins points already joined is left out, and points they leave
    /// apart are joined as the lines have it.
    Chosen { first: ConnectionPointId, pairs: Vec<[ConnectionPointId; 2]> },
}

/// The ops that wire net `net` in `order`. A pair already joined keeps its wire; a new one takes the values of a wire it
/// replaces, and its place in a cable. `ids` makes the new wires' ids. Empty when nothing changes.
///
/// The cost is n log n for the net's wires.
pub fn reorder(doc: &Document, net: NetId, order: Order, ids: IdAllocator) -> Vec<Op> {
    let mut seeds = Seeds::default();
    seeds.points.extend(doc.wires_of_net(net).filter_map(|w| doc.wires.get(&w)).flat_map(|w| w.ends));
    let mut pass = Rewrite::new(doc, &[]);
    pass.ids = ids;
    pass.asked = Some((net, order));
    pass.run(&seeds, None)
}

/// A loose route (one with a free end) that has landed at one of `ends`, with the point it landed
/// at: the line that carried a wire whose other end came away.
fn loose_route_at(doc: &Document, ends: [ConnectionPointId; 2]) -> Option<(RouteId, ConnectionPointId)> {
    // A line ending at a named point is loose too once the wire through it went.
    let open = |e: &RouteEnd| *e == RouteEnd::Free || e.point().is_some_and(|t| doc.named_points(t).is_some());
    ends.into_iter().find_map(|e| doc.routes_at(e).find(|r| doc.routes.get(r).is_some_and(|x| x.ends.iter().any(open))).map(|r| (r, e)))
}

/// Which of `wires`, all between the same two points, line `r` draws: that of a core of its own, else the first that is no core of
/// another line, else the first.
pub fn own_of(doc: &Document, r: RouteId, wires: impl Iterator<Item = WireId>) -> Option<WireId> {
    let wires: Vec<WireId> = wires.collect();
    let [first, _, ..] = wires[..] else { return wires.first().copied() };
    let own: BTreeSet<WireId> = doc.cores_along(r).map(|(_, _, w)| w).collect();
    let free = |w: &&WireId| lines_of(doc, **w).next().is_none();
    Some(wires.iter().find(|w| own.contains(w)).or_else(|| wires.iter().find(free)).copied().unwrap_or(first))
}

/// The lines the cores on wire `w` run along.
fn lines_of(doc: &Document, w: WireId) -> impl Iterator<Item = RouteId> + '_ {
    let cores = doc.cables_of(w).into_iter().filter_map(|k| doc.cables.get(&k)).flat_map(|c| &c.cores);
    cores.filter(move |m| m.wire() == Some(w)).filter_map(|m| m.line)
}

/// Whether line `r` joins the two points of `ends` by a way of its own, not by line `other`.
fn beside(doc: &Document, ends: [ConnectionPointId; 2], r: RouteId, other: RouteId) -> bool {
    let [one, two] = [0, 1].map(|end| reached_but(doc, r, end, Some(other)));
    let [a, b] = ends;
    r != other && ((one.contains(&a) && two.contains(&b)) || (one.contains(&b) && two.contains(&a)))
}

/// The wire route `r` carries, once the rewrite has run: that of the one cable core that runs along it, else the wire between its two
/// connection points when it runs from one to the other, else the first wire in net order that leaves a
/// device point the route lands on and ends on a device point reached through the route's other
/// end (across continuations with the same name, cable references and T-joins); of the two at the ends of a line other
/// lines land on, the later one, as the lines that land there carry those before it. A route that lands on
/// no device point (from an arrow to a T) carries the first wire in net order with one end each way along it, and none
/// where a loop or a T on the route itself leaves that open. `None` for a
/// route with a free end (a loose line carries no wire), and for a route whose other end reaches
/// no device point (a line to a continuation with no partner yet): a wire on the far side of the
/// point it lands on is not this route's.
pub fn wire_of_route(doc: &Document, r: RouteId) -> Option<WireId> {
    let route = doc.routes.get(&r)?;
    if route.ends.contains(&RouteEnd::Free) {
        return None;
    }
    if let [RouteEnd::Point(a), RouteEnd::Point(b)] = route.ends {
        let between = doc.ends_at(a).into_iter().map(|(w, _)| w).filter(|w| doc.wires.get(w).is_some_and(|x| x.ends.contains(&b)));
        if let Some(w) = own_of(doc, r, between) {
            return Some(w);
        }
    }
    let mut own = doc.cores_along(r).map(|(_, _, w)| w).filter(|w| doc.wires.contains_key(w));
    if let (Some(w), None) = (own.next(), own.next()) {
        return Some(w);
    }
    let mut best: Option<(u16, WireId)> = None;
    let device = |end: &RouteEnd| end.point().filter(|t| doc.named_points(*t).is_none());
    if route.ends.iter().all(|e| device(e).is_none()) {
        let (a, b) = (reached_through(doc, r, 0), reached_through(doc, r, 1));
        let only = |t: &ConnectionPointId, side: &BTreeSet<_>, other: &BTreeSet<_>| side.contains(t) && !other.contains(t);
        for p in a.difference(&b) {
            for (w, _) in doc.ends_at(*p) {
                let Some(x) = doc.wires.get(&w).filter(|x| x.ends.iter().any(|q| only(q, &b, &a))) else { continue };
                best = best.into_iter().chain([(x.net_order, w)]).min();
            }
        }
        return best.map(|(_, w)| not_beside(doc, r, w));
    }
    for (i, end) in route.ends.iter().enumerate() {
        let Some(a) = device(end) else { continue };
        let far = reached_through(doc, r, 1 - i);
        let first = doc.ends_at(a).into_iter().filter_map(|(w, _)| {
            let x = doc.wires.get(&w)?;
            let other = if x.ends[0] == a { x.ends[1] } else { x.ends[0] };
            far.contains(&other).then_some((x.net_order, w))
        });
        best = best.max(first.min());
    }
    best.map(|(_, w)| not_beside(doc, r, w))
}

/// `w`, or of several wires between its two points the first that is no core whose own line runs beside line `r`.
fn not_beside(doc: &Document, r: RouteId, w: WireId) -> WireId {
    let Some(ends) = doc.wires.get(&w).map(|x| x.ends) else { return w };
    let mut alike: Vec<(u16, WireId)> = Vec::new();
    for (o, _) in doc.ends_at(ends[0]) {
        alike.extend(doc.wires.get(&o).filter(|x| pair(x.ends) == pair(ends)).map(|x| (x.net_order, o)));
    }
    if alike.len() < 2 {
        return w;
    }
    alike.sort_unstable();
    alike.into_iter().map(|(_, o)| o).find(|o| !taken_beside(doc, *o, r)).unwrap_or(w)
}

/// The device points reached from end `end` (0 or 1) of route `r`, walking away from the route:
/// along the routes met there, across continuations with the same name and cable references, and
/// through T-joins (also the T-joins on `r` itself). A device point ends the walk.
pub(super) fn reached_through(doc: &Document, r: RouteId, end: usize) -> BTreeSet<ConnectionPointId> {
    reached_but(doc, r, end, None)
}

/// [`reached_through`], never along line `but`.
fn reached_but(doc: &Document, r: RouteId, end: usize, but: Option<RouteId>) -> BTreeSet<ConnectionPointId> {
    let mut found = BTreeSet::new();
    let mut seen: BTreeSet<RouteId> = but.into_iter().chain([r]).collect();
    let mut todo: Vec<RouteId> = doc.tees_of(r).collect();
    let at_end = |e: RouteEnd, todo: &mut Vec<RouteId>, found: &mut BTreeSet<ConnectionPointId>| match e {
        RouteEnd::Point(t) => match doc.named_points(t) {
            Some(named) => todo.extend(named.into_iter().chain([t]).flat_map(|p| doc.routes_at(p).collect::<Vec<_>>())),
            None => {
                found.insert(t);
            }
        },
        RouteEnd::Free => {}
        other => todo.extend(other.route()),
    };
    if let Some(e) = doc.routes.get(&r).and_then(|x| x.ends.get(end)) {
        at_end(*e, &mut todo, &mut found);
    }
    while let Some(next) = todo.pop() {
        if !seen.insert(next) {
            continue;
        }
        walked(1);
        let Some(x) = doc.routes.get(&next) else { continue };
        for e in x.ends {
            at_end(e, &mut todo, &mut found);
        }
        todo.extend(doc.tees_of(next));
    }
    found
}

/// The device points route `r` leads to, both ways along it: its own, and those reached through the lines it meets at a
/// T and beyond arrows and cable references. Where there are more than two, the drawing leaves a choice of which two
/// the wire on `r` joins.
pub fn points_of_line(doc: &Document, r: RouteId) -> BTreeSet<ConnectionPointId> {
    let mut points = reached_through(doc, r, 0);
    points.extend(reached_through(doc, r, 1));
    points
}

/// Where a core on route `r` belongs: on the wire the route carries
/// once both ends have landed, else on the route with the one end that has landed; on the route too while the wire is that of a core
/// whose own line runs beside it, until [`screens`] makes it one of its own.
/// [`CorePosition::Unplaced`] when the route is gone.
pub fn core_position(doc: &Document, r: RouteId) -> CorePosition {
    if !doc.routes.contains_key(&r) {
        return CorePosition::Unplaced;
    }
    match wire_of_route(doc, r) {
        Some(w) if !taken_beside(doc, w, r) => CorePosition::Wire(w),
        _ => line_position(doc, r),
    }
}

/// Whether lines `r` and `other` each join the two points of wire `w` by a way of their own.
pub fn both_draw(doc: &Document, w: WireId, r: RouteId, other: RouteId) -> bool {
    doc.wires.get(&w).is_some_and(|x| beside(doc, x.ends, r, other) && beside(doc, x.ends, other, r))
}

/// Whether wire `w` is that of a core whose own line runs beside line `r`.
fn taken_beside(doc: &Document, w: WireId, r: RouteId) -> bool {
    let mut lines = lines_of(doc, w).peekable();
    let Some(ends) = lines.peek().and_then(|_| doc.wires.get(&w)).map(|x| x.ends) else { return false };
    let lines: Vec<RouteId> = lines.collect();
    !lines.contains(&r) && lines.into_iter().any(|l| beside(doc, ends, r, l))
}

/// The two device points line `r` runs straight between.
pub(super) fn straight_ends(doc: &Document, r: RouteId) -> Option<[ConnectionPointId; 2]> {
    let [RouteEnd::Point(a), RouteEnd::Point(b)] = doc.routes.get(&r)?.ends else { return None };
    [a, b].iter().all(|t| doc.named_points(*t).is_none()).then_some([a, b])
}

/// [`straight_ends`] of a line nothing else lands on: the wire along it has no other two ends.
fn only_ends(doc: &Document, r: RouteId) -> Option<[ConnectionPointId; 2]> {
    straight_ends(doc, r).filter(|_| doc.tees_of(r).next().is_none())
}

/// The two points a core of `cable` on line `r` runs between, both ways along it leading to a point: the line's own, the only two it
/// leads to, those the cable's other cores go between, or its own ends where others land on it. The outer `None`: an end leads to none.
pub(super) fn ends_along(doc: &Document, cable: CableId, core: &Core, r: RouteId) -> Option<Option<[ConnectionPointId; 2]>> {
    if let Some(ends) = only_ends(doc, r) {
        return Some(Some(ends));
    }
    let [one, other] = [0, 1].map(|end| reached_through(doc, r, end));
    if one.is_empty() || other.is_empty() || doc.routes.get(&r).is_none_or(|x| x.ends.contains(&RouteEnd::Free)) {
        return None;
    }
    let points: BTreeSet<ConnectionPointId> = one.union(&other).copied().collect();
    if let [a, b] = points.iter().copied().collect::<Vec<_>>()[..] {
        return Some(Some([a, b]));
    }
    Some(own_two(doc, cable, core, &points).or_else(|| straight_ends(doc, r)))
}

/// Whether line `r`, or a part of it between two lines that land on it, is part of a loop of lines.
fn on_a_loop(doc: &Document, r: RouteId) -> bool {
    /// A line, or a point (of arrows and cable references of one name, the lowest).
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    enum At {
        Line(RouteId),
        Point(ConnectionPointId),
    }
    let group = |t: ConnectionPointId| doc.named_points(t).unwrap_or_default().into_iter().chain([t]).collect::<BTreeSet<_>>();
    let at_end = |e: &RouteEnd| match e {
        RouteEnd::Point(t) => group(*t).first().copied().map(At::Point),
        e => e.route().map(At::Line),
    };
    let next = |at: At| -> Vec<At> {
        match at {
            At::Line(l) => {
                let ends = doc.routes.get(&l).into_iter().flat_map(|x| &x.ends).filter_map(at_end);
                ends.chain(doc.tees_of(l).map(At::Line)).collect()
            }
            At::Point(t) => group(t).into_iter().flat_map(|t| doc.routes_at(t).collect::<Vec<_>>()).map(At::Line).collect(),
        }
    };
    // Each way off the line, walked without the line itself: two that meet close a loop.
    let mut seen: BTreeSet<At> = BTreeSet::from([At::Line(r)]);
    next(At::Line(r)).into_iter().any(|way| {
        if way == At::Line(r) {
            return false;
        }
        if !seen.insert(way) {
            return true;
        }
        let mut todo = vec![way];
        while let Some(at) = todo.pop() {
            walked(1);
            todo.extend(next(at).into_iter().filter(|n| seen.insert(*n)));
        }
        false
    })
}

/// Where a core on route `r` sits when the route carries no wire: on the route, with the one end
/// that has landed on a device point ([`CorePosition::Unplaced`] when the route is gone).
fn line_position(doc: &Document, r: RouteId) -> CorePosition {
    let Some(route) = doc.routes.get(&r) else { return CorePosition::Unplaced };
    // A named point (a cable reference's, a continuation's) is an aid, not a landing.
    let open = |e: RouteEnd| e == RouteEnd::Free || e.point().is_some_and(|t| doc.named_points(t).is_some());
    let landed = match route.ends {
        [RouteEnd::Point(t), o] | [o, RouteEnd::Point(t)] if open(o) && doc.named_points(t).is_none() => Some(t),
        _ => None,
    };
    CorePosition::Route { route: r, landed }
}

/// The cores pass, run in the same transaction after [`rewrite`]: every
/// core on a route that `ops` added, changed or removed moves to where it now belongs: onto the
/// wire the route carries once both its ends have landed, or kept on the route with its landed end
/// brought up to date. A core whose route is gone stays unplaced or goes ([`Core::off_line`]). The
/// command makes the move; reading a file never does.
pub fn cores(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let mut routes: BTreeSet<RouteId> = BTreeSet::new();
    for op in ops {
        if let Op::AddRoute { id, .. } | Op::RemoveRoute { id, .. } | Op::ModifyRoute { id, .. } = op {
            routes.insert(*id);
        }
    }
    // A line joined through a named point or a T may now carry a wire, however many lines on: each line once.
    let mut todo: Vec<RouteId> = routes.iter().copied().collect();
    while let Some(r) = todo.pop() {
        let Some(x) = doc.routes.get(&r) else { continue };
        let mut next: Vec<RouteId> = doc.tees_of(r).collect();
        for e in x.ends {
            next.extend(e.route());
            for t in e.point().and_then(|t| doc.named_points(t)).into_iter().flatten() {
                next.extend(doc.routes_at(t));
            }
        }
        todo.extend(next.into_iter().filter(|n| routes.insert(*n)));
    }
    routes.retain(|r| !doc.cables_on_route(*r).is_empty());
    // Each cable once, with every core on any of the routes: indices then stay right.
    let after: BTreeMap<RouteId, CorePosition> = routes.iter().map(|r| (*r, core_position(doc, *r))).collect();
    let cables: BTreeSet<crate::naming::id::CableId> = routes.iter().flat_map(|r| doc.cables_on_route(*r)).collect();
    let mut out = Vec::new();
    // The lines whose cores this pass puts on each wire: one that runs beside another keeps its core until it has a wire of its own.
    let mut placed: BTreeMap<WireId, Vec<RouteId>> = BTreeMap::new();
    for cable in cables {
        let Some(c) = doc.cables.get(&cable) else { continue };
        let mut members = c.cores.clone();
        let moving: Vec<(usize, Core, CorePosition)> = members
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let to = *after.get(&m.route()?)?;
                (m.position != to).then(|| (i, m.clone(), to))
            })
            .collect();
        // Take them out from the back, then put each back in its place where it now belongs.
        for (index, _, _) in moving.iter().rev() {
            members.remove(*index);
        }
        for (index, m, to) in moving {
            let line = m.route();
            let to = match (to.wire().and_then(|w| Some((w, doc.wires.get(&w)?.ends))), line) {
                (Some((w, ends)), Some(r)) => {
                    let there = placed.entry(w).or_default();
                    if there.iter().any(|l| beside(doc, ends, r, *l)) {
                        line_position(doc, r)
                    } else {
                        there.push(r);
                        to
                    }
                }
                _ => to,
            };
            let member = if to == CorePosition::Unplaced {
                match m.off_line(&members) {
                    Some(k) => k,
                    None => continue,
                }
            } else if members.iter().any(|x| x.position == to) {
                continue;
            } else {
                m.placed(to, line)
            };
            let at = index.min(members.len());
            members.insert(at, member);
        }
        out.extend(Op::modify_cable(cable, c, Cable { cores: members, ..c.clone() }));
    }
    out
}

/// The screens pass, run in the same transaction after [`cores`]: a cable's core whose line lands on another line (a T,
/// also beyond an arrow), as where several cables' screens join at one shell, runs between the cable's own two ends. Its
/// wire keeps the end its line lands on and takes, for the other, a point the line leads to on a device the cable's other
/// cores go to from there; where neither end is the cable's, both are points the line leads to. `ops` are the
/// transaction's, those of the earlier passes included.
///
/// # Semantics
/// - Only cores of the cables `ops` make or change move to other ends; a net whose order a person fixed stays as it is.
/// - A core stays when its other end is on such a device already, or when none of the points its line leads to is.
/// - A drain goes by every other core. Any other core goes by those whose lines leave no choice, and stays when its own
///   leave none ([`FarDevices::fixed`]).
/// - The net is wired again as a whole ([`Tree`]): the pairs its cables' cores have, then those the moved cores ask for,
///   then its other wires in order, each where it closes no loop.
/// - A core that asks for a pair other cores join already gets a wire of its own beside theirs, and so does a core still on its line
///   ([`CorePosition::Route`]) whose line leads to a point both ways and closes a loop.
/// - A new wire has the values and the place in the net's order of the one it replaces; the core keeps its place in the
///   cable.
pub(crate) fn screens(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let cables: BTreeSet<CableId> = ops
        .iter()
        .filter_map(|op| match op {
            Op::CreateCable { id, .. } | Op::ModifyCable { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let mut pass: Option<Rewrite<'_>> = None;
    // The cores that move, by net, each with its wire and the ends of its own.
    let mut moving: BTreeMap<NetId, Vec<(CableId, WireId, [ConnectionPointId; 2])>> = BTreeMap::new();
    // The cores that get a wire of their own.
    let mut own: Vec<Own> = Vec::new();
    let mut per_core: BTreeMap<CableId, BTreeMap<CoreId, CorePosition>> = BTreeMap::new();
    for cable in cables {
        let Some(c) = doc.cables.get(&cable) else { continue };
        for (m, line) in c.cores.iter().filter_map(|m| Some((m, m.route()?))) {
            match core_position(doc, line) {
                w @ CorePosition::Wire(_) => _ = per_core.entry(cable).or_default().insert(m.id, w),
                _ => {
                    if let Some(Some(ends)) = ends_along(doc, cable, m, line)
                        && on_a_loop(doc, line)
                        && let Some(net) = doc.ends_at(ends[0]).first().and_then(|(w, _)| doc.wires.get(w)).map(|x| x.net)
                    {
                        own.push(Own { cable, core: m.id, net, ends });
                    }
                }
            }
        }
        let far = FarDevices::of(doc, c);
        for (m, w) in c.cores.iter().filter_map(|m| Some((m, m.wire()?))) {
            let Some(wire) = doc.wires.get(&w).filter(|x| x.order_from.is_none()) else { continue };
            if far.on_its_way(doc, m, wire.ends) || (!m.is_drain() && FarDevices::fixed(doc, w)) {
                continue;
            }
            let pass = pass.get_or_insert_with(|| Rewrite::new(doc, ops));
            if let Some(ends) = pass.own_ends(&far, m, wire) {
                moving.entry(wire.net).or_default().push((cable, w, ends));
            }
        }
    }
    if pass.is_none() && own.is_empty() && per_core.is_empty() {
        return Vec::new();
    }
    let mut pass = pass.unwrap_or_else(|| Rewrite::new(doc, ops));
    let (mut creates, mut deletes) = (Vec::new(), Vec::new());
    // Per cable, the wires its cores go from and to.
    let mut per_cable: BTreeMap<CableId, BTreeMap<WireId, WireId>> = BTreeMap::new();
    for (net, mut moved) in moving {
        moved.sort_by_cached_key(|(_, _, ends)| ends.map(|t| pass.point_order(t)));
        let mut wires: Vec<(WireId, &Wire)> = doc.wires_of_net(net).filter_map(|w| Some((w, doc.wires.get(&w)?))).collect();
        wires.sort_by_key(|(id, w)| (w.net_order, *id));
        walked(wires.len());
        // A core that asks for a pair another has, or that would close a loop, leaves the wires as they are and gets one of its
        // own; the others are then looked at again, as it may be in the way of one.
        let (mut tree, mut taken, leaving) = loop {
            let leaving: BTreeSet<WireId> = moved.iter().map(|(_, w, _)| *w).collect();
            let (mut tree, mut taken) = (Tree::default(), BTreeSet::new());
            for (_, w) in wires.iter().filter(|(id, _)| !leaving.contains(id) && !doc.cables_of(*id).is_empty()) {
                tree.join(w.ends);
                taken.insert(pair(w.ends));
            }
            let (go, stay): (Vec<_>, Vec<_>) =
                moved.into_iter().partition(|(_, _, ends)| !taken.contains(&pair(*ends)) && tree.join(*ends) && taken.insert(pair(*ends)));
            moved = go;
            if stay.is_empty() {
                break (tree, taken, leaving);
            }
            for (cable, w, ends) in stay {
                let cores = doc.cables.get(&cable).into_iter().flat_map(|c| &c.cores);
                own.extend(cores.filter(|m| m.wire() == Some(w)).map(|m| Own { cable, core: m.id, net, ends }));
            }
        };
        // The net's other wires, those the moved cores leave last: the ones that would close a loop go.
        let mut rest: Vec<&(WireId, &Wire)> = wires.iter().filter(|(_, w)| !taken.contains(&pair(w.ends))).collect();
        rest.sort_by_key(|(id, _)| leaving.contains(id));
        let mut gone: BTreeMap<(u16, WireId), &Wire> = BTreeMap::new();
        for (id, w) in rest {
            if taken.insert(pair(w.ends)) && !tree.join(w.ends) {
                gone.insert((w.net_order, *id), *w);
            }
        }
        let at: BTreeMap<[ConnectionPointId; 2], WireId> = wires.iter().map(|(id, w)| (pair(w.ends), *id)).collect();
        // The new wires take the places of those that go: of the one the core leaves where it can.
        let mut later = Vec::new();
        let mut made = Vec::new();
        for (cable, from, ends) in moved {
            if let Some(there) = at.get(&pair(ends)) {
                per_cable.entry(cable).or_default().insert(from, *there);
                continue;
            }
            let own = doc.wires.get(&from).map(|w| (w.net_order, from));
            match own.and_then(|k| gone.remove_entry(&k)) {
                Some(old) => made.push((cable, from, ends, old)),
                None => later.push((cable, from, ends)),
            }
        }
        made.extend(later.into_iter().zip(gone).map(|((cable, from, ends), old)| (cable, from, ends, old)));
        for (cable, from, ends, ((net_order, old), was)) in made {
            let mut new = Wire::new(net, pass.ids.fresh(), ends[0], ends[1]);
            new.net_order = net_order;
            let id = pass.fresh_wire();
            creates.push(Op::CreateWire { id, wire: was.values_onto(&new) });
            deletes.push(Op::DeleteWire { id: old, wire: was.clone() });
            per_cable.entry(cable).or_default().insert(from, id);
            // Whatever else is a core on the wire that goes comes with it.
            for k in doc.cables_of(old) {
                per_cable.entry(k).or_default().entry(old).or_insert(id);
            }
        }
    }
    creates.extend(wires_of_their_own(doc, &mut pass, own, &mut per_core));
    let mut out = creates;
    let cables: BTreeSet<CableId> = per_cable.keys().chain(per_core.keys()).copied().collect();
    for cable in cables {
        let Some(c) = doc.cables.get(&cable) else { continue };
        let mut after = c.clone();
        let mut there: BTreeSet<WireId> = BTreeSet::new();
        after.cores.retain_mut(|m| {
            if let Some(to) = per_core.get(&cable).and_then(|to| to.get(&m.id)) {
                *m = m.clone().placed(*to, m.drawn_on());
            } else if let Some(w) = m.wire().and_then(|w| per_cable.get(&cable)?.get(&w)) {
                m.position = CorePosition::Wire(*w);
            }
            m.wire().is_none_or(|w| there.insert(w))
        });
        out.extend(Op::modify_cable(cable, c, after));
    }
    out.extend(deletes);
    out
}

/// The merge's own pass: two sides that each put a cable on another of the lines beside each other between two points have both cores
/// on one wire. Each but the first cable's gets one of its own.
pub(crate) fn merged(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let wires = ops.iter().filter_map(|op| match op {
        Op::CreateCable { cable, .. } | Op::ModifyCable { after: cable, .. } => Some(cable.cores.iter().filter_map(Core::wire)),
        _ => None,
    });
    let mut own = Vec::new();
    for w in wires.flatten().collect::<BTreeSet<_>>() {
        let Some(x) = doc.wires.get(&w) else { continue };
        let mut lines: Vec<RouteId> = Vec::new();
        for cable in doc.cables_of(w) {
            let cores = doc.cables.get(&cable).into_iter().flat_map(|c| &c.cores);
            for (m, line) in cores.filter(|m| m.wire() == Some(w)).filter_map(|m| Some((m, m.line?))) {
                if lines.iter().any(|l| beside(doc, x.ends, line, *l)) {
                    own.push(Own { cable, core: m.id, net: x.net, ends: x.ends });
                }
                lines.push(line);
            }
        }
    }
    if own.is_empty() {
        return Vec::new();
    }
    let mut to: BTreeMap<CableId, BTreeMap<CoreId, CorePosition>> = BTreeMap::new();
    let mut out = wires_of_their_own(doc, &mut Rewrite::new(doc, ops), own, &mut to);
    for (cable, to) in to {
        let Some(c) = doc.cables.get(&cable) else { continue };
        let mut after = c.clone();
        for m in &mut after.cores {
            m.position = to.get(&m.id).copied().unwrap_or(m.position);
        }
        out.extend(Op::modify_cable(cable, c, after));
    }
    out
}

/// The ops that make the wires of `own`, each last in its net; `to` gets where each core is then.
fn wires_of_their_own(doc: &Document, pass: &mut Rewrite<'_>, own: Vec<Own>, to: &mut BTreeMap<CableId, BTreeMap<CoreId, CorePosition>>) -> Vec<Op> {
    let mut out = Vec::new();
    // Each net's wires, read once, and the last place in its order.
    let mut nets: BTreeMap<NetId, (Vec<(WireId, &Wire)>, u16)> = BTreeMap::new();
    for Own { cable, core, net, ends } in own {
        let (wires, last) = nets.entry(net).or_insert_with(|| {
            let wires = in_net_order(doc, net);
            walked(wires.len());
            let last = wires.last().map_or(0, |(_, w)| w.net_order);
            (wires, last)
        });
        *last = last.saturating_add(1);
        let mut wire = Wire::new(net, pass.ids.fresh(), ends[0], ends[1]);
        wire.net_order = *last;
        // The potential and the number are the net's; what was set by hand on a wire beside it is that wire's.
        let alike = wires.iter().find(|(_, w)| pair(w.ends) == pair(ends)).or(wires.first()).map(|(_, w)| *w);
        wire.potential = alike.and_then(|w| w.potential);
        if doc.settings.wiring.number_by == super::wiring::NumberBy::Net {
            wire.number = alike.and_then(|w| w.number.clone());
        }
        let id = pass.fresh_wire();
        out.push(Op::CreateWire { id, wire });
        to.entry(cable).or_default().insert(core, CorePosition::Wire(id));
    }
    out
}

/// Whether `wires` carry both an earth and a return.
fn joins_earth_and_return<'w>(doc: &Document, wires: impl Iterator<Item = &'w Wire>) -> bool {
    let kinds: BTreeSet<PotentialKind> = wires.filter_map(|w| kind_of(doc, w)).collect();
    kinds.iter().any(|k| k.is_earth()) && kinds.iter().any(|k| k.goes_back())
}

/// The kind of the potential typed on `wire`.
fn kind_of(doc: &Document, wire: &Wire) -> Option<PotentialKind> {
    doc.settings.wiring.by_id(wire.potential?)?.kind
}

/// Whether a wire between `ends` may take the values of `wire`, on a net that joins an earth and a return: one to an earth point those of
/// the earth's wires, any other those of the return's.
fn suits_side(doc: &Document, ends: [ConnectionPointId; 2], wire: &Wire) -> bool {
    let to_earth = ends.iter().any(|t| is_earth_point(doc, *t));
    kind_of(doc, wire).is_none_or(|kind| if to_earth { kind.is_earth() } else { kind.goes_back() })
}

/// A core that gets a wire of its own between `ends`, beside the others of its net.
struct Own {
    cable: CableId,
    core: CoreId,
    net: NetId,
    ends: [ConnectionPointId; 2],
}

/// The pairs of a net's points joined so far: a pair that closes a loop is not taken.
#[derive(Default)]
pub(super) struct Tree(BTreeMap<ConnectionPointId, ConnectionPointId>);

impl Tree {
    /// The point that stands for all those joined to `t`.
    pub(super) fn top(&mut self, t: ConnectionPointId) -> ConnectionPointId {
        let mut top = t;
        while let Some(up) = self.0.get(&top) {
            top = *up;
        }
        let mut at = t;
        while at != top {
            at = self.0.insert(at, top).unwrap_or(top);
        }
        top
    }

    /// Joins the two points of `ends`; false when they are joined already.
    pub(super) fn join(&mut self, ends: [ConnectionPointId; 2]) -> bool {
        let [a, b] = ends.map(|t| self.top(t));
        if a != b {
            self.0.insert(a, b);
        }
        a != b
    }
}

/// The ways a cable's cores go, from device to device, and how many cores go each way.
struct FarDevices {
    /// Of every core but the drains: what a drain goes by.
    all: BTreeMap<[DeviceId; 2], usize>,
    /// Of the cores whose lines leave no choice ([`FarDevices::fixed`]): what any other core goes by. Cores whose lines do
    /// leave one never go by each other, or two of them could change places for ever.
    fixed: BTreeMap<[DeviceId; 2], usize>,
}

impl FarDevices {
    fn of(doc: &Document, cable: &Cable) -> FarDevices {
        let (mut all, mut fixed) = (BTreeMap::new(), BTreeMap::new());
        for w in cable.cores.iter().filter(|m| !m.is_drain()).filter_map(|m| m.wire()) {
            let Some([a, b]) = Self::way(doc, w) else { continue };
            for way in [[a, b], [b, a]] {
                *all.entry(way).or_default() += 1;
                if Self::fixed(doc, w) {
                    *fixed.entry(way).or_default() += 1;
                }
            }
        }
        FarDevices { all, fixed }
    }

    /// The two devices wire `w` runs between.
    fn way(doc: &Document, w: WireId) -> Option<[DeviceId; 2]> {
        let [a, b] = doc.wires.get(&w)?.ends.map(|t| doc.connection_points.get(&t).and_then(|x| x.device()));
        Some([a?, b?]).filter(|[a, b]| a != b)
    }

    /// Whether the lines leave no choice of which two points wire `w` joins: it is the only one of its net, or a line is
    /// drawn straight between them.
    fn fixed(doc: &Document, w: WireId) -> bool {
        let Some(wire) = doc.wires.get(&w) else { return false };
        let [a, b] = wire.ends.map(RouteEnd::Point);
        let straight = |r: RouteId| doc.routes.get(&r).is_some_and(|x| x.ends == [a, b] || x.ends == [b, a]);
        doc.wires_of_net(wire.net).nth(1).is_none()
            // A straight line is at both ends: read them together, as one may be a bar with many lines on it.
            || doc.routes_at(wire.ends[0]).zip(doc.routes_at(wire.ends[1])).any(|(a, b)| straight(a) || straight(b))
    }

    /// Whether a core of the cable that `core` goes by, other than itself, goes from `own` to `to`.
    fn goes(&self, doc: &Document, core: &Core, own: DeviceId, to: DeviceId) -> bool {
        if core.is_drain() {
            return self.all.contains_key(&[own, to]);
        }
        let runs = |w: &WireId| Self::way(doc, *w).is_some_and(|[a, b]| [a, b] == [own, to] || [b, a] == [own, to]);
        let itself = core.wire().filter(runs).is_some_and(|w| Self::fixed(doc, w));
        self.fixed.get(&[own, to]).is_some_and(|n| *n > usize::from(itself))
    }

    /// Whether `core`, between `ends`, runs as another core of the cable does.
    fn on_its_way(&self, doc: &Document, core: &Core, ends: [ConnectionPointId; 2]) -> bool {
        let [a, b] = ends.map(|t| doc.connection_points.get(&t).and_then(|x| x.device()));
        a.zip(b).is_some_and(|(a, b)| self.goes(doc, core, a, b))
    }
}

/// The cores of `cable` on one of `wires` that are not between its own two ends, each with those ends ([`screens`] could not give
/// them).
pub(super) fn away_from_own_ends(doc: &Document, cable: CableId, wires: &BTreeSet<WireId>) -> Vec<(CoreId, WireId, [ConnectionPointId; 2])> {
    let Some(c) = doc.cables.get(&cable) else { return Vec::new() };
    // A core that is no drain and whose lines leave no choice stays: the way the others go is read only for the rest.
    let free = |m: &Core, w: &WireId| m.is_drain() || !FarDevices::fixed(doc, *w);
    let on: Vec<(&Core, WireId)> = c.cores.iter().filter_map(|m| Some((m, m.wire()?))).filter(|(m, w)| wires.contains(w) && free(m, w)).collect();
    if on.is_empty() {
        return Vec::new();
    }
    let far = FarDevices::of(doc, c);
    let mut pass: Option<Rewrite<'_>> = None;
    let mut out = Vec::new();
    for (m, w) in on {
        let Some(wire) = doc.wires.get(&w).filter(|x| x.order_from.is_none() && !far.on_its_way(doc, m, x.ends)) else { continue };
        let pass = pass.get_or_insert_with(|| Rewrite::new(doc, &[]));
        out.extend(pass.own_ends(&far, m, wire).map(|ends| (m.id, w, ends)));
    }
    out
}

/// The wires of the cores of `cable` that go by its other cores' straight lines: such a line changed, which two points one of them
/// should join may be others.
pub fn led_by_others(doc: &Document, cable: CableId) -> impl Iterator<Item = WireId> + '_ {
    let cores = doc.cables.get(&cable).into_iter().flat_map(|c| &c.cores);
    cores.filter(|m| !m.is_drain()).filter_map(Core::wire).filter(|w| !FarDevices::fixed(doc, *w))
}

/// The two of `points` on devices the other cores of `cable` go between, for its core `core`.
pub(super) fn own_two(doc: &Document, cable: CableId, core: &Core, points: &BTreeSet<ConnectionPointId>) -> Option<[ConnectionPointId; 2]> {
    let far = FarDevices::of(doc, doc.cables.get(&cable)?);
    Rewrite::new(doc, &[]).two_of(&far, core, points)
}

/// The slashes pass, run in the same transaction after [`screens`]: a core that went, came off its line or is on no line
/// of a slash's page any more leaves the cores that slash shows ([`crate::Form::Slash`]). Moving a line, or the slash,
/// changes nothing. One `ModifyRepresentation` per slash that changes.
pub(crate) fn slashes<'o>(doc: &Document, ops: impl Iterator<Item = &'o Op>) -> Vec<Op> {
    let mut reps: BTreeSet<crate::naming::id::RepresentationId> = BTreeSet::new();
    for op in ops {
        match op {
            Op::ModifyCable { id, .. } => reps.extend(doc.representations_of(crate::Subject::Cable(*id)).map(|(r, _)| r)),
            Op::LinkRepresentation { id, .. } | Op::ModifyRepresentation { id, .. } => {
                reps.insert(*id);
            }
            Op::RemoveRoute { route, .. } => {
                reps.extend(doc.representations_on(route.page).filter(|(_, r)| r.form.slash().is_some()).map(|(r, _)| r));
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for id in reps {
        let Some(r) = doc.representations.get(&id) else { continue };
        let (Some(shown), crate::Subject::Cable(k)) = (r.form.slash(), r.subject) else { continue };
        let Some(c) = doc.cables.get(&k) else { continue };
        let kept: BTreeSet<_> = c.cores.iter().filter(|m| shown.contains(&m.id) && is_on_page(doc, m, r.page)).map(|m| m.id).collect();
        if kept != *shown {
            let after = crate::Representation { form: crate::Form::Slash { cores: kept }, ..r.clone() };
            out.push(Op::ModifyRepresentation { id, before: r.clone(), after });
        }
    }
    out
}

/// Whether a line on `page` carries core `m`: its wire's, its own, or one that lands on a named point it goes on through.
fn is_on_page(doc: &Document, m: &crate::Core, page: crate::naming::id::PageId) -> bool {
    let here = |r: RouteId| doc.routes.get(&r).is_some_and(|x| x.page == page);
    if m.through.iter().flat_map(|t| doc.routes_at(*t)).any(here) {
        return true;
    }
    match m.position {
        CorePosition::Unplaced => false,
        CorePosition::Route { route, .. } => here(route),
        CorePosition::Wire(w) => {
            let ends = doc.wires.get(&w).into_iter().flat_map(|x| x.ends);
            ends.flat_map(|t| doc.routes_at(t)).any(here) || doc.routes_on(page).any(|r| wire_of_route(doc, r) == Some(w))
        }
    }
}

/// Whether wire `w` is the drain core of a cable.
pub fn is_drain(doc: &Document, w: WireId) -> bool {
    doc.cables_of(w).iter().filter_map(|k| doc.cables.get(k)).any(|c| c.place_of(|m| m.is_drain() && m.wire() == Some(w)).is_some())
}

/// The cable screens of one net, and the lines they run along: worked out once for the net, for every line asked about.
///
/// # Semantics
/// - A line is part of a screen when the drain core's wire has one end each way along it, also when the line itself lands
///   on no device point (from an arrow to a T). A T on the line leads both ways. Of several screens it is part of, the
///   first in net order.
/// - What lies each way along a line is what is still joined to that end with the line taken out ([`NetWalk`]).
pub struct Screens(BTreeMap<RouteId, WireId>);

impl Screens {
    /// The screens of a net whose drain core wires are `drains`, in net order ([`is_drain`]).
    pub fn of_net(doc: &Document, drains: &[WireId]) -> Screens {
        let drains: Vec<(WireId, [ConnectionPointId; 2])> = drains.iter().filter_map(|w| Some((*w, doc.wires.get(w)?.ends))).collect();
        let mut at: BTreeMap<ConnectionPointId, BTreeSet<usize>> = BTreeMap::new();
        for (k, (_, ends)) in drains.iter().enumerate() {
            for t in ends {
                at.entry(*t).or_default().insert(k);
            }
        }
        let mut out = BTreeMap::new();
        let mut seen: BTreeSet<Along> = BTreeSet::new();
        for start in at.keys().flat_map(|t| doc.routes_at(*t)) {
            if seen.contains(&Along::Line(start)) {
                continue;
            }
            let places = joined_lines(doc, start);
            seen.extend(places.keys().copied());
            // The screens with both ends on these lines, in net order.
            let points: BTreeSet<ConnectionPointId> = places.values().flat_map(|x| x.points).flatten().collect();
            let here: BTreeSet<usize> = points.iter().filter_map(|t| at.get(t)).flatten().copied().collect();
            let here = here.into_iter().filter_map(|k| drains.get(k));
            let here: Vec<_> = here.filter(|(_, [p, q])| p != q && points.contains(p) && points.contains(q)).copied().collect();
            out.extend(NetWalk::of(places, &here).screens(&here));
        }
        Screens(out)
    }

    /// The screen line `r` is part of; `None` for a line that is part of none.
    pub fn of(&self, r: RouteId) -> Option<WireId> {
        self.0.get(&r).copied()
    }
}

/// What the walk of a net goes through: a line, or a name that joins lines (its lowest point).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Along {
    Line(RouteId),
    Name(ConnectionPointId),
}

/// One line or name of a net.
#[derive(Default)]
pub(super) struct NetPlace {
    /// The device point at each end of a line.
    points: [Option<ConnectionPointId>; 2],
    /// The line or name at each end of a line.
    joins: [Option<Along>; 2],
    /// The lines that land on a line at a T, or on a name's points.
    landing: Vec<Along>,
}

impl NetPlace {
    /// Everything it leads to.
    fn around(&self) -> Vec<Along> {
        self.joins.iter().flatten().chain(&self.landing).copied().collect()
    }
}

/// The lines and names joined to line `start`, itself included.
pub(super) fn joined_lines(doc: &Document, start: RouteId) -> BTreeMap<Along, NetPlace> {
    let mut names: BTreeMap<ConnectionPointId, (ConnectionPointId, Vec<ConnectionPointId>)> = BTreeMap::new();
    let mut out = BTreeMap::new();
    let mut open = vec![Along::Line(start)];
    while let Some(a) = open.pop() {
        if out.contains_key(&a) {
            continue;
        }
        walked(1);
        let place = net_place(doc, a, &mut names);
        open.extend(place.around());
        out.insert(a, place);
    }
    out
}

/// Line or name `a`, and what it leads to. `names`: each named point's group met so far, under its lowest point.
fn net_place(doc: &Document, a: Along, names: &mut BTreeMap<ConnectionPointId, (ConnectionPointId, Vec<ConnectionPointId>)>) -> NetPlace {
    let mut place = NetPlace::default();
    let r = match a {
        Along::Line(r) => r,
        Along::Name(t) => {
            let group = names.get(&t).map(|(_, g)| g.clone()).unwrap_or_default();
            place.landing = group.into_iter().flat_map(|t| doc.routes_at(t)).map(Along::Line).collect();
            return place;
        }
    };
    let ends = doc.routes.get(&r).map(|x| x.ends).unwrap_or([RouteEnd::Free, RouteEnd::Free]);
    for ((e, point), join) in ends.into_iter().zip(&mut place.points).zip(&mut place.joins) {
        match e {
            RouteEnd::Free => {}
            RouteEnd::On { route, .. } => *join = doc.routes.contains_key(&route).then_some(Along::Line(route)),
            RouteEnd::Point(t) => {
                if let Some((lowest, _)) = names.get(&t) {
                    *join = Some(Along::Name(*lowest));
                } else if let Some(mut group) = doc.named_points(t) {
                    group.push(t);
                    let lowest = group.iter().copied().min().unwrap_or(t);
                    for g in &group {
                        names.insert(*g, (lowest, Vec::new()));
                    }
                    group.sort_unstable();
                    group.dedup();
                    names.insert(lowest, (lowest, group));
                    *join = Some(Along::Name(lowest));
                } else {
                    *point = Some(t);
                }
            }
        }
    }
    place.landing = doc.tees_of(r).map(Along::Line).collect();
    place
}

/// One line or name of a net, as walked.
struct Walked {
    along: Along,
    place: NetPlace,
    /// The place it was reached from; itself for the first.
    from: usize,
    /// One past the last place reached through it.
    end: usize,
    /// The earliest place that it, or a place reached through it, leads to.
    low: usize,
    /// The places reached directly from it, in order.
    next: Vec<usize>,
}

/// A part a net falls into without one of its lines: what is reached through it from this place on, or the rest.
type Part = Option<usize>;

/// Joined lines and names in the order a walk goes through them, depth first. The earliest place each one's later places
/// lead back to tells the parts they fall into without one of them.
struct NetWalk {
    places: Vec<Walked>,
    index: BTreeMap<Along, usize>,
    /// The lines that land on each device point, in walked order.
    at: BTreeMap<ConnectionPointId, Vec<usize>>,
}

impl NetWalk {
    /// The walk of `places`, started on a line of the first of `screens`; empty when there is none.
    fn of(mut places: BTreeMap<Along, NetPlace>, screens: &[(WireId, [ConnectionPointId; 2])]) -> NetWalk {
        let mut out = NetWalk { places: Vec::new(), index: BTreeMap::new(), at: BTreeMap::new() };
        let first = screens.first().and_then(|(_, [t, _])| places.iter().find(|(_, x)| x.points.contains(&Some(*t)))).map(|(a, _)| *a);
        // The places being walked, each with what is still to look at from it.
        let mut open: Vec<(usize, std::vec::IntoIter<Along>)> = Vec::new();
        let mut enter = first;
        loop {
            if let Some(place) = enter.and_then(|a| Some((a, places.remove(&a)?))) {
                let (along, place) = place;
                let i = out.places.len();
                let from = open.last().map_or(i, |(from, _)| *from);
                if let Some(f) = out.places.get_mut(from) {
                    f.next.push(i);
                }
                for t in place.points.into_iter().flatten().collect::<BTreeSet<_>>() {
                    out.at.entry(t).or_default().push(i);
                }
                open.push((i, place.around().into_iter()));
                out.index.insert(along, i);
                out.places.push(Walked { along, place, from, end: i + 1, low: i, next: Vec::new() });
            }
            enter = None;
            let Some((i, around)) = open.last_mut() else { break };
            let i = *i;
            if let Some(a) = around.next() {
                match (out.index.get(&a), out.places.get_mut(i)) {
                    (Some(seen), Some(p)) => p.low = p.low.min(*seen),
                    _ => enter = Some(a),
                }
                continue;
            }
            open.pop();
            let end = out.places.len();
            let Some((from, low)) = out.places.get_mut(i).map(|p| {
                p.end = end;
                (p.from, p.low)
            }) else {
                break;
            };
            if let Some(f) = out.places.get_mut(from) {
                f.low = f.low.min(low);
            }
        }
        out
    }

    /// The first of `screens` each line is part of. All of them have both ends on these lines, and the walk starts on
    /// the first.
    ///
    /// A line is part of a screen unless both ends lie the same one way along it. So of the screens that lie on the line
    /// or reach what comes after it in the walk, it is part of each that lies on it, that goes in or out of a part, or
    /// that lies wholly in a part both ways lead to. What comes before it holds the first screen: when both ways lead
    /// there, that is the one.
    fn screens(&self, screens: &[(WireId, [ConnectionPointId; 2])]) -> Vec<(RouteId, WireId)> {
        let mut found = Found::new(self);
        for (k, (_, ends)) in screens.iter().enumerate() {
            found.add(k, *ends);
        }
        found.sum_up();
        let of = |i: usize, p: &Walked| -> Option<(RouteId, WireId)> {
            let Along::Line(r) = p.along else { return None };
            let k = self.first_on(i, p, &found)?;
            Some((r, screens.get(k)?.0))
        };
        self.places.iter().enumerate().filter_map(|(i, p)| of(i, p)).collect()
    }

    /// The first screen line `p`, walked as `here`, is part of ([`NetWalk::screens`]).
    fn first_on(&self, here: usize, p: &Walked, found: &Found<'_>) -> Option<usize> {
        let part = |a: &Along| self.part(here, *self.index.get(a)?);
        let [one, other] = p.place.joins.each_ref().map(|j| j.as_ref().and_then(part));
        let mut both: BTreeSet<Part> = p.place.landing.iter().filter_map(part).collect();
        both.extend(one.filter(|x| other.as_ref() == Some(x)));
        if both.contains(&None) {
            return Some(0);
        }
        let beyond = p.next.iter().filter(|c| self.places.get(**c).is_some_and(|x| x.low >= here)).flat_map(|c| {
            let within = both.contains(&Some(*c)).then(|| found.within.get(*c).copied().flatten()).flatten();
            [found.leaves.get(*c).copied().flatten(), within]
        });
        let on = p.place.points.iter().flatten().map(|t| found.points.get(t).map(|x| x.first));
        beyond.chain(on).flatten().min()
    }

    /// The part place `other` is in once line `here` is taken out; `None` for the line itself.
    fn part(&self, here: usize, other: usize) -> Option<Part> {
        let line = self.places.get(here)?;
        if other == here {
            return None;
        }
        if other < here || other >= line.end {
            return Some(None);
        }
        let through = *line.next.get(line.next.partition_point(|n| *n <= other).checked_sub(1)?)?;
        Some((self.places.get(through)?.low >= here).then_some(through))
    }
}

/// A device point's lines in a walk, for the screens that end on it.
#[derive(Clone, Copy)]
struct PointLines {
    /// The first screen that ends on it.
    first: usize,
    /// The first and the last of its lines.
    span: (usize, usize),
    /// A place all its lines are reached through.
    top: usize,
}

/// Where the screens of a walk lie, each screen by its place in net order. They are added in that order, so what a
/// place holds first stays, and a later screen passes over the places already held in one step.
struct Found<'a> {
    walk: &'a NetWalk,
    /// The first screen that goes in or out of what is reached through each place.
    leaves: Vec<Option<usize>>,
    /// The first screen that lies wholly in what is reached through each place, once [`Found::sum_up`] has run. A screen
    /// may be missing where `leaves` holds an earlier one.
    within: Vec<Option<usize>>,
    /// For each place, one it is reached through with every place up to it held in `leaves`; itself when it is not held.
    over: Vec<usize>,
    points: BTreeMap<ConnectionPointId, PointLines>,
}

impl<'a> Found<'a> {
    fn new(walk: &'a NetWalk) -> Self {
        let n = walk.places.len();
        Found { walk, leaves: vec![None; n], within: vec![None; n], over: (0..n).collect(), points: BTreeMap::new() }
    }

    /// Screen `k`, between the points `ends`.
    fn add(&mut self, k: usize, ends: [ConnectionPointId; 2]) {
        let [Some(p), Some(q)] = ends.map(|t| self.point(k, t)) else { return };
        let span = (p.span.0.min(q.span.0), p.span.1.max(q.span.1));
        self.climb(k, p.top, span);
        let top = self.climb(k, q.top, span);
        if let Some(w) = self.within.get_mut(top) {
            w.get_or_insert(k);
        }
    }

    /// The lines of point `t`, on which screen `k` ends: a screen ends on all of them, so the first does for the others.
    fn point(&mut self, k: usize, t: ConnectionPointId) -> Option<PointLines> {
        if let Some(x) = self.points.get(&t) {
            return Some(*x);
        }
        let walk = self.walk;
        let lines = walk.at.get(&t)?;
        let span = (*lines.first()?, *lines.last()?);
        let mut top = span.0;
        for i in lines {
            top = self.climb(k, *i, span);
        }
        let x = PointLines { first: k, span, top };
        self.points.insert(t, x);
        Some(x)
    }

    /// Goes back from place `i` to one that the places from `span.0` to `span.1` are all reached through: screen `k`
    /// leaves each place on the way.
    fn climb(&mut self, k: usize, i: usize, span: (usize, usize)) -> usize {
        let mut i = i;
        loop {
            walked(1);
            let over = self.over.get(i).copied().unwrap_or(i);
            if over != i {
                // Each place passed is set to one further on, so the way is shorter for the next.
                let further = self.over.get(over).copied().unwrap_or(over);
                if let Some(o) = self.over.get_mut(i) {
                    *o = further;
                }
                i = further;
                continue;
            }
            let Some(p) = self.walk.places.get(i).filter(|p| p.from != i && !(i <= span.0 && span.1 < p.end)) else { return i };
            if let (Some(l), Some(o)) = (self.leaves.get_mut(i), self.over.get_mut(i)) {
                (*l, *o) = (Some(k), p.from);
            }
        }
    }

    /// Adds to each place the screens that lie in what is reached through it.
    fn sum_up(&mut self) {
        for (i, p) in self.walk.places.iter().enumerate().rev() {
            let here = self.within.get(i).copied().flatten();
            if let Some(w) = self.within.get_mut(p.from) {
                *w = w.iter().copied().chain(here).min();
            }
        }
    }
}

#[derive(Default)]
struct Seeds {
    points: BTreeSet<ConnectionPointId>,
    routes: BTreeSet<RouteId>,
}

impl Seeds {
    /// Continuation `id` as `aid` (before or after an op): its own points, its partners' and those of the end it names.
    fn continuation(&mut self, doc: &Document, id: crate::naming::id::AidId, aid: &crate::objects::aid::Aid) {
        if !matches!(aid, crate::objects::aid::Aid::Continuation { .. }) {
            return;
        }
        self.points.extend(doc.continuation_points(id, aid));
        self.points.extend(aid.continuation_link().into_iter().flat_map(|a| doc.connection_points_of(a)).map(|(t, _)| t));
    }

    fn route(&mut self, doc: &Document, id: RouteId, r: &crate::objects::route::Route) {
        if doc.routes.contains_key(&id) {
            self.routes.insert(id);
        }
        for e in r.ends {
            match e {
                RouteEnd::Point(t) => {
                    self.points.insert(t);
                }
                RouteEnd::On { route, .. } if doc.routes.contains_key(&route) => {
                    self.routes.insert(route);
                }
                RouteEnd::On { .. } | RouteEnd::Free => {}
            }
        }
    }
}

/// A wire net found over the routes.
struct Component {
    points: BTreeSet<ConnectionPointId>,
    routes: BTreeSet<RouteId>,
    /// The named points it runs through.
    named: BTreeSet<ConnectionPointId>,
}

impl Component {
    fn inside(&self, w: &Wire) -> bool {
        self.points.contains(&w.ends[0]) && self.points.contains(&w.ends[1])
    }

    /// Whether `wires`, `beside` of them left out, join all its points, each once, and no other.
    fn wired_by(&self, wires: &[(WireId, &Wire)], beside: &BTreeSet<WireId>) -> bool {
        wires.len() + 1 == self.points.len() + beside.len() && wires.iter().all(|(_, w)| self.inside(w))
    }

    /// Whether its lines close a loop: they and what they meet are then joined more often than it takes.
    fn has_loop(&self, doc: &Document) -> bool {
        let ends = self.routes.iter().filter_map(|r| doc.routes.get(r)).flat_map(|x| &x.ends).filter(|e| **e != RouteEnd::Free).count();
        let names: BTreeSet<ConnectionPointId> = self.named.iter().filter_map(|t| doc.named_points(*t)?.into_iter().chain([*t]).min()).collect();
        ends >= self.routes.len() + self.points.len() + names.len()
    }
}

#[derive(Debug, Clone, Copy)]
enum Start {
    Point(ConnectionPointId),
    Route(RouteId),
}

/// Whether segments `s` and `t` meet (touching counts). Non-finite points meet nothing.
fn segments_meet(s: (Pt, Pt), t: (Pt, Pt)) -> bool {
    let all = [s.0, s.1, t.0, t.1];
    if !all.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
        return false;
    }
    let cross = |o: Pt, a: Pt, b: Pt| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let eps = 1e-9;
    let sign = |v: f64| {
        if v > eps {
            1
        } else if v < -eps {
            -1
        } else {
            0
        }
    };
    let within =
        |p: Pt, a: Pt, b: Pt| p.x >= a.x.min(b.x) - eps && p.x <= a.x.max(b.x) + eps && p.y >= a.y.min(b.y) - eps && p.y <= a.y.max(b.y) + eps;
    let (d1, d2) = (sign(cross(t.0, t.1, s.0)), sign(cross(t.0, t.1, s.1)));
    let (d3, d4) = (sign(cross(s.0, s.1, t.0)), sign(cross(s.0, s.1, t.1)));
    if d1 * d2 < 0 && d3 * d4 < 0 {
        return true;
    }
    (d1 == 0 && within(s.0, t.0, t.1))
        || (d2 == 0 && within(s.1, t.0, t.1))
        || (d3 == 0 && within(t.0, s.0, s.1))
        || (d4 == 0 && within(t.1, s.0, s.1))
}

/// The two ends of a wire in ID order: the pair it joins, whichever way it runs.
fn pair(ends: [ConnectionPointId; 2]) -> [ConnectionPointId; 2] {
    if ends[0] <= ends[1] { ends } else { [ends[1], ends[0]] }
}

/// Where something is drawn, for ordering without ids: its page in book order, then top to bottom, then left to
/// right (micrometres). Ids are new each time a project is built, so the same commands would otherwise give nets that
/// run the other way round.
pub(super) type Place = (usize, i64, i64);

/// A connection point's order where the drawing ties: where its lines end at it, then its key and its label, then its
/// id (two points alike in all of these).
type PointOrder = (Place, Option<crate::geometry::point::PointKey>, Option<String>, ConnectionPointId);

/// Nowhere drawn: after every drawn place.
pub(super) const UNDRAWN: Place = (usize::MAX, 0, 0);

/// What became of the line a wire ran along, where `ops` moved an end of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// It joins this pair of points now ([`pair`]).
    Joins([ConnectionPointId; 2]),
    /// It has a free end.
    Loose(RouteId),
}

/// The ends of lines that `ops` moved.
#[derive(Default)]
struct Moved {
    /// Each point a line's end left for another, with that one; `None` when several ends left it for different points.
    points: BTreeMap<ConnectionPointId, Option<ConnectionPointId>>,
    /// The lines that ran straight between two points ([`pair`]) and have a free end now.
    loose: BTreeMap<[ConnectionPointId; 2], RouteId>,
}

impl Moved {
    /// `added` are the lines the ops made: one that ends where a line's end was is the rest of a line cut in two, whose
    /// end did not move.
    fn of(doc: &Document, lifted: &[(RouteId, [RouteEnd; 2])], added: &BTreeSet<RouteId>) -> Moved {
        let cut = |x: ConnectionPointId| doc.routes_at(x).any(|r| added.contains(&r));
        let mut out = Moved::default();
        for (r, before) in lifted {
            let Some(now) = doc.routes.get(r).map(|x| x.ends) else { continue };
            for (was, is) in before.iter().zip(now) {
                if let (Some(x), Some(p)) = (was.point(), is.point())
                    && x != p
                    && !cut(x)
                {
                    out.points.entry(x).and_modify(|q| *q = q.filter(|q| *q == p)).or_insert(Some(p));
                }
            }
            if let [Some(a), Some(b)] = before.map(|e| e.point())
                && now.contains(&RouteEnd::Free)
            {
                out.loose.insert(pair([a, b]), *r);
            }
        }
        out
    }

    /// Where the end at `x` went, if it moved.
    fn to(&self, x: ConnectionPointId) -> Option<ConnectionPointId> {
        self.points.get(&x).copied().flatten()
    }

    fn fate(&self, ends: [ConnectionPointId; 2]) -> Option<Fate> {
        if let Some(r) = self.loose.get(&pair(ends)) {
            return Some(Fate::Loose(*r));
        }
        let now = ends.map(|t| self.to(t).unwrap_or(t));
        (now != ends).then(|| Fate::Joins(pair(now)))
    }
}

/// The wires a net loses, by where they ran: which of them a new wire takes the place of.
struct Dropped {
    /// The one whose line runs between each pair now.
    along: BTreeMap<[ConnectionPointId; 2], usize>,
    /// Those whose own line did not go elsewhere, at each point: the first, and those whose place is not taken yet.
    at: BTreeMap<ConnectionPointId, (usize, BTreeSet<usize>)>,
    /// The same, wherever they ran.
    all: (Option<usize>, BTreeSet<usize>),
    ends: Vec<[ConnectionPointId; 2]>,
}

impl Dropped {
    /// `wanted`: the pairs the net is wired in now.
    fn of(dropped: &[(WireId, &Wire)], moved: &Moved, wanted: &BTreeSet<[ConnectionPointId; 2]>) -> Dropped {
        let ends = dropped.iter().map(|(_, w)| w.ends).collect();
        let mut out = Dropped { along: BTreeMap::new(), at: BTreeMap::new(), all: (None, BTreeSet::new()), ends };
        for (i, (_, w)) in dropped.iter().enumerate() {
            let elsewhere = match moved.fate(w.ends) {
                Some(Fate::Joins(p)) => {
                    out.along.entry(p).or_insert(i);
                    wanted.contains(&p)
                }
                Some(Fate::Loose(_)) => true,
                None => false,
            };
            if !elsewhere {
                for e in w.ends {
                    out.at.entry(e).or_insert_with(|| (i, BTreeSet::new())).1.insert(i);
                }
                out.all.0.get_or_insert(i);
                out.all.1.insert(i);
            }
        }
        out
    }

    /// The wire that ran along the line that joins `ends` now.
    fn along(&self, ends: [ConnectionPointId; 2]) -> Option<usize> {
        self.along.get(&pair(ends)).copied()
    }

    /// The wire a new one between `ends` replaces: one at either end, else any; one whose place is not taken yet first.
    fn near(&mut self, ends: [ConnectionPointId; 2]) -> Option<usize> {
        let at = || ends.iter().filter_map(|e| self.at.get(e));
        let open = at().filter_map(|(_, open)| open.first().copied()).min();
        let found = open.or_else(|| at().map(|(first, _)| *first).min()).or_else(|| self.all.1.first().copied()).or(self.all.0)?;
        self.all.1.remove(&found);
        for e in self.ends.get(found).into_iter().flatten() {
            if let Some((_, open)) = self.at.get_mut(e) {
                open.remove(&found);
            }
        }
        Some(found)
    }
}

/// The order of a net a person chose: its pairs `chosen`, with each point where `now` has it (a point that is gone is cut
/// out, its neighbours joined to each other), and the wires of `walk` that join what is still apart, read from `first`.
fn chosen_order(
    first: Option<ConnectionPointId>, chosen: &[[ConnectionPointId; 2]], walk: &[[ConnectionPointId; 2]],
    now: impl Fn(ConnectionPointId) -> Option<ConnectionPointId>,
) -> Vec<[ConnectionPointId; 2]> {
    let mut up: BTreeMap<ConnectionPointId, ConnectionPointId> = BTreeMap::new();
    let mut top = move |mut t: ConnectionPointId, join: Option<ConnectionPointId>| {
        while let Some(next) = up.get(&t).copied() {
            if let Some(over) = up.get(&next).copied() {
                up.insert(t, over);
            }
            t = next;
        }
        if let Some(j) = join.filter(|j| *j != t) {
            up.insert(t, j);
        }
        t
    };
    // The neighbour last met of each point that is gone.
    let mut beside: BTreeMap<ConnectionPointId, ConnectionPointId> = BTreeMap::new();
    let kept = chosen.iter().filter_map(|ends| match ends.map(&now) {
        [Some(a), Some(b)] => Some([a, b]),
        [Some(t), None] => beside.insert(ends[1], t).map(|a| [a, t]),
        [None, Some(t)] => beside.insert(ends[0], t).map(|a| [a, t]),
        [None, None] => None,
    });
    let mut out = Vec::new();
    for [a, b] in kept.collect::<Vec<_>>().into_iter().chain(walk.iter().copied()) {
        let to = top(b, None);
        if top(a, None) != to {
            top(a, Some(to));
            out.push([a, b]);
        }
    }
    let first = first.and_then(now).filter(|t| out.iter().any(|p| p.contains(t))).or(out.first().map(|p| p[0]));
    let stops = first.map(|t| super::wire_run::along(&out, t)).unwrap_or_default();
    stops.into_iter().filter_map(|s| Some([s.from?, s.point])).collect()
}

/// Where a cable core's own line runs, against the wire the core is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OwnLine {
    /// Between the wire's two points.
    Along,
    /// Not there: it leads elsewhere, or has a free end.
    Elsewhere,
    /// The line is gone.
    Gone,
    /// The wire is no core with a line of its own, or the lines leave it open.
    Unsaid,
}

struct Rewrite<'a> {
    doc: &'a Document,
    /// Each page's place in book order.
    pages: BTreeMap<crate::naming::id::PageId, usize>,
    ids: IdAllocator,
    /// The routes `ops` change, with their ends before.
    lifted: Vec<(RouteId, [RouteEnd; 2])>,
    /// The routes `ops` add.
    added: BTreeSet<RouteId>,
    /// The wires cores came off ([`off_their_wires`]).
    left: BTreeSet<WireId>,
    /// The order asked for a net ([`reorder`]).
    asked: Option<(NetId, Order)>,
}

impl<'a> Rewrite<'a> {
    fn new(doc: &'a Document, ops: &[Op]) -> Self {
        // Fresh IDs from the transaction's own content: replay reads them back from the log.
        let mut seed: u64 = 0x0072_D5EE_D0F0_0072;
        for (kind, id) in crate::document::diff::objects(ops).keys() {
            seed = seed.rotate_left(13) ^ (*id as u64) ^ ((*id >> 64) as u64) ^ (kind.len() as u64);
        }
        let lifted = ops
            .iter()
            .filter_map(|op| match op {
                Op::ModifyRoute { id, before, .. } => Some((*id, before.ends)),
                _ => None,
            })
            .collect();
        let added = ops.iter().filter_map(|op| if let Op::AddRoute { id, .. } = op { Some(*id) } else { None }).collect();
        let left = ops.iter().flat_map(|op| match op {
            Op::ModifyCable { before, .. } | Op::DeleteCable { cable: before, .. } => off_their_wires(op, before).collect(),
            _ => Vec::new(),
        });
        let left = left.collect();
        let pages = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect();
        Rewrite { doc, pages, ids: IdAllocator::seeded(seed ^ ops.len() as u64), lifted, added, left, asked: None }
    }

    /// Where `at` on `page` is ([`Place`]).
    fn place(&self, page: crate::naming::id::PageId, at: Pt) -> Place {
        // Rounded to a micrometre: a drawing's coordinates are millimetres well inside i64.
        let um = |v: f64| (v * 1000.0).round() as i64;
        (self.pages.get(&page).copied().unwrap_or(usize::MAX), -um(at.y), um(at.x))
    }

    /// Point `t`'s [`PointOrder`]: the first place a line ends at it.
    fn point_order(&self, t: ConnectionPointId) -> PointOrder {
        let doc = self.doc;
        let at = doc
            .routes_at(t)
            .filter_map(|r| {
                let route = doc.routes.get(&r)?;
                let end = route.ends.iter().position(|e| *e == RouteEnd::Point(t))?;
                let p = if end == 0 { route.points.first() } else { route.points.last() }?;
                Some(self.place(route.page, *p))
            })
            .min()
            .unwrap_or(UNDRAWN);
        let x = doc.connection_points.get(&t);
        (at, x.and_then(|x| x.key.clone()), x.and_then(|x| x.label.as_ref().map(|l| l.as_str().to_string())), t)
    }

    /// Route `r`'s order: where its first point is, then its last, then its id.
    fn route_order(&self, r: RouteId) -> (Place, Place, RouteId) {
        match self.doc.routes.get(&r).and_then(|route| Some((route.page, route.end_points()?))) {
            Some((page, [a, b])) => (self.place(page, a), self.place(page, b), r),
            None => (UNDRAWN, UNDRAWN, r),
        }
    }

    /// `routes` in [`Rewrite::route_order`].
    fn in_drawing_order(&self, routes: impl Iterator<Item = RouteId>) -> Vec<RouteId> {
        let mut v: Vec<RouteId> = routes.collect();
        v.sort_by_cached_key(|r| self.route_order(*r));
        v
    }

    /// The potentials chosen for the lines of net `c` while they had a free end, each once, in drawing order, and
    /// the ops clearing them on every line of `c` that keeps one: the net carries a wire now, so its wires hold the
    /// potential.
    fn hand_over(&self, c: &Component, modifies: &mut Vec<Op>) -> Vec<PotentialId> {
        let mut handed = Vec::new();
        for r in &self.in_drawing_order(c.routes.iter().copied()) {
            let Some(route) = self.doc.routes.get(r) else { continue };
            let Some(p) = route.potential else { continue };
            if !handed.contains(&p) {
                handed.push(p);
            }
            modifies.push(Op::ModifyRoute {
                id: *r,
                before: route.clone(),
                after: crate::objects::route::Route { potential: None, ..route.clone() },
            });
        }
        handed
    }

    /// Of the potentials `handed` over by the lines of `c`, give its `new` wires those that join a return to earth: an earth goes to the
    /// wire that ends on an earth point, a return to the others. A return that no other wire and no arrow names stays on the wire to
    /// earth, as nothing else would say it. `was_back`: the return of the wires the net had; `pool`: the wires it has.
    fn hand_to_sides(&self, c: &Component, handed: &[PotentialId], was_back: Option<PotentialId>, pool: &[(WireId, &Wire)], new: &mut [Op]) {
        let doc = self.doc;
        let of_kind =
            |is: fn(PotentialKind) -> bool| handed.iter().copied().find(|p| doc.settings.wiring.by_id(*p).and_then(|p| p.kind).is_some_and(is));
        let (earth, back) = (of_kind(PotentialKind::is_earth), of_kind(PotentialKind::goes_back));
        let to_earth = |w: &Wire| w.ends.iter().filter(|t| is_earth_point(doc, **t)).count() == 1;
        let goes_back = |w: &Wire| kind_of(doc, w).is_some_and(PotentialKind::goes_back);
        let mut wires: Vec<&mut Wire> =
            new.iter_mut().filter_map(|op| if let Op::CreateWire { wire, .. } = op { Some(wire) } else { None }).collect();
        if let Some(earth) = earth {
            for w in wires.iter_mut().filter(|w| to_earth(w)) {
                w.potential = Some(earth);
            }
        }
        let is_earth = |w: &Wire| kind_of(doc, w).is_some_and(PotentialKind::is_earth);
        if !pool.iter().any(|(_, w)| is_earth(w)) && !wires.iter().any(|w| is_earth(w)) {
            return;
        }
        if let Some(back) = back {
            for w in wires.iter_mut().filter(|w| !w.ends.iter().any(|t| is_earth_point(doc, *t))) {
                w.potential = Some(back);
            }
        }
        let Some(back) = back.or(was_back) else { return };
        let arrow = || {
            let arrows = doc.continuations_named(&super::name_key(&doc.settings.wiring.potential_name(back)));
            arrows.into_iter().flat_map(|a| doc.connection_points_of(a).map(|(t, _)| t)).any(|t| doc.routes_at(t).any(|r| c.routes.contains(&r)))
        };
        if !pool.iter().any(|(_, w)| goes_back(w)) && !wires.iter().any(|w| goes_back(w)) && !arrow() {
            for w in wires.iter_mut().filter(|w| to_earth(w)) {
                w.potential = Some(back);
            }
        }
    }

    /// Where the line of a core on wire `id` runs, by the lines of `c`. Only `far` walks them, for a line that is not straight between
    /// two points.
    fn own_line(&self, c: &Component, id: WireId, w: &Wire, far: bool) -> OwnLine {
        let doc = self.doc;
        let mut found = OwnLine::Unsaid;
        for k in doc.cables_of(id) {
            let Some(cable) = doc.cables.get(&k) else { continue };
            for (m, line) in cable.cores.iter().filter(|m| m.wire() == Some(id)).filter_map(|m| Some((m, m.line?))) {
                let here = match doc.routes.get(&line) {
                    None => OwnLine::Gone,
                    Some(x) if x.ends.contains(&RouteEnd::Free) || !c.routes.contains(&line) => OwnLine::Elsewhere,
                    Some(_) if straight_ends(doc, line).is_some_and(|x| pair(x) == pair(w.ends)) => OwnLine::Along,
                    Some(_) => match only_ends(doc, line) {
                        Some(_) => OwnLine::Elsewhere,
                        None if !far => OwnLine::Unsaid,
                        None => {
                            let points = points_of_line(doc, line);
                            if !w.ends.iter().all(|t| points.contains(t)) {
                                OwnLine::Elsewhere
                            } else if points.len() == 2 || FarDevices::of(doc, cable).on_its_way(doc, m, w.ends) {
                                OwnLine::Along
                            } else {
                                OwnLine::Unsaid
                            }
                        }
                    },
                };
                if here == OwnLine::Along {
                    return here;
                }
                found = here;
            }
        }
        found
    }

    /// The line a core that ran along `line` runs along once its wire joins `ends`: the same one while it leads to both, else the one
    /// drawn between them. A line that is gone hands its core on only to one the edit made or changed: cut in two, or joined.
    fn line_for(&self, ends: [ConnectionPointId; 2], line: RouteId) -> Option<RouteId> {
        let doc = self.doc;
        let leads = |r: RouteId| match only_ends(doc, r) {
            Some(x) => pair(x) == pair(ends),
            None => ends.iter().all(|t| points_of_line(doc, r).contains(t)),
        };
        let gone = !doc.routes.contains_key(&line);
        if !gone && leads(line) {
            return Some(line);
        }
        let changed = |r: &RouteId| self.added.contains(r) || self.lifted.iter().any(|(l, _)| l == r);
        let at: BTreeSet<RouteId> = ends.iter().flat_map(|t| doc.routes_at(*t)).filter(|r| !gone || changed(r)).collect();
        let free = |r: &RouteId| doc.cores_along(*r).next().is_none();
        let straight = |r: &RouteId| straight_ends(doc, *r).is_some_and(|x| pair(x) == pair(ends));
        let first = |of: &dyn Fn(&RouteId) -> bool| at.iter().copied().filter(|r| of(r)).min_by_key(|r| (!free(r), self.route_order(*r)));
        first(&straight).or_else(|| first(&|r| leads(*r)))
    }

    fn fresh_wire(&mut self) -> WireId {
        loop {
            let id: WireId = self.ids.fresh();
            if !self.doc.wires.contains_key(&id) {
                return id;
            }
        }
    }

    fn fresh_net(&mut self) -> NetId {
        loop {
            let id: NetId = self.ids.fresh();
            if self.doc.wires_of_net(id).next().is_none() {
                return id;
            }
        }
    }

    /// The routes and points joined to `start` by routes.
    fn component(&self, start: Start) -> Component {
        let doc = self.doc;
        let mut c = Component { points: BTreeSet::new(), routes: BTreeSet::new(), named: BTreeSet::new() };
        let mut todo = vec![start];
        while let Some(n) = todo.pop() {
            match n {
                Start::Point(t) => {
                    // A named point is an aid: the net runs on through its
                    // partners, on any page, and no wire ends there.
                    if let Some(group) = doc.named_points(t) {
                        for g in group {
                            if c.named.insert(g) {
                                todo.extend(doc.routes_at(g).map(Start::Route));
                            }
                        }
                    } else if doc.connection_points.contains_key(&t) && c.points.insert(t) {
                        todo.extend(doc.routes_at(t).map(Start::Route));
                    }
                }
                Start::Route(r) => {
                    let Some(route) = doc.routes.get(&r) else { continue };
                    if !c.routes.insert(r) {
                        continue;
                    }
                    for e in route.ends {
                        match e {
                            RouteEnd::Point(t) => todo.push(Start::Point(t)),
                            RouteEnd::On { route, .. } => todo.push(Start::Route(route)),
                            RouteEnd::Free => {}
                        }
                    }
                    todo.extend(doc.tees_of(r).map(Start::Route));
                }
            }
        }
        c
    }

    /// `before`: what the lines were before the edit; none works every net out again.
    fn run(mut self, seeds: &Seeds, before: Option<&Before<'_>>) -> Vec<Op> {
        let doc = self.doc;
        // 1. The wire nets touching the seeds, and every old net with a wire at one of their points
        //    (its other points are seeds too: a net may have split).
        let mut comps: Vec<Component> = Vec::new();
        let mut placed: BTreeSet<ConnectionPointId> = BTreeSet::new();
        let mut seen_routes: BTreeSet<RouteId> = BTreeSet::new();
        let mut old_nets: BTreeSet<NetId> = BTreeSet::new();
        let mut todo: Vec<Start> = seeds.points.iter().map(|t| Start::Point(*t)).chain(seeds.routes.iter().map(|r| Start::Route(*r))).collect();
        let note_net = |n: NetId, todo: &mut Vec<Start>, old_nets: &mut BTreeSet<NetId>| {
            if old_nets.insert(n) {
                for x in doc.wires_of_net(n) {
                    if let Some(x) = doc.wires.get(&x) {
                        todo.extend(x.ends.iter().map(|e| Start::Point(*e)));
                    }
                }
            }
        };
        while let Some(s) = todo.pop() {
            match s {
                Start::Point(t) if placed.contains(&t) => continue,
                Start::Route(r) if seen_routes.contains(&r) => continue,
                Start::Point(t) if !doc.has_point(t) => {
                    // A point that is gone: its wires' nets are rewritten without it.
                    placed.insert(t);
                    for (w, _) in doc.ends_at(t) {
                        if let Some(w) = doc.wires.get(&w) {
                            note_net(w.net, &mut todo, &mut old_nets);
                        }
                    }
                    continue;
                }
                Start::Point(_) | Start::Route(_) => {}
            }
            let c = self.component(s);
            // A wire ending at a named point (one made before its point became one) goes too.
            for t in c.points.iter().chain(&c.named) {
                for (w, _) in doc.ends_at(*t) {
                    if let Some(w) = doc.wires.get(&w) {
                        note_net(w.net, &mut todo, &mut old_nets);
                    }
                }
            }
            placed.extend(c.points.iter().copied());
            placed.extend(c.named.iter().copied());
            seen_routes.extend(c.routes.iter().copied());
            comps.push(c);
        }
        // Every tie below goes by where things are drawn, never by an id (new each build).
        comps.sort_by_cached_key(|c| c.points.iter().map(|p| self.point_order(*p)).min());
        // 2. Each old net's wires, in order, and each old net's order where two tie: its first point's.
        let mut old: BTreeMap<NetId, Vec<(WireId, &Wire)>> = BTreeMap::new();
        let mut net_order: BTreeMap<NetId, Option<PointOrder>> = BTreeMap::new();
        for n in &old_nets {
            let mut ws: Vec<(WireId, &Wire)> = doc.wires_of_net(*n).filter_map(|w| doc.wires.get(&w).map(|x| (w, x))).collect();
            ws.sort_by_key(|(w, x)| (x.net_order, *w));
            net_order.insert(*n, ws.iter().flat_map(|(_, w)| w.ends).map(|p| self.point_order(p)).min());
            old.insert(*n, ws);
        }
        let by_net = |a: &NetId, b: &NetId| net_order.get(a).cmp(&net_order.get(b)).then(a.cmp(b));
        // 3. Which net each old net's id goes to: the one holding most of its points (so most of
        //    its wires once rewritten; ties: the one drawn first).
        // Indexed by point, so each net meets only the components and nets it shares points with
        // (a scan of every component and net per item would grow with the square of the nets).
        let mut comp_of: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
        for (i, c) in comps.iter().enumerate() {
            comp_of.extend(c.points.iter().map(|p| (*p, i)));
        }
        let mut nets_at: BTreeMap<ConnectionPointId, BTreeSet<NetId>> = BTreeMap::new();
        for (n, ws) in &old {
            for (_, w) in ws {
                for e in w.ends {
                    nets_at.entry(e).or_default().insert(*n);
                }
            }
        }
        let mut claims: BTreeMap<usize, Vec<(usize, NetId)>> = BTreeMap::new();
        for (n, ws) in &old {
            let points: BTreeSet<ConnectionPointId> = ws.iter().flat_map(|(_, w)| w.ends).collect();
            let mut shared: BTreeMap<usize, usize> = BTreeMap::new();
            for i in points.iter().filter_map(|p| comp_of.get(p)) {
                *shared.entry(*i).or_default() += 1;
            }
            let best = shared.into_iter().map(|(i, k)| (k, i)).filter(|(k, _)| *k > 1).max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
            if let Some((k, i)) = best {
                claims.entry(i).or_default().push((k, *n));
            }
        }
        let mut deletes: Vec<Op> = Vec::new();
        let mut modifies: Vec<Op> = Vec::new();
        let mut creates: Vec<Op> = Vec::new();
        let mut kept: BTreeSet<WireId> = BTreeSet::new();
        let moved = Moved::of(doc, &self.lifted, &self.added);
        // A deleted wire → the wire made along the same line, one end of which moved.
        let mut along: BTreeMap<WireId, WireId> = BTreeMap::new();
        // A deleted wire → the wire made in its place: its cable membership moves there.
        let mut replacements: BTreeMap<WireId, WireId> = BTreeMap::new();
        // The wires made at each point: those at the ends of a deleted wire may be the pieces of it.
        let mut made: BTreeMap<ConnectionPointId, Vec<(WireId, [ConnectionPointId; 2])>> = BTreeMap::new();
        // The old net ids a net keeps (step 3's keepers).
        let taken: BTreeSet<NetId> =
            claims.values().filter_map(|ks| ks.iter().max_by(|a, b| a.0.cmp(&b.0).then(by_net(&b.1, &a.1))).map(|(_, n)| *n)).collect();
        for (i, c) in comps.iter().enumerate() {
            let mut keepers = claims.remove(&i).unwrap_or_default();
            keepers.sort_by(|a, b| b.0.cmp(&a.0).then(by_net(&a.1, &b.1)));
            let keeper = keepers.first().map(|(_, n)| *n);
            // The old nets with a wire at one of this net's points, in drawing order.
            let mut near: Vec<NetId> =
                c.points.iter().filter_map(|p| nets_at.get(p)).flatten().copied().collect::<BTreeSet<_>>().into_iter().collect();
            near.sort_by(by_net);
            // The potential chosen for a line of this net while it had a free end: once the net carries a wire,
            // the wires take it (when none has one) and the lines no longer keep it.
            let all_handed = if c.points.len() >= 2 { self.hand_over(c, &mut modifies) } else { Vec::new() };
            let handed = all_handed.first().copied();
            if c.points.len() < 2 {
                continue;
            }
            let created_from = creates.len();
            let net = match keeper {
                Some(n) => n,
                None => self.fresh_net(),
            };
            let asked = self.asked.as_ref().filter(|(n, _)| keeper == Some(*n)).map(|(_, order)| order);
            let kept_order = keeper.filter(|n| asked.is_none() && old.get(n).is_some_and(|ws| ws.iter().any(|(_, w)| w.order_from.is_some())));
            // The net's own wires, where its lines meet what they met before the edit.
            // The wires that were beside those that join the points: they had a core of their own.
            let were_beside: BTreeSet<WireId> = near.iter().filter_map(|n| old.get(n)).flat_map(|ws| beside_the_tree(ws, &self.left)).collect();
            let as_was = keeper.and_then(|n| old.get(&n)).filter(|ws| {
                let same = || before.is_some_and(|b| b.same(&c.routes, &c.points, &c.named));
                asked.is_none() && kept_order.is_none() && near.len() == 1 && c.wired_by(ws, &were_beside) && same()
            });
            let walk = if as_was.is_some() { Walk::default() } else { Walk::of(doc, &c.routes, &|page, at| self.place(page, at)) };
            debug_assert!(as_was.is_some() || walk.wires.len() + 1 == c.points.len(), "the walk reaches every point of the net");
            let now = |t| if c.points.contains(&t) { Some(t) } else { moved.to(t).filter(|q| c.points.contains(q)) };
            let chosen = match (asked, kept_order) {
                (Some(Order::Chosen { first, pairs }), _) => Some(chosen_order(Some(*first), pairs, &walk.wires, now)),
                (None, Some(n)) => {
                    let run = Run::of(doc, n);
                    Some(chosen_order(run.first(), &run.pairs(), &walk.wires, now))
                }
                (Some(Order::Automatic), _) | (None, None) => None,
            };
            let is_chosen = chosen.is_some();
            let mut order = match as_was {
                Some(ws) => ws.iter().filter(|(id, _)| !were_beside.contains(id)).map(|(_, w)| w.ends).collect(),
                None => chosen.unwrap_or_else(|| walk.wires.clone()),
            };
            // 4. A wire for each of the order's pairs.
            let near_wires = || near.iter().filter_map(|n| old.get(n)).flatten();
            let pool: Vec<(WireId, &Wire)> = near_wires().filter(|(_, w)| c.inside(w)).map(|(id, w)| (*id, *w)).collect();
            let mut by_pair: BTreeMap<[ConnectionPointId; 2], (WireId, &Wire)> = BTreeMap::new();
            // A pair takes the wire whose core still runs there, or that is no core, before one a core came off; a core whose line leads
            // elsewhere now takes its wire along.
            let mut ranked: Vec<(u8, (WireId, &Wire))> = Vec::new();
            for (id, w) in &pool {
                match self.own_line(c, *id, w, false) {
                    OwnLine::Elsewhere => continue,
                    OwnLine::Gone => ranked.push((2, (*id, *w))),
                    _ if self.left.contains(id) => ranked.push((1, (*id, *w))),
                    OwnLine::Along | OwnLine::Unsaid => ranked.push((0, (*id, *w))),
                }
            }
            ranked.sort_by_key(|(rank, _)| *rank);
            for (_, (id, w)) in ranked {
                by_pair.entry(pair(w.ends)).or_insert((id, w));
            }
            if !is_chosen && as_was.is_none() {
                self.keep_screens(&mut order, &pool, &walk);
            }
            let wanted: BTreeSet<[ConnectionPointId; 2]> = order.iter().map(|w| pair(*w)).collect();
            // Dropped: the pool's wires no longer wanted, and old wires with one end here and the
            // other in another net now (a wire split across a device's mated points, a fuse): no
            // net keeps those, and the new wires here replace them.
            let joins = |id: &WireId, w: &Wire| wanted.contains(&pair(w.ends)) && by_pair.get(&pair(w.ends)).is_some_and(|(x, _)| x == id);
            let mut beside: Vec<(WireId, &Wire)> = Vec::new();
            let mut dropped: Vec<(WireId, &Wire)> = Vec::new();
            let loops = std::cell::OnceCell::new();
            for (id, w) in pool.iter().filter(|(id, w)| !joins(id, w)) {
                // A core of its own keeps the wire beside those that join the points.
                let may = were_beside.contains(id) || (!is_chosen && *loops.get_or_init(|| c.has_loop(doc)));
                if may && self.own_line(c, *id, w, true) == OwnLine::Along {
                    beside.push((*id, *w));
                } else {
                    dropped.push((*id, *w));
                }
            }
            dropped.extend(near_wires().filter(|(_, w)| !c.inside(w) && w.ends.iter().any(|e| c.points.contains(e))).map(|(id, w)| (*id, *w)));
            // The potential handed over goes to the net's new wires, else to its first.
            let new = order.iter().any(|w| !by_pair.contains_key(&pair(*w)));
            let to_first = handed.filter(|_| !new && pool.iter().all(|(_, w)| w.potential.is_none()));
            let mut places = Dropped::of(&dropped, &moved, &wanted);
            let earthed = std::cell::OnceCell::new();
            let is_earthed = || *earthed.get_or_init(|| joins_earth_and_return(doc, dropped.iter().chain(&pool).map(|(_, w)| *w)));
            // The return the net has had, and whether it has one: then a wire to a terminal of the earth is the earth's.
            let back_of = |w: &Wire| w.potential.filter(|_| kind_of(doc, w).is_some_and(PotentialKind::goes_back));
            let was_back = dropped.iter().chain(&pool).find_map(|(_, w)| back_of(w));
            let handed_back = all_handed.iter().any(|p| doc.settings.wiring.by_id(*p).and_then(|p| p.kind).is_some_and(PotentialKind::goes_back));
            for (k, ends) in order.iter().enumerate() {
                let net_order = u16::try_from(k + 1).unwrap_or(u16::MAX);
                if let Some((id, w)) = by_pair.get(&pair(*ends)) {
                    if !kept.insert(*id) {
                        continue;
                    }
                    let potential = w.potential.or(to_first.filter(|_| k == 0));
                    let order_from = is_chosen.then_some(if w.ends[0] == ends[0] { End::A } else { End::B });
                    let after = Wire { net, net_order, order_from, potential, ..(*w).clone() };
                    if after != **w {
                        modifies.push(Op::ModifyWire { id: *id, before: (*w).clone(), after });
                    }
                    continue;
                }
                let same = places.along(*ends);
                let replaced = same.or_else(|| places.near(*ends));
                let at = |i: usize| dropped.get(i).copied();
                // On an earthed return a wire takes nothing from one of the other side: the wire to the earth point is the earth's, and
                // none of the return's own becomes one.
                let beyond = if same.is_none() && (handed_back || was_back.is_some()) { earth_beyond(doc, *ends) } else { None };
                let suits = |w: &(WireId, &Wire)| !(is_earthed() || beyond.is_some()) || suits_side(doc, *ends, w.1);
                let template = replaced.and_then(at).filter(|w| same.is_some() || suits(w));
                let template = template.or_else(|| dropped.iter().chain(&pool).copied().find(suits)).map(|(_, w)| w);
                let conductor: ConductorId = self.ids.fresh();
                let mut wire = Wire::new(net, conductor, ends[0], ends[1]);
                wire.net_order = net_order;
                wire.order_from = is_chosen.then_some(End::A);
                if let Some(t) = template {
                    wire = t.values_onto(&wire);
                    // A wire split across two nets (a fuse, mated pins): its number stays with the
                    // half in the net that keeps the old net's id, else with the half at its end A;
                    // the other half gets its own, so no two nets share a number.
                    let keeps = net == t.net || (!taken.contains(&t.net) && c.points.contains(&t.ends[0]));
                    if !c.inside(t) && !keeps {
                        wire.number = None;
                    }
                }
                wire.potential = beyond.or(wire.potential);
                let id = self.fresh_wire();
                creates.push(Op::CreateWire { id, wire });
                if let Some((old_id, _)) = same.and_then(at) {
                    along.insert(old_id, id);
                }
                if let Some((old_id, _)) = replaced.and_then(at) {
                    replacements.entry(old_id).or_insert(id);
                }
                for e in ends {
                    made.entry(*e).or_default().push((id, *ends));
                }
            }
            let mut last = u16::try_from(order.len()).unwrap_or(u16::MAX);
            for (id, w) in beside {
                last = last.saturating_add(1);
                kept.insert(id);
                let after = Wire { net, net_order: last, order_from: None, ..w.clone() };
                if after != *w {
                    modifies.push(Op::ModifyWire { id, before: w.clone(), after });
                }
            }
            // A core whose line leads between two other points now, where another core's wire is or none is wanted, takes its own there.
            for (id, w) in &dropped {
                let lines: Vec<RouteId> = lines_of(doc, *id).filter(|l| c.routes.contains(l)).collect();
                let Some(ends) = lines.first().and_then(|l| only_ends(doc, *l)) else { continue };
                if along.contains_key(id) || pair(ends) == pair(w.ends) {
                    continue;
                }
                if wanted.contains(&pair(ends)) {
                    match by_pair.get(&pair(ends)) {
                        Some((x, _)) if doc.cables_of(*x).is_empty() => {
                            along.insert(*id, *x);
                            continue;
                        }
                        Some(_) => {}
                        // The wire just made there is this core's unless another's line moved there too.
                        None => {
                            let new = made.get(&ends[0]).into_iter().flatten().find(|(_, x)| pair(*x) == pair(ends)).map(|(n, _)| *n);
                            if new.is_none_or(|n| !along.values().any(|x| *x == n)) {
                                continue;
                            }
                        }
                    }
                }
                last = last.saturating_add(1);
                let mut wire = w.values_onto(&Wire::new(net, self.ids.fresh(), ends[0], ends[1]));
                (wire.net_order, wire.order_from) = (last, None);
                if w.net != net {
                    wire.number = None;
                }
                let new = self.fresh_wire();
                creates.push(Op::CreateWire { id: new, wire });
                along.insert(*id, new);
                for e in ends {
                    made.entry(e).or_default().push((new, ends));
                }
            }
            let new = creates.get_mut(created_from..).unwrap_or_default();
            let carried = pool.iter().any(|(_, w)| w.potential.is_some())
                || new.iter().any(|op| matches!(op, Op::CreateWire { wire, .. } if wire.potential.is_some()));
            if let Some(p) = handed.filter(|_| !carried) {
                for op in new.iter_mut() {
                    if let Op::CreateWire { wire, .. } = op {
                        wire.potential = Some(p);
                    }
                }
            }
            self.hand_to_sides(c, &all_handed, was_back, &pool, new);
        }
        // 5. Every other wire of the nets touched goes; a cable member's place in its cable goes to
        //    the wire made in its place, else it stays unplaced or goes (`Core::off_line`).
        let made_between: BTreeMap<WireId, [ConnectionPointId; 2]> = made.values().flatten().copied().collect();
        let mut moved_in: BTreeSet<(crate::naming::id::CableId, WireId)> = BTreeSet::new();
        // Per cable: (index, member, where it goes), applied together so indices stay right.
        let mut per_cable: BTreeMap<crate::naming::id::CableId, Vec<(usize, Core, Option<CorePosition>)>> = BTreeMap::new();
        for ws in old.values() {
            for (id, w) in ws {
                if kept.contains(id) {
                    // The wire stays, drawn by another line: the core of a line that is gone goes to the one made of it, or comes off.
                    for cable in doc.cables_of(*id) {
                        let Some(c) = doc.cables.get(&cable) else { continue };
                        let on = |m: &Core| m.wire() == Some(*id) && m.line.is_some_and(|l| !doc.routes.contains_key(&l));
                        let Some((index, m)) = c.cores.iter().enumerate().find(|(_, m)| on(m)) else { continue };
                        let line = m.line.and_then(|l| self.line_for(w.ends, l));
                        per_cable.entry(cable).or_default().push((index, Core { line, ..m.clone() }, line.map(|_| m.position)));
                    }
                    continue;
                }
                for cable in doc.cables_of(*id) {
                    let Some(c) = doc.cables.get(&cable) else { continue };
                    let Some(index) = c.place_of(|m| m.wire() == Some(*id)) else { continue };
                    let Some(mut member) = c.cores.get(index).cloned() else { continue };
                    let free = |l: &RouteId| doc.routes.get(l).is_some_and(|x| x.ends.contains(&RouteEnd::Free));
                    let own_loose = member.line.filter(free);
                    // A core stays with its own line: on the wire made along it, or on the line while an end is free. A
                    // split wire's core goes to the piece the cable's slash crosses, else to the
                    // wire made in its place.
                    let mut pieces = w.ends.iter().filter_map(|e| made.get(e)).flatten();
                    let crossed = pieces
                        .find(|(new, ends)| !moved_in.contains(&(cable, *new)) && self.slash_crosses(cable, member.id, *ends))
                        .map(|(new, _)| *new);
                    let on_line = match moved.fate(w.ends) {
                        _ if own_loose.is_some() => own_loose.map(|r| line_position(doc, r)),
                        Some(Fate::Loose(r)) if member.line.is_none_or(|l| l == r) => Some(line_position(doc, r)),
                        _ => None,
                    };
                    let position = match along.get(id).or(crossed.as_ref()).or(replacements.get(id)) {
                        _ if on_line.is_some() => on_line,
                        Some(new) if moved_in.insert((cable, *new)) => Some(CorePosition::Wire(*new)),
                        Some(_) => None,
                        // No wire in its place: the core stays on the line that carried it, now loose.
                        None => self.loose_line_of(*id, w.ends),
                    };
                    // Its line goes with it; one that is gone, with none made of it, leaves the core on no line.
                    let ends_of = |w: WireId| made_between.get(&w).copied().or_else(|| doc.wires.get(&w).map(|x| x.ends));
                    let position = match (member.line, position) {
                        (Some(line), Some(CorePosition::Wire(new))) => {
                            member.line = ends_of(new).and_then(|ends| self.line_for(ends, line));
                            position.filter(|_| member.line.is_some() || doc.routes.contains_key(&line))
                        }
                        (Some(line), Some(CorePosition::Route { route, .. })) => position.filter(|_| route == line || doc.routes.contains_key(&line)),
                        // Its line still leads to a point both ways: a wire of its own follows.
                        (Some(line), None) if doc.routes.contains_key(&line) => Some(line_position(doc, line)),
                        (_, position) => position,
                    };
                    per_cable.entry(cable).or_default().push((index, member, position));
                }
                deletes.push(Op::DeleteWire { id: *id, wire: (*w).clone() });
            }
        }
        let mut members: Vec<Op> = Vec::new();
        for (cable, mut changes) in per_cable {
            let Some(c) = doc.cables.get(&cable) else { continue };
            let mut list = c.cores.clone();
            changes.sort_by_key(|(i, _, _)| *i);
            for (index, _, _) in changes.iter().rev() {
                list.remove(*index);
            }
            for (index, m, to) in changes {
                let member = match to {
                    Some(to) if list.iter().any(|x| x.position == to) => continue,
                    Some(to) => {
                        let line = m.line;
                        m.placed(to, line)
                    }
                    None => match m.off_line(&list) {
                        Some(k) => k,
                        None => continue,
                    },
                };
                let at = index.min(list.len());
                list.insert(at, member);
            }
            members.extend(Op::modify_cable(cable, c, Cable { cores: list, ..c.clone() }));
        }
        let mut out = modifies;
        out.extend(creates);
        out.extend(members);
        out.extend(deletes);
        out
    }

    /// Whether a slash of `cable` that shows `core` crosses the route running
    /// straight between points `ends` (one route from one to the other, on the slash's page).
    fn slash_crosses(&self, cable: crate::naming::id::CableId, core: crate::naming::id::CoreId, ends: [ConnectionPointId; 2]) -> bool {
        let doc = self.doc;
        let [a, b] = ends;
        let Some(route) = doc
            .routes_at(a)
            .filter_map(|r| doc.routes.get(&r))
            .find(|r| r.ends.contains(&RouteEnd::Point(a)) && r.ends.contains(&RouteEnd::Point(b)))
        else {
            return false;
        };
        let path: Vec<(Pt, Pt)> = route.points.windows(2).map(|w| (w[0], w[1])).collect();
        doc.representations_of(crate::Subject::Cable(cable))
            .filter(|(_, r)| r.page == route.page && r.form.slash().is_some_and(|s| s.contains(&core)))
            .flat_map(|(_, r)| r.items.iter())
            .any(|i| {
                let segs: Vec<(Pt, Pt)> = match doc.items.get(i).map(|x| &x.kind) {
                    Some(crate::ItemKind::Primitive(crate::Primitive::Line { a, b })) => vec![(*a, *b)],
                    Some(crate::ItemKind::Primitive(crate::Primitive::Polyline { vertices, .. })) => {
                        vertices.windows(2).map(|w| (w[0], w[1])).collect()
                    }
                    _ => Vec::new(),
                };
                segs.iter().any(|s| path.iter().any(|p| segments_meet(*s, *p)))
            })
    }

    /// The loose line that carried a wire between `ends` (its route now has a free end): one still
    /// landed at an end, else one that `ops` moved off them. Where a core on it now sits.
    fn loose_line_of(&self, gone: WireId, ends: [ConnectionPointId; 2]) -> Option<CorePosition> {
        let doc = self.doc;
        let r = loose_route_at(doc, ends).map(|(r, _)| r).or_else(|| {
            self.lifted
                .iter()
                .find(|(r, before)| before.iter().any(|e| e.point().is_some_and(|t| ends.contains(&t))) && doc.routes.contains_key(r))
                .map(|(r, _)| *r)
        })?;
        match core_position(doc, r) {
            p @ CorePosition::Route { .. } => Some(p),
            // The wire this pass deletes still shows here (a renamed continuation broke it).
            CorePosition::Wire(w) if w == gone => match line_position(doc, r) {
                p @ CorePosition::Route { .. } => Some(p),
                CorePosition::Wire(_) | CorePosition::Unplaced => None,
            },
            CorePosition::Wire(_) | CorePosition::Unplaced => None,
        }
    }

    fn device(&self, t: ConnectionPointId) -> Option<crate::naming::id::DeviceId> {
        self.doc.connection_points.get(&t).and_then(|x| x.device())
    }

    /// Each cable core of `pool` that runs between its cable's own ends ([`screens`]) stays in `order`, in the place of a
    /// wire the walk gives one of its points.
    fn keep_screens(&self, order: &mut [[ConnectionPointId; 2]], pool: &[(WireId, &Wire)], walk: &Walk) {
        let doc = self.doc;
        let walked_as: BTreeSet<[ConnectionPointId; 2]> = order.iter().map(|w| pair(*w)).collect();
        let mut ways: BTreeMap<CableId, FarDevices> = BTreeMap::new();
        let mut kept: BTreeSet<[ConnectionPointId; 2]> = BTreeSet::new();
        let mut missing: Vec<[ConnectionPointId; 2]> = Vec::new();
        for (id, w) in pool {
            for k in doc.cables_of(*id) {
                let Some(c) = doc.cables.get(&k) else { continue };
                let Some(m) = c.cores.iter().find(|m| m.wire() == Some(*id)) else { continue };
                let far = ways.entry(k).or_insert_with(|| FarDevices::of(doc, c));
                if far.on_its_way(doc, m, w.ends) && kept.insert(pair(w.ends)) && !walked_as.contains(&pair(w.ends)) {
                    if walk.together(w.ends[0], w.ends[1]) {
                        missing.push(w.ends);
                    } else {
                        kept.remove(&pair(w.ends));
                    }
                }
            }
        }
        if missing.is_empty() {
            return;
        }
        let mut tree = Tree::default();
        for w in order.iter().filter(|w| kept.contains(&pair(**w))) {
            tree.join(*w);
        }
        missing.retain(|w| tree.join(*w));
        // Of the walk's other wires, the only one of a point a core comes from gives way first.
        let mut at: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
        for t in order.iter().flatten() {
            *at.entry(*t).or_default() += 1;
        }
        let from: BTreeSet<ConnectionPointId> = missing.iter().flatten().copied().filter(|t| at.get(t) == Some(&1)).collect();
        let mut rest: Vec<usize> = (0..order.len()).filter(|i| order.get(*i).is_some_and(|w| !kept.contains(&pair(*w)))).collect();
        rest.sort_by_key(|i| order.get(*i).is_some_and(|w| w.iter().any(|t| from.contains(t))));
        let mut free: BTreeSet<usize> = rest.into_iter().filter(|i| order.get(*i).is_some_and(|w| !tree.join(*w))).collect();
        let mut near: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
        for i in &free {
            near.extend(order.get(*i).into_iter().flatten().filter(|t| from.contains(t)).map(|t| (*t, *i)));
        }
        for ends in missing {
            // In the place of the wire at one of its own points where there is one.
            let own = ends.iter().filter_map(|t| near.get(t)).copied().find(|i| free.contains(i));
            let Some(i) = own.or(free.first().copied()) else { return };
            free.remove(&i);
            if let Some(w) = order.get_mut(i) {
                *w = if w[0] == ends[1] || w[1] == ends[0] { [ends[1], ends[0]] } else { ends };
            }
        }
    }

    /// The ends `core`, on `wire`, has by the cable's other cores ([`screens`]), when they are not those of the wire.
    fn own_ends(&self, far: &FarDevices, core: &Core, wire: &Wire) -> Option<[ConnectionPointId; 2]> {
        let doc = self.doc;
        let one = [0, 1].into_iter().find_map(|i| {
            let (here, there) = (wire.ends[i], wire.ends[1 - i]);
            let own = self.device(here)?;
            let to = doc.routes_at(here).find_map(|line| {
                let end = doc.routes.get(&line)?.ends.iter().position(|e| *e == RouteEnd::Point(here))?;
                let led_to = reached_through(doc, line, 1 - end);
                // The line the wire runs along.
                led_to.contains(&there).then_some(())?;
                let of_its_own = led_to.into_iter().filter(|t| *t != here && self.device(*t).is_some_and(|d| far.goes(doc, core, own, d)));
                of_its_own.min_by_key(|t| (doc.ends_at(*t).len() >= accepts(doc, *t), self.point_order(*t)))
            })?;
            let mut ends = wire.ends;
            ends[1 - i] = to;
            Some(ends)
        });
        // On a line drawn past several joints the wire found may have neither of the cable's two ends.
        one.or_else(|| {
            let [a, b] = wire.ends;
            let line = doc.routes_at(a).chain(doc.routes_at(b)).find(|r| wire_of_route(doc, *r) == core.wire())?;
            self.two_of(far, core, &points_of_line(doc, line))
        })
    }

    /// The two of `points` on devices the cable's other cores go between.
    fn two_of(&self, far: &FarDevices, core: &Core, points: &BTreeSet<ConnectionPointId>) -> Option<[ConnectionPointId; 2]> {
        let nearest = |d: DeviceId| points.iter().copied().filter(|t| self.device(*t) == Some(d)).min_by_key(|t| self.point_order(*t));
        let ways = if core.is_drain() { &far.all } else { &far.fixed };
        ways.keys().filter(|[a, b]| a < b).filter_map(|w| Some([nearest(w[0])?, nearest(w[1])?])).min_by_key(|w| w.map(|t| self.point_order(t)))
    }
}

/// The ops clearing every `protected_by` that names a device, or a strip's terminal, that `ops` deleted, on `doc` as `ops`
/// left it: the same transaction, so one undo brings them back. A terminal moved to another strip is followed there. Nothing
/// unless `ops` delete a device or take a terminal off a strip.
pub(crate) fn unprotect(doc: &Document, ops: &[Op]) -> Vec<Op> {
    use crate::objects::wire::{FuseOf, ProtectedBy};
    let gone: BTreeSet<crate::naming::id::DeviceId> = ops
        .iter()
        .filter_map(|o| if let Op::DeleteDevice { id, .. } = o { Some(*id) } else { None })
        .filter(|d| !doc.devices.contains_key(d))
        .collect();
    let terminals = |d: &crate::Device| -> BTreeSet<crate::naming::id::StripItemId> {
        if let crate::DeviceType::TerminalStrip(s) = &d.device_type { s.blocks().map(|(id, _)| id).collect() } else { BTreeSet::new() }
    };
    let mut off: BTreeSet<crate::naming::id::StripItemId> = BTreeSet::new();
    for o in ops {
        if let Op::ModifyDevice { before, after, .. } = o {
            off.extend(terminals(before).difference(&terminals(after)));
        }
    }
    if gone.is_empty() && off.is_empty() {
        return Vec::new();
    }
    // Where each terminal taken off a strip is now.
    let now: BTreeMap<crate::naming::id::StripItemId, crate::naming::id::DeviceId> = if off.is_empty() {
        BTreeMap::new()
    } else {
        doc.devices.iter().flat_map(|(c, d)| terminals(d).into_iter().map(|id| (id, *c))).filter(|(id, _)| off.contains(id)).collect()
    };
    let after = |p: Option<ProtectedBy>| {
        let p = p?;
        match p.fuse {
            Some(FuseOf::Terminal(id)) if off.contains(&id) => now.get(&id).map(|device| ProtectedBy { device: *device, ..p }),
            _ => (!gone.contains(&p.device)).then_some(p),
        }
    };
    let mut out = Vec::new();
    for (id, w) in &doc.wires {
        if after(w.protected_by) != w.protected_by {
            out.push(Op::ModifyWire { id: *id, before: w.clone(), after: Wire { protected_by: after(w.protected_by), ..w.clone() } });
        }
    }
    for (id, c) in &doc.cables {
        if after(c.protected_by) != c.protected_by {
            out.extend(Op::modify_cable(*id, c, Cable { protected_by: after(c.protected_by), ..c.clone() }));
        }
    }
    out
}

/// The symbol links that lost a symbol in `ops` (unlinked, or now another device's): each device's groups without it,
/// a group left with one symbol gone ([`crate::objects::symbol_link`]). One `ModifyDevice` per device that changes.
pub(crate) fn unlinked_symbols(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let touched: BTreeSet<crate::naming::id::RepresentationId> = ops
        .iter()
        .filter_map(|o| match o {
            Op::UnlinkRepresentation { id, .. } | Op::ModifyRepresentation { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    if touched.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (id, d) in doc.devices.iter().filter(|(_, d)| !d.symbol_links.is_empty()) {
        let gone = |r: crate::naming::id::RepresentationId| {
            touched.contains(&r) && doc.representations.get(&r).is_none_or(|x| x.subject != crate::Subject::Device(*id))
        };
        if !d.symbol_links.iter().flat_map(|l| &l.symbols).any(|r| gone(*r)) {
            continue;
        }
        let after = crate::Device { symbol_links: crate::objects::symbol_link::without(&d.symbol_links, gone), ..d.clone() };
        out.push(Op::ModifyDevice { id: *id, before: d.clone(), after });
    }
    out
}

#[cfg(test)]
mod screen_tests {
    use super::*;
    use crate::objects::route::Route;
    use crate::{Aid, ConnectionPoint, ConnectionPointOwner};

    /// On nets drawn at random, with T's, loops and names, a line is part of the screen its two ways lead to when each
    /// line is walked on its own.
    #[test]
    fn a_line_s_screen_is_the_one_its_two_ways_lead_to() {
        let mut found = 0;
        for seed in 1..400_u64 {
            let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut pick = |n: u64| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state % n
            };
            let mut doc = Document::default();
            // Points 1 to 6 are on devices; 101 to 104 belong to two pairs of arrows.
            for (aid, name) in [(1, "A"), (2, "A"), (3, "B"), (4, "B")] {
                let id = crate::naming::id::AidId(aid);
                Op::CreateAid { id, aid: Aid::Continuation { name: Some(name.parse().unwrap()), caption: None, direction: None, link: None } }
                    .apply(&mut doc)
                    .unwrap();
                let point = ConnectionPoint {
                    owner: ConnectionPointOwner::Aid(id),
                    label: None,
                    key: None,
                    accepts: Default::default(),
                    protective_earth: false,
                    role: None,
                    polarity: None,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                };
                Op::AddConnectionPoint { id: ConnectionPointId(100 + aid), connection_point: point }.apply(&mut doc).unwrap();
            }
            let lines = 2 + pick(9);
            for i in 0..lines {
                let mut end = || match pick(8) {
                    0..=2 => RouteEnd::Point(ConnectionPointId(1 + u128::from(pick(6)))),
                    3 => RouteEnd::Point(ConnectionPointId(101 + u128::from(pick(4)))),
                    4..=6 if i > 0 => RouteEnd::On { route: RouteId(1 + u128::from(pick(i))), at: Pt::new(0.0, 0.0) },
                    _ => RouteEnd::Free,
                };
                let ends = [end(), end()];
                let route = Route::new(crate::naming::id::PageId(1), vec![Pt::new(0.0, 0.0), Pt::new(1.0, 0.0)], ends);
                Op::AddRoute { id: RouteId(u128::from(i) + 1), route }.apply(&mut doc).unwrap();
            }
            let mut drains = Vec::new();
            for i in 0..3_u16 {
                let from = pick(6);
                let ends = [from, (from + 1 + pick(5)) % 6].map(|t| ConnectionPointId(1 + u128::from(t)));
                let id = WireId(u128::from(i) + 1);
                let mut wire = Wire::new(NetId(1), ConductorId(u128::from(i) + 1), ends[0], ends[1]);
                wire.net_order = i + 1;
                Op::CreateWire { id, wire }.apply(&mut doc).unwrap();
                drains.push(id);
            }
            let screens = Screens::of_net(&doc, &drains);
            for r in doc.routes.keys() {
                let (a, b) = (reached_through(&doc, *r, 0), reached_through(&doc, *r, 1));
                let along = |w: &&WireId| {
                    let [p, q] = doc.wires[*w].ends;
                    (a.contains(&p) && b.contains(&q)) || (a.contains(&q) && b.contains(&p))
                };
                let want = drains.iter().find(along).copied();
                assert_eq!(screens.of(*r), want, "seed {seed}, line {r}: {:?}", doc.routes);
                found += usize::from(want.is_some());
            }
        }
        assert!(found > 100, "the nets drawn hold {found} lines of screens");
    }

    /// Finding each line's screen on a net takes a fixed number of looks for each line, not one for each screen on it.
    /// The net is a rail every terminal lands on at a T, and each fifth terminal's line is a screen to the one before.
    #[test]
    fn finding_the_screens_takes_a_fixed_number_of_looks_for_each_line() {
        let looks = |terminals: u16| {
            let mut doc = Document::default();
            let mut drains = Vec::new();
            for i in 0..u128::from(terminals) {
                let tee = RouteEnd::On { route: RouteId(i), at: Pt::new(0.0, 0.0) };
                let ends = [RouteEnd::Point(ConnectionPointId(i + 1)), if i == 0 { RouteEnd::Free } else { tee }];
                let route = Route::new(crate::naming::id::PageId(1), vec![Pt::new(0.0, 0.0), Pt::new(1.0, 0.0)], ends);
                Op::AddRoute { id: RouteId(i + 1), route }.apply(&mut doc).unwrap();
                if i % 5 == 4 {
                    let mut wire = Wire::new(NetId(1), ConductorId(i + 1), ConnectionPointId(i), ConnectionPointId(i + 1));
                    wire.net_order = i as u16;
                    Op::CreateWire { id: WireId(i + 1), wire }.apply(&mut doc).unwrap();
                    drains.push(WireId(i + 1));
                }
            }
            let before = nets_walked();
            let screens = Screens::of_net(&doc, &drains);
            let lines = doc.routes.keys().filter(|r| screens.of(**r).is_some()).count();
            assert!(lines >= drains.len(), "{lines} lines of {} screens", drains.len());
            nets_walked() - before
        };
        let (few, many) = (looks(100), looks(400));
        assert!(few > 0 && many <= few * 5, "{few} looks for 100 lines, {many} for 400");
    }
}
