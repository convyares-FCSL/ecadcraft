//! The load tree's view (`PowerView`): the kept [`LoadTree`], built with the Checks list (whose Power
//! and Heat rows read it) and then kept from each commit's effects.
//!
//! # Update map
//! Kept per source: its walk from its outputs, and the connection points of the nets it walked, and of the net it is fed on
//! where it came back to it, with what it came to past that.
//! Before the commit, on the state before, and after it, on the state after, each effect notes what
//! it reaches ([`PowerScope`]):
//!
//! | Effect | What the tree does |
//! | --- | --- |
//! | A wire made, removed, re-ended or given another potential; a route; a connection point made, removed or given another role; a continuation; a jumper bar; the wires a cable has cores on | Re-walk the sources that walked a net of a touched point, and the sources of the devices owning a touched point |
//! | A device made or removed; its type, protection kind, operator, a sensor's output, PLC node, a slot's channels or part, connector or strip, or whether it has a current drawn typed, changed; its definition switched; one of its symbols drawn, removed, drawing other points or given another definition | Its sources found again and walked, and the sources that walked its points re-walked |
//! | A symbol definition changed; the potentials table, a potential's fed by too; a wire type | The whole tree again |
//! | A device's datasheet values, rating or location; an enclosure; a `heattransfer` entry; `power.groups`; a registry key | Nothing: the currents alone, as below |
//! | Anything else | Nothing |
//!
//! The potentials attached through, the loads nothing reaches and what the incoming supply feeds are then worked out again for
//! the nets and the devices touched, and for what the sources walked again came to or no longer do ([`attached`]).
//!
//! The currents ([`PowerView::loads`]) and the sums they come from are worked out again after it, for what the commit reaches:
//!
//! | Change | Worked out again |
//! | --- | --- |
//! | A device's values; a device with nothing on its points made, changed or taken away | What the device draws, the sources that feed it with all that feeds them, and the nets of those ([`Reach`]) |
//! | A net with a wire, a line, a name or another device's point on it: what is drawn, joined, split, given another role or type there | The same, of the sources walked again or with another walk, what they feed now or no longer do, and what traces its potential through a net that has none or another ([`PowerView::reach_of`]) |
//! | The same, of a device that feeds and draws nothing; a device's texts | Nothing |
//! | A device's values, what feeds it, or where it is | The temperature inside its enclosure, and the one it left |
//! | An enclosure, a location, a location box | The temperatures of every enclosure |
//! | A setting, a standard, a style, a property of anything but a device; a definition changed; while sources feed each other | All of them |
//!
//! Nothing here goes through all the sources, nets, devices, wires, returns or enclosures for a change of a device or a wire:
//! what is on a net, feeds a device or is above a source is looked up ([`Links`]). A net, a potential's nets no walk reached
//! or an area of returns that is touched is read whole, however large it is. The kept maps are changed in place, and
//! what differs after it is noted for the stages that read them ([`PowerView::changed`], [`PowerView::reached_rows`]).
//!
//! The outcome is empty: the rating results and the Checks list, the next stages, read the
//! tree and the currents. Until first show the view is not kept and notes
//! nothing.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::paths::Paths;
use ecad_model::document::effect::Effect;
use ecad_model::objects::devices::{Operator, PowerSupply, ProtectionKind};
use ecad_model::{
    Cable, ConnectionPointId, CoreId, CorePosition, Device, DeviceId, DeviceType, Document, EnclosureId, NetKey, Node, ObjectRef, PotentialId,
    Subject, WireId,
};

use super::attached;
use super::budget::{self, Budget, Options};
use super::links::Links;
use super::load::{Changed, NetLoads, Reach, Shared, Sums};
use super::load_tree::{self, LoadTree, SourceKey, SourceType, Walk};
use super::power_checks::{self, Rows, Tallies};
use super::returns::{starts, under};
use crate::panel::heat::Temperatures;

/// The kept load tree.
#[derive(Debug, Default)]
pub struct PowerView {
    kept: attached::Kept,
    /// The current through each net, for wire and cable ratings, and the returns: worked out again when a commit reaches a net
    /// a source or a load is on, one on the way back, or a value the sums read.
    loads: Arc<NetLoads>,
    /// What they are worked out from.
    sums: Sums,
    /// The temperature inside each enclosure.
    heat: Temperatures,
    /// Sources walked again by the last update.
    rewalked: usize,
    /// What the last update made another of the currents, and the Power and Heat rows it reached.
    changed: Changed,
    rows: power_checks::Reached,
    /// The enclosures a device the last update reached is in, or was in.
    housing: Housing,
    tallies: Tallies,
    redrawn: Redrawn,
}

/// Which enclosures have a device that came, went, moved or changed.
#[derive(Debug, Default)]
pub(crate) struct Housing {
    /// Any of them may.
    pub(crate) all: bool,
    pub(crate) of: BTreeSet<EnclosureId>,
}

