//! The load tree: each source and what it feeds, traced from the drawing.
//!
//! # Semantics
//! - A **source** ([`SourceKey`]) is an overcurrent protective device (one per fuse-bank output), a
//!   fuse position of a terminal strip, a power supply or transformer, or a PLC station's backplane.
//!   An RCD is not one: it is crossed by pole.
//! - Each source is walked breadth-first from its output points ([`outputs`]): a protective device's
//!   load-side pins, a strip fuse position's out point, a power supply's or transformer's points whose
//!   stored role is `output`. A power supply or transformer whose points have no role feeds nothing and
//!   is a branch of nothing ([`lacks_supply_side`]); its points' names are never read for it.
//!   Pass-through devices are crossed as the rating trace crosses them (strip positions,
//!   connector pins, contacts and RCDs by pin pairs). A fuse terminal's own strip is crossed like any other: only the
//!   fuse terminal itself is the source. A load reached is added once. Another source's
//!   supply side reached (a protective device's line side, a point whose role is `supply`) makes it a
//!   **branch** and stops there. The supply side of another pole of the source itself is crossed to that pole's output: a
//!   load fed through two poles in series is past both. That output is no start of the walk then, but one net of it.
//!   A net whose potential is a `return` or
//!   `earth` kind is never walked. Any other device stops that branch. At most [`MAX_TREE_NETS`] nets per
//!   source; each net once.
//! - A PLC station's backplane is not walked: its loads are the cards in it.
//! - **Through a potential:** nets of a potential that no walk reached are attached to its typed `fed
//!   by` device's source, else to the one topmost source whose walk reached that potential, else they
//!   are unfed ([`LoadTree::unfed`]).
//!
//! This module finds the tree; it computes no current ([`super::budget`] does).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wiring::{self, PotentialKind};
use ecad_model::objects::devices::{Operator, ProtectionKind};
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, Node, PointRole};

use super::trace::{crossed, load_side, pair};

/// Most nets one source's walk visits.
pub const MAX_TREE_NETS: usize = 4096;

/// A source: a device, and the output of a fuse bank or the position of a strip fuse.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceKey {
    pub device: DeviceId,
    pub output: Option<String>,
}

impl SourceKey {
    fn of(device: DeviceId) -> SourceKey {
        SourceKey { device, output: None }
    }
}

/// What kind of source it is, as the Type column says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Fuse,
    Mcb,
    Rcbo,
    MotorBreaker,
    FuseTerminal,
    FuseBankOutput,
    StripFuse,
    PowerSupply,
    Transformer,
    PlcBackplane,
}

impl SourceType {
    /// As the Type column shows it.
    pub fn label(self) -> &'static str {
        match self {
            SourceType::Fuse => "Fuse",
            SourceType::Mcb => "MCB",
            SourceType::Rcbo => "RCBO",
            SourceType::MotorBreaker => "Motor circuit breaker",
            SourceType::FuseTerminal => "Fuse terminal",
            SourceType::FuseBankOutput => "Fuse bank output",
            SourceType::StripFuse => "Strip fuse",
            SourceType::PowerSupply => "Power supply",
            SourceType::Transformer => "Transformer",
            SourceType::PlcBackplane => "PLC backplane",
        }
    }

    /// Whether current passes through it: what it feeds is what it draws.
    pub fn passes_through(self) -> bool {
        !matches!(self, SourceType::PowerSupply | SourceType::Transformer | SourceType::PlcBackplane)
    }
}

/// Where a connection point of a walked net leads: how current comes into the net there, or leaves it.
#[derive(Debug, Clone, PartialEq)]
pub enum To {
    /// The source's own output.
    Output,
    Load(DeviceId),
    /// The supply side of a source under it.
    Source(SourceKey),
    /// Another net, across a device, and the point of it that is crossed to: one past this one, or one that leads to it.
    Net(NetKey, ConnectionPointId),
    /// Another connection point of the same net, across a device.
    Point(ConnectionPointId),
}

