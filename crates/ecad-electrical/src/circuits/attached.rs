//! The load tree kept with what it is made of, so that a change works out again the walks it reaches.
//!
//! # Semantics
//! Built up in stages, each kept by what it is of and read by the stages after it:
//!
//! 1. Each source's own walk from its outputs ([`load_tree::walk_source`]).
//! 2. Each line potential: its nets no walk reached, and the source they are attached to ([`Named`]).
//! 3. Each source's walk as read: its own, with what it feeds through potentials.
//! 4. Where a walk ends at a device that may lead on to something no source counts ([`Marks`]).
//! 5. Each load no source reaches, with why ([`Unreached`]).
//! 6. What the incoming supply feeds ([`super::incoming`]).
//!
//! The whole tree is the same made with everything touched ([`Kept::of`]), so there is one way it is worked out. A stage reads
//! again what it kept of the nets and the devices touched, and of what an earlier stage changed.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ecad_model::connectivity::wiring::{self, PotentialDef};
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey, Node, PointRole};

use super::incoming::{Entry, Incoming};
use super::links::Links;
use super::load_tree::{self, LoadTree, Reach, SourceKey, SourceType, To, Unreached, Walk};
use super::paths::Paths;

type By<K, V> = BTreeMap<K, BTreeSet<V>>;

/// Take `v` out of the set of `k`.
pub(super) fn take<K: Ord, V: Ord>(by: &mut By<K, V>, k: &K, v: &V) {
    if let Some(set) = by.get_mut(k) {
        set.remove(v);
        if set.is_empty() {
            by.remove(k);
        }
    }
}

pub(super) fn put<K: Ord, V: Ord>(by: &mut By<K, V>, k: K, v: V) {
    by.entry(k).or_default().insert(v);
}

/// What `by` has for any of `keys`.
pub(super) fn of_any<'a, K: Ord + 'a, V: Ord + Clone>(by: &By<K, V>, keys: impl IntoIterator<Item = &'a K>) -> BTreeSet<V> {
    keys.into_iter().filter_map(|k| by.get(k)).flatten().cloned().collect()
}

/// What a change touches of a document.
#[derive(Debug, Default)]
pub(super) struct Touched {
    /// The nets, by the keys they had and have, and their points.
    pub(super) nets: BTreeSet<NetKey>,
    pub(super) points: BTreeSet<ConnectionPointId>,
    /// Devices whose own points are touched.
    pub(super) owners: BTreeSet<DeviceId>,
    /// Devices whose sources are found again.
    pub(super) devices: BTreeSet<DeviceId>,
}

/// What a source does with a potential it is on.
#[derive(Debug, Clone, PartialEq)]
enum Act {
    /// It may feed the nets of the potential no walk reached, and which source does is not known.
    MayFeed,
    /// It feeds these nets.
    Feeds(Vec<NetKey>),
}

/// A line potential.
#[derive(Debug, Default)]
struct Named {
    nets: BTreeSet<NetKey>,
    /// Those a source's own walk came to.
    own: BTreeSet<NetKey>,
    /// Of those no walk came to, the ones with a load, and the ones with only the supply sides of sources, with the sources.
    loads: BTreeSet<NetKey>,
    feeds: BTreeMap<NetKey, BTreeSet<SourceKey>>,
    acts: BTreeMap<SourceKey, Act>,
    /// Those with a load that no one supply gives.
    unfed: Vec<NetKey>,
}

/// Where a walk ends at something no source counts.
#[derive(Debug, Clone, Default, PartialEq)]
struct Marks {
    /// The points, with the device that may lead on; none at a power supply whose supply side is not told.
    found: Vec<(ConnectionPointId, NetKey, Option<DeviceId>)>,
    /// The loads past those devices that no source counts, with the first device that leads to each.
    behind: BTreeMap<DeviceId, DeviceId>,
    /// A pole of it is fed both by itself, round a contact, and by another source.
    round: bool,
    /// The nets and the devices this was told from.
    nets: BTreeSet<NetKey>,
    devices: BTreeSet<DeviceId>,
}

