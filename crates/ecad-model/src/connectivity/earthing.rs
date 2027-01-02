//! A return that is joined to earth: one net, whose wires keep the names of both.
//!
//! # Semantics
//! - A net is **earthed** when it carries an earth (`PE`) and a return (`0V`, `N`), by its wires or its arrows, and nothing else. A line
//!   among them is a short circuit and a potential with no kind is not judged: such a net has no sides. A PEN is earth and return
//!   in one, and has no sides either.
//! - Electrically it is one net. Its wires are of two **sides**: those of the return keep its name, number, colour and size, and those of
//!   the earth keep its own.
//! - **A wire's side** is the potential typed on it. With none typed:
//!   - one that ends on an earth point ([`crate::ConnectionPoint::protective_earth`]) is of the earth. So the wire that joins the two
//!     is an earth wire;
//!   - any other is of the return, when that is typed on a wire or an arrow it runs on to without passing an earth point; else of the
//!     earth, when that is; else of the return.
//! - **A point's side:** an earth point is of the earth; any other of the return when a wire of the return lands on it, else of the earth
//!   when one of the earth does; with no wire on it, of what it is joined to inside its device, else of the return.
//! - **Nothing of it is stored,** and no place is asked for where the two meet: a terminal, a wire or a T on the line will do.
//!
//! The cost grows with the one net, once after each edit ([`Kept`]): what asks for every wire of a net goes through it once. A net that is not
//! earthed costs a look at the potentials it carries.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use super::wiring::{NetPotential, PotentialKind, net_potential};
use super::{Contribution, NetData, NetKey, bridged, continuation_key, jumper_bars, name_key};
use crate::Document;
use crate::naming::id::{ConnectionPointId, PotentialId, RouteId, WireId};
use crate::objects::route::RouteEnd;

/// The earths and the returns that a net joins.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Carried {
    earths: BTreeSet<PotentialId>,
    returns: BTreeSet<PotentialId>,
}

impl Carried {
    /// Of `net`, when it is earthed.
    fn of(doc: &Document, net: &NetData) -> Option<Carried> {
        if net.potentials.len() + net.names.len() < 2 {
            return None;
        }
        let table = &doc.settings.wiring;
        let by_arrows = net.names.iter().filter_map(|name| table.potential(name)).map(|p| p.id);
        let mut out = Carried { earths: BTreeSet::new(), returns: BTreeSet::new() };
        for id in net.potentials.keys().copied().chain(by_arrows) {
            let kind = table.by_id(id)?.kind?;
            match (kind.is_earth(), kind.goes_back()) {
                (true, false) => out.earths.insert(id),
                (false, true) => out.returns.insert(id),
                _ => return None,
            };
        }
        (!out.earths.is_empty() && !out.returns.is_empty()).then_some(out)
    }
}

/// Whether `net` joins a return to earth.
pub fn is_earthed(doc: &Document, net: &NetData) -> bool {
    Carried::of(doc, net).is_some()
}

/// Whether joining the potentials named `a` and `b` earths a return, which is no short circuit.
pub fn earths(doc: &Document, a: &str, b: &str) -> bool {
    let kind = |name: &str| doc.settings.wiring.potential(name).and_then(|p| p.kind);
    let Some((a, b)) = kind(a).zip(kind(b)) else { return false };
    a.is_earth() && b.goes_back() || b.is_earth() && a.goes_back()
}

/// Which potential each wire and each point of an earthed net is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sides {
    carried: Carried,
    wires: BTreeMap<WireId, PotentialId>,
    points: BTreeMap<ConnectionPointId, PotentialId>,
    /// Each side as a net of its own: its wires and points, and its own potential alone.
    parts: BTreeMap<PotentialId, NetData>,
}

/// The sides of the earthed nets that were asked for since the last edit.
#[derive(Default)]
pub(super) struct Kept(Mutex<HashMap<NetKey, Arc<Sides>>>);

impl Kept {
    /// An edit may change any of them.
    pub(super) fn forget(&mut self) {
        self.0.get_mut().unwrap_or_else(PoisonError::into_inner).clear();
    }
}

impl Clone for Kept {
    /// A copy works its own out.
    fn clone(&self) -> Self {
        Kept::default()
    }
}

