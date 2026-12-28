//! The incoming supply: what it feeds above the first protective devices, walked as a source's outputs are
//! ([`super::load_tree`]).
//!
//! # Semantics
//! - The nets here are those that lead to the supply side of a breaker, a fuse, a power supply or a transformer which no
//!   source feeds. Nets joined by terminals, plugs and contacts are one **group**: a main switch has one for each pole.
//! - The supply can come in where the drawing ends ([`is_end`]): at a terminal, a plug or a device with one wire on it that is
//!   no load, no protective device and no power supply.
//! - Which of several ends it is is not known: each net with one is walked from on its own, so a wire carries the most that
//!   it does by any of them. With no end drawn (an arrow alone) each net of the group is.
//! - A potential on more than one group is joined by its name only: how much of it comes by the wires of either is not known
//!   ([`Walk::elsewhere`]).
//! - Current that goes on past a device which is not followed, to breakers that no other way feeds, is left out and said
//!   ([`Walk::left_out`]).
//!
//! Excludes: the currents ([`super::load`]) and the volt drop ([`super::from_supply`]).

use std::collections::{BTreeMap, BTreeSet};

use super::paths::Paths;
use ecad_model::connectivity::wiring;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, Node, PointRole};

use super::load_tree::{self, LoadTree, SourceType, Walk};
use super::trace::{Step, step};

/// The most nets of one group that are each walked from.
const MOST_STARTS: usize = 16;

/// The points a device joins point `t` to, by the way the supply comes.
pub(super) fn crossed_from(doc: &Paths<'_>, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    match step(doc, t) {
        Step::Cross(to) => to,
        Step::Found(..) | Step::Stop => Vec::new(),
    }
}

/// Whether the drawing ends at point `t` of net `n`, so that the supply can come in there: one wire comes to it, at any of the
/// clamps `cross` joined to it (`wires_on` counts those at a point of the net), and it leads to no other net.
pub(super) fn is_end(
    doc: &Document, n: NetKey, t: ConnectionPointId, cross: &[ConnectionPointId], wires_on: &dyn Fn(ConnectionPointId) -> usize,
) -> bool {
    let conn = doc.connectivity();
    // The other clamp of a terminal, with nothing on it, leads nowhere.
    let leads_on = |y: &ConnectionPointId| {
        let to = conn.net_of(&Node::ConnectionPoint(*y));
        to.is_some_and(|m| m != n && conn.net(m).is_some_and(|net| !net.wires.is_empty()))
    };
    wires_on(t) + cross.iter().map(|y| wires_on(*y)).sum::<usize>() == 1 && !cross.iter().any(leads_on) && supply_can_come_in(doc, t)
}

/// Whether the supply can come in at point `t`, where the drawing goes no further: not at a load, nor at what is fed there.
fn supply_can_come_in(doc: &Document, t: ConnectionPointId) -> bool {
    let Some(c) = doc.connection_points().get(&t).and_then(|p| p.device()) else { return true };
    let protects = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Protection(_)));
    !(protects || load_tree::is_load(doc, c) || load_tree::is_supplied(doc, t))
}

/// Nets joined above the first protective devices, with the points of each the supply can come in at.
struct Group {
    nets: BTreeSet<NetKey>,
    ends: BTreeMap<NetKey, Vec<ConnectionPointId>>,
}

impl Group {
    fn of(doc: &Paths<'_>, nets: BTreeSet<NetKey>, walked: &BTreeSet<NetKey>) -> Group {
        let conn = doc.connectivity();
        let mut ends: BTreeMap<NetKey, Vec<ConnectionPointId>> = BTreeMap::new();
        for n in nets.iter().filter(|n| !walked.contains(n)) {
            let Some(net) = conn.net(*n) else { continue };
            let mut on: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
            net.wires.iter().filter_map(|w| doc.wires().get(w)).flat_map(|w| w.ends).for_each(|t| *on.entry(t).or_default() += 1);
            let at = |t: ConnectionPointId| on.get(&t).copied().unwrap_or_default();
            let found: Vec<ConnectionPointId> =
                on.keys().copied().filter(|t| at(*t) == 1 && is_end(doc, *n, *t, &crossed_from(doc, *t), &at)).collect();
            if !found.is_empty() {
                ends.insert(*n, found);
            }
        }
        Group { nets, ends }
    }

    /// Whether the supply comes to it by another device than `c`.
    fn has_its_own(&self, doc: &Document, c: DeviceId) -> bool {
        self.ends.values().flatten().any(|t| doc.connection_points().get(t).and_then(|x| x.device()) != Some(c))
    }
}

/// The nets with the supply side of a source on them that no walk of `t` reached.
fn not_fed(doc: &Paths<'_>, t: &LoadTree, walked: &BTreeSet<NetKey>) -> BTreeSet<NetKey> {
    let conn = doc.connectivity();
    let mut out = BTreeSet::new();
    for (key, (ty, _)) in &t.sources {
        let at: Vec<ConnectionPointId> = match ty {
            SourceType::PlcBackplane => continue,
            SourceType::PowerSupply | SourceType::Transformer => {
                doc.connection_points_of(key.device).filter(|(_, x)| x.role == Some(PointRole::Supply)).map(|(p, _)| p).collect()
            }
            _ => load_tree::supply_side(doc, key, *ty),
        };
        let nets = at.into_iter().filter_map(|p| conn.net_of(&Node::ConnectionPoint(p)));
        out.extend(nets.filter(|n| !walked.contains(n) && !doc.not_walked(*n)));
    }
    out
}

