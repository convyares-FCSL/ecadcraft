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
//! | A symbol definition changed; the potentials table's names or kinds; a wire type | The whole tree again |
//! | A potential's fed by | The potentials attached through again; no re-walk |
//! | A device's datasheet values, rating or location; an enclosure; a `heattransfer` entry; `power.groups`; a registry key | Nothing: the currents alone, as below |
//! | Anything else | Nothing |
//!
//! After any re-walk the potentials attached through are worked out again.
//!
//! The currents ([`PowerView::loads`]) and the sums they come from are worked out again after it, for what the commit reaches:
//!
//! | Change | Worked out again |
//! | --- | --- |
//! | A device's values; a device with nothing on its points made, changed or taken away | What the device draws, the sources that feed it with all that feeds them, and the nets of those ([`Reach`]) |
//! | A net with a wire, a line, a name or another device's point on it: what is drawn, joined, split, given another role or type there | The same, of the sources walked again or with another walk, what they feed now or no longer do, and what traces its potential through a net that has none or another ([`PowerView::reach_of`]) |
//! | The same, of a device that feeds and draws nothing; a device's texts | Nothing |
//! | An enclosure, or where a device is | The temperatures of Heat |
//! | A setting, a standard, a style, a property of anything but a device; a definition changed; while sources feed each other | All of them |
//!
//! After a change of a net some lists are read through whole, with nothing worked out of what a device draws or a source gives:
//! the sources, to attach the potentials, to tell which walks differ and to find what feeds what; the nets and the devices, for
//! the potentials and the loads nothing reaches; the returns ([`super::returns`]); and the wires, for those that run together.
//!
//! The outcome is empty: the rating results and the Checks list, the next stages, read the
//! tree and the currents. Until first show the view is not kept and notes
//! nothing.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::paths::Paths;
use ecad_model::document::effect::Effect;
use ecad_model::objects::devices::{Operator, PowerSupply, ProtectionKind};
use ecad_model::{
    Cable, ConnectionPointId, CoreId, CorePosition, Device, DeviceId, DeviceType, Document, NetKey, Node, ObjectRef, PotentialId, Subject,
};

use super::budget::{self, Budget, Options};
use super::load::{NetLoads, Reach, Sums};
use super::load_tree::{self, LoadTree, SourceKey, SourceType, Walk};

/// The kept load tree.
#[derive(Debug, Default)]
pub struct PowerView {
    /// Each source's walk from its outputs, before any potential is attached through.
    base: BTreeMap<SourceKey, (SourceType, Walk)>,
    /// The connection points of the nets each source walked.
    points_of: BTreeMap<SourceKey, Vec<ConnectionPointId>>,
    /// The sources that walked a net with this point.
    by_point: BTreeMap<ConnectionPointId, BTreeSet<SourceKey>>,
    /// The sources that would have gone on at this point, were it on no return or earth.
    shut_at: BTreeMap<ConnectionPointId, BTreeSet<SourceKey>>,
    /// The tree as read: the walks with the potentials attached through.
    tree: LoadTree,
    /// The connection points of the nets above the first protective devices.
    above: BTreeSet<ConnectionPointId>,
    /// The current through each net, for wire and cable ratings, and the returns: worked out again when a commit reaches a net
    /// a source or a load is on, one on the way back, or a value the sums read.
    loads: Arc<NetLoads>,
    /// What they are worked out from.
    sums: Sums,
    /// Sources walked again by the last update.
    rewalked: usize,
    /// Whether the last update worked the currents out again.
    reached: bool,
}

impl PowerView {
    /// The whole tree, from scratch (first show).
    pub fn build(doc: &Document) -> Self {
        let doc = &Paths::new(doc);
        let mut v = PowerView::default();
        for (key, ty) in load_tree::sources(doc) {
            v.walk(doc, key, ty);
        }
        v.attach(doc);
        let (loads, sums) = NetLoads::with_sums(doc, &v.tree);
        (v.loads, v.sums) = (Arc::new(loads), sums);
        v
    }

    /// The sums of every source before derating by the project's own starts; none when those are not the ones kept.
    pub(crate) fn sums(&self, doc: &Document) -> Option<&Budget> {
        self.sums_with(Options { all_start: crate::defaults::power::all_start(doc), ..Options::default() })
    }

