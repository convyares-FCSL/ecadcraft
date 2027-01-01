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
//! - It does not come in where something drawn leads ([`LoadTree::leads_to`]). The wires there carry what is past them all
//!   the same, but the way to the supply is not known.
//! - Current that goes on past a device which is not followed, to breakers that no other way feeds, is left out and said
//!   ([`Walk::left_out`]).
//!
//! Excludes: the currents ([`super::load`]) and the volt drop ([`super::from_supply`]).

use std::collections::{BTreeMap, BTreeSet};

use super::paths::Paths;
use ecad_model::connectivity::wiring;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, Node, PointRole};

use super::attached::{put, take};
use super::links::Links;
use super::load_tree::{self, LoadTree, Unreached, Walk};
use super::trace::{Step, step};

/// The most nets of one group that are each walked from.
const MOST_STARTS: usize = 16;

/// The points a device joins point `t` to, by the way the supply comes; none at the load side of a
/// protective device, and none where nothing leads on.
pub fn crossed_from(doc: &Paths<'_>, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    match step(doc, t) {
        Step::Cross(to) => to,
        Step::Found(..) | Step::Stop => Vec::new(),
    }
}

/// Whether the drawing ends at point `t` of net `n`, so that the supply can come in there: one wire comes to it, at any of the
/// clamps `cross` joined to it (`wires_on` counts those at a point of the net), and it leads to no other net.
pub fn is_end(doc: &Paths<'_>, n: NetKey, t: ConnectionPointId, cross: &[ConnectionPointId], wires_on: &dyn Fn(ConnectionPointId) -> usize) -> bool {
    let conn = doc.connectivity();
    // The other clamp of a terminal, with nothing on it, leads nowhere.
    let leads_on = |y: &ConnectionPointId| {
        let to = conn.net_of(&Node::ConnectionPoint(*y));
        to.is_some_and(|m| m != n && conn.net(m).is_some_and(|net| !net.wires.is_empty()))
    };
    wires_on(t) + cross.iter().map(|y| wires_on(*y)).sum::<usize>() == 1 && !cross.iter().any(leads_on) && supply_can_come_in(doc, t)
}

/// Whether the supply can come in at point `t`, where the drawing goes no further: not at a load, nor at what is fed there.
fn supply_can_come_in(doc: &Paths<'_>, t: ConnectionPointId) -> bool {
    let Some(c) = doc.connection_points().get(&t).and_then(|p| p.device()) else { return true };
    let protects = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::Protection(_)));
    !(protects || load_tree::draws_at(doc, t) || load_tree::is_supplied(doc, t))
}

/// The first net of what is joined, and the net the supply comes in at.
pub type Entry = (NetKey, NetKey);

/// Nets joined above the first protective devices, with the points of each the supply can come in at.
#[derive(Debug, Default)]
struct Group {
    nets: BTreeSet<NetKey>,
    ends: BTreeMap<NetKey, Vec<ConnectionPointId>>,
    /// Those of its nets on a potential that no source walks.
    named: BTreeMap<String, Vec<NetKey>>,
    /// The nets it was told from: its own and those beside them, and those its walks looked at.
    joined_from: BTreeSet<NetKey>,
    walked_from: BTreeSet<NetKey>,
    entries: Vec<Entry>,
}

impl Group {
    fn of(doc: &Paths<'_>, start: NetKey, links: &Links) -> Group {
        let conn = doc.connectivity();
        let mut all = Walk::default();
        load_tree::walk_from(doc, None, &[], &[], [start], &mut all);
        let joined_from = nets_told_from(doc, &all).collect();
        let nets = all.nets;
        let mut ends: BTreeMap<NetKey, Vec<ConnectionPointId>> = BTreeMap::new();
        let mut named: BTreeMap<String, Vec<NetKey>> = BTreeMap::new();
        for n in nets.iter().filter(|n| links.count_on(**n) == 0) {
            let Some(net) = conn.net(*n) else { continue };
            if let Some(name) = wiring::net_potential(doc, net).name {
                let name = doc.settings().wiring.potential(&name).map_or(name, |p| p.name.to_string());
                named.entry(name).or_default().push(*n);
            }
            let mut on: BTreeMap<ConnectionPointId, usize> = BTreeMap::new();
            net.wires.iter().filter_map(|w| doc.wires().get(w)).flat_map(|w| w.ends).for_each(|t| *on.entry(t).or_default() += 1);
            let at = |t: ConnectionPointId| on.get(&t).copied().unwrap_or_default();
            let found: Vec<ConnectionPointId> =
                on.keys().copied().filter(|t| at(*t) == 1 && is_end(doc, *n, *t, &crossed_from(doc, *t), &at)).collect();
            if !found.is_empty() {
                ends.insert(*n, found);
            }
        }
        Group { nets, ends, named, joined_from, ..Group::default() }
    }

