//! What the lines of a net meet, and whether an edit left it as it was.
//!
//! # Semantics
//! - **What a net's lines meet** is: which connection points its lines end at, which line lands on which, the order in which
//!   lines land along each line, and which lines end at one arrow, name or cable reference. Arrows joined with each other are
//!   one place. Where any of it stands on the page, how long a line is, how it runs, its page and the page's place in the
//!   book are no part of it.
//! - Two lines that land at one place on a line meet there, and a line that lands on the end of another meets that end. Slid
//!   apart, or slid together, what they meet is another.
//! - A line drawn, deleted or joined to another is a change, also when the net has the same points after it.
//!
//! The document is as the edit left it; the lines, arrows and cables as they were come from the edit's own ops. The cost is
//! n log n for a net of n lines.

use std::collections::{BTreeMap, BTreeSet};

use super::wire_order::walked;
use super::wire_walk::NEAR;
use crate::document::op::Op;
use crate::naming::id::{AidId, CableId, ConnectionPointId, RouteId};
use crate::objects::aid::Aid;
use crate::objects::route::{Route, RouteEnd};
use crate::{Cable, Document};

/// Where the lines at an arrow or a cable reference meet.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Meeting {
    Linked(AidId),
    Named(String),
    Alone(AidId),
    /// A cable reference, by the lowest of its points.
    Through(ConnectionPointId),
}

/// The lines that land at one place along a line, each with which of its ends does.
type Landed = BTreeSet<(RouteId, usize)>;

/// What an edit's ops changed, as it was before them.
pub(super) struct Before<'a> {
    doc: &'a Document,
    /// Each line changed, removed or made; `None` for one that was not there.
    routes: BTreeMap<RouteId, Option<&'a Route>>,
    aids: BTreeMap<AidId, Option<&'a Aid>>,
    cables: BTreeMap<CableId, Option<&'a Cable>>,
    /// The changed lines that ended at each point.
    at: BTreeMap<ConnectionPointId, Vec<RouteId>>,
    /// The changed lines that landed on each line.
    on: BTreeMap<RouteId, Vec<RouteId>>,
}