    fn sums_with(&self, opts: Options) -> Option<&Budget> {
        (opts == Options::default()).then_some(&self.sums.budget)
    }

    /// Every source's sums derated, and the enclosures' heat budgets ([`budget::derated`]).
    pub fn derated(&self, doc: &Document, opts: Options) -> (Budget, Vec<crate::panel::heat::EnclosureBudget>) {
        match self.sums_with(opts) {
            Some(sums) => budget::derated_from(doc, &self.tree, sums.clone()),
            None => budget::derated(doc, &self.tree, opts),
        }
    }

    /// The current through each net from the kept tree.
    pub fn loads(&self) -> &Arc<NetLoads> {
        &self.loads
    }

    /// The kept tree.
    pub fn tree(&self) -> &LoadTree {
        &self.tree
    }

    /// How many sources the last update walked again (every one after a whole rebuild).
    pub fn rewalked(&self) -> usize {
        self.rewalked
    }

    /// Whether the last update reached the tree or a value its sums read: else no sum is other than it was.
    pub(crate) fn reached(&self) -> bool {
        self.reached
    }

    /// Walk source `key` from its outputs and index the points of the nets it walked.
    fn walk(&mut self, doc: &Paths<'_>, key: SourceKey, ty: SourceType) {
        let walk = load_tree::walk_source(doc, &key, ty);
        self.keep(doc, key, ty, walk);
    }

    /// Keep `walk`, source `key`'s own.
    fn keep(&mut self, doc: &Paths<'_>, key: SourceKey, ty: SourceType, walk: Walk) {
        self.forget(&key);
        let conn = doc.connectivity();
        // The net it is fed on, where it stopped, may be cut in two there.
        let stopped: BTreeSet<_> = walk.fed_on.values().chain(&walk.looked_at).filter(|n| !walk.nets.contains(n)).collect();
        let points: Vec<ConnectionPointId> =
            walk.nets.iter().chain(stopped).filter_map(|n| conn.net(*n)).flat_map(|net| net.connection_points.iter().copied()).collect();
        for p in &points {
            self.by_point.entry(*p).or_default().insert(key.clone());
        }
        self.points_of.insert(key.clone(), points);
        for p in &walk.shut {
            self.shut_at.entry(*p).or_default().insert(key.clone());
        }
        self.base.insert(key, (ty, walk));
        self.rewalked += 1;
    }

    /// Drop source `key`'s walk and its points from the index.
    fn forget(&mut self, key: &SourceKey) {
        let shut = self.base.remove(key).map(|(_, walk)| walk.shut).unwrap_or_default();
        let points = self.points_of.remove(key).unwrap_or_default();
        for (index, at) in [(&mut self.by_point, points), (&mut self.shut_at, shut.into_iter().collect())] {
            for p in at {
                if let Some(set) = index.get_mut(&p) {
                    set.remove(key);
                    if set.is_empty() {
                        index.remove(&p);
                    }
                }
            }
        }
    }

    /// The kept sources of device `c`.
    fn keys_of(&self, c: DeviceId) -> Vec<SourceKey> {
        self.base.range(SourceKey { device: c, output: None }..).take_while(|(k, _)| k.device == c).map(|(k, _)| k.clone()).collect()
    }

    /// The tree as read: the walks, then the potentials attached through. Gives the one before it.
    fn attach(&mut self, doc: &Paths<'_>) -> LoadTree {
        let mut tree = LoadTree { sources: self.base.clone(), ..LoadTree::default() };
        load_tree::attach_through(doc, &mut tree);
        self.reached |= tree != self.tree;
        let was = std::mem::replace(&mut self.tree, tree);
        self.note_above(doc);
        was
    }

    /// Index the points of the nets above the first protective devices.
    fn note_above(&mut self, doc: &Paths<'_>) {
        let nets: BTreeSet<_> = self.tree.incoming.iter().flat_map(|w| &w.nets).collect();
        self.above = nets.into_iter().filter_map(|n| doc.connectivity().net(*n)).flat_map(|net| net.connection_points.iter().copied()).collect();
    }

