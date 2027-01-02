//! The volts and amps of a circuit at one moment.
//!
//! # Semantics
//! - Points joined by whole wires, by joins and by closed ways are one **node** and have one voltage. Between the nodes a load
//!   is a resistance worked out from its rating, and a source a voltage behind a milliohm, so a short circuit gives a
//!   huge current but never an endless one.
//! - Each part of the circuit that hangs together has one point at 0 V: the return of a mains in it, else the minus of a supply
//!   in it. With no live source in it, it is dead.
//! - A load over three phases is three equal loads in delta, each line of it drawing its current at its voltage. One with six ends is
//!   the same three, each between its own two ends, wherever those are joined.
//! - A load whose current or voltage is not known counts as one watt. What carries that current too is then not
//!   [complete](Current::complete): it carries at least that much.
//! - The electronics of a sensor, a safety relay or a PLC card are a load where they are fed, and so is each input of a card.
//! - An analogue input is a load too, and the source of a signal gives its voltage or its current ([`signals`]).
//! - A supply draws at its input the power it gives, with nothing lost. When its output is shorted it draws no more than for its
//!   rated current, so the short is not carried over to what feeds it.
//! - A drive gives its motor three phases of its own, a third of a turn apart in the order it is to turn, and draws at its input the power
//!   these have, shared evenly over its phases. They have the full voltage whatever the speed: how the voltage goes down with it is left out.
//! - A point that gives a test pulse out of the electronics of its device is a source of 24 V DC with 1 kΩ in it, so that a short of it takes nothing
//!   else away. What comes to where is in [`carried`].
//! - What a solve needs of the circuit's shape is kept apart ([`shape`]), so that a trial works it out once.
//! - **Of a circuit that was solved before only the parts in which something changed are worked out again** ([`network`]). What it is worked out
//!   from is looked at in full each time, so there is nothing that could be forgotten: it comes to the same as a solve of the whole.
//! - The current of a single wire, join or closed way is what leaves the node beyond it. **Ways side by side** share it ([`shares`]): each closed
//!   way counts as one like the others, so two in parallel have half each. In a ring of wires alone the current is shown going round one side
//!   only, and one link of the ring shows none.
//!
//! Excluded: whether a supply has enough at its input to work, and everything that takes time
//! ([`run`](super::run)).

mod carried;
mod network;
pub(super) mod shape;
mod shares;
pub(super) mod signals;

use std::collections::{BTreeMap, VecDeque};

use super::model::{
    Card, Circuit, Coil, Device, DriveSpeed, Feed, Kind, Latching, Point, Rated, ReadsAt, Release, SafetyRelay, Supply, Timer, Transmitter, Volts,
    Wired,
};
use super::pulses::{Got, Sees};
use super::signals::{Carries, carries};
use carried::Carried;
use ecad_model::objects::plc::AnalogSignal;
use network::{Branch, Joined, Kept, Parts, dot, node_volts, plus, size};
use shape::Shape;
use signals::Loop;

/// What a source has inside it, in siemens: one milliohm.
const SOURCE: f64 = 1000.0;
/// What the input of a supply takes with nothing at its output, in siemens: so little that no amps show, enough to feel a voltage.
const IDLE: f64 = 1e-7;
/// The watts of a load that does not say what it draws, and the volts it has them at when it does not say that either.
const UNKNOWN_WATTS: f64 = 1.0;
const UNKNOWN_VOLTS: f64 = 230.0;
/// What an input of a PLC draws when it does not say, in amperes, and the volts it is made for when it does not say that.
const INPUT_AMPS: f64 = 0.003;
const INPUT_VOLTS: f64 = 24.0;
/// An analogue input for a current, in ohms, and one for a voltage.
pub(super) const CURRENT_INPUT: f64 = 250.0;
const VOLTAGE_INPUT: f64 = 1e6;
/// What a device gives with its test pulses, in volts of DC, and what that source has inside it, in siemens.
const PULSE_VOLTS: f64 = 24.0;
const PULSE_SOURCE: f64 = 0.001;
/// A source is shorted when it sees no more than this, in ohms.
const SHORT_OHMS: f64 = 0.01;
/// Under this a voltage is none: 1 V, less what may be lost in rounding. A loop at 4 mA has just that volt over the 250 ohms of its input.
pub(super) const CLEAR_VOLTS: f64 = 1.0 - 1e-6;
/// Under this a current is none, in amperes.
const NO_AMPS: f64 = 1e-6;

impl Volts {
    fn parts(self) -> Parts {
        [self.ac[0], self.ac[1], self.dc]
    }

    fn of(p: Parts) -> Volts {
        Volts { ac: [p[0], p[1]], dc: p[2] }
    }

    /// Its size, as a meter shows it.
    pub fn size(self) -> f64 {
        size(self.parts())
    }

    /// The size of its AC part.
    pub fn ac_size(self) -> f64 {
        self.ac[0].hypot(self.ac[1])
    }

