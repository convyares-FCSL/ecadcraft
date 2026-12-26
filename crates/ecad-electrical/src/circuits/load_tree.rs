//! The load tree: each source and what it feeds, traced from the drawing.
//!
//! # Semantics
//! - A **source** ([`SourceKey`]) is an overcurrent protective device (one per fuse-bank output or
//!   protector channel), a
//!   fuse position of a terminal strip, a power supply or transformer, or a PLC node's backplane.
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
//! - A change-over leads from its common to both ways out, and from one of them to the common, not on to the other. A PNP
//!   sensor leads from its supply point to its output, and a PLC slot from its one supply point to its digital outputs,
//!   never back. A relay output and the common its slot's terminals name for it are a contact, crossed like any other.
//! - What is on the net a source is fed on does not come through the source: a contact round a fuse leads back there, and the
//!   walk stops ([`Walk::fed_on`]).
//! - A PLC node's backplane is not walked: its loads are the slots in it.
//! - **Through a potential:** nets of a potential that no walk reached are attached to its typed `fed
//!   by` device's source, else to the one topmost source whose walk reached that potential, else they
//!   are unfed ([`LoadTree::unfed`]).
//! - A load with a wire on it that no walk reached is named, with what is known of why ([`LoadTree::unreached`]).
//!
//! This module finds the tree; it computes no current ([`super::budget`] does).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wiring::{self, PotentialKind};
use ecad_model::objects::devices::{Operator, Protection, ProtectionKind};
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, Node, PointRole};

use super::trace::{contact_points, crossed, overcurrent, pair};

/// Most nets one source's walk visits.
pub const MAX_TREE_NETS: usize = 4096;

/// A source: a device, and the output of a fuse bank, the channel of a protector or the position of a strip fuse.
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
    ProtectorChannel,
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
            SourceType::ProtectorChannel => "Protector channel",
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
    /// Past the device there, by a way that is not followed, to something no source counts.
    LeftOut,
}

/// One source's walk.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Walk {
    /// The nets it walked.
    pub nets: BTreeSet<NetKey>,
    /// Each load and every net it was reached on (none: a slot of a PLC node).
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
    /// The points where the device may lead on by a way that is not followed, with their nets.
    pub ends: BTreeMap<ConnectionPointId, NetKey>,
    /// The nets with something past them that no source counts.
    pub left_out: BTreeSet<NetKey>,
    /// The nets on a potential that also feeds what is not reached from them: some of that may come by their wires.
    pub elsewhere: BTreeSet<NetKey>,
    /// Of an output's net that leads back to the net the output is fed on, that net: what is there comes by it already, so
    /// no way from the output goes through it.
    pub fed_on: BTreeMap<NetKey, NetKey>,
}

impl Walk {
    /// The nets it started on: those of the source's outputs, and those it feeds through a potential only.
    pub fn starts(&self) -> impl Iterator<Item = NetKey> + '_ {
        self.nets.iter().copied().filter(|n| !self.parent.contains_key(n))
    }

    /// The nets it crosses to from net `n`.
    fn across(&self, n: NetKey) -> impl Iterator<Item = NetKey> + '_ {
        self.at.get(&n).into_iter().flatten().filter_map(|(_, to)| if let To::Net(m, _) = to { Some(*m) } else { None })
    }

    /// The nets reached from net `start` without going through net `shut`, each with the net it was first reached from.
    fn reached_from(&self, start: NetKey, shut: Option<NetKey>) -> BTreeMap<NetKey, Option<NetKey>> {
        let mut seen = BTreeMap::from([(start, None)]);
        let mut left = std::collections::VecDeque::from([start]);
        while let Some(n) = left.pop_front() {
            for m in self.across(n).filter(|m| Some(*m) != shut) {
                if let std::collections::btree_map::Entry::Vacant(e) = seen.entry(m) {
                    e.insert(Some(n));
                    left.push_back(m);
                }
            }
        }
        seen
    }

    /// Whether a way from the nets `starts` leads to net `n` by another point of it than `t`.
    fn led_to_beside(&self, starts: &[NetKey], n: NetKey, t: ConnectionPointId) -> bool {
        // Only a net crossed to at another point too can be.
        let to_n = |m: &NetKey| self.at.get(m).into_iter().flatten().any(|(_, to)| matches!(to, To::Net(o, x) if *o == n && *x != t));
        starts.iter().filter(|s| **s != n).any(|s| self.reached_from(*s, Some(n)).keys().any(to_n))
    }

    /// Leave out what is reached only through the net an output is fed on, `fed_on` by the output's net: a contact round a
    /// fuse leads back there, and what is there does not come through the fuse.
    fn leave_out_what_feeds_it(&mut self, mut fed_on: BTreeMap<NetKey, NetKey>) {
        fed_on.retain(|_, n| self.nets.contains(n));
        if self.bounded || fed_on.is_empty() {
            return;
        }
        let mut parent: BTreeMap<NetKey, Option<NetKey>> = BTreeMap::new();
        let starts: Vec<NetKey> = self.starts().collect();
        parent.extend(starts.iter().map(|s| (*s, None)));
        for s in starts {
            for (n, from) in self.reached_from(s, fed_on.get(&s).copied()) {
                parent.entry(n).or_insert(from);
            }
        }
        let kept = |n: &NetKey| parent.contains_key(n);
        self.nets.retain(kept);
        self.at.retain(|n, _| kept(n));
        self.at.values_mut().for_each(|at| at.retain(|(_, to)| if let To::Net(m, _) = to { kept(m) } else { true }));
        for on in self.loads.values_mut().chain(self.branch_nets.values_mut()) {
            on.retain(kept);
        }
        self.loads.retain(|_, on| !on.is_empty());
        self.branch_nets.retain(|_, on| !on.is_empty());
        self.branches.retain(|k| self.branch_nets.contains_key(k));
        self.ends.retain(|_, n| kept(n));
        self.left_out.retain(kept);
        self.parent = parent.iter().filter_map(|(n, from)| Some((*n, (*from)?))).collect();
        self.fed_on = fed_on;
    }
}