    /// Follow a change of devices that no net with anything else on it is reached by ([`PowerScope::is_of_devices`]): their own
    /// sources, and the currents of what they are fed by. `false`, with nothing done, when more than that may be reached.
    fn follow(&mut self, doc: &Document, scope: &PowerScope) -> bool {
        let feeds_by_name = |c: &DeviceId| doc.settings().wiring.potentials.iter().any(|p| p.fed_by == Some(*c));
        if !self.sums.budget.loops.is_empty() || scope.devices.iter().any(feeds_by_name) {
            return false;
        }
        let paths = &Paths::new(doc);
        let mut now: BTreeMap<SourceKey, (SourceType, Walk)> = BTreeMap::new();
        for (key, ty) in scope.devices.iter().flat_map(|c| load_tree::device_sources(doc, *c)) {
            let walk = load_tree::walk_source(paths, &key, ty);
            // Joined to something inside its own device.
            if ty != SourceType::PlcBackplane && !(walk.loads.is_empty() && walk.branches.is_empty() && walk.ends.is_empty()) {
                return false;
            }
            now.insert(key, (ty, walk));
        }
        let mut reach = Reach { devices: scope.devices.union(&scope.changed).copied().collect(), ..Reach::default() };
        let is_source = |v: &PowerView, c: &DeviceId| !v.keys_of(*c).is_empty();
        reach.returns = reach.devices.iter().any(|c| is_source(self, c));
        // The incoming supply comes to a source by its own points.
        let mut fed = false;
        for key in scope.devices.iter().flat_map(|c| self.keys_of(*c)).filter(|k| !now.contains_key(k)).collect::<Vec<_>>() {
            if let Some((ty, walk)) = self.tree.sources.remove(&key) {
                reach.nets.extend(walk.nets);
                fed |= ty != SourceType::PlcBackplane;
            }
            reach.sources.insert(key.clone());
            self.forget(&key);
        }
        for (key, (ty, walk)) in now {
            fed |= ty != SourceType::PlcBackplane;
            if let Some((_, was)) = self.tree.sources.insert(key.clone(), (ty, walk.clone())) {
                reach.nets.extend(was.nets);
            }
            reach.sources.insert(key.clone());
            self.keep(paths, key, ty, walk);
        }
        reach.returns |= reach.devices.iter().any(|c| is_source(self, c));
        if fed {
            let was = std::mem::take(&mut self.tree.incoming);
            let incoming = super::incoming::walks(paths, &self.tree);
            let gone = was.iter().filter(|w| !incoming.contains(w));
            let new = incoming.iter().filter(|w| !was.contains(w));
            reach.nets.extend(gone.chain(new).flat_map(|w| &w.nets));
            self.tree.incoming = incoming;
            self.note_above(paths);
        }
        self.find_fed(&mut reach);
        let draws = |c: &DeviceId| self.loads.has_drawn(*c) || budget::draws(doc, *c);
        self.reached = !reach.sources.is_empty() || !reach.nets.is_empty() || reach.devices.iter().any(draws);
        if self.reached {
            let loads = self.loads.follow(doc, &self.tree, &mut self.sums, &reach);
            if loads != *self.loads {
                self.loads = Arc::new(loads);
            }
        } else if scope.heat {
            self.warm(doc);
        }
        true
    }

    /// Add to `reach` the sources that feed its devices, all that feeds a source of it, and the nets of them all.
    fn find_fed(&self, reach: &mut Reach) {
        let sources = &self.tree.sources;
        let under = |walk: &Walk, c: DeviceId| {
            let first = walk.branches.range(SourceKey { device: c, output: None }..).next();
            walk.loads.contains_key(&c) || first.is_some_and(|k| k.device == c)
        };
        let feeds = |(k, (_, walk)): &(&SourceKey, &(SourceType, Walk))| {
            reach.sources.contains(k) || reach.devices.iter().any(|c| k.device == *c || under(walk, *c))
        };
        let mut left: Vec<&SourceKey> = sources.iter().filter(feeds).map(|(k, _)| k).collect();
        if !left.is_empty() {
            let mut parents: BTreeMap<&SourceKey, Vec<&SourceKey>> = BTreeMap::new();
            for (key, (_, walk)) in sources {
                walk.branches.iter().for_each(|k| parents.entry(k).or_default().push(key));
            }
            let mut found: BTreeSet<&SourceKey> = BTreeSet::new();
            while let Some(k) = left.pop() {
                if found.insert(k) {
                    left.extend(parents.get(k).into_iter().flatten());
                }
            }
            reach.sources.extend(found.into_iter().cloned());
        }
        let nets = reach.sources.iter().filter_map(|k| sources.get(k)).flat_map(|(_, walk)| &walk.nets);
        reach.nets.extend(nets);
        let above = |w: &&Walk| w.branches.iter().any(|k| reach.sources.contains(k)) || reach.devices.iter().any(|c| under(w, *c));
        let above: Vec<_> = self.tree.incoming.iter().filter(above).flat_map(|w| &w.nets).copied().collect();
        reach.nets.extend(above);
    }