/// One source's walk.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Walk {
    /// The nets it walked.
    pub nets: BTreeSet<NetKey>,
    /// Each load and every net it was reached on (none: a card of a PLC station).
    pub loads: BTreeMap<DeviceId, BTreeSet<NetKey>>,
    /// Loads reached only through a potential, with its name.
    pub through: BTreeMap<DeviceId, String>,
    /// The sources it feeds.
    pub branches: BTreeSet<SourceKey>,
    /// Each net reached by crossing a device, and the net it was first crossed from (a net the walk
    /// started on has none). There may be other ways to it ([`super::ways`]).
    pub parent: BTreeMap<NetKey, NetKey>,
    /// Each branch and every net it was reached on (each pole of a downstream breaker).
    pub branch_nets: BTreeMap<SourceKey, BTreeSet<NetKey>>,
    /// Of each net it walked, the connection points that lead somewhere ([`super::wire_loads`]).
    pub at: BTreeMap<NetKey, Vec<(ConnectionPointId, To)>>,
    /// It stopped at [`MAX_TREE_NETS`].
    pub bounded: bool,
}

impl Walk {
    /// The nets it started on: those of the source's outputs, and those it feeds through a potential only.
    pub fn starts(&self) -> impl Iterator<Item = NetKey> + '_ {
        self.nets.iter().copied().filter(|n| !self.parent.contains_key(n))
    }
}

/// The project's load tree.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoadTree {
    pub sources: BTreeMap<SourceKey, (SourceType, Walk)>,
    /// Potentials whose loose nets reach no source and have no single source to attach to.
    pub unfed: BTreeMap<String, usize>,
}

impl LoadTree {
    /// Every source that has `key` as a branch.
    pub fn parents(&self, key: &SourceKey) -> Vec<&SourceKey> {
        self.sources.iter().filter(|(_, (_, w))| w.branches.contains(key)).map(|(k, _)| k).collect()
    }

    /// The sources a device is a load of.
    pub fn sources_of(&self, d: DeviceId) -> Vec<&SourceKey> {
        self.sources.iter().filter(|(_, (_, w))| w.loads.contains_key(&d)).map(|(k, _)| k).collect()
    }
}

/// The kind of a protective device that is a source.
fn protective_kind(doc: &Document, c: DeviceId) -> Option<ProtectionKind> {
    use crate::devices::traits::Protects;
    let DeviceType::Protection(p) = &doc.devices().get(&c)?.device_type else { return None };
    p.overcurrent().then(|| p.kind())
}

/// The connection point's label.
fn label(doc: &Document, t: ConnectionPointId) -> String {
    doc.connection_points().get(&t).and_then(|x| x.label.as_ref()).map(ToString::to_string).unwrap_or_default()
}

/// The stored role of connection point `t`.
fn role(doc: &Document, t: ConnectionPointId) -> Option<PointRole> {
    doc.connection_points().get(&t).and_then(|x| x.role)
}

/// Whether power supply or transformer `c` has no connection point with a role: the load tree
/// cannot tell its supply side from its outputs, so it feeds nothing and is a branch of nothing.
pub fn lacks_supply_side(doc: &Document, c: DeviceId) -> bool {
    doc.devices().get(&c).is_some_and(|d| matches!(d.device_type, DeviceType::PowerSupply(_)))
        && doc.connection_points_of(c).all(|(t, _)| role(doc, t).is_none())
}

/// Every source of the project and its type.
pub fn sources(doc: &Document) -> Vec<(SourceKey, SourceType)> {
    doc.devices().keys().flat_map(|c| device_sources(doc, *c)).collect()
}

