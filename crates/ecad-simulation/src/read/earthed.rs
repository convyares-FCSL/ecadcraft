//! The lines that meet earth with nothing that leads back to their supply from there.
//!
//! # Semantics
//! - Each line of the mains and the first output of each supply is followed along wires, joins and everything that opens, closed or not, up to
//!   the first point on earth. So a fault made by a button is told before the button is pressed.
//! - Nothing is told where the way back of the same supply is joined to that earth while everything stands as it begins: by a wire, by the
//!   neutral and earth bond, by a contact closed at rest or a breaker. The current then comes back, and trips what is in its way.
//! - **A transformer or another supply of AC with one side of its output on earth** by wires alone has that side for its way back, whichever of
//!   the two is drawn first: what is said of a line is asked of the other side.
//! - A line is called by the potential it has where it meets earth: past a contact it can be another than at its supply.
//! - Two contacts of one device that are never closed together lead nowhere. How a point was come to counts only where that shuts a way on, as in
//!   [`Leads::walk`](super::leads::Leads::walk): so each point is gone through once, and not once for each contact at it.
//! - Only a line that could come to earth is followed. Where many supplies are joined to one that does, by contacts, each of them is followed there.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::connectivity::wiring::PotentialDef;
use ecad_model::{ConnectionPointId, ConnectionPointOwner, NetKey, PotentialId};

use super::super::model::{Circuit, Kind, MainsLine, Moves, Point, Way};
use super::steps::{Step, count};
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
        source.table.carried(net).into_iter().filter(|p| p.may_feed()).map(|p| p.id).collect()
    };
    let is_return = |p: Point| {
        let net = ids.get(p).and_then(|t| doc.connectivity().net_of_connection_point(*t));
        let on = source.table.carried(net);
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

    // What is joined with everything open, by one of its points, and the ways that begin at each.
    let fixed_at = places(&fixed);
    let place = |p: Point| fixed_at.get(p).copied().unwrap_or(p);
    let mut ways_on: BTreeMap<(usize, Point), Vec<&Way>> = BTreeMap::new();
    for (d, device) in circuit.devices.iter().enumerate().filter(|(_, device)| device.kind.is_some()) {
        for (way, end) in device.ways.iter().flat_map(|way| way.ends.map(|end| (way, end))) {
            ways_on.entry((d, place(end))).or_default().push(way);
        }
    }

    // What is joined while everything stands as it begins.
    let as_it_begins = places(&as_it_begins);
    let begins = |p: Point| as_it_begins.get(p).copied().unwrap_or(p);
    let meets = meeting(circuit, &fixed, &ways, |p| {
        if ids.get(p).is_some_and(|t| on_earth.contains(t)) {
            Stop::OnEarth
        } else if is_return(p) {
            Stop::Return
        } else {
            Stop::No
        }
    });

    let mut out: Vec<Doubt> = Vec::new();
    // One that comes to no earth, whatever is closed, needs no walk.
    let earth: BTreeSet<Point> = ids.iter().enumerate().filter(|(_, t)| on_earth.contains(t)).map(|(p, _)| place(p)).collect();
    let outs = outs(circuit, &ids, &lines, |p| earth.contains(&place(p))).into_iter().filter(|x| meets.get(x.at) != Some(&false));
    for Out { line, at, back, is_dc } in outs {
        let comes_back: BTreeSet<Point> = back.iter().map(|p| begins(*p)).collect();
        let way = |(d, w): WayAt| circuit.devices.get(d).and_then(|device| device.ways.get(w));
        let mut seen: BTreeSet<(Point, Option<WayAt>)> = BTreeSet::new();
        let mut next: VecDeque<(Point, Option<WayAt>, Is)> = VecDeque::from([(at, None, line)]);
        while let Some((point, came, mut line)) = next.pop_front() {
            count(Step::Earth, 1);
            if seen.contains(&(point, None)) || !seen.insert((point, came)) {
                continue;
            }
            if let Some(t) = ids.get(point) {
                let own = lines(*t);
                if let Some(first) = own.first().filter(|_| !own.iter().any(|p| Is::Potential(*p) == line)) {
                    line = Is::Potential(*first);
                }
                if on_earth.contains(t) {
                    let doubt = Doubt::OnEarth { line, at: *t, is_dc };
                    if !comes_back.contains(&begins(point)) && !out.contains(&doubt) {
                        out.push(doubt);
                    }
                    continue;
                }
            }
            if point != at && is_return(point) {
                continue;
            }
            let could = |to: &Point| meets.get(*to) != Some(&false);
            next.extend(fixed.get(point).into_iter().flatten().filter(|to| could(to)).map(|to| (*to, came, line)));
            for (to, by) in ways.get(point).into_iter().flatten().filter(|(to, _)| could(to)) {
                let is_shut = came.is_some_and(|came| came.0 == by.0 && way(came).zip(way(*by)).is_some_and(|(a, b)| are_never_both(a, b)));
                if !is_shut {
                    let shuts = |own: &Way| ways_on.get(&(by.0, place(*to))).into_iter().flatten().any(|on| are_never_both(own, on));
                    next.push_back((*to, Some(*by).filter(|by| way(*by).is_some_and(shuts)), line));
                }
            }
        }
    }
    out
}