/// What is past net `n` of a device that is not followed.
#[derive(Default)]
struct Past {
    counts: bool,
    loads: BTreeSet<DeviceId>,
    nets: BTreeSet<NetKey>,
    devices: BTreeSet<DeviceId>,
}

/// A walk and its source's type.
pub(super) type Walked = (SourceType, Walk);

/// What an update made another of the tree, with what it was; none for what was not there.
#[derive(Debug, Default)]
pub(super) struct Changes {
    pub(super) sources: BTreeMap<SourceKey, Option<Walked>>,
    pub(super) incoming: BTreeMap<Entry, Option<Walk>>,
    /// The sources walked again from their outputs, or gone.
    pub(super) walked: BTreeSet<SourceKey>,
    /// The devices that are not followed now or were not before, and those no source reaches for another reason, or no more.
    pub(super) told: BTreeSet<DeviceId>,
}

/// The kept load tree.
#[derive(Debug, Default)]
pub(super) struct Kept {
    /// The tree as read.
    pub(super) tree: LoadTree,
    /// What it says of each net, device and source.
    pub(super) links: Links,
    /// Each source's own walk.
    base: BTreeMap<SourceKey, Walked>,
    base_links: Links,
    /// The connection points of the nets of each own walk, of those it is fed on where it came back to them, and of those it
    /// left out again.
    points_of: BTreeMap<SourceKey, Vec<ConnectionPointId>>,
    by_point: By<ConnectionPointId, SourceKey>,
    /// The sources that would have gone on at this point, were it on no return or earth.
    shut_at: By<ConnectionPointId, SourceKey>,
    names: BTreeMap<String, Named>,
    /// The line potential of each net on one.
    name_of: BTreeMap<NetKey, String>,
    /// The potentials each source feeds something through, or may.
    acts_on: By<SourceKey, String>,
    /// The nets a walk came to through a potential, or would have, by the source.
    beyond: By<NetKey, SourceKey>,
    beyond_of: BTreeMap<SourceKey, BTreeSet<NetKey>>,
    /// The nets no one supply gives, with their potential.
    unfed: BTreeMap<NetKey, String>,
    marks: BTreeMap<SourceKey, Marks>,
    /// The sources whose marks were told from each net and each device.
    marked_by_net: By<NetKey, SourceKey>,
    marked_by_device: By<DeviceId, SourceKey>,
    not_followed: By<DeviceId, SourceKey>,
    behind: BTreeMap<DeviceId, BTreeMap<SourceKey, DeviceId>>,
    incoming: Incoming,
}

/// The line potential net `n` is on, by the name the project has it by.
fn line_name(doc: &Document, n: NetKey) -> Option<String> {
    let name = wiring::net_potential(doc, doc.connectivity().net(n)?).name?;
    let def = doc.settings().wiring.potential(&name);
    let is_line = def.is_none_or(PotentialDef::may_feed);
    is_line.then(|| def.map_or(name.clone(), |p| p.name.to_string()))
}

impl Named {
    /// Whether some of its nets are to be attached to a source.
    fn is_loose(&self) -> bool {
        !self.loads.is_empty() || !self.feeds.is_empty()
    }

    /// What net `n` is, told again; it is one of the potential's no more when `on` is not.
    fn read(&mut self, doc: &Paths<'_>, n: NetKey, on: bool, walked: bool) {
        #[cfg(feature = "test-counts")]
        crate::dev::count(crate::dev::Counted::Net);
        self.nets.remove(&n);
        self.own.remove(&n);
        self.loads.remove(&n);
        self.feeds.remove(&n);
        let Some(net) = doc.connectivity().net(n).filter(|_| on) else { return };
        self.nets.insert(n);
        if walked {
            self.own.insert(n);
            return;
        }
        let device = |p: &ConnectionPointId| doc.connection_points().get(p).and_then(|x| x.device());
        if net.connection_points.iter().any(|p| device(p).is_some_and(|c| load_tree::is_load(doc, c))) {
            self.loads.insert(n);
            return;
        }
        let fed = net.connection_points.iter().filter_map(|p| if let Reach::Branch(k) = load_tree::reach(doc, *p) { Some(k) } else { None });
        let under: BTreeSet<SourceKey> = fed.flatten().collect();
        if !under.is_empty() {
            self.feeds.insert(n, under);
        }
    }
}

