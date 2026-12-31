//! How the ways that lie side by side share a current.
//!
//! # Semantics
//! - A node is walked as a tree, so of two ways side by side one carries all and the other nothing. Each way that the walk left out closes a
//!   **loop** with the tree. A current is added round each loop so that nothing is left that would drive one there: every closed way is taken for
//!   a resistance like the others, and wires and joins for none.
//! - So two poles side by side have half each. Of two rows of ways side by side, one with two of them and one with one, the first has a third.
//! - A way with a wire past it carries nothing.
//! - Loops with no way in common do not touch each other, and are worked out one by one.
//! - Where one of the ways of such a loop carries at least so much, they all do.

use std::collections::{BTreeMap, BTreeSet};

use super::Walked;
use super::network::{Joined, Parts, plus};

/// Under this a loop drives nothing that could be told from rounding.
const NOTHING: f64 = 1e-12;

/// A way that the walk left out, with the links of the walk that lead from its one end round to the other: each with whether it is gone along as
/// it was walked, and those of them that are ways.
struct Loop {
    walk: Walked,
    links: Vec<(usize, bool)>,
}

/// Shares out what each link of the walk carries (`carried`, from its first end to its second, and whether that is all) among them and the ways
/// `left` out of it. Those are added to the walk.
pub(super) fn share(walked: &mut Vec<Walked>, carried: &mut Vec<(Parts, bool)>, left: Vec<Walked>, is_way: impl Fn(usize) -> bool) {
    if left.is_empty() {
        return;
    }
    // Each way is come to from both its ends.
    let mut met: BTreeSet<usize> = walked.iter().map(|w| w.link).filter(|link| is_way(*link)).collect();
    let left: Vec<Walked> = left.into_iter().filter(|w| met.insert(w.link)).collect();
    if left.is_empty() {
        return;
    }
    let up: BTreeMap<usize, usize> = walked.iter().enumerate().map(|(i, w)| (w.to, i)).collect();
    let mut depth: BTreeMap<usize, usize> = BTreeMap::new();
    for w in walked.iter() {
        depth.insert(w.to, depth.get(&w.from).copied().unwrap_or(0) + 1);
    }
    let loops: Vec<Loop> = left.into_iter().map(|walk| Loop { links: round(walk, walked, &up, &depth), walk }).collect();
    let is_way_at = |i: usize| walked.get(i).is_some_and(|w| is_way(w.link));

    // Which loops have a way in common.
    let mut together = Joined::new(loops.len());
    let mut first: BTreeMap<usize, usize> = BTreeMap::new();
    for (n, own) in loops.iter().enumerate() {
        for (i, _) in own.links.iter().filter(|(i, _)| is_way_at(*i)) {
            together.join(n, *first.entry(*i).or_insert(n));
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for n in 0..loops.len() {
        groups.entry(together.root(n)).or_default().push(n);
    }
    let mut round_each: Vec<(Parts, bool)> = vec![([0.0; 3], true); loops.len()];
    for group in groups.values() {
        let of: Vec<&Loop> = group.iter().filter_map(|n| loops.get(*n)).collect();
        let ways: Vec<BTreeMap<usize, f64>> = of
            .iter()
            .map(|own| own.links.iter().filter(|(i, _)| is_way_at(*i)).map(|(i, along)| (*i, if *along { 1.0 } else { -1.0 })).collect())
            .collect();
        let on: BTreeSet<usize> = ways.iter().flat_map(|ways| ways.keys().copied()).collect();
        let is_all = on.iter().filter_map(|i| carried.get(*i)).all(|(_, is_all)| *is_all);
        let around = around(&ways, carried);
        for (n, amps) in group.iter().zip(around) {
            if let Some(own) = round_each.get_mut(*n) {
                *own = (amps, is_all);
            }
        }
        for i in on {
            if let Some(own) = carried.get_mut(i) {
                own.1 = is_all;
            }
        }
    }
    for (own, (amps, is_all)) in loops.into_iter().zip(round_each) {
        for (i, along) in own.links {
            if let Some(link) = carried.get_mut(i) {
                link.0 = plus(link.0, amps, if along { 1.0 } else { -1.0 });
            }
        }
        walked.push(own.walk);
        carried.push((amps, is_all));
    }
}

/// The links of the walk from the second end of `left` round to its first, each with whether that goes along it.
fn round(left: Walked, walked: &[Walked], up: &BTreeMap<usize, usize>, depth: &BTreeMap<usize, usize>) -> Vec<(usize, bool)> {
    let deep = |p: usize| depth.get(&p).copied().unwrap_or(0);
    let (mut from, mut to) = (left.to, left.from);
    let mut out = Vec::new();
    while from != to {
        let from_is_deeper = deep(from) >= deep(to);
        let at = if from_is_deeper { &mut from } else { &mut to };
        let Some((i, link)) = up.get(at).and_then(|i| Some((*i, walked.get(*i)?))) else { return Vec::new() };
        *at = link.from;
        // Up from the one end is against the walk, and down to the other along it.
        out.push((i, !from_is_deeper));
    }
    out
}

/// The current round each loop of a group, by the ways each has of the walk. Its own way is one more in each, which no other has, so there is
/// always one answer.
fn around(ways: &[BTreeMap<usize, f64>], carried: &[(Parts, bool)]) -> Vec<Parts> {
    let size = ways.len();
    let common = |a: &BTreeMap<usize, f64>, b: &BTreeMap<usize, f64>| a.iter().filter_map(|(i, sign)| Some(sign * b.get(i)?)).sum::<f64>();
    let mut rows: Vec<(Vec<f64>, Parts)> = ways
        .iter()
        .enumerate()
        .map(|(n, own)| {
            let row = ways.iter().enumerate().map(|(m, other)| common(own, other) + if n == m { 1.0 } else { 0.0 }).collect();
            let drives = own.iter().fold([0.0; 3], |sum, (i, sign)| plus(sum, carried.get(*i).map_or([0.0; 3], |(amps, _)| *amps), -sign));
            (row, drives)
        })
        .collect();
    // What a loop has in common with another is never more than what the two have of their own, so no rows need changing over.
    for n in 0..size {
        let (done, below) = rows.split_at_mut(n + 1);
        let Some((own, drives)) = done.last() else { continue };
        let Some(most) = own.get(n).copied().filter(|most| most.abs() > NOTHING) else { continue };
        for (row, sum) in below {
            let by = row.get(n).copied().unwrap_or(0.0) / most;
            if by != 0.0 {
                row.iter_mut().zip(own).skip(n).for_each(|(a, b)| *a -= by * b);
                *sum = plus(*sum, *drives, -by);
            }
        }
    }
    let mut out = vec![[0.0; 3]; size];
    for n in (0..size).rev() {
        let Some((row, drives)) = rows.get(n) else { continue };
        let known = row.iter().zip(&out).skip(n + 1).fold(*drives, |sum, (a, amps)| plus(sum, *amps, -a));
        let most = row.get(n).copied().filter(|most| most.abs() > NOTHING);
        if let (Some(own), Some(most)) = (out.get_mut(n), most) {
            *own = plus([0.0; 3], known, 1.0 / most);
        }
    }
    out
}
