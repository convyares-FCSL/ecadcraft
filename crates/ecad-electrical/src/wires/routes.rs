//! Routes and the wires a route carries.

use std::cell::RefCell;
use std::rc::Rc;

use ecad_model::connectivity::earthing::is_earthed;
use ecad_model::connectivity::line_runs::{LineRun, Through, runs_of_net};
use ecad_model::connectivity::wire_order::{Screens, is_drain, own_of};

use super::*;

/// Where the routes on `page` start and end.
pub fn route_ends(doc: &Document, page: PageId) -> Vec<(RouteId, Pt, Pt)> {
    doc.routes_on(page).filter_map(|r| doc.routes().get(&r).and_then(|x| x.end_points()).map(|[a, b]| (r, a, b))).collect()
}

/// A wire on `page` with a route end within `aperture` of `at`.
pub fn wire_ending_at(doc: &Document, page: PageId, at: Pt, aperture: f64) -> Option<WireId> {
    route_ends(doc, page).into_iter().filter(|(_, a, b)| a.dist(at) <= aperture || b.dist(at) <= aperture).find_map(|(r, _, _)| wire_of_route(doc, r))
}

/// The wire a clicked route stands for when picking cable members: that of the core that runs along it, else the first wire it carries
/// that is in a cable, else the wire it stands for ([`wire_of_route`]).
pub fn cabled_wire(doc: &Document, r: RouteId) -> Option<WireId> {
    let own = doc.cores_along(r).next().map(|(_, _, w)| w);
    own.or_else(|| wires_of_route(doc, r).into_iter().find(|w| !doc.cables_of(*w).is_empty())).or_else(|| wire_of_route(doc, r))
}

/// A route's drawing: its representation, its item's ID and the item.
pub fn route_item(doc: &Document, r: RouteId) -> Option<(RepresentationId, ItemId, &Item)> {
    doc.representations_of(Subject::Route(r)).find_map(|(rid, rep)| {
        let id = *rep.items.first()?;
        Some((rid, id, doc.items().get(&id)?))
    })
}

/// The T's on `page`: each route end that lands on another route
/// (`RouteEnd::On`), as (route, end index, point). Derived from the routes, never stored; a page
/// is drawn again when a route op touches it, so the dots follow AddRoute, ModifyRoute and
/// RemoveRoute of that page's routes and nothing else.
pub fn tees_on_page(doc: &Document, page: PageId) -> Vec<(RouteId, u8, Pt)> {
    let mut out = Vec::new();
    for r in doc.routes_on(page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        for (i, end) in (0u8..).zip(route.ends) {
            if let RouteEnd::On { at, .. } = end
                && at.is_finite()
            {
                out.push((r, i, at));
            }
        }
    }
    out
}

/// Route `r`'s item, the item and the route's points.
pub fn route_vertices(doc: &Document, r: RouteId) -> Option<(ItemId, Item, Vec<Pt>)> {
    let route = doc.routes().get(&r)?;
    let (_, id, item) = route_item(doc, r)?;
    Some((id, item.clone(), route.points.clone()))
}

/// The polyline item drawing a route through `points` on `page`.
pub fn route_drawing(page: PageId, style: Style, points: Vec<Pt>) -> Item {
    Item::new(page, style, ItemKind::Primitive(Primitive::Polyline { vertices: points, closed: false, bulges: ecad_model::Bulges::STRAIGHT }))
}

/// The ops that draw a new route on `page` through `points` with `ends`: the
/// route, its item and the representation linking them. Returns the route's and the item's IDs.
pub fn add_route(ids: &mut IdAllocator, page: PageId, style: Style, points: Vec<Pt>, ends: [RouteEnd; 2]) -> (RouteId, ItemId, Vec<Op>) {
    let (r, i, rep): (RouteId, ItemId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let ops = vec![
        Op::AddRoute { id: r, route: Route::new(page, points.clone(), ends) },
        Op::AddItem { id: i, item: route_drawing(page, style, points) },
        Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Route(r),
                page,
                form: Form::Drawn,
                role: ecad_model::Role::Route,
                items: vec![i],
                connection_points: BTreeMap::new(),
                locked: false,
                draws: Default::default(),
            },
        },
    ];
    (r, i, ops)
}

