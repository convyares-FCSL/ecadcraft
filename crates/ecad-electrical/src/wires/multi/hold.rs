//! What the end of a set of wires is on: a device's connection points, the open ends of wires, the middle of wires, or
//! nothing.
//!
//! # Semantics
//! - From a connection point the set takes that one and the next ones of its device on the same side, left to right or top
//!   to bottom: a breaker's poles, a card's channels, a strip's terminals. From a wire's open end, or its middle, it takes
//!   the next wires beside it the same way.
//! - With fewer than the set has wires, the rest are free, beside the last at the same spacing.
//! - Wires named by their potential take the wire that carries it, where the ones beside the first do.
//!
//! O(what is on the page).

use std::collections::BTreeMap;

use ecad_model::document::sheet::unit_scale;
use ecad_model::geometry::point::Compass;
use ecad_model::{ConnectionPointId, Document, End, PageId, Pt, RepresentationId, RouteId};

use super::lay::{across, along, way};
use crate::wires::joining::{end_point, joinable_ends_at, line_potential};
use crate::wires::placing::route_at;
use crate::wires::{ON_WIRE, router};

const EPS: f64 = 1e-6;
/// Wires further apart than this many millimetres do not run as one.
const ONE_RUN_MM: f64 = 25.0;

/// How much wider a symbol is taken to be along the side its points are on.
const WIDER: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Open,
    /// Connection points, or the open ends of wires: each wire has its own place to end at.
    Points,
    /// The middle of wires: each wire ends on its own, wherever along it.
    Lines,
}

/// What one wire of the set is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Met {
    Free,
    Point(ConnectionPointId),
    Line(RouteId),
}

/// What an end of the set is on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hold {
    pub kind: Kind,
    /// Where each wire is there, first wire first; empty when it is on nothing.
    pub at: Vec<Pt>,
    pub on: Vec<Met>,
    /// The way a wire leaves the points.
    pub way: Option<Pt>,
    /// The body the first wire's point is on, wide enough across that a wire leaves it by the side the points are on.
    pub body: Option<(Pt, Pt)>,
}

/// What to look for at an end.
#[derive(Debug, Clone, Copy)]
pub struct Look<'a> {
    pub wires: usize,
    /// Each wire's potential, where it is named.
    pub potentials: &'a [Option<String>],
    /// The spacing of the free ones where only one was found.
    pub spacing: f64,
    /// How near a connection point an end must be to be on it.
    pub tolerance: f64,
    /// The ends of wires that are never joined (a cable's reference).
    pub quiet: &'a [Pt],
}

impl Hold {
    /// How many wires are on something.
    pub fn found(&self) -> usize {
        self.on.iter().filter(|m| **m != Met::Free).count()
    }

    /// How far each place is from the first, across the run.
    pub(super) fn widths(&self) -> Vec<f64> {
        let Some(first) = self.at.first() else { return Vec::new() };
        self.at.iter().map(|p| self.way.map_or_else(|| p.dist(*first), |u| (across(u, *p) - across(u, *first)).abs())).collect()
    }

    /// The side of the first the others are on, for a leg the way `u`.
    pub(super) fn side(&self, u: Pt) -> f64 {
        match self.at.as_slice() {
            [a, b, ..] if across(u, *b) < across(u, *a) => -1.0,
            _ => 1.0,
        }
    }

    /// Whether the places are beside each other for a leg the way `u`.
    pub(super) fn apart(&self, u: Pt) -> bool {
        self.at.iter().zip(self.at.iter().skip(1)).all(|(a, b)| (across(u, *a) - across(u, *b)).abs() > EPS)
    }

    /// `found` in order, and free places after them up to the number of wires.
    fn filled(kind: Kind, found: Vec<(Pt, Met)>, way: Option<Pt>, beside: Pt, look: &Look<'_>) -> Hold {
        let (mut at, mut on): (Vec<Pt>, Vec<Met>) = found.into_iter().take(look.wires).unzip();
        let step = match at.as_slice() {
            [.., a, b] => Pt::new(b.x - a.x, b.y - a.y),
            _ => Pt::new(beside.x * look.spacing, beside.y * look.spacing),
        };
        while let Some(last) = at.last().copied().filter(|_| at.len() < look.wires) {
            at.push(Pt::new(last.x + step.x, last.y + step.y));
            on.push(Met::Free);
        }
        Hold { kind, at, on, way, body: None }
    }

