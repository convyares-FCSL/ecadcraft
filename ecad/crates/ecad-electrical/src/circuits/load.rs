//! Load current: where a subject's load comes from ([`LoadSource`]).
//!
//! [`TypedLoads`] reads a subject's own `load` property; [`PowerLoads`] reads the running current
//! through its net from the load tree ([`NetLoads`]). [`Loads`] composes them so that a typed load
//! wins.
//!
//! # Semantics
//! The current through a net is, for each source whose walk crossed it, the running current of the
//! loads and branches past that net: those some way from the source's output leads to through it
//! ([`super::ways`]), whichever contacts are closed, with that source's diversity groups applied to just those
//! loads. Of a breaker of several poles, a net carries what is fed through its own poles. A net crossed by walks from two sources takes the larger. A net whose loads give no current
//! has none. A load that is reached past two sources side by side counts once in what feeds both.
//!
//! A wire carries what of its net's loads is past it, by the drawn wires ([`super::wire_loads`]); where its direction cannot
//! be known, all its net does, and that is said ([`Load::all_of`]). One beside another, by contacts in parallel, can carry a
//! part of what that carries: the most it can be is told apart ([`NetLoads::beside`]). A cable carries what its most loaded core does.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_model::{DeviceId, Document, NetKey, WireId};

use super::budget::{self, CurrentFrom, Drawn, Options};
use super::load_tree::{self, LoadTree, SourceKey, SourceType};
use super::supply::{self, Given};
use super::ways::{Reached, Ways};
use super::wire_loads::{Carried, Directions};
use crate::circuits::RatedSubject;

/// Where a load came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LoadFrom {
    Typed,
    Power,
}

/// The most that can flow in a wire while contacts join two places of the net that feeds it.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct Beside {
    pub amps: f64,
    /// Whether the current of every load in it is known; else it can be more.
    pub whole: bool,
}

/// A running design current (Ib).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    pub amps: f64,
    pub from: LoadFrom,
    /// Whether it is all of it: a typed one is; Power's leaves out the loads whose current is not known.
    pub whole: bool,
    /// All the current of this net, as which way the wire is fed is not known: never less than its own.
    pub all_of: Option<NetKey>,
}

/// A source of design currents.
pub trait LoadSource {
    /// The running design current of a rated subject, if known.
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load>;
}

/// The subject's own `load` property (A).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TypedLoads;

impl LoadSource for TypedLoads {
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        let (_, load) = s.inputs(doc);
        load.map(|amps| Load { amps, from: LoadFrom::Typed, whole: true, all_of: None })
    }
}

impl Beside {
    fn or(self, other: Beside) -> Beside {
        Beside { amps: self.amps.max(other.amps), whole: self.whole && other.whole }
    }
}

/// What a net, or a wire of it, carries to the loads past it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Past {
    /// The running current (A).
    pub(super) amps: f64,
    /// That and the largest single start past it, or every start when all start at once.
    peak: f64,
    /// Of it, the current of the loads between two lines, by the two.
    pub(super) across: BTreeMap<[String; 2], f64>,
    /// A load past it has no known current, or is left out: the current here is not all of it.
    partial: bool,
    /// Each different supply the loads past it are connected to (none: the potentials of one do not say).
    pub(super) supplies: Vec<Option<Given>>,
}

impl Past {
    /// The same net by the walk of another source, or by another of its wires: the larger current, and what either says of
    /// the loads.
    fn or(self, other: Past) -> Past {
        let (mut most, least) = if other.amps > self.amps { (other, self) } else { (self, other) };
        most.partial |= least.partial;
        least.supplies.into_iter().for_each(|g| add(&mut most.supplies, g));
        most
    }
}