/// The ops that remove route `r` with its drawing. Routes landing on it must be changed first
/// ([`RouteEdits::free_tees`] or [`RouteEdits::retarget_tees`]).
pub fn remove_route_ops(doc: &Document, r: RouteId) -> Vec<Op> {
    let mut ops = Vec::new();
    let mut items = Vec::new();
    for (rid, rep) in doc.representations_of(Subject::Route(r)) {
        ops.push(Op::UnlinkRepresentation { id: rid, rep: rep.clone() });
        items.extend(rep.items.iter().copied());
    }
    for i in items {
        if let Some(item) = doc.items().get(&i) {
            ops.push(Op::RemoveItem { id: i, item: item.clone() });
        }
    }
    if let Some(route) = doc.routes().get(&r) {
        ops.push(Op::RemoveRoute { id: r, route: route.clone() });
    }
    ops
}

/// Changes to existing routes gathered while planning, so that a route changed more than once is
/// one `ModifyRoute`, with one `ModifyItem` when its points move (its drawing follows it).
#[derive(Debug, Clone)]
pub(crate) struct RouteEdits<'a> {
    doc: &'a Document,
    after: BTreeMap<RouteId, Route>,
}

impl<'a> RouteEdits<'a> {
    pub(crate) fn new(doc: &'a Document) -> Self {
        RouteEdits { doc, after: BTreeMap::new() }
    }

    /// Route `r` as changed so far, to change further; `None` when there is no such route.
    pub(crate) fn get(&mut self, r: RouteId) -> Option<&mut Route> {
        if !self.after.contains_key(&r) {
            let route = self.doc.routes().get(&r)?.clone();
            self.after.insert(r, route);
        }
        self.after.get_mut(&r)
    }

    /// End `e` of route `r` lands on `to`.
    pub(crate) fn set_end(&mut self, r: RouteId, e: End, to: RouteEnd) {
        if let Some(x) = self.get(r).and_then(|route| route.ends.get_mut(end_index(e))) {
            *x = to;
        }
    }

    /// Every route end on connection point `from` (found through the index) lands on `to`
    /// instead: another point, or `Free` when the point goes.
    pub(crate) fn repoint(&mut self, from: ConnectionPointId, to: RouteEnd) {
        let routes: Vec<RouteId> = self.doc.routes_at(from).collect();
        for r in routes {
            if let Some(route) = self.get(r) {
                for e in route.ends.iter_mut().filter(|e| **e == RouteEnd::Point(from)) {
                    *e = to;
                }
            }
        }
    }

    /// The routes landing on route `from` land on route `to` at the same places.
    pub(crate) fn retarget_tees(&mut self, from: RouteId, to: RouteId) {
        let tees: Vec<RouteId> = self.doc.tees_of(from).collect();
        for t in tees {
            if let Some(route) = self.get(t) {
                for e in route.ends.iter_mut() {
                    if let RouteEnd::On { route: x, at } = *e
                        && x == from
                    {
                        *e = RouteEnd::On { route: to, at };
                    }
                }
            }
        }
    }

    /// The routes landing on route `r` end free where they are (before `r` goes).
    pub(crate) fn free_tees(&mut self, r: RouteId) {
        let tees: Vec<RouteId> = self.doc.tees_of(r).collect();
        for t in tees {
            if let Some(route) = self.get(t) {
                for e in route.ends.iter_mut().filter(|e| e.route() == Some(r)) {
                    *e = RouteEnd::Free;
                }
            }
        }
    }

    /// Route `r` is removed by other ops: no change of it is planned.
    pub(crate) fn forget(&mut self, r: RouteId) {
        self.after.remove(&r);
    }

    /// The ops: a `ModifyRoute` per changed route, with a `ModifyItem` of its drawing when its
    /// points changed.
    pub(crate) fn ops(self) -> Vec<Op> {
        let mut ops = Vec::new();
        for (r, after) in self.after {
            let Some(before) = self.doc.routes().get(&r) else { continue };
            if *before == after {
                continue;
            }
            if before.points != after.points
                && let Some((_, i, item)) = route_item(self.doc, r)
            {
                let moved = Item {
                    kind: ItemKind::Primitive(Primitive::Polyline {
                        vertices: after.points.clone(),
                        closed: false,
                        bulges: ecad_model::Bulges::STRAIGHT,
                    }),
                    ..item.clone()
                };
                ops.push(Op::ModifyItem { id: i, before: item.clone(), after: moved });
            }
            ops.push(Op::ModifyRoute { id: r, before: before.clone(), after });
        }
        ops
    }
}

/// The ops that let go of connection points `points` (being removed or replaced): every route
/// end on one of them ends free where it is, so the commit's rewrite takes their wires away.
pub(crate) fn free_points_ops(doc: &Document, points: impl IntoIterator<Item = ConnectionPointId>) -> Vec<Op> {
    let mut edits = RouteEdits::new(doc);
    for t in points {
        edits.repoint(t, RouteEnd::Free);
    }
    edits.ops()
}