/// The sources device `c` is (several for a fuse bank or a strip with fuse positions).
pub fn device_sources(doc: &Document, c: DeviceId) -> Vec<(SourceKey, SourceType)> {
    let mut out = Vec::new();
    let c = &c;
    if let Some(d) = doc.devices().get(c) {
        match &d.device_type {
            DeviceType::Protection(_) => match protective_kind(doc, *c) {
                Some(ProtectionKind::FuseBank) => {
                    let mut outs: Vec<String> =
                        doc.connection_points_of(*c).map(|(t, _)| label(doc, t)).filter(|l| load_side(ProtectionKind::FuseBank, l)).collect();
                    outs.sort_by_key(|l| (l.parse::<u32>().unwrap_or(u32::MAX), l.clone()));
                    outs.dedup();
                    out.extend(outs.into_iter().map(|o| (SourceKey { device: *c, output: Some(o) }, SourceType::FuseBankOutput)));
                }
                Some(ProtectionKind::Fuse) => out.push((SourceKey::of(*c), SourceType::Fuse)),
                Some(ProtectionKind::Mcb) => out.push((SourceKey::of(*c), SourceType::Mcb)),
                Some(ProtectionKind::Rcbo) => out.push((SourceKey::of(*c), SourceType::Rcbo)),
                Some(ProtectionKind::MotorBreaker) => out.push((SourceKey::of(*c), SourceType::MotorBreaker)),
                Some(ProtectionKind::FuseTerminalBlock) => out.push((SourceKey::of(*c), SourceType::FuseTerminal)),
                Some(ProtectionKind::Rcd | ProtectionKind::Overload) | None => {}
            },
            DeviceType::TerminalStrip(_) => {
                for p in crate::terminal_strips::terminal_blocks::positions(doc, *c) {
                    if p.ty.key == crate::symbols::StarterKey::TerminalBlockFuse {
                        out.push((SourceKey { device: *c, output: Some(p.label.clone()) }, SourceType::StripFuse));
                    }
                }
            }
            DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Psu(_)) => out.push((SourceKey::of(*c), SourceType::PowerSupply)),
            DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Transformer(_)) => {
                out.push((SourceKey::of(*c), SourceType::Transformer));
            }
            DeviceType::PlcRack(_) => out.push((SourceKey::of(*c), SourceType::PlcBackplane)),
            DeviceType::Switching(_)
            | DeviceType::Sensor(_)
            | DeviceType::Motor(_)
            | DeviceType::Load(_)
            | DeviceType::Indicator(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcModule(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => {}
        }
    }
    out
}

/// The output points of a source.
pub fn outputs(doc: &Document, key: &SourceKey, ty: SourceType) -> Vec<ConnectionPointId> {
    let c = key.device;
    match ty {
        SourceType::FuseBankOutput => doc.connection_points_of(c).filter(|(t, _)| Some(label(doc, *t)) == key.output).map(|(t, _)| t).collect(),
        SourceType::Fuse | SourceType::Mcb | SourceType::Rcbo | SourceType::MotorBreaker | SourceType::FuseTerminal => {
            let Some(kind) = protective_kind(doc, c) else { return Vec::new() };
            doc.connection_points_of(c).filter(|(t, _)| load_side(kind, &label(doc, *t))).map(|(t, _)| t).collect()
        }
        SourceType::StripFuse => crate::terminal_strips::terminal_blocks::positions(doc, c)
            .into_iter()
            .filter(|p| Some(&p.label) == key.output.as_ref())
            .flat_map(|p| p.levels.into_values().flatten())
            .filter(|t| crate::terminal_strips::terminal_blocks::level_of(doc, *t).1 >= 2)
            .collect(),
        SourceType::PowerSupply | SourceType::Transformer => {
            doc.connection_points_of(c).filter(|(t, _)| role(doc, *t) == Some(PointRole::Output)).map(|(t, _)| t).collect()
        }
        SourceType::PlcBackplane => Vec::new(),
    }
}

