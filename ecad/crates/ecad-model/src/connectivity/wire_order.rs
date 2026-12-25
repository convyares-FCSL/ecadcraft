//! A net's wire order: which pairs of its connection points the wires join, in order.
//!
//! # Semantics
//! - A net with points P1…Pn has n−1 wires, each between two connection points, in a stored order
//!   (`net_order` 1, 2, …). [`Order`] holds that list for one net and the points on it, in the
//!   order they joined.
//! - **Proposal: drawing order.** Each new point becomes the next wire, from the point its route
//!   comes from ([`Join::From`]); a route landing on the middle of a route joins from the **nearer
//!   end** of the wire that route carries ([`Join::OnWire`]); a point that joins with no route to
//!   follow ([`Join::Next`]) continues the chain from the last point added. A point takes at most
//!   as many wires as it accepts (2 normally, more on PE bars and earth studs), so the order chains
//!   by default and fans out (a star) only at points that accept more than two.
//! - **When the point is full** (predictable: never a point the person did not draw at).
//!   A T: the nearer end of the hit wire; if it is full, the far end of that wire; if
//!   both are full, the nearer end takes it anyway. A route from a point: that point, full or not.
//!   A point taking more wires than it accepts is an error the over-count check reports, so the
//!   person fixes it where they can see it ([`Order::over`]).
//! - **A point that leaves** is cut out: its neighbours in the order are joined to each other in
//!   order (a chain A–X–B becomes A–B), in the place of its first wire.
//! - Every operation costs time in proportion to the one net's wires, never the project's.
//!
//! - **The rewrite** ([`rewrite`]): after an edit, the nets whose set of points changed get their
//!   wires rewritten in the same transaction. A line that had a free end hands the potential chosen for it to the
//!   wires of the net it joins (when none carries one) and keeps it no longer. A wire net is the connection points joined by routes
//!   (strip jumpers and a device's own bridges join nets but never carry a wire). Nets whose points
//!   did not change keep their wires untouched, even when their routes are redrawn.
//!
//! - **The screens** ([`screens`]): the one pairing that follows a cable and not the drawing alone. A cable's drain core
//!   that lands on another line runs between the cable's own two ends.
//!
//! This module excludes where routes are drawn (the planners) and the over-count check's message.

use std::collections::{BTreeMap, BTreeSet};

use crate::document::op::Op;
use crate::geometry::geom::Pt;
use crate::naming::id::{ConductorId, ConnectionPointId, IdAllocator, NetId, RouteId, WireId};
use crate::objects::route::RouteEnd;
use crate::{Cable, Core, CorePosition, Document, Wire};

/// How a new point joins its net.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// Its route starts at this point of the net.
    From(ConnectionPointId),
    /// Its route lands on the middle of a route carrying the wire `wire`; `near` is the wire's end
    /// nearer to where it lands.
    OnWire { wire: [ConnectionPointId; 2], near: ConnectionPointId },
    /// No route to follow: the chain continues from the last point added.
    Next,
}

/// One net's points, in the order they joined, and its wires, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Order {
    points: Vec<ConnectionPointId>,
    wires: Vec<[ConnectionPointId; 2]>,
}

impl Order {
    /// An order from stored wires (in `net_order`): the points in the order they first appear.
    pub(crate) fn from_wires(wires: Vec<[ConnectionPointId; 2]>) -> Self {
        let mut points: Vec<ConnectionPointId> = Vec::new();
        for w in &wires {
            for t in w {
                if !points.contains(t) {
                    points.push(*t);
                }
            }
        }
        Order { points, wires }
    }

    /// The wires, in order: index 0 is `net_order` 1.
    pub fn wires(&self) -> &[[ConnectionPointId; 2]] {
        &self.wires
    }

    /// The points on the net, in the order they joined.
    pub fn points(&self) -> &[ConnectionPointId] {
        &self.points
    }

    /// How many wires end at `t`.
    pub fn count(&self, t: ConnectionPointId) -> usize {
        self.wires.iter().map(|w| w.iter().filter(|x| **x == t).count()).sum()
    }

    /// Whether `t` is on the net.
    pub fn has(&self, t: ConnectionPointId) -> bool {
        self.points.contains(&t)
    }

    /// Add point `p` by the drawing-order rule (see the module docs). A point already on the net
    /// changes nothing.
    pub fn add(&mut self, p: ConnectionPointId, join: Join, accepts: &impl Fn(ConnectionPointId) -> usize) {
        if self.has(p) {
            return;
        }
        let Some(&last) = self.points.last() else {
            self.points.push(p);
            return;
        };
        let room = |t: ConnectionPointId| self.has(t) && self.count(t) < accepts(t).max(1);
        let on_net = |t: ConnectionPointId| self.has(t).then_some(t);
        let start = match join {
            Join::From(q) => on_net(q),
            Join::OnWire { wire, near } => {
                let far = if wire[0] == near { wire[1] } else { wire[0] };
                if room(near) || !room(far) { on_net(near).or_else(|| on_net(far)) } else { Some(far) }
            }
            Join::Next => Some(last),
        }
        .unwrap_or(last);
        self.points.push(p);
        self.wires.push([start, p]);
    }