impl Kept {
    /// The tree of `doc`, from scratch.
    pub(super) fn of(doc: &Paths<'_>) -> Kept {
        let mut out = Kept::default();
        let nets = doc.every_net().map(|(n, _)| n).collect();
        let devices = doc.every_device().map(|(c, _)| c).collect();
        out.update(doc, &Touched { nets, devices, ..Touched::default() });
        out
    }

    /// The kept sources of device `c`.
    pub(super) fn keys_of(&self, c: DeviceId) -> Vec<SourceKey> {
        self.base.range(SourceKey { device: c, output: None }..).take_while(|(k, _)| k.device == c).map(|(k, _)| k.clone()).collect()
    }

    /// Whether a source's own walk came to point `t`, or would have gone on there.
    pub(super) fn has(&self, t: ConnectionPointId) -> bool {
        self.by_point.contains_key(&t) || self.shut_at.contains_key(&t)
    }

    /// Follow a change of `doc`.
    pub(super) fn update(&mut self, doc: &Paths<'_>, touched: &Touched) -> Changes {
        let mut out = Changes::default();
        let (names, base) = self.walk_again(doc, touched);
        out.walked.clone_from(&base);
        let mut again = base;
        let mut unfed: BTreeSet<NetKey> = BTreeSet::new();
        let mut unfed_names: BTreeSet<String> = BTreeSet::new();
        for (name, nets) in names {
            let before = self.tree.unfed.contains_key(&name);
            again.extend(self.name_again(doc, &name, &nets, &mut unfed));
            if before != self.tree.unfed.contains_key(&name) {
                unfed_names.insert(name);
            }
        }
        again.extend(of_any(&self.beyond, &touched.nets));
        for k in &again {
            self.attach(doc, k, &mut out);
        }
        // The nets and the devices that other walks come to now.
        let (mut nets, mut devices): (BTreeSet<NetKey>, BTreeSet<DeviceId>) = Default::default();
        for (k, was) in &out.sources {
            let none = Walk::default();
            let was = was.as_ref().map_or(&none, |(_, w)| w);
            let now = self.tree.sources.get(k).map_or(&none, |(_, w)| w);
            nets.extend(was.nets.symmetric_difference(&now.nets));
            devices.insert(k.device);
            for (a, b) in [(was, now), (now, was)] {
                devices.extend(a.loads.keys().filter(|d| !b.loads.contains_key(d)));
                devices.extend(a.branches.difference(&b.branches).map(|k| k.device));
            }
        }
        let behind = self.mark(doc, touched, &again, &nets, &devices, &mut out);
        self.find_unreached(doc, touched, &unfed, devices.iter().chain(&behind).copied(), &mut out.told);
        out.sources.retain(|k, was| self.tree.sources.get(k) != was.as_ref());
        nets.extend(&touched.nets);
        // Where the supply comes in goes by the devices that lead on.
        let points = out.told.iter().flat_map(|c| doc.connection_points_of(*c)).map(|(t, _)| t);
        nets.extend(points.filter_map(|t| doc.connectivity().net_of_connection_point(t)));
        out.incoming = self.incoming.update(doc, &mut self.tree, &mut self.links, nets, unfed_names);
        out
    }