/// The devices whose current each of the last updates changed, for a list that copied what they draw.
#[derive(Debug, Default)]
struct Redrawn {
    /// The number of what is drawn now: no two are the same, of whatever project.
    now: u64,
    /// The updates before it, each with the number it changed.
    last: VecDeque<(u64, BTreeSet<DeviceId>)>,
}

impl Redrawn {
    /// How many updates are kept: a list that is further behind is read whole.
    const KEPT: usize = 32;

    fn next() -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        NEXT.fetch_add(1, Ordering::Relaxed)
    }

    fn push(&mut self, devices: &BTreeSet<DeviceId>) {
        if !devices.is_empty() {
            self.last.push_back((self.now, devices.clone()));
            self.now = Redrawn::next();
            if self.last.len() > Redrawn::KEPT {
                self.last.pop_front();
            }
        }
    }
}

impl PowerView {
    /// The whole tree, from scratch (first show).
    pub fn build(doc: &Document) -> Self {
        let kept = attached::Kept::of(&Paths::new(doc));
        let rewalked = kept.tree.sources.len();
        let (loads, sums) = NetLoads::with_sums(doc, &kept.tree, &kept.links);
        let heat = Temperatures::of(doc, &sums.budget);
        let tallies = Tallies::of(&sums.budget, &kept.links);
        let redrawn = Redrawn { now: Redrawn::next(), ..Redrawn::default() };
        PowerView { kept, loads: Arc::new(loads), sums, heat, rewalked, tallies, redrawn, ..PowerView::default() }
    }

    /// The whole tree again, in the place of this one.
    pub(crate) fn build_again(&mut self, doc: &Document) {
        let was = std::mem::take(self);
        *self = PowerView { redrawn: was.redrawn, ..PowerView::build(doc) };
        self.all_changed(doc, &was.loads);
    }

    /// Every current of the kept tree, every temperature and every row.
    fn work_out_all(&mut self, doc: &Document) {
        let (loads, sums) = NetLoads::with_sums(doc, &self.kept.tree, &self.kept.links);
        self.sums = sums;
        self.heat = Temperatures::of(doc, &self.sums.budget);
        self.tallies = Tallies::of(&self.sums.budget, &self.kept.links);
        let was = std::mem::replace(&mut self.loads, Arc::new(loads));
        self.all_changed(doc, &was);
    }

    /// All was worked out again: what is other than `was`.
    fn all_changed(&mut self, doc: &Document, was: &NetLoads) {
        self.changed.extend(Changed::between(doc, &self.loads, was));
        self.redrawn.push(&self.changed.drawn);
        self.rows.all = true;
    }

    /// Every source's sums derated, and the enclosures' heat budgets ([`budget::derated`]).
    pub fn derated(&self, doc: &Document, opts: Options) -> (Budget, Vec<crate::panel::heat::EnclosureBudget>) {
        if opts == Options::of(doc) { budget::derated_from(doc, self.sums.budget.clone()) } else { budget::derated(doc, self.tree(), opts) }
    }

