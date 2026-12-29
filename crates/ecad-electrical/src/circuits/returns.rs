//! What each wire on the way back to a supply, its 0 V or neutral, is sized for: the circuits whose return it is.
//!
//! # Semantics
//! - The nets of a return potential and those a terminal, a plug or a contact joins to them are one **region**. It is walked
//!   once, by its wires, to where its current goes: the supply's own return points, or the pole of a protective device
//!   the neutral goes through, whose region ends there.
//! - A **circuit** is a protective device by which a load is fed ([`super::load_tree`]); of a load with none before it, the
//!   power supply or transformer. A wire is the return of every circuit with a load past it, seen from the supply.
//! - One circuit counts its In; several their In added up, each once, and never more than the supply can give ([`Most`]).
//!   Where the circuits are on several lines of an AC supply it is the most on one line: how far the lines balance is not
//!   looked at. A circuit with no known In is left out.
//! - Where two supplies share a return each counts by itself, and the larger is taken. Where the drawing ends at several places the supply
//!   can come in at ([`super::incoming`]), it is the least by any of them.
//! - Wires in a ring are the return of all that hangs on the ring.
//! - An earth is never a return. A net that is a return and is bonded to earth is one.
//! - Of a load with several return points and several circuits, each point counts its largest circuit.
//! - [`Returns::drop_back`] adds up the volt drop of the way back of a load, each wire by its own size and length.
//!
//! One walk of the wires of each region, and for each supply only the wires its circuits come back by.
//!
//! What is worked out of each region is kept by itself, so a change works out again the regions it reaches, and those their
//! current goes on to past the pole of a protective device ([`Returns::follow`]).
//!
//! Excludes: what the wires can carry ([`super::circuit`]), and the balance of three phases.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use super::paths::Paths;
use ecad_model::connectivity::wiring::{self, PotentialKind};
use ecad_model::objects::devices::PowerSupply;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, Node, PointRole, Polarity, WireId};

use super::attached::{put, take};
use super::graph::{Found, Graph};
use super::links::Links;
use super::load_tree::{self, LoadTree, Reach, SourceKey, SourceType};
use super::power_view::different;
use super::trace;
use super::upstream::exact;

/// The most circuits a row names.
const NAMED: usize = 6;
/// The most places the supply can come in at that are each looked at.
const MOST_ENDS: usize = 16;

/// What the supply of a return can give, beside what its circuits are rated together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Most {
    /// It can give all of it, or one circuit alone says what flows.
    Enough,
    /// Less: this device's rating counts.
    Device(DeviceId),
    /// Less: what the incoming supply is protected at counts.
    Incoming,
    /// Not known.
    NotKnown,
}

/// The circuits a wire is the return of, and the current it is sized for by them.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Back {
    pub(super) amps: f64,
    /// The first of them, by tag.
    pub(super) first: Vec<SourceKey>,
    /// There are more.
    pub(super) more: bool,
    pub(super) most: Most,
    /// There are others on other lines, where this one line has the most.
    pub(super) one_line: bool,
}

impl Back {
    /// The circuits as a row names them.
    pub(super) fn named(&self, doc: &Document) -> Vec<(DeviceId, String)> {
        self.first.iter().map(|k| (k.device, trace::device_words(doc, k.device, k.output.as_deref()))).collect()
    }
}

/// A step of the way back to the supply.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    next: Option<usize>,
    /// The wire it goes by, with the running current in it; none by a joint.
    wire: Option<(WireId, f64)>,
    /// It is by a ring of wires: how the current shares is not known.
    ring: bool,
    /// It ends at this protective device's pole, and goes on past it.
    pole: Option<DeviceId>,
}

/// The returns of a project, by the area they are in.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Returns {
    /// Each area by the first net on a return potential in it.
    areas: BTreeMap<NetKey, Arc<Area>>,
    /// The areas that came to each net, or looked at it from one of theirs.
    at: By<NetKey>,
    /// The areas of every point on a return, and of those a wire would join to one.
    points: By<ConnectionPointId>,
    wires: BTreeMap<WireId, NetKey>,
    /// The areas where the way back of each load starts, and that of each protective device whose pole a neutral goes through.
    loads: By<DeviceId>,
    poles: By<DeviceId>,
    /// The areas whose current goes to each supply or protective device, and those that end at the line side of its pole.
    roots: By<DeviceId>,
    pole_in: By<DeviceId>,
    /// The areas that count a circuit of each device.
    circuits: By<DeviceId>,
    /// The running current of the loads whose neutral goes through a pole of each protective device.
    past: BTreeMap<DeviceId, f64>,
    /// No source feeds anything: there is no circuit to be the return of.
    no_circuit: bool,
}

/// The areas, by their first nets, of each `K`.
type By<K> = BTreeMap<K, BTreeSet<NetKey>>;

/// One [`Region`], worked out.
#[derive(Debug, Clone, Default, PartialEq)]
struct Area {
    nets: BTreeSet<NetKey>,
    /// Its nets, and those next to them.
    seen: BTreeSet<NetKey>,
    points: BTreeSet<ConnectionPointId>,
    wires: BTreeMap<WireId, Back>,
    steps: Vec<Step>,
    loads: BTreeMap<DeviceId, usize>,
    poles: BTreeMap<DeviceId, usize>,
    roots: BTreeSet<DeviceId>,
    pole_in: BTreeSet<DeviceId>,
    circuits: BTreeSet<DeviceId>,
}