    /// Stage 1: walk the sources of what is `touched` again. The potentials that may be attached another way for it, each with
    /// its nets that may be something else, and the sources walked or gone.
    fn walk_again(&mut self, doc: &Paths<'_>, touched: &Touched) -> (By<String, NetKey>, BTreeSet<SourceKey>) {
        let conn = doc.connectivity();
        let mut dirty = of_any(&self.by_point, &touched.points);
        for p in &touched.points {
            if let Some(shut) = self.shut_at.get(p)
                && conn.net_of_connection_point(*p).is_some_and(|n| !doc.not_walked(n))
            {
                dirty.extend(shut.iter().cloned());
            }
        }
        dirty.extend(touched.owners.iter().chain(&touched.devices).flat_map(|c| self.keys_of(*c)));
        let mut types: BTreeMap<SourceKey, SourceType> = dirty.iter().filter_map(|k| Some((k.clone(), self.base.get(k)?.0))).collect();
        for c in &touched.devices {
            types.retain(|k, _| k.device != *c);
            let now = load_tree::device_sources(doc, *c);
            dirty.extend(now.iter().map(|(k, _)| k.clone()));
            types.extend(now);
        }
        let mut names: By<String, NetKey> = BTreeMap::new();
        let mut note = |names_of: &BTreeMap<NetKey, String>, nets: &BTreeSet<NetKey>| {
            nets.iter().filter_map(|n| Some((*n, names_of.get(n)?))).for_each(|(n, name)| put(&mut names, name.clone(), n));
        };
        let mut below: Vec<SourceKey> = Vec::new();
        for k in &dirty {
            if let Some((_, walk)) = self.forget(k) {
                note(&self.name_of, &walk.nets);
                below.extend(walk.branches);
            }
        }
        note(&self.name_of, &touched.nets);
        for n in &touched.nets {
            match line_name(doc, *n) {
                Some(now) => self.name_of.insert(*n, now),
                None => self.name_of.remove(n),
            };
        }
        note(&self.name_of, &touched.nets);
        for (key, ty) in types {
            let walk = load_tree::walk_source(doc, &key, ty);
            note(&self.name_of, &walk.nets);
            below.extend(walk.branches.iter().cloned());
            self.keep(doc, key, ty, walk);
        }
        // What feeds a source has a say in what the source feeds through a potential.
        let mut seen: BTreeSet<SourceKey> = BTreeSet::new();
        while let Some(k) = below.pop() {
            if let Some((_, walk)) = self.base.get(&k).filter(|_| !seen.contains(&k)) {
                let on = walk.nets.iter().filter_map(|n| self.name_of.get(n));
                for name in on.filter(|p| self.names.get(*p).is_some_and(Named::is_loose)) {
                    names.entry(name.clone()).or_default();
                }
                below.extend(walk.branches.iter().cloned());
                seen.insert(k);
            }
        }
        let fed_by = doc.settings().wiring.potentials.iter().filter(|p| p.fed_by.is_some_and(|c| touched.devices.contains(&c)));
        for p in fed_by {
            names.entry(p.name.to_string()).or_default();
        }
        (names, dirty)
    }

    /// Keep `walk`, source `key`'s own.
    fn keep(&mut self, doc: &Paths<'_>, key: SourceKey, ty: SourceType, walk: Walk) {
        let conn = doc.connectivity();
        // The net it is fed on, where it stopped, may be cut in two there.
        let stopped: BTreeSet<_> = walk.fed_on.values().chain(&walk.looked_at).filter(|n| !walk.nets.contains(n)).collect();
        let points: Vec<ConnectionPointId> =
            walk.nets.iter().chain(stopped).filter_map(|n| conn.net(*n)).flat_map(|net| net.connection_points.iter().copied()).collect();
        points.iter().for_each(|p| put(&mut self.by_point, *p, key.clone()));
        walk.shut.iter().for_each(|p| put(&mut self.shut_at, *p, key.clone()));
        self.points_of.insert(key.clone(), points);
        self.base_links.put(&key, &walk);
        self.base.insert(key, (ty, walk));
    }

