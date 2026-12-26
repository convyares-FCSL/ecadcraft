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
//! Excludes: what the wires can carry ([`super::circuit`]), and the balance of three phases.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::connectivity::wiring::{self, PotentialKind};
use ecad_model::objects::devices::PowerSupply;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, Node, PointRole, Polarity, WireId};

use super::graph::{Found, Graph};
use super::load_tree::{self, LoadTree, Reach, SourceKey, SourceType};
use super::trace;
use super::upstream::{Strips, exact};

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

/// The returns of a project.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Returns {
    wires: BTreeMap<WireId, Back>,
    steps: Vec<Step>,
    /// Where the way back of each load starts, and that of each protective device whose pole a neutral goes through.
    loads: BTreeMap<DeviceId, usize>,
    poles: BTreeMap<DeviceId, usize>,
    /// Every point on a return, and those a wire would join to one.
    points: BTreeSet<ConnectionPointId>,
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
}

/// What the tree says of the circuits.
struct Circuits<'a> {
    doc: &'a Document,
    /// Every source by its tag; a circuit is its place here.
    keys: Vec<&'a SourceKey>,
    amps: Vec<Option<f64>>,
    number: BTreeMap<&'a SourceKey, usize>,
    /// The circuits that feed each device, and the nets it is fed on.
    of: BTreeMap<DeviceId, BTreeMap<usize, BTreeSet<NetKey>>>,
    /// The circuits under a power supply or transformer.
    under_supply: BTreeSet<usize>,
    lines: BTreeMap<NetKey, Option<String>>,
}