/// What the load tree says of each net: the running current through it, whether that is all of it, and the supply its
/// loads are connected to; and what each device draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetLoads {
    past: BTreeMap<NetKey, Past>,
    /// Of each net of several wires, what each wire of it carries. A wire that is not there may carry all the net does.
    wires: BTreeMap<NetKey, BTreeMap<WireId, Past>>,
    /// The most each wire beside another can carry, when that is more than its own loads.
    beside: BTreeMap<WireId, Beside>,
    /// The sources that give a current and feed a load whose own is not known: Power says that of them.
    partial_sources: BTreeSet<SourceKey>,
    /// What each device that draws a current draws; the larger under two sources.
    drawn: BTreeMap<DeviceId, (f64, CurrentFrom)>,
}

/// The supply each load and each power supply's or transformer's input is connected to: what the potentials its sides
/// reach give together, wherever they run. A load's sides are its points ([`crate::checks::miswired::sides_of_load`]), a
/// supply's its input points; any other device's are the nets it was reached on, by every source, and its returns.
fn connected(doc: &Document, tree: &LoadTree) -> BTreeMap<DeviceId, Option<Given>> {
    let mut nets: BTreeMap<DeviceId, BTreeSet<NetKey>> = BTreeMap::new();
    for (_, walk) in tree.sources.values() {
        for (d, on) in &walk.loads {
            nets.entry(*d).or_default().extend(on);
        }
        for (k, on) in &walk.branch_nets {
            if tree.sources.get(k).is_some_and(|(ty, _)| !ty.passes_through()) {
                nets.entry(k.device).or_default().extend(on);
            }
        }
    }
    let conn = doc.connectivity();
    let net_of = |t| conn.net_of(&ecad_model::Node::ConnectionPoint(t));
    nets.into_iter()
        .map(|(d, mut on)| {
            // A power supply's outputs say nothing of its input.
            let inputs = || doc.connection_points_of(d).filter(|(_, p)| p.role != Some(ecad_model::PointRole::Output) && !p.protective_earth);
            let supplies = matches!(doc.devices().get(&d).map(|x| &x.device_type), Some(ecad_model::DeviceType::PowerSupply(_)));
            let sides = if supplies { inputs().map(|(t, _)| t).collect() } else { crate::checks::miswired::sides_of_load(doc, d) };
            if sides.is_empty() {
                on.extend(inputs().filter_map(|(t, _)| net_of(t)).filter(|n| supply::is_return(doc, *n)));
            } else {
                on = sides.into_iter().filter_map(net_of).collect();
            }
            (d, supply::of_load(doc, on))
        })
        .collect()
}

/// The current in the most loaded line of a source.
pub(super) struct MostLoaded {
    pub(super) running: f64,
    /// The largest peak of its lines, which may be another line's.
    pub(super) peak: f64,
    /// The line, when another carries less and it can be told.
    pub(super) line: Option<String>,
}

/// The walks of the load tree, read net by net. The sums it reads are those worked out so far: a source's own, and
/// those of the sources under it.
pub(super) struct Flows<'a> {
    doc: &'a Document,
    tree: &'a LoadTree,
    opts: Options,
    /// What each load is connected to; empty when only currents are asked for.
    of: BTreeMap<DeviceId, Option<Given>>,
    /// The ways of each walk read so far, and what is past each of its nets.
    read: BTreeMap<&'a SourceKey, (Ways<'a>, BTreeMap<NetKey, Reached<'a>>)>,
    /// What each source gives through some of its nets, worked out once.
    known: BTreeMap<(&'a SourceKey, BTreeSet<NetKey>), Past>,
    side_by_side: SideBySide<'a>,
}

/// What more than one source feeds, so that a source above can reach it twice.
struct SideBySide<'a> {
    /// The loads, and the power supplies and transformers.
    loads: BTreeSet<DeviceId>,
    /// The sources with one of those past them that current passes through.
    above: BTreeSet<&'a SourceKey>,
}