    /// Take out source `key`'s own walk.
    fn forget(&mut self, key: &SourceKey) -> Option<Walked> {
        let (ty, walk) = self.base.remove(key)?;
        self.points_of.remove(key).unwrap_or_default().iter().for_each(|p| take(&mut self.by_point, p, key));
        walk.shut.iter().for_each(|p| take(&mut self.shut_at, p, key));
        self.base_links.take(key, &walk);
        Some((ty, walk))
    }

    /// Stage 2: potential `name` again, of which `nets` may be something else. The sources that feed something through it, or
    /// may, and did before; `unfed` has the nets that no one supply gives now, or did not before.
    fn name_again(&mut self, doc: &Paths<'_>, name: &str, nets: &BTreeSet<NetKey>, unfed: &mut BTreeSet<NetKey>) -> BTreeSet<SourceKey> {
        let mut named = self.names.remove(name).unwrap_or_default();
        for n in nets {
            named.read(doc, *n, self.name_of.get(n).is_some_and(|on| on == name), self.base_links.count_on(*n) > 0);
        }
        let mut out: BTreeSet<SourceKey> = BTreeSet::new();
        for k in std::mem::take(&mut named.acts).into_keys() {
            take(&mut self.acts_on, &k, &name.to_string());
            out.insert(k);
        }
        for n in std::mem::take(&mut named.unfed) {
            self.unfed.remove(&n);
            unfed.insert(n);
        }
        self.tree.unfed.remove(name);
        if named.is_loose() {
            self.attach_name(doc, name, &mut named);
        }
        for k in named.acts.keys() {
            put(&mut self.acts_on, k.clone(), name.to_string());
            out.insert(k.clone());
        }
        if !named.unfed.is_empty() {
            self.tree.unfed.insert(name.to_string(), named.unfed.len());
            self.unfed.extend(named.unfed.iter().map(|n| (*n, name.to_string())));
            unfed.extend(&named.unfed);
        }
        if !named.nets.is_empty() {
            self.names.insert(name.to_string(), named);
        }
        out
    }

    /// Which source the nets of potential `name` that no walk reached are attached to.
    fn attach_name(&self, doc: &Paths<'_>, name: &str, named: &mut Named) {
        let (loads, feeds) = (&named.loads, &named.feeds);
        let here: BTreeSet<SourceKey> = named.own.iter().flat_map(|n| self.base_links.on(*n)).cloned().collect();
        #[cfg(feature = "test-counts")]
        here.iter().for_each(|_| crate::dev::count(crate::dev::Counted::Source));
        let fed = doc.settings().wiring.potential(name).and_then(|p| p.fed_by).filter(|d| doc.devices().contains_key(d));
        // The topmost: those no other source on this potential feeds.
        let tops: Vec<&SourceKey> = here.iter().filter(|k| !self.base_links.parents(k).any(|p| here.contains(p))).collect();
        let supply = |k: &SourceKey| self.base.get(k).is_some_and(|(ty, _)| !ty.passes_through());
        // A breaker with its own supply side on the potential too is fed by the supply that gives it.
        let by_name: BTreeSet<&SourceKey> = feeds.values().flatten().collect();
        let first: Vec<&SourceKey> = tops.iter().copied().filter(|k| supply(k) || !by_name.contains(k)).collect();
        let chosen: Option<SourceKey> = match (fed, tops.as_slice(), first.as_slice()) {
            (Some(d), ..) => self.keys_of(d).into_iter().next(),
            (None, [one], _) => Some((*one).clone()),
            (None, _, [one]) if supply(one) => Some((*one).clone()),
            (None, ..) => None,
        };
        let above = |k: &SourceKey| self.base_links.above([k.clone()]);
        let Some(key) = chosen else {
            // One of these feeds them, and which is not known. A breaker does not feed one beside it.
            let may = |k: &&SourceKey| {
                !loads.is_empty() || {
                    supply(k) && {
                        let above = above(k);
                        feeds.values().any(|under| under.is_disjoint(&above))
                    }
                }
            };
            named.acts = tops.iter().copied().filter(may).map(|k| (k.clone(), Act::MayFeed)).collect();
            named.unfed = loads.iter().copied().collect();
            return;
        };
        // What feeds a breaker's own supply side, or one above it, is on the breaker's potential too: not fed by it.
        let gives = fed.is_some() || supply(&key);
        let above = above(&key);
        let under = feeds.iter().filter(|(_, under)| gives && under.is_disjoint(&above)).map(|(n, _)| *n);
        let nets: Vec<NetKey> = loads.iter().copied().chain(under).collect();
        if !nets.is_empty() {
            named.acts.insert(key, Act::Feeds(nets));
        }
    }