/// The nets source `key` feeds, by its walk `walk`, through the poles that are fed on nets `at`: the other point of each
/// pole, and the nets it feeds through a potential only, with the pole on that potential, or with every pole when none is.
/// All the walk started from when its poles cannot be told apart.
pub(crate) fn poles(doc: &Document, key: &SourceKey, ty: SourceType, walk: &Walk, at: &BTreeSet<NetKey>) -> BTreeSet<NetKey> {
    let conn = doc.connectivity();
    let net_of = |t: ConnectionPointId| conn.net_of(&Node::ConnectionPoint(t));
    let outs: Vec<(String, NetKey)> = outputs(doc, key, ty).into_iter().filter_map(|t| Some((label(doc, t), net_of(t)?))).collect();
    let all: BTreeSet<NetKey> = outs.iter().map(|(_, n)| *n).collect();
    if all.len() < 2 {
        return walk.starts().collect();
    }
    let mut own = BTreeSet::new();
    for t in at.iter().filter_map(|n| conn.net(*n)).flat_map(|net| &net.connection_points) {
        let l = label(doc, *t);
        if doc.connection_points().get(t).and_then(|x| x.device()) != Some(key.device) || outs.iter().any(|(o, _)| *o == l) {
            continue;
        }
        let Some((_, n)) = pair(&l).and_then(|p| outs.iter().find(|(o, _)| *o == p)) else { return walk.starts().collect() };
        own.insert(*n);
    }
    if own.is_empty() {
        return walk.starts().collect();
    }
    with_loose(doc, walk, &all, own)
}

/// The output nets `own` of a source, of all its output nets `all`, with the nets its walk `walk` feeds through a potential only:
/// those on a potential of `own`, or on one that none of `all` is on.
fn with_loose(doc: &Document, walk: &Walk, all: &BTreeSet<NetKey>, mut own: BTreeSet<NetKey>) -> BTreeSet<NetKey> {
    let conn = doc.connectivity();
    let name = |n: NetKey| conn.net(n).and_then(|net| wiring::net_potential(doc, net).name);
    let loose: Vec<NetKey> = walk.starts().filter(|n| !all.contains(n)).collect();
    for n in loose {
        let on = name(n);
        if on.is_none() || own.iter().any(|o| name(*o) == on) || !all.iter().any(|o| name(*o) == on) {
            own.insert(n);
        }
    }
    own
}

/// The lines of source `key`, by its walk `walk`: each net its poles give out on with the nets fed through it, or one line of
/// all the walk started from when it gives out on one net only.
pub(crate) fn lines(doc: &Document, key: &SourceKey, ty: SourceType, walk: &Walk) -> Vec<(Option<NetKey>, BTreeSet<NetKey>)> {
    let conn = doc.connectivity();
    let mut outs: Vec<NetKey> = Vec::new();
    for n in outputs(doc, key, ty).into_iter().filter_map(|t| conn.net_of(&Node::ConnectionPoint(t))) {
        if !outs.contains(&n) {
            outs.push(n);
        }
    }
    if outs.len() < 2 {
        return vec![(None, walk.starts().collect())];
    }
    let all: BTreeSet<NetKey> = outs.iter().copied().collect();
    outs.into_iter().map(|n| (Some(n), with_loose(doc, walk, &all, BTreeSet::from([n])))).collect()
}