/// Of each point one that stands for all that it is joined to.
fn places(beside: &[Vec<Point>]) -> Vec<Point> {
    let mut out: Vec<Option<Point>> = vec![None; beside.len()];
    for start in 0..beside.len() {
        let mut open = vec![start];
        while let Some(point) = open.pop() {
            count(Step::Earth, 1);
            if let Some(place @ None) = out.get_mut(point) {
                *place = Some(start);
                open.extend(beside.get(point).into_iter().flatten());
            }
        }
    }
    out.into_iter().enumerate().map(|(point, place)| place.unwrap_or(point)).collect()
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

/// Whether a line is followed on from a point.
#[derive(Clone, Copy, PartialEq)]
enum Stop {
    No,
    OnEarth,
    Return,
}

/// Of each point whether a line from there could come to one on earth. One that stops a line itself can always be where it begins.
fn meeting(circuit: &Circuit, fixed: &[Vec<Point>], ways: &[Vec<(Point, WayAt)>], stops: impl Fn(Point) -> Stop) -> Vec<bool> {
    let stops: Vec<Stop> = (0..circuit.points).map(stops).collect();
    let stop = |p: Point| stops.get(p).copied().unwrap_or(Stop::No);
    let mut out: Vec<bool> = stops.iter().map(|stop| *stop != Stop::No).collect();
    // Back from the earth, over all that lets a line go on.
    let mut open: Vec<Point> = (0..circuit.points).filter(|p| stop(*p) == Stop::OnEarth).collect();
    while let Some(point) = open.pop() {
        let next = fixed.get(point).into_iter().flatten().copied().chain(ways.get(point).into_iter().flatten().map(|(to, _)| *to));
        for to in next {
            count(Step::Earth, 1);
            if let Some(own @ false) = out.get_mut(to) {
                *own = true;
                open.push(to);
            }
        }
    }
    out
}

/// Every line that comes in and every supply that is drawn, but for a drive: what it gives has no way back to earth.
/// `is_on_earth`: whether wires and joins alone join a point to earth.
fn outs(
    circuit: &Circuit, ids: &[ConnectionPointId], lines: &dyn Fn(ConnectionPointId) -> Vec<PotentialId>, is_on_earth: impl Fn(Point) -> bool,
) -> Vec<Out> {
    let mut out = Vec::new();
    for mains in &circuit.mains {
        let (back, live): (Vec<&MainsLine>, Vec<&MainsLine>) = mains.lines.iter().partition(|l| l.volts.size() == 0.0);
        let back: Vec<Point> = back.into_iter().map(|l| l.point).collect();
        out.extend(live.into_iter().map(|l| Out { line: Is::Potential(l.potential), at: l.point, back: back.clone(), is_dc: l.volts.dc != 0.0 }));
    }
    for device in &circuit.devices {
        if let Some(Kind::Supply(supply)) = &device.kind
            && let [first, second] = supply.output
            && let [at, back] = if !supply.output_dc && is_on_earth(first) { [second, first] } else { [first, second] }
            && let Some(t) = ids.get(at)
        {
            let line = lines(*t).first().map_or(Is::Point(*t), |p| Is::Potential(*p));
            out.push(Out { line, at, back: vec![back], is_dc: supply.output_dc });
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
        if name.and_then(|name| source.table.named(name.as_str())).is_some_and(is_earth)
            && let Some(net) = doc.connectivity().net_of_connection_point(*t)
        {
            arrows.entry(net).or_default().extend(source.beside(*t));
        }
    }
    for (n, net) in doc.connectivity().nets() {
        if !source.table.carried(Some(n)).into_iter().any(is_earth) {
            continue;
        }
        let wires = net.wires.iter().filter_map(|w| doc.wires().get(w));
        let wires = wires.filter(|w| w.potential.and_then(|id| source.table.row(id)).is_some_and(is_earth));
        let mut there: Vec<ConnectionPointId> = wires.flat_map(|w| w.ends).chain(arrows.remove(&n).unwrap_or_default()).collect();
        if there.is_empty() {
            there = net.connection_points.iter().copied().collect();
        }
        out.extend(there);
    }
    out
}