    /// Stage 3: the walk of source `key` as read, its marks left out; `out` keeps the one there was.
    fn attach(&mut self, doc: &Paths<'_>, key: &SourceKey, out: &mut Changes) {
        #[cfg(feature = "test-counts")]
        crate::dev::count(crate::dev::Counted::Source);
        let was = self.tree.sources.remove(key);
        if let Some((_, walk)) = &was {
            self.links.take(key, walk);
        }
        out.sources.entry(key.clone()).or_insert(was);
        for n in self.beyond_of.remove(key).unwrap_or_default() {
            take(&mut self.beyond, &n, key);
        }
        let Some((ty, base)) = self.base.get(key) else { return };
        let mut walk = base.clone();
        for name in self.acts_on.get(key).into_iter().flatten() {
            let Some(named) = self.names.get(name) else { continue };
            // Of the walk's own nets: a potential may have a net for each of many breakers.
            let own: Vec<NetKey> = walk.nets.iter().filter(|n| named.own.contains(n)).copied().collect();
            match named.acts.get(key) {
                Some(Act::MayFeed) => {
                    walk.left_out.extend(&own);
                    walk.elsewhere.extend(own);
                }
                Some(Act::Feeds(nets)) => {
                    let before: BTreeSet<DeviceId> = walk.loads.keys().copied().collect();
                    walk.elsewhere.extend(own);
                    load_tree::walk_from(doc, Some(key), &[], &[], nets.iter().copied(), &mut walk);
                    for c in walk.loads.keys().filter(|c| !before.contains(c)).copied().collect::<Vec<_>>() {
                        walk.through.insert(c, name.clone());
                    }
                }
                None => {}
            }
        }
        let shut = walk.shut.difference(&base.shut).filter_map(|p| doc.connectivity().net_of_connection_point(*p));
        let beyond: BTreeSet<NetKey> = walk.nets.difference(&base.nets).copied().chain(shut).collect();
        if !beyond.is_empty() {
            beyond.iter().for_each(|n| put(&mut self.beyond, *n, key.clone()));
            self.beyond_of.insert(key.clone(), beyond);
        }
        self.links.put(key, &walk);
        self.tree.sources.insert(key.clone(), (*ty, walk));
    }