    /// The sizes of its AC and its DC, when it clearly has both.
    pub(super) fn mixed(self) -> Option<(f64, f64)> {
        let (ac, dc) = (self.ac_size(), self.dc.abs());
        (ac >= CLEAR_VOLTS && dc >= CLEAR_VOLTS).then_some((ac, dc))
    }
}

/// How a circuit stands at one moment. What a list leaves out is as in [`Setting::at_rest`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Setting {
    /// Of each wire, whether it is cut.
    pub cut: Vec<bool>,
    /// Of each device, which of its ways are closed.
    pub closed: Vec<Vec<bool>>,
    /// Of each mains, whether it is there.
    pub mains: Vec<bool>,
    /// Of each device, whether it gives its output, if it is a supply.
    pub supplies: Vec<bool>,
    /// Of each device, how many times its rated current it takes, if it draws any: 0 for one that is burnt out.
    pub takes: Vec<f64>,
    /// Of each device, what each of its sources of a signal gives, in amperes or volts, in the order its kind has them. One that is
    /// left out gives nothing.
    pub gives: Vec<Vec<Option<f64>>>,
    /// Of each device, whether its motor is to turn forward, if it is a drive that gives something. One that is left out gives nothing.
    pub drives: Vec<Option<bool>>,
    /// Of each device, whether its electronics have their supply, so that it gives its test pulses. One that is left out has.
    pub fed: Vec<bool>,
}

impl Setting {
    /// Nothing cut, every way as at rest, every source there, every load whole.
    pub fn at_rest(circuit: &Circuit) -> Setting {
        Setting {
            cut: vec![false; circuit.wires.len()],
            closed: circuit.devices.iter().map(|d| d.ways.iter().map(|w| w.closed_at_rest).collect()).collect(),
            mains: vec![true; circuit.mains.len()],
            supplies: vec![true; circuit.devices.len()],
            takes: vec![1.0; circuit.devices.len()],
            gives: Vec::new(),
            drives: Vec::new(),
            fed: Vec::new(),
        }
    }

    fn is_fed(&self, device: usize) -> bool {
        self.fed.get(device).copied().unwrap_or(true)
    }

    fn is_cut(&self, wire: usize) -> bool {
        self.cut.get(wire).copied().unwrap_or(false)
    }

    fn is_closed(&self, device: usize, way: usize, at_rest: bool) -> bool {
        self.closed.get(device).and_then(|ways| ways.get(way)).copied().unwrap_or(at_rest)
    }
}

/// Which way the current goes through a link, for drawing it: out from the source and back to its return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// From the first end to the second.
    Ahead,
    /// From the second end to the first.
    Back,
}

/// The current through a wire, a join or a way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Current {
    /// From the first end to the second, in amperes: the two AC parts as in [`Volts`], and DC.
    pub ac: [f64; 2],
    pub dc: f64,
    /// `false`: some of it goes to a load that does not say what it draws, so it is at least this much.
    pub complete: bool,
    /// `None`: no current.
    pub flow: Option<Flow>,
}

impl Current {
    const NONE: Current = Current { ac: [0.0; 2], dc: 0.0, complete: true, flow: None };

    /// Its size, as a meter shows it.
    pub fn amps(&self) -> f64 {
        size([self.ac[0], self.ac[1], self.dc])
    }
}

/// What a device draws in each line, or a supply gives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    pub amps: f64,
    /// As [`Current::complete`].
    pub complete: bool,
}

/// What a device or a mains takes out of a point, and so out of the wires there. What it puts in is negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taken {
    pub point: Point,
    pub ac: [f64; 2],
    pub dc: f64,
}

/// What a supply is towards its input, and the angle of its voltage.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Feeding {
    /// What its input takes for the power it gives.
    siemens: f64,
    /// The angle of the AC at its input, as a voltage of size 1. Nothing without one.
    angle: [f64; 2],
    /// Of a drive, the volts at its input: the highest between two of its phases.
    volts: f64,
}

/// The volts and amps of a circuit in one [`Setting`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Solution {
    /// The node of each point.
    nodes: Vec<usize>,
    volts: Vec<Volts>,
    islands: Vec<Option<usize>>,
    wires: Vec<Current>,
    joins: Vec<Current>,
    ways: Vec<Vec<Current>>,
    devices: Vec<Drawn>,
    taken: Vec<Taken>,
    feeding: Vec<Feeding>,
    /// Of each source of a signal, in the order of [`signals::sources`].
    loops: Vec<Loop>,
    /// The amps of each mains and of each device that is a shorted source.
    shorted_mains: Vec<Option<f64>>,
    shorted_supplies: Vec<Option<f64>>,
    /// Which test pulses come to where. `None`: the circuit has none.
    carried: Option<Carried>,
    /// What the next solve can take over.
    kept: Kept,
}

impl Solution {
    /// How many nodes had to be worked out for it, in all its turns.
    pub(super) fn worked_out(&self) -> usize {
        self.kept.worked_out
    }

    /// The volts at a point, against the return of what feeds it. A dead point has none.
    pub fn volts(&self, point: Point) -> Volts {
        self.nodes.get(point).and_then(|n| self.volts.get(*n)).copied().unwrap_or_default()
    }