impl<'a> Before<'a> {
    /// `doc` as `ops` left it.
    pub(super) fn of(doc: &'a Document, ops: &'a [Op]) -> Before<'a> {
        let mut out =
            Before { doc, routes: BTreeMap::new(), aids: BTreeMap::new(), cables: BTreeMap::new(), at: BTreeMap::new(), on: BTreeMap::new() };
        for op in ops {
            // The first op on each says how it was.
            match op {
                Op::AddRoute { id, .. } => {
                    out.routes.entry(*id).or_insert(None);
                }
                Op::ModifyRoute { id, before: route, .. } | Op::RemoveRoute { id, route } => {
                    out.routes.entry(*id).or_insert(Some(route));
                }
                Op::CreateAid { id, .. } => {
                    out.aids.entry(*id).or_insert(None);
                }
                Op::ModifyAid { id, before: aid, .. } | Op::DeleteAid { id, aid } => {
                    out.aids.entry(*id).or_insert(Some(aid));
                }
                Op::CreateCable { id, .. } => {
                    out.cables.entry(*id).or_insert(None);
                }
                Op::ModifyCable { id, before: cable, .. } | Op::DeleteCable { id, cable } => {
                    out.cables.entry(*id).or_insert(Some(cable));
                }
                _ => {}
            }
        }
        for (r, route) in &out.routes {
            for e in route.iter().flat_map(|x| x.ends) {
                match e {
                    RouteEnd::Point(t) => out.at.entry(t).or_default().push(*r),
                    RouteEnd::On { route, .. } => out.on.entry(route).or_default().push(*r),
                    RouteEnd::Free => {}
                }
            }
        }
        out
    }

    /// Whether the net now made of `routes`, with its device points `points` and named points `named`, was made of the same
    /// lines before and they met the same.
    pub(super) fn same(&self, routes: &BTreeSet<RouteId>, points: &BTreeSet<ConnectionPointId>, named: &BTreeSet<ConnectionPointId>) -> bool {
        walked(routes.len());
        // A line that left the net.
        let gone = |r: &RouteId| !routes.contains(r);
        if points.iter().chain(named).filter_map(|t| self.at.get(t)).flatten().any(gone) {
            return false;
        }
        for r in routes {
            let (Some(was), Some(now)) = (self.route(*r), self.doc.routes.get(r)) else { return false };
            let end = |a: RouteEnd, b: RouteEnd| match (a, b) {
                (RouteEnd::On { route: a, .. }, RouteEnd::On { route: b, .. }) => a == b,
                (a, b) => a == b,
            };
            if !was.ends.into_iter().zip(now.ends).all(|(a, b)| end(a, b)) || self.on.get(r).into_iter().flatten().any(gone) {
                return false;
            }
            let landing: Vec<RouteId> = self.doc.tees_of(*r).collect();
            let moved = std::iter::once(r).chain(&landing).any(|x| self.routes.contains_key(x));
            if moved && along(*r, was, &landing, |x| self.route(x)) != along(*r, now, &landing, |x| self.doc.routes.get(&x)) {
                return false;
            }
        }
        // The same named points are one place: each place before is one now, and the other way round.
        let (mut to, mut from) = (BTreeMap::new(), BTreeMap::new());
        named.iter().filter(|t| self.doc.routes_at(**t).next().is_some()).all(|t| {
            let (Some(was), Some(now)) = (self.meeting(*t, true), self.meeting(*t, false)) else { return false };
            *to.entry(was.clone()).or_insert_with(|| now.clone()) == now && *from.entry(now).or_insert_with(|| was.clone()) == was
        })
    }

    fn route(&self, r: RouteId) -> Option<&'a Route> {
        self.routes.get(&r).copied().unwrap_or_else(|| self.doc.routes.get(&r))
    }

    fn aid(&self, a: AidId, before: bool) -> Option<&'a Aid> {
        self.aids.get(&a).copied().filter(|_| before).unwrap_or_else(|| self.doc.aids.get(&a))
    }

    /// Where the lines at named point `t` meet, before the edit or now.
    fn meeting(&self, t: ConnectionPointId, before: bool) -> Option<Meeting> {
        if let Some((k, _)) = self.doc.cable_point(t) {
            let cable = self.cables.get(&k).copied().filter(|_| before).unwrap_or_else(|| self.doc.cables.get(&k))?;
            return cable.cores.iter().find(|c| c.through.contains(&t))?.through.iter().min().map(|t| Meeting::Through(*t));
        }
        let a = self.doc.connection_points.get(&t)?.owner.aid()?;
        let aid = self.aid(a, before)?;
        let linked = aid.continuation_link().filter(|b| *b != a && self.aid(*b, before).and_then(Aid::continuation_link) == Some(a));
        Some(match (linked, super::continuation_key(aid)) {
            (Some(b), _) => Meeting::Linked(a.min(b)),
            (None, Some(name)) => Meeting::Named(name),
            (None, None) => Meeting::Alone(a),
        })
    }
}

/// What lands along line `r`, drawn as `route`, from its first end on: at the end itself, at each place on the way, and at the
/// other end. `landing` are the lines with an end on it, each as `line` has it.
fn along<'r>(r: RouteId, route: &Route, landing: &[RouteId], line: impl Fn(RouteId) -> Option<&'r Route>) -> Vec<Landed> {
    let (mut first, mut last) = (Landed::new(), Landed::new());
    let mut met: Vec<(f64, (RouteId, usize))> = Vec::new();
    for x in landing {
        for (i, e) in line(*x).into_iter().flat_map(|l| l.ends).enumerate() {
            let RouteEnd::On { route: on, at } = e else { continue };
            if on != r {
                continue;
            }
            let place = match route.along(at) {
                Some((s, len)) if s > NEAR && s < len - NEAR => {
                    met.push((s, (*x, i)));
                    continue;
                }
                Some((s, _)) if s > NEAR => &mut last,
                _ => &mut first,
            };
            place.insert((*x, i));
        }
    }
    met.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = vec![first];
    let mut at = f64::NEG_INFINITY;
    for (s, x) in met {
        match out.last_mut().filter(|_| s - at <= NEAR) {
            Some(here) => here.extend([x]),
            None => out.push(Landed::from([x])),
        }
        at = s;
    }
    out.push(last);
    out
}
