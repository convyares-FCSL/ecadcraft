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
//! loads. A net crossed by walks from two sources takes the larger. A net whose loads give no current
//! has none. A wire carries its net's current; a cable the largest of its cores' nets.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_model::{DeviceId, Document, NetKey};

use super::budget::{self, CurrentFrom, Drawn, Options};
use super::load_tree::{LoadTree, SourceKey, SourceType};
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
        load.map(|amps| Load { amps, from: LoadFrom::Typed })
    }
}

/// What the load tree says of each net: the running current through it, whether that is all of it, and the supply its
/// loads are connected to; and what each device draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetLoads {
    /// The running current (A).
    amps: BTreeMap<NetKey, f64>,
    /// Nets with a load past them whose current is not known: the current here is not all of it.
    partial: BTreeSet<NetKey>,
    /// Each different supply the loads past a net are connected to (none: the potentials of one do not say).
    supplies: BTreeMap<NetKey, Vec<Option<Given>>>,
    /// What each device that draws a current draws; the larger under two sources.
    drawn: BTreeMap<DeviceId, (f64, CurrentFrom)>,
}

/// Whether a load past source `key` has no known current; each source once.
fn missing_past(b: &budget::Budget, key: &SourceKey, seen: &mut BTreeSet<SourceKey>) -> bool {
    seen.insert(key.clone())
        && b.sources.get(key).is_some_and(|s| {
            s.loads.iter().any(|l| l.from.is_missing()) || s.branches.iter().any(|d| d.from.is_missing() || missing_past(b, &d.key, seen))
        })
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

/// The supplies of what source `key` feeds, through the breakers and fuses below it; each source once.
fn fed(tree: &LoadTree, of: &BTreeMap<DeviceId, Option<Given>>, key: &SourceKey, seen: &mut BTreeSet<SourceKey>) -> Vec<Option<Given>> {
    let mut out = Vec::new();
    let Some((ty, walk)) = tree.sources.get(key) else { return out };
    if !SourceType::passes_through(*ty) {
        add(&mut out, of.get(&key.device).cloned().flatten());
        return out;
    }
    if seen.insert(key.clone()) {
        walk.loads.keys().for_each(|d| add(&mut out, of.get(d).cloned().flatten()));
        for k in &walk.branches {
            fed(tree, of, k, seen).into_iter().for_each(|g| add(&mut out, g));
        }
    }
    out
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
        let b = budget::budget(doc, tree, opts, &|_| None);
        let mut out = NetLoads::default();
        let of = connected(doc, tree);
        for (key, (_, walk)) in &tree.sources {
            let Some(sb) = b.sources.get(key) else { continue };
            let supplies = sb.branches.iter().filter(|d| b.sources.get(&d.key).is_some_and(|s| !s.ty.passes_through()));
            let draws = sb.loads.iter().map(|l| (l.device, l.amps, &l.from)).chain(supplies.map(|d| (d.key.device, d.amps, &d.from)));
            for (device, amps, from) in draws {
                let e = out.drawn.entry(device).or_insert_with(|| (amps, from.clone()));
                if amps > e.0 {
                    *e = (amps, from.clone());
                }
            }
            // Per net, each load and branch once, however many of its nets lead there.
            type Per<'a> = (BTreeMap<DeviceId, (f64, Option<&'a str>)>, BTreeMap<&'a SourceKey, f64>);
            let mut per: BTreeMap<NetKey, Per<'_>> = BTreeMap::new();
            for l in &sb.loads {
                for n in walk.loads.get(&l.device).into_iter().flatten() {
                    for m in walk.chain(*n) {
                        per.entry(m).or_default().0.insert(l.device, (l.amps, l.group.as_deref()));
                        if l.from.is_missing() {
                            out.partial.insert(m);
                        }
                        add(out.supplies.entry(m).or_default(), of.get(&l.device).cloned().flatten());
                    }
                }
            }
            for d in &sb.branches {
                let missing = d.from.is_missing() || missing_past(&b, &d.key, &mut BTreeSet::new());
                let supplies = fed(tree, &of, &d.key, &mut BTreeSet::new());
                for n in walk.branch_nets.get(&d.key).into_iter().flatten() {
                    for m in walk.chain(*n) {
                        per.entry(m).or_default().1.insert(&d.key, d.amps);
                        if missing {
                            out.partial.insert(m);
                        }
                        supplies.iter().for_each(|g| add(out.supplies.entry(m).or_default(), g.clone()));
                    }
                }
            }
            for (n, (loads, branches)) in per {
                let (running, _) = budget::diversified(doc, loads.into_values(), opts);
                let amps = running + branches.values().sum::<f64>();
                if amps > 0.0 {
                    let e = out.amps.entry(n).or_insert(amps);
                    *e = e.max(amps);
                }
            }
        }
        for c in doc.devices().keys() {
            if !out.drawn.contains_key(c) && budget::draws(doc, *c) {
                let feeds = b.sources.get(&SourceKey { device: *c, output: None });
                let feeds = feeds.filter(|s| matches!(s.ty, SourceType::PowerSupply | SourceType::Transformer)).map(|s| s.running);
                out.drawn.insert(*c, budget::running_alone(doc, *c, feeds));
            }
        }
        out
    }

    /// Whether a load past net `n` has no known current, so [`NetLoads::net`] is not all of it.
    pub(crate) fn is_partial(&self, n: NetKey) -> bool {
        self.partial.contains(&n)
    }

    /// Each different supply the loads past net `n` are connected to.
    pub(crate) fn supplies(&self, n: NetKey) -> &[Option<Given>] {
        self.supplies.get(&n).map_or(&[], Vec::as_slice)
    }

    /// Whether [`NetLoads::of_subject`] is all the current of `s`: every load past its nets has a known current, and
    /// each of its line cores has one.
    pub(crate) fn is_whole(&self, doc: &Document, s: RatedSubject) -> bool {
        let nets = supply::nets_of(doc, s);
        !nets.iter().any(|n| self.is_partial(*n) || (self.net(*n).is_none() && supply::is_line(doc, *n)))
    }

    /// The current through net `n`.
    pub fn net(&self, n: NetKey) -> Option<f64> {
        self.amps.get(&n).copied()
    }

    /// The nets of which `self` and `other` say something different.
    pub fn changed(&self, other: &NetLoads) -> Vec<NetKey> {
        let nets: BTreeSet<NetKey> =
            [self, other].into_iter().flat_map(|l| l.amps.keys().chain(&l.partial).chain(l.supplies.keys())).copied().collect();
        let differs =
            |n: &NetKey| self.net(*n) != other.net(*n) || self.is_partial(*n) != other.is_partial(*n) || self.supplies(*n) != other.supplies(*n);
        nets.into_iter().filter(differs).collect()
    }

    /// What device `c` draws: its running current as Power has it, or why there is none.
    pub fn drawn_by(&self, doc: &Document, c: DeviceId) -> Drawn {
        self.drawn.get(&c).map_or(Drawn::NoLoad, |d| budget::drawn(doc, c, d.clone()))
    }

    /// The devices whose current `self` and `other` have different.
    pub fn redrawn(&self, other: &NetLoads) -> BTreeSet<DeviceId> {
        let all = self.drawn.keys().chain(other.drawn.keys());
        all.filter(|c| self.drawn.get(c) != other.drawn.get(c)).copied().collect()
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
        self.0.of_subject(doc, s).map(|amps| Load { amps, from: LoadFrom::Power })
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