/// What a change reaches of the returns.
#[derive(Debug, Default)]
pub(super) struct Touched {
    /// The nets that are others, by the keys they had and have.
    pub(super) nets: BTreeSet<NetKey>,
    /// The devices that may draw another current, be fed by other circuits, or have another rating, name or line.
    pub(super) devices: BTreeSet<DeviceId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// The return points of a supply, or the load side of a protective device's pole.
    Root(DeviceId),
    Point(ConnectionPointId),
    /// The clamps of one terminal, by the first.
    Level(ConnectionPointId),
    /// Points joined inside a device, by the first.
    Inside(ConnectionPointId),
    Bar(DeviceId, usize),
}

/// Return nets joined by their wires and by what is crossed between them.
#[derive(Default)]
struct Region {
    graph: Graph<Place>,
    wires: BTreeMap<WireId, usize>,
    /// The supplies and protective devices its current goes to, and whether each is a supply.
    roots: BTreeMap<DeviceId, bool>,
    ends: BTreeSet<ConnectionPointId>,
    /// The points each load gives its current back at.
    loads: BTreeMap<DeviceId, Vec<ConnectionPointId>>,
    /// The line side of the poles of protective devices.
    poles: BTreeMap<DeviceId, Vec<ConnectionPointId>>,
    /// Its points, and those crossed to from them.
    points: BTreeSet<ConnectionPointId>,
    /// Its potential.
    on: Option<String>,
    nets: BTreeSet<NetKey>,
    /// Its nets, and those next to them.
    seen: BTreeSet<NetKey>,
}

/// The load tree, and which source feeds what.
#[derive(Clone, Copy)]
struct Fed<'a> {
    doc: &'a Paths<'a>,
    tree: &'a LoadTree,
    links: &'a Links,
}

impl<'a> Fed<'a> {
    /// The circuits that feed device `d`, and the nets it is fed on.
    fn circuits_of(self, d: DeviceId) -> BTreeMap<&'a SourceKey, BTreeSet<NetKey>> {
        let mut out: BTreeMap<&SourceKey, BTreeSet<NetKey>> = BTreeMap::new();
        let circuit = |key: &SourceKey| self.tree.sources.get_key_value(key).filter(|(_, (ty, _))| *ty != SourceType::PlcBackplane);
        for (key, (_, walk)) in self.links.feeding(d).filter_map(circuit) {
            let under = walk.branch_nets.range(SourceKey { device: d, output: None }..).take_while(|(k, _)| k.device == d);
            let supplies = under.filter(|(k, _)| self.tree.sources.get(k).is_some_and(|(ty, _)| !ty.passes_through())).map(|(_, on)| on);
            for on in walk.loads.get(&d).into_iter().chain(supplies) {
                out.entry(key).or_default().extend(on);
            }
        }
        // A device with no current typed is no load, and its wires are sized all the same.
        if matches!(self.doc.devices().get(&d).map(|d| &d.device_type), Some(DeviceType::General)) {
            for (t, _) in self.doc.connection_points_of(d) {
                for (key, (_, walk)) in self.links.ending_at(t).filter_map(circuit) {
                    out.entry(key).or_default().extend(walk.ends.get(&t));
                }
            }
        }
        out
    }
}

/// The circuits of one region.
struct Circuits<'a> {
    doc: &'a Paths<'a>,
    /// Each by its tag; a circuit is its place here.
    keys: Vec<&'a SourceKey>,
    amps: Vec<Option<f64>>,
    number: BTreeMap<&'a SourceKey, usize>,
    /// The circuits that feed each load, and the nets it is fed on.
    of: BTreeMap<DeviceId, BTreeMap<usize, BTreeSet<NetKey>>>,
    /// The circuits under a power supply or transformer.
    under_supply: BTreeSet<usize>,
    lines: BTreeMap<NetKey, Option<String>>,
}

impl<'a> Circuits<'a> {
    fn of(fed: Fed<'a>, r: &Region) -> Self {
        let doc = fed.doc;
        let loads: Vec<_> = r.loads.keys().map(|d| (*d, fed.circuits_of(*d))).collect();
        let poles = r.poles.keys().filter_map(|d| fed.tree.sources.get_key_value(&SourceKey { device: *d, output: None })).map(|(k, _)| k);
        let all: BTreeSet<&SourceKey> = loads.iter().flat_map(|(_, by)| by.keys().copied()).chain(poles).collect();
        let mut keys: Vec<&SourceKey> = all.into_iter().collect();
        keys.sort_by_cached_key(|k| crate::locations::natural_key(&trace::device_words(doc, k.device, k.output.as_deref())));
        let number: BTreeMap<&SourceKey, usize> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let amps = keys.iter().map(|k| trace::amps_of(doc, k.device, k.output.as_deref())).collect();
        let numbered = |by: BTreeMap<&SourceKey, BTreeSet<NetKey>>| by.into_iter().filter_map(|(k, on)| Some((*number.get(k)?, on))).collect();
        let of = loads.into_iter().map(|(d, by)| (d, numbered(by))).collect();
        let under_supply = number.iter().filter(|(k, _)| fed.links.is_under_a_supply(fed.tree, k)).map(|(_, i)| *i).collect();
        Circuits { doc, keys, amps, number, of, under_supply, lines: BTreeMap::new() }
    }

    /// What `sum`, all that comes by one way, is sized for where the supply `gives` so much.
    fn back(&self, sum: &Sum, (gives, most): Gives) -> Option<Back> {
        let (line, amps) = sum.amps.iter().map(|(l, a)| (*l, *a)).reduce(|a, b| if b.1 > a.1 { b } else { a })?;
        let mut on = sum.circuits.range((line, 0)..=(line, usize::MAX)).filter_map(|(_, c)| self.keys.get(*c));
        let first: Vec<SourceKey> = on.by_ref().take(NAMED).map(|k| (*k).clone()).collect();
        let more = on.next().is_some();
        let (amps, most) = match gives {
            Some(g) if g < amps => (g, most),
            None if first.len() > 1 => (amps, Most::NotKnown),
            _ => (amps, Most::Enough),
        };
        Some(Back { amps: exact(amps), first, more, most, one_line: sum.amps.len() > 1 })
    }