    /// Stage 4: the marks of the sources attached `again`, and of those told from what is `touched` or from `nets` and
    /// `devices`, which other walks came to. The devices whose loads are past another device now, or no more.
    fn mark(
        &mut self, doc: &Paths<'_>, touched: &Touched, again: &BTreeSet<SourceKey>, nets: &BTreeSet<NetKey>, devices: &BTreeSet<DeviceId>,
        out: &mut Changes,
    ) -> BTreeSet<DeviceId> {
        let mut to_mark = again.clone();
        to_mark.extend(of_any(&self.marked_by_net, touched.nets.iter().chain(nets)));
        to_mark.extend(of_any(&self.marked_by_device, touched.devices.iter().chain(devices)));
        let mut known: BTreeMap<(DeviceId, NetKey), Rc<Past>> = BTreeMap::new();
        let mut behind: BTreeSet<DeviceId> = BTreeSet::new();
        for k in to_mark {
            let was = self.marks.remove(&k);
            let now = self.marks_of(doc, &k, &mut known);
            if let Some(was) = &was {
                was.nets.iter().for_each(|n| take(&mut self.marked_by_net, n, &k));
                was.devices.iter().for_each(|d| take(&mut self.marked_by_device, d, &k));
                was.found.iter().filter_map(|(.., c)| c.as_ref()).for_each(|c| take(&mut self.not_followed, c, &k));
                for d in was.behind.keys() {
                    behind.insert(*d);
                    if let Some(by) = self.behind.get_mut(d) {
                        by.remove(&k);
                        if by.is_empty() {
                            self.behind.remove(d);
                        }
                    }
                }
                was.found.iter().filter_map(|(.., c)| *c).filter(|c| !self.not_followed.contains_key(c)).for_each(|c| {
                    self.tree.not_followed.remove(&c);
                    out.told.insert(c);
                });
            }
            let Some(now) = now else { continue };
            // Its walk has the marks it had.
            let same = was.is_some_and(|was| was.found == now.found && was.round == now.round);
            if !same && !again.contains(&k) {
                self.attach(doc, &k, out);
            }
            if !same || again.contains(&k) {
                self.write(&k, &now);
            }
            now.nets.iter().for_each(|n| put(&mut self.marked_by_net, *n, k.clone()));
            now.devices.iter().for_each(|d| put(&mut self.marked_by_device, *d, k.clone()));
            for c in now.found.iter().filter_map(|(.., c)| *c) {
                put(&mut self.not_followed, c, k.clone());
                if self.tree.not_followed.insert(c) {
                    out.told.insert(c);
                }
            }
            for (d, c) in &now.behind {
                behind.insert(*d);
                self.behind.entry(*d).or_default().insert(k.clone(), *c);
            }
            self.marks.insert(k, now);
        }
        behind
    }

    /// Write `marks` in the walk of source `key`.
    fn write(&mut self, key: &SourceKey, marks: &Marks) {
        let Some((_, walk)) = self.tree.sources.get_mut(key) else { return };
        if marks.round {
            walk.left_out = walk.nets.clone();
            walk.elsewhere = walk.nets.clone();
        }
        for (p, n, _) in &marks.found {
            walk.left_out.insert(*n);
            walk.at.entry(*n).or_default().push((*p, To::LeftOut));
        }
    }