    /// Cut point `x` out: its neighbours are joined to each other, in order, in the place of its
    /// first wire. A point not on the net changes nothing.
    pub fn cut(&mut self, x: ConnectionPointId) {
        if !self.has(x) {
            return;
        }
        self.points.retain(|t| *t != x);
        let first = self.wires.iter().position(|w| w.contains(&x));
        let mut neighbours: Vec<ConnectionPointId> = Vec::new();
        for w in self.wires.iter().filter(|w| w.contains(&x)) {
            for t in w {
                if *t != x && !neighbours.contains(t) {
                    neighbours.push(*t);
                }
            }
        }
        self.wires.retain(|w| !w.contains(&x));
        let Some(at) = first else { return };
        let joined: Vec<[ConnectionPointId; 2]> = neighbours.windows(2).filter_map(|p| Some([*p.first()?, *p.get(1)?])).collect();
        let at = at.min(self.wires.len());
        self.wires.splice(at..at, joined);
    }

    /// Point `x` becomes `p`, in every place it has: the end of a line moved from one to the other. `p` on the net
    /// already, or `x` not on it, changes nothing.
    fn swap(&mut self, x: ConnectionPointId, p: ConnectionPointId) {
        if self.has(p) {
            return;
        }
        for t in self.points.iter_mut().chain(self.wires.iter_mut().flatten()).filter(|t| **t == x) {
            *t = p;
        }
    }

    /// Insert point `p` into wire `a`–`b`: it becomes `a`–`p` and `p`–`b`, in its place (the
    /// reverse of [`Order::cut`]: a terminal placed on a wire's line splits that wire). Returns
    /// whether there was such a wire; a point already on the net changes nothing.
    pub fn insert(&mut self, p: ConnectionPointId, a: ConnectionPointId, b: ConnectionPointId) -> bool {
        if self.has(p) {
            return false;
        }
        let Some(at) = self.wires.iter().position(|w| *w == [a, b] || *w == [b, a]) else { return false };
        let [x, y] = self.wires.get(at).copied().unwrap_or([a, b]);
        self.wires.splice(at..=at, [[x, p], [p, y]]);
        self.points.push(p);
        true
    }

    /// The points that take more wires than they accept: `(point, wires, accepted)`.
    pub fn over(&self, accepts: &impl Fn(ConnectionPointId) -> usize) -> Vec<(ConnectionPointId, usize, usize)> {
        self.points.iter().filter(|t| self.count(**t) > accepts(**t)).map(|t| (*t, self.count(*t), accepts(*t))).collect()
    }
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
/// - The kept net's order stays, points that left are cut out ([`Order::cut`]), other old nets
///   joining it follow in their order, and new points join by the drawing-order rule. The end of a line moved to a new
///   point takes the old point's place in the order.
/// - A line whose end moved keeps its wire: the wire it carried, with its values and its core in a cable, is the one
///   that runs along it now. While the end is free, the core stays on the line.
/// - The same commands give the same wires: where the drawing leaves a choice (a new net with no
///   drawn route starting at a point, the points still to join, a point's routes, two old nets
///   alike), it goes by where things are drawn (page in book order, then top to bottom, then left
///   to right) and then by point key and label, never by an id, which is new each build.
/// - A pair already joined by a wire keeps that wire (its values, number and conductor id); a new
///   pair takes the values of a wire it replaces, else of a wire of its net. Wires of pairs no
///   longer wanted are deleted.
///
/// The cost grows with the nets touched, never with the project.
pub fn rewrite(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let mut seeds = Seeds::default();
    for op in ops {
        match op {
            Op::AddRoute { id, route } | Op::RemoveRoute { id, route } => seeds.route(doc, *id, route),
            Op::ModifyRoute { id, before, after } => {
                seeds.route(doc, *id, before);
                seeds.route(doc, *id, after);
            }
            Op::RemoveConnectionPoint { id, .. } => {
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
            _ => {}
        }
    }
    if seeds.points.is_empty() && seeds.routes.is_empty() {
        return Vec::new();
    }
    Rewrite::new(doc, ops).run(&seeds)
}

/// A loose route (one with a free end) that has landed at one of `ends`, with the point it landed
/// at: the line that carried a wire whose other end came away.
fn loose_route_at(doc: &Document, ends: [ConnectionPointId; 2]) -> Option<(RouteId, ConnectionPointId)> {
    // A line ending at a named point is loose too once the wire through it went.
    let open = |e: &RouteEnd| *e == RouteEnd::Free || e.point().is_some_and(|t| doc.named_points(t).is_some());
    ends.into_iter().find_map(|e| doc.routes_at(e).find(|r| doc.routes.get(r).is_some_and(|x| x.ends.iter().any(open))).map(|r| (r, e)))
}

/// The wire route `r` carries, once the rewrite has run: the wire between its two connection
/// points when it runs from one to the other, else the first wire in net order that leaves a
/// device point the route lands on and ends on a device point reached through the route's other
/// end (across continuations with the same name, cable references and T-joins). A route that lands on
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
    if let [RouteEnd::Point(a), RouteEnd::Point(b)] = route.ends
        && let Some(w) = doc.ends_at(a).into_iter().map(|(w, _)| w).find(|w| doc.wires.get(w).is_some_and(|x| x.ends.contains(&b)))
    {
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
        return best.map(|(_, w)| w);
    }
    for (i, end) in route.ends.iter().enumerate() {
        let Some(a) = device(end) else { continue };
        let far = reached_through(doc, r, 1 - i);
        for (w, _) in doc.ends_at(a) {
            let Some(x) = doc.wires.get(&w) else { continue };
            let other = if x.ends[0] == a { x.ends[1] } else { x.ends[0] };
            if far.contains(&other) && best.is_none_or(|b| (x.net_order, w) < b) {
                best = Some((x.net_order, w));
            }
        }
    }
    best.map(|(_, w)| w)
}

/// The device points reached from end `end` (0 or 1) of route `r`, walking away from the route:
/// along the routes met there, across continuations with the same name and cable references, and
/// through T-joins (also the T-joins on `r` itself). A device point ends the walk.
fn reached_through(doc: &Document, r: RouteId, end: usize) -> BTreeSet<ConnectionPointId> {
    let mut found = BTreeSet::new();
    let mut seen: BTreeSet<RouteId> = BTreeSet::from([r]);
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
/// once both ends have landed, else on the route with the one end that has landed.
/// [`CorePosition::Unplaced`] when the route is gone.
pub fn core_position(doc: &Document, r: RouteId) -> CorePosition {
    if !doc.routes.contains_key(&r) {
        return CorePosition::Unplaced;
    }
    if let Some(w) = wire_of_route(doc, r) {
        return CorePosition::Wire(w);
    }
    line_position(doc, r)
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
            let member = if to == CorePosition::Unplaced {
                match m.off_line(&members) {
                    Some(k) => k,
                    None => continue,
                }
            } else if members.iter().any(|x| x.position == to) {
                continue;
            } else {
                Core { position: to, ..m }
            };
            let at = index.min(members.len());
            members.insert(at, member);
        }
        out.extend(Op::modify_cable(cable, c, Cable { cores: members, ..c.clone() }));
    }
    out
}