    /// The line net `n` is on.
    fn line(&mut self, n: NetKey) -> Option<String> {
        let doc = self.doc;
        self.lines.entry(n).or_insert_with(|| super::supply::line_of(doc, n)).clone()
    }
}

/// The sources `from`, and those they feed that current passes through, up to the next power supply or transformer.
pub(super) fn under<'a>(tree: &'a LoadTree, from: impl IntoIterator<Item = &'a SourceKey>) -> BTreeSet<&'a SourceKey> {
    let mut left: Vec<&SourceKey> = from.into_iter().collect();
    let mut out = BTreeSet::new();
    while let Some(k) = left.pop() {
        if out.insert(k)
            && let Some((_, walk)) = tree.sources.get(k)
        {
            left.extend(walk.branches.iter().filter(|b| tree.sources.get(*b).is_some_and(|(ty, _)| ty.passes_through())));
        }
    }
    out
}

/// The kind and name of the potential of net `n`.
fn potential(doc: &Document, n: NetKey) -> (Option<PotentialKind>, Option<String>) {
    let name = doc.connectivity().net(n).and_then(|net| wiring::net_potential(doc, net).name);
    let kind = name.as_deref().and_then(|name| doc.settings().wiring.potential(name)).and_then(|p| p.kind);
    (kind, name)
}

/// Whether a region starts at net `n`: it is on a return potential and has a wire.
pub(super) fn starts(doc: &Document, n: NetKey) -> bool {
    let net = doc.connectivity().net(n);
    net.is_some_and(|net| !(net.potentials.is_empty() && net.names.is_empty()) && !net.wires.is_empty())
        && potential(doc, n).0.is_some_and(PotentialKind::goes_back)
}

/// The regions of the nets `starts`, each by the first of those in it: the nets of a project come in no order of their own.
fn regions(fed: Fed<'_>, starts: impl IntoIterator<Item = NetKey>) -> BTreeMap<NetKey, Region> {
    let mut seen: BTreeSet<NetKey> = BTreeSet::new();
    let mut out = BTreeMap::new();
    for n in starts.into_iter().collect::<BTreeSet<_>>() {
        if !seen.contains(&n) {
            out.insert(n, region(fed, n, &mut seen));
        }
    }
    out
}

/// The region of net `n`.
fn region(fed: Fed<'_>, n: NetKey, seen: &mut BTreeSet<NetKey>) -> Region {
    let doc = fed.doc;
    let conn = doc.connectivity();
    let mut r = Region { on: potential(doc, n).1, ..Region::default() };
    let mut left = vec![n];
    seen.insert(n);
    r.seen.insert(n);
    while let Some(n) = left.pop() {
        let Some(net) = conn.net(n) else { continue };
        #[cfg(feature = "test-counts")]
        crate::dev::count(crate::dev::Counted::Return);
        r.nets.insert(n);
        for w in &net.wires {
            if let Some([a, b]) = doc.wires().get(w).map(|w| w.ends) {
                r.wires.insert(*w, r.graph.join(Place::Point(a), Place::Point(b)));
            }
        }
        for t in &net.connection_points {
            let inside = ecad_model::connectivity::bridged(doc, *t);
            if let Some(first) = inside.iter().min() {
                r.graph.join(Place::Point(*t), Place::Inside(*first.min(t)));
            }
            let cross = r.at(fed, *t);
            r.points.insert(*t);
            r.points.extend(cross.iter().copied());
            // To a net that is no line and no earth.
            for x in &cross {
                let Some(m) = conn.net_of(&Node::ConnectionPoint(*x)) else { continue };
                r.seen.insert(m);
                if seen.contains(&m) || matches!(potential(doc, m), (kind, Some(_)) if !kind.is_some_and(PotentialKind::goes_back)) {
                    continue;
                }
                seen.insert(m);
                left.push(m);
            }
            if super::incoming::is_end(doc, n, *t, &cross, &|x| doc.ends_at(x).len()) {
                r.ends.insert(*t);
            }
        }
    }
    r
}

impl Region {
    /// Note what point `t` is; the points of its device that it leads to.
    fn at(&mut self, fed: Fed<'_>, t: ConnectionPointId) -> Vec<ConnectionPointId> {
        let doc = fed.doc;
        let Some(c) = doc.connection_points().get(&t).filter(|x| !x.protective_earth).and_then(|x| x.device()) else { return Vec::new() };
        if let Some(strip) = doc.strip(c) {
            return self.at_terminal(c, t, &strip);
        }
        if let Some((c, supply)) = ecad_model::connectivity::source::supply_output(doc, t) {
            let plus = doc.connection_points().get(&t).is_some_and(|x| x.polarity == Some(Polarity::Plus));
            if !(plus && matches!(supply, PowerSupply::Psu(_))) {
                self.roots.insert(c, true);
                self.graph.join(Place::Root(c), Place::Point(t));
            }
            return Vec::new();
        }
        if let Some(p) = trace::overcurrent(doc, c)
            && let Some(role) = doc.point_role(t)
        {
            if p.kind().by_output() {
                return Vec::new();
            }
            if role == PointRole::Output {
                self.roots.insert(c, false);
                self.graph.join(Place::Root(c), Place::Point(t));
            } else {
                self.poles.entry(c).or_default().push(t);
            }
            return Vec::new();
        }
        match load_tree::reach(doc, t) {
            Reach::Cross(to) => {
                for x in &to {
                    self.graph.join(Place::Point(t), Place::Point(*x));
                }
                to
            }
            Reach::Load(_) | Reach::Branch(_) => {
                self.loads.entry(c).or_default().push(t);
                Vec::new()
            }
            Reach::Stop if !load_tree::is_load(doc, c) && !fed.circuits_of(c).is_empty() => {
                self.loads.entry(c).or_default().push(t);
                Vec::new()
            }
            Reach::Through(..) | Reach::Out | Reach::Stop => Vec::new(),
        }
    }