impl<'a> Circuits<'a> {
    fn of(doc: &'a Document, tree: &'a LoadTree) -> Self {
        let mut keys: Vec<&SourceKey> = tree.sources.iter().filter(|(_, (ty, _))| *ty != SourceType::PlcBackplane).map(|(k, _)| k).collect();
        keys.sort_by_cached_key(|k| crate::locations::natural_key(&trace::device_words(doc, k.device, k.output.as_deref())));
        let number: BTreeMap<&SourceKey, usize> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let amps = keys.iter().map(|k| trace::amps_of(doc, k.device, k.output.as_deref())).collect();
        let mut of: BTreeMap<DeviceId, BTreeMap<usize, BTreeSet<NetKey>>> = BTreeMap::new();
        let mut under_supply = BTreeSet::new();
        for (key, i) in &number {
            let Some((ty, walk)) = tree.sources.get(*key) else { continue };
            let mut feeds = |d: DeviceId, on: &mut dyn Iterator<Item = NetKey>| of.entry(d).or_default().entry(*i).or_default().extend(on);
            walk.loads.iter().for_each(|(d, on)| feeds(*d, &mut on.iter().copied()));
            for (k, on) in &walk.branch_nets {
                if tree.sources.get(k).is_some_and(|(ty, _)| !ty.passes_through()) {
                    feeds(k.device, &mut on.iter().copied());
                }
            }
            // A device with no current typed is no load, and its wires are sized all the same.
            for (t, n) in &walk.ends {
                if let Some(c) = doc.connection_points().get(t).and_then(|x| x.device())
                    && matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::General))
                {
                    feeds(c, &mut std::iter::once(*n));
                }
            }
            if !ty.passes_through() {
                under_supply.extend(under(tree, [*key]).into_iter().filter_map(|k| number.get(k)));
            }
        }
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
fn under<'a>(tree: &'a LoadTree, from: impl IntoIterator<Item = &'a SourceKey>) -> BTreeSet<&'a SourceKey> {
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

/// The regions of `doc`.
fn regions(doc: &Document, circuits: &Circuits<'_>) -> Vec<Region> {
    // Whether each potential is a return is asked once.
    let mut seen: BTreeSet<NetKey> = BTreeSet::new();
    let mut out = Vec::new();
    let mut strips = Strips::default();
    if !doc.settings().wiring.potentials.iter().any(|p| p.kind == Some(PotentialKind::Return)) {
        return out;
    }
    for (n, net) in doc.connectivity().nets() {
        if (net.potentials.is_empty() && net.names.is_empty()) || net.wires.is_empty() || seen.contains(&n) {
            continue;
        }
        let (kind, on) = potential(doc, n);
        if kind == Some(PotentialKind::Return) {
            out.push(region(doc, circuits, n, on, &mut strips, &mut seen));
        }
    }
    out
}

/// The region of net `n`.
fn region(doc: &Document, circuits: &Circuits<'_>, n: NetKey, on: Option<String>, strips: &mut Strips, seen: &mut BTreeSet<NetKey>) -> Region {
    let conn = doc.connectivity();
    let mut r = Region { on, ..Region::default() };
    let mut left = vec![n];
    seen.insert(n);
    while let Some(n) = left.pop() {
        let Some(net) = conn.net(n) else { continue };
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
            let cross = r.at(doc, circuits, *t, strips);
            r.points.insert(*t);
            r.points.extend(cross.iter().copied());
            // To a net that is no line and no earth.
            for x in &cross {
                let Some(m) = conn.net_of(&Node::ConnectionPoint(*x)) else { continue };
                if seen.contains(&m) || matches!(potential(doc, m), (kind, Some(_)) if kind != Some(PotentialKind::Return)) {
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
    fn at(&mut self, doc: &Document, circuits: &Circuits<'_>, t: ConnectionPointId, strips: &mut Strips) -> Vec<ConnectionPointId> {
        let Some(c) = doc.connection_points().get(&t).filter(|x| !x.protective_earth).and_then(|x| x.device()) else { return Vec::new() };
        if let Some(strip) = strips.of(doc, c) {
            return self.at_terminal(c, t, strip);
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
            Reach::Stop if circuits.of.contains_key(&c) && !load_tree::is_load(doc, c) => {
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

    fn at_terminal(&mut self, c: DeviceId, t: ConnectionPointId, strip: &super::upstream::Strip) -> Vec<ConnectionPointId> {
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

impl Returns {
    /// The returns of `doc`, whose loads `tree` has and which draw what `drawn` says.
    pub(super) fn of(doc: &Document, tree: &LoadTree, drawn: &dyn Fn(DeviceId) -> f64) -> Returns {
        let mut out = Returns::default();
        let mut circuits = Circuits::of(doc, tree);
        if circuits.keys.is_empty() {
            return out;
        }
        let regions = regions(doc, &circuits);
        // Loads in a diversity group do not all run at once, so what comes back is not the sum of what each draws.
        let sums = doc.settings().power.groups.is_empty();
        let poles = running_past(&regions, drawn);
        for r in &regions {
            out.points.extend(r.points.iter().copied());
            out.add(doc, tree, &mut circuits, r, drawn, &poles, sums);
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn add(
        &mut self, doc: &Document, tree: &LoadTree, circuits: &mut Circuits<'_>, r: &Region, drawn: &dyn Fn(DeviceId) -> f64,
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

    /// Whether point `t` is on a return, or a wire at it would join one.
    pub(super) fn has(&self, t: ConnectionPointId) -> bool {
        self.points.contains(&t)
    }

    /// What wire `w` is the return of.
    pub(super) fn wire(&self, w: WireId) -> Option<&Back> {
        self.wires.get(&w)
    }

    /// The wires `self` and `other` size for something else, or that they have another current in.
    pub(super) fn changed(&self, other: &Returns) -> BTreeSet<WireId> {
        if self == other {
            return BTreeSet::new();
        }
        let all = self.wires.keys().chain(other.wires.keys());
        let mut out: BTreeSet<WireId> = all.filter(|w| self.wires.get(w) != other.wires.get(w)).copied().collect();
        let running = |r: &Returns| r.steps.iter().filter_map(|s| s.wire).map(|(w, a)| (w, a.to_bits())).collect::<BTreeMap<_, _>>();
        let (now, was) = (running(self), running(other));
        out.extend(now.iter().filter(|(w, a)| was.get(w) != Some(a)).map(|(w, _)| *w));
        out.extend(was.into_keys().filter(|w| !now.contains_key(w)));
        out
    }

    /// The loads whose way back goes by one of `wires`.
    pub(super) fn loads_by(&self, wires: &BTreeSet<WireId>) -> BTreeSet<DeviceId> {
        if wires.is_empty() || !self.steps.iter().any(|s| s.wire.is_some_and(|(w, _)| wires.contains(&w))) {
            return BTreeSet::new();
        }
        let mut known: Vec<Option<bool>> = vec![None; self.steps.len()];
        let mut by = |from: usize| {
            let (mut way, mut at, mut found) = (Vec::new(), Some(from), false);
            while let Some(i) = at {
                let Some(s) = self.steps.get(i) else { break };
                if let Some(k) = known.get(i).copied().flatten() {
                    found = k;
                    break;
                }
                // Set now, so that a way that comes round to itself ends.
                if let Some(k) = known.get_mut(i) {
                    *k = Some(false);
                }
                way.push(i);
                at = self.after(s);
            }
            for i in way.into_iter().rev() {
                found |= self.steps.get(i).and_then(|s| s.wire).is_some_and(|(w, _)| wires.contains(&w));
                if let Some(k) = known.get_mut(i) {
                    *k = Some(found);
                }
            }
            found
        };
        self.loads.iter().filter(|(_, from)| by(**from)).map(|(d, _)| *d).collect()
    }

    fn after(&self, s: &Step) -> Option<usize> {
        s.next.or_else(|| self.poles.get(&s.pole?).copied())
    }

    /// The volts lost on the way back of load `d`, with the wire that loses the most of them, `ohms` being the resistance
    /// of a wire over its length. None when the way, or a wire on it, is not all known.
    pub(super) fn drop_back(&self, d: DeviceId, ohms: &dyn Fn(WireId) -> Option<f64>) -> Option<Vec<(WireId, f64)>> {
        let mut out = Vec::new();
        let mut at = Some(*self.loads.get(&d)?);
        let mut left = self.steps.len();
        while let Some(s) = at.and_then(|i| self.steps.get(i)) {
            if s.ring || left == 0 || (s.pole.is_some() && self.after(s).is_none()) {
                return None;
            }
            left -= 1;
            if let Some((w, amps)) = s.wire {
                out.push((w, ohms(w)? * amps));
            }
            at = self.after(s);
        }
        Some(out)
    }
}

/// The running current of the loads whose neutral goes through a pole of each protective device.
fn running_past(regions: &[Region], drawn: &dyn Fn(DeviceId) -> f64) -> BTreeMap<DeviceId, f64> {
    let of: BTreeMap<DeviceId, usize> = regions.iter().enumerate().flat_map(|(i, r)| r.roots.keys().map(move |c| (*c, i))).collect();
    let mut out: BTreeMap<DeviceId, f64> = BTreeMap::new();
    let mut seen: BTreeSet<DeviceId> = BTreeSet::new();
    for c in regions.iter().flat_map(|r| r.poles.keys()) {
        let mut left = vec![(*c, false)];
        while let Some((c, ready)) = left.pop() {
            let Some(r) = of.get(&c).and_then(|i| regions.get(*i)) else { continue };
            if ready {
                out.insert(c, r.running(drawn, &out));
            } else if seen.insert(c) {
                left.push((c, true));
                left.extend(r.poles.keys().map(|c| (*c, false)));
            }
        }
    }
    out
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