/// The ops moving every route end from one connection point to another (`map`: from → to), in
/// one `ModifyRoute` per route.
pub(crate) fn repoint_ops(doc: &Document, map: &BTreeMap<ConnectionPointId, ConnectionPointId>) -> Vec<Op> {
    let mut edits = RouteEdits::new(doc);
    for (from, to) in map {
        edits.repoint(*from, RouteEnd::Point(*to));
    }
    edits.ops()
}

/// The free route ends on `page` drawn within `tol` of `at`.
pub(crate) fn loose_ends_at(doc: &Document, page: PageId, at: Pt, tol: f64) -> Vec<(RouteId, End)> {
    let mut out = Vec::new();
    for r in doc.routes_on(page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        for (end, e) in End::BOTH.into_iter().zip(route.ends) {
            if e == RouteEnd::Free && end_point(doc, r, end).is_some_and(|p| p.near(at, tol)) {
                out.push((r, end));
            }
        }
    }
    out
}

/// The way the loose wire end at `at` on `page` runs off its wire (from the point before it), when one ends there.
pub(crate) fn loose_end_direction(doc: &Document, page: PageId, at: Pt) -> Option<Pt> {
    let (r, end) = *loose_ends_at(doc, page, at, crate::wires::on_wire(doc)).first()?;
    let v = &doc.routes().get(&r)?.points;
    let (at, prev) = if end == End::A { (v.first()?, v.get(1)?) } else { (v.last()?, v.iter().rev().nth(1)?) };
    Some(Pt::new(at.x - prev.x, at.y - prev.y))
}

// ---------------------------------------------------------------- the wires a route carries

/// The wires the lines of `doc` stand for and the numbers they show, each net read once: made for one redraw of a page
/// (or one other pass over many lines) and dropped after it.
pub struct LineWires<'a> {
    doc: &'a Document,
    lines: RefCell<BTreeMap<RouteId, Option<WireId>>>,
    nets: RefCell<BTreeMap<NetId, Rc<NetWires>>>,
    points: RefCell<BTreeMap<ConnectionPointId, Rc<PointWires>>>,
    numbers: RefCell<BTreeMap<ecad_model::NetKey, Rc<BTreeMap<WireId, String>>>>,
    /// The busbar runs of the project by net, read when a line is first asked about.
    busbars: std::cell::OnceCell<BTreeMap<NetId, Vec<(WireId, [ConnectionPointId; 2])>>>,
    /// The lines a busbar runs along, by net.
    along_busbars: RefCell<BTreeMap<NetId, Rc<BTreeSet<RouteId>>>>,
}

/// One net's wires.
struct NetWires {
    /// Every wire, in net order.
    all: Vec<WireId>,
    /// Those that are cores of a cable, in net order.
    cores: Vec<WireId>,
    /// The cable screens on it.
    screens: Screens,
    /// The runs of its lines with the cable cores along each; none on a net with no core.
    of_cores: BTreeMap<RouteId, Vec<LineRun>>,
    /// The cores that have no run of any line to themselves.
    shared: BTreeSet<WireId>,
    /// The runs with every wire of the net, read when first asked for.
    of_wires: std::cell::OnceCell<BTreeMap<RouteId, Vec<LineRun>>>,
}

impl NetWires {
    fn runs(doc: &Document, wires: &[WireId]) -> BTreeMap<RouteId, Vec<LineRun>> {
        let ends: Vec<_> = wires.iter().filter_map(|w| Some((*w, doc.wires().get(w)?.ends))).collect();
        runs_of_net(doc, &ends)
    }

    fn of_wires(&self, doc: &Document) -> &BTreeMap<RouteId, Vec<LineRun>> {
        self.of_wires.get_or_init(|| Self::runs(doc, &self.all))
    }
}

/// A stretch of a line that one wire has to itself, with what joins it: from and to in millimetres along the line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stretch {
    pub from: f64,
    pub to: f64,
    pub wire: WireId,
}

/// The wires at one connection point.
struct PointWires {
    /// The net of the first.
    net: Option<NetId>,
    /// The first in net order.
    first: Option<WireId>,
    /// The wires to each point at the far end of one.
    to: BTreeMap<ConnectionPointId, Vec<WireId>>,
}

impl<'a> LineWires<'a> {
    /// Nothing read yet: each net is read when a line on it is first asked about.
    pub fn new(doc: &'a Document) -> Self {
        LineWires {
            doc,
            lines: RefCell::default(),
            nets: RefCell::default(),
            points: RefCell::default(),
            numbers: RefCell::default(),
            busbars: std::cell::OnceCell::new(),
            along_busbars: RefCell::default(),
        }
    }

