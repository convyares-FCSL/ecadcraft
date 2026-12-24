//! What lies past each join of a graph, seen from one of its places ([`super::ways`], [`super::wire_loads`]).
//!
//! # Semantics
//! - A place is **past** a join when some way there from the start, which visits no place twice, goes over the join.
//! - Joins that lie on rings with each other have the same past: everything that hangs on them beyond the place their rings
//!   are entered at. A join on no ring is the only way to what is past it.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Places of kind `N` and the joins between them. Two places can be joined more than once.
#[derive(Debug, Clone)]
pub(super) struct Graph<N> {
    at: BTreeMap<N, usize>,
    names: Vec<N>,
    /// Each place's joins: the other place and the join's number.
    next: Vec<Vec<(usize, usize)>>,
    joins: usize,
}

impl<N> Default for Graph<N> {
    fn default() -> Self {
        Graph { at: BTreeMap::new(), names: Vec::new(), next: Vec::new(), joins: 0 }
    }
}

/// A place as a search found it. Places are numbered in the order they were found, which puts all that is found past one
/// in the numbers after it.
#[derive(Debug, Clone, Copy)]
struct Seen<N> {
    name: N,
    place: usize,
    /// The join it was found by, and the place that led to it (its own for the start).
    by: Option<usize>,
    up: usize,
    /// The first place reached from here, or from past here, by another join.
    back: usize,
    /// The last place found past it.
    last: usize,
    /// The place the ring, or the single join, that leads here goes to first.
    top: usize,
}

/// What a search from one place found.
#[derive(Debug, Clone)]
pub(super) struct Found<N> {
    places: BTreeMap<usize, usize>,
    seen: Vec<Seen<N>>,
    /// The later found end of each join.
    end: BTreeMap<usize, usize>,
}

/// Where a join leads.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Over {
    /// The place its ring, or it alone, is entered at.
    pub(super) from: usize,
    /// All that is past it, by number.
    pub(super) past: Range<usize>,
    /// It is the only way there: it lies on no ring.
    pub(super) alone: bool,
}

impl<N: Ord + Copy> Graph<N> {
    pub(super) fn place(&mut self, n: N) -> usize {
        let (names, next) = (&mut self.names, &mut self.next);
        *self.at.entry(n).or_insert_with(|| {
            names.push(n);
            next.push(Vec::new());
            names.len() - 1
        })
    }

    pub(super) fn get(&self, n: N) -> Option<usize> {
        self.at.get(&n).copied()
    }

    /// Join `a` and `b`; the join's number.
    pub(super) fn join(&mut self, a: N, b: N) -> usize {
        let (a, b, join) = (self.place(a), self.place(b), self.joins);
        self.joins += 1;
        for (x, y) in [(a, b), (b, a)] {
            if let Some(v) = self.next.get_mut(x) {
                v.push((y, join));
            }
        }
        join
    }

    /// Search depth-first from `from`, never into the places `shut`.
    pub(super) fn search(&self, from: usize, shut: &BTreeSet<usize>) -> Found<N> {
        let mut found = Found { places: BTreeMap::new(), seen: Vec::new(), end: BTreeMap::new() };
        let mut way: Vec<(usize, usize)> = Vec::new();
        if let Some(i) = found.see(self, from, None, 0) {
            way.push((i, 0));
        }
        while let Some((i, tried)) = way.last_mut() {
            let i = *i;
            let Some(here) = found.seen.get(i).copied() else { break };
            if let Some((to, join)) = self.next.get(here.place).and_then(|v| v.get(*tried)).copied() {
                *tried += 1;
                if here.by == Some(join) || shut.contains(&to) {
                    continue;
                }
                match found.places.get(&to).copied() {
                    // Found past here by another way: said from its own side.
                    Some(j) if j > i => {}
                    Some(j) => {
                        found.end.insert(join, i);
                        if let Some(x) = found.seen.get_mut(i) {
                            x.back = x.back.min(j);
                        }
                    }
                    None => {
                        if let Some(j) = found.see(self, to, Some(join), i) {
                            found.end.insert(join, j);
                            way.push((j, 0));
                        }
                    }
                }
                continue;
            }
            way.pop();
            if i > 0
                && let Some(up) = found.seen.get_mut(here.up)
            {
                up.back = up.back.min(here.back);
                up.last = up.last.max(here.last);
            }
        }
        // A place is on a ring with the one that led to it when what is past it leads back beyond that one.
        for i in 1..found.seen.len() {
            let Some(x) = found.seen.get(i).copied() else { continue };
            let top = if x.back >= x.up { i } else { found.seen.get(x.up).map_or(i, |u| u.top) };
            if let Some(x) = found.seen.get_mut(i) {
                x.top = top;
            }
        }
        found
    }
}

impl<N: Copy> Found<N> {
    fn see(&mut self, g: &Graph<N>, place: usize, by: Option<usize>, up: usize) -> Option<usize> {
        let i = self.seen.len();
        let name = *g.names.get(place)?;
        self.places.insert(place, i);
        self.seen.push(Seen { name, place, by, up, back: i, last: i, top: i });
        Some(i)
    }

    /// The number of place `place`, if it was reached.
    pub(super) fn number(&self, place: usize) -> Option<usize> {
        self.places.get(&place).copied()
    }

    /// The places reached with a number in `range`, in order.
    pub(super) fn names_in(&self, range: &Range<usize>) -> impl Iterator<Item = N> + '_ {
        self.seen.get(range.start..range.end.min(self.seen.len())).unwrap_or_default().iter().map(|x| x.name)
    }

    pub(super) fn name(&self, number: usize) -> Option<N> {
        self.seen.get(number).map(|x| x.name)
    }

    /// Where the ring, or the join, that leads to place `number` goes: its first place, which stands for all of it. None
    /// for the start.
    pub(super) fn top(&self, number: usize) -> Option<usize> {
        self.seen.get(number).filter(|_| number > 0).map(|x| x.top)
    }

    /// The place the ring, or the join, that goes to `top` first is entered at, and all that is past it.
    pub(super) fn beyond(&self, top: usize) -> Option<(usize, Range<usize>)> {
        self.seen.get(top).map(|x| (x.up, top..x.last + 1))
    }

    /// The first place of the ring, or the join, that join `join` is part of; none when it was not reached.
    pub(super) fn top_of(&self, join: usize) -> Option<usize> {
        self.top(*self.end.get(&join)?)
    }

    /// Where join `join` leads; none when it was not reached.
    pub(super) fn over(&self, join: usize) -> Option<Over> {
        let end = self.seen.get(*self.end.get(&join)?)?;
        let (from, past) = self.beyond(self.top_of(join)?)?;
        Some(Over { from, past, alone: end.by == Some(join) && end.back > end.up })
    }
}