/// The screens pass, run in the same transaction after [`cores`]: a cable's drain core whose line lands on another
/// line (a T, also beyond an arrow) runs between the cable's own two ends. Its wire keeps the end its line lands on and
/// takes, for the other, a point the T leads to on a device the cable's other cores go to from there. `ops` are the
/// transaction's, those of the earlier passes included.
///
/// # Semantics
/// - Only drain cores of the cables `ops` make or change: any other wire at a T stays as [`rewrite`] paired it, and so
///   does a net whose order a person fixed.
/// - Nothing changes when the other end is on such a device already, when none of the points the T leads to is, or when
///   the new pair would close a loop and leave a point with no wire.
/// - The new wire has the values of the one it replaces, and its place in the net's order and in the cable.
pub(crate) fn screens(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let cables: BTreeSet<crate::naming::id::CableId> = ops
        .iter()
        .filter_map(|op| match op {
            Op::CreateCable { id, .. } | Op::ModifyCable { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let mut drains: Vec<(crate::naming::id::CableId, WireId)> = cables
        .into_iter()
        .filter_map(|k| Some((k, doc.cables.get(&k)?)))
        .flat_map(|(k, c)| c.cores.iter().filter(|m| m.is_drain()).filter_map(move |m| Some((k, m.wire()?))))
        .collect();
    if drains.is_empty() {
        return Vec::new();
    }
    let mut pass = Rewrite::new(doc, ops);
    drains.sort_by_cached_key(|(_, w)| doc.wires.get(w).map(|x| x.ends.map(|t| pass.point_order(t))));
    // One screen a net at a time, each worked out from the wires as they stand: the caller runs the pass again until
    // it changes nothing.
    let mut nets: BTreeSet<NetId> = BTreeSet::new();
    let mut out = Vec::new();
    for (cable, w) in drains {
        let Some(wire) = doc.wires.get(&w).filter(|x| !x.order_fixed && !nets.contains(&x.net)) else { continue };
        let Some(ends) = pass.own_ends(cable, w, wire) else { continue };
        nets.insert(wire.net);
        let mut new = Wire::new(wire.net, pass.ids.fresh(), ends[0], ends[1]);
        new.net_order = wire.net_order;
        let id = pass.fresh_wire();
        out.push(Op::CreateWire { id, wire: wire.values_onto(&new) });
        for k in doc.cables_of(w) {
            let Some(c) = doc.cables.get(&k) else { continue };
            let mut after = c.clone();
            for m in after.cores.iter_mut().filter(|m| m.wire() == Some(w)) {
                m.position = CorePosition::Wire(id);
            }
            out.extend(Op::modify_cable(k, c, after));
        }
        out.push(Op::DeleteWire { id: w, wire: wire.clone() });
    }
    out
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

/// The cable screen route `r` is part of: the drain core's wire with one end each way along the route, also when the
/// route itself lands on no device point (from an arrow to a T). `None` for every route that is no screen.
pub fn screen_of_route(doc: &Document, r: RouteId, net: &[WireId]) -> Option<WireId> {
    let drains: Vec<WireId> = net
        .iter()
        .copied()
        .filter(|w| {
            doc.cables_of(*w).iter().filter_map(|k| doc.cables.get(k)).any(|c| c.place_of(|m| m.is_drain() && m.wire() == Some(*w)).is_some())
        })
        .collect();
    if drains.is_empty() {
        return None;
    }
    let (a, b) = (reached_through(doc, r, 0), reached_through(doc, r, 1));
    drains.into_iter().find(|w| {
        doc.wires.get(w).is_some_and(|x| {
            let [p, q] = x.ends;
            (a.contains(&p) && b.contains(&q)) || (a.contains(&q) && b.contains(&p))
        })
    })
}

#[derive(Default)]
struct Seeds {
    points: BTreeSet<ConnectionPointId>,
    routes: BTreeSet<RouteId>,
}

impl Seeds {
    /// Continuation `id` as `aid` (before or after an op): its own points and its partners'.
    fn continuation(&mut self, doc: &Document, id: crate::naming::id::AidId, aid: &crate::objects::aid::Aid) {
        if !matches!(aid, crate::objects::aid::Aid::Continuation { .. }) {
            return;
        }
        self.points.extend(doc.continuation_points(id, aid));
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
type Place = (usize, i64, i64);

/// A connection point's order where the drawing ties: where its lines end at it, then its key and its label, then its
/// id (two points alike in all of these).
type PointOrder = (Place, Option<crate::geometry::point::PointKey>, Option<String>, ConnectionPointId);

/// Nowhere drawn: after every drawn place.
const UNDRAWN: Place = (usize::MAX, 0, 0);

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

struct Rewrite<'a> {
    doc: &'a Document,
    /// Each page's place in book order.
    pages: BTreeMap<crate::naming::id::PageId, usize>,
    ids: IdAllocator,
    /// The routes `ops` add or change, each with the position of its first op: where a new net
    /// starts (drawing order).
    drawn: BTreeMap<RouteId, usize>,
    /// The routes `ops` change, with their ends before.
    lifted: Vec<(RouteId, [RouteEnd; 2])>,
    /// The routes `ops` add.
    added: BTreeSet<RouteId>,
}

impl<'a> Rewrite<'a> {
    fn new(doc: &'a Document, ops: &[Op]) -> Self {
        // Fresh IDs from the transaction's own content: replay reads them back from the log.
        let mut seed: u64 = 0x0072_D5EE_D0F0_0072;
        for (kind, id) in crate::document::diff::objects(ops).keys() {
            seed = seed.rotate_left(13) ^ (*id as u64) ^ ((*id >> 64) as u64) ^ (kind.len() as u64);
        }
        let mut drawn = BTreeMap::new();
        for (at, op) in ops.iter().enumerate() {
            if let Op::AddRoute { id, .. } | Op::ModifyRoute { id, .. } = op {
                drawn.entry(*id).or_insert(at);
            }
        }
        let lifted = ops
            .iter()
            .filter_map(|op| match op {
                Op::ModifyRoute { id, before, .. } => Some((*id, before.ends)),
                _ => None,
            })
            .collect();
        let added = ops.iter().filter_map(|op| if let Op::AddRoute { id, .. } = op { Some(*id) } else { None }).collect();
        let pages = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect();
        Rewrite { doc, pages, ids: IdAllocator::seeded(seed ^ ops.len() as u64), drawn, lifted, added }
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

    /// The potential chosen for a line of net `c` while it had a free end (the first such line in drawing order), and
    /// the ops clearing it on every line of `c` that keeps one: the net carries a wire now, so its wires hold the
    /// potential.
    fn hand_over(&self, c: &Component, modifies: &mut Vec<Op>) -> Option<crate::naming::id::PotentialId> {
        let mut handed = None;
        for r in &self.in_drawing_order(c.routes.iter().copied()) {
            let Some(route) = self.doc.routes.get(r) else { continue };
            let Some(p) = route.potential else { continue };
            handed.get_or_insert(p);
            modifies.push(Op::ModifyRoute {
                id: *r,
                before: route.clone(),
                after: crate::objects::route::Route { potential: None, ..route.clone() },
            });
        }
        handed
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

    fn run(mut self, seeds: &Seeds) -> Vec<Op> {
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
        // A deleted wire → every wire made sharing an end with it (the pieces of a split wire).
        let mut pieces: BTreeMap<WireId, Vec<(WireId, [ConnectionPointId; 2])>> = BTreeMap::new();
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
            let nets_here: Vec<NetId> = near.iter().filter(|n| old.get(*n).is_some_and(|ws| ws.iter().any(|(_, w)| c.inside(w)))).copied().collect();
            // The potential chosen for a line of this net while it had a free end: once the net carries a wire,
            // the wires take it (when none has one) and the lines no longer keep it.
            let handed = if c.points.len() >= 2 { self.hand_over(c, &mut modifies) } else { None };
            // Unchanged: one old net, on exactly these points, every wire inside.
            if let [only] = nets_here[..]
                && let Some(ws) = old.get(&only)
                && ws.iter().all(|(_, w)| c.inside(w))
                && ws.iter().flat_map(|(_, w)| w.ends).collect::<BTreeSet<_>>() == c.points
            {
                kept.extend(ws.iter().map(|(id, _)| *id));
                if let Some(p) = handed
                    && ws.iter().all(|(_, w)| w.potential.is_none())
                    && let Some((id, w)) = ws.first()
                {
                    modifies.push(Op::ModifyWire { id: *id, before: (*w).clone(), after: Wire { potential: Some(p), ..(*w).clone() } });
                }
                continue;
            }
            if c.points.len() < 2 {
                continue;
            }
            let created_from = creates.len();
            let net = match keeper {
                Some(n) => n,
                None => self.fresh_net(),
            };
            let trimmed = |n: NetId| -> Order {
                let mut o = Order::from_wires(old.get(&n).map(|ws| ws.iter().map(|(_, w)| w.ends).collect()).unwrap_or_default());
                for p in o.points().to_vec() {
                    if !c.points.contains(&p) {
                        if let Some(q) = moved.to(p).filter(|q| c.points.contains(q)) {
                            o.swap(p, q);
                        }
                        o.cut(p);
                    }
                }
                o
            };
            let fixed = keeper.and_then(|n| old.get(&n)).is_some_and(|ws| ws.iter().any(|(_, w)| w.order_fixed));
            let mut o = keeper.map(trimmed).unwrap_or_default();
            let others: Vec<Order> = nets_here.iter().copied().filter(|n| Some(*n) != keeper).map(trimmed).collect();
            let acc = |t: ConnectionPointId| accepts(doc, t);
            let mut pending: Vec<ConnectionPointId> = c.points.iter().copied().filter(|p| !o.has(*p)).collect();
            pending.sort_by_cached_key(|p| self.point_order(*p));
            // A new net starts where its first drawn route starts (drawing order), not at the lower ID.
            if o.points().is_empty()
                && let Some(first) = c
                    .routes
                    .iter()
                    .filter_map(|r| Some((*self.drawn.get(r)?, doc.routes.get(r)?.ends[0].point()?)))
                    .min_by_key(|(at, _)| *at)
                    .map(|(_, q)| q)
                    .filter(|q| pending.contains(q))
            {
                pending.retain(|x| *x != first);
                pending.insert(0, first);
            }
            // A point drawn into the line of a wire splits that wire (the reverse of a cut).
            pending.retain(|p| {
                let near = self.neighbours(c, *p);
                let split = o.wires().iter().copied().find(|[a, b]| near.contains(a) && near.contains(b) && !self.neighbours(c, *a).contains(b));
                !split.is_some_and(|[a, b]| o.insert(*p, a, b))
            });
            while !pending.is_empty() {
                let found = pending.iter().enumerate().find_map(|(k, p)| self.join_for(c, &o, *p).map(|j| (k, j)));
                let (at, join) = found.unwrap_or((0, Join::Next));
                let p = pending.remove(at);
                o.add(p, join, &acc);
                // An old net reached here follows in its own order.
                if let Some(other) = others.iter().find(|x| x.has(p)) {
                    let mut grew = true;
                    while grew {
                        grew = false;
                        for w in other.wires() {
                            let next = match (o.has(w[0]), o.has(w[1])) {
                                (true, false) => Some((w[1], w[0])),
                                (false, true) => Some((w[0], w[1])),
                                (true, true) | (false, false) => None,
                            };
                            if let Some((n, from)) = next {
                                o.add(n, Join::From(from), &acc);
                                pending.retain(|x| *x != n);
                                grew = true;
                            }
                        }
                    }
                }
            }
            // 4. A wire for each of the order's pairs.
            let near_wires = || near.iter().filter_map(|n| old.get(n)).flatten();
            let pool: Vec<(WireId, &Wire)> = near_wires().filter(|(_, w)| c.inside(w)).map(|(id, w)| (*id, *w)).collect();
            let mut by_pair: BTreeMap<[ConnectionPointId; 2], (WireId, &Wire)> = BTreeMap::new();
            for (id, w) in &pool {
                by_pair.entry(pair(w.ends)).or_insert((*id, *w));
            }
            let wanted: BTreeSet<[ConnectionPointId; 2]> = o.wires().iter().map(|w| pair(*w)).collect();
            // Dropped: the pool's wires no longer wanted, and old wires with one end here and the
            // other in another net now (a wire split across a device's mated points, a fuse): no
            // net keeps those, and the new wires here replace them.
            let mut dropped: Vec<(WireId, &Wire)> = pool.iter().filter(|(_, w)| !wanted.contains(&pair(w.ends))).copied().collect();
            dropped.extend(near_wires().filter(|(_, w)| !c.inside(w) && w.ends.iter().any(|e| c.points.contains(e))).map(|(id, w)| (*id, *w)));
            for (k, ends) in o.wires().iter().enumerate() {
                let net_order = u16::try_from(k + 1).unwrap_or(u16::MAX);
                if let Some((id, w)) = by_pair.get(&pair(*ends)) {
                    if !kept.insert(*id) {
                        continue;
                    }
                    let after = Wire { net, net_order, order_fixed: fixed, ..(*w).clone() };
                    if after != **w {
                        modifies.push(Op::ModifyWire { id: *id, before: (*w).clone(), after });
                    }
                    continue;
                }
                // The wire it replaces: the one along the same line, else a dropped one sharing an end, else any dropped
                // one; never one whose own line went elsewhere.
                let fates = || dropped.iter().map(|(id, w)| (id, w, moved.fate(w.ends)));
                let same = fates().find(|(_, _, f)| *f == Some(Fate::Joins(pair(*ends)))).map(|(id, w, _)| (*id, *w));
                let gone = |f: Option<Fate>| match f {
                    Some(Fate::Joins(p)) => wanted.contains(&p),
                    Some(Fate::Loose(_)) => true,
                    None => false,
                };
                let free = || fates().filter(|(_, _, f)| !gone(*f)).map(|(id, w, _)| (*id, *w));
                let replaced = same.or_else(|| free().find(|(_, w)| w.ends.iter().any(|e| ends.contains(e)))).or_else(|| free().next());
                let template = replaced.or(dropped.first().copied()).or(pool.first().copied()).map(|(_, w)| w);
                let conductor: ConductorId = self.ids.fresh();
                let mut wire = Wire::new(net, conductor, ends[0], ends[1]);
                wire.net_order = net_order;
                wire.order_fixed = fixed;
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
                let id = self.fresh_wire();
                creates.push(Op::CreateWire { id, wire });
                if let Some((old_id, _)) = same {
                    along.insert(old_id, id);
                }
                if let Some((old_id, _)) = replaced {
                    replacements.entry(old_id).or_insert(id);
                }
                for (old_id, w) in &dropped {
                    if w.ends.iter().any(|e| ends.contains(e)) {
                        pieces.entry(*old_id).or_default().push((id, *ends));
                    }
                }
            }
            let new = creates.get_mut(created_from..).unwrap_or_default();
            let carried = pool.iter().any(|(_, w)| w.potential.is_some())
                || new.iter().any(|op| matches!(op, Op::CreateWire { wire, .. } if wire.potential.is_some()));
            if let Some(p) = handed
                && !carried
            {
                for op in new {
                    if let Op::CreateWire { wire, .. } = op {
                        wire.potential = Some(p);
                    }
                }
            }
        }
        // 5. Every other wire of the nets touched goes; a cable member's place in its cable goes to
        //    the wire made in its place, else it stays unplaced or goes (`Core::off_line`).
        let mut moved_in: BTreeSet<(crate::naming::id::CableId, WireId)> = BTreeSet::new();
        // Per cable: (index, member, where it goes), applied together so indices stay right.
        let mut per_cable: BTreeMap<crate::naming::id::CableId, Vec<(usize, Core, Option<CorePosition>)>> = BTreeMap::new();
        for ws in old.values() {
            for (id, w) in ws {
                if kept.contains(id) {
                    continue;
                }
                for cable in doc.cables_of(*id) {
                    let Some(c) = doc.cables.get(&cable) else { continue };
                    let Some(index) = c.place_of(|m| m.wire() == Some(*id)) else { continue };
                    let Some(member) = c.cores.get(index).cloned() else { continue };
                    // A core stays with its own line: on the wire made along it, or on the line while an end is free. A
                    // split wire's core goes to the piece the cable's slash crosses, else to the
                    // wire made in its place.
                    let crossed = pieces.get(id).and_then(|ps| {
                        ps.iter()
                            .find(|(new, ends)| !moved_in.contains(&(cable, *new)) && self.slash_crosses(cable, member.id, *ends))
                            .map(|(new, _)| *new)
                    });
                    let on_line = match moved.fate(w.ends) {
                        Some(Fate::Loose(r)) => Some(line_position(doc, r)),
                        _ => None,
                    };
                    let position = match along.get(id).or(crossed.as_ref()).or(replacements.get(id)) {
                        _ if on_line.is_some() => on_line,
                        Some(new) if moved_in.insert((cable, *new)) => Some(CorePosition::Wire(*new)),
                        Some(_) => None,
                        // No wire in its place: the core stays on the line that carried it, now loose.
                        None => self.loose_line_of(*id, w.ends),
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
                    Some(to) => Core { position: to, ..m },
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

    /// The ends drain core wire `w` of `cable` runs between, when they are not the ones it has ([`screens`]).
    fn own_ends(&self, cable: crate::naming::id::CableId, w: WireId, wire: &Wire) -> Option<[ConnectionPointId; 2]> {
        let doc = self.doc;
        let device = |t: ConnectionPointId| doc.connection_points.get(&t).and_then(|x| x.device());
        let others: Vec<[Option<crate::naming::id::DeviceId>; 2]> = doc
            .cables
            .get(&cable)?
            .cores
            .iter()
            .filter(|m| !m.is_drain())
            .filter_map(|m| Some(doc.wires.get(&m.wire()?)?.ends.map(device)))
            .collect();
        [0, 1].into_iter().find_map(|i| {
            let (here, there) = (wire.ends[i], wire.ends[1 - i]);
            let own = device(here)?;
            // The devices the cable's other cores go to from the device this end is on.
            let far: BTreeSet<_> =
                others.iter().filter_map(|[a, b]| if *a == Some(own) { *b } else { a.filter(|_| *b == Some(own)) }).filter(|d| *d != own).collect();
            if far.is_empty() || device(there).is_some_and(|d| far.contains(&d)) {
                return None;
            }
            let line = doc.routes_at(here).find(|r| wire_of_route(doc, *r) == Some(w))?;
            let end = doc.routes.get(&line)?.ends.iter().position(|e| *e == RouteEnd::Point(here))?;
            let beyond = self.beyond(wire.net, w, there);
            let to = reached_through(doc, line, 1 - end)
                .into_iter()
                .filter(|t| beyond.contains(t) && device(*t).is_some_and(|d| far.contains(&d)))
                .min_by_key(|t| (doc.ends_at(*t).len() >= accepts(doc, *t), self.point_order(*t)))?;
            let mut ends = wire.ends;
            ends[1 - i] = to;
            Some(ends)
        })
    }

    /// The points of `net` its wires join to `from` without wire `without`.
    fn beyond(&self, net: NetId, without: WireId, from: ConnectionPointId) -> BTreeSet<ConnectionPointId> {
        let mut out = BTreeSet::new();
        let mut todo = vec![from];
        while let Some(t) = todo.pop() {
            if !out.insert(t) {
                continue;
            }
            let wires = self.doc.ends_at(t).into_iter().filter(|(w, _)| *w != without).filter_map(|(w, _)| self.doc.wires.get(&w));
            todo.extend(wires.filter(|x| x.net == net).flat_map(|x| x.ends));
        }
        out
    }

    /// The points joined to `t` by routes of `c` without passing another point.
    fn neighbours(&self, c: &Component, t: ConnectionPointId) -> BTreeSet<ConnectionPointId> {
        let doc = self.doc;
        let mut out = BTreeSet::new();
        let mut seen: BTreeSet<RouteId> = BTreeSet::new();
        let mut todo: Vec<RouteId> = doc.routes_at(t).filter(|r| c.routes.contains(r)).collect();
        while let Some(r) = todo.pop() {
            if !seen.insert(r) {
                continue;
            }
            let Some(route) = doc.routes.get(&r) else { continue };
            for e in route.ends {
                match e {
                    // Through a named point to the lines at its partners.
                    RouteEnd::Point(q) if c.named.contains(&q) => {
                        for g in doc.named_points(q).unwrap_or_default() {
                            todo.extend(doc.routes_at(g).filter(|x| c.routes.contains(x)));
                        }
                    }
                    RouteEnd::Point(q) if q != t => {
                        out.insert(q);
                    }
                    RouteEnd::On { route, .. } if c.routes.contains(&route) => todo.push(route),
                    RouteEnd::Point(_) | RouteEnd::On { .. } | RouteEnd::Free => {}
                }
            }
            todo.extend(doc.tees_of(r).filter(|x| c.routes.contains(x)));
        }
        out
    }

    /// How new point `p` joins order `o` through the routes of `c`, when a route leads to a point
    /// already in the order.
    fn join_for(&self, c: &Component, o: &Order, p: ConnectionPointId) -> Option<Join> {
        let doc = self.doc;
        for r in self.in_drawing_order(doc.routes_at(p).filter(|r| c.routes.contains(r))) {
            let Some(route) = doc.routes.get(&r) else { continue };
            let Some(here) = route.ends.iter().position(|e| *e == RouteEnd::Point(p)) else { continue };
            match route.ends.get(1 - here).copied() {
                Some(RouteEnd::Point(q)) if o.has(q) => return Some(Join::From(q)),
                // Through a named point: from a point beyond it already in the order, the
                // first with room for another wire, else the first (a continuation's partner
                // may sit on a T whose point is already full).
                Some(RouteEnd::Point(q)) if c.named.contains(&q) => {
                    let beyond = self.neighbours(c, p);
                    let mut found = o.points().iter().copied().filter(|x| beyond.contains(x));
                    let first = found.clone().next();
                    if let Some(x) = found.find(|x| o.count(*x) < accepts(doc, *x).max(1)).or(first) {
                        return Some(Join::From(x));
                    }
                }
                Some(RouteEnd::On { route: h, at }) => {
                    if let Some(j) = self.on_route(o, h, at) {
                        return Some(j);
                    }
                }
                Some(RouteEnd::Point(_) | RouteEnd::Free) | None => {}
            }
            // A route landing on this one from a point in the order.
            for s in self.in_drawing_order(doc.tees_of(r)) {
                if let Some(q) = doc.routes.get(&s).and_then(|sr| sr.points_landed().find(|q| o.has(*q))) {
                    return Some(Join::From(q));
                }
            }
        }
        None
    }

    /// The join of a route landing at `at` on route `h`: from the nearer end of the wire `h`
    /// carries, else from its one point in the order.
    fn on_route(&self, o: &Order, h: RouteId, at: crate::geometry::geom::Pt) -> Option<Join> {
        let hr = self.doc.routes.get(&h)?;
        let a = hr.ends[0].point().filter(|t| o.has(*t));
        let b = hr.ends[1].point().filter(|t| o.has(*t));
        match (a, b) {
            (Some(a), Some(b)) => {
                let near = match hr.along(at) {
                    Some((s, len)) if s * 2.0 > len => b,
                    _ => a,
                };
                Some(Join::OnWire { wire: [a, b], near })
            }
            (Some(x), None) | (None, Some(x)) => Some(Join::From(x)),
            (None, None) => None,
        }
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
mod tests {
    use super::*;

    fn t(n: u128) -> ConnectionPointId {
        ConnectionPointId(n)
    }

    fn two(_: ConnectionPointId) -> usize {
        2
    }

    fn order(o: &Order) -> Vec<(u128, u128)> {
        o.wires().iter().map(|w| (w[0].0, w[1].0)).collect()
    }

    #[test]
    fn drawing_order_chains_and_a_tee_joins_from_the_nearer_end() {
        // A–B drawn, then C onto the middle of A–B, nearer B: 1 = A–B, 2 = B–C.
        let mut o = Order::default();
        o.add(t(1), Join::Next, &two);
        o.add(t(2), Join::From(t(1)), &two);
        o.add(t(3), Join::OnWire { wire: [t(1), t(2)], near: t(2) }, &two);
        assert_eq!(order(&o), [(1, 2), (2, 3)]);
        assert!(o.over(&two).is_empty());
    }

    #[test]
    fn a_tee_takes_the_nearer_end_then_the_far_end_then_the_nearer_end_over() {
        let mut o = Order::from_wires(vec![[t(1), t(2)], [t(2), t(3)]]);
        // 1. The nearer end has room: it takes the wire.
        let mut room = o.clone();
        room.add(t(4), Join::OnWire { wire: [t(2), t(3)], near: t(3) }, &two);
        assert_eq!(order(&room), [(1, 2), (2, 3), (3, 4)]);
        // 2. The nearer end (2) is full: the far end of the same wire (1) takes it.
        o.add(t(4), Join::OnWire { wire: [t(1), t(2)], near: t(2) }, &two);
        assert_eq!(order(&o), [(1, 2), (2, 3), (1, 4)]);
        assert!(o.over(&two).is_empty());
        // 3. Both ends (1 and 2) are full: the nearer end takes it anyway and is reported over.
        o.add(t(5), Join::OnWire { wire: [t(1), t(2)], near: t(2) }, &two);
        assert_eq!(order(&o), [(1, 2), (2, 3), (1, 4), (2, 5)]);
        assert_eq!(o.over(&two), [(t(2), 3, 2)]);
    }

    #[test]
    fn a_route_from_a_full_point_starts_there_and_is_reported_over() {
        let mut o = Order::from_wires(vec![[t(1), t(2)], [t(2), t(3)]]);
        o.add(t(4), Join::From(t(2)), &two);
        assert_eq!(order(&o), [(1, 2), (2, 3), (2, 4)], "never a point the person did not draw at");
        assert_eq!(o.over(&two), [(t(2), 3, 2)]);
    }

    #[test]
    fn a_point_accepting_more_fans_out_as_a_star() {
        let pe = |x: ConnectionPointId| if x == t(1) { 6 } else { 2 };
        let mut o = Order::default();
        o.add(t(1), Join::Next, &pe);
        for n in 2..=5 {
            o.add(t(n), Join::From(t(1)), &pe);
        }
        assert_eq!(order(&o), [(1, 2), (1, 3), (1, 4), (1, 5)]);
        assert_eq!(o.count(t(1)), 4);
    }

    #[test]
    fn a_point_that_leaves_is_cut_out_and_its_neighbours_joined() {
        let mut o = Order::from_wires(vec![[t(1), t(2)], [t(2), t(3)], [t(3), t(4)]]);
        o.cut(t(2));
        assert_eq!(order(&o), [(1, 3), (3, 4)]);
        o.cut(t(4));
        assert_eq!(order(&o), [(1, 3)]);
        o.cut(t(9));
        assert_eq!(order(&o), [(1, 3)]);
        assert_eq!(o.points(), [t(1), t(3)]);
    }

    #[test]
    fn with_no_room_anywhere_the_preferred_point_takes_it_and_is_over() {
        let one = |_: ConnectionPointId| 1;
        let mut o = Order::default();
        o.add(t(1), Join::Next, &one);
        o.add(t(2), Join::From(t(1)), &one);
        o.add(t(3), Join::From(t(1)), &one);
        assert_eq!(order(&o), [(1, 2), (1, 3)]);
        assert_eq!(o.over(&one), [(t(1), 2, 1)]);
    }
}