    /// What the Power and Heat rows are made from.
    pub(crate) fn rows(&self) -> Rows<'_> {
        Rows { tree: &self.kept.tree, links: &self.kept.links, sums: &self.sums.budget, heat: &self.heat, tallies: &self.tallies }
    }

    /// The devices in enclosure `e`, kept for its heat; none for one with no device.
    pub(crate) fn devices_in(&self, e: EnclosureId) -> Option<&BTreeSet<DeviceId>> {
        self.heat.devices_in(e)
    }

    /// The enclosures the last update reached a device of.
    pub(crate) fn housing(&self) -> &Housing {
        &self.housing
    }

    /// The Power and Heat rows the last update reached.
    pub(crate) fn reached_rows(&self) -> &power_checks::Reached {
        &self.rows
    }

    /// What the last update made another of the currents.
    pub(super) fn changed(&self) -> &Changed {
        &self.changed
    }

    /// The number of what the devices draw now, for [`PowerView::redrawn_since`].
    pub fn drawn_now(&self) -> u64 {
        self.redrawn.now
    }

    /// The devices that draw another current than at number `seen` ([`PowerView::drawn_now`]); none when that is not known,
    /// and every device is to be read.
    pub fn redrawn_since(&self, seen: u64) -> Option<BTreeSet<DeviceId>> {
        if seen == self.redrawn.now {
            return Some(BTreeSet::new());
        }
        let from = self.redrawn.last.iter().position(|(n, _)| *n == seen)?;
        Some(self.redrawn.last.iter().skip(from).flat_map(|(_, devices)| devices).copied().collect())
    }

    /// The current through each net from the kept tree.
    pub fn loads(&self) -> &Arc<NetLoads> {
        &self.loads
    }

    /// The kept tree.
    pub fn tree(&self) -> &LoadTree {
        &self.kept.tree
    }

    /// What the kept tree says of each net, device and source.
    pub(super) fn links(&self) -> &Links {
        &self.kept.links
    }

    /// How many sources the last update walked again (every one after a whole rebuild).
    pub fn rewalked(&self) -> usize {
        self.rewalked
    }

    /// Walk again what `scope` reaches on `doc`, and work out the currents.
    pub(crate) fn update(&mut self, doc: &Document, mut scope: PowerScope) {
        // A sub-part is where its device is.
        let moved: Vec<DeviceId> = scope.at.iter().flat_map(|c| doc.all_sub_parts_of(*c)).collect();
        scope.at.extend(moved);
        // With the whole tree walked again not every device that changed is named, and with the enclosures or the locations others
        // any device may be somewhere else.
        let (at, all) = (scope.at.clone(), scope.all || scope.heat);
        let was: BTreeSet<EnclosureId> = at.iter().filter_map(|c| self.heat.enclosure_of(*c)).collect();
        self.follow(doc, scope);
        self.housing = Housing { all, of: at.iter().filter_map(|c| self.heat.enclosure_of(*c)).chain(was).collect() };
    }

    fn follow(&mut self, doc: &Document, scope: PowerScope) {
        self.changed = Changed::default();
        self.rows = power_checks::Reached::default();
        if scope.all || scope.through {
            self.build_again(doc);
            return;
        }
        let paths = &Paths::new(doc);
        let conn = doc.connectivity();
        let on_net = |t: &ConnectionPointId| {
            self.kept.has(*t)
                || self.loads.returns().has(*t)
                || conn.net_of_connection_point(*t).is_some_and(|n| self.kept.links.incoming_on(n).next().is_some())
                // A load on no source draws by what its own net carries.
                || doc.connection_points().get(t).and_then(|x| x.device()).is_some_and(|c| budget::draws(doc, c))
        };
        let on_net = scope.points.keys().any(on_net);
        let mut touched = attached::Touched {
            nets: scope.nets.clone(),
            points: scope.points.keys().copied().collect(),
            owners: scope.owners.clone(),
            devices: scope.devices.clone(),
        };
        touched.nets.extend(scope.points.keys().filter_map(|t| conn.net_of_connection_point(*t)));
        let changes = self.kept.update(paths, &touched);
        self.rewalked = changes.walked.len();
        if scope.values || !self.sums.budget.loops.is_empty() {
            self.work_out_all(doc);
            return;
        }
        self.rows.devices = changes.told.iter().chain(&scope.changed).chain(&scope.at).chain(&scope.owners).chain(&scope.devices).copied().collect();
        let reach = self.reach_of(paths, &scope, &touched.nets, &changes);
        let reached = on_net
            || touched.nets.iter().any(|n| starts(paths, *n))
            || !(reach.sources.is_empty() && changes.incoming.is_empty())
            || reach.devices.iter().any(|c| self.loads.has_drawn(*c) || budget::draws(doc, *c));
        let devices: BTreeSet<DeviceId> = reach.devices.iter().copied().chain(reach.sources.iter().map(|k| k.device)).collect();
        if reached && !self.follow_currents(doc, &reach, &devices) {
            self.work_out_all(doc);
            return;
        }
        if scope.heat {
            self.heat = Temperatures::of(doc, &self.sums.budget);
            self.rows.all = true;
        } else {
            let heat = self.heat.follow(doc, &self.sums.budget, &scope.at, &devices);
            self.rows.devices.extend(heat.other.iter().flat_map(|e| self.heat.derated_in(doc, *e)));
            self.rows.enclosures = heat.read;
        }
        if self.heat.inside != *self.loads.inside() {
            self.changed.inside = true;
            match Arc::try_unwrap(std::mem::take(&mut self.loads)) {
                Ok(loads) => self.loads = Arc::new(loads.with_temperatures(self.heat.inside.clone())),
                Err(shared) => {
                    self.loads = shared;
                    self.work_out_all(doc);
                }
            }
        }
    }

    /// The currents of what `reach` names again, in place, `devices` being its devices and those of its sources. Not done when
    /// all are to be worked out: sources feed each other now, and which of them is worked out first says what is left out; or
    /// something else still reads the currents as they were.
    fn follow_currents(&mut self, doc: &Document, reach: &Reach, devices: &BTreeSet<DeviceId>) -> bool {
        let loads = match Arc::try_unwrap(std::mem::take(&mut self.loads)) {
            Ok(loads) => loads,
            Err(shared) => {
                self.loads = shared;
                return false;
            }
        };
        let (loads, changed) = loads.follow(doc, &self.kept.tree, &self.kept.links, &mut self.sums, reach);
        self.loads = Arc::new(loads);
        self.changed = changed;
        if !self.sums.budget.loops.is_empty() {
            return false;
        }
        self.redrawn.push(&self.changed.drawn);
        let had_rated = self.tallies.has_rated();
        self.tallies.follow(&self.sums.budget, &self.kept.links, &reach.sources, devices.iter().copied());
        self.rows.all = had_rated != self.tallies.has_rated();
        self.rows.devices.extend(devices);
        true
    }

    /// What `scope`, with the tree changed by it, reaches of the currents: the sources that are another walk now or were
    /// walked again, the loads and sources they reached or no longer do, and the devices that trace the potential they are on
    /// through a net that is on another now.
    fn reach_of(&mut self, doc: &Paths<'_>, scope: &PowerScope, nets: &BTreeSet<NetKey>, changes: &attached::Changes) -> Reach {
        let (tree, links) = (&self.kept.tree, &self.kept.links);
        let mut reach = Reach {
            devices: scope.devices.union(&scope.changed).copied().collect(),
            sources: changes.walked.clone(),
            nets: nets.clone(),
            wires: scope.wires.clone(),
            ..Reach::default()
        };
        // The nets a source or the incoming supply came to, or came to before, and the other does not.
        let mut moved: BTreeSet<NetKey> = BTreeSet::new();
        // The sources and the loads that others feed now.
        let mut fed_by_others: BTreeSet<SourceKey> = BTreeSet::new();
        let mut loads: BTreeSet<DeviceId> = BTreeSet::new();
        let none = (SourceType::PowerSupply, Walk::default());
        for key in changes.sources.keys().chain(&changes.walked) {
            let now = tree.sources.get(key);
            let was = changes.sources.get(key).map_or(now, |was| was.as_ref());
            reach.sources.insert(key.clone());
            if was.map(|(ty, _)| ty) != now.map(|(ty, _)| ty) {
                fed_by_others.insert(key.clone());
            }
            let (before, after) = (&was.unwrap_or(&none).1, &now.unwrap_or(&none).1);
            moved.extend(before.nets.symmetric_difference(&after.nets));
            if before.bounded != after.bounded {
                moved.extend(before.nets.union(&after.nets));
            }
            reach.nets.extend(before.nets.union(&after.nets));
            let others = different(&before.loads, &after.loads);
            loads.extend(&others);
            reach.devices.extend(others);
            reach.devices.extend(different(&before.through, &after.through));
            for k in different(&before.branch_nets, &after.branch_nets) {
                reach.devices.insert(k.device);
                fed_by_others.insert(k);
            }
            let ends = different(&before.ends, &after.ends);
            reach.back.devices.extend(ends.into_iter().filter_map(|t| doc.connection_points().get(&t)?.device()));
        }
        let none = Walk::default();
        for (e, was) in &changes.incoming {
            let (before, after) = (was.as_ref().unwrap_or(&none), tree.incoming.get(e).unwrap_or(&none));
            moved.extend(before.nets.union(&after.nets));
            let others = different(&before.loads, &after.loads);
            loads.extend(&others);
            reach.devices.extend(others);
            for k in different(&before.branch_nets, &after.branch_nets) {
                reach.devices.insert(k.device);
                fed_by_others.insert(k);
            }
        }
        reach.sources.extend(fed_by_others.iter().cloned());
        reach.nets.extend(&moved);
        for n in &moved {
            reach.sources.extend(links.on(*n).cloned());
        }
        for e in reach.nets.iter().flat_map(|n| links.incoming_on(*n)).collect::<BTreeSet<_>>() {
            reach.nets.extend(tree.incoming.get(&e).into_iter().flat_map(|w| &w.nets));
        }
        // All that is past a source is fed by what feeds it.
        for k in under(tree, &fed_by_others) {
            reach.back.devices.insert(k.device);
            loads.insert(k.device);
            loads.extend(tree.sources.get(k).into_iter().flat_map(|(_, w)| w.loads.keys().copied()));
            let supplies = tree.sources.get(k).into_iter().flat_map(|(_, w)| &w.branches);
            loads.extend(supplies.filter(|b| !tree.sources.get(*b).is_some_and(|(ty, _)| ty.passes_through())).map(|b| b.device));
        }
        // Those past which a load came to be shared, or is shared no more.
        let feeding = loads.iter().flat_map(|d| links.feeding(*d)).cloned().chain(reach.sources.iter().cloned());
        let mut shared = Shared::new(tree, links);
        for k in links.above(feeding) {
            if shared.is_above(&k) != self.sums.side_by_side.contains(&k) {
                if !self.sums.side_by_side.remove(&k) {
                    self.sums.side_by_side.insert(k.clone());
                }
                reach.sources.insert(k);
            }
        }
        let (traced, near) = traced_through(doc, scope);
        for c in &traced {
            if budget::draws(doc, *c) {
                reach.devices.insert(*c);
            }
            let own = self.kept.keys_of(*c);
            reach.near.extend(own.iter().filter_map(|k| tree.sources.get(k)).flat_map(|(_, w)| &w.nets));
            reach.sources.extend(own);
        }
        reach.near.extend(near);
        self.find_fed(&mut reach);
        reach.back.nets.extend(nets);
        reach.back.devices.extend(traced);
        reach.back.devices.extend(reach.devices.iter().copied().chain(reach.sources.iter().map(|k| k.device)));
        reach
    }

    /// Add to `reach` the sources that feed its devices, all that feeds a source of it, and the nets of them all.
    fn find_fed(&self, reach: &mut Reach) {
        let (tree, links) = (&self.kept.tree, &self.kept.links);
        let own = reach.devices.iter().flat_map(|c| self.kept.keys_of(*c));
        let feeding = reach.devices.iter().flat_map(|c| links.feeding(*c)).cloned();
        let from: Vec<SourceKey> = own.chain(feeding).chain(reach.sources.iter().cloned()).collect();
        reach.sources = links.above(from);
        reach.nets.extend(reach.sources.iter().filter_map(|k| tree.sources.get(k)).flat_map(|(_, walk)| &walk.nets));
        let devices = reach.devices.iter().copied().chain(reach.sources.iter().map(|k| k.device));
        let above: BTreeSet<_> = devices.flat_map(|d| links.incoming_feeding(d)).collect();
        reach.nets.extend(above.iter().filter_map(|e| tree.incoming.get(e)).flat_map(|w| &w.nets));
    }

    /// Verify mode: how the kept tree differs from one worked out from scratch, if it does.
    pub(crate) fn verify(&self, doc: &Document) -> Option<String> {
        let fresh = attached::Kept::of(&Paths::new(doc));
        if fresh.tree != self.kept.tree {
            return Some("the kept load tree differs from one traced from scratch".to_string());
        }
        if fresh.links != self.kept.links || Links::of(&fresh.tree) != fresh.links {
            return Some("the kept index of the load tree differs from one made from scratch".to_string());
        }
        let (loads, sums) = NetLoads::with_sums(doc, &fresh.tree, &fresh.links);
        if loads != *self.loads {
            return Some("the kept currents from Power differ from ones worked out from scratch".to_string());
        }
        if Tallies::of(&sums.budget, &fresh.links) != self.tallies {
            return Some("the kept counts of Power's rows differ from ones made from scratch".to_string());
        }
        if Temperatures::of(doc, &sums.budget) != self.heat {
            return Some("the kept devices of the enclosures differ from ones found from scratch".to_string());
        }
        (!sums.same(&self.sums)).then(|| "the kept sums of Power differ from ones worked out from scratch".to_string())
    }
}

