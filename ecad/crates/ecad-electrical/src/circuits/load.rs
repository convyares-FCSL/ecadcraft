//! Load current: where a subject's load comes from ([`LoadSource`]).
//!
//! [`TypedLoads`] reads a subject's own `load` property; [`PowerLoads`] reads the running current
//! through its net from the load tree ([`NetLoads`]). [`Loads`] composes them so that a typed load
//! wins.
//!
//! # Semantics
//! The current through a net is, for each source whose walk crossed it, the running current of the
//! loads and branches reached through that net (a load's first net and the nets it was reached
//! through, up to the source's output), with that source's diversity groups applied to just those
//! loads. Of a breaker of several poles, a net carries what is fed through its own poles. A net crossed by walks from two sources takes the larger. A net whose loads give no current
//! has none. A wire carries its net's current; a cable the largest of its cores' nets.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_model::{DeviceId, Document, NetKey};

use super::budget::{self, Options};
use super::load_tree::{self, LoadTree, SourceKey};
use super::supply::{self, Given};
use crate::circuits::RatedSubject;

/// Where a load came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LoadFrom {
    Typed,
    Power,
}

/// A running design current (Ib).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    pub amps: f64,
    pub from: LoadFrom,
    /// Whether it is all of it: a typed one is; Power's leaves out the loads whose current is not known.
    pub whole: bool,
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
        load.map(|amps| Load { amps, from: LoadFrom::Typed, whole: true })
    }
}

/// What a net carries to the loads past it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Past {
    /// The running current (A).
    amps: f64,
    /// That and the largest single start past it, or every start when all start at once.
    peak: f64,
    /// Of it, the current of the loads between two lines, by the two.
    across: BTreeMap<[String; 2], f64>,
    /// A load past it has no known current: the current here is not all of it.
    partial: bool,
    /// Each different supply the loads past it are connected to (none: the potentials of one do not say).
    supplies: Vec<Option<Given>>,
}

impl Past {
    /// The same net's walk from another source: the larger current, and what either says of the loads.
    fn or(self, other: Past) -> Past {
        let (mut most, least) = if other.amps > self.amps { (other, self) } else { (self, other) };
        most.partial |= least.partial;
        least.supplies.into_iter().for_each(|g| add(&mut most.supplies, g));
        most
    }
}

/// What the load tree says of each net: the running current through it, whether that is all of it, and the supply its
/// loads are connected to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetLoads {
    past: BTreeMap<NetKey, Past>,
    /// The sources that give a current and feed a load whose own is not known: Power says that of them.
    partial_sources: BTreeSet<SourceKey>,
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

/// What one source's walk reached past a net: its loads, and each source under it with the nets it was reached on.
#[derive(Default)]
struct Reached<'a> {
    loads: BTreeSet<DeviceId>,
    branches: BTreeMap<&'a SourceKey, BTreeSet<NetKey>>,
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
    reached: BTreeMap<&'a SourceKey, BTreeMap<NetKey, Reached<'a>>>,
    /// What each source gives through some of its nets, worked out once.
    known: BTreeMap<(&'a SourceKey, BTreeSet<NetKey>), Past>,
}

impl<'a> Flows<'a> {
    /// The currents alone, what the loads are connected to left out.
    pub(super) fn new(doc: &'a Document, tree: &'a LoadTree, opts: Options) -> Self {
        Flows { doc, tree, opts, of: BTreeMap::new(), reached: BTreeMap::new(), known: BTreeMap::new() }
    }