/// The project's load tree.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoadTree {
    pub sources: BTreeMap<SourceKey, (SourceType, Walk)>,
    /// Potentials whose loose nets reach no source and have no single source to attach to.
    pub unfed: BTreeMap<String, usize>,
    /// The devices with a way on that is not followed, to something no source counts.
    pub not_followed: BTreeSet<DeviceId>,
    /// The loads with a wire on them that no source reaches, so that they count nowhere, and what is known of why.
    pub unreached: BTreeMap<DeviceId, Unreached>,
    /// What the incoming supply feeds above the sources no other one feeds ([`super::incoming`]).
    pub incoming: Vec<Walk>,
}

/// Why no source reaches a load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreached {
    /// Nothing drawn leads to it from a source.
    NothingLeads,
    /// It is past this device, which is not followed ([`LoadTree::not_followed`]).
    Past(DeviceId),
    /// It is on this potential, which no one supply gives ([`LoadTree::unfed`]).
    Potential(String),
}

impl LoadTree {
    /// Whether `from` is source `to`, or feeds it, by others or not.
    fn leads_to(&self, from: &SourceKey, to: &SourceKey) -> bool {
        let (mut left, mut seen) = (vec![from], BTreeSet::new());
        while let Some(k) = left.pop() {
            if k == to {
                return true;
            }
            if seen.insert(k) {
                left.extend(self.sources.get(k).into_iter().flat_map(|(_, w)| &w.branches));
            }
        }
        false
    }

    /// Every source that has `key` as a branch.
    pub fn parents(&self, key: &SourceKey) -> Vec<&SourceKey> {
        self.sources.iter().filter(|(_, (_, w))| w.branches.contains(key)).map(|(k, _)| k).collect()
    }