/// The keys of which `a` and `b` have something different.
pub(super) fn different<K: Ord + Clone, V: PartialEq>(a: &BTreeMap<K, V>, b: &BTreeMap<K, V>) -> BTreeSet<K> {
    let not_in = |b: &BTreeMap<K, V>, (k, v): &(&K, &V)| b.get(*k) != Some(*v);
    let (of_a, of_b) = (a.iter().filter(|e| not_in(b, e)), b.iter().filter(|e| not_in(a, e)));
    of_a.chain(of_b).map(|(k, _)| k.clone()).collect()
}

/// The devices that find the potential they are on by a way through a net of `scope` that is on no potential, or on another
/// than it was, with the nets on the way. Such a way ends at the first net with a potential, so no device past one is among them.
fn traced_through(doc: &Paths<'_>, scope: &PowerScope) -> (BTreeSet<DeviceId>, BTreeSet<NetKey>) {
    let conn = doc.connectivity();
    let on = |t: ConnectionPointId| conn.net_of_connection_point(t).and_then(|n| potentials_on(doc, n));
    let is_other = |(t, was): &(&ConnectionPointId, &Seen)| match was {
        Seen::On(was) => was.is_none() || on(**t) != *was,
        Seen::Several => true,
    };
    let mut left: Vec<ConnectionPointId> = scope.points.iter().filter(is_other).map(|(t, _)| *t).collect();
    let (mut seen, mut nets): (BTreeSet<ConnectionPointId>, BTreeSet<NetKey>) = (left.iter().copied().collect(), BTreeSet::new());
    let mut out = BTreeSet::new();
    while let Some(t) = left.pop() {
        let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) else { continue };
        out.insert(c);
        for x in load_tree::may_be_past(doc, c, t) {
            let Some(n) = conn.net_of_connection_point(x).filter(|n| nets.insert(*n)) else { continue };
            // What is on a potential of its own is not found by a way through here.
            if potentials_on(doc, n).is_none() {
                left.extend(conn.net(n).into_iter().flat_map(|net| &net.connection_points).copied().filter(|p| seen.insert(*p)));
            }
        }
    }
    (out, nets)
}