impl<'a> SideBySide<'a> {
    fn of(tree: &'a LoadTree) -> Self {
        let passes = |k: &SourceKey| tree.sources.get(k).is_some_and(|(ty, _)| ty.passes_through());
        let mut feeds: BTreeMap<DeviceId, usize> = BTreeMap::new();
        let mut parents: BTreeMap<&SourceKey, Vec<&'a SourceKey>> = BTreeMap::new();
        for (key, (_, walk)) in &tree.sources {
            walk.loads.keys().for_each(|d| *feeds.entry(*d).or_default() += 1);
            for k in &walk.branches {
                if passes(k) {
                    parents.entry(k).or_default().push(key);
                } else {
                    *feeds.entry(k.device).or_default() += 1;
                }
            }
        }
        let mut loads: BTreeSet<DeviceId> = feeds.into_iter().filter(|(_, n)| *n > 1).map(|(d, _)| d).collect();
        // All that is past a breaker of two sources is of both too.
        let mut left: Vec<&SourceKey> = parents.iter().filter(|(_, of)| of.len() > 1).map(|(k, _)| *k).collect();
        let mut seen: BTreeSet<&SourceKey> = BTreeSet::new();
        while let Some(k) = left.pop() {
            let Some((_, walk)) = tree.sources.get(k).filter(|_| seen.insert(k)) else { continue };
            loads.extend(walk.loads.keys());
            loads.extend(walk.branches.iter().filter(|b| !passes(b)).map(|b| b.device));
            left.extend(walk.branches.iter().filter(|b| passes(b)));
        }
        let mut above: BTreeSet<&'a SourceKey> = BTreeSet::new();
        let holds =
            |w: &load_tree::Walk| w.loads.keys().any(|d| loads.contains(d)) || w.branches.iter().any(|k| !passes(k) && loads.contains(&k.device));
        let mut left: Vec<&'a SourceKey> = tree.sources.iter().filter(|(k, (_, w))| passes(k) && holds(w)).map(|(k, _)| k).collect();
        while let Some(k) = left.pop() {
            if above.insert(k) {
                left.extend(parents.get(k).into_iter().flatten().filter(|p| passes(p)));
            }
        }
        SideBySide { loads, above }
    }
}

/// What a sum has counted of all that is fed by two sources, to count each once.
#[derive(Default)]
struct Counted<'a> {
    loads: BTreeSet<DeviceId>,
    /// Each breaker with the nets of its poles.
    sources: BTreeSet<(&'a SourceKey, BTreeSet<NetKey>)>,
}

impl<'a> Flows<'a> {
    /// The currents alone, what the loads are connected to left out.
    pub(super) fn new(doc: &'a Document, tree: &'a LoadTree, opts: Options) -> Self {
        Flows { doc, tree, opts, of: BTreeMap::new(), read: BTreeMap::new(), known: BTreeMap::new(), side_by_side: SideBySide::of(tree) }
    }

    /// Read source `key`'s walk net by net, once.
    fn read(&mut self, key: &'a SourceKey) -> Option<&(Ways<'a>, BTreeMap<NetKey, Reached<'a>>)> {
        if !self.read.contains_key(key) {
            let (_, walk) = self.tree.sources.get(key)?;
            let ways = Ways::of(walk);
            let nets = ways.nets();
            self.read.insert(key, (ways, nets));
        }
        self.read.get(key)
    }

    /// The most loaded line of source `key`, which current passes through: each of its poles with the loads fed through
    /// it, as [`NetLoads`] gives them to the pole's net.
    pub(super) fn most_loaded(&mut self, budget: &budget::Budget, key: &'a SourceKey) -> Option<MostLoaded> {
        let (ty, walk) = self.tree.sources.get(key)?;
        let lines: Vec<(Option<NetKey>, Past)> =
            load_tree::lines(self.doc, key, *ty, walk).into_iter().map(|(n, nets)| (n, self.past(budget, key, nets))).collect();
        let peak = lines.iter().map(|(_, p)| p.peak).fold(0.0, f64::max);
        // The first of equals, so the lines' order decides.
        let (net, most) = lines.iter().reduce(|a, b| if b.1.amps > a.1.amps { b } else { a })?;
        let differ = lines.iter().any(|(_, p)| most.amps - p.amps > 1e-9);
        let line = net.filter(|_| differ).and_then(|n| supply::line_of(self.doc, n));
        Some(MostLoaded { running: most.amps, peak, line })
    }

