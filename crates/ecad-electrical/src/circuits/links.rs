//! Which sources of the load tree come to a net, feed a device or feed another source, looked up instead of read from every walk.
//!
//! # Semantics
//! - [`Links`] says of a [`LoadTree`] what a pass through all its walks would: it is made of the whole tree, or kept with it, each
//!   walk put in and taken out as the tree changes.
//! - What is asked of one source ([`Links::is_under_a_supply`], [`Links::above`]) goes up or down from it alone.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{ConnectionPointId, DeviceId, NetKey};

use super::attached::{put, take};
use super::incoming::Entry;
use super::load_tree::{LoadTree, SourceKey, Walk};

type By<K> = BTreeMap<K, BTreeSet<SourceKey>>;

/// The walks of a load tree by what they came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Links {
    /// The sources that walked each net.
    nets: By<NetKey>,
    /// The sources that have each device as a load, or a source of it as a branch.
    feeds: By<DeviceId>,
    /// The sources straight above each source.
    parents: By<SourceKey>,
    /// The sources whose walk ends at each point.
    ends: By<ConnectionPointId>,
    /// The walks of the incoming supply on each net, to each device and to each source.
    incoming_nets: BTreeMap<NetKey, BTreeSet<Entry>>,
    incoming_feeds: BTreeMap<DeviceId, BTreeSet<Entry>>,
    incoming_parents: BTreeMap<SourceKey, BTreeSet<Entry>>,
}

fn all<'a, K: Ord>(by: &'a By<K>, k: &K) -> impl Iterator<Item = &'a SourceKey> + use<'a, K> {
    by.get(k).into_iter().flatten()
}

impl Links {
    pub(super) fn of(tree: &LoadTree) -> Links {
        let mut out = Links::default();
        for (key, (_, walk)) in tree.every_source() {
            out.put(key, walk);
        }
        tree.incoming.iter().for_each(|(e, walk)| out.put_incoming(*e, walk));
        out
    }

    /// Put in what source `key` walked.
    pub(super) fn put(&mut self, key: &SourceKey, walk: &Walk) {
        walk.nets.iter().for_each(|n| put(&mut self.nets, *n, key.clone()));
        let devices = walk.loads.keys().copied().chain(walk.branches.iter().map(|k| k.device));
        devices.for_each(|d| put(&mut self.feeds, d, key.clone()));
        walk.branches.iter().for_each(|b| put(&mut self.parents, b.clone(), key.clone()));
        walk.ends.keys().for_each(|t| put(&mut self.ends, *t, key.clone()));
    }

    /// Take out what source `key` walked: `walk`, as it was put in.
    pub(super) fn take(&mut self, key: &SourceKey, walk: &Walk) {
        walk.nets.iter().for_each(|n| take(&mut self.nets, n, key));
        let devices = walk.loads.keys().copied().chain(walk.branches.iter().map(|k| k.device));
        devices.for_each(|d| take(&mut self.feeds, &d, key));
        walk.branches.iter().for_each(|b| take(&mut self.parents, b, key));
        walk.ends.keys().for_each(|t| take(&mut self.ends, t, key));
    }

    /// Put in what the incoming supply walked from `e`.
    pub(super) fn put_incoming(&mut self, e: Entry, walk: &Walk) {
        walk.nets.iter().for_each(|n| put(&mut self.incoming_nets, *n, e));
        let devices = walk.loads.keys().copied().chain(walk.branches.iter().map(|k| k.device));
        devices.for_each(|d| put(&mut self.incoming_feeds, d, e));
        walk.branches.iter().for_each(|b| put(&mut self.incoming_parents, b.clone(), e));
    }

    /// Take out what the incoming supply walked from `e`: `walk`, as it was put in.
    pub(super) fn take_incoming(&mut self, e: Entry, walk: &Walk) {
        walk.nets.iter().for_each(|n| take(&mut self.incoming_nets, n, &e));
        let devices = walk.loads.keys().copied().chain(walk.branches.iter().map(|k| k.device));
        devices.for_each(|d| take(&mut self.incoming_feeds, &d, &e));
        walk.branches.iter().for_each(|b| take(&mut self.incoming_parents, b, &e));
    }

    /// The walks of the incoming supply on net `n`.
    pub(super) fn incoming_on(&self, n: NetKey) -> impl Iterator<Item = Entry> {
        self.incoming_nets.get(&n).into_iter().flatten().copied()
    }

    /// The walks of the incoming supply that feed device `d`, as a load or as a source under them.
    pub(super) fn incoming_feeding(&self, d: DeviceId) -> impl Iterator<Item = Entry> {
        self.incoming_feeds.get(&d).into_iter().flatten().copied()
    }

    /// Whether the incoming supply feeds source `key`.
    pub(super) fn incoming_feeds(&self, key: &SourceKey) -> bool {
        self.incoming_parents.contains_key(key)
    }

    /// The sources that walked net `n`.
    pub(super) fn on(&self, n: NetKey) -> impl Iterator<Item = &SourceKey> {
        all(&self.nets, &n)
    }

    /// Every net a source walked.
    pub(super) fn nets(&self) -> impl Iterator<Item = NetKey> {
        self.nets.keys().copied()
    }

    /// How many sources walked net `n`.
    pub(super) fn count_on(&self, n: NetKey) -> usize {
        self.nets.get(&n).map_or(0, BTreeSet::len)
    }

    /// The sources that feed device `d`, as a load or as a source under them.
    pub(super) fn feeding(&self, d: DeviceId) -> impl Iterator<Item = &SourceKey> {
        all(&self.feeds, &d)
    }

    /// Every device a source or the incoming supply feeds.
    pub(super) fn fed(&self) -> impl Iterator<Item = DeviceId> {
        self.feeds.keys().chain(self.incoming_feeds.keys()).copied()
    }

    /// The sources straight above source `key`.
    pub(super) fn parents(&self, key: &SourceKey) -> impl Iterator<Item = &SourceKey> {
        all(&self.parents, key)
    }

    /// The sources whose walk ends at point `t`.
    pub(super) fn ending_at(&self, t: ConnectionPointId) -> impl Iterator<Item = &SourceKey> {
        all(&self.ends, &t)
    }

    /// The sources `from` and all that feeds them, by others or not.
    pub(super) fn above(&self, from: impl IntoIterator<Item = SourceKey>) -> BTreeSet<SourceKey> {
        let (mut left, mut out): (Vec<SourceKey>, BTreeSet<SourceKey>) = (from.into_iter().collect(), BTreeSet::new());
        while let Some(k) = left.pop() {
            if !out.contains(&k) {
                left.extend(self.parents(&k).cloned());
                out.insert(k);
            }
        }
        out
    }

    /// Whether source `key` is a power supply or transformer, or is fed by one past sources that current passes through.
    pub(super) fn is_under_a_supply(&self, tree: &LoadTree, key: &SourceKey) -> bool {
        let (mut left, mut seen) = (vec![key], BTreeSet::new());
        while let Some(k) = left.pop() {
            let Some((ty, _)) = tree.sources.get(k) else { continue };
            if !ty.passes_through() {
                return true;
            }
            if seen.insert(k) {
                left.extend(self.parents(k));
            }
        }
        false
    }
}
