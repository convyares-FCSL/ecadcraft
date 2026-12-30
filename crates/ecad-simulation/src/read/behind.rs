//! What is dead only because of a device that nothing is known of.
//!
//! # Semantics
//! - A person who looks for why a part of the drawing is dead is told the device to look at, not each thing behind it.
//! - **What could be fed** is all that a source comes to when every contact and breaker is closed. **Behind** a device nothing is known of
//!   is what one of its points leads to in the same way, and what could be fed does not have.
//! - They are told from the supply on: behind one that has a supply can be another, which has the rest.
//! - A device that draws a current is dead behind it when one of its points is there: its feed, or its way back.

use std::collections::BTreeSet;

use super::super::gaps::{Gap, gaps};
use super::super::model::{Circuit, Device, Kind, Part, Point, Transmitter, Wired};
use super::super::solve::drawing;

/// A device that nothing is known of, or a part of one, and what is dead because of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Behind {
    pub device: Part,
    /// What draws a current and would have a supply through it, in the order of the circuit.
    pub dead: Vec<Part>,
}

/// The points beside each one: over wires, joins and ways, whether these are closed or not.
struct Beside(Vec<Vec<Point>>);

impl Beside {
    fn of(circuit: &Circuit) -> Beside {
        let mut beside = vec![Vec::new(); circuit.points];
        let ways = circuit.devices.iter().filter(|d| d.kind.is_some()).flat_map(|d| d.ways.iter().map(|w| w.ends));
        for [a, b] in circuit.wires.iter().map(|w| w.ends).chain(circuit.joins.iter().copied()).chain(ways) {
            for (from, to) in [(a, b), (b, a)] {
                if let Some(x) = beside.get_mut(from) {
                    x.push(to);
                }
            }
        }
        Beside(beside)
    }

    /// All that is reached from `from`, but for what is in `but`.
    fn reached(&self, from: impl IntoIterator<Item = Point>, but: &BTreeSet<Point>) -> BTreeSet<Point> {
        let mut out = BTreeSet::new();
        let mut open: Vec<Point> = from.into_iter().collect();
        while let Some(p) = open.pop() {
            if !but.contains(&p) && out.insert(p) {
                open.extend(self.0.get(p).into_iter().flatten());
            }
        }
        out
    }
}

/// The points between which `device` draws a current.
fn draws_at(device: &Device) -> Vec<Point> {
    let mut out: Vec<Point> = drawing(device).into_iter().flat_map(|(_, pairs)| pairs).flatten().collect();
    if let Some(Kind::Supply(supply)) = &device.kind {
        out.extend(supply.input);
    }
    if let Some(Kind::Drive(drive)) = &device.kind {
        out.extend(&drive.input);
    }
    if let Some(Kind::Transmitter(Transmitter { wired: Wired::Loop(feed), .. })) = &device.kind {
        out.extend(feed.ends);
    }
    out
}

/// The devices of `circuit` that nothing is known of and that something is dead behind.
pub(super) fn behind(circuit: &Circuit) -> Vec<Behind> {
    let mut left: Vec<Gap> = gaps(circuit);
    if left.is_empty() {
        return Vec::new();
    }
    let beside = Beside::of(circuit);
    let nowhere = BTreeSet::new();
    let (mut live, mut back): (Vec<Point>, Vec<Point>) = (Vec::new(), Vec::new());
    for line in circuit.mains.iter().flat_map(|m| &m.lines) {
        if line.volts.size() > 0.0 { live.push(line.point) } else { back.push(line.point) }
    }
    for supply in circuit.devices.iter().filter_map(|d| if let Some(Kind::Supply(s)) = &d.kind { Some(s) } else { None }) {
        // Of an AC output neither side is the return.
        live.push(supply.output[0]);
        if supply.output_dc { back.push(supply.output[1]) } else { live.push(supply.output[1]) }
    }
    live.extend(circuit.devices.iter().filter_map(|d| if let Some(Kind::Drive(x)) = &d.kind { Some(x.output) } else { None }).flatten());
    let mut live = beside.reached(live, &nowhere);
    let mut reached = beside.reached(back, &nowhere);
    reached.extend(&live);

    let mut out = Vec::new();
    loop {
        // Those that a supply comes to; when there is none left, those that have a way back at least.
        let from = if left.iter().any(|gap| gap.all().any(|p| live.contains(&p))) { &live } else { &reached };
        let (now, rest): (Vec<Gap>, Vec<Gap>) = left.into_iter().partition(|gap| gap.all().any(|p| from.contains(&p)));
        left = rest;
        if now.is_empty() {
            return out;
        }
        let regions: Vec<BTreeSet<Point>> = now.iter().map(|gap| beside.reached(gap.points.iter().copied(), &reached)).collect();
        for (gap, region) in now.iter().zip(&regions) {
            let is_dead = |d: &Device| draws_at(d).iter().any(|p| region.contains(p));
            let dead: Vec<Part> = circuit.devices.iter().enumerate().filter(|(_, d)| is_dead(d)).map(|(i, _)| Part(i)).collect();
            if !dead.is_empty() {
                out.push(Behind { device: gap.part, dead });
            }
        }
        for region in regions {
            live.extend(&region);
            reached.extend(region);
        }
    }
}