/// Whether device `c` draws current when reached: a load, motor, indicator, sensor, a coil or SSR
/// input, a PLC station, or any device with a typed supply current.
pub fn is_load(doc: &Document, c: DeviceId) -> bool {
    let Some(d) = doc.devices().get(&c) else { return false };
    match &d.device_type {
        DeviceType::Load(_) | DeviceType::Motor(_) | DeviceType::Indicator(_) | DeviceType::Sensor(_) | DeviceType::PlcRack(_) => true,
        DeviceType::Switching(s) => {
            matches!(s.operator, Operator::Coil(_) | Operator::SolidState(_)) || d.datasheet.power.usable().supply_current.is_some()
        }
        DeviceType::PowerSupply(_)
        | DeviceType::Protection(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::PlcModule(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => d.datasheet.power.usable().supply_current.is_some(),
    }
}

/// What reaching a connection point means for a walk.
enum Reach {
    Load(DeviceId),
    Branch(Vec<SourceKey>),
    Cross(Vec<ConnectionPointId>),
    Stop,
}

fn reach(doc: &Document, t: ConnectionPointId) -> Reach {
    let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) else { return Reach::Stop };
    let Some(d) = doc.devices().get(&c) else { return Reach::Stop };
    let l = label(doc, t);
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        for p in crate::terminal_strips::terminal_blocks::positions(doc, c) {
            if let Some(ts) = p.levels.values().find(|ts| ts.contains(&t)) {
                if p.ty.key == crate::symbols::StarterKey::TerminalBlockFuse {
                    // Its in point is the fuse's supply side; its out point is its own output.
                    if crate::terminal_strips::terminal_blocks::level_of(doc, t).1 >= 2 {
                        return Reach::Stop;
                    }
                    return Reach::Branch(vec![SourceKey { device: c, output: Some(p.label.clone()) }]);
                }
                return Reach::Cross(ts.iter().copied().filter(|x| *x != t).collect());
            }
        }
        return Reach::Stop;
    }
    if crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating) {
        let (Some(side), Some(name)) = (crate::connectors::side_of(doc, t), crate::connectors::pin_name(doc, t)) else { return Reach::Stop };
        let drawn = crate::connectors::drawn(doc, c);
        return Reach::Cross(drawn.side(side.other()).and_then(|m| m.get(&name)).cloned().unwrap_or_default());
    }
    if let Some(kind) = protective_kind(doc, c) {
        if load_side(kind, &l) {
            return Reach::Stop;
        }
        let keys = device_sources(doc, c).into_iter().map(|(k, _)| k).collect();
        return Reach::Branch(keys);
    }
    if let DeviceType::PowerSupply(_) = &d.device_type {
        return if role(doc, t) == Some(PointRole::Supply) { Reach::Branch(vec![SourceKey::of(c)]) } else { Reach::Stop };
    }
    // A device the protection trace crosses (a contact, an RCD, an overload relay, a switch worked by hand) is
    // crossed to the pole's pair, when the device has it.
    if let Some(other) = pair(&l) {
        let to: Vec<ConnectionPointId> =
            doc.connection_points_of(c).filter(|(_, x)| x.label.as_deref() == Some(other.as_str())).map(|(id, _)| id).collect();
        if !to.is_empty() && crossed(doc, c) {
            return Reach::Cross(to);
        }
    }
    if is_load(doc, c) { Reach::Load(c) } else { Reach::Stop }
}

/// Whether net `n` carries a `return` or `earth` potential.
fn not_walked(doc: &Document, n: NetKey) -> bool {
    let Some(net) = doc.connectivity().net(n) else { return true };
    let name = wiring::net_potential(doc, net).name;
    let kind = name.as_deref().and_then(|p| doc.settings().wiring.potential(p)).and_then(|p| p.kind);
    matches!(kind, Some(PotentialKind::Return | PotentialKind::Earth))
}

/// The poles of source `key` whose outputs are `outs`: the supply point and the output of each.
fn own_poles(doc: &Document, key: &SourceKey, ty: SourceType, outs: &[ConnectionPointId]) -> Vec<(ConnectionPointId, ConnectionPointId)> {
    if !matches!(ty, SourceType::Fuse | SourceType::Mcb | SourceType::Rcbo | SourceType::MotorBreaker | SourceType::FuseTerminal) {
        return Vec::new();
    }
    let out: Vec<(String, ConnectionPointId)> = outs.iter().filter_map(|o| Some((pair(&label(doc, *o))?, *o))).collect();
    let supply = doc.connection_points_of(key.device).map(|(t, _)| (t, label(doc, t)));
    supply.flat_map(|(t, l)| out.iter().filter(move |(of, _)| *of == l).map(move |(_, o)| (t, *o))).collect()
}

