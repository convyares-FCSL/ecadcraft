//! The cable cores a net has no wire for.
//!
//! # Semantics
//! - A net has one wire fewer than its points, so where two cables' cores run between the same two points, or cables join its points in
//!   a ring, one of the cores has no wire between its own cable's two ends.
//! - It shows in one of three ways: the core is on a line that closes a ring and carries no wire; it is listed on another wire of the
//!   net; or its line is there without a core, as the one wire between those points is another cable's.
//! - Lines alone that close a ring, with no cable on them, lack nothing here: they are drawn twice, and wired once.
//! - A net whose order a person chose stays as it is ([`crate::Wire::order_from`]).
//!
//! The cost follows the net. A core on another wire than its own takes one more walk of the net.

use std::collections::{BTreeMap, BTreeSet};

use super::NetData;
use super::wire_order::{Tree, away_from_own_ends, own_two, reached_through, wire_of_route};
use crate::naming::id::{CableId, ConnectionPointId, CoreId, RouteId, WireId};
use crate::objects::route::RouteEnd;
use crate::{CorePosition, Document};

/// A core, or a line, with no wire between its two ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Short {
    /// A core on a line that closes a ring; `ends` is `None` where the line leads to more than two points and the cable's other cores
    /// do not say which are its own.
    Line { cable: CableId, core: CoreId, route: RouteId, ends: Option<[ConnectionPointId; 2]> },
    /// A core listed on another wire of the net than one between its own two ends.
    Listed { cable: CableId, core: CoreId, wire: WireId, ends: [ConnectionPointId; 2] },
    /// A line beside the one core listed between its two points.
    Second { route: RouteId, wire: WireId, ends: [ConnectionPointId; 2] },
}

/// What `net` is short of, in id order.
pub fn one_short(doc: &Document, net: &NetData) -> Vec<Short> {
    let mut out = Vec::new();
    let mut straight: BTreeMap<[ConnectionPointId; 2], RouteId> = BTreeMap::new();
    for r in &net.routes {
        out.extend(on_line(doc, *r));
        out.extend(second(doc, *r, &mut straight));
    }
    out.extend(listed_elsewhere(doc, net));
    out.sort();
    out
}

/// The cores on line `r` when both its ends land and it carries no wire.
fn on_line(doc: &Document, r: RouteId) -> Vec<Short> {
    let cables = doc.cables_on_route(r);
    if cables.is_empty() || wire_of_route(doc, r).is_some() {
        return Vec::new();
    }
    let [one, other] = [0, 1].map(|end| reached_through(doc, r, end));
    if one.is_empty() || other.is_empty() || doc.routes().get(&r).is_none_or(|x| x.ends.contains(&RouteEnd::Free)) {
        return Vec::new();
    }
    let points: BTreeSet<ConnectionPointId> = one.union(&other).copied().collect();
    let two = if let [a, b] = points.iter().copied().collect::<Vec<_>>()[..] { Some([a, b]) } else { own_ends_of_line(doc, r) };
    let on = |cable: CableId| {
        let cores = doc.cables().get(&cable).into_iter().flat_map(|c| &c.cores);
        let here = cores.filter(|m| matches!(m.position, CorePosition::Route { route, .. } if route == r));
        here.map(|m| Short::Line { cable, core: m.id, route: r, ends: two.or_else(|| own_two(doc, cable, m, &points)) }).collect::<Vec<_>>()
    };
    cables.into_iter().flat_map(on).collect()
}

/// The two device points line `r` runs straight between.
fn own_ends_of_line(doc: &Document, r: RouteId) -> Option<[ConnectionPointId; 2]> {
    let [RouteEnd::Point(a), RouteEnd::Point(b)] = doc.routes().get(&r)?.ends else { return None };
    [a, b].iter().all(|t| doc.named_points(*t).is_none()).then_some([a, b])
}

/// Line `r` when the one wire between its two points is a cable's core and has a line of its own: `r` runs straight between the points
/// `straight` has a line for already, or leaves a line at a T and ends on the point that line ends on.
fn second(doc: &Document, r: RouteId, straight: &mut BTreeMap<[ConnectionPointId; 2], RouteId>) -> Option<Short> {
    let ends = match doc.routes().get(&r)?.ends {
        [RouteEnd::Point(a), RouteEnd::Point(b)] => {
            let ends = [a.min(b), a.max(b)];
            if straight.insert(ends, r).is_none() {
                return None;
            }
            ends
        }
        [RouteEnd::Point(p), RouteEnd::On { route, .. }] | [RouteEnd::On { route, .. }, RouteEnd::Point(p)] => match doc.routes().get(&route)?.ends {
            [RouteEnd::Point(a), RouteEnd::Point(b)] if p == a || p == b => [a, b],
            _ => return None,
        },
        _ => return None,
    };
    let wire = doc.ends_at(ends[0]).into_iter().map(|(w, _)| w).find(|w| doc.wires().get(w).is_some_and(|x| x.ends.contains(&ends[1])))?;
    (!doc.cables_of(wire).is_empty()).then_some(Short::Second { route: r, wire, ends })
}

/// The cores of `net` listed between other points than their cable's own two, which other cables' cores join already.
fn listed_elsewhere(doc: &Document, net: &NetData) -> Vec<Short> {
    if net.wires.len() < 2 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut cables: BTreeSet<CableId> = BTreeSet::new();
    let mut away: BTreeSet<WireId> = BTreeSet::new();
    for w in &net.wires {
        cables.extend(doc.cables_of(*w));
    }
    let elsewhere = |cable: CableId| away_from_own_ends(doc, cable, &net.wires).into_iter().map(move |(core, wire, ends)| (cable, core, wire, ends));
    for (cable, core, wire, ends) in cables.into_iter().flat_map(elsewhere) {
        away.insert(wire);
        out.push(Short::Listed { cable, core, wire, ends });
    }
    if out.is_empty() {
        return out;
    }
    let mut joined = Tree::default();
    for w in net.wires.iter().filter(|w| !away.contains(w) && !doc.cables_of(**w).is_empty()) {
        if let Some(x) = doc.wires().get(w) {
            joined.join(x.ends);
        }
    }
    out.retain(|s| matches!(s, Short::Listed { ends: [a, b], .. } if joined.top(*a) == joined.top(*b)));
    out
}
