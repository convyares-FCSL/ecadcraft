//! Points joined into nodes, and the voltage of each node from the branches between them.
//!
//! # Semantics
//! - Every branch is a conductance with, for a source, a voltage in it. Conductances are plain numbers, so one pass gives the
//!   three parts of every voltage ([`Parts`]) together.
//! - A node is taken out by joining its neighbours straight to each other (a star turned into a mesh), the one with the
//!   fewest neighbours first. A circuit is a few rails with many loads between them, so hardly any new branch comes of it.
//!   Nothing is ever subtracted from a conductance, so a milliohm beside a megohm costs no accuracy.
//! - Each island of nodes with a source in it has one node at 0 V. An island without one is dead.
//! - **The circuit is cut at its rails**: what hangs together only by way of them is one [`Part`] each. A part is worked out down to what it is
//!   between its rails, then the rails among themselves, and then the volts go back into each part. That is the same order of taking out nodes for
//!   the whole, so nothing is left out: what a part draws is felt in all the others, by way of the rails.
//! - A part in which no branch changed is not worked out again ([`Kept`]). Only the volts of its rails go into it anew.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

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
#[derive(Clone, Copy, PartialEq)]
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

/// What is worked out between some nodes, each by its place among them.
struct Net {
    /// The nodes, the lowest first.
    nodes: Vec<usize>,
    between: Vec<BTreeMap<usize, f64>>,
    fed: Vec<Parts>,
}

/// A node that was taken out: what it was joined to by then, by their nodes, all of that together, and what fed it.
struct Out {
    node: usize,
    around: Vec<(usize, f64)>,
    siemens: f64,
    fed: Parts,
}

impl Out {
    /// Its volts, from those of what it was joined to.
    fn volts(&self, volts: &[Parts]) -> Parts {
        let total = self.around.iter().fold(self.fed, |sum, (other, g)| plus(sum, volts[*other], *g));
        plus([0.0; 3], total, 1.0 / self.siemens)
    }
}

impl Net {
    fn of(mut nodes: Vec<usize>) -> Net {
        nodes.sort_unstable();
        nodes.dedup();
        Net { between: vec![BTreeMap::new(); nodes.len()], fed: vec![[0.0; 3]; nodes.len()], nodes }
    }

    fn join(&mut self, ends: [usize; 2], siemens: f64) {
        let [Ok(x), Ok(y)] = ends.map(|node| self.nodes.binary_search(&node)) else { return };
        *self.between[x].entry(y).or_insert(0.0) += siemens;
        *self.between[y].entry(x).or_insert(0.0) += siemens;
    }

    fn feed(&mut self, node: usize, amps: Parts, by: f64) {
        if let Ok(x) = self.nodes.binary_search(&node) {
            self.fed[x] = plus(self.fed[x], amps, by);
        }
    }

    fn place(&mut self, branch: &Branch) {
        self.join(branch.nodes, branch.siemens);
        self.feed(branch.nodes[0], branch.lifts, branch.siemens);
        self.feed(branch.nodes[1], branch.lifts, -branch.siemens);
    }

    /// Takes every node out but those that stay, and says how, the first first.
    fn take_out(&mut self, stays: impl Fn(usize) -> bool) -> Vec<Out> {
        let mut next: BTreeSet<(usize, usize)> =
            self.nodes.iter().enumerate().filter(|(_, node)| !stays(**node)).map(|(x, _)| (self.between[x].len(), x)).collect();
        let mut taken = Vec::with_capacity(next.len());
        while let Some((_, x)) = next.pop_first() {
            let around: Vec<(usize, f64)> = std::mem::take(&mut self.between[x]).into_iter().collect();
            let sum: f64 = around.iter().map(|(_, g)| g).sum();
            for (i, (a, ga)) in around.iter().enumerate() {
                let before = self.between[*a].len();
                self.between[*a].remove(&x);
                for (j, (b, gb)) in around.iter().enumerate() {
                    if i != j {
                        *self.between[*a].entry(*b).or_insert(0.0) += ga * gb / sum;
                    }
                }
                if next.remove(&(before, *a)) {
                    next.insert((self.between[*a].len(), *a));
                }
                self.fed[*a] = plus(self.fed[*a], self.fed[x], ga / sum);
            }
            let around = around.into_iter().map(|(other, g)| (self.nodes[other], g)).collect();
            taken.push(Out { node: self.nodes[x], around, siemens: sum, fed: self.fed[x] });
        }
        taken
    }
}

/// The nodes between some rails, as they look from these.
struct Part {
    /// All that it was worked out from: each branch, and of its ends whether they are nodes of the part and no rail.
    made_of: Vec<(Branch, [bool; 2])>,
    taken: Vec<Out>,
    /// What it is between the rails it lies at.
    between: Vec<([usize; 2], f64)>,
    fed: Vec<(usize, Parts)>,
}