    /// The wire route `r` stands for ([`wire_of_route`]).
    pub fn wire(&self, r: RouteId) -> Option<WireId> {
        if let Some(w) = self.lines.borrow().get(&r) {
            return *w;
        }
        let w = self.find_wire(r);
        self.lines.borrow_mut().insert(r, w);
        w
    }

    /// Whether route `r` is drawn as a busbar: the wire it stands for is one's run, or a run goes along a part of it. Lines in a loop do not
    /// say which way a run goes, so there the wire the line stands for decides.
    pub fn is_busbar(&self, r: RouteId) -> bool {
        if self.wire(r).and_then(|w| self.doc.wires().get(&w)).is_some_and(|w| w.busbar.is_some()) {
            return true;
        }
        let of_net = self.busbars.get_or_init(|| {
            let mut out: BTreeMap<NetId, Vec<(WireId, [ConnectionPointId; 2])>> = BTreeMap::new();
            for (id, w) in self.doc.busbar_runs().filter_map(|id| Some((id, self.doc.wires().get(&id)?))) {
                out.entry(w.net).or_default().push((id, w.ends));
            }
            out
        });
        if of_net.is_empty() {
            return false;
        }
        let Some(net) = point_of_route(self.doc, r).and_then(|t| self.at(t).net) else { return false };
        let Some(runs) = of_net.get(&net) else { return false };
        if let Some(lines) = self.along_busbars.borrow().get(&net) {
            return lines.contains(&r);
        }
        let along = |runs: &[LineRun]| runs.iter().any(|x| matches!(x.through, Through::One(_) | Through::Several));
        let lines: BTreeSet<RouteId> = runs_of_net(self.doc, runs).into_iter().filter(|(_, x)| along(x)).map(|(r, _)| r).collect();
        let is = lines.contains(&r);
        self.along_busbars.borrow_mut().insert(net, Rc::new(lines));
        is
    }

    fn find_wire(&self, r: RouteId) -> Option<WireId> {
        if let Some(w) = self.straight(r) {
            return Some(w);
        }
        if let Some(x) = self.stretches(r).into_iter().max_by(|a, b| (a.to - a.from).total_cmp(&(b.to - b.from)).then(b.from.total_cmp(&a.from))) {
            return Some(x.wire);
        }
        let mut own = self.doc.cores_along(r).map(|(_, _, w)| w);
        if let (Some(w), None) = (own.next(), own.next()) {
            return Some(w);
        }
        let t = point_of_route(self.doc, r)?;
        if let Some(w) = self.net_at(t).and_then(|n| n.screens.of(r)) {
            return Some(w);
        }
        // The line that earths a return stands for its own wire, and the return's lines for none that goes to earth.
        if let Some(w) = self.longest_alone(r, t) {
            return Some(w);
        }
        // A line between two points with others landing on it: they carry the wires before the later one.
        let ends = self.doc.routes().get(&r)?.ends.map(|e| e.point().filter(|t| self.doc.named_points(*t).is_none()));
        if let [Some(a), Some(b)] = ends {
            let order = |w: Option<WireId>| w.and_then(|w| Some((self.doc.wires().get(&w)?.net_order, w)));
            return order(self.at(a).first).max(order(self.at(b).first)).map(|(_, w)| w);
        }
        self.at(t).first
    }