    /// What an end at `at` on `page` is on; `toward` says which side of a terminal the set is on.
    pub fn at(doc: &Document, page: PageId, at: Pt, toward: Option<Pt>, look: &Look<'_>) -> Hold {
        Self::on_points(doc, page, at, toward, look)
            .or_else(|| Self::on_open_ends(doc, page, at, look))
            .or_else(|| Self::on_lines(doc, page, at, look))
            .unwrap_or_default()
    }

    fn on_points(doc: &Document, page: PageId, at: Pt, toward: Option<Pt>, look: &Look<'_>) -> Option<Hold> {
        let shown = ecad_model::connectivity::derive::connection_point_positions(doc, page);
        let (t, rep, p) =
            shown.iter().filter(|(_, _, p)| p.near(at, look.tolerance)).min_by(|a, b| a.2.dist(at).total_cmp(&b.2.dist(at))).copied()?;
        let point = doc.connection_points().get(&t)?;
        let mates = shown.iter().filter(|(x, _, _)| doc.connection_points().get(x).is_some_and(|c| c.owner == point.owner));
        let edge = |x: &ConnectionPointId| doc.connection_points().get(x).and_then(|c| c.key.as_ref()).and_then(|k| k.edge());
        if let Some(side) = edge(&t) {
            return Self::on_terminals(mates.filter_map(|(x, r, p)| Some((*x, *r, *p, edge(x)?))), (rep, side), toward, look);
        }
        let mut bodies: BTreeMap<RepresentationId, Option<(Pt, Pt)>> = BTreeMap::new();
        let mut body = |r: RepresentationId| {
            *bodies.entry(r).or_insert_with(|| {
                let (def, placement) = crate::devices::tags::rep_definition(doc, doc.representations().get(&r)?)?;
                crate::devices::texts::placed_box(def, &placement)
            })
        };
        // A continuation arrow and a point drawn by hand have no side of their own to leave by.
        let mine = body(rep)?;
        let mates: Vec<_> = mates.collect();
        // A point on the corner of its symbol (the last pole) is on the side the others are on.
        let mut best: Option<(Pt, Vec<(Pt, Met)>)> = None;
        for out in router::ways_out(p, mine) {
            let level = |q: Pt| (along(out, q) - along(out, p)).abs() < EPS;
            let same = |r: RepresentationId, q: Pt, body: &mut dyn FnMut(RepresentationId) -> Option<(Pt, Pt)>| {
                body(r).is_some_and(|b| router::ways_out(q, b).contains(&out))
            };
            let row: Vec<(Pt, Met)> =
                mates.iter().filter(|(_, r, q)| level(*q) && same(*r, *q, &mut body)).map(|(x, _, q)| (*q, Met::Point(*x))).collect();
            if best.as_ref().is_none_or(|b| row.len() > b.1.len()) {
                best = Some((out, row));
            }
        }
        let (out, row) = best?;
        let beside = next_way(out);
        let mut hold = Self::filled(Kind::Points, from_here(row, p, beside), Some(out), beside, look);
        // Wider than it is, so that the nearest side is the one the wires leave by.
        let wide = Pt::new(out.y.abs() * WIDER, out.x.abs() * WIDER);
        hold.body = Some((Pt::new(mine.0.x - wide.x, mine.0.y - wide.y), Pt::new(mine.1.x + wide.x, mine.1.y + wide.y)));
        Some(hold)
    }