    /// All that source `key` feeds, whatever line it is on.
    pub(super) fn together(&mut self, budget: &budget::Budget, key: &'a SourceKey) -> Option<MostLoaded> {
        let (_, walk) = self.tree.sources.get(key)?;
        let all = Reached::all(walk);
        let past = self.sum(budget, key, &all);
        Some(MostLoaded { running: past.amps, peak: past.peak, line: None })
    }

    /// What source `key` gives through `nets` of its walk, each load once however many of them lead to it. A source
    /// under it that current passes through (a breaker) gives what its own poles on those nets do.
    fn past(&mut self, budget: &budget::Budget, key: &'a SourceKey, nets: BTreeSet<NetKey>) -> Past {
        if let Some(p) = self.known.get(&(key, nets.clone())) {
            return p.clone();
        }
        let all = self.reached(key, &nets);
        let out = self.sum(budget, key, &all);
        self.known.insert((key, nets), out.clone());
        out
    }

    /// What is past any of `nets` of source `key`'s walk.
    fn reached(&mut self, key: &'a SourceKey, nets: &BTreeSet<NetKey>) -> Reached<'a> {
        let mut all = Reached::default();
        if let Some((_, per)) = self.read(key) {
            nets.iter().filter_map(|n| per.get(n)).for_each(|r| all.add(r));
        }
        all
    }

    /// What source `key` gives to the loads and the sources under it of `reached`, each load once.
    fn sum(&mut self, budget: &budget::Budget, key: &'a SourceKey, reached: &Reached<'a>) -> Past {
        self.sum_of_the_rest(budget, key, reached, &mut Counted::default())
    }

    /// [`Self::sum`] of what `counted` does not have yet.
    fn sum_of_the_rest(&mut self, budget: &budget::Budget, key: &'a SourceKey, reached: &Reached<'a>, counted: &mut Counted<'a>) -> Past {
        let mut out = Past::default();
        let Some(sums) = budget.sources.get(key) else { return out };
        // Of sources that feed each other, more can come round to all but one load's own lead.
        out.partial = reached.left_out || (budget.in_a_loop(key) && (reached.further || reached.loads.len() + reached.branches.len() > 1));
        // Both lists are in the order of the walk's own maps.
        let found = |d: &DeviceId| sums.loads.binary_search_by(|l| l.device.cmp(d)).ok().and_then(|i| sums.loads.get(i));
        let mut loads: Vec<_> = reached.loads.iter().filter_map(found).collect();
        loads.retain(|l| !self.side_by_side.loads.contains(&l.device) || counted.loads.insert(l.device));
        // Each load with the two lines it is between, if it is.
        let mut between: BTreeMap<[String; 2], Vec<(f64, Option<&str>)>> = BTreeMap::new();
        for l in &loads {
            let given = self.of.get(&l.device).cloned().flatten();
            if let Some(pair) = given.as_ref().and_then(|g| g.between.clone()) {
                between.entry(pair).or_default().push((l.amps, l.group.as_deref()));
            }
            out.partial |= l.from.is_missing();
            add(&mut out.supplies, given);
        }
        let running = |of: &mut dyn Iterator<Item = (f64, Option<&str>)>| budget::diversified(self.doc, of, self.opts).0;
        out.amps = running(&mut loads.iter().map(|l| (l.amps, l.group.as_deref())));
        out.across = between.into_iter().map(|(pair, of)| (pair, running(&mut of.into_iter()))).collect();
        let mut steps: Vec<f64> = loads.iter().map(|l| l.peak - l.amps).collect();
        for (k, at) in &reached.branches {
            let Some(d) = sums.branches.binary_search_by(|d| d.key.cmp(k)).ok().and_then(|i| sums.branches.get(i)) else {
                // It feeds this one back, so its draw is left out.
                out.partial = true;
                continue;
            };
            let Some((ty, walk)) = self.tree.sources.get(*k) else { continue };
            let p = if ty.passes_through() {
                let nets = load_tree::poles(self.doc, k, *ty, walk, at);
                if !self.side_by_side.above.contains(k) {
                    self.past(budget, k, nets)
                } else if counted.sources.insert((*k, nets.clone())) {
                    let reached = self.reached(k, &nets);
                    self.sum_of_the_rest(budget, k, &reached, counted)
                } else {
                    continue;
                }
            } else if self.side_by_side.loads.contains(&k.device) && !counted.loads.insert(k.device) {
                continue;
            } else {
                let given = self.of.get(&k.device).cloned().flatten();
                Past {
                    amps: d.amps,
                    peak: d.peak,
                    across: given.as_ref().and_then(|g| g.between.clone()).map(|pair| (pair, d.amps)).into_iter().collect(),
                    partial: d.from.is_missing() || budget.sources.get(*k).is_some_and(|s| s.partial),
                    supplies: vec![given],
                }
            };
            out.amps += p.amps;
            steps.push(p.peak - p.amps);
            p.across.into_iter().for_each(|(pair, a)| *out.across.entry(pair).or_default() += a);
            out.partial |= p.partial;
            p.supplies.into_iter().for_each(|g| add(&mut out.supplies, g));
        }
        out.peak = budget::peak(out.amps, steps.into_iter(), self.opts);
        out
    }

    /// What each wire of a net of source `key`'s walk carries.
    fn by_wire(&mut self, budget: &budget::Budget, key: &'a SourceKey, carried: &Carried<'a>) -> BTreeMap<WireId, Past> {
        let past: Vec<Past> = carried
            .reached
            .iter()
            .map(|r| {
                let mut p = self.sum(budget, key, r);
                p.partial |= r.elsewhere;
                p
            })
            .collect();
        carried.wires.iter().filter_map(|(w, i)| Some((*w, past.get(*i)?.clone()))).collect()
    }
}

fn add(to: &mut Vec<Option<Given>>, g: Option<Given>) {
    if !to.contains(&g) {
        to.push(g);
    }
}

/// What each device draws, by the budget `b` of `tree`: under the source that gives it most, or on its own when no source
/// is known.
fn drawn_by_each(doc: &Document, tree: &LoadTree, b: &budget::Budget) -> BTreeMap<DeviceId, (f64, CurrentFrom)> {
    let mut out: BTreeMap<DeviceId, (f64, CurrentFrom)> = BTreeMap::new();
    for sb in tree.sources.keys().filter_map(|key| b.sources.get(key)) {
        let supplies = sb.branches.iter().filter(|d| b.sources.get(&d.key).is_some_and(|s| !s.ty.passes_through()));
        let draws = sb.loads.iter().map(|l| (l.device, l.amps, &l.from)).chain(supplies.map(|d| (d.key.device, d.amps, &d.from)));
        for (device, amps, from) in draws {
            let e = out.entry(device).or_insert_with(|| (amps, from.clone()));
            if amps > e.0 {
                *e = (amps, from.clone());
            }
        }
    }
    for c in doc.devices().keys() {
        if !out.contains_key(c) && budget::draws(doc, *c) {
            let feeds = b.sources.get(&SourceKey { device: *c, output: None });
            let feeds = feeds.filter(|s| matches!(s.ty, SourceType::PowerSupply | SourceType::Transformer)).map(|s| s.running);
            out.insert(*c, budget::running_alone(doc, *c, feeds));
        }
    }
    out
}

impl NetLoads {
    /// The currents of `tree` on `doc`, diversity applied.
    pub fn of(doc: &Document, tree: &LoadTree) -> NetLoads {
        let opts = Options::default();
        let mut flows = Flows::new(doc, tree, opts);
        let b = budget::budget_with(doc, tree, opts, &|_| None, &mut flows);
        let partial_sources = b.sources.iter().filter(|(_, s)| s.partial && s.capacity.is_some()).map(|(k, _)| k.clone()).collect();
        // What the loads are connected to is asked for now, so what was worked out without it goes.
        flows.of = connected(doc, tree);
        flows.known.clear();
        let mut past: BTreeMap<NetKey, Past> = BTreeMap::new();
        for key in tree.sources.keys() {
            let nets: Vec<(NetKey, bool)> = flows.read(key).map(|(_, per)| per.iter().map(|(n, r)| (*n, r.elsewhere)).collect()).unwrap_or_default();
            for (n, elsewhere) in nets {
                let mut p = flows.past(&b, key, BTreeSet::from([n]));
                p.partial |= elsewhere;
                let p = match past.remove(&n) {
                    Some(q) => q.or(p),
                    None => p,
                };
                past.insert(n, p);
            }
        }
        let mut directions = Directions::new(doc, tree);
        let mut wires: BTreeMap<NetKey, BTreeMap<WireId, Past>> = BTreeMap::new();
        for (key, (_, walk)) in &tree.sources {
            for n in &walk.nets {
                // One wire carries all its net does.
                let several = doc.connectivity().net(*n).is_some_and(|net| net.wires.len() > 1);
                if several && past.contains_key(n) && !wires.contains_key(n) {
                    let carried = flows.read(key).and_then(|(ways, _)| directions.carried(ways, key, *n));
                    let mut by = carried.map(|c| flows.by_wire(&b, key, &c));
                    // Which of its wires the rest comes by is not known.
                    if walk.elsewhere.contains(n) {
                        by.iter_mut().flat_map(|by| by.values_mut()).for_each(|p| p.partial = true);
                    }
                    wires.insert(*n, by.unwrap_or_default());
                }
            }
        }
        let drawn = drawn_by_each(doc, tree, &b);
        let mut out = NetLoads { past, wires, beside: BTreeMap::new(), partial_sources, drawn };
        for key in tree.sources.keys() {
            for (on, reached) in flows.read(key).map(|(ways, _)| directions.beside(ways, key)).unwrap_or_default() {
                let p = flows.sum(&b, key, &reached);
                let most = Beside { amps: p.amps, whole: !p.partial };
                for w in on {
                    let own = out.wire(doc, w);
                    if own.is_none_or(|own| most.amps > own.amps + 1e-9 || (own.whole && !most.whole)) {
                        out.beside.entry(w).and_modify(|b| *b = b.or(most)).or_insert(most);
                    }
                }
            }
        }
        out
    }