    /// Of a net that joins a return to earth: the wire that has the longest run of line `r` to itself. `t`: a point `r` reaches.
    fn longest_alone(&self, r: RouteId, t: ConnectionPointId) -> Option<WireId> {
        let conn = self.doc.connectivity();
        conn.net(conn.net_of_connection_point(t)?).filter(|net| is_earthed(self.doc, net))?;
        let net = self.net_at(t)?;
        let alone =
            net.of_wires(self.doc).get(&r)?.iter().filter_map(|x| if let Through::One(w) = x.through { Some((x.to - x.from, w)) } else { None });
        alone.max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|(_, w)| w)
    }

    /// The stretches of line `r` that belong to one wire each, in order along it, where a cable's core is on its net: a core
    /// has the runs it alone goes along, any other wire those that no core does. The runs several share, as from a joint
    /// down to a pin, belong to the stretch beside them, the one before first. None for a line drawn straight between a
    /// wire's two points, which is that wire's all along, and on a net with no core.
    pub(crate) fn stretches(&self, r: RouteId) -> Vec<Stretch> {
        if self.straight(r).is_some() {
            return Vec::new();
        }
        let Some(net) = self.net_of(r).filter(|n| !n.cores.is_empty()) else { return Vec::new() };
        let mut out: Vec<Stretch> = Vec::new();
        for (i, run) in net.of_cores.get(&r).into_iter().flatten().enumerate() {
            let wire = match run.through {
                Through::One(w) => Some(w),
                Through::Nothing => match net.of_wires(self.doc).get(&r).and_then(|v| v.get(i)).map(|x| x.through) {
                    Some(Through::One(w)) => Some(w),
                    _ => None,
                },
                Through::Several | Through::Loop => None,
            };
            match (wire, out.last_mut()) {
                (Some(w), Some(last)) if last.wire == w => last.to = run.to,
                // What comes before the first belongs to it.
                (Some(wire), last) => {
                    let from = if last.is_some() { run.from } else { 0.0 };
                    out.push(Stretch { from, to: run.to, wire });
                }
                (None, Some(last)) => last.to = run.to,
                (None, None) => {}
            }
        }
        out
    }

    /// The wire that has line `r` to itself `s` millimetres along it, whatever else is on its net; `None` where several
    /// share it, or the lines go round in a loop.
    pub(crate) fn alone_at(&self, r: RouteId, s: f64) -> Option<WireId> {
        if let Some(w) = self.straight(r) {
            return Some(w);
        }
        let net = self.net_of(r)?;
        let one = |runs: Option<&Vec<LineRun>>| runs?.iter().find(|x| x.from <= s && s <= x.to).map(|x| x.through);
        match one(net.of_cores.get(&r)) {
            Some(Through::One(w)) => Some(w),
            None | Some(Through::Nothing) => match one(net.of_wires(self.doc).get(&r)) {
                Some(Through::One(w)) => Some(w),
                _ => None,
            },
            Some(Through::Several | Through::Loop) => None,
        }
    }

    /// The wires line `r` draws: the one it stands for, and that of each of its stretches.
    pub(crate) fn drawn(&self, r: RouteId) -> BTreeSet<WireId> {
        self.stretches(r).into_iter().map(|x| x.wire).chain(self.wire(r)).collect()
    }

    /// The number wire `c` shows ([`ecad_model::connectivity::wiring::wire_number`]).
    pub fn number(&self, c: WireId) -> Option<String> {
        let conn = self.doc.connectivity();
        let Some(key) = conn.net_of_conductor(c) else { return ecad_model::connectivity::wiring::wire_number(self.doc, c) };
        if let Some(shown) = self.numbers.borrow().get(&key) {
            return shown.get(&c).cloned();
        }
        let shown: BTreeMap<WireId, String> = ecad_model::connectivity::wiring::shown_on(self.doc, conn.net(key)?).into_iter().collect();
        let number = shown.get(&c).cloned();
        self.numbers.borrow_mut().insert(key, Rc::new(shown));
        number
    }

    /// The cable cores among the wires route `r` carries ([`wires_of_route`]).
    pub(crate) fn cores(&self, r: RouteId) -> Vec<WireId> {
        match self.straight(r) {
            Some(w) => Some(w).filter(|w| ecad_model::connectivity::wiring::is_core(self.doc, *w)).into_iter().collect(),
            None => {
                let Some(net) = self.net_of(r) else { return Vec::new() };
                let own: BTreeSet<WireId> = self.stretches(r).into_iter().map(|x| x.wire).collect();
                let of = |w: &WireId| own.contains(w) || net.shared.contains(w);
                if !own.is_empty() {
                    return net.cores.iter().copied().filter(of).collect();
                }
                // The lines of a loop do not say which way a core goes; its own line does.
                let along: Vec<WireId> = self.doc.cores_along(r).map(|(_, _, w)| w).collect();
                if along.is_empty() { net.cores.clone() } else { along }
            }
        }
    }

    /// The wire between the two connection points of route `r`, when it runs from one to the other.
    fn straight(&self, r: RouteId) -> Option<WireId> {
        match self.doc.routes().get(&r)?.ends {
            [RouteEnd::Point(a), RouteEnd::Point(b)] => own_of(self.doc, r, self.at(a).to.get(&b)?.iter().copied()),
            _ => None,
        }
    }

    /// The net of the nearest connection point route `r` reaches.
    fn net_of(&self, r: RouteId) -> Option<Rc<NetWires>> {
        self.net_at(point_of_route(self.doc, r)?)
    }

    fn net_at(&self, t: ConnectionPointId) -> Option<Rc<NetWires>> {
        let net = self.at(t).net?;
        if let Some(n) = self.nets.borrow().get(&net) {
            return Some(n.clone());
        }
        let doc = self.doc;
        let mut all: Vec<(u16, WireId)> = doc.wires_of_net(net).filter_map(|w| doc.wires().get(&w).map(|x| (x.net_order, w))).collect();
        all.sort_unstable();
        let all: Vec<WireId> = all.into_iter().map(|(_, w)| w).collect();
        let cores: Vec<WireId> = all.iter().copied().filter(|w| ecad_model::connectivity::wiring::is_core(doc, *w)).collect();
        let drains: Vec<WireId> = cores.iter().copied().filter(|w| is_drain(doc, *w)).collect();
        let (screens, of_cores) = (Screens::of_net(doc, &drains), NetWires::runs(doc, &cores));
        let mut shared: BTreeSet<WireId> = cores.iter().copied().collect();
        for x in of_cores.values().flatten() {
            if let Through::One(w) = x.through {
                shared.remove(&w);
            }
        }
        let read = Rc::new(NetWires { all, cores, screens, of_cores, shared, of_wires: std::cell::OnceCell::new() });
        self.nets.borrow_mut().insert(net, read.clone());
        Some(read)
    }

    fn at(&self, t: ConnectionPointId) -> Rc<PointWires> {
        if let Some(p) = self.points.borrow().get(&t) {
            return p.clone();
        }
        let doc = self.doc;
        let wires: Vec<(WireId, &ecad_model::Wire)> = doc.ends_at(t).into_iter().filter_map(|(w, _)| Some((w, doc.wires().get(&w)?))).collect();
        let mut to: BTreeMap<ConnectionPointId, Vec<WireId>> = BTreeMap::new();
        for (w, x) in &wires {
            let far = if x.ends[0] == t { x.ends[1] } else { x.ends[0] };
            to.entry(far).or_default().push(*w);
        }
        let read = Rc::new(PointWires {
            net: wires.first().map(|(_, x)| x.net),
            first: wires.iter().map(|(w, x)| (x.net_order, *w)).min().map(|(_, w)| w),
            to,
        });
        self.points.borrow_mut().insert(t, read.clone());
        read
    }
}