    /// What its supply on no page is protected at.
    fn incoming(&self, doc: &Document) -> Option<f64> {
        let p = doc.settings().wiring.potential(self.on.as_deref()?)?;
        crate::wires::incoming::protected(doc, p).map(|(_, a)| a.0)
    }

    /// What each load and pole gives back, and where by `tree`: every circuit with the number of its line in `names`, the
    /// first for one that is not known, or for all with `one_line` only.
    fn given(
        &self, circuits: &mut Circuits<'_>, tree: &Tree<'_>, one_line: bool, names: &mut Vec<Option<String>>, drawn: &dyn Fn(DeviceId) -> f64,
        poles: &BTreeMap<DeviceId, f64>,
    ) -> Given {
        let doc = circuits.doc;
        let mut lines = |circuits: &mut Circuits<'_>, nets: &mut dyn Iterator<Item = NetKey>| -> BTreeSet<usize> {
            if one_line {
                return BTreeSet::from([0]);
            }
            let mut on = BTreeSet::new();
            for line in nets.filter_map(|n| circuits.line(n)).map(Some) {
                on.insert(names.iter().position(|n| *n == line).unwrap_or_else(|| {
                    names.push(line);
                    names.len() - 1
                }));
            }
            if on.is_empty() { BTreeSet::from([0]) } else { on }
        };
        let mut out = Given::new();
        for (d, points) in &self.loads {
            let mut of: Vec<(usize, BTreeSet<NetKey>)> = circuits.of.get(d).into_iter().flatten().map(|(c, on)| (*c, on.clone())).collect();
            let label = |t: &ConnectionPointId| doc.connection_points().get(t).and_then(|x| x.label.as_deref());
            // Which circuit comes back by which of its points is not known.
            if of.len() > 1 && points.iter().map(label).collect::<BTreeSet<_>>().len() > 1 {
                let amps = |c: usize| circuits.amps.get(c).copied().flatten().unwrap_or_default();
                of = of.into_iter().reduce(|a, b| if amps(b.0) > amps(a.0) { b } else { a }).into_iter().collect();
            }
            let of: Vec<(usize, usize)> =
                of.into_iter().flat_map(|(c, on)| lines(circuits, &mut on.into_iter()).into_iter().map(move |l| (l, c))).collect();
            let at: BTreeSet<usize> = points.iter().filter_map(|t| tree.at(Place::Point(*t))).collect();
            out.extend(at.into_iter().enumerate().map(|(i, place)| (place, of.clone(), if i == 0 { drawn(*d) } else { 0.0 })));
        }
        let conn = doc.connectivity();
        for (d, points) in &self.poles {
            let Some(c) = circuits.number.get(&SourceKey { device: *d, output: None }).copied() else { continue };
            let fed = doc.connection_points_of(*d).filter(|(t, _)| doc.point_role(*t) == Some(PointRole::Supply));
            let mut nets = fed.filter_map(|(t, _)| conn.net_of(&Node::ConnectionPoint(t)));
            let of: Vec<(usize, usize)> = lines(circuits, &mut nets).into_iter().map(|l| (l, c)).collect();
            let at: BTreeSet<usize> = points.iter().filter_map(|t| tree.at(Place::Point(*t))).collect();
            let running = poles.get(d).copied().unwrap_or_default();
            out.extend(at.into_iter().enumerate().map(|(i, place)| (place, of.clone(), if i == 0 { running } else { 0.0 })));
        }
        out
    }

    fn at_terminal(&mut self, c: DeviceId, t: ConnectionPointId, strip: &super::paths::Strip) -> Vec<ConnectionPointId> {
        let mut to = Vec::new();
        if let Some(level) = strip.levels.get(&t)
            && let Some(first) = level.iter().min()
        {
            self.graph.join(Place::Point(t), Place::Level(*first));
            to.extend(level.iter().copied().filter(|x| *x != t));
        }
        for i in strip.on.get(&t).into_iter().flatten() {
            self.graph.join(Place::Point(t), Place::Bar(c, *i));
        }
        to
    }

    /// The running current of all that is on it.
    fn running(&self, drawn: &dyn Fn(DeviceId) -> f64, poles: &BTreeMap<DeviceId, f64>) -> f64 {
        self.loads.keys().map(|d| drawn(*d)).chain(self.poles.keys().filter_map(|c| poles.get(c).copied())).sum()
    }
}

/// A search of a region from one place, as a tree: every ring or single join is one step from where it is entered.
struct Tree<'g> {
    graph: &'g Graph<Place>,
    found: Found<Place>,
}

impl Tree<'_> {
    /// The ring, or join, that leads to place `p`, by its number; 0 for the start. None when it was not reached.
    fn at(&self, p: Place) -> Option<usize> {
        Some(self.found.top(self.found.number(self.graph.get(p)?)?).unwrap_or(0))
    }

    /// The step that comes before `at`.
    fn before(&self, at: usize) -> usize {
        self.found.beyond(at).and_then(|(from, _)| self.found.top(from)).unwrap_or(0)
    }
}