    /// The temperatures of Heat again, the currents being what they were.
    fn warm(&mut self, doc: &Document) {
        if let Some(loads) = self.loads.with_temperatures(doc, &self.sums) {
            self.loads = Arc::new(loads);
        }
    }

    /// Walk again what `scope` reaches on `doc`, and work out the currents.
    pub(crate) fn update(&mut self, doc: &Document, scope: PowerScope) {
        self.rewalked = 0;
        if scope.is_of_devices() && self.follow(doc, &scope) {
            return;
        }
        // A load on no source draws by what its own net carries.
        let on_net = |t: &ConnectionPointId| {
            self.by_point.contains_key(t)
                || self.shut_at.contains_key(t)
                || self.above.contains(t)
                || self.loads.returns().has(*t)
                || doc.connection_points().get(t).and_then(|x| x.device()).is_some_and(|c| super::budget::draws(doc, c))
        };
        self.reached = scope.values || scope.all || !scope.changed.is_empty() || !scope.devices.is_empty() || scope.points.keys().any(on_net);
        let whole = scope.values || scope.all || !self.sums.budget.loops.is_empty();
        let walked = if scope.is_empty() { Walked::default() } else { self.update_with(doc, &scope) };
        let reach = (!whole).then(|| self.reach_of(doc, &scope, &walked));
        self.reached |= reach.as_ref().is_some_and(|r| r.devices.iter().any(|c| budget::draws(doc, *c)));
        if !self.reached {
            if scope.heat {
                self.warm(doc);
            }
            return;
        }
        let followed = reach.map(|reach| self.loads.follow(doc, &self.tree, &mut self.sums, &reach));
        let loads = match followed.filter(|_| self.sums.budget.loops.is_empty()) {
            Some(loads) => loads,
            None => {
                let (loads, sums) = NetLoads::with_sums(doc, &self.tree);
                self.sums = sums;
                loads
            }
        };
        if loads != *self.loads {
            self.loads = Arc::new(loads);
        }
    }

    /// What `scope`, with the tree walked again by it, reaches of the currents: the sources that are another walk now or were
    /// walked again, the loads and sources they reached or no longer do, and the devices that trace the potential they are on
    /// through a net that is on another now.
    fn reach_of(&self, doc: &Document, scope: &PowerScope, walked: &Walked) -> Reach {
        let doc = &Paths::new(doc);
        let conn = doc.connectivity();
        let mut reach = Reach {
            devices: scope.devices.union(&scope.changed).copied().collect(),
            sources: walked.sources.clone(),
            nets: scope.nets.clone(),
            returns: true,
            wired: true,
        };
        reach.nets.extend(scope.points.keys().filter_map(|t| conn.net_of_connection_point(*t)));
        // The nets a source or the incoming supply came to, or came to before, and the other does not.
        let mut moved: BTreeSet<NetKey> = BTreeSet::new();
        if let Some(was) = &walked.was {
            let now = &self.tree;
            let keys: BTreeSet<&SourceKey> = was.sources.keys().chain(now.sources.keys()).collect();
            let none = (SourceType::PowerSupply, Walk::default());
            for key in keys {
                let (before, after) = (was.sources.get(key), now.sources.get(key));
                if before == after && !walked.sources.contains(key) {
                    continue;
                }
                reach.sources.insert(key.clone());
                let (before, after) = (&before.unwrap_or(&none).1, &after.unwrap_or(&none).1);
                moved.extend(before.nets.symmetric_difference(&after.nets));
                if before.bounded != after.bounded {
                    moved.extend(before.nets.union(&after.nets));
                }
                reach.nets.extend(before.nets.union(&after.nets));
                reach.devices.extend(different(&before.loads, &after.loads));
                reach.devices.extend(different(&before.through, &after.through));
                for k in different(&before.branch_nets, &after.branch_nets) {
                    reach.devices.insert(k.device);
                    reach.sources.insert(k);
                }
            }
            for (a, b) in [(was, now), (now, was)] {
                let other = a.incoming.iter().filter(|w| !b.incoming.contains(w));
                moved.extend(other.flat_map(|w| &w.nets));
            }
            let (before, after) = (above_loads(was), above_loads(now));
            reach.devices.extend(different(&before, &after));
            let (before, after) = (super::load::above_a_shared_load(was), super::load::above_a_shared_load(now));
            reach.sources.extend(before.symmetric_difference(&after).map(|k| (*k).clone()));
        }
        reach.nets.extend(&moved);
        for (key, (_, walk)) in &self.tree.sources {
            if walk.nets.iter().any(|n| moved.contains(n)) {
                reach.sources.insert(key.clone());
            }
        }
        for walk in &self.tree.incoming {
            if walk.nets.iter().any(|n| reach.nets.contains(n)) {
                reach.nets.extend(&walk.nets);
            }
        }
        for c in traced_through(doc, scope) {
            if budget::draws(doc, c) {
                reach.devices.insert(c);
            }
            reach.sources.extend(self.keys_of(c));
        }
        self.find_fed(&mut reach);
        reach
    }