    /// The terminals of a strip in one row, from the one of `mine`, on the side facing `toward`.
    fn on_terminals(
        edges: impl Iterator<Item = (ConnectionPointId, RepresentationId, Pt, Compass)>, mine: (RepresentationId, Compass), toward: Option<Pt>,
        look: &Look<'_>,
    ) -> Option<Hold> {
        let mut blocks: BTreeMap<RepresentationId, Vec<(ConnectionPointId, Pt, Compass)>> = BTreeMap::new();
        for (t, r, p, c) in edges {
            blocks.entry(r).or_default().push((t, p, c));
        }
        let middle = |v: &[(ConnectionPointId, Pt, Compass)]| {
            let n = v.len().max(1) as f64;
            Pt::new(v.iter().map(|x| x.1.x).sum::<f64>() / n, v.iter().map(|x| x.1.y).sum::<f64>() / n)
        };
        let own = blocks.get(&mine.0)?;
        let c = middle(own);
        let nearest = |level: bool| {
            let line = |q: Pt| if level { (q.y - c.y, q.x - c.x) } else { (q.x - c.x, q.y - c.y) };
            blocks
                .values()
                .map(|v| line(middle(v)))
                .filter(|(off, far)| off.abs() < EPS && far.abs() > EPS)
                .map(|(_, far)| far.abs())
                .reduce(f64::min)
        };
        // The row is the line the nearest terminal is on: across when there is none.
        let level = match (nearest(true), nearest(false)) {
            (Some(a), Some(b)) => a <= b,
            (None, Some(_)) => false,
            _ => true,
        };
        let sides = if level { [Pt::new(0.0, 1.0), Pt::new(0.0, -1.0)] } else { [Pt::new(1.0, 0.0), Pt::new(-1.0, 0.0)] };
        let clicked = own.iter().find(|x| x.2 == mine.1).map_or(c, |x| x.1);
        let faces = |p: Pt, u: Pt| (p.x - c.x) * u.x + (p.y - c.y) * u.y;
        let out = [toward.unwrap_or(clicked), clicked].into_iter().find_map(|p| sides.into_iter().find(|u| faces(p, *u) > EPS)).unwrap_or(sides[1]);
        let mut row: Vec<(Pt, Met)> = Vec::new();
        for v in blocks.values() {
            let m = middle(v);
            if (along(out, m) - along(out, c)).abs() > EPS {
                continue;
            }
            if let Some(x) = v.iter().max_by(|a, b| faces(a.1, out).total_cmp(&faces(b.1, out))) {
                row.push((x.1, Met::Point(x.0)));
            }
        }
        let beside = next_way(out);
        let first = row.iter().map(|x| x.0).find(|p| (across(out, *p) - across(out, c)).abs() < EPS)?;
        Some(Self::filled(Kind::Points, from_here(row, first, beside), Some(out), beside, look))
    }

    fn on_open_ends(doc: &Document, page: PageId, at: Pt, look: &Look<'_>) -> Option<Hold> {
        let (r, e) = *joinable_ends_at(doc, page, at, look.quiet).first()?;
        // The way the wire comes to its open end is the way it goes on.
        let leaving = |r: RouteId, e: End| -> Option<(Pt, Pt)> {
            let v = &doc.routes().get(&r)?.points;
            let (p, q) = match e {
                End::A => (v.first()?, v.get(1)?),
                End::B => (v.last()?, v.get(v.len().checked_sub(2)?)?),
            };
            way(*q, *p).map(|u| (*p, u))
        };
        let (p, out) = leaving(r, e)?;
        let mut row: Vec<(Pt, Met)> = Vec::new();
        for x in doc.routes_on(page) {
            let Some(route) = doc.routes().get(&x) else { continue };
            for (end, is) in End::BOTH.into_iter().zip(route.ends) {
                if is == ecad_model::RouteEnd::Free
                    && end_point(doc, x, end)
                        .is_some_and(|q| (along(out, q) - along(out, p)).abs() < EPS && !crate::wires::joining::is_quiet(look.quiet, q))
                    && let Some((q, u)) = leaving(x, end)
                    && u == out
                {
                    row.push((q, Met::Line(x)));
                }
            }
        }
        let beside = next_way(out);
        let row = from_here(one_run(doc, from_all(row, beside), p), p, beside);
        Some(Self::filled(Kind::Points, row, Some(out), beside, look))
    }

    fn on_lines(doc: &Document, page: PageId, at: Pt, look: &Look<'_>) -> Option<Hold> {
        let on = route_at(doc, page, at, ON_WIRE, None)?;
        let v = &doc.routes().get(&on.route)?.points;
        let run = way(*v.get(on.segment)?, *v.get(on.segment + 1)?)?;
        let mut beside: Vec<(Pt, Met)> = Vec::new();
        for r in doc.routes_on(page) {
            let Some(route) = doc.routes().get(&r) else { continue };
            for w in route.points.windows(2) {
                let [a, b] = w else { continue };
                let Some(u) = way(*a, *b) else { continue };
                let (lo, hi) = (along(run, *a).min(along(run, *b)), along(run, *a).max(along(run, *b)));
                if u.x.abs() == run.x.abs() && lo <= along(run, at) + EPS && hi >= along(run, at) - EPS {
                    let q = if run.x == 0.0 { Pt::new(a.x, at.y) } else { Pt::new(at.x, a.y) };
                    if r != on.route || q.near(on.at, ON_WIRE) {
                        beside.push((q, Met::Line(r)));
                    }
                }
            }
        }
        let next = next_way(run);
        let first = beside.iter().find(|x| x.1 == Met::Line(on.route)).map(|x| x.0)?;
        let row = named(doc, one_run(doc, from_all(beside, next), first), first, look);
        Some(Self::filled(Kind::Lines, row, None, next, look))
    }