/// The way of every circuit to one place its current goes to.
struct To<'t, 'g> {
    tree: &'t Tree<'g>,
    root: usize,
    /// On the way from the root to the start: the step that leads back.
    back: BTreeMap<usize, usize>,
}

impl<'t, 'g> To<'t, 'g> {
    fn new(tree: &'t Tree<'g>, root: usize) -> Self {
        let mut back = BTreeMap::new();
        let mut at = root;
        while at != 0 {
            let before = tree.before(at);
            back.insert(before, at);
            at = before;
        }
        To { tree, root, back }
    }

    /// The next place on the way from `at`, and the join it goes by.
    fn next(&self, at: usize) -> Option<(usize, usize)> {
        if at == self.root {
            return None;
        }
        Some(self.back.get(&at).map_or_else(|| (self.tree.before(at), at), |down| (*down, *down)))
    }
}

/// What comes together at a place: the circuits by line, their In added up by line, and the running current.
#[derive(Default, Clone)]
struct Sum {
    circuits: BTreeSet<(usize, usize)>,
    amps: BTreeMap<usize, f64>,
    running: f64,
}

impl Sum {
    fn add(&mut self, line: usize, circuit: usize, amps: f64) {
        if self.circuits.insert((line, circuit)) {
            *self.amps.entry(line).or_default() += amps;
        }
    }

    /// With `other`, the smaller put into the larger.
    fn with(mut self, mut other: Sum, amps: &[Option<f64>]) -> Sum {
        if self.circuits.len() < other.circuits.len() {
            std::mem::swap(&mut self, &mut other);
        }
        for (line, c) in other.circuits {
            self.add(line, c, amps.get(c).copied().flatten().unwrap_or_default());
        }
        self.running += other.running;
        self
    }
}

/// What a supply can give: its rating and what that is.
type Gives = (Option<f64>, Most);

/// What is given back at each place: each line and circuit, by their numbers, and the running current.
type Given = Vec<(usize, Vec<(usize, usize)>, f64)>;

/// Put `area` in what `by` has for each of `keys`.
fn put_all<K: Ord>(by: &mut By<K>, keys: impl IntoIterator<Item = K>, area: NetKey) {
    keys.into_iter().for_each(|k| put(by, k, area));
}

fn take_all<'k, K: Ord + 'k>(by: &mut By<K>, keys: impl IntoIterator<Item = &'k K>, area: NetKey) {
    keys.into_iter().for_each(|k| take(by, k, &area));
}

/// The wires that `now` and `was` have as the return of something else, or have another current in.
fn wires_of_other(now: &[Arc<Area>], was: &[Arc<Area>]) -> BTreeSet<WireId> {
    let wires = |of: &[Arc<Area>]| -> BTreeMap<WireId, Back> { of.iter().flat_map(|a| a.wires.iter().map(|(w, b)| (*w, b.clone()))).collect() };
    let running = |of: &[Arc<Area>]| -> BTreeMap<WireId, u64> {
        of.iter().flat_map(|a| a.steps.iter().filter_map(|s| s.wire)).map(|(w, a)| (w, a.to_bits())).collect()
    };
    let mut out = different(&wires(now), &wires(was));
    out.extend(different(&running(now), &running(was)));
    out
}

impl Returns {
    /// The returns of `doc`, whose loads `tree` has and which draw what `drawn` says.
    pub(super) fn of(doc: &Paths<'_>, tree: &LoadTree, links: &Links, drawn: &dyn Fn(DeviceId) -> f64) -> Returns {
        let mut out = Returns { no_circuit: !has_circuit(tree), ..Returns::default() };
        if !out.no_circuit {
            let fed = Fed { doc, tree, links };
            out.work_out(fed, &regions(fed, doc.every_net().map(|(n, _)| n).filter(|n| starts(doc, *n))), drawn);
        }
        out
    }

    /// The returns after a change that reaches `touched`, these being those before it: the areas it reaches again, and those
    /// their current goes on to.
    pub(super) fn follow(
        mut self, doc: &Paths<'_>, tree: &LoadTree, links: &Links, drawn: &dyn Fn(DeviceId) -> f64, touched: &Touched,
    ) -> (Returns, BTreeSet<WireId>) {
        if self.no_circuit == has_circuit(tree) {
            let now = Returns::of(doc, tree, links, drawn);
            let changed = now.changed(&self);
            return (now, changed);
        }
        if self.no_circuit {
            return (self, BTreeSet::new());
        }
        let fed = Fed { doc, tree, links };
        let conn = doc.connectivity();
        let mut nets = touched.nets.clone();
        let mut again: BTreeSet<NetKey> = BTreeSet::new();
        for d in &touched.devices {
            nets.extend(doc.connection_points_of(*d).filter_map(|(t, _)| conn.net_of_connection_point(t)));
            again.extend([&self.circuits, &self.roots, &self.pole_in].into_iter().filter_map(|by| by.get(d)).flatten());
        }
        // Until no other area is on a net of theirs, and none has the current of theirs in it.
        let found = loop {
            let mut left: Vec<NetKey> = nets.iter().filter_map(|n| self.at.get(n)).flatten().chain(&again).copied().collect();
            again.clear();
            while let Some(a) = left.pop() {
                if let Some(area) = self.areas.get(&a).filter(|_| again.insert(a)) {
                    nets.extend(&area.nets);
                    left.extend(area.nets.iter().filter_map(|n| self.at.get(n)).flatten());
                    left.extend(area.roots.iter().filter_map(|c| self.pole_in.get(c)).flatten());
                }
            }
            let found = regions(fed, nets.iter().copied().filter(|n| starts(doc, *n)));
            let mut more: BTreeSet<NetKey> = BTreeSet::new();
            for r in found.values() {
                more.extend(r.seen.iter().filter_map(|n| self.at.get(n)).flatten());
                more.extend(r.roots.keys().filter_map(|c| self.pole_in.get(c)).flatten());
                // What comes past a pole that is new here is not known yet.
                let new = r.poles.keys().filter(|c| !self.past.contains_key(c));
                more.extend(new.filter_map(|c| self.roots.get(c)).flatten());
            }
            if more.is_subset(&again) {
                break found;
            }
            again.extend(more);
        };
        let was: Vec<Arc<Area>> = again.into_iter().filter_map(|a| self.forget(a)).collect();
        self.work_out(fed, &found, drawn);
        let changed = wires_of_other(&found.keys().filter_map(|a| self.areas.get(a)).cloned().collect::<Vec<_>>(), &was);
        (self, changed)
    }