/// The wire between connection points `a` and `b`, if there is one (through the index).
pub fn wire_between(doc: &Document, a: ConnectionPointId, b: ConnectionPointId) -> Option<WireId> {
    doc.ends_at(a).into_iter().map(|(w, _)| w).find(|w| doc.wires().get(w).is_some_and(|x| x.ends.contains(&a) && x.ends.contains(&b)))
}

/// A connection point route `r` reaches over routes, the nearest first: its own ends, then the
/// routes it lands on and that land on it; never a named point. The cost follows the routes
/// joined to it.
fn point_of_route(doc: &Document, r: RouteId) -> Option<ConnectionPointId> {
    let mut seen = BTreeSet::new();
    let mut todo = std::collections::VecDeque::from([r]);
    while let Some(x) = todo.pop_front() {
        if !seen.insert(x) {
            continue;
        }
        let Some(route) = doc.routes().get(&x) else { continue };
        // A named point (a cable reference's, F4) is an aid: no wire ends there.
        if let Some(t) = route.points_landed().find(|t| doc.named_points(*t).is_none()) {
            return Some(t);
        }
        todo.extend(route.ends.iter().filter_map(|e| e.route()));
        todo.extend(doc.tees_of(x));
    }
    None
}

/// The wire route `r` stands for when a person clicks it: the wire between its two connection
/// points when it runs from one to the other (of several, the core of its own), else, on a net with a cable's core, the one with the
/// longest run of the line to itself, else the one core that runs along it, else the cable screen it is part of
/// ([`ecad_model::connectivity::wire_order::Screens`]), else the first (in net order) of the wires at the
/// nearest connection point it reaches, the later of the two for a line between two points that others land on. `None` for a route on no net with wires. A pass over many lines asks one
/// [`LineWires`] instead, which reads each net once.
pub fn wire_of_route(doc: &Document, r: RouteId) -> Option<WireId> {
    LineWires::new(doc).wire(r)
}

/// The wires route `r` carries: the wire between its two connection points when it runs from one
/// to the other, else every wire of its net, in net order.
pub(crate) fn wires_of_route(doc: &Document, r: RouteId) -> Vec<WireId> {
    let lines = LineWires::new(doc);
    match lines.straight(r) {
        Some(w) => vec![w],
        None => lines.net_of(r).map(|n| n.all.clone()).unwrap_or_default(),
    }
}