impl Sides {
    /// Of net `n`, when it is earthed.
    pub fn on(doc: &Document, n: NetKey) -> Option<Arc<Sides>> {
        let net = doc.connectivity().net(n)?;
        Carried::of(doc, net)?;
        let kept = || doc.conn.sides.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = kept().get(&n) {
            return Some(known.clone());
        }
        let found = Arc::new(Sides::worked_out(doc, net)?);
        kept().insert(n, found.clone());
        Some(found)
    }

    /// Of `net`, a net of `doc` or a part of one, when it is earthed.
    pub(super) fn of(doc: &Document, net: &NetData) -> Option<Arc<Sides>> {
        Carried::of(doc, net)?;
        let conn = doc.connectivity();
        let whole = net.first_conductor().and_then(|w| conn.net_of_conductor(w)).filter(|n| conn.net(*n).is_some_and(|x| std::ptr::eq(x, net)));
        match whole {
            Some(n) => Sides::on(doc, n),
            None => Sides::worked_out(doc, net).map(Arc::new),
        }
    }

    fn worked_out(doc: &Document, net: &NetData) -> Option<Sides> {
        let carried = Carried::of(doc, net)?;
        super::wire_order::walked(net.wires.len());
        // Of several earths or returns, the one that most wires carry.
        let most = |of: &BTreeSet<PotentialId>| {
            of.iter().copied().max_by_key(|id| (net.potentials.get(id).copied().unwrap_or_default(), std::cmp::Reverse(*id)))
        };
        let (earth, back) = (most(&carried.earths)?, most(&carried.returns)?);
        let mut wires: BTreeMap<WireId, PotentialId> = BTreeMap::new();
        let mut open: Vec<WireId> = Vec::new();
        for (id, wire) in net.wires.iter().filter_map(|w| Some((*w, doc.wires.get(w)?))) {
            match wire.potential {
                Some(own) => {
                    wires.insert(id, own);
                }
                None if wire.ends.iter().any(|t| is_earth_point(doc, *t)) => {
                    wires.insert(id, earth);
                }
                None => open.push(id),
            }
        }
        if !open.is_empty() {
            let named = beside_arrows(doc, net, &carried);
            let mut typed: BTreeMap<ConnectionPointId, BTreeSet<PotentialId>> = named;
            for (id, side) in &wires {
                for t in doc.wires.get(id).into_iter().flat_map(|w| w.ends) {
                    typed.entry(t).or_default().insert(*side);
                }
            }
            for run in runs(doc, &open) {
                let on: BTreeSet<PotentialId> = run.points.iter().filter_map(|t| typed.get(t)).flatten().copied().collect();
                let own = |of: &BTreeSet<PotentialId>| most(&on.intersection(of).copied().collect());
                let side = own(&carried.returns).or_else(|| own(&carried.earths)).unwrap_or(back);
                wires.extend(run.wires.into_iter().map(|w| (w, side)));
            }
        }
        let mut landed: BTreeMap<ConnectionPointId, PotentialId> = BTreeMap::new();
        for (id, side) in &wires {
            for t in doc.wires.get(id).into_iter().flat_map(|w| w.ends) {
                let here = landed.entry(t).or_insert(*side);
                if carried.earths.contains(here) && carried.returns.contains(side) {
                    *here = *side;
                }
            }
        }
        let mut points = BTreeMap::new();
        for t in &net.connection_points {
            let inside = || joined_inside(doc, *t).into_iter().find_map(|x| landed.get(&x)).copied();
            let arrow = || {
                let aid = doc.connection_points.get(t)?.owner.aid()?;
                let name = continuation_key(doc.aids.get(&aid)?)?;
                doc.settings.wiring.potential(&name).map(|p| p.id)
            };
            let side = if is_earth_point(doc, *t) { Some(earth) } else { landed.get(t).copied().or_else(arrow).or_else(inside) };
            points.insert(*t, side.unwrap_or(back));
        }
        let parts = parts(doc, net, &wires, &points);
        Some(Sides { carried, wires, points, parts })
    }

    /// The potential wire `w` is of.
    pub fn of_wire(&self, w: WireId) -> Option<PotentialId> {
        self.wires.get(&w).copied()
    }

    /// The potential connection point `t` is of.
    pub fn of_point(&self, t: ConnectionPointId) -> Option<PotentialId> {
        self.points.get(&t).copied()
    }