    /// Take area `a` out.
    fn forget(&mut self, a: NetKey) -> Option<Arc<Area>> {
        let area = self.areas.remove(&a)?;
        take_all(&mut self.at, &area.seen, a);
        take_all(&mut self.points, &area.points, a);
        take_all(&mut self.loads, area.loads.keys(), a);
        take_all(&mut self.poles, area.poles.keys(), a);
        take_all(&mut self.roots, &area.roots, a);
        take_all(&mut self.pole_in, &area.pole_in, a);
        take_all(&mut self.circuits, &area.circuits, a);
        for w in area.wires.keys() {
            self.wires.remove(w);
        }
        Some(area)
    }

    /// Put in the areas of `regions`.
    fn work_out(&mut self, fed: Fed<'_>, regions: &BTreeMap<NetKey, Region>, drawn: &dyn Fn(DeviceId) -> f64) {
        for (a, r) in regions {
            put_all(&mut self.roots, r.roots.keys().copied(), *a);
            put_all(&mut self.pole_in, r.poles.keys().copied(), *a);
        }
        // What is past a pole is kept while it joins two areas: only the one before it may be worked out again.
        self.past.retain(|c, _| self.roots.contains_key(c) && self.pole_in.contains_key(c));
        running_past(regions, &self.roots, drawn, &mut self.past);
        // Loads in a diversity group do not all run at once, so what comes back is not the sum of what each draws.
        let sums = fed.doc.settings().power.groups.is_empty();
        for (a, r) in regions {
            let area = Area::of(fed, r, drawn, &self.past, sums);
            put_all(&mut self.at, area.seen.iter().copied(), *a);
            put_all(&mut self.points, area.points.iter().copied(), *a);
            put_all(&mut self.loads, area.loads.keys().copied(), *a);
            put_all(&mut self.poles, area.poles.keys().copied(), *a);
            put_all(&mut self.circuits, area.circuits.iter().copied(), *a);
            self.wires.extend(area.wires.keys().map(|w| (*w, *a)));
            self.areas.insert(*a, Arc::new(area));
        }
    }

    /// Whether point `t` is on a return, or a wire at it would join one.
    pub(super) fn has(&self, t: ConnectionPointId) -> bool {
        self.points.contains_key(&t)
    }

    /// What wire `w` is the return of.
    pub(super) fn wire(&self, w: WireId) -> Option<&Back> {
        self.areas.get(self.wires.get(&w)?)?.wires.get(&w)
    }

    /// The wires `self` and `other` size for something else, or that they have another current in.
    pub(super) fn changed(&self, other: &Returns) -> BTreeSet<WireId> {
        let differ = |a: &Returns, b: &Returns| -> Vec<Arc<Area>> {
            let same = |n: &NetKey, x: &Arc<Area>| b.areas.get(n).is_some_and(|y| Arc::ptr_eq(x, y) || x == y);
            a.areas.iter().filter(|(n, x)| !same(n, x)).map(|(_, x)| x.clone()).collect()
        };
        wires_of_other(&differ(self, other), &differ(other, self))
    }

    /// The loads whose way back goes by one of `wires`.
    pub(super) fn loads_by(&self, wires: &BTreeSet<WireId>) -> BTreeSet<DeviceId> {
        // The areas with one of them, and those whose current goes on to these.
        let mut left: Vec<NetKey> = wires.iter().filter_map(|w| self.wires.get(w)).copied().collect();
        let mut areas: BTreeSet<NetKey> = BTreeSet::new();
        while let Some(a) = left.pop() {
            if let Some(area) = self.areas.get(&a).filter(|_| areas.insert(a)) {
                left.extend(area.pole_in.iter().filter_map(|c| self.roots.get(c)).flatten());
            }
        }
        let mut known: BTreeMap<(NetKey, usize), bool> = BTreeMap::new();
        let mut by = |from: (NetKey, usize)| {
            let (mut way, mut at, mut found) = (Vec::new(), Some(from), false);
            while let Some(i) = at {
                let Some(s) = self.step(i) else { break };
                if let Some(k) = known.get(&i) {
                    found = *k;
                    break;
                }
                // Set now, so that a way that comes round to itself ends.
                known.insert(i, false);
                way.push(i);
                at = self.after(i.0, s);
            }
            for i in way.into_iter().rev() {
                found |= self.step(i).and_then(|s| s.wire).is_some_and(|(w, _)| wires.contains(&w));
                known.insert(i, found);
            }
            found
        };
        let loads: BTreeSet<DeviceId> = areas.iter().filter_map(|a| self.areas.get(a)).flat_map(|area| area.loads.keys().copied()).collect();
        loads.into_iter().filter(|d| self.starts_at(&self.loads, *d, |a| &a.loads).is_some_and(&mut by)).collect()
    }

