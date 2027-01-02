//! Why a load or a coil has no voltage.
//!
//! # Semantics
//! - It is asked at one moment and changes nothing. One that has a voltage has no answer here, whatever it makes of it: too little,
//!   the wrong sort and broken are notices.
//! - A **pole** is where a live source comes out: a line or the return of a mains that is there, either side of a supply that gives, a phase of a
//!   drive that runs.
//!   Each side of the device is followed through closed ways and whole wires, and on through what is open or cut, to the nearest
//!   pole that would give it a voltage. What is in the way there is the answer.
//! - **Nearest** is with the fewest things to close: two contacts one after the other are both in the way, and so are two side by
//!   side. A longer way round, by more open contacts, is left out.
//! - Another load is no way through, so of two loads in series each is asked about its own two sides.
//! - **What nothing is known of** ([`Circuit::not_known`]) is looked at last: when nothing that is open or cut would bring a supply, and
//!   one can come through such a device, that device is the answer.
//! - A supply that gives nothing is no pole. What hangs on it has no supply, and the supply itself can be asked why.
//!
//! - **A test pulse that is not the one expected** is why a safety relay, a slot's input or a drive is off with a voltage there
//!   ([`Run::wrong_pulses`]).
//!
//! [`Circuit::not_known`]: super::super::model::Circuit::not_known

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::WireId;

use super::super::gaps::{gaps, points_of};
use super::super::model::{Kind, Part, Point, Thing, Transmitter, Volts, Wired};
use super::super::solve::CLEAR_VOLTS;
use super::parts::Standing;
use super::{MainsPart, Run, What};

/// The most things said to be in the way.
const MOST: usize = 5;

/// Why a device has no voltage. What is in the way is in order from the live side, at most five things.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// No supply comes to either side, and nothing that is open or cut would bring one.
    NoSupply,
    /// Something is open between the supply and it.
    FeedOpen { open: Vec<Open> },
    /// The supply comes to one side, and the other does not get back. Empty: it goes nowhere, or not to the return of that supply.
    ReturnOpen { open: Vec<Open> },
}

/// Something that lets no current through at this moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Open {
    /// A way, by its place in its device.
    Way { device: Part, way: usize },
    /// A wire that is cut.
    Wire(WireId),
    /// A device, or a part of one, that nothing is known of: the way goes through it.
    NotKnown(Part),
}

impl Why {
    /// What is in the way.
    pub fn open(&self) -> &[Open] {
        match self {
            Why::NoSupply => &[],
            Why::FeedOpen { open } | Why::ReturnOpen { open } => open,
        }
    }
}

impl Run {
    /// What is wrong at this moment with the test pulses that come to a safety relay, a drive, a slot of a PLC or one input of that. Of a safety
    /// relay in fault, that too.
    pub fn wrong_pulses(&self, thing: Thing) -> Vec<What> {
        let (Thing::Part(part) | Thing::Input(part, _)) = thing else { return Vec::new() };
        let of_it = |channel: u32| if let Thing::Input(_, own) = thing { own == channel } else { true };
        match self.parts.get(part.0) {
            Some(Standing::Card(card)) => card.wrong_pulses(&self.solution).filter(|(n, _)| of_it(*n)).map(|(_, what)| what).collect(),
            Some(Standing::Safety(safety)) => safety.told_of_pulses(&self.solution),
            Some(Standing::Drive(drive)) => drive.wrong_pulses(&self.solution),
            Some(
                Standing::Unknown
                | Standing::Joined
                | Standing::Switch { .. }
                | Standing::Turns { .. }
                | Standing::Sensor(_)
                | Standing::Transmitter(_)
                | Standing::Breaker(_)
                | Standing::Coil(_)
                | Standing::Supply(_)
                | Standing::Load(_)
                | Standing::Release(_),
            )
            | None => Vec::new(),
        }
    }

    /// Why a load, a coil, electronics or the input of a supply has no voltage. `None`: it has one, it stays as it was put without
    /// one, or it is nothing that draws a current.
    pub fn why_off(&self, device: Part) -> Option<Why> {
        let standing = self.parts.get(device.0)?;
        if standing.works(&self.solution, &self.figures) {
            return None;
        }
        let known = self.why_on(device, &Net::of(self, false))?;
        if !known.open().is_empty() {
            return Some(known);
        }
        let through = self.why_on(device, &Net::of(self, true)).filter(|why| !why.open().is_empty());
        Some(through.unwrap_or(known))
    }

    /// The first breaker or disconnect on the way to a device that has no voltage, from the live side, that is off or tripped: before the
    /// supply that feeds it too. `None`: it has a voltage, or no breaker is why.
    pub fn first_breaker_off(&self, device: Part) -> Option<Part> {
        self.breaker_before(device, &mut BTreeSet::new())
    }