    /// The volts of `a` over `b`. `None`: nothing joins the two, or both are dead, so no meter shows any.
    pub fn between(&self, a: Point, b: Point) -> Option<Volts> {
        let island = self.island(a)?;
        (self.island(b) == Some(island)).then(|| Volts::of(plus(self.volts(a).parts(), self.volts(b).parts(), -1.0)))
    }

    /// Whether any point can have AC and DC at once.
    pub(super) fn is_mixed(&self) -> bool {
        self.volts.iter().any(|volts| volts.mixed().is_some())
    }

    /// Whether a point has a voltage against the return of what feeds it.
    pub fn live(&self, point: Point) -> bool {
        self.volts(point).size() >= CLEAR_VOLTS
    }

    /// The node of a point: the same for all that wires, joins and closed ways alone join.
    pub(super) fn node(&self, point: Point) -> Option<usize> {
        self.nodes.get(point).copied()
    }

    /// Which live part of the circuit a point is in: the same number for all that hangs together.
    pub(super) fn island(&self, point: Point) -> Option<usize> {
        self.nodes.get(point).and_then(|n| self.islands.get(*n)).copied().flatten()
    }

    /// Whether wires, joins and closed ways alone join two points, live or dead.
    pub(super) fn is_made(&self, ends: [Point; 2]) -> bool {
        self.nodes.get(ends[0]).is_some_and(|node| self.nodes.get(ends[1]) == Some(node))
    }

    /// Whether two points are one conductor, but for what is joined inside a device that gives two test pulses out of one supply.
    pub(super) fn touch(&self, ends: [Point; 2]) -> bool {
        self.carried.as_ref().map_or_else(|| self.is_made(ends), |carried| carried.touch(ends))
    }

    /// What comes to point `at` of the test pulse it expects. `None`: it expects none.
    pub(super) fn sees(&self, at: Point) -> Option<&Sees> {
        self.carried.as_ref()?.sees(at)
    }

    /// Whether what a device sends out at one of these points comes back at the other. At one of them that expects a test pulse just that has
    /// to come, wherever it is from.
    pub(super) fn comes_back(&self, ends: [Point; 2]) -> bool {
        match ends.iter().find_map(|at| self.sees(*at)) {
            Some(sees) => sees.got == Got::ItsOwn,
            None => self.touch(ends),
        }
    }

    /// The current of a wire, by its place in the circuit.
    pub fn wire(&self, wire: usize) -> Current {
        self.wires.get(wire).copied().unwrap_or(Current::NONE)
    }

    /// The current of a join, by its place in the circuit.
    pub fn join(&self, join: usize) -> Current {
        self.joins.get(join).copied().unwrap_or(Current::NONE)
    }

    /// The current of a way, by the places of its device and of the way in it.
    pub fn way(&self, device: usize, way: usize) -> Current {
        self.ways.get(device).and_then(|w| w.get(way)).copied().unwrap_or(Current::NONE)
    }

    /// What a load, a coil or electronics draw, in the line that draws most, or what a supply gives at its output.
    pub fn drawn(&self, device: usize) -> Drawn {
        self.devices.get(device).copied().unwrap_or(Drawn { amps: 0.0, complete: true })
    }

    /// The amperes a source of a signal gives, by its place in [`signals::sources`].
    pub(super) fn signal(&self, source: usize) -> f64 {
        self.loops.get(source).map_or(0.0, |l| l.amps)
    }

    /// Everything that enters and leaves the wires.
    pub fn taken(&self) -> &[Taken] {
        &self.taken
    }

    /// The amps of a mains, when it is shorted.
    pub(super) fn shorted_mains(&self, mains: usize) -> Option<f64> {
        self.shorted_mains.get(mains).copied().flatten()
    }

    /// The amps of a supply, when its output is shorted.
    pub(super) fn shorted_supply(&self, device: usize) -> Option<f64> {
        self.shorted_supplies.get(device).copied().flatten()
    }
}

/// Something that joins two points while it is closed.
#[derive(Debug, Clone, Copy)]
enum Link {
    Wire(usize),
    Join(usize),
    Way(usize, usize),
}

/// What a branch between two nodes is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    Mains(usize),
    /// A load, a coil, electronics or an input, by its device, and whether it says what it draws.
    Load(usize, bool),
    Input(usize),
    Output(usize),
    /// One of the three phases a drive gives.
    Phase(usize),
    /// A signal with a voltage of its own behind it.
    Signal,
}

impl What {
    fn is_source(self) -> bool {
        match self {
            What::Mains(_) | What::Output(_) | What::Phase(_) | What::Signal => true,
            What::Load(..) | What::Input(_) => false,
        }
    }
}

/// A branch, what it is, and the points it lands on; the return inside a mains is none, nor is that inside a drive.
struct Placed {
    what: What,
    points: [Option<Point>; 2],
    branch: Branch,
    /// The source of a signal it is, by its place in [`signals::sources`].
    signal: Option<usize>,
}

