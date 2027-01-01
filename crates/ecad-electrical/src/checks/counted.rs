//! What a row that counts over the project (`22 wires have no rating data`) counts, by id.
//!
//! The row is on each of them as it is on what a sentence names ([`super::shown`]), and they are no part of its finding: the
//! row is about the project and its count (`docs/design/checks.md`).
//!
//! The things are kept in groups shared by the copies of the row, so a copy costs nothing, a change copies one group, and two
//! copies are compared by the groups that differ.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::About;
use super::about::Place;

/// The things a row counts.
#[derive(Debug, Clone, Default)]
pub struct Counted {
    groups: BTreeMap<u8, Arc<BTreeSet<Place>>>,
    len: usize,
}

/// The group `p` is kept in.
fn group(p: &Place) -> u8 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    p.hash(&mut h);
    (h.finish() & 0xff) as u8
}

impl PartialEq for Counted {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.apart(other).next().is_none()
    }
}

impl Eq for Counted {}

impl Counted {
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    pub(crate) fn insert(&mut self, p: Place) {
        let g = self.groups.entry(group(&p)).or_default();
        if !g.contains(&p) {
            Arc::make_mut(g).insert(p);
            self.len += 1;
        }
    }

    pub(crate) fn remove(&mut self, p: Place) {
        let k = group(&p);
        let Some(g) = self.groups.get_mut(&k).filter(|g| g.contains(&p)) else { return };
        Arc::make_mut(g).remove(&p);
        self.len -= 1;
        if g.is_empty() {
            self.groups.remove(&k);
        }
    }

    pub(super) fn has(&self, p: &Place) -> bool {
        self.groups.get(&group(p)).is_some_and(|g| g.contains(p))
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = Place> {
        self.groups.values().flat_map(|g| g.iter().copied())
    }

    /// What is in this and not in `other`.
    pub(super) fn not_in<'a>(&'a self, other: &'a Counted) -> impl Iterator<Item = Place> + 'a {
        self.groups.iter().flat_map(move |(k, g)| {
            let theirs = other.groups.get(k);
            // A group the two share is not gone through.
            let others = Some(g).filter(|g| !theirs.is_some_and(|o| Arc::ptr_eq(o, g)));
            others.into_iter().flat_map(|g| g.iter().copied()).filter(move |p| !theirs.is_some_and(|o| o.contains(p)))
        })
    }

    /// What is in one of the two alone.
    fn apart<'a>(&'a self, other: &'a Counted) -> impl Iterator<Item = Place> + 'a {
        self.not_in(other).chain(other.not_in(self))
    }
}

impl FromIterator<Place> for Counted {
    fn from_iter<I: IntoIterator<Item = Place>>(places: I) -> Self {
        let mut out = Counted::default();
        places.into_iter().for_each(|p| out.insert(p));
        out
    }
}

impl FromIterator<About> for Counted {
    fn from_iter<I: IntoIterator<Item = About>>(of: I) -> Self {
        of.into_iter().map(Place::About).collect()
    }
}