/// The potential net `n` is on, with all that its wires carry; none when it is on none.
fn potentials_on(doc: &Document, n: NetKey) -> Option<Potentials> {
    let net = doc.connectivity().net(n)?;
    let name = ecad_model::connectivity::wiring::net_potential(doc, net).name?;
    Some(Arc::new((name, net.potentials.keys().copied().collect())))
}

/// The potential of a net by name, and every one its wires carry.
type Potentials = Arc<(String, Vec<PotentialId>)>;

/// What the net of a touched point was on each time it was looked at.
#[derive(Debug, Clone, PartialEq)]
enum Seen {
    On(Option<Potentials>),
    /// Not the same each time, or not known of the state before.
    Several,
}

/// What a device's walk depends on: everything else on it changes only the sums.
#[derive(PartialEq)]
struct Shape<'a> {
    kind: std::mem::Discriminant<DeviceType>,
    protection: Option<(ProtectionKind, bool)>,
    operator: Option<std::mem::Discriminant<Operator>>,
    node: Option<DeviceId>,
    /// Whether a PLC slot feeds its backplane, and whether its power is typed.
    slot: Option<(bool, bool)>,
    mating: Option<bool>,
    strip: Option<&'a ecad_model::objects::devices::TerminalStrip>,
    supply: Option<std::mem::Discriminant<PowerSupply>>,
    current_drawn: bool,
    /// A contact that draws a current is a load.
    no_load_current: bool,
}