/// The volts and amps of `circuit` as `setting` has it.
///
/// `before` is an earlier solution of the same circuit. It only saves work.
pub fn solve(circuit: &Circuit, setting: &Setting, before: Option<&Solution>) -> Solution {
    solve_on(&Shape::of(circuit), circuit, setting, before)
}

/// [`solve`], with the `shape` of the same circuit at hand.
pub(super) fn solve_on(shape: &Shape, circuit: &Circuit, setting: &Setting, before: Option<&Solution>) -> Solution {
    let closed = shape.closed(circuit, setting);
    let mut joined = Joined::new(circuit.points);
    for ((ends, _), _) in shape.links.iter().zip(&closed).filter(|(_, closed)| **closed) {
        joined.join(ends[0], ends[1]);
    }
    // A rail is called by its own lowest point, whatever is switched onto it, so that all else that lies at it stays as it was.
    let mut called: Vec<usize> = (0..circuit.points).collect();
    for point in shape.rails.iter().rev() {
        called[joined.root(*point)] = *point;
    }
    let nodes: Vec<usize> = (0..circuit.points).map(|p| called[joined.root(p)]).collect();
    let rails: Vec<usize> = shape.rails.iter().map(|p| nodes[*p]).collect();
    let mut kept = before.map(|b| b.kept.again()).unwrap_or_default();

    let mut feeding = before.map(|b| b.feeding.clone()).unwrap_or_default();
    feeding.resize(circuit.devices.len(), Feeding::default());
    let mut turns = shape.turns;
    // The return inside each mains, and inside each drive by its device.
    let inside = circuit.mains.len() + if shape.has_drives { circuit.devices.len() } else { 0 };
    let sources = &shape.sources;
    let mut loops: Vec<Loop> = before.map(|b| b.loops.iter().map(|l| l.again()).collect()).unwrap_or_default();
    loops.resize(sources.len(), Loop::default());
    loop {
        if shape.is_whole {
            kept.forget();
        }
        let placed = branches(shape, circuit, setting, &nodes, &feeding, &loops);
        let branches: Vec<Branch> = placed.iter().map(|p| p.branch).collect();
        let (volts, islands) = node_volts(circuit.points + inside, &branches, &returns(&placed), &rails, &mut kept);
        let currents: Vec<Parts> = placed.iter().map(|p| p.branch.current(&volts)).collect();
        let now = feeding_now(shape, circuit, &nodes, &volts, &placed, &currents, &feeding);
        let mut through: Vec<Option<Parts>> = vec![None; sources.len()];
        for (p, current) in placed.iter().zip(&currents) {
            if let Some(slot) = p.signal.and_then(|i| through.get_mut(i)) {
                *slot = Some(*current);
            }
        }
        let held: Vec<Loop> = sources.iter().zip(&loops).zip(through).map(|((s, l), c)| signals::next(s, setting, l, c)).collect();
        turns -= 1;
        if turns == 0 || (settled(&now, &feeding) && signals::settled(&held, &loops)) {
            let mut solution = read(shape, circuit, &closed, nodes, &volts, islands, &placed, &currents, now, held, kept);
            solution.carried = Carried::of(shape, circuit, setting, &closed, &solution);
            return solution;
        }
        feeding = now;
        loops = held;
    }
}

/// The figure, when it says something.
fn above_zero(figure: Option<f64>) -> Option<f64> {
    figure.filter(|f| f.is_finite() && *f > 0.0)
}

/// What a load is between two of its points, and whether it says what it draws. `delta`: one of the three of a load over three
/// phases.
fn siemens(rated: &Rated, delta: bool) -> (f64, bool) {
    let volts = above_zero(rated.volts);
    let share = if delta { 3.0_f64.sqrt() } else { 1.0 };
    match (volts, above_zero(rated.amps)) {
        (Some(volts), Some(amps)) => (amps / (share * volts), true),
        _ => {
            let volts = volts.unwrap_or(UNKNOWN_VOLTS);
            (UNKNOWN_WATTS / (share * share * volts * volts), false)
        }
    }
}

/// What an analogue input is for a source of `signal`. `None`: it is for a thermometer.
fn reads(signal: &AnalogSignal) -> Option<Rated> {
    let ohms = match carries(signal)? {
        Carries::Current => CURRENT_INPUT,
        Carries::Voltage | Carries::Temperature => VOLTAGE_INPUT,
    };
    Some(Rated { volts: Some(1.0), dc: Some(true), amps: Some(1.0 / ohms) })
}