/// Walk from `start` nets, adding to `walk`. Source `key` is never a load or branch of itself, nor is its device: but of a
/// strip only the fuse terminal itself is the source, and its other terminals lead on. `outs` are the output points current
/// comes from, `poles` its poles, crossed where their supply side is reached.
fn walk_from(
    doc: &Document, key: &SourceKey, outs: &[ConnectionPointId], poles: &[(ConnectionPointId, ConnectionPointId)],
    start: impl IntoIterator<Item = NetKey>, walk: &mut Walk,
) {
    let conn = doc.connectivity();
    let strip = crate::terminal_strips::strip_of(doc, key.device).is_some();
    let mut level: Vec<NetKey> = start.into_iter().filter(|n| !not_walked(doc, *n) && walk.nets.insert(*n)).collect();
    while !level.is_empty() {
        let mut next = Vec::new();
        for n in &level {
            let Some(net) = conn.net(*n) else { continue };
            let mut at: Vec<(ConnectionPointId, To)> = Vec::new();
            for t in &net.connection_points {
                if outs.contains(t) {
                    at.push((*t, To::Output));
                    continue;
                }
                let reached = if !strip && doc.connection_points().get(t).and_then(|x| x.device()) == Some(key.device) {
                    // Not back from an output to its supply side.
                    let past = poles.iter().filter(|(supply, _)| supply == t).map(|(_, out)| *out).collect();
                    let beside = poles.iter().filter(|(_, out)| out == t).map(|(supply, _)| *supply);
                    at.extend(beside.filter(|x| conn.net_of(&Node::ConnectionPoint(*x)) == Some(*n)).map(|x| (*t, To::Point(x))));
                    Reach::Cross(past)
                } else {
                    reach(doc, *t)
                };
                match reached {
                    Reach::Load(c) => {
                        at.push((*t, To::Load(c)));
                        walk.loads.entry(c).or_default().insert(*n);
                    }
                    Reach::Branch(keys) => {
                        for k in keys.into_iter().filter(|k| k != key) {
                            at.push((*t, To::Source(k.clone())));
                            walk.branch_nets.entry(k.clone()).or_default().insert(*n);
                            walk.branches.insert(k);
                        }
                    }
                    Reach::Cross(ts) => {
                        for x in ts {
                            let Some(m) = conn.net_of(&Node::ConnectionPoint(x)) else { continue };
                            if m == *n {
                                at.push((*t, To::Point(x)));
                                continue;
                            }
                            if not_walked(doc, m) {
                                continue;
                            }
                            at.push((*t, To::Net(m, x)));
                            if walk.nets.contains(&m) {
                                continue;
                            }
                            if walk.nets.len() >= MAX_TREE_NETS {
                                walk.bounded = true;
                                continue;
                            }
                            walk.nets.insert(m);
                            walk.parent.insert(m, *n);
                            next.push(m);
                        }
                    }
                    Reach::Stop => {}
                }
            }
            walk.at.insert(*n, at);
        }
        level = next;
    }
}

/// The cards of PLC station `rack`.
fn cards_of(doc: &Document, rack: DeviceId) -> Vec<DeviceId> {
    doc.devices().iter().filter(|(_, d)| matches!(&d.device_type, DeviceType::PlcModule(m) if m.rack == Some(rack))).map(|(c, _)| *c).collect()
}