    /// Whether the supply comes to it by another device than `c`.
    fn has_its_own(&self, doc: &Document, c: DeviceId) -> bool {
        self.ends.values().flatten().any(|t| doc.connection_points().get(t).and_then(|x| x.device()) != Some(c))
    }
}

/// The nets `walk` came to, and those it would not go on over.
fn nets_told_from<'a>(doc: &'a Paths<'_>, walk: &'a Walk) -> impl Iterator<Item = NetKey> + 'a {
    walk.nets.iter().copied().chain(walk.shut.iter().filter_map(|p| doc.connectivity().net_of_connection_point(*p)))
}

/// Whether the supply side of a source is on net `n`, which no source walks.
fn is_not_fed(doc: &Paths<'_>, links: &Links, n: NetKey) -> bool {
    let feeds_a_source = |t: &ConnectionPointId| {
        let Some(point) = doc.connection_points().get(t) else { return false };
        let Some(c) = point.device() else { return false };
        if let Some(strip) = doc.strip(c) {
            return strip.fuses.get(t).is_some_and(|(_, protected)| !protected);
        }
        match doc.devices().get(&c).map(|d| &d.device_type) {
            Some(DeviceType::PowerSupply(_)) => point.role == Some(PointRole::Supply),
            Some(_) => {
                doc.point_role(*t) == Some(PointRole::Supply)
                    && super::trace::overcurrent(doc, c).is_some()
                    && !load_tree::device_sources(doc, c).is_empty()
            }
            None => false,
        }
    };
    links.count_on(n) == 0 && doc.connectivity().net(n).is_some_and(|net| net.connection_points.iter().any(feeds_a_source)) && !doc.not_walked(n)
}

/// Why the incoming supply does not come in at net `start`, walked by `walk`: something drawn leads to it. Its potential, else
/// the device that leads there.
fn why_not_given(doc: &Document, start: NetKey, walk: &Walk) -> Option<Unreached> {
    let device = walk.led_to.iter().find_map(|t| doc.connection_points().get(t)?.device())?;
    let name = doc.connectivity().net(start).and_then(|net| wiring::net_potential(doc, net).name);
    Some(name.map_or(Unreached::Past(device), |n| Unreached::Potential(doc.settings().wiring.potential(&n).map_or(n, |p| p.name.to_string()))))
}

/// What the incoming supply feeds, by the groups it comes to.
#[derive(Debug, Default)]
pub(super) struct Incoming {
    /// Each by its first net with the supply side of a source.
    groups: BTreeMap<NetKey, Group>,
    /// The group each net that no source walks is of.
    group_of: BTreeMap<NetKey, NetKey>,
    /// The groups told from each net.
    at: BTreeMap<NetKey, BTreeSet<NetKey>>,
    /// The groups on each potential.
    named: BTreeMap<String, BTreeSet<NetKey>>,
    /// The nets that may give current to others by the name of their potential only.
    by_name: BTreeMap<String, BTreeSet<NetKey>>,
}

