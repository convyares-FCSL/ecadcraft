//! Which of several devices opens first when they carry too much alike.
//!
//! # Semantics
//! - Two within 1 % of each other are alike: the rest is rounding of the calculation.
//! - Of those alike the one furthest from what feeds it opens, counted in wires and closed ways: the one nearest the load.
//! - Of those as far, the first in the circuit. A drawing is read in the order of its pages ([`super::super::read`]), so that the same
//!   drawing made anew gives the same answer.

use std::collections::VecDeque;

use super::super::model::{Kind, Point};
use super::Run;

/// From this part of the worst one another is as bad.
const ALIKE: f64 = 0.99;

impl Run {
    /// The device that opens first of `all`, each with how bad it is for it. `None`: there are none.
    pub(super) fn first_to_open(&self, all: &[(usize, f64)]) -> Option<usize> {
        let worst = all.iter().map(|(_, bad)| *bad).max_by(f64::total_cmp)?;
        let mut alike = all.iter().filter(|(_, bad)| *bad >= ALIKE * worst).map(|(device, _)| *device);
        let first = alike.next()?;
        let others: Vec<usize> = alike.collect();
        if others.is_empty() {
            return Some(first);
        }
        let far = self.far_from_supplies();
        let far_of = |device: usize| {
            // A supply is where the counting begins, whatever contact it has.
            let made = self.circuit.devices.get(device).filter(|d| !matches!(d.kind, Some(Kind::Supply(_))));
            let ways = made.map(|d| d.ways.as_slice()).unwrap_or_default();
            ways.iter().flat_map(|w| w.ends).filter_map(|p| far.get(p).copied().flatten()).min().unwrap_or(0)
        };
        let furthest = |best: usize, next: usize| if (far_of(next), best) > (far_of(best), next) { next } else { best };
        Some(others.into_iter().fold(first, furthest))
    }

    /// How many wires and closed ways lie between each point and the nearest one a supply comes out at. `None`: no supply comes to it.
    fn far_from_supplies(&self) -> Vec<Option<u32>> {
        let mut beside: Vec<Vec<(Point, u32)>> = vec![Vec::new(); self.circuit.points];
        let wires = self.circuit.wires.iter().enumerate().filter(|(i, _)| self.cut.get(*i) != Some(&true)).map(|(_, w)| (w.ends, 1));
        let devices = self.circuit.devices.iter().zip(&self.parts);
        let ways = devices.flat_map(|(d, part)| d.ways.iter().filter(|w| part.closes(w)).map(|w| (w.ends, 1)));
        for ([a, b], length) in wires.chain(ways).chain(self.circuit.joins.iter().map(|ends| (*ends, 0))) {
            for (from, to) in [(a, b), (b, a)] {
                if let Some(at) = beside.get_mut(from) {
                    at.push((to, length));
                }
            }
        }
        let outputs = self.circuit.devices.iter().filter_map(|d| if let Some(Kind::Supply(s)) = &d.kind { Some(s.output) } else { None });
        let drives = self.circuit.devices.iter().filter_map(|d| if let Some(Kind::Drive(x)) = &d.kind { Some(x.output) } else { None });
        let lines = self.circuit.mains.iter().flat_map(|m| &m.lines).map(|l| l.point);
        let mut far: Vec<Option<u32>> = vec![None; self.circuit.points];
        let mut next: VecDeque<(Point, u32)> = lines.chain(outputs.flatten()).chain(drives.flatten()).map(|p| (p, 0)).collect();
        // The nearest first: what a join leads to is as near as the point itself.
        while let Some((point, length)) = next.pop_front() {
            let Some(at) = far.get_mut(point).filter(|at| at.is_none()) else { continue };
            *at = Some(length);
            for (to, more) in beside.get(point).into_iter().flatten() {
                if *more == 0 { next.push_front((*to, length)) } else { next.push_back((*to, length + more)) }
            }
        }
        far
    }
}