    /// The most that can flow in `s` while contacts join two places of the net that feeds it, when that is more than what
    /// its own loads draw: they take a share, which is not known, of what the net's own wire between those places carries.
    pub fn beside(&self, doc: &Document, s: RatedSubject) -> Option<Beside> {
        let of = |w: WireId| self.beside.get(&w).copied();
        match s {
            RatedSubject::Wire(w) => of(w),
            RatedSubject::Cable(k) => doc.cables().get(&k)?.cores.iter().filter_map(|m| of(m.wire()?)).reduce(Beside::or),
        }
    }

    /// What wire `w` of net `n` carries, and whether that is all the net does as its own part is not known.
    fn wire_past(&self, n: NetKey, w: WireId) -> Option<(&Past, bool)> {
        let all = self.past.get(&n)?;
        Some(match self.wires.get(&n) {
            None => (all, false),
            Some(by) => by.get(&w).map_or((all, true), |own| (own, false)),
        })
    }

    /// What `s` carries on each net it is on: a wire's own, or that of a cable's most loaded core on the net; with whether
    /// that is all the net does.
    pub(super) fn through(&self, doc: &Document, s: RatedSubject) -> Vec<(NetKey, Past, bool)> {
        let conn = doc.connectivity();
        let wires: Vec<WireId> = match s {
            RatedSubject::Wire(w) => vec![w],
            RatedSubject::Cable(k) => doc.cables().get(&k).into_iter().flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).collect(),
        };
        let mut out: Vec<(NetKey, Past, bool)> = Vec::new();
        for w in wires {
            let Some(n) = conn.net_of_conductor(w) else { continue };
            let (own, all_of) = self.wire_past(n, w).map_or_else(|| (Past::default(), false), |(p, all)| (p.clone(), all));
            match out.iter_mut().find(|(m, ..)| *m == n) {
                Some((_, p, all)) => {
                    *all |= all_of;
                    *p = std::mem::take(p).or(own);
                }
                None => out.push((n, own, all_of)),
            }
        }
        out
    }