/// The routes drawing wire `w`: those with an end on either of its connection points, in ID
/// order (through the index).
pub fn routes_of_wire(doc: &Document, w: WireId) -> Vec<RouteId> {
    let Some(wire) = doc.wires().get(&w) else { return Vec::new() };
    let mut v: Vec<RouteId> = wire.ends.iter().flat_map(|t| doc.routes_at(*t)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The route drawing wire `w` on `page`: the line its core runs along, else the one running straight between its two points when
/// there is one, else the first of [`routes_of_wire`] there.
pub fn route_of_wire_on(doc: &Document, w: WireId, page: PageId) -> Option<RouteId> {
    let ends = doc.wires().get(&w)?.ends;
    let here: Vec<RouteId> = routes_of_wire(doc, w).into_iter().filter(|r| doc.routes().get(r).is_some_and(|x| x.page == page)).collect();
    let own = here.iter().copied().find(|r| doc.cores_along(*r).any(|(_, _, o)| o == w));
    let direct = here.iter().copied().find(|r| doc.routes().get(r).is_some_and(|x| ends.iter().all(|t| x.ends.contains(&RouteEnd::Point(*t)))));
    own.or(direct).or_else(|| here.first().copied())
}

/// Where connection point `t` is drawn as a route end: (page, point) of every route end landing
/// on it, in route ID order (through the index).
pub(crate) fn drawn_ends_at(doc: &Document, t: ConnectionPointId) -> Vec<(PageId, Pt)> {
    let mut out = Vec::new();
    for r in doc.routes_at(t) {
        let Some(route) = doc.routes().get(&r) else { continue };
        for (p, e) in [route.points.first(), route.points.last()].into_iter().zip(route.ends) {
            if let Some(p) = p
                && e == RouteEnd::Point(t)
            {
                out.push((route.page, *p));
            }
        }
    }
    out
}

/// The pages wire `w` is drawn on (see [`routes_of_wire`]).
pub fn wire_pages(doc: &Document, w: WireId) -> BTreeSet<PageId> {
    routes_of_wire(doc, w).into_iter().filter_map(|r| doc.routes().get(&r).map(|x| x.page)).collect()
}

/// The connection points `route` lands on, and those of each route it ends on (a T, one level).
pub(crate) fn route_points(doc: &Document, route: &ecad_model::Route) -> Vec<ConnectionPointId> {
    let mut out: Vec<ConnectionPointId> = route.points_landed().collect();
    for on in route.ends.iter().filter_map(|e| e.route()) {
        if let Some(r) = doc.routes().get(&on) {
            out.extend(r.points_landed());
        }
    }
    out
}

/// Whether a wire on connection point `t` carries a potential: a line that runs on from there with a free end is a
/// supply's feed, not an open end.
pub(crate) fn feeds(doc: &Document, t: ConnectionPointId) -> bool {
    doc.ends_at(t).iter().any(|(w, _)| doc.wires().get(w).is_some_and(|x| x.potential.is_some()))
}

/// The nearest point to `p` on segment `a`-`b`, and its distance.
pub(crate) fn on_segment(p: Pt, a: Pt, b: Pt) -> (Pt, f64) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let q = Pt::new(a.x + t * dx, a.y + t * dy);
    (q, q.dist(p))
}

/// A route found under a point: the route, the segment index and the point on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnRoute {
    pub route: RouteId,
    pub segment: usize,
    pub at: Pt,
}

/// Where a terminal placed at `at` lands on a route, or `None` when `at` is on no route (or on a
/// route's free end): it is then placed on its own.
pub fn landing_point(doc: &Document, page: PageId, at: Pt) -> Option<OnRoute> {
    let on = route_at(doc, page, at, on_wire(doc), None)?;
    let route = doc.routes().get(&on.route)?;
    let [first, last] = route.end_points()?;
    for (p, e) in [first, last].into_iter().zip(route.ends) {
        if p.near(on.at, on_wire(doc)) && e == RouteEnd::Free {
            return None;
        }
    }
    Some(on)
}

/// The route on `page` passing within `tol` of `p` (the nearest; never `except`), with the point
/// snapped to a route vertex within `tol`. Reads the page's routes through the index.
pub fn route_at(doc: &Document, page: PageId, p: Pt, tol: f64, except: Option<RouteId>) -> Option<OnRoute> {
    let mut best: Option<(f64, OnRoute)> = None;
    for r in doc.routes_on(page) {
        if Some(r) == except {
            continue;
        }
        let Some(v) = doc.routes().get(&r).map(|x| &x.points) else { continue };
        let (first, last) = (v.first().copied(), v.last().copied());
        for (i, w) in v.windows(2).enumerate() {
            let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
            let (q, d) = on_segment(p, *a, *b);
            // Hostile geometry (an overflowing segment) gives NaN: never a route there.
            if !(d <= tol && q.is_finite()) {
                continue;
            }
            // A route's interior wins over another route's end at the same point.
            let at_end = first.is_some_and(|f| f.near(q, tol)) || last.is_some_and(|l| l.near(q, tol));
            let d = if at_end { d + tol } else { d };
            if best.is_none_or(|(bd, _)| d < bd) {
                let at = v.iter().copied().find(|x| x.near(q, tol)).unwrap_or(q);
                best = Some((d, OnRoute { route: r, segment: i, at }));
            }
        }
    }
    best.map(|(_, w)| w)
}