/// Everything of a device that draws a current: what it is made for, and the points it lies between.
pub(super) fn drawing(device: &Device) -> Vec<(Rated, Vec<[Point; 2]>)> {
    let coil = |coil: &Coil| (coil.rated, vec![coil.ends]);
    let feed = |feed: &Feed| (feed.rated, vec![feed.ends]);
    match &device.kind {
        Some(Kind::Coil(c) | Kind::Impulse(c) | Kind::Timer(Timer { coil: c, .. }) | Kind::Release(Release { coil: c, .. })) => vec![coil(c)],
        Some(Kind::Latching(Latching { set, reset })) => vec![coil(set), coil(reset)],
        Some(Kind::FedSensor(f) | Kind::SafetyRelay(SafetyRelay { feed: f, .. })) => vec![feed(f)],
        Some(Kind::Transmitter(Transmitter { wired: Wired::Fed { feed: f, .. }, .. })) => vec![feed(f)],
        // What goes through one with two wires is its signal.
        Some(Kind::Transmitter(Transmitter { wired: Wired::Loop(_) | Wired::Thermometer(_), .. })) => Vec::new(),
        Some(Kind::Card(Card { feed: fed, inputs, value_inputs, .. })) => {
            let inputs = inputs.iter().map(|input| {
                let Rated { volts, dc, amps } = input.rated;
                (Rated { volts: volts.or(Some(INPUT_VOLTS)), dc, amps: amps.or(Some(INPUT_AMPS)) }, vec![input.ends])
            });
            let values = value_inputs.iter().filter_map(|input| {
                let ReadsAt::Ends(ends) = input.at else { return None };
                Some((reads(&input.signal)?, vec![ends]))
            });
            fed.iter().map(feed).chain(inputs).chain(values).collect()
        }
        Some(Kind::Drive(drive)) => {
            let input = Rated { volts: Some(INPUT_VOLTS), dc: Some(true), amps: Some(INPUT_AMPS) };
            let speed = if let DriveSpeed::Signal { signal, ends } = &drive.speed { reads(signal).map(|rated| (rated, vec![*ends])) } else { None };
            drive.switched_by().map(|ends| (input, vec![ends])).chain(speed).collect()
        }
        Some(Kind::Load(load)) => match load.ends[..] {
            [a, b] => vec![(load.rated, vec![[a, b]])],
            [u, v, w] => vec![(load.rated, vec![[u, v], [v, w], [w, u]])],
            [u1, v1, w1, u2, v2, w2] => vec![(load.rated, vec![[u1, u2], [v1, v2], [w1, w2]])],
            _ => Vec::new(),
        },
        Some(Kind::Passthrough | Kind::Disconnect | Kind::Breaker(_) | Kind::Hand(_) | Kind::Sensor | Kind::Supply(_)) | None => Vec::new(),
    }
}

/// Every load and every live source, between the nodes.
fn branches(shape: &Shape, circuit: &Circuit, setting: &Setting, nodes: &[usize], feeding: &[Feeding], loops: &[Loop]) -> Vec<Placed> {
    let mut out = Vec::new();
    let mut place = |what: What, ends: [Point; 2], siemens: f64, lifts: Parts| {
        if let (Some(a), Some(b)) = (nodes.get(ends[0]), nodes.get(ends[1])) {
            let branch = Branch { nodes: [*a, *b], siemens, lifts };
            out.push(Placed { what, points: [Some(ends[0]), Some(ends[1])], branch, signal: None });
        }
    };
    for (d, (device, lies)) in circuit.devices.iter().zip(&shape.lies).enumerate() {
        let takes = setting.takes.get(d).copied().unwrap_or(1.0);
        if let Some(Kind::Supply(supply)) = &device.kind {
            let was = feeding.get(d).copied().unwrap_or_default();
            if let Some(input) = supply.input {
                place(What::Input(d), input, IDLE + was.siemens, [0.0; 3]);
            }
            if setting.supplies.get(d).copied().unwrap_or(true) {
                let volts = supply.output_volts;
                let angle = if supply.input.is_some() { was.angle } else { [1.0, 0.0] };
                let lifts = if supply.output_dc { [0.0, 0.0, volts] } else { [angle[0] * volts, angle[1] * volts, 0.0] };
                place(What::Output(d), supply.output, SOURCE, lifts);
            }
        }
        for pair in &lies.fed {
            let was = feeding.get(d).copied().unwrap_or_default();
            place(What::Input(d), *pair, IDLE + was.siemens, [0.0; 3]);
        }
        if takes > 0.0 {
            for load in &lies.draws {
                place(What::Load(d, load.known), load.ends, load.siemens * takes, [0.0; 3]);
            }
        }
    }
    for (m, mains) in circuit.mains.iter().enumerate() {
        if setting.mains.get(m).copied().unwrap_or(true) {
            for line in &mains.lines {
                if let Some(node) = nodes.get(line.point) {
                    let branch = Branch { nodes: [*node, circuit.points + m], siemens: SOURCE, lifts: line.volts.parts() };
                    out.push(Placed { what: What::Mains(m), points: [Some(line.point), None], branch, signal: None });
                }
            }
        }
    }
    for (d, device) in circuit.devices.iter().enumerate() {
        let (Some(Kind::Drive(drive)), Some(forward)) = (&device.kind, setting.drives.get(d).copied().flatten()) else { continue };
        let volts = drive.output_volts.unwrap_or(feeding.get(d).map_or(0.0, |was| was.volts)) / 3.0_f64.sqrt();
        for (n, point) in drive.output.into_iter().enumerate() {
            let turned = n as f64 * std::f64::consts::TAU / if forward { 3.0 } else { -3.0 };
            if let Some(node) = nodes.get(point) {
                let lifts = [volts * turned.cos(), volts * turned.sin(), 0.0];
                let branch = Branch { nodes: [*node, circuit.points + circuit.mains.len() + d], siemens: SOURCE, lifts };
                out.push(Placed { what: What::Phase(d), points: [Some(point), None], branch, signal: None });
            }
        }
    }
    for (i, (source, held)) in shape.sources.iter().zip(loops).enumerate() {
        let ends = source.branch_ends();
        if let (Some(a), Some(b), Some((siemens, lifts))) = (nodes.get(ends[0]), nodes.get(ends[1]), source.branch(setting, held)) {
            let what = if source.is_source() { What::Signal } else { What::Load(source.device, true) };
            out.push(Placed { what, points: ends.map(Some), branch: Branch { nodes: [*a, *b], siemens, lifts }, signal: Some(i) });
        }
    }
    for given in &circuit.pulses.gives {
        let Some((device, back)) = given.out_of else { continue };
        if let (Some(a), Some(b)) = (nodes.get(given.at), nodes.get(back))
            && setting.is_fed(device.0)
        {
            let branch = Branch { nodes: [*a, *b], siemens: PULSE_SOURCE, lifts: [0.0, 0.0, PULSE_VOLTS] };
            out.push(Placed { what: What::Signal, points: [Some(given.at), Some(back)], branch, signal: None });
        }
    }
    out
}