/// Source `key`'s own walk, from its outputs (no potential attached through yet).
pub fn walk_source(doc: &Document, key: &SourceKey, ty: SourceType) -> Walk {
    let mut walk = Walk::default();
    if ty == SourceType::PlcBackplane {
        for c in cards_of(doc, key.device) {
            walk.loads.insert(c, BTreeSet::new());
        }
    } else {
        let conn = doc.connectivity();
        let outs = outputs(doc, key, ty);
        let net = |p: &ConnectionPointId| conn.net_of(&Node::ConnectionPoint(*p));
        let poles = own_poles(doc, key, ty, &outs);
        walk_from(doc, key, &outs, &poles, outs.iter().filter_map(net), &mut walk);
        // A pole fed by the source itself, through another of its poles, gives out what that one does.
        let fed = |walk: &Walk, supply: &ConnectionPointId| net(supply).is_some_and(|n| walk.nets.contains(&n));
        if poles.iter().any(|(supply, _)| fed(&walk, supply)) {
            let own = |out: &&ConnectionPointId| {
                let mut of = poles.iter().filter(|(_, o)| o == *out).peekable();
                of.peek().is_none() || of.any(|(supply, _)| !fed(&walk, supply))
            };
            let mut first: BTreeSet<NetKey> = outs.iter().filter(own).filter_map(net).collect();
            loop {
                let on: Vec<ConnectionPointId> = outs.iter().copied().filter(|o| net(o).is_some_and(|n| first.contains(&n))).collect();
                walk = Walk::default();
                walk_from(doc, key, &on, &poles, first.iter().copied(), &mut walk);
                // Poles that feed each other in a ring: the current comes in at one of them.
                let left = outs.iter().filter_map(net).find(|n| !walk.nets.contains(n) && !not_walked(doc, *n) && !first.contains(n));
                match left {
                    Some(n) if !walk.bounded => first.insert(n),
                    _ => break,
                };
            }
        }
    }
    walk
}

/// The project's load tree.
pub fn tree(doc: &Document) -> LoadTree {
    let mut t = LoadTree::default();
    for (key, ty) in sources(doc) {
        let walk = walk_source(doc, &key, ty);
        t.sources.insert(key, (ty, walk));
    }
    attach_through(doc, &mut t);
    t
}

/// Attach the nets of each line potential that no walk reached to the walks of `t`, which hold
/// only what each source reached from its outputs.
pub(crate) fn attach_through(doc: &Document, t: &mut LoadTree) {
    let conn = doc.connectivity();
    let walked: BTreeSet<NetKey> = t.sources.values().flat_map(|(_, w)| w.nets.iter().copied()).collect();
    let mut loose: BTreeMap<String, Vec<NetKey>> = BTreeMap::new();
    let mut on: BTreeMap<String, BTreeSet<SourceKey>> = BTreeMap::new();
    for (n, net) in conn.nets() {
        let Some(name) = wiring::net_potential(doc, net).name else { continue };
        let def = doc.settings().wiring.potential(&name);
        if matches!(def.and_then(|p| p.kind), Some(PotentialKind::Return | PotentialKind::Earth)) {
            continue;
        }
        let key = def.map_or(name.clone(), |p| p.name.to_string());
        if walked.contains(&n) {
            for (k, (_, w)) in &t.sources {
                if w.nets.contains(&n) {
                    on.entry(key.clone()).or_default().insert(k.clone());
                }
            }
        } else if net.connection_points.iter().any(|p| doc.connection_points().get(p).and_then(|x| x.device()).is_some_and(|c| is_load(doc, c))) {
            loose.entry(key).or_default().push(n);
        }
    }
    for (name, nets) in loose {
        let fed = doc.settings().wiring.potential(&name).and_then(|p| p.fed_by).filter(|d| doc.devices().contains_key(d));
        let chosen = match fed {
            Some(d) => t.sources.keys().find(|k| k.device == d).cloned(),
            None => {
                let here = on.get(&name).cloned().unwrap_or_default();
                // The topmost: those no other source on this potential feeds.
                let tops: Vec<SourceKey> = here.iter().filter(|k| !t.parents(k).iter().any(|p| here.contains(*p))).cloned().collect();
                match tops.as_slice() {
                    [one] => Some(one.clone()),
                    _ => None,
                }
            }
        };
        let Some(key) = chosen else {
            t.unfed.insert(name, nets.len());
            continue;
        };
        if let Some((_, w)) = t.sources.get_mut(&key) {
            let before: BTreeSet<DeviceId> = w.loads.keys().copied().collect();
            walk_from(doc, &key, &[], &[], nets, w);
            for c in w.loads.keys().filter(|c| !before.contains(c)).copied().collect::<Vec<_>>() {
                w.through.insert(c, name.clone());
            }
        }
    }
}