/// A route split in two at a point.
#[derive(Debug, Clone)]
pub struct Split {
    pub ops: Vec<Op>,
    /// The route, which keeps its first end and its points up to the split.
    pub route: RouteId,
    /// The new second part, from the split to the route's old last end.
    pub new: RouteId,
    /// The second part's item.
    pub new_item: ItemId,
}

/// Plan splitting route `on.route` at `on.at`: the route keeps
/// its first end and ends on `first` (an end and the point it is drawn to); a new route starts on
/// `second` and keeps the old last end. Routes landing on the second part land on the new route.
/// The returned ops add the new route; the changes to existing routes (the route itself, and the routes teed onto it)
/// go to `edits`, so that splits planned together change a route they share once: a wire teed onto two wires that
/// are both split is one edit, not two recording the same value. The caller adds `edits.ops()` after every split's
/// ops.
///
/// # Errors
/// No such route, or the point at one of its ends.
pub(crate) fn plan_split_in(
    doc: &Document, ids: &mut IdAllocator, on: &OnRoute, first: (RouteEnd, Pt), second: (RouteEnd, Pt), edits: &mut RouteEdits<'_>,
) -> Result<Split, CmdError> {
    let r = on.route;
    let route = doc.routes().get(&r).ok_or(CmdError::NotFound(Noun::Wire))?;
    let v = &route.points;
    let [a, b] = route.end_points().ok_or(CmdError::refused("empty route"))?;
    if on.at.near(a, on_wire(doc)) || on.at.near(b, on_wire(doc)) {
        return Err(CmdError::refused("That is the end of the wire. Click along the wire, away from its ends, or on empty space."));
    }
    let seg = on.segment;
    let mut keep: Vec<Pt> = v.get(..=seg).unwrap_or_default().to_vec();
    let mut rest: Vec<Pt> = v.get(seg + 1..).unwrap_or_default().to_vec();
    if keep.last().is_some_and(|p| p.near(on.at, 1e-9)) {
        keep.pop();
    }
    if rest.first().is_some_and(|p| p.near(on.at, 1e-9)) {
        rest.remove(0);
    }
    // A corner under an end is that end.
    keep.pop_if(|p| p.near(first.1, 1e-9));
    if rest.first().is_some_and(|p| p.near(second.1, 1e-9)) {
        rest.remove(0);
    }
    keep.push(first.1);
    rest.insert(0, second.1);
    let style = route_item(doc, r).map(|(_, _, i)| i.style.clone()).ok_or(CmdError::refused("The wire has no drawing on this page."))?;
    let (new, new_item, mut ops) = add_route(ids, route.page, style, rest, [second.0, route.ends[1]]);
    // Its number is drawn as it was on both parts.
    if let Some(Op::AddRoute { route: part, .. }) = ops.first_mut() {
        part.label_form = route.label_form;
    }
    let split_at = route.along(on.at).map_or(0.0, |(s, _)| s);
    // The routes landing on the second part land on the new route.
    for t in doc.tees_of(r).collect::<Vec<_>>() {
        if let Some(x) = edits.get(t) {
            for e in x.ends.iter_mut() {
                if let RouteEnd::On { route: h, at } = *e
                    && h == r
                    && route.along(at).is_some_and(|(s, _)| s > split_at)
                {
                    *e = RouteEnd::On { route: new, at };
                }
            }
        }
    }
    if let Some(x) = edits.get(r) {
        x.points = keep;
        x.ends[1] = first.0;
    }
    Ok(Split { ops, route: r, new, new_item })
}

/// The pages (in page order) where `conductor` has a route ([`wire_pages`]).
pub fn route_pages(doc: &Document, conductor: WireId) -> Vec<PageId> {
    let on = wire_pages(doc, conductor);
    doc.page_order().iter().copied().filter(|p| on.contains(p)).collect()
}

/// The point at end `e` of route `r`.
pub(crate) fn end_point(doc: &Document, r: RouteId, e: End) -> Option<Pt> {
    let v = &doc.routes().get(&r)?.points;
    match e {
        End::A => v.first().copied(),
        End::B => v.last().copied(),
    }
}

/// The index of end `e` in a route's `ends`.
pub(crate) fn end_index(e: End) -> usize {
    match e {
        End::A => 0,
        End::B => 1,
    }
}