    fn breaker_before(&self, device: Part, asked: &mut BTreeSet<Part>) -> Option<Part> {
        if !asked.insert(device) {
            return None;
        }
        let is_breaker =
            |part: &Part| matches!(self.circuit.devices.get(part.0).and_then(|d| d.kind.as_ref()), Some(Kind::Breaker(_) | Kind::Disconnect));
        let of = |open: &Open| if let Open::Way { device, .. } = open { Some(*device).filter(is_breaker) } else { None };
        let why = self.why_off(device)?;
        if let Some(first) = why.open().iter().find_map(of) {
            return Some(first);
        }
        if why != Why::NoSupply {
            return None;
        }
        // What feeds it has nothing itself: the nearest of those that a breaker keeps dead.
        let net = Net::of(self, false);
        let from = points_of(self.circuit.devices.get(device.0)?);
        let reached: Vec<Reach> = from.iter().filter_map(|p| Some(net.reach(net.node(*p)?, &[], BTreeSet::new()))).collect();
        let far = |out: &[Point]| {
            let nodes = out.iter().filter_map(|p| net.node(*p));
            nodes.filter_map(|node| reached.iter().filter_map(|reach| reach.far.get(&node)).min()).min().copied()
        };
        let feeds = self.circuit.devices.iter().enumerate().filter_map(|(i, d)| match &d.kind {
            Some(Kind::Supply(supply)) => Some((far(&supply.output)?, Part(i))),
            Some(Kind::Drive(drive)) => Some((far(&drive.output)?, Part(i))),
            Some(
                Kind::Passthrough
                | Kind::Disconnect
                | Kind::Breaker(_)
                | Kind::Hand(_)
                | Kind::Sensor
                | Kind::FedSensor(_)
                | Kind::Transmitter(_)
                | Kind::Coil(_)
                | Kind::Impulse(_)
                | Kind::Latching(_)
                | Kind::Timer(_)
                | Kind::SafetyRelay(_)
                | Kind::Card(_)
                | Kind::Load(_)
                | Kind::Release(_),
            )
            | None => None,
        });
        let mut feeds: Vec<(usize, Part)> = feeds.collect();
        feeds.sort_unstable();
        feeds.into_iter().find_map(|(_, feed)| self.breaker_before(feed, asked))
    }

    fn why_on(&self, device: Part, net: &Net<'_>) -> Option<Why> {
        match self.circuit.devices.get(device.0)?.kind.as_ref()? {
            Kind::Coil(coil) | Kind::Impulse(coil) => net.two(coil.ends),
            Kind::Latching(latching) => net.two(latching.set.ends),
            Kind::Timer(timer) => net.two(timer.coil.ends),
            Kind::Release(release) => net.two(release.coil.ends),
            Kind::Drive(drive) => match drive.input[..] {
                [a, b] => net.two([a, b]),
                [a, b, c] => net.three([a, b, c]),
                _ => None,
            },
            Kind::FedSensor(feed) | Kind::Transmitter(Transmitter { wired: Wired::Loop(feed) | Wired::Fed { feed, .. }, .. }) => net.two(feed.ends),
            Kind::Transmitter(Transmitter { wired: Wired::Thermometer(_), .. }) => None,
            Kind::SafetyRelay(relay) => net.two(relay.feed.ends),
            Kind::Card(card) => net.two(card.feed?.ends),
            Kind::Supply(supply) => net.two(supply.input?),
            Kind::Load(load) => match load.ends[..] {
                [a, b] => net.two([a, b]),
                [u, v, w] => net.three([u, v, w]),
                [u1, v1, w1, u2, v2, w2] => net.six([u1, v1, w1], [u2, v2, w2]),
                _ => None,
            },
            Kind::Passthrough | Kind::Disconnect | Kind::Breaker(_) | Kind::Hand(_) | Kind::Sensor => None,
        }
    }
}

/// The nodes of a circuit with what is open between them.
struct Net<'r> {
    run: &'r Run,
    /// The node of each pole, with a point on it.
    poles: BTreeMap<usize, Point>,
    open: BTreeMap<usize, Vec<(usize, Open)>>,
}

/// How far each node is from one of them, in open things.
struct Reach {
    from: usize,
    /// Where a search ends, beside the poles.
    ends: BTreeSet<usize>,
    far: BTreeMap<usize, usize>,
}

/// What is in the way to something, by how many open things lie before it.
type InTheWay = Vec<(usize, Open)>;