    fn step(&self, (area, i): (NetKey, usize)) -> Option<&Step> {
        self.areas.get(&area)?.steps.get(i)
    }

    /// Where the way back of device `d` starts, by `of` the areas `by` names: in the last of them.
    fn starts_at(&self, by: &By<DeviceId>, d: DeviceId, of: impl Fn(&Area) -> &BTreeMap<DeviceId, usize>) -> Option<(NetKey, usize)> {
        let area = *by.get(&d)?.last()?;
        Some((area, *of(self.areas.get(&area)?).get(&d)?))
    }

    fn after(&self, area: NetKey, s: &Step) -> Option<(NetKey, usize)> {
        s.next.map(|i| (area, i)).or_else(|| self.starts_at(&self.poles, s.pole?, |a| &a.poles))
    }

    /// The volts lost on the way back of load `d`, with the wire that loses the most of them, `ohms` being the resistance
    /// of a wire over its length. None when the way, or a wire on it, is not all known.
    pub(super) fn drop_back(&self, d: DeviceId, ohms: &dyn Fn(WireId) -> Option<f64>) -> Option<Vec<(WireId, f64)>> {
        let mut out = Vec::new();
        let mut at = Some(self.starts_at(&self.loads, d, |a| &a.loads)?);
        let mut seen: BTreeSet<(NetKey, usize)> = BTreeSet::new();
        while let Some((i, s)) = at.and_then(|i| Some((i, self.step(i)?))) {
            let next = self.after(i.0, s);
            // One that comes round to itself has no end.
            if s.ring || !seen.insert(i) || (s.pole.is_some() && next.is_none()) {
                return None;
            }
            if let Some((w, amps)) = s.wire {
                out.push((w, ohms(w)? * amps));
            }
            at = next;
        }
        Some(out)
    }
}

/// Whether a source of `tree` is a circuit.
fn has_circuit(tree: &LoadTree) -> bool {
    tree.sources.values().any(|(ty, _)| *ty != SourceType::PlcBackplane)
}

impl Area {
    /// Region `r`, whose loads draw what `drawn` says and `past` its poles; `sums` when what comes back is the sum of it.
    fn of(fed: Fed<'_>, r: &Region, drawn: &dyn Fn(DeviceId) -> f64, past: &BTreeMap<DeviceId, f64>, sums: bool) -> Area {
        let circuits = &mut Circuits::of(fed, r);
        let mut out = Area {
            nets: r.nets.clone(),
            seen: r.seen.clone(),
            points: r.points.clone(),
            roots: r.roots.keys().copied().collect(),
            pole_in: r.poles.keys().copied().collect(),
            circuits: circuits.keys.iter().map(|k| k.device).chain(r.loads.keys().copied()).collect(),
            ..Area::default()
        };
        out.add(fed, circuits, r, drawn, past, sums);
        out
    }

    fn add(
        &mut self, Fed { doc, tree, .. }: Fed<'_>, circuits: &mut Circuits<'_>, r: &Region, drawn: &dyn Fn(DeviceId) -> f64,
        poles: &BTreeMap<DeviceId, f64>, sums: bool,
    ) {
        let ends = r.roots.is_empty();
        let roots: Vec<Place> =
            if ends { r.ends.iter().map(|t| Place::Point(*t)).collect() } else { r.roots.keys().map(|c| Place::Root(*c)).collect() };
        let Some(start) = roots.first().and_then(|p| r.graph.get(*p)).filter(|_| !(ends && roots.len() > MOST_ENDS)) else { return };
        let on = Tree { graph: &r.graph, found: r.graph.search(start, &BTreeSet::new()) };
        // The wires of each ring or join.
        let mut wires: BTreeMap<usize, Vec<WireId>> = BTreeMap::new();
        for (w, join) in &r.wires {
            if let Some(top) = on.found.top_of(*join) {
                wires.entry(top).or_default().push(*w);
            }
        }
        // A DC supply has one line.
        let dc = |c: &DeviceId| trace::is_power_supply(doc, *c);
        let one_line = !ends && r.roots.keys().all(dc);
        let mut names: Vec<Option<String>> = vec![None];
        let given = r.given(circuits, &on, one_line, &mut names, drawn, poles);
        let mut by_end: Option<BTreeMap<usize, Back>> = None;
        for root in &roots {
            let Some(at) = on.at(*root) else { continue };
            let to = To::new(&on, at);
            let (own, gives): (Option<BTreeSet<usize>>, Gives) = match root {
                Place::Root(c) => {
                    let keys = tree.sources.range(SourceKey { device: *c, output: None }..).take_while(|(k, _)| k.device == *c).map(|(k, _)| k);
                    let own = under(tree, keys).into_iter().filter_map(|k| circuits.number.get(k).copied()).collect();
                    (Some(own), (trace::amps_of(doc, *c, None), Most::Device(*c)))
                }
                _ => (None, (r.incoming(doc), Most::Incoming)),
            };
            let counts = |c: &usize| own.as_ref().map_or_else(|| !circuits.under_supply.contains(c), |own| own.contains(c));
            let mut at: BTreeMap<usize, Sum> = BTreeMap::new();
            for (place, of, running) in &given {
                let of: Vec<_> = of.iter().filter(|(_, c)| counts(c)).collect();
                if !of.is_empty() {
                    let sum = at.entry(*place).or_default();
                    for (line, c) in of {
                        if let Some(amps) = circuits.amps.get(*c).copied().flatten() {
                            sum.add(*line, *c, amps);
                        }
                    }
                    sum.running += running;
                }
            }
            let one_way = sums && roots.len() == 1 && names.len() < 3;
            let mut numbers: BTreeMap<usize, usize> = BTreeMap::new();
            let mut found: BTreeMap<usize, Back> = BTreeMap::new();
            gather(&to, at, &circuits.amps, &mut |from, next, sum| {
                let on = next.and_then(|(_, join)| Some((join, wires.get(&join)?)));
                if let Some((join, _)) = on
                    && let Some(back) = circuits.back(sum, gives)
                {
                    found.insert(join, back);
                }
                if one_way {
                    numbers.insert(from, self.steps.len());
                    let wire = on.and_then(|(_, ws)| if let [w] = ws.as_slice() { Some((*w, sum.running)) } else { None });
                    let ring = on.is_some_and(|(_, ws)| ws.len() > 1);
                    let pole = if let (None, Place::Root(c)) = (next, root) { r.roots.get(c).filter(|supply| !**supply).map(|_| *c) } else { None };
                    self.steps.push(Step { next: next.map(|(to, _)| to), wire, ring, pole });
                }
            });
            if one_way {
                self.link(r, &on, &numbers);
            }
            by_end = Some(match by_end {
                None => found,
                // By any of the ends it can come in at: the least. By either of two supplies: the larger.
                Some(mut all) if ends => {
                    all.retain(|join, _| found.contains_key(join));
                    for (join, b) in found {
                        all.entry(join).and_modify(|a| {
                            if b.amps < a.amps {
                                *a = b
                            }
                        });
                    }
                    all
                }
                Some(mut all) => {
                    for (join, b) in found {
                        match all.get(&join) {
                            Some(a) if a.amps >= b.amps => {}
                            _ => {
                                all.insert(join, b);
                            }
                        }
                    }
                    all
                }
            });
        }
        for (join, back) in by_end.into_iter().flatten() {
            self.wires.extend(wires.get(&join).into_iter().flatten().map(|w| (*w, back.clone())));
        }
    }