/// The walks of the incoming supply above the sources of `t`.
pub(super) fn walks(doc: &Paths<'_>, t: &LoadTree) -> Vec<Walk> {
    let walked: BTreeSet<NetKey> = t.sources.values().flat_map(|(_, w)| w.nets.iter().copied()).collect();
    let mut groups: Vec<Group> = Vec::new();
    let mut group_of: BTreeMap<NetKey, usize> = BTreeMap::new();
    for n in not_fed(doc, t, &walked) {
        if group_of.contains_key(&n) {
            continue;
        }
        let mut all = Walk::default();
        load_tree::walk_from(doc, None, &[], &[], [n], &mut all);
        all.nets.iter().filter(|m| !walked.contains(m)).for_each(|m| {
            group_of.entry(*m).or_insert(groups.len());
        });
        groups.push(Group::of(doc, all.nets, &walked));
    }
    let by_name = joined_by_name(doc, t, &groups, &walked);
    let mut out = Vec::new();
    let mut leads_on: BTreeMap<(DeviceId, NetKey), bool> = BTreeMap::new();
    for (i, g) in groups.iter().enumerate() {
        let mut starts: Vec<(NetKey, &[ConnectionPointId])> = g.ends.iter().map(|(n, at)| (*n, at.as_slice())).collect();
        if starts.is_empty() {
            starts = g.nets.iter().filter(|n| !walked.contains(n)).map(|n| (*n, [].as_slice())).collect();
        }
        let more = starts.len() > MOST_STARTS;
        for (n, outs) in starts.into_iter().take(MOST_STARTS) {
            let mut walk = Walk::default();
            load_tree::walk_from(doc, None, outs, &[], [n], &mut walk);
            walk.elsewhere = walk.nets.intersection(&by_name).copied().collect();
            if more {
                walk.left_out = walk.nets.clone();
            }
            // Of several ends on one net all but one lead on from it.
            let others = outs.iter().filter(|_| outs.len() > 1).map(|p| (*p, n));
            for (p, at) in walk.ends.iter().map(|(p, at)| (*p, *at)).chain(others).collect::<Vec<_>>() {
                let Some(c) = doc.connection_points().get(&p).and_then(|x| x.device()) else { continue };
                let past = |m: NetKey, known: &mut BTreeMap<(DeviceId, NetKey), bool>| {
                    if walk.nets.contains(&m) || walked.contains(&m) || doc.not_walked(m) {
                        return false;
                    }
                    // What the supply comes to by itself is not fed through this device.
                    match group_of.get(&m) {
                        Some(j) => *j != i && !groups.get(*j).is_some_and(|g| g.has_its_own(doc, c)),
                        None => *known.entry((c, m)).or_insert_with(|| {
                            let mut past = Walk::default();
                            load_tree::walk_from(doc, None, &[], &[], [m], &mut past);
                            past.bounded || !past.loads.is_empty() || !past.branches.is_empty()
                        }),
                    }
                };
                let nets = load_tree::may_lead_to(doc, p).into_iter().filter_map(|x| doc.connectivity().net_of(&Node::ConnectionPoint(x)));
                if load_tree::lacks_supply_side(doc, c) || nets.collect::<BTreeSet<_>>().into_iter().any(|m| past(m, &mut leads_on)) {
                    walk.left_out.insert(at);
                    walk.at.entry(at).or_default().push((p, load_tree::To::LeftOut));
                }
            }
            out.push(walk);
        }
    }
    out
}

/// The nets of `groups` that may give current to others by the name of their potential only: to another group, or to loads no
/// source feeds. A group the supply is not drawn to gives none while another has it.
fn joined_by_name(doc: &Document, t: &LoadTree, groups: &[Group], walked: &BTreeSet<NetKey>) -> BTreeSet<NetKey> {
    let mut on: BTreeMap<String, BTreeMap<usize, Vec<NetKey>>> = BTreeMap::new();
    for (i, g) in groups.iter().enumerate() {
        for n in g.nets.iter().filter(|n| !walked.contains(n)) {
            let Some(name) = doc.connectivity().net(*n).and_then(|net| wiring::net_potential(doc, net).name) else { continue };
            let name = doc.settings().wiring.potential(&name).map_or(name, |p| p.name.to_string());
            on.entry(name).or_default().entry(i).or_default().push(*n);
        }
    }
    let drawn = |i: &usize| groups.get(*i).is_some_and(|g| !g.ends.is_empty());
    let mut out = BTreeSet::new();
    for (name, by) in on {
        if by.len() > 1 || t.unfed.contains_key(&name) {
            let any = by.keys().any(drawn);
            out.extend(by.into_iter().filter(|(i, _)| !any || drawn(i)).flat_map(|(_, nets)| nets));
        }
    }
    out
}
