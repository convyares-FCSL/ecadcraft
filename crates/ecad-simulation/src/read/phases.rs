//! Lines that are each typed as one phase, with something between two of them.
//!
//! # Semantics
//! - One phase says nothing of another. Two lines that are each typed as one phase of 230 V are taken for the same one, so there is no voltage
//!   between them, and a motor on three of them stands still. The three are 400 V apart only where a supply of three phases is typed for them.
//! - It is told where that makes a difference: something draws its current between two of those lines, whatever has to close on the way. Lines
//!   that each go to loads with a way back of their own are right as they are.
//! - Two contactors that change two phases over join them on the drawing. What lies between such a place and another line is told all the same.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::PotentialId;

use super::super::model::{Circuit, Kind, Point};
use super::super::solve::drawing;
use super::past::Groups;
use super::steps::{Step, count};
use super::{Doubt, Is};

/// The lines `alike`, each a set that is typed as one phase, that something of `circuit` lies between. `points` says what each point is.
pub(super) fn in_one_phase(circuit: &Circuit, points: &[Is], alike: &[Vec<PotentialId>]) -> Vec<Doubt> {
    if alike.is_empty() {
        return Vec::new();
    }
    let mut one = Groups::new(circuit.points);
    let known = circuit.devices.iter().filter(|d| d.kind.is_some());
    let ways = known.flat_map(|d| d.ways.iter().map(|w| w.ends));
    for ends in circuit.wires.iter().map(|w| w.ends).chain(circuit.joins.iter().copied()).chain(ways) {
        count(Step::Phases, 1);
        one.join(ends);
    }
    // What comes to each place, and those that something else than these lines comes to: a way back above all.
    let mut lines: BTreeMap<usize, BTreeSet<PotentialId>> = BTreeMap::new();
    let mut others: BTreeSet<usize> = BTreeSet::new();
    let is_alike: BTreeSet<PotentialId> = alike.iter().flatten().copied().collect();
    for line in circuit.mains.iter().flat_map(|m| &m.lines) {
        let place = one.of(line.point);
        if is_alike.contains(&line.potential) { _ = lines.entry(place).or_default().insert(line.potential) } else { _ = others.insert(place) }
    }
    let mut out: Vec<Doubt> = Vec::new();
    for device in &circuit.devices {
        let mut pairs: Vec<[Point; 2]> = drawing(device).into_iter().flat_map(|(_, pairs)| pairs).collect();
        if let Some(Kind::Supply(supply)) = &device.kind {
            pairs.extend(supply.input);
        }
        if let Some(Kind::Drive(drive)) = &device.kind {
            pairs.extend(drive.fed_between());
        }
        let mut is_between = |[a, b]: &[Point; 2]| {
            count(Step::Phases, 1);
            let places = [one.of(*a), one.of(*b)];
            let on = places.map(|place| lines.get(&place).filter(|_| !others.contains(&place)));
            places[0] != places[1] && matches!(on, [Some(_), Some(_)])
        };
        let Some([a, b]) = pairs.into_iter().find(|pair| is_between(pair)) else { continue };
        let of: BTreeSet<PotentialId> = [a, b].into_iter().filter_map(|p| lines.get(&one.of(p))).flatten().copied().collect();
        let Some(all) = alike.iter().find(|all| all.iter().filter(|line| of.contains(line)).count() > 1) else { continue };
        let is_said = |doubt: &Doubt| matches!(doubt, Doubt::OnePhase { lines, .. } if lines == all);
        if let (Some(Is::Point(a)), Some(Is::Point(b))) = (points.get(a), points.get(b))
            && !out.iter().any(is_said)
        {
            out.push(Doubt::OnePhase { lines: all.clone(), at: [*a, *b] });
        }
    }
    out
}