    /// Read source `key`'s walk net by net, once.
    fn read(&mut self, key: &'a SourceKey) -> &BTreeMap<NetKey, Reached<'a>> {
        self.reached.entry(key).or_insert_with(|| {
            let mut per: BTreeMap<NetKey, Reached<'a>> = BTreeMap::new();
            let Some((_, walk)) = self.tree.sources.get(key) else { return per };
            for (d, nets) in &walk.loads {
                for m in nets.iter().flat_map(|n| walk.chain(*n)) {
                    per.entry(m).or_default().loads.insert(*d);
                }
            }
            for (k, nets) in &walk.branch_nets {
                for n in nets {
                    for m in walk.chain(*n) {
                        per.entry(m).or_default().branches.entry(k).or_default().insert(*n);
                    }
                }
            }
            per
        })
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

    /// What source `key` gives through `nets` of its walk, each load once however many of them lead to it. A source
    /// under it that current passes through (a breaker) gives what its own poles on those nets do.
    fn past(&mut self, budget: &budget::Budget, key: &'a SourceKey, nets: BTreeSet<NetKey>) -> Past {
        if let Some(p) = self.known.get(&(key, nets.clone())) {
            return p.clone();
        }
        let mut out = Past::default();
        let Some(sums) = budget.sources.get(key) else { return out };
        let per = self.read(key);
        let here = || nets.iter().filter_map(|n| per.get(n));
        let on: BTreeSet<DeviceId> = here().flat_map(|r| r.loads.iter().copied()).collect();
        let mut under: BTreeMap<&'a SourceKey, BTreeSet<NetKey>> = BTreeMap::new();
        for (k, at) in here().flat_map(|r| &r.branches) {
            under.entry(*k).or_default().extend(at);
        }
        let loads: Vec<_> = sums.loads.iter().filter(|l| on.contains(&l.device)).collect();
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
        for d in &sums.branches {
            let Some((k, at)) = under.remove_entry(&d.key) else { continue };
            let Some((ty, walk)) = self.tree.sources.get(k) else { continue };
            let p = if ty.passes_through() {
                self.past(budget, k, load_tree::poles(self.doc, k, *ty, walk, &at))
            } else {
                let given = self.of.get(&k.device).cloned().flatten();
                Past {
                    amps: d.amps,
                    peak: d.peak,
                    across: given.as_ref().and_then(|g| g.between.clone()).map(|pair| (pair, d.amps)).into_iter().collect(),
                    partial: d.from.is_missing() || budget.sources.get(k).is_some_and(|s| s.partial),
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
        self.known.insert((key, nets), out.clone());
        out
    }
}

fn add(to: &mut Vec<Option<Given>>, g: Option<Given>) {
    if !to.contains(&g) {
        to.push(g);
    }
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
            let nets: Vec<NetKey> = flows.read(key).keys().copied().collect();
            for n in nets {
                let p = flows.past(&b, key, BTreeSet::from([n]));
                let p = match past.remove(&n) {
                    Some(q) => q.or(p),
                    None => p,
                };
                past.insert(n, p);
            }
        }
        NetLoads { past, partial_sources }
    }

    /// Whether a load past net `n` has no known current, so [`NetLoads::net`] is not all of it.
    pub(crate) fn is_partial(&self, n: NetKey) -> bool {
        self.past.get(&n).is_some_and(|p| p.partial)
    }

    /// The sources whose row in Power's checks says that not all of their load is known.
    pub(crate) fn partial_sources(&self) -> impl Iterator<Item = &SourceKey> {
        self.partial_sources.iter()
    }

    /// Each different supply the loads past net `n` are connected to.
    pub(crate) fn supplies(&self, n: NetKey) -> &[Option<Given>] {
        self.past.get(&n).map_or(&[], |p| p.supplies.as_slice())
    }

    /// Of the current through net `n`, that of the loads between two lines, by the two.
    pub(crate) fn across(&self, n: NetKey) -> impl Iterator<Item = (&[String; 2], &f64)> {
        self.past.get(&n).into_iter().flat_map(|p| &p.across)
    }

    /// Whether [`NetLoads::of_subject`] is all the current of `s`: every load past its nets has a known current, and
    /// each of its line cores has one.
    pub(crate) fn is_whole(&self, doc: &Document, s: RatedSubject) -> bool {
        let nets = supply::nets_of(doc, s);
        !nets.iter().any(|n| self.is_partial(*n) || (self.net(*n).is_none() && supply::is_line(doc, *n)))
    }

    /// The current through net `n`.
    pub fn net(&self, n: NetKey) -> Option<f64> {
        self.past.get(&n).map(|p| p.amps).filter(|a| *a > 0.0)
    }

    /// The nets of which `self` and `other` say something different.
    pub fn changed(&self, other: &NetLoads) -> Vec<NetKey> {
        let nets: BTreeSet<NetKey> = self.past.keys().chain(other.past.keys()).copied().collect();
        nets.into_iter().filter(|n| self.past.get(n) != other.past.get(n)).collect()
    }

    /// The current through rated subject `s`.
    fn of_subject(&self, doc: &Document, s: RatedSubject) -> Option<f64> {
        let conn = doc.connectivity();
        match s {
            RatedSubject::Wire(c) => conn.net_of_conductor(c).and_then(|n| self.net(n)),
            RatedSubject::Cable(k) => doc
                .cables()
                .get(&k)?
                .cores
                .iter()
                .filter_map(|m| m.wire())
                .filter_map(|c| conn.net_of_conductor(c).and_then(|n| self.net(n)))
                .reduce(f64::max),
        }
    }
}

/// The running current through a subject's net, from the load tree (`from Power`).
#[derive(Debug, Clone, Default)]
pub(crate) struct PowerLoads(pub(crate) Arc<NetLoads>);

impl LoadSource for PowerLoads {
    fn load(&self, doc: &Document, s: RatedSubject) -> Option<Load> {
        self.0.of_subject(doc, s).map(|amps| Load { amps, from: LoadFrom::Power, whole: self.0.is_whole(doc, s) })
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