impl<'r> Net<'r> {
    /// The gaps ([`super::super::gaps`]) are among what is open when it is to go `through` them.
    fn of(run: &'r Run, through: bool) -> Net<'r> {
        let node = |p: &Point| Some((run.solution.node(*p)?, *p));
        let mains = run.circuit.mains.iter().zip(&run.mains).filter(|(_, part)| **part == MainsPart::There);
        let mains = mains.flat_map(|(m, _)| m.lines.iter().map(|line| line.point));
        let supplies = run.circuit.devices.iter().zip(&run.parts).filter_map(|(device, part)| {
            let (Some(Kind::Supply(made)), Standing::Supply(s)) = (&device.kind, part) else { return None };
            s.gives.then_some(made.output)
        });
        let drives = run.circuit.devices.iter().zip(&run.parts).filter_map(|(device, part)| {
            let (Some(Kind::Drive(made)), Standing::Drive(d)) = (&device.kind, part) else { return None };
            d.gives().map(|_| made.output)
        });
        let poles = mains.chain(supplies.flatten()).chain(drives.flatten()).filter_map(|p| node(&p)).collect();

        let cut = run.circuit.wires.iter().zip(&run.cut).filter(|(_, cut)| **cut).map(|(w, _)| (w.ends, Open::Wire(w.id)));
        let ways = run.circuit.devices.iter().zip(&run.parts).enumerate().flat_map(|(d, (device, part))| {
            let open = device.ways.iter().enumerate().filter(|(_, way)| !part.closes(way));
            open.map(move |(way, made)| (made.ends, Open::Way { device: Part(d), way }))
        });
        let mut open: BTreeMap<usize, Vec<(usize, Open)>> = BTreeMap::new();
        let gaps = if through { gaps(&run.circuit) } else { Vec::new() };
        let not_known = gaps.iter().flat_map(|gap| gap.pairs().map(|ends| (ends, Open::NotKnown(gap.part))));
        for ([a, b], what) in cut.chain(ways).chain(not_known) {
            if let (Some((a, _)), Some((b, _))) = (node(&a), node(&b))
                && a != b
            {
                open.entry(a).or_default().push((b, what));
                open.entry(b).or_default().push((a, what));
            }
        }
        Net { run, poles, open }
    }

    fn node(&self, point: Point) -> Option<usize> {
        self.run.solution.node(point)
    }

    /// Whether a pole has a voltage against its return.
    fn is_hot(&self, pole: usize) -> bool {
        self.poles.get(&pole).is_some_and(|p| self.run.is_live(*p))
    }

    /// The poles with a voltage between them and `pole`.
    fn against(&self, pole: usize) -> impl Iterator<Item = usize> {
        let point = self.poles.get(&pole).copied();
        let clear = move |other: Point| point.and_then(|p| self.run.between(p, other)).is_some_and(|v: Volts| v.size() >= CLEAR_VOLTS);
        self.poles.iter().filter(move |(_, p)| clear(**p)).map(|(node, _)| *node)
    }

    /// Searches from `from`, not through `shut`, and no further than a pole or one of `ends`.
    fn reach(&self, from: usize, shut: &[usize], ends: BTreeSet<usize>) -> Reach {
        let mut reach = Reach { from, ends, far: BTreeMap::from([(from, 0)]) };
        let mut next = VecDeque::from([(from, 0)]);
        while let Some((node, far)) = next.pop_front() {
            if self.poles.contains_key(&node) || reach.ends.contains(&node) {
                continue;
            }
            for (to, _) in self.open.get(&node).into_iter().flatten() {
                if !shut.contains(to) && !reach.far.contains_key(to) {
                    reach.far.insert(*to, far + 1);
                    next.push_back((*to, far + 1));
                }
            }
        }
        reach
    }

    /// Everything open on the shortest ways from `to` back to where the search began.
    fn between(&self, reach: &Reach, to: usize) -> InTheWay {
        let mut out = Vec::new();
        let mut here = BTreeSet::from([to]);
        let all = reach.far.get(&to).copied().unwrap_or(0);
        for left in (0..all).rev() {
            let mut next = BTreeSet::new();
            for (node, what) in here.iter().flat_map(|n| self.open.get(n)).flatten() {
                let through = !self.poles.contains_key(node) && !reach.ends.contains(node);
                if reach.far.get(node) == Some(&left) && (*node == reach.from || through) {
                    out.push((all - left, *what));
                    next.insert(*node);
                }
            }
            here = next;
        }
        out
    }

    /// What is open to the nearest of `to`, and to others as near.
    fn to_nearest(&self, reach: &Reach, to: impl Iterator<Item = usize>) -> InTheWay {
        let to: Vec<(usize, usize)> = to.filter_map(|node| Some((*reach.far.get(&node)?, node))).collect();
        let least = to.iter().map(|(far, _)| *far).min();
        to.iter().filter(|(far, _)| Some(*far) == least).flat_map(|(_, node)| self.between(reach, *node)).collect()
    }

    fn hot(&self) -> impl Iterator<Item = usize> {
        self.poles.keys().copied().filter(|pole| self.is_hot(*pole))
    }

    /// Of something between two points.
    fn two(&self, ends: [Point; 2]) -> Option<Why> {
        if self.run.between(ends[0], ends[1]).is_some_and(|v| v.size() >= CLEAR_VOLTS) {
            return None;
        }
        let [a, b] = [self.node(ends[0])?, self.node(ends[1])?];
        let (from_a, from_b) = (self.reach(a, &[b], BTreeSet::new()), self.reach(b, &[a], BTreeSet::new()));
        // The pairs of poles that would give it a voltage, one for each side.
        let mut pairs: Vec<(usize, usize, usize)> = Vec::new();
        for pole in self.poles.keys() {
            let Some(far_a) = from_a.far.get(pole) else { continue };
            pairs.extend(self.against(*pole).filter_map(|other| Some((far_a + from_b.far.get(&other)?, *pole, other))));
        }
        let least = pairs.iter().map(|(far, ..)| *far).min();
        let (mut feed, mut back, mut is_return) = (Vec::new(), Vec::new(), false);
        for (_, x, y) in pairs.into_iter().filter(|(far, ..)| Some(*far) == least) {
            let (to_a, to_b) = (self.between(&from_a, x), self.between(&from_b, y));
            is_return |= (to_a.is_empty() && self.is_hot(x)) || (to_b.is_empty() && self.is_hot(y));
            let (first, second) = if self.is_hot(x) { (to_a, to_b) } else { (to_b, to_a) };
            feed.extend(first);
            back.extend(second);
        }
        if least.is_some() {
            // The way back is met from the device, which has the voltage.
            let open = few(in_order(feed).into_iter().chain(in_order(back).into_iter().rev()));
            return Some(if is_return { Why::ReturnOpen { open } } else { Why::FeedOpen { open } });
        }
        if self.is_hot(a) || self.is_hot(b) {
            return Some(Why::ReturnOpen { open: Vec::new() });
        }
        // The other side goes nowhere, but that is not all.
        let open = [&from_a, &from_b].into_iter().flat_map(|reach| self.to_nearest(reach, self.hot())).collect();
        Some(feed_open(open))
    }

    /// Of a load over three phases: what is open to each point with no phase on it.
    fn three(&self, ends: [Point; 3]) -> Option<Why> {
        let [u, v, w] = ends;
        let nodes = [self.node(u)?, self.node(v)?, self.node(w)?];
        let missing: Vec<usize> = nodes.into_iter().filter(|n| !self.poles.contains_key(n)).collect();
        if missing.is_empty() {
            return None;
        }
        let to = |from: &usize| {
            let others: Vec<usize> = nodes.into_iter().filter(|n| n != from).collect();
            self.to_nearest(&self.reach(*from, &others, BTreeSet::new()), self.hot())
        };
        let open: InTheWay = missing.iter().flat_map(to).collect();
        // Another phase is there, and this one comes from nowhere.
        if open.is_empty() && missing.len() < nodes.len() {
            return Some(Why::ReturnOpen { open: Vec::new() });
        }
        Some(feed_open(open))
    }

    /// Of a motor with six ends: as of three phases, and then each far end, which needs another phase or both other far ends.
    fn six(&self, near: [Point; 3], far: [Point; 3]) -> Option<Why> {
        if let Some(why) = self.three(near) {
            return Some(why);
        }
        let nodes = [self.node(far[0])?, self.node(far[1])?, self.node(far[2])?];
        let mut open = InTheWay::new();
        let mut goes_nowhere = false;
        for (i, (node, near)) in nodes.into_iter().zip(near).enumerate() {
            let near = self.node(near)?;
            let others: BTreeSet<usize> = nodes.into_iter().enumerate().filter(|(j, _)| *j != i).map(|(_, n)| n).collect();
            if self.poles.contains_key(&node) || others.contains(&node) {
                continue;
            }
            goes_nowhere = true;
            let reach = self.reach(node, &[near], others.clone());
            open.extend(self.to_nearest(&reach, self.against(near).chain(others)));
        }
        goes_nowhere.then(|| Why::ReturnOpen { open: few(in_order(open).into_iter().rev()) })
    }
}

fn feed_open(open: InTheWay) -> Why {
    if open.is_empty() { Why::NoSupply } else { Why::FeedOpen { open: few(in_order(open)) } }
}

/// The nearest to the live side first; of several as near, as they were found.
fn in_order(mut open: InTheWay) -> Vec<Open> {
    open.sort_by_key(|(far, _)| *far);
    open.into_iter().map(|(_, what)| what).collect()
}

/// Each once, and not too many.
fn few(open: impl IntoIterator<Item = Open>) -> Vec<Open> {
    let mut said = BTreeSet::new();
    open.into_iter().filter(|what| said.insert(*what)).take(MOST).collect()
}