    /// Verify mode: how the kept tree differs from one worked out from scratch, if it does.
    pub(crate) fn verify(&self, doc: &Document) -> Option<String> {
        let fresh = load_tree::tree(doc);
        if fresh != self.tree {
            return Some("the kept load tree differs from one traced from scratch".to_string());
        }
        let (loads, sums) = NetLoads::with_sums(doc, &fresh);
        if loads != *self.loads {
            return Some("the kept currents from Power differ from ones worked out from scratch".to_string());
        }
        (!sums.same(&self.sums)).then(|| "the kept sums of Power differ from ones worked out from scratch".to_string())
    }

    fn update_with(&mut self, doc: &Document, scope: &PowerScope) -> Walked {
        if scope.all {
            *self = PowerView { reached: true, ..PowerView::build(doc) };
            return Walked::default();
        }
        let doc = &Paths::new(doc);
        let mut dirty: BTreeSet<SourceKey> = BTreeSet::new();
        let mut walked = Walked::default();
        for p in scope.points.keys() {
            dirty.extend(self.by_point.get(p).into_iter().flatten().cloned());
            if let Some(shut) = self.shut_at.get(p)
                && doc.connectivity().net_of_connection_point(*p).is_some_and(|n| !doc.not_walked(n))
            {
                dirty.extend(shut.iter().cloned());
            }
        }
        for c in &scope.owners {
            dirty.extend(self.keys_of(*c));
        }
        // A changed device: its sources as they are now.
        for c in &scope.devices {
            let now = load_tree::device_sources(doc, *c);
            for k in self.keys_of(*c) {
                if !now.iter().any(|(n, _)| *n == k) {
                    self.forget(&k);
                    dirty.remove(&k);
                    walked.sources.insert(k);
                }
            }
            for (k, ty) in now {
                dirty.remove(&k);
                walked.sources.insert(k.clone());
                self.walk(doc, k, ty);
            }
        }
        for k in dirty {
            walked.sources.insert(k.clone());
            match self.base.get(&k).map(|(ty, _)| *ty) {
                Some(ty) => self.walk(doc, k, ty),
                None => self.forget(&k),
            }
        }
        if self.rewalked > 0 || scope.through || !scope.points.is_empty() || !scope.devices.is_empty() {
            walked.was = Some(self.attach(doc));
        }
        walked
    }
}

/// What an update walked again.
#[derive(Default)]
struct Walked {
    sources: BTreeSet<SourceKey>,
    /// The tree as it was, when it is another.
    was: Option<LoadTree>,
}

/// The loads and the sources that the incoming supply comes to in `tree`, with the nets.
fn above_loads(tree: &LoadTree) -> BTreeMap<DeviceId, BTreeSet<NetKey>> {
    let mut out: BTreeMap<DeviceId, BTreeSet<NetKey>> = BTreeMap::new();
    for walk in &tree.incoming {
        walk.loads.iter().for_each(|(d, on)| out.entry(*d).or_default().extend(on));
        walk.branch_nets.iter().for_each(|(k, on)| out.entry(k.device).or_default().extend(on));
    }
    out
}