fn shape(d: &Device) -> Shape<'_> {
    use crate::devices::traits::Protects;
    let t = &d.device_type;
    Shape {
        kind: std::mem::discriminant(t),
        protection: if let DeviceType::Protection(p) = t { Some((p.kind(), p.overcurrent())) } else { None },
        operator: if let DeviceType::Switching(s) = t { Some(std::mem::discriminant(&s.operator)) } else { None },
        node: if let DeviceType::PlcSlot(m) = t { m.node } else { None },
        slot: if let DeviceType::PlcSlot(m) = t { Some((m.feeds_backplane(), m.power.is_some())) } else { None },
        mating: t.as_connector().map(|x| x.mating),
        strip: if let DeviceType::TerminalStrip(x) = t { Some(x) } else { None },
        supply: if let DeviceType::PowerSupply(p) = t { Some(std::mem::discriminant(p)) } else { None },
        current_drawn: d.datasheet.power.usable().current_drawn.is_some(),
        no_load_current: matches!(t, DeviceType::Sensor(s) if s.no_load_current.is_some()),
    }
}

/// Whether `a` and `b` are the same but for figures no walk goes by, beside [`Shape`]: ratings, the datasheet, names, texts, the place.
fn only_figures_differ(a: &Device, b: &Device) -> bool {
    let bare = |d: &Device| match &d.device_type {
        DeviceType::PlcSlot(m) => DeviceType::PlcSlot(ecad_model::objects::plc::PlcSlot {
            supply: None,
            power: None,
            backplane_capacity: None,
            backplane_current_drawn: None,
            ..m.clone()
        }),
        t => t.unrated(),
    };
    // A slot's terminals are its part's.
    let part = |d: &Device| matches!(d.device_type, DeviceType::PlcSlot(_)).then(|| d.main.clone());
    bare(a) == bare(b) && part(a) == part(b)
}

/// What a commit reaches of the tree: noted on both states.
#[derive(Debug, Clone, Default)]
pub struct PowerScope {
    /// Connection points of the nets touched, with what those are on.
    points: BTreeMap<ConnectionPointId, Seen>,
    /// The nets touched, by the keys they had.
    nets: BTreeSet<NetKey>,
    /// Devices owning a point touched directly: their sources walk again.
    owners: BTreeSet<DeviceId>,
    /// Devices whose sources are found again.
    devices: BTreeSet<DeviceId>,
    /// The potentials attached through again.
    through: bool,
    /// The whole tree again.
    all: bool,
    /// A value the sums read may be another: a potential's, the project's.
    values: bool,
    /// Devices with other values, or made or taken away.
    changed: BTreeSet<DeviceId>,
    /// The wires drawn, taken away or changed, or put in a cable or taken out of it.
    wires: BTreeSet<WireId>,
    /// The state looked at is the one after the commit.
    after: bool,
    /// The devices that come, go or may be somewhere else.
    at: BTreeSet<DeviceId>,
    /// What Heat reads beside may be another: an enclosure, the locations or a location box.
    heat: bool,
}