/// The nodes that may stand at 0 V: the return of each mains, then the minus of each supply, the middle of a drive, and last that of a signal.
fn returns(placed: &[Placed]) -> Vec<usize> {
    let mains = placed.iter().filter(|p| matches!(p.what, What::Mains(_)));
    let supplies = placed.iter().filter(|p| matches!(p.what, What::Output(_)));
    let signals = placed.iter().filter(|p| matches!(p.what, What::Signal));
    let drives = placed.iter().filter(|p| matches!(p.what, What::Phase(_)));
    mains.chain(supplies).chain(drives).chain(signals).map(|p| p.branch.nodes[1]).collect()
}

/// What each supply and each drive is towards its input, from what it gives.
fn feeding_now(
    shape: &Shape, circuit: &Circuit, nodes: &[usize], volts: &[Parts], placed: &[Placed], currents: &[Parts], before: &[Feeding],
) -> Vec<Feeding> {
    let across = |ends: [Point; 2]| match (nodes.get(ends[0]), nodes.get(ends[1])) {
        (Some(a), Some(b)) => plus(volts[*a], volts[*b], -1.0),
        _ => [0.0; 3],
    };
    let mut out = vec![Feeding::default(); circuit.devices.len()];
    for ((device, lies), now) in circuit.devices.iter().zip(&shape.lies).zip(&mut out) {
        if let Some(Kind::Supply(Supply { input: Some(input), .. })) = &device.kind {
            let input = across(*input);
            let ac = input[0].hypot(input[1]);
            if ac >= CLEAR_VOLTS {
                now.angle = [input[0] / ac, input[1] / ac];
            }
        }
        now.volts = lies.fed.iter().map(|pair| size(across(*pair))).fold(0.0, f64::max);
    }
    let mut watts_of: BTreeMap<usize, f64> = BTreeMap::new();
    for (p, current) in placed.iter().zip(currents) {
        if let What::Phase(d) = p.what {
            let lifted = plus(volts[p.branch.nodes[0]], volts[p.branch.nodes[1]], -1.0);
            let shorted = is_shorted(size(*current), size(p.branch.lifts));
            *watts_of.entry(d).or_default() += if shorted { 0.0 } else { -dot(lifted, *current) };
        }
        if let What::Output(d) = p.what
            && let Some(Kind::Supply(supply)) = circuit.devices.get(d).and_then(|x| x.kind.as_ref())
            && let Some(input) = supply.input
        {
            let input = size(across(input));
            let watts = match is_shorted(size(*current), supply.output_volts) {
                true => supply.output_volts * above_zero(supply.output_amps).unwrap_or(0.0),
                false => -dot(across(supply.output), *current),
            };
            // An input pulled down to nothing stays so: letting go of it would bring its voltage back for one turn.
            out[d].siemens = if input >= CLEAR_VOLTS { watts.max(0.0) / (input * input) } else { before[d].siemens };
        }
    }
    for (d, watts) in watts_of {
        let squares: f64 = shape.lies[d].fed.iter().map(|pair| size(across(*pair)).powi(2)).sum();
        out[d].siemens = if out[d].volts >= CLEAR_VOLTS { watts.max(0.0) / squares } else { before[d].siemens };
    }
    out
}

fn is_shorted(amps: f64, volts: f64) -> bool {
    amps > NO_AMPS && amps * SHORT_OHMS > volts.abs()
}

/// Whether another turn would show the same.
fn settled(now: &[Feeding], before: &[Feeding]) -> bool {
    now.iter().zip(before).all(|(a, b)| {
        let turned = (a.angle[0] - b.angle[0]).abs().max((a.angle[1] - b.angle[1]).abs());
        turned < 1e-9 && (a.volts - b.volts).abs() <= 1e-6 * a.volts && (a.siemens - b.siemens).abs() <= 1e-9 + 1e-6 * a.siemens
    })
}

