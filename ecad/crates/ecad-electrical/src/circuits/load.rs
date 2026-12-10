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

use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_model::{DeviceId, Document, NetKey};

use super::budget::{self, Options};
use super::load_tree::{LoadTree, SourceKey};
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

/// The running current through each net, from the load tree (A).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetLoads(BTreeMap<NetKey, f64>);

impl NetLoads {
    /// The currents of `tree` on `doc`, diversity applied.
    pub fn of(doc: &Document, tree: &LoadTree) -> NetLoads {
        let opts = Options::default();
        let b = budget::budget(doc, tree, opts, &|_| None);
        let mut out: BTreeMap<NetKey, f64> = BTreeMap::new();
        for (key, (_, walk)) in &tree.sources {
            let Some(sb) = b.sources.get(key) else { continue };
            // Per net, each load and branch once, however many of its nets lead there.
            type Per<'a> = (BTreeMap<DeviceId, (f64, Option<&'a str>)>, BTreeMap<&'a SourceKey, f64>);
            let mut per: BTreeMap<NetKey, Per<'_>> = BTreeMap::new();
            for l in &sb.loads {
                for n in walk.loads.get(&l.device).into_iter().flatten() {
                    for m in walk.chain(*n) {
                        per.entry(m).or_default().0.insert(l.device, (l.amps, l.group.as_deref()));
                    }
                }
            }
            for d in &sb.branches {
                for n in walk.branch_nets.get(&d.key).into_iter().flatten() {
                    for m in walk.chain(*n) {
                        per.entry(m).or_default().1.insert(&d.key, d.amps);
                    }
                }
            }
            for (n, (loads, branches)) in per {
                let (running, _) = budget::diversified(doc, loads.into_values(), opts);
                let amps = running + branches.values().sum::<f64>();
                if amps > 0.0 {
                    let e = out.entry(n).or_insert(amps);
                    *e = e.max(amps);
                }
            }
        }
        NetLoads(out)
    }

    /// The current through net `n`.
    pub fn net(&self, n: NetKey) -> Option<f64> {
        self.0.get(&n).copied()
    }

    /// The nets whose current differs between `self` and `other`.
    pub fn changed(&self, other: &NetLoads) -> Vec<NetKey> {
        let mut out: Vec<NetKey> = self.0.iter().filter(|(n, a)| other.0.get(n) != Some(a)).map(|(n, _)| *n).collect();
        out.extend(other.0.keys().filter(|n| !self.0.contains_key(n)));
        out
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