impl Part {
    fn of(made_of: Vec<(Branch, [bool; 2])>, is_rail: &[bool]) -> Part {
        let mut net = Net::of(made_of.iter().flat_map(|(b, _)| b.nodes).collect());
        made_of.iter().for_each(|(b, _)| net.place(b));
        let taken = net.take_out(|node| is_rail[node]);
        let rails = || net.nodes.iter().enumerate().filter(|(_, node)| is_rail[**node]);
        let once = |x: usize| net.between[x].range(x + 1..).map(|(y, g)| (net.nodes[*y], *g));
        let between = rails().flat_map(|(x, node)| once(x).map(|(other, g)| ([*node, other], g))).collect();
        let fed = rails().map(|(x, node)| (*node, net.fed[x])).collect();
        Part { made_of, taken, between, fed }
    }
}

/// The parts of a circuit as they were worked out last, each by its lowest node, the lowest first. It says nothing of the circuit that its
/// solution does not, so it makes no difference between two.
#[derive(Clone, Default)]
pub(super) struct Kept {
    parts: Vec<(usize, Arc<Part>)>,
    /// How many nodes were taken out in this solve.
    pub(super) worked_out: usize,
}

impl Kept {
    /// It for another solve, which counts for itself.
    pub(super) fn again(&self) -> Kept {
        Kept { worked_out: 0, parts: self.parts.clone() }
    }

    /// Drops the parts, so that every one is worked out anew.
    pub(super) fn forget(&mut self) {
        self.parts.clear();
    }
}

impl PartialEq for Kept {
    fn eq(&self, _: &Kept) -> bool {
        true
    }
}

impl fmt::Debug for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kept").finish_non_exhaustive()
    }
}

/// The volts of each node, and the island each is in: `None` for a dead one, which stands at 0 V.
///
/// `zero` lists the nodes that may stand at 0 V, the best first: one for each source. `rails` are the nodes between which the circuit is cut
/// into parts. Any will do: they change the work and not the volts.
pub(super) fn node_volts(nodes: usize, branches: &[Branch], zero: &[usize], rails: &[usize], kept: &mut Kept) -> (Vec<Parts>, Vec<Option<usize>>) {
    let mut joined = Joined::new(nodes);
    for b in branches {
        joined.join(b.nodes[0], b.nodes[1]);
    }
    let mut at_zero: BTreeMap<usize, usize> = BTreeMap::new();
    for z in zero {
        at_zero.entry(joined.root(*z)).or_insert(*z);
    }
    let islands: Vec<Option<usize>> = (0..nodes).map(|n| Some(joined.root(n)).filter(|r| at_zero.contains_key(r))).collect();

    // What stands at 0 V is as good as a rail.
    let mut is_rail = vec![false; nodes];
    rails.iter().chain(at_zero.values()).for_each(|node| is_rail[*node] = true);
    let does = || branches.iter().filter(|b| b.nodes[0] != b.nodes[1] && islands[b.nodes[0]].is_some());
    let mut inner = Joined::new(nodes);
    for b in does().filter(|b| b.nodes.iter().all(|node| !is_rail[*node])) {
        inner.join(b.nodes[0], b.nodes[1]);
    }
    let mut main = Net::of((0..nodes).filter(|n| is_rail[*n] && islands[*n].is_some()).collect());
    let mut lies: Vec<(usize, usize, &Branch)> = Vec::new();
    for (i, b) in does().enumerate() {
        match b.nodes.iter().find(|node| !is_rail[**node]) {
            Some(node) => lies.push((inner.root(*node), i, b)),
            None => main.place(b),
        }
    }
    lies.sort_unstable_by_key(|(part, i, _)| (*part, *i));

    let mut parts: Vec<(usize, Arc<Part>)> = Vec::new();
    for own in lies.chunk_by(|a, b| a.0 == b.0) {
        let Some((lowest, ..)) = own.first() else { continue };
        let made_of = || own.iter().map(|(_, _, b)| (**b, b.nodes.map(|node| !is_rail[node])));
        let was = kept.parts.binary_search_by_key(lowest, |(node, _)| *node).ok().and_then(|i| kept.parts.get(i));
        let part = if let Some((_, was)) = was.filter(|(_, was)| was.made_of.iter().copied().eq(made_of())) {
            was.clone()
        } else {
            let part = Part::of(made_of().collect(), &is_rail);
            kept.worked_out += part.taken.len();
            Arc::new(part)
        };
        part.between.iter().for_each(|(ends, siemens)| main.join(*ends, *siemens));
        part.fed.iter().for_each(|(node, amps)| main.feed(*node, *amps, 1.0));
        parts.push((*lowest, part));
    }

    let stays: BTreeSet<usize> = at_zero.values().copied().collect();
    let taken = main.take_out(|node| stays.contains(&node));
    kept.worked_out += taken.len();
    let mut volts: Vec<Parts> = vec![[0.0; 3]; nodes];
    for out in taken.iter().rev().chain(parts.iter().flat_map(|(_, part)| part.taken.iter().rev())) {
        volts[out.node] = out.volts(&volts);
    }
    kept.parts = parts;
    (volts, islands)
}
