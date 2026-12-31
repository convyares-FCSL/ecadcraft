//! Which test pulses come to where at one moment.
//!
//! # Semantics
//! - A pulse goes over whole wires, joins and closed ways, and through no load. What leads it out of the device that gives it is left out of that:
//!   behind there two pulses of one slot are one supply, and are two all the same.
//! - A point gives its pulse while what leads to it is closed and has a voltage, or while the electronics it comes out of have their supply.
//! - A mains, a supply and a drive that give their voltage are plain supplies: they carry no pulse.

use std::collections::{BTreeMap, BTreeSet};

use super::super::model::{Circuit, Kind, Point};
use super::super::pulses::{Given, Pulse, Sees, lower_first};
use super::network::Joined;
use super::shape::Shape;
use super::{Setting, Solution};

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Carried {
    /// Of each point, a number that all it touches have too.
    touches: Vec<usize>,
    sees: BTreeMap<Point, Sees>,
}

impl Carried {
    /// `None`: nothing in the circuit gives or expects a pulse.
    pub(super) fn of(shape: &Shape, circuit: &Circuit, setting: &Setting, closed: &[bool], solution: &Solution) -> Option<Carried> {
        let pulses = &circuit.pulses;
        if pulses.is_empty() {
            return None;
        }
        let mut joined = Joined::new(circuit.points);
        let mut ways_out: BTreeSet<[Point; 2]> = BTreeSet::new();
        for (((ends, _), _), leads_out) in shape.links.iter().zip(closed).zip(&shape.leads_out).filter(|((_, closed), _)| **closed) {
            if *leads_out { _ = ways_out.insert(lower_first(*ends)) } else { joined.join(ends[0], ends[1]) }
        }
        let touches: Vec<usize> = (0..circuit.points).map(|p| joined.root(p)).collect();
        let is_there = |given: &Given| match given.out_of {
            Some((device, _)) => setting.is_fed(device.0),
            None if given.by.is_empty() => solution.live(given.at),
            None => given.by.iter().any(|ends| ways_out.contains(&lower_first(*ends)) && solution.live(ends[0])),
        };
        let mut came: BTreeMap<usize, Vec<&Pulse>> = BTreeMap::new();
        for given in pulses.gives.iter().filter(|given| is_there(given)) {
            touches.get(given.at).into_iter().for_each(|at| came.entry(*at).or_default().push(&given.pulse));
        }
        // Of each place with a plain supply, whether it is a line of that.
        let mut plain: BTreeMap<usize, bool> = BTreeMap::new();
        for point in supplies(circuit, setting).filter(|p| !pulses.gives.iter().any(|given| given.at == *p)) {
            touches.get(point).into_iter().for_each(|at| *plain.entry(*at).or_default() |= solution.live(point));
        }
        let sees = pulses.expects.iter().filter_map(|(point, expected)| {
            let at = touches.get(*point)?;
            let is_given = pulses.gives.iter().any(|given| !given.pulse.differs(&expected.pulse));
            let came = came.get(at).into_iter().flatten().copied();
            Some((*point, expected.sees(came, plain.get(at).copied(), is_given)))
        });
        Some(Carried { sees: sees.collect(), touches })
    }

    pub(super) fn touch(&self, ends: [Point; 2]) -> bool {
        self.touches.get(ends[0]).is_some_and(|at| self.touches.get(ends[1]) == Some(at))
    }

    pub(super) fn sees(&self, at: Point) -> Option<&Sees> {
        self.sees.get(&at)
    }
}

/// The points at which something that gives its voltage comes out.
fn supplies<'c>(circuit: &'c Circuit, setting: &'c Setting) -> impl Iterator<Item = Point> + 'c {
    let mains = circuit.mains.iter().enumerate().filter(|(m, _)| setting.mains.get(*m).copied().unwrap_or(true));
    let lines = mains.flat_map(|(_, mains)| mains.lines.iter().map(|line| line.point));
    let devices = circuit.devices.iter().enumerate().filter_map(|(d, device)| {
        if let Some(Kind::Supply(supply)) = &device.kind {
            setting.supplies.get(d).copied().unwrap_or(true).then(|| supply.output.to_vec())
        } else if let Some(Kind::Drive(drive)) = &device.kind {
            setting.drives.get(d).copied().flatten().map(|_| drive.output.to_vec())
        } else {
            None
        }
    });
    lines.chain(devices.flatten())
}
