//! The lines that meet earth with nothing that leads back to their supply from there.
//!
//! # Semantics
//! - Each line of the mains and the first output of each supply is followed along wires, joins and everything that opens, closed or not, up to
//!   the first point on earth. So a fault made by a button is told before the button is pressed.
//! - Nothing is told where the way back of the same supply is joined to that earth while everything stands as it begins: by a wire, by the
//!   neutral and earth bond, by a contact closed at rest or a breaker. The current then comes back, and trips what is in its way.
//! - A line is called by the potential it has where it meets earth: past a contact it can be another than at its supply.
//! - Two contacts of one device that are never closed together lead nowhere.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::connectivity::wiring::PotentialDef;
use ecad_model::{ConnectionPointId, ConnectionPointOwner, NetKey, PotentialId};

use super::super::model::{Circuit, Kind, MainsLine, Moves, Point, Way};
use super::potentials::carried;
use super::{Doubt, Is, Source};

/// Where a supply gives its current out, and where it comes back.
struct Out {
    line: Is,
    at: Point,
    back: Vec<Point>,
    is_dc: bool,
}

/// A device's way, by the places of both.
type WayAt = (usize, usize);

pub(super) fn earthed(source: &Source<'_>, circuit: &Circuit) -> Vec<Doubt> {
    let doc = &source.doc;
    let ids: Vec<ConnectionPointId> = doc.connection_points().keys().copied().collect();
    let on_earth = earth_points(source);
    if on_earth.is_empty() {
        return Vec::new();
    }
    let lines = |t: ConnectionPointId| -> Vec<PotentialId> {
        let net = doc.connectivity().net_of_connection_point(t);
        carried(doc, net).into_iter().filter(|p| p.may_feed()).map(|p| p.id).collect()
    };
    let is_return = |p: Point| {
        let net = ids.get(p).and_then(|t| doc.connectivity().net_of_connection_point(*t));
        let on = carried(doc, net);
        !on.is_empty() && on.iter().all(|p| p.goes_back())
    };

    let mut fixed: Vec<Vec<Point>> = vec![Vec::new(); circuit.points];
    let mut ways: Vec<Vec<(Point, WayAt)>> = vec![Vec::new(); circuit.points];
    for [a, b] in circuit.wires.iter().map(|w| w.ends).chain(circuit.joins.iter().copied()) {
        link(&mut fixed, a, b, |to| to);
    }
    let mut as_it_begins = fixed.clone();
    for (d, device) in circuit.devices.iter().enumerate().filter(|(_, device)| device.kind.is_some()) {
        for (w, way) in device.ways.iter().enumerate() {
            link(&mut ways, way.ends[0], way.ends[1], |to| (to, (d, w)));
            let is_protected = matches!(device.kind, Some(Kind::Breaker(_) | Kind::Disconnect));
            if way.closed_at_rest || is_protected && way.power {
                link(&mut as_it_begins, way.ends[0], way.ends[1], |to| to);
            }
        }
    }

    let mut out: Vec<Doubt> = Vec::new();
    for Out { line, at, back, is_dc } in outs(circuit, &ids, &lines) {
        let comes_back = joined_to(&back, &as_it_begins);
        let way = |(d, w): WayAt| circuit.devices.get(d).and_then(|device| device.ways.get(w));
        let mut seen: BTreeSet<(Point, Option<WayAt>)> = BTreeSet::new();
        let mut next: VecDeque<(Point, Option<WayAt>, Is)> = VecDeque::from([(at, None, line)]);
        while let Some((point, came, mut line)) = next.pop_front() {
            if !seen.insert((point, came)) {
                continue;
            }
            if let Some(t) = ids.get(point) {
                let own = lines(*t);
                if let Some(first) = own.first().filter(|_| !own.iter().any(|p| Is::Potential(*p) == line)) {
                    line = Is::Potential(*first);
                }
                if on_earth.contains(t) {
                    let doubt = Doubt::OnEarth { line, at: *t, is_dc };
                    if !comes_back.contains(&point) && !out.contains(&doubt) {
                        out.push(doubt);
                    }
                    continue;
                }
            }
            if point != at && is_return(point) {
                continue;
            }
            next.extend(fixed.get(point).into_iter().flatten().map(|to| (*to, came, line)));
            for (to, by) in ways.get(point).into_iter().flatten() {
                let is_shut = came.is_some_and(|came| came.0 == by.0 && way(came).zip(way(*by)).is_some_and(|(a, b)| are_never_both(a, b)));
                if !is_shut {
                    next.push_back((*to, Some(*by), line));
                }
            }
        }
    }
    out
}