impl PowerScope {
    /// Add what `other`, a later change, reaches.
    pub(crate) fn extend(&mut self, other: PowerScope) {
        for (t, on) in other.points {
            self.see(t, on);
        }
        self.nets.extend(other.nets);
        self.owners.extend(other.owners);
        self.devices.extend(other.devices);
        self.through |= other.through;
        self.all |= other.all;
        self.values |= other.values;
        self.changed.extend(other.changed);
        self.wires.extend(other.wires);
        self.at.extend(other.at);
        self.heat |= other.heat;
    }

    /// The net of point `t` is `on` this.
    fn see(&mut self, t: ConnectionPointId, on: Seen) {
        match self.points.entry(t) {
            Entry::Vacant(e) => {
                e.insert(on);
            }
            Entry::Occupied(mut e) => {
                if *e.get() != on {
                    e.insert(Seen::Several);
                }
            }
        }
    }

    /// Device `c` has other values, or comes or goes; a PLC slot is part of what its node's backplane gives.
    fn change(&mut self, c: DeviceId, d: &Device) {
        self.changed.insert(c);
        if let DeviceType::PlcSlot(m) = &d.device_type {
            self.changed.extend(m.node);
        }
    }

    /// Every point of the net of `node` in `doc`.
    fn net(&mut self, doc: &Document, node: Node) {
        let conn = doc.connectivity();
        if let Some((n, net)) = conn.net_of(&node).and_then(|n| Some((n, conn.net(n)?)))
            && (self.nets.insert(n) || self.after)
        {
            let on = potentials_on(doc, n);
            for t in &net.connection_points {
                // One that was not looked at before the commit was on something that is not known here.
                let unknown = self.after && !self.points.contains_key(t);
                self.see(*t, if unknown { Seen::Several } else { Seen::On(on.clone()) });
            }
        }
    }