    /// Give the steps last added, `numbers` by their place, where each goes on, and the loads and poles of `r` theirs.
    fn link(&mut self, r: &Region, on: &Tree<'_>, numbers: &BTreeMap<usize, usize>) {
        for i in numbers.values() {
            if let Some(s) = self.steps.get_mut(*i) {
                s.next = s.next.and_then(|to| numbers.get(&to).copied());
            }
        }
        let at = |points: &[ConnectionPointId]| {
            let all: BTreeSet<Option<usize>> = points.iter().map(|t| numbers.get(&on.at(Place::Point(*t))?).copied()).collect();
            if all.len() == 1 { all.into_iter().next().flatten() } else { None }
        };
        self.loads.extend(r.loads.iter().filter_map(|(d, points)| Some((*d, at(points)?))));
        self.poles.extend(r.poles.iter().filter_map(|(d, points)| Some((*d, at(points)?))));
    }
}

/// Put in `past` the running current of the loads whose neutral goes through a pole of each protective device of `regions`;
/// `roots` says which area each has its load side in, and what is past one whose area is not among `regions` is there already.
fn running_past(regions: &BTreeMap<NetKey, Region>, roots: &By<DeviceId>, drawn: &dyn Fn(DeviceId) -> f64, past: &mut BTreeMap<DeviceId, f64>) {
    let of = |c: &DeviceId| regions.get(roots.get(c)?.last()?);
    let mut seen: BTreeSet<DeviceId> = BTreeSet::new();
    for c in regions.values().flat_map(|r| r.poles.keys()) {
        if of(c).is_some() {
            past.remove(c);
        }
    }
    for c in regions.values().flat_map(|r| r.poles.keys()) {
        let mut left = vec![(*c, false)];
        while let Some((c, ready)) = left.pop() {
            let Some(r) = of(&c) else { continue };
            if ready {
                past.insert(c, r.running(drawn, past));
            } else if seen.insert(c) {
                left.push((c, true));
                left.extend(r.poles.keys().map(|c| (*c, false)));
            }
        }
    }
}

/// Bring what is given back `at` each place together on the way `to` where it goes, telling `say` each place with the next one
/// and all that has come to it.
fn gather(to: &To<'_, '_>, mut at: BTreeMap<usize, Sum>, amps: &[Option<f64>], say: &mut dyn FnMut(usize, Option<(usize, usize)>, &Sum)) {
    // Every place on the way, and how many others come to it.
    let mut on: BTreeSet<usize> = BTreeSet::new();
    let mut before: BTreeMap<usize, usize> = BTreeMap::new();
    for from in at.keys() {
        let mut here = Some(*from);
        while let Some(p) = here.filter(|p| on.insert(*p)) {
            here = to.next(p).map(|(next, _)| next);
            here.iter().for_each(|next| *before.entry(*next).or_default() += 1);
        }
    }
    let mut ready: VecDeque<usize> = on.into_iter().filter(|p| !before.contains_key(p)).collect();
    while let Some(here) = ready.pop_front() {
        let sum = at.remove(&here).unwrap_or_default();
        let next = to.next(here);
        say(here, next, &sum);
        if let Some((n, _)) = next {
            let there = at.remove(&n).unwrap_or_default();
            at.insert(n, there.with(sum, amps));
            if let Some(left) = before.get_mut(&n) {
                *left -= 1;
                if *left == 0 {
                    ready.push_back(n);
                }
            }
        }
    }
}