    /// The potential what wire `i` is on has already.
    pub fn potential(&self, doc: &Document, i: usize) -> Option<String> {
        match self.on.get(i)? {
            Met::Free => None,
            Met::Line(r) => line_potential(doc, *r),
            Met::Point(t) => {
                let conn = doc.connectivity();
                let net = conn.net(conn.net_of_connection_point(*t)?)?;
                ecad_model::connectivity::wiring::net_potential(doc, net).name
            }
        }
    }
}

/// The way to the next one of a row that is left by the way `out`: to the right, or down.
fn next_way(out: Pt) -> Pt {
    if out.x == 0.0 { Pt::new(1.0, 0.0) } else { Pt::new(0.0, -1.0) }
}

/// `row` in order the way `next`, one at each place.
fn from_all(mut row: Vec<(Pt, Met)>, next: Pt) -> Vec<(Pt, Met)> {
    let far = |p: Pt| p.x * next.x + p.y * next.y;
    row.sort_by(|a, b| far(a.0).total_cmp(&far(b.0)));
    row.dedup_by(|a, b| a.0.near(b.0, EPS));
    row
}

/// `row` from `here` on, in order the way `next`.
fn from_here(row: Vec<(Pt, Met)>, here: Pt, next: Pt) -> Vec<(Pt, Met)> {
    let far = |p: Pt| p.x * next.x + p.y * next.y;
    from_all(row, next).into_iter().filter(|x| far(x.0) >= far(here) - EPS).collect()
}

/// The wires of `row`, in order, that run beside the one at `first` as one run: up to a gap over [`ONE_RUN_MM`], or over
/// twice the one before it.
fn one_run(doc: &Document, row: Vec<(Pt, Met)>, first: Pt) -> Vec<(Pt, Met)> {
    let most = ONE_RUN_MM * unit_scale(doc.settings().length_unit);
    let Some(here) = row.iter().position(|x| x.0.near(first, EPS)) else { return Vec::new() };
    let reach = |ids: &mut dyn Iterator<Item = usize>| {
        let (mut last, mut gap, mut end) = (first, most / 2.0, here);
        for i in ids {
            let Some((p, _)) = row.get(i) else { break };
            let g = p.dist(last);
            if g > most.min(2.0 * gap) + EPS {
                break;
            }
            (last, gap, end) = (*p, g, i);
        }
        end
    };
    let (lo, hi) = (reach(&mut (0..here).rev()), reach(&mut (here + 1..row.len())));
    row.get(lo..=hi).unwrap_or_default().to_vec()
}

/// The wires of the run `row` a set on the one at `first` takes: those that carry the set's potentials, where they all
/// are there; else that one and the next.
fn named(doc: &Document, row: Vec<(Pt, Met)>, first: Pt, look: &Look<'_>) -> Vec<(Pt, Met)> {
    let carried: Vec<Option<String>> = row.iter().map(|x| if let Met::Line(r) = x.1 { line_potential(doc, r) } else { None }).collect();
    let here = row.iter().position(|x| x.0.near(first, EPS));
    let of = |name: &Option<String>| {
        let name = name.as_ref()?;
        carried.iter().position(|c| c.as_ref().is_some_and(|c| c.eq_ignore_ascii_case(name)))
    };
    let mut picked: Vec<Option<usize>> = look.potentials.iter().map(of).collect();
    // On a line the set does not name (L2, for one phase and neutral of L1), the first wire is on that line.
    if !picked.contains(&here)
        && let Some(p) = picked.first_mut()
    {
        *p = here;
    }
    match picked.into_iter().map(|i| i.and_then(|i| row.get(i).copied())).collect::<Option<Vec<_>>>() {
        Some(all) if all.len() > 1 => all,
        _ => row.into_iter().skip(here.unwrap_or(0)).collect(),
    }
}
