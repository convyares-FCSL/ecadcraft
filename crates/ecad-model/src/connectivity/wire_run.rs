//! The order a net is wired in, as a list: each connection point with the one it is wired from.
//!
//! # Semantics
//! - A net's wires make a tree. It reads from its first point: along each wire to the next point, a branch to its end
//!   before the next one, those that leave one point in the order of the net's wires ([`crate::Wire::net_order`]).
//! - **The first point** of an order a person chose is the end the net's first wire is wired from
//!   ([`crate::Wire::order_from`]). Otherwise it is an end of that wire: the one on the device that feeds the net
//!   ([`super::source`]), else the one that ends the run, else the wire's first end.
//! - A person changes the order by moving one point ([`Run::moved`]): it is cut out, its neighbours joined to each
//!   other, and wired between the point it is put after and what was wired from that one next.
//!
//! This module only works orders out; [`super::wire_order::reorder`] makes the wires.

use std::collections::{BTreeMap, BTreeSet};

use super::source::source_at;
use crate::Document;
use crate::naming::id::{ConnectionPointId, NetId};
use crate::objects::wire::End;

/// One point of a run and the one it is wired from; `None` for the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stop {
    pub point: ConnectionPointId,
    pub from: Option<ConnectionPointId>,
}

/// The order a net is wired in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Run {
    pub stops: Vec<Stop>,
    /// A person chose it ([`crate::Wire::order_from`]).
    pub chosen: bool,
}

impl Run {
    /// The order net `net` is wired in; empty for a net with no wire. Reads the net's wires only.
    pub fn of(doc: &Document, net: NetId) -> Run {
        let mut wires: Vec<_> = doc.wires_of_net(net).filter_map(|w| Some((w, doc.wires.get(&w)?))).collect();
        wires.sort_by_key(|(id, w)| (w.net_order, *id));
        let pairs: Vec<[ConnectionPointId; 2]> = wires.iter().map(|(_, w)| w.ends).collect();
        let Some([a, b]) = pairs.first().copied() else { return Run::default() };
        let goes_on = |t| pairs.iter().skip(1).any(|p| p.contains(&t));
        let first = match wires.first().and_then(|(_, w)| w.order_from) {
            Some(End::A) => a,
            Some(End::B) => b,
            None => {
                let fed = [a, b].map(|t| source_at(doc, t).is_some());
                let b_first = if fed[0] == fed[1] { goes_on(a) && !goes_on(b) } else { fed[1] };
                if b_first { b } else { a }
            }
        };
        Run { stops: along(&pairs, first), chosen: wires.iter().any(|(_, w)| w.order_from.is_some()) }
    }

    /// The first point, then each the run reaches from it.
    pub fn first(&self) -> Option<ConnectionPointId> {
        self.stops.first().map(|s| s.point)
    }

    /// The run with `point` put after `after` (first, with `None`); `None` when either is not on it, or nothing changes.
    pub fn moved(&self, point: ConnectionPointId, after: Option<ConnectionPointId>) -> Option<Run> {
        let mut stops = self.stops.clone();
        let at = stops.iter().position(|s| s.point == point)?;
        if after == Some(point) || (at == 0 && after.is_none()) {
            return None;
        }
        let gone = stops.remove(at);
        // What was wired from it is wired from the one before it; with none before it, the first of them leads.
        let mut lead = gone.from;
        for s in stops.iter_mut().filter(|s| s.from == Some(point)) {
            s.from = lead;
            lead = lead.or(Some(s.point));
        }
        let to = match after {
            Some(a) => stops.iter().position(|s| s.point == a)? + 1,
            None => 0,
        };
        if let Some(next) = stops.get_mut(to).filter(|s| s.from == after) {
            next.from = Some(point);
        }
        stops.insert(to, Stop { point, from: after });
        (stops != self.stops).then_some(Run { stops, chosen: true })
    }

    /// The pairs of points it wires, in order, each from the point met first.
    pub fn pairs(&self) -> Vec<[ConnectionPointId; 2]> {
        self.stops.iter().filter_map(|s| Some([s.from?, s.point])).collect()
    }
}

/// The points `pairs` join, from `first` on. A pair that closes a loop, or is on no way from `first`, is left out.
pub(super) fn along(pairs: &[[ConnectionPointId; 2]], first: ConnectionPointId) -> Vec<Stop> {
    let mut to: BTreeMap<ConnectionPointId, Vec<ConnectionPointId>> = BTreeMap::new();
    for [a, b] in pairs {
        to.entry(*a).or_default().push(*b);
        to.entry(*b).or_default().push(*a);
    }
    let mut seen: BTreeSet<ConnectionPointId> = BTreeSet::new();
    let mut out = Vec::new();
    let mut open = vec![Stop { point: first, from: None }];
    while let Some(s) = open.pop() {
        if !seen.insert(s.point) {
            continue;
        }
        out.push(s);
        let next = to.remove(&s.point).unwrap_or_default();
        open.extend(next.into_iter().rev().map(|point| Stop { point, from: Some(s.point) }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pairs: &[[u128; 2]]) -> Run {
        let pairs: Vec<_> = pairs.iter().map(|p| p.map(ConnectionPointId)).collect();
        Run { stops: along(&pairs, pairs[0][0]), chosen: false }
    }

    fn moved(r: &Run, point: u128, after: Option<u128>) -> Option<Vec<[u128; 2]>> {
        Some(r.moved(ConnectionPointId(point), after.map(ConnectionPointId))?.pairs().iter().map(|p| p.map(|t| t.0)).collect())
    }

    #[test]
    fn a_point_moved_is_cut_out_and_wired_after_the_one_it_is_put_under() {
        let chain = run(&[[1, 2], [2, 3], [3, 4]]);
        assert_eq!(moved(&chain, 4, Some(1)), Some(vec![[1, 4], [4, 2], [2, 3]]));
        assert_eq!(moved(&chain, 1, Some(3)), Some(vec![[2, 3], [3, 1], [1, 4]]));
        assert_eq!(moved(&chain, 3, None), Some(vec![[3, 1], [1, 2], [2, 4]]));
        // Where it is already, and a point that is not on the run.
        assert_eq!((moved(&chain, 2, Some(1)), moved(&chain, 1, None), moved(&chain, 9, Some(1))), (None, None, None));
        // An earth bar with a branch from each: only what is moved is wired another way.
        let star = run(&[[1, 2], [1, 3], [1, 4]]);
        assert_eq!(moved(&star, 4, Some(2)), Some(vec![[1, 2], [2, 4], [1, 3]]));
        assert_eq!(moved(&star, 1, Some(4)), Some(vec![[2, 3], [2, 4], [4, 1]]));
    }
}