/// What a person reads off a solved circuit.
fn read(
    shape: &Shape, circuit: &Circuit, closed: &[bool], nodes: Vec<usize>, volts: &[Parts], islands: Vec<Option<usize>>, placed: &[Placed],
    currents: &[Parts], feeding: Vec<Feeding>, loops: Vec<Loop>, kept: Kept,
) -> Solution {
    let partial = partial(circuit, &nodes, placed, currents);
    let mut out = Solution {
        volts: volts.iter().map(|v| Volts::of(*v)).collect(),
        islands,
        wires: vec![Current::NONE; circuit.wires.len()],
        joins: vec![Current::NONE; circuit.joins.len()],
        ways: circuit.devices.iter().map(|d| vec![Current::NONE; d.ways.len()]).collect(),
        devices: vec![Drawn { amps: 0.0, complete: true }; circuit.devices.len()],
        taken: Vec::new(),
        feeding,
        loops,
        shorted_mains: vec![None; circuit.mains.len()],
        shorted_supplies: vec![None; circuit.devices.len()],
        carried: None,
        nodes,
        kept,
    };

    // What leaves the wires at each point, and whether all of it is known.
    let mut leaves: Vec<(Parts, bool)> = vec![([0.0; 3], true); circuit.points];
    // Each line of a load over three phases carries two of its three branches; of one with six ends, those joined to one another.
    let mut lines: BTreeMap<(usize, Point), Parts> = BTreeMap::new();
    for ((p, current), partial) in placed.iter().zip(currents).zip(&partial) {
        for (point, sign) in p.points.iter().zip([1.0, -1.0]) {
            let Some(point) = *point else { continue };
            leaves[point].0 = plus(leaves[point].0, *current, sign);
            leaves[point].1 &= !partial || p.what.is_source();
            out.taken.push(Taken { point, ac: [current[0] * sign, current[1] * sign], dc: current[2] * sign });
            if let What::Load(d, _) = p.what {
                let six = matches!(&circuit.devices[d].kind, Some(Kind::Load(load)) if load.ends.len() == 6);
                let line = lines.entry((d, if six { out.nodes[point] } else { point })).or_insert([0.0; 3]);
                *line = plus(*line, *current, sign);
            }
        }
        match p.what {
            What::Load(d, _) => out.devices[d].complete &= !partial,
            What::Input(_) | What::Signal => {}
            What::Output(d) => {
                let amps = size(*current);
                out.devices[d] = Drawn { amps, complete: !partial };
                if let Some(Kind::Supply(supply)) = &circuit.devices[d].kind {
                    out.shorted_supplies[d] = is_shorted(amps, supply.output_volts).then_some(amps);
                }
            }
            What::Phase(d) => {
                let amps = size(*current);
                let out_of = &mut out.devices[d];
                *out_of = Drawn { amps: out_of.amps.max(amps), complete: out_of.complete && !partial };
                if is_shorted(amps, size(p.branch.lifts)) {
                    out.shorted_supplies[d] = Some(out.shorted_supplies[d].map_or(amps, |a: f64| a.max(amps)));
                }
            }
            What::Mains(m) => {
                let highest = circuit.mains[m].lines.iter().map(|l| l.volts.size()).fold(0.0, f64::max);
                let amps = size(*current);
                if is_shorted(amps, highest) {
                    out.shorted_mains[m] = Some(out.shorted_mains[m].map_or(amps, |a: f64| a.max(amps)));
                }
            }
        }
    }
    for ((d, _), line) in &lines {
        out.devices[*d].amps = out.devices[*d].amps.max(size(*line));
    }
    link_currents(shape, circuit, closed, placed, currents, volts, leaves, &mut out);
    out
}

/// Of each branch, whether its current has to do with a load that does not say what it draws: that load itself, one in series
/// with it, and a supply that feeds it.
fn partial(circuit: &Circuit, nodes: &[usize], placed: &[Placed], currents: &[Parts]) -> Vec<bool> {
    let mut has_source: Vec<bool> = vec![false; circuit.points];
    for p in placed.iter().filter(|p| p.what.is_source()) {
        for point in p.points.iter().flatten() {
            has_source[nodes[*point]] = true;
        }
    }
    let flows: Vec<bool> = currents.iter().map(|c| size(*c) > NO_AMPS).collect();
    let mut out: Vec<bool> = placed.iter().zip(&flows).map(|(p, flows)| *flows && matches!(p.what, What::Load(_, false))).collect();
    loop {
        // The nodes a partial load or input lands on, and the supplies with one at both sides of their output.
        let mut at = vec![false; circuit.points];
        for (p, _) in placed.iter().zip(&out).filter(|(p, partial)| **partial && !p.what.is_source()) {
            for point in p.points.iter().flatten() {
                at[nodes[*point]] = true;
            }
        }
        let feeds = |p: &Placed| p.points.iter().flatten().all(|point| at[nodes[*point]]);
        let mut supplies = vec![false; circuit.devices.len()];
        for p in placed {
            if let What::Output(d) | What::Phase(d) = p.what {
                supplies[d] |= feeds(p);
            }
        }
        let mut more = false;
        for ((p, flows), partial) in placed.iter().zip(&flows).zip(&mut out) {
            let is = match p.what {
                What::Input(d) => supplies[d],
                What::Output(_) | What::Phase(_) | What::Mains(_) | What::Signal => feeds(p),
                What::Load(..) => p.points.iter().flatten().any(|point| at[nodes[*point]] && !has_source[nodes[*point]]),
            };
            if is && *flows && !*partial {
                *partial = true;
                more = true;
            }
        }
        if !more {
            return out;
        }
    }
}