    /// The side wire `w` is of, as a net of its own.
    pub fn part_with(&self, w: WireId) -> Option<&NetData> {
        self.parts.get(self.wires.get(&w)?)
    }

    /// The side connection point `t` is of, as a net of its own.
    pub fn part_at(&self, t: ConnectionPointId) -> Option<&NetData> {
        self.parts.get(self.points.get(&t)?)
    }

    /// Each side as a net of its own.
    pub fn parts(&self) -> impl Iterator<Item = &NetData> {
        self.parts.values()
    }

    /// Where the two meet: the points where a wire of one side lands on the other, and those a device joins inside it.
    pub fn meet_at(&self, doc: &Document) -> BTreeSet<ConnectionPointId> {
        let earth = |p: &PotentialId| self.carried.earths.contains(p);
        let mut out = BTreeSet::new();
        for (w, side) in &self.wires {
            let ends = doc.wires.get(w).into_iter().flat_map(|w| w.ends);
            out.extend(ends.filter(|t| self.points.get(t).is_some_and(|p| earth(p) != earth(side))));
        }
        for (t, side) in self.points.iter().filter(|(_, side)| !earth(side)) {
            let apart = |x: &ConnectionPointId| self.points.get(x).is_some_and(|p| earth(p) != earth(side));
            if doc.connection_points.get(t).is_some_and(|p| p.device().is_some()) && joined_inside(doc, *t).iter().any(apart) {
                out.insert(*t);
            }
        }
        out
    }
}

/// Each side of `net`: its wires, points and names, and its own potential alone.
fn parts(
    doc: &Document, net: &NetData, wires: &BTreeMap<WireId, PotentialId>, points: &BTreeMap<ConnectionPointId, PotentialId>,
) -> BTreeMap<PotentialId, NetData> {
    let mut out: BTreeMap<PotentialId, NetData> = BTreeMap::new();
    for (w, side) in wires {
        let Some(wire) = doc.wires.get(w) else { continue };
        let here = out.entry(*side).or_default();
        here.wires.insert(*w);
        here.count(&Contribution { potential: Some(*side), ..Contribution::of(wire) }, true);
    }
    for (t, side) in points {
        out.entry(*side).or_default().connection_points.insert(*t);
    }
    for name in &net.names {
        if let Some(p) = doc.settings.wiring.potential(name) {
            out.entry(p.id).or_default().names.insert(name.clone());
        }
    }
    out
}

/// The potential wire `w` carries: its net's, and on an earthed net that of its side.
pub fn potential_of_wire(doc: &Document, w: WireId) -> Option<NetPotential> {
    let n = doc.connectivity().net_of_conductor(w)?;
    Some(on_side(doc, doc.connectivity().net(n)?, Sides::on(doc, n).and_then(|sides| sides.of_wire(w))))
}

/// The potential at connection point `t`: its net's, and on an earthed net that of its side.
pub fn potential_at(doc: &Document, t: ConnectionPointId) -> Option<NetPotential> {
    let n = doc.connectivity().net_of_connection_point(t)?;
    Some(on_side(doc, doc.connectivity().net(n)?, Sides::on(doc, n).and_then(|sides| sides.of_point(t))))
}

/// What `read` says of the part of its net that wire `w` is of: its side of an earthed net, else all of it.
pub fn of_part_with<R>(doc: &Document, w: WireId, read: impl FnOnce(&NetData) -> R) -> Option<R> {
    let n = doc.connectivity().net_of_conductor(w)?;
    let sides = Sides::on(doc, n);
    let side = sides.as_ref().and_then(|sides| sides.part_with(w));
    Some(read(side.or_else(|| doc.connectivity().net(n))?))
}

/// What `read` says of the part of its net that connection point `t` is of: its side of an earthed net, else all of it.
pub fn of_part_at<R>(doc: &Document, t: ConnectionPointId, read: impl FnOnce(&NetData) -> R) -> Option<R> {
    let n = doc.connectivity().net_of_connection_point(t)?;
    let sides = Sides::on(doc, n);
    let side = sides.as_ref().and_then(|sides| sides.part_at(t));
    Some(read(side.or_else(|| doc.connectivity().net(n))?))
}

