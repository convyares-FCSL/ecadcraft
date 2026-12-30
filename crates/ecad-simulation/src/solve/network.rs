//! Points joined into nodes, and the voltage of each node from the branches between them.
//!
//! # Semantics
//! - Every branch is a conductance with, for a source, a voltage in it. Conductances are plain numbers, so one pass gives the
//!   three parts of every voltage ([`Parts`]) together.
//! - A node is taken out by joining its neighbours straight to each other (a star turned into a mesh), the one with the
//!   fewest neighbours first. A circuit is a few rails with many loads between them, so hardly any new branch comes of it.
//!   Nothing is ever subtracted from a conductance, so a milliohm beside a megohm costs no accuracy.
//! - Each island of nodes with a source in it has one node at 0 V. An island without one is dead.

use std::collections::{BTreeMap, BTreeSet};

/// A voltage or a current: AC in phase, AC a quarter turn behind, DC.
pub(super) type Parts = [f64; 3];

/// Its size, whatever it is made of.
pub(super) fn size(p: Parts) -> f64 {
    p.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// `a` with `b` times `by` added to it.
pub(super) fn plus(a: Parts, b: Parts, by: f64) -> Parts {
    [a[0] + b[0] * by, a[1] + b[1] * by, a[2] + b[2] * by]
}

/// The part of `a` that goes along with `b`, times the size of `b`: watts, for volts and amps.
pub(super) fn dot(a: Parts, b: Parts) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Which things are joined, by any path.
pub(super) struct Joined(Vec<usize>);

impl Joined {
    pub(super) fn new(count: usize) -> Joined {
        Joined((0..count).collect())
    }

    /// The one that stands for everything joined to `of`. It must be under the count given.
    pub(super) fn root(&mut self, mut of: usize) -> usize {
        while self.0[of] != of {
            self.0[of] = self.0[self.0[of]];
            of = self.0[of];
        }
        of
    }

    pub(super) fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// A conductance between two nodes, with the voltage a source puts in it.
#[derive(Clone, Copy)]
pub(super) struct Branch {
    pub(super) nodes: [usize; 2],
    pub(super) siemens: f64,
    /// By how much a source lifts the first node over the second. Nothing for a load.
    pub(super) lifts: Parts,
}

impl Branch {
    /// The current from the first node to the second, through the branch.
    pub(super) fn current(&self, volts: &[Parts]) -> Parts {
        let across = plus(volts[self.nodes[0]], volts[self.nodes[1]], -1.0);
        plus([0.0; 3], plus(across, self.lifts, -1.0), self.siemens)
    }
}

/// The volts of each node, and the island each is in: `None` for a dead one, which stands at 0 V.
///
/// `zero` lists the nodes that may stand at 0 V, the best first: one for each source.
pub(super) fn node_volts(nodes: usize, branches: &[Branch], zero: &[usize]) -> (Vec<Parts>, Vec<Option<usize>>) {
    let mut joined = Joined::new(nodes);
    for b in branches {
        joined.join(b.nodes[0], b.nodes[1]);
    }
    let mut at_zero: BTreeMap<usize, usize> = BTreeMap::new();
    for z in zero {
        at_zero.entry(joined.root(*z)).or_insert(*z);
    }
    let islands: Vec<Option<usize>> = (0..nodes).map(|n| Some(joined.root(n)).filter(|r| at_zero.contains_key(r))).collect();

    let mut between: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); nodes];
    let mut fed: Vec<Parts> = vec![[0.0; 3]; nodes];
    for b in branches {
        let [x, y] = b.nodes;
        if x == y || islands[x].is_none() {
            continue;
        }
        *between[x].entry(y).or_insert(0.0) += b.siemens;
        *between[y].entry(x).or_insert(0.0) += b.siemens;
        fed[x] = plus(fed[x], b.lifts, b.siemens);
        fed[y] = plus(fed[y], b.lifts, -b.siemens);
    }

    let stays: BTreeSet<usize> = at_zero.values().copied().collect();
    let mut next: BTreeSet<(usize, usize)> =
        (0..nodes).filter(|n| islands[*n].is_some() && !stays.contains(n)).map(|n| (between[n].len(), n)).collect();
    let mut taken: Vec<(usize, f64, Vec<(usize, f64)>)> = Vec::with_capacity(next.len());
    while let Some((_, node)) = next.pop_first() {
        let around: Vec<(usize, f64)> = std::mem::take(&mut between[node]).into_iter().collect();
        let sum: f64 = around.iter().map(|(_, g)| g).sum();
        for (i, (a, ga)) in around.iter().enumerate() {
            let before = between[*a].len();
            between[*a].remove(&node);
            for (j, (b, gb)) in around.iter().enumerate() {
                if i != j {
                    *between[*a].entry(*b).or_insert(0.0) += ga * gb / sum;
                }
            }
            if next.remove(&(before, *a)) {
                next.insert((between[*a].len(), *a));
            }
            fed[*a] = plus(fed[*a], fed[node], ga / sum);
        }
        taken.push((node, sum, around));
    }

    let mut volts: Vec<Parts> = vec![[0.0; 3]; nodes];
    for (node, sum, around) in taken.iter().rev() {
        let total = around.iter().fold(fed[*node], |v, (other, g)| plus(v, volts[*other], *g));
        volts[*node] = plus([0.0; 3], total, 1.0 / sum);
    }
    (volts, islands)
}