    /// The current through wire `w`, also when it is none; nothing for a wire no source reaches.
    pub fn wire(&self, doc: &Document, w: WireId) -> Option<Load> {
        let n = doc.connectivity().net_of_conductor(w)?;
        let (p, all) = self.wire_past(n, w)?;
        Some(Load { amps: p.amps, from: LoadFrom::Power, whole: !p.partial, all_of: all.then_some(n) })
    }

    /// The sources whose row in Power's checks says that not all of their load is known.
    pub(crate) fn partial_sources(&self) -> impl Iterator<Item = &SourceKey> {
        self.partial_sources.iter()
    }

    /// Each different supply the loads past net `n` are connected to.
    pub(crate) fn supplies(&self, n: NetKey) -> &[Option<Given>] {
        self.past.get(&n).map_or(&[], |p| p.supplies.as_slice())
    }

    /// The current through net `n`.
    pub fn net(&self, n: NetKey) -> Option<f64> {
        self.past.get(&n).map(|p| p.amps).filter(|a| *a > 0.0)
    }

    /// The nets of which `self` and `other` say something different.
    pub fn changed(&self, doc: &Document, other: &NetLoads) -> Vec<NetKey> {
        let nets: BTreeSet<NetKey> = self.past.keys().chain(other.past.keys()).copied().collect();
        let on = |w: &WireId| self.beside.get(w) != other.beside.get(w);
        let beside = |n: &NetKey| doc.connectivity().net(*n).is_some_and(|net| net.wires.iter().any(on));
        nets.into_iter().filter(|n| self.past.get(n) != other.past.get(n) || self.wires.get(n) != other.wires.get(n) || beside(n)).collect()
    }

