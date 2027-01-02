//! What is dead only because of a device that nothing is known of.
//!
//! # Semantics
//! - A person who looks for why a part of the drawing is dead is told the device to look at, not each thing behind it.
//! - **What could be fed** is all that a source comes to when every contact and breaker is closed. **Behind** a device nothing is known of
//!   is what one of its points leads to in the same way, and what could be fed does not have.
//! - They are told from the supply on: behind one that has a supply can be another, which has the rest.
//! - A device that draws a current is dead behind it when one of its points is there: its feed, or its way back.

use std::collections::{BTreeMap, BTreeSet};

use super::super::gaps::{Gap, gaps};
use super::super::model::{Circuit, Device, Kind, Part, Point, Transmitter, Wired};
use super::super::solve::drawing;
use super::steps::{Step, count};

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
            count(Step::Behind, 1);
            if !but.contains(&p) && out.insert(p) {
                open.extend(self.0.get(p).into_iter().flatten());
            }
        }
        out
    }
}

/// The points that nothing comes to, in the regions that hang together.
struct Regions {
    of: BTreeMap<Point, usize>,
    /// What draws a current in each.
    dead: BTreeMap<usize, Vec<Part>>,
}

impl Regions {
    fn of(circuit: &Circuit, beside: &Beside, reached: &BTreeSet<Point>) -> Regions {
        let mut out = Regions { of: BTreeMap::new(), dead: BTreeMap::new() };
        for start in 0..circuit.points {
            let mut open = vec![start];
            while let Some(p) = open.pop() {
                count(Step::Behind, 1);
                if !reached.contains(&p) && !out.of.contains_key(&p) {
                    out.of.insert(p, start);
                    open.extend(beside.0.get(p).into_iter().flatten());
                }
            }
        }
        for (i, device) in circuit.devices.iter().enumerate() {
            for region in draws_at(device).iter().filter_map(|p| out.of.get(p)) {
                out.dead.entry(*region).or_default().push(Part(i));
            }
        }
        out
    }
}

/// The points between which `device` draws a current.
fn draws_at(device: &Device) -> Vec<Point> {
    let mut out: Vec<Point> = drawing(device).into_iter().flat_map(|(_, pairs)| pairs).flatten().collect();
    if let Some(Kind::Supply(supply)) = &device.kind {
        out.extend(supply.input.into_iter().flatten());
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
    let gaps: Vec<Gap> = gaps(circuit);
    if gaps.is_empty() {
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
    let live = beside.reached(live, &nowhere);
    let mut reached = beside.reached(back, &nowhere);
    reached.extend(&live);

    // What nothing comes to lies in regions that nothing joins, so one that is come to at all is come to whole.
    let regions = Regions::of(circuit, &beside, &reached);
    let mut at: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, gap) in gaps.iter().enumerate() {
        let of: BTreeSet<usize> = gap.all().filter_map(|p| regions.of.get(&p).copied()).collect();
        of.into_iter().for_each(|region| at.entry(region).or_default().push(i));
    }
    let mut left: BTreeSet<usize> = (0..gaps.len()).collect();
    let mut now: BTreeSet<usize> = (0..gaps.len()).filter(|i| gaps.get(*i).is_some_and(|gap| gap.all().any(|p| live.contains(&p)))).collect();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    let mut out = Vec::new();
    loop {
        // Those that a supply comes to; when there is none left, those that have a way back at least.
        if now.is_empty() {
            now = left.iter().copied().filter(|i| gaps.get(*i).is_some_and(|gap| gap.all().any(|p| reached.contains(&p)))).collect();
        }
        if now.is_empty() {
            return out;
        }
        now.iter().for_each(|i| _ = left.remove(i));
        let mut come_to: BTreeSet<usize> = BTreeSet::new();
        for gap in now.iter().filter_map(|i| gaps.get(*i)) {
            let behind: BTreeSet<usize> = gap.points.iter().filter_map(|p| regions.of.get(p).copied()).filter(|r| !taken.contains(r)).collect();
            let dead: BTreeSet<Part> = behind.iter().filter_map(|r| regions.dead.get(r)).flatten().copied().collect();
            count(Step::Behind, 1 + dead.len());
            if !dead.is_empty() {
                out.push(Behind { device: gap.part, dead: dead.into_iter().collect() });
            }
            come_to.extend(behind);
        }
        now = come_to.iter().filter_map(|r| at.remove(r)).flatten().filter(|i| left.contains(i)).collect();
        taken.extend(come_to);
    }
}