    /// Where the walk of source `key` ends at a device that may lead on to something no source counts, and at a power supply
    /// whose supply side is not told.
    fn marks_of(&self, doc: &Paths<'_>, key: &SourceKey, known: &mut BTreeMap<(DeviceId, NetKey), Rc<Past>>) -> Option<Marks> {
        let conn = doc.connectivity();
        let (ty, walk) = self.tree.sources.get(key)?;
        let mut out = Marks::default();
        for (p, n) in &walk.ends {
            let Some(c) = doc.connection_points().get(p).and_then(|x| x.device()) else { continue };
            if matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::PowerSupply(_))) {
                out.devices.insert(c);
                let fed = self.links.parents(&SourceKey { device: c, output: None }).next().is_some();
                if doc.point_role(*p) != Some(PointRole::Output) && !fed {
                    out.found.push((*p, *n, None));
                }
                continue;
            }
            let on: BTreeSet<NetKey> = load_tree::may_lead_to(doc, *p).into_iter().filter_map(|x| conn.net_of(&Node::ConnectionPoint(x))).collect();
            out.nets.extend(&on);
            let mut leads_on = false;
            for m in on {
                if walk.nets.contains(&m) || walk.fed_on.values().any(|n| *n == m) || doc.not_walked(m) {
                    continue;
                }
                let past = known.entry((c, m)).or_insert_with(|| Rc::new(self.past(doc, c, m))).clone();
                out.nets.extend(&past.nets);
                out.devices.extend(&past.devices);
                past.loads.iter().for_each(|d| {
                    out.behind.entry(*d).or_insert(c);
                });
                if past.counts {
                    leads_on = true;
                    break;
                }
            }
            if leads_on {
                out.found.push((*p, *n, Some(c)));
            }
        }
        // Whether current comes in at a pole fed both by its own breaker, round a contact, and by another source is not known.
        let net = |p: &ConnectionPointId| conn.net_of(&Node::ConnectionPoint(*p));
        for (supply, output) in load_tree::own_poles(doc, key, *ty, &load_tree::outputs(doc, key, *ty)) {
            if let (Some(n), Some(o)) = (net(&supply), net(&output))
                && walk.nets.contains(&n)
                && walk.parent.contains_key(&o)
            {
                out.nets.insert(n);
                out.round |= self.links.count_on(n) > 1;
            }
        }
        Some(out)
    }

    /// What is past net `n`, which device `c` may lead on to.
    fn past(&self, doc: &Paths<'_>, c: DeviceId, n: NetKey) -> Past {
        let mut walk = Walk::default();
        load_tree::walk_from(doc, Some(&SourceKey { device: c, output: None }), &[], &[], [n], &mut walk);
        let is_fed = |d: &DeviceId| self.links.feeding(*d).any(|k| self.tree.sources.get(k).is_some_and(|(_, w)| w.loads.contains_key(d)));
        let loads: BTreeSet<DeviceId> = walk.loads.keys().filter(|d| !is_fed(d)).copied().collect();
        // A source that feeds net `n` itself is no more of its load.
        let feeds = |k: &SourceKey| self.tree.sources.get(k).is_some_and(|(_, w)| w.nets.contains(&n));
        let counts = walk.bounded || !loads.is_empty() || walk.branches.iter().any(|k| self.links.parents(k).next().is_none() && !feeds(k));
        let shut = walk.shut.iter().filter_map(|p| doc.connectivity().net_of_connection_point(*p));
        let nets = walk.nets.iter().copied().chain(shut).chain([n]).collect();
        let devices = walk.loads.keys().copied().chain(walk.branches.iter().map(|k| k.device)).collect();
        Past { counts, loads, nets, devices }
    }

    /// Stage 5: whether a source reaches the devices touched, on a net touched or of `unfed`, and `more`; `told` has those of
    /// which something else is said now.
    fn find_unreached(
        &mut self, doc: &Paths<'_>, touched: &Touched, unfed: &BTreeSet<NetKey>, more: impl IntoIterator<Item = DeviceId>,
        told: &mut BTreeSet<DeviceId>,
    ) {
        let conn = doc.connectivity();
        let on = touched.nets.iter().chain(unfed).filter_map(|n| conn.net(*n)).flat_map(|net| &net.connection_points);
        let mut devices: BTreeSet<DeviceId> = on.filter_map(|p| doc.connection_points().get(p)?.device()).collect();
        devices.extend(touched.devices.iter().copied().chain(more));
        for c in devices {
            let now = self.unreached(doc, c);
            if self.tree.unreached.get(&c) != now.as_ref() {
                told.insert(c);
                match now {
                    Some(why) => drop(self.tree.unreached.insert(c, why)),
                    None => drop(self.tree.unreached.remove(&c)),
                }
            }
        }
    }

    /// Why no source reaches device `c`; none when one does, or when it is no load with a wire on it.
    fn unreached(&self, doc: &Paths<'_>, c: DeviceId) -> Option<Unreached> {
        // A slot's backplane does not give what the slot draws at its supply points.
        let feeds = |k: &SourceKey| self.tree.sources.get(k).is_some_and(|(ty, w)| *ty != SourceType::PlcBackplane && w.loads.contains_key(&c));
        if !load_tree::draws_when_reached(doc, c) || self.links.feeding(c).any(feeds) {
            return None;
        }
        let on = load_tree::load_nets(doc, c);
        if on.is_empty() {
            return None;
        }
        Some(match (on.iter().find_map(|n| self.unfed.get(n)), self.behind.get(&c).and_then(|by| by.values().next())) {
            (Some(p), _) => Unreached::Potential(p.clone()),
            (None, Some(d)) => Unreached::Past(*d),
            (None, None) => Unreached::NothingLeads,
        })
    }
}