/// The keys of which `a` and `b` have something different.
fn different<K: Ord + Clone, V: PartialEq>(a: &BTreeMap<K, V>, b: &BTreeMap<K, V>) -> BTreeSet<K> {
    let not_in = |b: &BTreeMap<K, V>, (k, v): &(&K, &V)| b.get(*k) != Some(*v);
    let (of_a, of_b) = (a.iter().filter(|e| not_in(b, e)), b.iter().filter(|e| not_in(a, e)));
    of_a.chain(of_b).map(|(k, _)| k.clone()).collect()
}

/// The devices that find the potential they are on by a way through a net of `scope` that is on no potential, or on another
/// than it was. Such a way ends at the first net with a potential, so no device past one is among them.
fn traced_through(doc: &Paths<'_>, scope: &PowerScope) -> BTreeSet<DeviceId> {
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
    out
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
    /// A net with more on it than one device's own points.
    joined: bool,
    /// The state looked at is the one after the commit.
    after: bool,
    /// What Heat reads beside may be another: an enclosure, or where a device is.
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
        self.joined |= other.joined;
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

    /// Whether nothing it names can change the tree.
    fn is_empty(&self) -> bool {
        !(self.all || self.through) && self.points.is_empty() && self.owners.is_empty() && self.devices.is_empty()
    }

    /// Whether it is of devices alone: their values, and those with nothing on their points.
    fn is_of_devices(&self) -> bool {
        !(self.all || self.through || self.values || self.joined)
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
        if let Some((n, net)) = conn.net_of(&node).and_then(|n| Some((n, conn.net(n)?))) {
            if self.nets.insert(n) || self.after {
                let on = potentials_on(doc, n);
                for t in &net.connection_points {
                    // One that was not looked at before the commit was on something that is not known here.
                    let unknown = self.after && !self.points.contains_key(t);
                    self.see(*t, if unknown { Seen::Several } else { Seen::On(on.clone()) });
                }
            }
            let mut owners = net.connection_points.iter().map(|t| doc.connection_points().get(t).and_then(|x| x.device()));
            let first = owners.next().flatten();
            self.joined |= first.is_none()
                || owners.any(|c| c != first)
                || !(net.wires.is_empty() && net.routes.is_empty() && net.names.is_empty() && net.potentials.is_empty())
                || ecad_model::connectivity::wiring::net_potential(doc, net).name.is_some();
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
        if self.all {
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
        self.heat |= matches!(effect, Effect::Enclosure { .. } | Effect::Designation { .. } | Effect::Aid { .. } | Effect::Page { .. })
            || matches!(effect, Effect::Rep { before, after, .. }
                if before.iter().chain(after.iter()).any(|r| !matches!(r.subject, Subject::Wire(_) | Subject::Route(_))));
        match effect {
            // Its number, size or colours: no net changes.
            Effect::Wire { before: Some(b), after: Some(a), .. } if b.ends == a.ends && b.potential == a.potential && b.wire_type == a.wire_type => {}
            Effect::Wire { id, before, after } => {
                self.net(doc, Node::Wire(*id));
                for t in before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()) {
                    self.point(doc, *t);
                }
            }
            Effect::Prop { object: ObjectRef::Wire(c), .. } => self.net(doc, Node::Wire(*c)),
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
                self.heat = true;
            }
            // A slot's part says what its terminals are.
            Effect::Device { before: Some(b), after: Some(a), .. } if b.only_text_differs(a) && !matches!(a.device_type, DeviceType::PlcSlot(_)) => {}
            Effect::Device { id, before: Some(b), after: Some(a) } => {
                self.change(*id, b);
                self.change(*id, a);
                self.heat = true;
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
                before.iter().chain(after.iter()).for_each(|d| self.change(*id, d));
                self.heat = true;
                self.device(doc, *id);
            }
            Effect::Rep { before, after, .. } => {
                let same = matches!((before, after), (Some(b), Some(a))
                    if b.subject == a.subject && b.role == a.role && b.connection_points.keys().eq(a.connection_points.keys()));
                if !same {
                    for r in before.iter().chain(after.iter()) {
                        if let Subject::Device(c) = r.subject {
                            self.device(doc, c);
                        }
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
            | Effect::PlacedImage { .. } => {}
        }
    }
}