    /// What device `c` draws: its running current as Power has it, or why there is none.
    pub fn drawn_by(&self, doc: &Document, c: DeviceId) -> Drawn {
        self.drawn.get(&c).map_or(Drawn::NoLoad, |d| budget::drawn(doc, c, d.clone()))
    }

    /// Whether a motor's current hangs on what its wires come from, however far back.
    pub(crate) fn follow_a_motor(&self) -> bool {
        self.drawn.values().any(|(_, from)| matches!(from, CurrentFrom::Motor { .. } | CurrentFrom::MotorNoCurrent))
    }

    /// The devices whose current `self` and `other` have different.
    pub fn redrawn(&self, other: &NetLoads) -> BTreeSet<DeviceId> {
        let all = self.drawn.keys().chain(other.drawn.keys());
        all.filter(|c| self.drawn.get(c) != other.drawn.get(c)).copied().collect()
    }

    /// The load of rated subject `s`: its most loaded net's. It is all of it when every load past it has a known current,
    /// and each of its line cores has one.
    fn of_subject(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        let through = self.through(doc, s);
        let whole = !through.iter().any(|(n, p, _)| p.partial || (p.amps <= 0.0 && supply::is_line(doc, *n)));
        let most = through.iter().filter(|(_, p, _)| p.amps > 0.0).reduce(|a, b| if b.1.amps > a.1.amps { b } else { a });
        most.map(|(n, p, all)| Load { amps: p.amps, from: LoadFrom::Power, whole, all_of: all.then_some(*n) })
    }
}

/// The running current through a subject, from the load tree (`from Power`).
#[derive(Debug, Clone, Default)]
pub(crate) struct PowerLoads(pub(crate) Arc<NetLoads>);

impl LoadSource for PowerLoads {
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        self.0.of_subject(doc, s)
    }
}

/// A typed load, else the current from Power.
#[derive(Debug, Clone, Default)]
pub(crate) struct Loads {
    pub(crate) power: PowerLoads,
}

impl LoadSource for Loads {
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        TypedLoads.load(doc, s).or_else(|| self.power.load(doc, s))
    }
}