impl Incoming {
    /// The groups told from any of `nets`.
    fn told_from<'a>(&'a self, nets: impl IntoIterator<Item = &'a NetKey>) -> impl Iterator<Item = NetKey> {
        nets.into_iter().filter_map(|n| self.at.get(n)).flatten().copied()
    }

    /// Bring the walks of `tree` up to date where any of `nets` is another or is walked by other sources, and where one of the
    /// potentials `unfed` came to be given by no one supply, or is no more. The walks that are others, as they were.
    pub(super) fn update(
        &mut self, doc: &Paths<'_>, tree: &mut LoadTree, links: &mut Links, mut nets: BTreeSet<NetKey>, unfed: BTreeSet<String>,
    ) -> BTreeMap<Entry, Option<Walk>> {
        let mut again: BTreeSet<NetKey> = BTreeSet::new();
        // Until no other group has a net of theirs.
        let found = loop {
            let mut left: Vec<NetKey> = self.told_from(&nets).chain(again.iter().copied()).collect();
            again.clear();
            while let Some(g) = left.pop() {
                if let Some(group) = self.groups.get(&g).filter(|_| again.insert(g)) {
                    nets.extend(&group.nets);
                    left.extend(self.told_from(&group.nets));
                }
            }
            let mut found: BTreeMap<NetKey, Group> = BTreeMap::new();
            let mut of: BTreeSet<NetKey> = BTreeSet::new();
            for n in nets.iter().filter(|n| is_not_fed(doc, links, **n)) {
                if !of.contains(n) {
                    let group = Group::of(doc, *n, links);
                    of.extend(group.nets.iter().filter(|m| links.count_on(**m) == 0));
                    found.insert(*n, group);
                }
            }
            let more: BTreeSet<NetKey> = found.values().flat_map(|g| self.told_from(&g.nets)).collect();
            if more.is_subset(&again) {
                break found;
            }
            again.extend(more);
        };
        let mut was: BTreeMap<Entry, Option<Walk>> = BTreeMap::new();
        let mut names = unfed;
        for g in again {
            self.unwalk(g, tree, links, &mut was);
            let Some(group) = self.groups.remove(&g) else { continue };
            group.joined_from.iter().for_each(|n| take(&mut self.at, n, &g));
            for n in &group.nets {
                if self.group_of.get(n) == Some(&g) {
                    self.group_of.remove(n);
                }
            }
            for name in group.named.into_keys() {
                take(&mut self.named, &name, &g);
                names.insert(name);
            }
        }
        let mut to_walk: BTreeSet<NetKey> = found.keys().copied().collect();
        for (g, group) in found {
            group.joined_from.iter().for_each(|n| put(&mut self.at, *n, g));
            for n in group.nets.iter().filter(|n| links.count_on(**n) == 0) {
                self.group_of.entry(*n).or_insert(g);
            }
            for name in group.named.keys() {
                put(&mut self.named, name.clone(), g);
                names.insert(name.clone());
            }
            self.groups.insert(g, group);
        }
        for name in names {
            let now = self.joined_by_name(tree, &name);
            let was = self.by_name.remove(&name).unwrap_or_default();
            to_walk.extend(self.told_from(was.symmetric_difference(&now)));
            if !now.is_empty() {
                self.by_name.insert(name, now);
            }
        }
        for g in to_walk {
            self.unwalk(g, tree, links, &mut was);
            let (mut walks, walked_from) = self.walks(doc, links, g);
            for (start, walk) in &mut walks {
                let points = doc.connectivity().net(*start).into_iter().flat_map(|net| net.connection_points.iter().copied());
                walk.led_to = points.filter(|t| tree.leads_to(doc, *t)).collect();
            }
            for (start, walk) in walks {
                let entry = (g, start);
                if let Some(why) = why_not_given(doc, start, &walk) {
                    tree.not_given.insert(entry, why);
                }
                links.put_incoming(entry, &walk);
                was.entry(entry).or_insert(None);
                tree.incoming.insert(entry, walk);
                if let Some(group) = self.groups.get_mut(&g) {
                    group.entries.push(entry);
                }
            }
            if let Some(group) = self.groups.get_mut(&g) {
                walked_from.iter().filter(|n| !group.joined_from.contains(n)).for_each(|n| put(&mut self.at, *n, g));
                group.walked_from = walked_from;
            }
        }
        was.retain(|e, was| tree.incoming.get(e) != was.as_ref());
        was
    }

    /// Take the walks of group `g` out of `tree`; `was` keeps them.
    fn unwalk(&mut self, g: NetKey, tree: &mut LoadTree, links: &mut Links, was: &mut BTreeMap<Entry, Option<Walk>>) {
        let Some(group) = self.groups.get_mut(&g) else { return };
        for e in std::mem::take(&mut group.entries) {
            tree.not_given.remove(&e);
            if let Some(walk) = tree.incoming.remove(&e) {
                links.take_incoming(e, &walk);
                was.entry(e).or_insert(Some(walk));
            }
        }
        for n in std::mem::take(&mut group.walked_from) {
            if !group.joined_from.contains(&n) {
                take(&mut self.at, &n, &g);
            }
        }
    }

    /// The walks of group `g`, each from a net the supply can come in at, and the nets they were told from.
    fn walks(&self, doc: &Paths<'_>, links: &Links, g: NetKey) -> (Vec<(NetKey, Walk)>, BTreeSet<NetKey>) {
        let (mut out, mut told_from) = (Vec::new(), BTreeSet::new());
        let Some(group) = self.groups.get(&g) else { return (out, told_from) };
        let mut leads_on: BTreeMap<(DeviceId, NetKey), bool> = BTreeMap::new();
        let mut starts: Vec<(NetKey, &[ConnectionPointId])> = group.ends.iter().map(|(n, at)| (*n, at.as_slice())).collect();
        if starts.is_empty() {
            starts = group.nets.iter().filter(|n| links.count_on(**n) == 0).map(|n| (*n, [].as_slice())).collect();
        }
        let more = starts.len() > MOST_STARTS;
        for (n, outs) in starts.into_iter().take(MOST_STARTS) {
            let mut walk = Walk::default();
            load_tree::walk_from(doc, None, outs, &[], [n], &mut walk);
            told_from.extend(nets_told_from(doc, &walk));
            walk.elsewhere = walk.nets.iter().filter(|n| self.is_joined(**n)).copied().collect();
            if more {
                walk.left_out = walk.nets.clone();
            }
            // Of several ends on one net all but one lead on from it.
            let others = outs.iter().filter(|_| outs.len() > 1).map(|p| (*p, n));
            for (p, at) in walk.ends.iter().map(|(p, at)| (*p, *at)).chain(others).collect::<Vec<_>>() {
                let Some(c) = doc.connection_points().get(&p).and_then(|x| x.device()) else { continue };
                let mut past = |m: NetKey| {
                    told_from.insert(m);
                    if walk.nets.contains(&m) || links.count_on(m) > 0 || doc.not_walked(m) {
                        return false;
                    }
                    // What the supply comes to by itself is not fed through this device.
                    match self.group_of.get(&m) {
                        Some(j) => *j != g && !self.groups.get(j).is_some_and(|g| g.has_its_own(doc, c)),
                        None => *leads_on.entry((c, m)).or_insert_with(|| {
                            let mut past = Walk::default();
                            load_tree::walk_from(doc, None, &[], &[], [m], &mut past);
                            told_from.extend(nets_told_from(doc, &past));
                            past.bounded || !past.loads.is_empty() || !past.branches.is_empty()
                        }),
                    }
                };
                let nets = load_tree::may_lead_to(doc, p).into_iter().filter_map(|x| doc.connectivity().net_of(&Node::ConnectionPoint(x)));
                if load_tree::lacks_supply_side(doc, c) || nets.collect::<BTreeSet<_>>().into_iter().any(&mut past) {
                    walk.left_out.insert(at);
                    walk.at.entry(at).or_default().push((p, load_tree::To::LeftOut));
                }
            }
            out.push((n, walk));
        }
        (out, told_from)
    }

    /// Whether net `n` may give current to others by the name of its potential only.
    fn is_joined(&self, n: NetKey) -> bool {
        self.told_from([&n]).filter_map(|g| self.groups.get(&g)).any(|g| {
            let mut on = g.named.iter().filter(|(_, nets)| nets.contains(&n));
            on.any(|(name, _)| self.by_name.get(name).is_some_and(|nets| nets.contains(&n)))
        })
    }

    /// The nets on potential `name` that may give current to others by its name only: to another group, or to loads no source
    /// feeds. A group the supply is not drawn to gives none while another has it.
    fn joined_by_name(&self, tree: &LoadTree, name: &str) -> BTreeSet<NetKey> {
        let on = self.named.get(name);
        if on.map_or(0, BTreeSet::len) < 2 && !tree.unfed.contains_key(name) {
            return BTreeSet::new();
        }
        let groups: Vec<&Group> = on.into_iter().flatten().filter_map(|g| self.groups.get(g)).collect();
        let any = groups.iter().any(|g| !g.ends.is_empty());
        let giving = groups.iter().filter(|g| !any || !g.ends.is_empty());
        giving.filter_map(|g| g.named.get(name)).flatten().copied().collect()
    }
}