fn link<T>(beside: &mut [Vec<T>], a: Point, b: Point, with: impl Fn(Point) -> T) {
    for (from, to) in [(a, b), (b, a)] {
        if let Some(at) = beside.get_mut(from) {
            at.push(with(to));
        }
    }
}

/// Whether two ways of one device are never closed together.
fn are_never_both(a: &Way, b: &Way) -> bool {
    match (a.moves, b.moves) {
        (Moves::InPositions(own), Moves::InPositions(others)) => !own.meets(others),
        (own, others) => own == others && a.closed_at_rest != b.closed_at_rest,
    }
}

/// Everything joined to `from`.
fn joined_to(from: &[Point], beside: &[Vec<Point>]) -> BTreeSet<Point> {
    let mut out: BTreeSet<Point> = from.iter().copied().collect();
    let mut open = from.to_vec();
    while let Some(point) = open.pop() {
        open.extend(beside.get(point).into_iter().flatten().copied().filter(|to| out.insert(*to)));
    }
    out
}

/// Every line that comes in and every supply that is drawn, but for a drive: what it gives has no way back to earth.
fn outs(circuit: &Circuit, ids: &[ConnectionPointId], lines: &dyn Fn(ConnectionPointId) -> Vec<PotentialId>) -> Vec<Out> {
    let mut out = Vec::new();
    for mains in &circuit.mains {
        let (back, live): (Vec<&MainsLine>, Vec<&MainsLine>) = mains.lines.iter().partition(|l| l.volts.size() == 0.0);
        let back: Vec<Point> = back.into_iter().map(|l| l.point).collect();
        out.extend(live.into_iter().map(|l| Out { line: Is::Potential(l.potential), at: l.point, back: back.clone(), is_dc: l.volts.dc != 0.0 }));
    }
    for device in &circuit.devices {
        if let Some(Kind::Supply(supply)) = &device.kind
            && let Some(t) = ids.get(supply.output[0])
        {
            let line = lines(*t).first().map_or(Is::Point(*t), |p| Is::Potential(*p));
            out.push(Out { line, at: supply.output[0], back: vec![supply.output[1]], is_dc: supply.output_dc });
        }
    }
    out
}

/// The connection points on earth: of each net on it those that an arrow of the earth comes to or a wire that carries it, for there a line
/// meets it; else all.
fn earth_points(source: &Source<'_>) -> BTreeSet<ConnectionPointId> {
    let doc = &source.doc;
    let is_earth = |p: &PotentialDef| p.kind.is_some_and(|kind| kind.is_earth());
    let mut out = BTreeSet::new();
    let mut arrows: BTreeMap<NetKey, Vec<ConnectionPointId>> = BTreeMap::new();
    for (t, x) in doc.connection_points().iter().filter(|(_, x)| x.device().is_none()) {
        let arrow = if let ConnectionPointOwner::Aid(aid) = x.owner { doc.aids().get(&aid) } else { None };
        let name = arrow.and_then(|aid| aid.continuation_name());
        if name.and_then(|name| doc.settings().wiring.potential(name.as_str())).is_some_and(is_earth)
            && let Some(net) = doc.connectivity().net_of_connection_point(*t)
        {
            arrows.entry(net).or_default().extend(source.beside(*t));
        }
    }
    for (n, net) in doc.connectivity().nets() {
        if !carried(doc, Some(n)).into_iter().any(is_earth) {
            continue;
        }
        let wires = net.wires.iter().filter_map(|w| doc.wires().get(w));
        let wires = wires.filter(|w| w.potential.and_then(|id| doc.settings().wiring.by_id(id)).is_some_and(is_earth));
        let mut there: Vec<ConnectionPointId> = wires.flat_map(|w| w.ends).chain(arrows.remove(&n).unwrap_or_default()).collect();
        if there.is_empty() {
            there = net.connection_points.iter().copied().collect();
        }
        out.extend(there);
    }
    out
}