/// What [`net_potential`] says of `net`, or of one potential it carries.
fn on_side(doc: &Document, net: &NetData, side: Option<PotentialId>) -> NetPotential {
    match side {
        Some(id) => net_potential(doc, &NetData { potentials: BTreeMap::from([(id, 1)]), ..NetData::default() }),
        None => net_potential(doc, net),
    }
}

/// Whether point `t` is made for the earth wire.
pub(crate) fn is_earth_point(doc: &Document, t: ConnectionPointId) -> bool {
    doc.connection_points.get(&t).is_some_and(|x| x.protective_earth)
}

/// The points joined to `t` inside its device, and by the jumper bars of its strip.
fn joined_inside(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let mut out = bridged(doc, t);
    out.extend(jumper_bars::linked(doc, t));
    out
}

/// The earth on the far side of the wire between `ends`, where one of them is an earth point and the other is not: the earth typed on a
/// wire that meets that point through its terminal or its strip's jumper bars.
pub(super) fn earth_beyond(doc: &Document, ends: [ConnectionPointId; 2]) -> Option<PotentialId> {
    let [at] = ends.iter().copied().filter(|t| is_earth_point(doc, *t)).collect::<Vec<_>>().try_into().ok()?;
    let typed = |t: ConnectionPointId| {
        let wires = doc.ends_at(t).into_iter().filter_map(|(w, _)| doc.wires.get(&w)?.potential);
        wires.filter(|p| doc.settings.wiring.by_id(*p).and_then(|p| p.kind).is_some_and(PotentialKind::is_earth)).collect::<Vec<_>>()
    };
    std::iter::once(at).chain(joined_inside(doc, at)).flat_map(typed).next()
}

/// Wires that run on from one to the next with no earth point between them.
#[derive(Default)]
struct Run {
    wires: Vec<WireId>,
    /// The points they end at, and those joined to these inside a device.
    points: BTreeSet<ConnectionPointId>,
}

/// The runs of the wires `open`.
fn runs(doc: &Document, open: &[WireId]) -> Vec<Run> {
    let mut left: BTreeSet<WireId> = open.iter().copied().collect();
    let mut out = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut run = Run::default();
        let mut next = vec![first];
        while let Some(w) = next.pop() {
            run.wires.push(w);
            let mut points: Vec<ConnectionPointId> = doc.wires.get(&w).into_iter().flat_map(|w| w.ends).collect();
            while let Some(t) = points.pop() {
                if is_earth_point(doc, t) || !run.points.insert(t) {
                    continue;
                }
                points.extend(joined_inside(doc, t));
                next.extend(doc.ends_at(t).into_iter().map(|(w, _)| w).filter(|w| left.remove(w)));
            }
        }
        out.push(run);
    }
    out
}

/// The points that an arrow of one of the potentials leads to along the lines, each with those potentials.
fn beside_arrows(doc: &Document, net: &NetData, carried: &Carried) -> BTreeMap<ConnectionPointId, BTreeSet<PotentialId>> {
    let mut out: BTreeMap<ConnectionPointId, BTreeSet<PotentialId>> = BTreeMap::new();
    for name in &net.names {
        let Some(id) = doc.settings.wiring.potential(name).map(|p| p.id) else { continue };
        if !carried.earths.contains(&id) && !carried.returns.contains(&id) {
            continue;
        }
        let arrows = doc.continuations_named(&name_key(name));
        let from = arrows.into_iter().flat_map(|a| doc.connection_points_of(a).map(|(t, _)| t).collect::<Vec<_>>());
        let mut lines: Vec<RouteId> = from.flat_map(|t| doc.routes_at(t).collect::<Vec<_>>()).collect();
        let mut seen: BTreeSet<RouteId> = BTreeSet::new();
        while let Some(r) = lines.pop() {
            if !seen.insert(r) {
                continue;
            }
            lines.extend(crate::document::index::referrers(&doc.index.route_tees, &r));
            for end in doc.routes.get(&r).into_iter().flat_map(|x| x.ends) {
                match end {
                    RouteEnd::Point(t) => {
                        out.entry(t).or_default().insert(id);
                    }
                    RouteEnd::On { route, .. } => lines.push(route),
                    RouteEnd::Free => {}
                }
            }
        }
    }
    out
}