    /// The sources a device is a load of.
    pub fn sources_of(&self, d: DeviceId) -> Vec<&SourceKey> {
        self.sources.iter().filter(|(_, (_, w))| w.loads.contains_key(&d)).map(|(k, _)| k).collect()
    }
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

/// The sources device `c` is (several for a fuse bank, a protector or a strip with fuse positions).
pub fn device_sources(doc: &Document, c: DeviceId) -> Vec<(SourceKey, SourceType)> {
    let mut out = Vec::new();
    let c = &c;
    if let Some(d) = doc.devices().get(c) {
        match &d.device_type {
            DeviceType::Protection(p) => match overcurrent(doc, *c).map(Protection::kind) {
                Some(kind @ (ProtectionKind::FuseBank | ProtectionKind::ElectronicProtector)) => {
                    let ty = if kind == ProtectionKind::FuseBank { SourceType::FuseBankOutput } else { SourceType::ProtectorChannel };
                    let mut outs: Vec<String> = doc.connection_points_of(*c).map(|(t, _)| label(doc, t)).filter(|l| p.load_side(l)).collect();
                    outs.sort_by_key(|l| (l.parse::<u32>().unwrap_or(u32::MAX), l.clone()));
                    outs.dedup();
                    out.extend(outs.into_iter().map(|o| (SourceKey { device: *c, output: Some(o) }, ty)));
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
            DeviceType::PlcNode(_) => out.push((SourceKey::of(*c), SourceType::PlcBackplane)),
            DeviceType::Switching(_)
            | DeviceType::Sensor(_)
            | DeviceType::Motor(_)
            | DeviceType::Load(_)
            | DeviceType::Indicator(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => {}
        }
    }
    out
}

/// Whether connection point `t` is where a power supply or transformer is fed.
pub(super) fn is_supplied(doc: &Document, t: ConnectionPointId) -> bool {
    role(doc, t) == Some(PointRole::Supply)
}

/// The output points of a source.
pub fn outputs(doc: &Document, key: &SourceKey, ty: SourceType) -> Vec<ConnectionPointId> {
    let c = key.device;
    match ty {
        SourceType::FuseBankOutput | SourceType::ProtectorChannel => {
            doc.connection_points_of(c).filter(|(t, _)| Some(label(doc, *t)) == key.output).map(|(t, _)| t).collect()
        }
        SourceType::Fuse | SourceType::Mcb | SourceType::Rcbo | SourceType::MotorBreaker | SourceType::FuseTerminal => {
            let Some(p) = overcurrent(doc, c) else { return Vec::new() };
            doc.connection_points_of(c).filter(|(t, _)| p.load_side(&label(doc, *t))).map(|(t, _)| t).collect()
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

/// The points a protective device or fuse position is fed at; one with outputs at its own feed, not at
/// its minus or its earth.
pub(super) fn supply_side(doc: &Document, key: &SourceKey, ty: SourceType) -> Vec<ConnectionPointId> {
    if ty == SourceType::StripFuse {
        let position =
            crate::terminal_strips::terminal_blocks::positions(doc, key.device).into_iter().find(|p| Some(&p.label) == key.output.as_ref());
        let points = position.into_iter().flat_map(|p| p.levels.into_values().flatten());
        return points.filter(|t| crate::terminal_strips::terminal_blocks::level_of(doc, *t).1 < 2).collect();
    }
    let Some(p) = overcurrent(doc, key.device) else { return Vec::new() };
    let points = doc.connection_points_of(key.device).filter(|(t, x)| !p.load_side(&label(doc, *t)) && (!p.kind().by_output() || p.fed_at(x)));
    points.map(|(t, _)| t).collect()
}

/// The points output `t` of a source is fed at: those of the position `output` of strip or fuse bank `device`, else the other
/// point of its pole.
pub(crate) fn fed_at(doc: &Document, t: ConnectionPointId, device: DeviceId, output: Option<String>) -> Vec<ConnectionPointId> {
    if output.is_some() {
        let ty = match doc.devices().get(&device).map(|d| &d.device_type) {
            Some(DeviceType::TerminalStrip(_)) => SourceType::StripFuse,
            Some(DeviceType::Protection(Protection::ElectronicProtector(_))) => SourceType::ProtectorChannel,
            _ => SourceType::FuseBankOutput,
        };
        return supply_side(doc, &SourceKey { device, output }, ty);
    }
    let Some(other) = pair(&label(doc, t)) else { return Vec::new() };
    doc.connection_points_of(device).filter(|(x, _)| label(doc, *x) == other).map(|(x, _)| x).collect()
}

/// The nets source `key` feeds, by its walk `walk`, through the poles that are fed at its points `at`: the other point of each
/// pole, and the nets it feeds through a potential only, with the pole on that potential, or with every pole when none is.
/// All the walk started from when its poles cannot be told apart.
pub(crate) fn poles(doc: &Document, key: &SourceKey, ty: SourceType, walk: &Walk, at: &BTreeSet<ConnectionPointId>) -> BTreeSet<NetKey> {
    let conn = doc.connectivity();
    let net_of = |t: ConnectionPointId| conn.net_of(&Node::ConnectionPoint(t));
    let outs: Vec<(String, NetKey)> = outputs(doc, key, ty).into_iter().filter_map(|t| Some((label(doc, t), net_of(t)?))).collect();
    let all: BTreeSet<NetKey> = outs.iter().map(|(_, n)| *n).collect();
    if all.len() < 2 {
        return walk.starts().collect();
    }
    let mut own = BTreeSet::new();
    for t in at {
        let Some((_, n)) = pair(&label(doc, *t)).and_then(|p| outs.iter().find(|(o, _)| *o == p)) else { return walk.starts().collect() };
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
/// input, a CPU or bus coupler, a PLC slot with a typed power, or any device with a typed supply current.
pub fn is_load(doc: &Document, c: DeviceId) -> bool {
    let Some(d) = doc.devices().get(&c) else { return false };
    match &d.device_type {
        DeviceType::Load(_) | DeviceType::Motor(_) | DeviceType::Indicator(_) | DeviceType::Sensor(_) => true,
        DeviceType::PlcSlot(m) => m.feeds_backplane() || m.power.is_some() || d.datasheet.power.usable().supply_current.is_some(),
        DeviceType::Switching(s) => {
            matches!(s.operator, Operator::Coil(_) | Operator::SolidState(_)) || d.datasheet.power.usable().supply_current.is_some()
        }
        DeviceType::PowerSupply(_)
        | DeviceType::Protection(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::PlcNode(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => d.datasheet.power.usable().supply_current.is_some(),
    }
}

/// What reaching a connection point means for a walk.
enum Reach {
    Load(DeviceId),
    Branch(Vec<SourceKey>),
    Cross(Vec<ConnectionPointId>),
    /// A load that also gives out what it is fed: a sensor its output, a PLC slot its output channels.
    Through(DeviceId, Vec<ConnectionPointId>),
    /// A point where such a device gives out.
    Out,
    Stop,
}

/// What reaching point `t` of device `c` means, which gives out at some points what it is fed at its supply point: a PNP
/// sensor at its output, a PLC slot at its digital output channels and its supplies out. None for another device, and at another point of it.
/// Where a slot's terminals name its supply points, their supply groups say which feeds which channel; without them, of a
/// slot with more than one it is not known.
fn gives_out(doc: &Document, c: DeviceId, t: ConnectionPointId) -> Option<Reach> {
    use ecad_model::Polarity::Plus;
    use ecad_model::geometry::point::ChannelRole;
    use ecad_model::objects::plc::{DigitalSignal, Signal};
    use ecad_model::objects::slot_terminals::TerminalRole;
    let points = || doc.connection_points_of(c).filter(|(_, x)| !x.protective_earth);
    let outs: Vec<ConnectionPointId> = match &doc.devices().get(&c)?.device_type {
        DeviceType::Sensor(s) if s.output == ecad_model::objects::devices::Output::Pnp => {
            points().filter(|(_, x)| x.polarity.is_none()).map(|(p, _)| p).collect()
        }
        DeviceType::PlcSlot(m) => {
            let gives = |x: &ecad_model::ConnectionPoint| {
                if x.key.as_ref().and_then(|k| k.slot()) == Some(TerminalRole::SupplyOut) {
                    return true;
                }
                let Some((i, ChannelRole::Out)) = x.key.as_ref().and_then(|k| k.channel()) else { return false };
                matches!(m.signal_of(i.into()), Some(Signal::DigitalOut(s)) if *s != DigitalSignal::Relay)
            };
            points().filter(|(_, x)| gives(x)).map(|(p, _)| p).collect()
        }
        _ => return None,
    };
    let supply: BTreeSet<(ConnectionPointId, Option<&str>)> =
        points().filter(|(p, x)| x.polarity == Some(Plus) && !is_channel(doc, *p)).map(|(p, x)| (p, x.label.as_deref())).collect();
    let grouped = crate::plc::terminals::of(doc, c).is_some_and(|(t, _)| {
        let named = |n: &str| supply.iter().any(|(_, l)| *l == Some(n));
        t.supply_groups().iter().flat_map(|g| &g.terminals).any(|n| named(n.as_str()))
    });
    if grouped || supply.iter().map(|(_, l)| l).collect::<BTreeSet<_>>().len() != 1 {
        let feeds = |out: ConnectionPointId, label: Option<&str>| {
            crate::plc::terminals::feeding(doc, c, out).is_some_and(|g| g.iter().any(|n| Some(n.as_str()) == label))
        };
        if outs.contains(&t) {
            return supply.iter().any(|(_, l)| feeds(t, *l)).then_some(Reach::Out);
        }
        let (_, label) = supply.iter().find(|(p, _)| *p == t)?;
        let fed: Vec<ConnectionPointId> = outs.into_iter().filter(|o| feeds(*o, *label)).collect();
        return (!fed.is_empty()).then_some(Reach::Through(c, fed));
    }
    if outs.contains(&t) {
        return Some(Reach::Out);
    }
    (supply.iter().any(|(p, _)| *p == t) && !outs.is_empty()).then_some(Reach::Through(c, outs))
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
    if let Some(p) = overcurrent(doc, c) {
        let other = p.as_electronic().is_some() && doc.connection_points().get(&t).is_some_and(|x| !p.fed_at(x));
        if p.load_side(&l) || other {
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
    let to = contact_points(doc, c, &l);
    if !to.is_empty() && crossed(doc, c) {
        return Reach::Cross(to);
    }
    // A relay output and its common are a contact, whatever feeds the slot.
    let relays = crate::plc::terminals::relay_contacts(doc, c, t);
    if !relays.is_empty() {
        return Reach::Cross(relays);
    }
    if let Some(gives) = gives_out(doc, c, t) {
        return gives;
    }
    // A common, a shield and a supply out take no supply in.
    if is_channel(doc, t) && doc.connection_points().get(&t).and_then(|x| x.key.as_ref()).is_some_and(|k| k.slot().is_some()) {
        return Reach::Stop;
    }
    if is_load(doc, c) { Reach::Load(c) } else { Reach::Stop }
}

/// The other points of its device that current reaching connection point `t` may go on to: the same contact's, the other
/// side of a breaker's pole, any of a device whose inside is not known. A motor, a lamp and a coil lead nowhere. None for a
/// power supply, whose sides are its roles.
pub(super) fn may_lead_to(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) else { return Vec::new() };
    let Some(d) = doc.devices().get(&c) else { return Vec::new() };
    let others = || doc.connection_points_of(c).filter(|(x, _)| *x != t);
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        let positions = crate::terminal_strips::terminal_blocks::positions(doc, c);
        let own = positions.into_iter().map(|p| p.levels.into_values().flatten().collect::<Vec<_>>()).find(|ts| ts.contains(&t));
        return own.into_iter().flatten().filter(|x| *x != t).collect();
    }
    let l = label(doc, t);
    match &d.device_type {
        DeviceType::Motor(_) | DeviceType::Load(_) | DeviceType::Indicator(_) | DeviceType::PowerSupply(_) => Vec::new(),
        DeviceType::Protection(_) => {
            let other = pair(&l);
            others().filter(|(x, _)| other.is_some() && Some(label(doc, *x)) == other).map(|(x, _)| x).collect()
        }
        // Of one contact all but the last figure of its numbers is the same (11, 12 and 14).
        DeviceType::Switching(_) => {
            // Where it is followed it leads to nothing else.
            let to = contact_points(doc, c, &l);
            if !to.is_empty() && crossed(doc, c) {
                return to;
            }
            let contact = |l: &str| l.char_indices().last().map(|(i, _)| l.get(..i).unwrap_or_default().to_string());
            let own = contact(&l).filter(|x| ecad_model::naming::words::is_digits(x));
            others().filter(|(x, _)| own.is_some() && contact(&label(doc, *x)) == own).map(|(x, _)| x).collect()
        }
        DeviceType::Sensor(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::Connector(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => {
            // A PLC's channel leads nowhere: its supply points do.
            if is_channel(doc, t) {
                return Vec::new();
            }
            // Nor is a relay output with a common fed by the slot's supply.
            let relays = crate::plc::terminals::relay_points(doc, c);
            others().map(|(x, _)| x).filter(|x| !relays.contains(x)).collect()
        }
    }
}

/// Whether net `n` carries a `return` or `earth` potential, or with none is the return of a PLC slot's channels.
pub(super) fn not_walked(doc: &Document, n: NetKey) -> bool {
    let Some(net) = doc.connectivity().net(n) else { return true };
    let name = wiring::net_potential(doc, net).name;
    if name.is_none() {
        return super::supply::is_return(doc, n);
    }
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

/// The net each output net of source `key` is fed on, when it is one: `outs` are its outputs, `poles` its poles.
fn fed_on(
    doc: &Document, key: &SourceKey, ty: SourceType, outs: &[ConnectionPointId], poles: &[(ConnectionPointId, ConnectionPointId)],
) -> BTreeMap<NetKey, NetKey> {
    let conn = doc.connectivity();
    let net = |p: &ConnectionPointId| conn.net_of(&Node::ConnectionPoint(*p));
    // A fuse of a strip or of a bank is fed at the points of its position, or of the bank, that are no output.
    let common: Vec<ConnectionPointId> = match ty {
        SourceType::StripFuse | SourceType::FuseBankOutput | SourceType::ProtectorChannel => supply_side(doc, key, ty),
        _ => Vec::new(),
    };
    let mut on: BTreeMap<NetKey, BTreeSet<Option<NetKey>>> = BTreeMap::new();
    for out in outs {
        let Some(n) = net(out) else { continue };
        let of = poles.iter().filter(|(_, o)| o == out).map(|(supply, _)| supply).chain(&common).map(net);
        let nets = on.entry(n).or_default();
        let before = nets.len();
        nets.extend(of);
        // One with nothing that feeds it is not known to be fed there.
        if nets.len() == before && before == 0 {
            nets.insert(None);
        }
    }
    let one = |nets: BTreeSet<Option<NetKey>>| if nets.len() == 1 { nets.into_iter().next().flatten() } else { None };
    on.into_iter().filter_map(|(n, nets)| Some((n, one(nets).filter(|a| *a != n)?))).collect()
}

/// Walk from `start` nets, adding to `walk`, for source `key` or, with none, for the incoming supply. The source is never a load or branch of itself, nor is its device: but of a
/// strip only the fuse terminal itself is the source, and its other terminals lead on. `outs` are the output points current
/// comes from, `poles` its poles, crossed where their supply side is reached.
pub(super) fn walk_from(
    doc: &Document, key: Option<&SourceKey>, outs: &[ConnectionPointId], poles: &[(ConnectionPointId, ConnectionPointId)],
    start: impl IntoIterator<Item = NetKey>, walk: &mut Walk,
) {
    let conn = doc.connectivity();
    // The device whose own points lead back into it.
    let own = key.map(|k| k.device).filter(|c| crate::terminal_strips::strip_of(doc, *c).is_none());
    let mut level: Vec<NetKey> = start.into_iter().filter(|n| !not_walked(doc, *n) && walk.nets.insert(*n)).collect();
    // The point each net was first come to by, and the ways out of change-overs left out for it.
    let mut came_by: BTreeMap<NetKey, ConnectionPointId> = BTreeMap::new();
    let mut held: Vec<(NetKey, ConnectionPointId, Vec<ConnectionPointId>)> = Vec::new();
    let begun = level.clone();
    while !level.is_empty() {
        let mut next = Vec::new();
        for n in &level {
            let Some(net) = conn.net(*n) else { continue };
            let mut at: Vec<(ConnectionPointId, To)> = Vec::new();
            let load = |c: DeviceId, t: ConnectionPointId, at: &mut Vec<(ConnectionPointId, To)>, walk: &mut Walk| {
                at.push((t, To::Load(c)));
                walk.loads.entry(c).or_default().insert(*n);
            };
            for t in &net.connection_points {
                if outs.contains(t) {
                    at.push((*t, To::Output));
                    continue;
                }
                let reached = if own.is_some() && doc.connection_points().get(t).and_then(|x| x.device()) == own {
                    // Not back from an output to its supply side.
                    let past = poles.iter().filter(|(supply, _)| supply == t).map(|(_, out)| *out).collect();
                    let beside = poles.iter().filter(|(_, out)| out == t).map(|(supply, _)| *supply);
                    at.extend(beside.filter(|x| conn.net_of(&Node::ConnectionPoint(*x)) == Some(*n)).map(|x| (*t, To::Point(x))));
                    Reach::Cross(past)
                } else {
                    reach(doc, *t)
                };
                if match &reached {
                    Reach::Branch(_) | Reach::Out => false,
                    Reach::Stop => true,
                    Reach::Load(_) | Reach::Cross(_) | Reach::Through(..) => !may_lead_to(doc, *t).is_empty(),
                } {
                    walk.ends.insert(*t, *n);
                }
                let cross = match reached {
                    Reach::Load(c) => {
                        load(c, *t, &mut at, walk);
                        Vec::new()
                    }
                    Reach::Through(c, ts) => {
                        if is_load(doc, c) {
                            load(c, *t, &mut at, walk);
                        }
                        ts
                    }
                    Reach::Branch(keys) => {
                        for k in keys.into_iter().filter(|k| Some(k) != key) {
                            at.push((*t, To::Source(k.clone())));
                            walk.branch_nets.entry(k.clone()).or_default().insert(*n);
                            walk.branches.insert(k);
                        }
                        Vec::new()
                    }
                    Reach::Cross(ts) => ts,
                    Reach::Out | Reach::Stop => Vec::new(),
                };
                // Come in by one way out of a change-over, it does not go out by the other.
                let (cross, not) = if came_by.get(n) == Some(t) { by_the_way_in(doc, walk, *n, cross) } else { (cross, Vec::new()) };
                if !not.is_empty() {
                    walk.ends.remove(t);
                    held.push((*n, *t, not));
                }
                next.extend(cross_to(doc, walk, &mut came_by, (*n, *t), cross, &mut at));
            }
            walk.at.insert(*n, at);
        }
        // Where another way leads to the common, both ways out can be fed from there.
        if next.is_empty() {
            held.retain_mut(|(n, t, not)| {
                if !walk.led_to_beside(&begun, *n, *t) {
                    return true;
                }
                let mut at = Vec::new();
                next.extend(cross_to(doc, walk, &mut came_by, (*n, *t), std::mem::take(not), &mut at));
                walk.at.entry(*n).or_default().extend(at);
                false
            });
        }
        level = next;
    }
}

/// The points `to` that the contact net `n` of `walk` was come to by goes on to: those labelled as the one it came from, and
/// the other way out of a change-over.
fn by_the_way_in(doc: &Document, walk: &Walk, n: NetKey, to: Vec<ConnectionPointId>) -> (Vec<ConnectionPointId>, Vec<ConnectionPointId>) {
    let from = walk.parent.get(&n).copied();
    let contact = |x: &ConnectionPointId| {
        let of = doc.connection_points().get(x).and_then(|x| x.device()).and_then(|c| doc.devices().get(&c));
        of.is_some_and(|d| !matches!(d.device_type, DeviceType::TerminalStrip(_) | DeviceType::Connector(_)))
    };
    let came: BTreeSet<String> =
        to.iter().filter(|x| doc.connectivity().net_of(&Node::ConnectionPoint(**x)) == from).map(|x| label(doc, *x)).collect();
    to.into_iter().partition(|x| !contact(x) || came.is_empty() || came.contains(&label(doc, *x)))
}

/// Cross from point `t` on net `n` to the points `to`, said in `at`; the nets `walk` had not come to.
fn cross_to(
    doc: &Document, walk: &mut Walk, came_by: &mut BTreeMap<NetKey, ConnectionPointId>, (n, t): (NetKey, ConnectionPointId),
    to: Vec<ConnectionPointId>, at: &mut Vec<(ConnectionPointId, To)>,
) -> Vec<NetKey> {
    let mut next = Vec::new();
    for x in to {
        let Some(m) = doc.connectivity().net_of(&Node::ConnectionPoint(x)) else { continue };
        if m == n {
            at.push((t, To::Point(x)));
            continue;
        }
        if not_walked(doc, m) {
            continue;
        }
        at.push((t, To::Net(m, x)));
        if walk.nets.contains(&m) {
            continue;
        }
        if walk.nets.len() >= MAX_TREE_NETS {
            walk.bounded = true;
            walk.left_out.insert(n);
            continue;
        }
        walk.nets.insert(m);
        walk.parent.insert(m, n);
        came_by.insert(m, x);
        next.push(m);
    }
    next
}

/// Source `key`'s own walk, from its outputs (no potential attached through yet).
pub fn walk_source(doc: &Document, key: &SourceKey, ty: SourceType) -> Walk {
    let mut walk = Walk::default();
    if ty == SourceType::PlcBackplane {
        let feeds = |c: &DeviceId| crate::plc::edit::slot_of(doc, *c).is_some_and(ecad_model::objects::plc::PlcSlot::feeds_backplane);
        for c in doc.plc_slots(key.device).filter(|c| !feeds(c)) {
            walk.loads.insert(c, BTreeSet::new());
        }
    } else {
        let conn = doc.connectivity();
        let outs = outputs(doc, key, ty);
        let net = |p: &ConnectionPointId| conn.net_of(&Node::ConnectionPoint(*p));
        let poles = own_poles(doc, key, ty, &outs);
        walk_from(doc, Some(key), &outs, &poles, outs.iter().filter_map(net), &mut walk);
        let mut guessed = false;
        // A pole fed by the source itself, through another of its poles, gives out what that one does. Reached back through
        // the net that feeds the other pole, it is fed there and not by it.
        let back = poles.iter().any(|(supply, _)| net(supply).is_some_and(|n| walk.nets.contains(&n)));
        let by_itself: BTreeSet<ConnectionPointId> = if back && !walk.bounded {
            let fed_at = |out: &ConnectionPointId| poles.iter().find(|(_, o)| o == out).and_then(|(supply, _)| net(supply));
            let past = outs.iter().filter_map(|out| Some((fed_at(out), walk.reached_from(net(out)?, fed_at(out))))).collect::<Vec<_>>();
            let fed = |n: NetKey| past.iter().any(|(on, past)| *on != Some(n) && past.contains_key(&n));
            poles.iter().filter(|(supply, _)| net(supply).is_some_and(fed)).map(|(supply, _)| *supply).collect()
        } else {
            BTreeSet::new()
        };
        if !by_itself.is_empty() {
            let own = |out: &&ConnectionPointId| {
                let mut of = poles.iter().filter(|(_, o)| o == *out).peekable();
                of.peek().is_none() || of.any(|(supply, _)| !by_itself.contains(supply))
            };
            let mut first: BTreeSet<NetKey> = outs.iter().filter(own).filter_map(net).collect();
            loop {
                let on: Vec<ConnectionPointId> = outs.iter().copied().filter(|o| net(o).is_some_and(|n| first.contains(&n))).collect();
                walk = Walk::default();
                walk_from(doc, Some(key), &on, &poles, first.iter().copied(), &mut walk);
                // Poles that feed each other in a ring: the current comes in at one of them.
                let left = outs.iter().filter_map(net).find(|n| !walk.nets.contains(n) && !not_walked(doc, *n) && !first.contains(n));
                match left {
                    Some(n) if !walk.bounded => guessed |= first.insert(n),
                    _ => break,
                };
            }
            // Which one it is changes what each net and wire carries, so none of them is known to read all of it.
            if guessed {
                walk.left_out = walk.nets.clone();
                walk.elsewhere = walk.nets.clone();
            }
        }
        if !guessed {
            walk.leave_out_what_feeds_it(fed_on(doc, key, ty, &outs, &poles));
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
    let mut unfed: BTreeMap<NetKey, String> = BTreeMap::new();
    let walked: BTreeSet<NetKey> = t.sources.values().flat_map(|(_, w)| w.nets.iter().copied()).collect();
    let mut loose: BTreeMap<String, Loose> = BTreeMap::new();
    let mut on: BTreeMap<String, BTreeSet<SourceKey>> = BTreeMap::new();
    let mut nets_on: BTreeMap<String, BTreeSet<NetKey>> = BTreeMap::new();
    for (n, net) in conn.nets() {
        let Some(name) = wiring::net_potential(doc, net).name else { continue };
        let def = doc.settings().wiring.potential(&name);
        if matches!(def.and_then(|p| p.kind), Some(PotentialKind::Return | PotentialKind::Earth)) {
            continue;
        }
        let key = def.map_or(name.clone(), |p| p.name.to_string());
        if walked.contains(&n) {
            nets_on.entry(key.clone()).or_default().insert(n);
            for (k, (_, w)) in &t.sources {
                if w.nets.contains(&n) {
                    on.entry(key.clone()).or_default().insert(k.clone());
                }
            }
        } else if net.connection_points.iter().any(|p| doc.connection_points().get(p).and_then(|x| x.device()).is_some_and(|c| is_load(doc, c))) {
            loose.entry(key).or_default().loads.push(n);
        } else {
            let under: BTreeSet<SourceKey> =
                net.connection_points.iter().filter_map(|p| if let Reach::Branch(k) = reach(doc, *p) { Some(k) } else { None }).flatten().collect();
            if !under.is_empty() {
                loose.entry(key).or_default().feeds.push((n, under));
            }
        }
    }
    for (name, Loose { loads, feeds }) in loose {
        let fed = doc.settings().wiring.potential(&name).and_then(|p| p.fed_by).filter(|d| doc.devices().contains_key(d));
        let here = on.get(&name).cloned().unwrap_or_default();
        // The topmost: those no other source on this potential feeds.
        let tops: Vec<SourceKey> = here.iter().filter(|k| !t.parents(k).iter().any(|p| here.contains(*p))).cloned().collect();
        let supply = |k: &SourceKey| t.sources.get(k).is_some_and(|(ty, _)| !ty.passes_through());
        // A breaker with its own supply side on the potential too is fed by the supply that gives it.
        let by_name: BTreeSet<&SourceKey> = feeds.iter().flat_map(|(_, under)| under).collect();
        let first: Vec<&SourceKey> = tops.iter().filter(|k| supply(k) || !by_name.contains(k)).collect();
        let chosen = match (fed, tops.as_slice(), first.as_slice()) {
            (Some(d), ..) => t.sources.keys().find(|k| k.device == d).cloned(),
            (None, [one], _) => Some(one.clone()),
            (None, _, [one]) if supply(one) => Some((*one).clone()),
            (None, ..) => None,
        };
        let own = nets_on.get(&name);
        let Some(key) = chosen else {
            if !loads.is_empty() {
                t.unfed.insert(name.clone(), loads.len());
                unfed.extend(loads.iter().map(|n| (*n, name.clone())));
            }
            // One of these feeds them, and which is not known. A breaker does not feed one beside it.
            let feeding: Vec<SourceKey> = tops
                .iter()
                .filter(|k| !loads.is_empty() || (supply(k) && feeds.iter().any(|(_, under)| !under.iter().any(|u| t.leads_to(u, k)))))
                .cloned()
                .collect();
            for k in feeding {
                if let Some((_, w)) = t.sources.get_mut(&k) {
                    let nets: Vec<NetKey> = own.into_iter().flatten().filter(|n| w.nets.contains(n)).copied().collect();
                    w.left_out.extend(&nets);
                    w.elsewhere.extend(nets);
                }
            }
            continue;
        };
        // What feeds a breaker's own supply side, or one above it, is on the breaker's potential too: not fed by it.
        let gives = fed.is_some() || supply(&key);
        let under = feeds.iter().filter(|(_, under)| gives && !under.iter().any(|k| t.leads_to(k, &key))).map(|(n, _)| *n);
        let nets: Vec<NetKey> = loads.into_iter().chain(under).collect();
        if nets.is_empty() {
            continue;
        }
        if let Some((_, w)) = t.sources.get_mut(&key) {
            let before: BTreeSet<DeviceId> = w.loads.keys().copied().collect();
            let own: Vec<NetKey> = own.into_iter().flatten().filter(|n| w.nets.contains(n)).copied().collect();
            w.elsewhere.extend(own);
            walk_from(doc, Some(&key), &[], &[], nets, w);
            for c in w.loads.keys().filter(|c| !before.contains(c)).copied().collect::<Vec<_>>() {
                w.through.insert(c, name.clone());
            }
        }
    }
    let past = note_left_out(doc, t);
    t.unreached = unreached(doc, t, &unfed, &past);
    t.incoming = super::incoming::walks(doc, t);
}

/// The loads of `doc` that a wire leads to and no source of `t` reaches; `unfed` are the nets on a potential no one supply
/// gives, `past` the loads past a device that is not followed, with the device.
fn unreached(doc: &Document, t: &LoadTree, unfed: &BTreeMap<NetKey, String>, past: &BTreeMap<DeviceId, DeviceId>) -> BTreeMap<DeviceId, Unreached> {
    let conn = doc.connectivity();
    // A slot's backplane does not give what the slot draws at its supply points.
    let walks = t.sources.values().filter(|(ty, _)| *ty != SourceType::PlcBackplane);
    let fed: BTreeSet<DeviceId> = walks.flat_map(|(_, w)| w.loads.keys().copied()).collect();
    let mut out = BTreeMap::new();
    for (c, d) in doc.devices() {
        // A volt-free contact and a thermocouple draw nothing.
        let draws = match &d.device_type {
            DeviceType::Sensor(s) => s.output.is_powered() || s.no_load_current.is_some() || d.datasheet.power.usable().supply_current.is_some(),
            _ => is_load(doc, *c),
        };
        if !draws || fed.contains(c) {
            continue;
        }
        let points = doc
            .connection_points_of(*c)
            .filter(|(p, x)| !x.protective_earth && !is_channel(doc, *p) && matches!(reach(doc, *p), Reach::Load(_) | Reach::Through(..)));
        let on: Vec<NetKey> = points
            .filter_map(|(p, _)| conn.net_of(&Node::ConnectionPoint(p)))
            .filter(|n| conn.net(*n).is_some_and(|net| !net.wires.is_empty()))
            .collect();
        if on.is_empty() {
            continue;
        }
        let why = match (on.iter().find_map(|n| unfed.get(n)), past.get(c)) {
            (Some(p), _) => Unreached::Potential(p.clone()),
            (None, Some(d)) => Unreached::Past(*d),
            (None, None) => Unreached::NothingLeads,
        };
        out.insert(*c, why);
    }
    out
}

/// Whether connection point `t` is a PLC's channel, or a terminal of its slot that takes no supply in.
fn is_channel(doc: &Document, t: ConnectionPointId) -> bool {
    use ecad_model::objects::slot_terminals::TerminalRole;
    let key = doc.connection_points().get(&t).and_then(|x| x.key.as_ref());
    key.is_some_and(|k| k.channel().is_some() || k.slot().is_some_and(|r| r != TerminalRole::SupplyIn))
}

/// The nets of a line potential that no walk reached.
#[derive(Default)]
struct Loose {
    /// Those with a load on them.
    loads: Vec<NetKey>,
    /// Those with only the supply sides of sources on them, and the sources.
    feeds: Vec<(NetKey, BTreeSet<SourceKey>)>,
}

/// Note where a walk of `t` ends at a device that may lead on to something no source counts, and at a power supply whose
/// supply side is not told. The loads past such a device that no source counts, with the first device that leads to each.
fn note_left_out(doc: &Document, t: &mut LoadTree) -> BTreeMap<DeviceId, DeviceId> {
    let mut behind: BTreeMap<DeviceId, DeviceId> = BTreeMap::new();
    let conn = doc.connectivity();
    let loads: BTreeSet<DeviceId> = t.sources.values().flat_map(|(_, w)| w.loads.keys().copied()).collect();
    let under: BTreeSet<SourceKey> = t.sources.values().flat_map(|(_, w)| w.branches.iter().cloned()).collect();
    let mut known: BTreeMap<(DeviceId, NetKey), bool> = BTreeMap::new();
    // A source that feeds net `n` itself is no more of its load.
    let feeds = |k: &SourceKey, n: NetKey| t.sources.get(k).is_some_and(|(_, w)| w.nets.contains(&n));
    let mut not_counted = |c: DeviceId, n: NetKey| {
        *known.entry((c, n)).or_insert_with(|| {
            let mut past = Walk::default();
            walk_from(doc, Some(&SourceKey::of(c)), &[], &[], [n], &mut past);
            let mut loads = past.loads.keys().filter(|d| !loads.contains(d)).peekable();
            let some = loads.peek().is_some();
            loads.for_each(|d| {
                behind.entry(*d).or_insert(c);
            });
            past.bounded || some || past.branches.iter().any(|k| !under.contains(k) && !feeds(k, n))
        })
    };
    let mut found: Vec<(SourceKey, ConnectionPointId, NetKey, Option<DeviceId>)> = Vec::new();
    for (key, (_, walk)) in &t.sources {
        for (p, n) in &walk.ends {
            let Some(c) = doc.connection_points().get(p).and_then(|x| x.device()) else { continue };
            if matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::PowerSupply(_))) {
                if role(doc, *p) != Some(PointRole::Output) && !under.contains(&SourceKey::of(c)) {
                    found.push((key.clone(), *p, *n, None));
                }
                continue;
            }
            let on = may_lead_to(doc, *p).into_iter().filter_map(|x| conn.net_of(&Node::ConnectionPoint(x)));
            let on: BTreeSet<NetKey> =
                on.filter(|m| !walk.nets.contains(m) && !walk.fed_on.values().any(|n| n == m) && !not_walked(doc, *m)).collect();
            if on.into_iter().any(|m| not_counted(c, m)) {
                found.push((key.clone(), *p, *n, Some(c)));
            }
        }
    }
    // A pole fed both by its own breaker, round a contact, and by another source: whether current comes in there is not known.
    let mut round: Vec<SourceKey> = Vec::new();
    for (key, (ty, walk)) in &t.sources {
        let net = |p: &ConnectionPointId| conn.net_of(&Node::ConnectionPoint(*p));
        let both = |(supply, out): &(ConnectionPointId, ConnectionPointId)| {
            let (Some(n), Some(o)) = (net(supply), net(out)) else { return false };
            walk.nets.contains(&n) && walk.parent.contains_key(&o) && t.sources.iter().any(|(k, (_, w))| k != key && w.nets.contains(&n))
        };
        if own_poles(doc, key, *ty, &outputs(doc, key, *ty)).iter().any(both) {
            round.push(key.clone());
        }
    }
    for key in round {
        if let Some((_, walk)) = t.sources.get_mut(&key) {
            walk.left_out = walk.nets.clone();
            walk.elsewhere = walk.nets.clone();
        }
    }
    for (key, p, n, c) in found {
        t.not_followed.extend(c);
        if let Some((_, walk)) = t.sources.get_mut(&key) {
            walk.left_out.insert(n);
            walk.at.entry(n).or_default().push((p, To::LeftOut));
        }
    }
    behind
}