    /// Point `t` touched directly: its net, and its device's sources.
    fn point(&mut self, doc: &Document, t: ConnectionPointId) {
        self.net(doc, Node::ConnectionPoint(t));
        if let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) {
            self.owners.insert(c);
        }
    }

    /// Device `c` changed in what its walk depends on.
    fn device(&mut self, doc: &Document, c: DeviceId) {
        self.devices.insert(c);
        for (t, _) in doc.connection_points_of(c) {
            self.net(doc, Node::ConnectionPoint(t));
        }
        // A PLC slot is a load of its node's backplane.
        if let Some(DeviceType::PlcSlot(m)) = doc.devices().get(&c).map(|d| &d.device_type)
            && let Some(node) = m.node
        {
            self.devices.insert(node);
        }
    }

    /// Add what one effect reaches, looked up in `doc` (call once on the state before, once on the state `after`).
    pub fn note(&mut self, doc: &Document, effect: &Effect<'_>, after: bool) {
        self.after = after;
        // What wire a potential takes is no part of what a source gives or a load draws.
        if self.all || matches!(effect, Effect::Settings { before, after } if before.rewired(after).is_some()) {
            return;
        }
        self.values |= matches!(
            effect,
            Effect::Definition { before: Some(_), after: Some(_), .. }
                | Effect::Style { .. }
                | Effect::Settings { .. }
                | Effect::Standard { .. }
                | Effect::Project { .. }
                | Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard | ObjectRef::Wire(_) | ObjectRef::Cable(_), .. }
        );
        self.heat |= matches!(effect, Effect::Enclosure { .. } | Effect::Designation { .. })
            || matches!(effect, Effect::Aid { before, after, .. } if before.iter().chain(after.iter()).any(|a| a.as_box().is_some()));
        match effect {
            // Its number, size or colours: no net changes.
            Effect::Wire { id, before: Some(b), after: Some(a) } if b.ends == a.ends && b.potential == a.potential && b.wire_type == a.wire_type => {
                self.wires.insert(*id);
            }
            Effect::Wire { id, before, after } => {
                self.wires.insert(*id);
                self.net(doc, Node::Wire(*id));
                for t in before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()) {
                    self.point(doc, *t);
                }
            }
            Effect::Prop { object: ObjectRef::Wire(c), .. } => {
                self.wires.insert(*c);
                self.net(doc, Node::Wire(*c));
            }
            Effect::Route { id, before, after } => {
                self.net(doc, Node::Route(*id));
                for t in before.iter().chain(after.iter()).flat_map(|r| crate::checks::cables::route_points(doc, r)) {
                    self.point(doc, t);
                }
            }
            Effect::ConnectionPoint { id, before, after } => {
                self.point(doc, *id);
                for c in before.iter().chain(after.iter()).filter_map(|t| t.device()) {
                    self.device(doc, c);
                }
            }
            Effect::DeviceDefinition { id, .. } => {
                self.changed.insert(*id);
                self.device(doc, *id);
            }
            Effect::Prop { object: ObjectRef::Device(c), .. } => {
                self.changed.insert(*c);
                self.at.insert(*c);
            }
            // A slot's part says what its terminals are.
            Effect::Device { id, before: Some(b), after: Some(a) } if b.only_text_differs(a) && !matches!(a.device_type, DeviceType::PlcSlot(_)) => {
                self.at.insert(*id);
            }
            Effect::Device { id, before: Some(b), after: Some(a) } => {
                self.at.insert(*id);
                self.change(*id, b);
                self.change(*id, a);
                if shape(b) != shape(a) || !only_figures_differ(b, a) {
                    self.device(doc, *id);
                    if let DeviceType::PlcSlot(m) = &b.device_type
                        && let Some(node) = m.node
                    {
                        self.devices.insert(node);
                    }
                }
            }
            Effect::Device { id, before, after } => {
                self.at.insert(*id);
                before.iter().chain(after.iter()).for_each(|d| self.change(*id, d));
                self.device(doc, *id);
            }
            Effect::Rep { before, after, .. } => {
                let same = matches!((before, after), (Some(b), Some(a))
                    if b.subject == a.subject && b.role == a.role && b.connection_points.keys().eq(a.connection_points.keys()));
                for r in before.iter().chain(after.iter()) {
                    match r.subject {
                        Subject::Device(c) => {
                            self.at.insert(c);
                            if !same {
                                self.device(doc, c);
                            }
                        }
                        Subject::Wire(_) | Subject::Route(_) | Subject::Cable(_) | Subject::Aid(_) => {}
                    }
                }
            }
            Effect::Aid { id, before, after } => {
                for n in before.iter().chain(after.iter()).filter_map(|a| a.continuation_name()) {
                    self.net(doc, Node::Name(ecad_model::connectivity::name_key(n.as_str())));
                }
                if before.is_none() || after.is_none() {
                    for (t, _) in doc.connection_points_of(*id) {
                        self.point(doc, t);
                    }
                }
            }
            // Panel wires that run side by side do so no more in a cable, and a core joins the points it goes on through.
            Effect::Cable { before, after, .. } => {
                let on = |c: &Option<&Cable>| -> BTreeMap<CoreId, (CorePosition, Vec<ConnectionPointId>)> {
                    c.iter().flat_map(|c| &c.cores).map(|m| (m.id, (m.position, m.through.clone()))).collect()
                };
                let (before, after) = (on(before), on(after));
                for (at, through) in different(&before, &after).iter().flat_map(|id| before.get(id).into_iter().chain(after.get(id))) {
                    if let CorePosition::Wire(w) = at {
                        self.wires.insert(*w);
                        self.net(doc, Node::Wire(*w));
                    }
                    for t in through {
                        self.net(doc, Node::ConnectionPoint(*t));
                    }
                }
            }
            Effect::DeviceLink { .. } => {}
            // A symbol given another definition can change what its device's points are (a plain
            // terminal block to a fuse): re-walk through them. A move or a new item changes nothing.
            Effect::Item { id, before: Some(b), after: Some(a) } => {
                let def = |i: &ecad_model::Item| match &i.kind {
                    ecad_model::ItemKind::Symbol(s) => Some(s.definition),
                    _ => None,
                };
                if def(b) != def(a)
                    && let Some((_, r)) = doc.representation_of_item(*id)
                    && let ecad_model::Subject::Device(c) = r.subject
                {
                    self.device(doc, c);
                }
            }
            // One that comes or goes is of no device but those that come, go or change with it.
            Effect::Definition { before, after, .. } => self.all |= before.is_some() && after.is_some(),
            Effect::Style { catalogue, .. } => self.all |= *catalogue == crate::styles::wire::CATALOGUE.catalogue,
            Effect::Settings { before, after } => {
                let (b, a) = (&before.wiring.potentials, &after.wiring.potentials);
                if b != a {
                    let walked = |p: &ecad_model::connectivity::wiring::PotentialDef| (p.name.clone(), p.kind);
                    if b.len() != a.len() || b.iter().map(walked).ne(a.iter().map(walked)) {
                        self.all = true;
                    } else {
                        self.through |= b.iter().map(|p| p.fed_by).ne(a.iter().map(|p| p.fed_by));
                    }
                }
            }
            Effect::Prop { .. }
            | Effect::Page { .. }
            | Effect::Layer { .. }
            | Effect::Item { .. }
            | Effect::Version { .. }
            | Effect::Folder { .. }
            | Effect::Standard { .. }
            | Effect::FieldRule { .. }
            | Effect::CheckChoice
            | Effect::BomOrder
            | Effect::OutputSet
            | Effect::Report
            | Effect::Designation { .. }
            | Effect::Project { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::Attachment { .. }
            | Effect::PlacedImage { .. } => {}
        }
    }
}