/// A link as it is walked.
#[derive(Debug, Clone, Copy)]
struct Walked {
    from: Point,
    to: Point,
    link: usize,
}

/// The current of each link: every node is walked from where its current comes in, and a link carries what leaves beyond it. Where ways lie side
/// by side that is shared among them after.
fn link_currents(
    shape: &Shape, circuit: &Circuit, closed: &[bool], placed: &[Placed], currents: &[Parts], volts: &[Parts], mut leaves: Vec<(Parts, bool)>,
    out: &mut Solution,
) {
    let mut seen = vec![false; circuit.points];
    for start in starts(placed, currents, volts, &out.nodes) {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        let is_way = |link: usize| matches!(shape.links[link].1, Link::Way(..));
        // Of the walk: what wires and joins alone lead to comes before what is past the next way.
        let mut walked: Vec<Walked> = Vec::new();
        let mut beside: Vec<Walked> = Vec::new();
        let mut next = VecDeque::from([start]);
        let mut ways: VecDeque<Walked> = VecDeque::new();
        loop {
            if let Some(from) = next.pop_front() {
                for (to, link) in shape.beside[from].iter().filter(|(_, link)| closed[*link]) {
                    let walk = Walked { from, to: *to, link: *link };
                    if is_way(*link) {
                        ways.push_back(walk);
                    } else if !std::mem::replace(&mut seen[*to], true) {
                        walked.push(walk);
                        next.push_back(*to);
                    }
                }
            } else if let Some(walk) = ways.pop_front() {
                if !std::mem::replace(&mut seen[walk.to], true) {
                    walked.push(walk);
                    next.push_back(walk.to);
                } else {
                    beside.push(walk);
                }
            } else {
                break;
            }
        }
        let mut carried: Vec<(Parts, bool)> = Vec::with_capacity(walked.len());
        for walk in walked.iter().rev() {
            let (beyond, complete) = leaves[walk.to];
            leaves[walk.from].0 = plus(leaves[walk.from].0, beyond, 1.0);
            leaves[walk.from].1 &= complete;
            carried.push((beyond, complete));
        }
        carried.reverse();
        shares::share(&mut walked, &mut carried, beside, is_way);
        for (Walked { from, to, link }, (beyond, complete)) in walked.into_iter().zip(carried) {
            let (ends, link) = shape.links[link];
            let ahead = ends[0] == from;
            let amps = plus([0.0; 3], beyond, if ahead { 1.0 } else { -1.0 });
            let some = size(amps) > NO_AMPS;
            let outward = goes_out(beyond, volts[out.nodes[to]]);
            let flow = some.then_some(if outward == ahead { Flow::Ahead } else { Flow::Back });
            let current = Current { ac: [amps[0], amps[1]], dc: amps[2], complete: complete || !some, flow };
            match link {
                Link::Wire(i) => out.wires[i] = current,
                Link::Join(i) => out.joins[i] = current,
                Link::Way(d, w) => out.ways[d][w] = current,
            }
        }
    }
}

/// Whether a current goes the way it is walked, away from the source. DC has a direction of its own. AC goes the way its power does,
/// and where there is no voltage it is on its way back to the return, where the walk began.
fn goes_out(amps: Parts, volts: Parts) -> bool {
    if amps[2].abs() >= amps[0].hypot(amps[1]) {
        return amps[2] > 0.0;
    }
    volts[0].hypot(volts[1]) >= CLEAR_VOLTS && amps[0] * volts[0] + amps[1] * volts[1] > 0.0
}

/// Where to begin walking each node, the best first: at a mains, at a supply, and then where the most power comes in. A node at which nothing
/// draws or gives a current has none in any of its links, and is left out.
fn starts(placed: &[Placed], currents: &[Parts], volts: &[Parts], nodes: &[usize]) -> Vec<Point> {
    let mut ranked: Vec<(u8, f64, Point)> = Vec::new();
    for (p, current) in placed.iter().zip(currents) {
        for (point, sign) in p.points.iter().zip([1.0, -1.0]) {
            let Some(point) = *point else { continue };
            let rank = match p.what {
                What::Mains(_) => 0,
                What::Output(_) | What::Phase(_) | What::Signal => 1,
                What::Load(..) | What::Input(_) => 2,
            };
            ranked.push((rank, dot(volts[nodes[point]], *current) * sign, point));
        }
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    ranked.into_iter().map(|(_, _, point)| point).collect()
}
