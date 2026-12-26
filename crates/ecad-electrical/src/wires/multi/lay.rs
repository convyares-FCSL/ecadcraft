//! The wires of a set along the first one's path.
//!
//! Every wire has the first one's legs, each at its own place across the leg. A corner is where two legs of one wire meet,
//! so a set keeps its spacing round every bend. O(wires × legs).

use ecad_model::Pt;

use super::Turn;
use super::hold::{Hold, Kind};

const EPS: f64 = 1e-6;

/// What a set is laid between: its number of wires, the spacing it has in an empty place, and what its ends are on.
#[derive(Debug, Clone)]
pub struct Ends<'a> {
    pub wires: usize,
    pub spacing: f64,
    pub start: &'a Hold,
    pub end: &'a Hold,
    /// The least length of a wire's leg onto a connection point.
    pub out: f64,
}

/// A step to the side where the points at the two ends are not in line: where along the run it is, and how far apart the
/// wires' cross pieces are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub at: Option<f64>,
    pub gap: f64,
}

/// The wires of a set, each with its corners.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Laid {
    pub wires: Vec<Vec<Pt>>,
    /// Every leg runs the way the first wire's does, and each end leaves what it is on straight: none is too short for its
    /// place in the bend, and none runs back over itself.
    pub sound: bool,
}

/// Whether a leg the way `u` runs up or down.
fn upright(u: Pt) -> bool {
    u.x.abs() < 0.5
}

/// The place of `p` across a leg the way `u`.
pub(super) fn across(u: Pt, p: Pt) -> f64 {
    if upright(u) { p.x } else { p.y }
}

/// The place of `p` along a leg the way `u`.
pub(super) fn along(u: Pt, p: Pt) -> f64 {
    if upright(u) { p.y } else { p.x }
}

/// The way from `a` to `b`, when it is straight across or straight up.
pub(super) fn way(a: Pt, b: Pt) -> Option<Pt> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    match (dx.abs() < EPS, dy.abs() < EPS) {
        (true, false) => Some(Pt::new(0.0, dy.signum())),
        (false, true) => Some(Pt::new(dx.signum(), 0.0)),
        _ => None,
    }
}

/// The side the others are on where the first wire is the left or the top one: to its right, or below it.
fn first_leads(u: Pt) -> f64 {
    if upright(u) { 1.0 } else { -1.0 }
}

/// The side after a corner from the way `u` to the way `v`, from the side `s` before it.
fn turned(u: Pt, v: Pt, s: f64, turn: Turn) -> f64 {
    // What lies left of the way it runs has the same sign on both legs of a lane.
    let left = |w: Pt| if upright(w) { -w.y } else { w.x };
    match turn {
        Turn::Lanes => s * left(u) * left(v),
        Turn::FirstStays => first_leads(v),
    }
}

/// `path` without the points a straight runs through, and the turn at each corner left.
fn corners_only(path: &[Pt], turns: &[Turn]) -> (Vec<Pt>, Vec<Turn>) {
    let (mut points, mut kept): (Vec<Pt>, Vec<Turn>) = (Vec::new(), Vec::new());
    for (i, p) in path.iter().enumerate() {
        if points.last().is_some_and(|q| q.near(*p, EPS)) {
            continue;
        }
        while let [.., a, b] = points.as_slice()
            && let (Some(u), Some(v)) = (way(*a, *b), way(*b, *p))
            && u == v
        {
            points.pop();
            kept.pop();
        }
        points.push(*p);
        kept.push(turns.get(i).copied().unwrap_or_default());
    }
    (points, kept)
}

impl Ends<'_> {
    /// How far each wire is from the first, across the run.
    fn widths(&self) -> Vec<f64> {
        let by = |h: &Hold, kind: fn(&Kind) -> bool| kind(&h.kind).then(|| h.widths()).filter(|w| w.len() == self.wires);
        by(self.start, |k| *k == Kind::Points)
            .or_else(|| by(self.end, |k| *k == Kind::Points))
            .or_else(|| by(self.start, |k| *k == Kind::Lines))
            .or_else(|| by(self.end, |k| *k == Kind::Lines))
            .unwrap_or_else(|| (0..self.wires).map(|i| i as f64 * self.spacing).collect())
    }

    /// How far the second wire is from the first.
    pub fn gap(&self) -> f64 {
        self.widths().get(1).copied().unwrap_or(self.spacing)
    }

    /// How far the last wire is from the first.
    pub fn width(&self) -> f64 {
        self.widths().into_iter().fold(0.0, f64::max)
    }

    /// Whether the wires go straight from their points at one end to those at the other but are not in line there.
    pub fn steps_aside(&self, path: &[Pt]) -> Option<Pt> {
        let (a, b) = (path.first()?, path.last()?);
        let u = way(*a, *b).filter(|_| corners_only(path, &[]).0.len() == 2)?;
        let ends = [self.start, self.end];
        if ends.iter().any(|h| h.kind != Kind::Points) {
            return None;
        }
        let apart = self.start.at.iter().zip(&self.end.at).any(|(p, q)| (across(u, *p) - across(u, *q)).abs() > EPS);
        apart.then_some(u)
    }

    /// The set along `path`, the first wire's, with the turn at each of its points.
    pub fn lay(&self, path: &[Pt], turns: &[Turn], step: Step) -> Laid {
        let (path, turns) = corners_only(path, turns);
        let mut dirs: Vec<Pt> = Vec::new();
        for w in path.windows(2) {
            let Some(u) = w.first().zip(w.get(1)).and_then(|(a, b)| way(*a, *b)) else { return Laid::default() };
            if dirs.last().is_some_and(|v| upright(*v) == upright(u)) {
                return Laid::default();
            }
            dirs.push(u);
        }
        let (Some(first), Some(last)) = (dirs.first().copied(), dirs.last().copied()) else { return Laid::default() };
        let (Some(from), Some(to)) = (path.first().copied(), path.last().copied()) else { return Laid::default() };
        let widths = self.widths();
        let points = |h: &Hold| h.kind == Kind::Points;
        // The side the others are on, leg by leg.
        let sides = |s: f64| -> Vec<f64> {
            let mut out = vec![s];
            for (k, w) in dirs.windows(2).enumerate() {
                if let [u, v] = w {
                    out.push(turned(*u, *v, *out.last().unwrap_or(&s), turns.get(k + 1).copied().unwrap_or_default()));
                }
            }
            out
        };
        let start_side = if points(self.start) { self.start.side(first) } else { first_leads(first) };
        let mut side = sides(start_side);
        // A set free to start either way round starts so that it reaches the points at its end without crossing itself.
        if points(self.end) && !points(self.start) && side.last().is_some_and(|s| *s != self.end.side(last)) {
            let other = sides(-start_side);
            if other.last().is_some_and(|s| *s == self.end.side(last)) {
                side = other;
            }
        }
        let mut place: Vec<Vec<f64>> = dirs
            .iter()
            .enumerate()
            .map(|(k, u)| {
                let lead = path.get(k).map_or(0.0, |p| across(*u, *p));
                let s = side.get(k).copied().unwrap_or(1.0);
                widths.iter().map(|w| lead + s * w).collect()
            })
            .collect();
        let own = |h: &Hold, u: Pt| -> Vec<f64> { h.at.iter().map(|p| across(u, *p)).collect() };
        if let (true, Some(p)) = (points(self.start), place.first_mut()) {
            *p = own(self.start, first);
        }
        let aside = self.steps_aside(&path);
        // Which legs are cross pieces between two rows of points: they go whichever way each wire has to.
        let mut cross: Option<usize> = None;
        if let Some(u) = aside {
            let across_it = if upright(u) { Pt::new(1.0, 0.0) } else { Pt::new(0.0, 1.0) };
            let ends = own(self.end, last);
            let depth = depths(place.first().map_or(&[], Vec::as_slice), &ends);
            let middle = depth.iter().copied().max().unwrap_or(0) / 2;
            let at = step.at.unwrap_or_else(|| (along(u, from) + along(u, to)) / 2.0);
            let ways = u.x + u.y;
            place.push(depth.iter().map(|d| at + ways * f64::from(*d - middle) * step.gap).collect());
            place.push(ends);
            dirs = vec![u, across_it, u];
            cross = Some(1);
        } else if let (true, Some(p)) = (points(self.end), place.last_mut()) {
            *p = own(self.end, last);
            // A step to the side on the way to them: those that would run through the others' last piece turn first.
            let n = dirs.len();
            let lanes = |k: usize| turns.get(k).is_none_or(|t| *t == Turn::Lanes);
            if n >= 3 && dirs.get(n - 3) == dirs.last() && lanes(n - 2) && lanes(n - 1) {
                let (x, t) = (place.get(n - 3).cloned().unwrap_or_default(), place.last().cloned().unwrap_or_default());
                let depth = depths(&x, &t);
                let lead = path.get(n - 2).map_or(0.0, |p| along(last, *p));
                let first_depth = depth.first().copied().unwrap_or(0);
                if let Some(c) = place.get_mut(n - 2) {
                    *c = depth.iter().map(|d| lead + (last.x + last.y) * f64::from(d - first_depth) * step.gap).collect();
                }
                cross = Some(n - 2);
            }
        }
        let mut sound = [(self.start, first, 1.0), (self.end, last, -1.0)].into_iter().all(|(h, u, out)| match h.kind {
            Kind::Open => true,
            Kind::Points => h.way.is_none_or(|w| w.x == u.x * out && w.y == u.y * out) && h.apart(u),
            Kind::Lines => h.at.iter().zip(h.at.iter().skip(1)).all(|(a, b)| (along(u, *a) - along(u, *b)).abs() > EPS),
        });
        let place_of = |k: usize, i: usize| place.get(k).and_then(|p| p.get(i)).copied().unwrap_or(0.0);
        let end_at = |h: &Hold, i: usize, u: Pt, k: usize, lead: Pt| -> Pt {
            let a = match h.kind {
                Kind::Points => return h.at.get(i).copied().unwrap_or(lead),
                Kind::Lines => h.at.get(i).map_or(along(u, lead), |p| along(u, *p)),
                Kind::Open => along(u, lead),
            };
            if upright(u) { Pt::new(place_of(k, i), a) } else { Pt::new(a, place_of(k, i)) }
        };
        let n = dirs.len();
        let mut wires = Vec::with_capacity(self.wires);
        for i in 0..self.wires {
            let mut points = vec![end_at(self.start, i, first, 0, from)];
            for (k, u) in dirs.iter().enumerate().take(n - 1) {
                let (a, b) = (place_of(k, i), place_of(k + 1, i));
                points.push(if upright(*u) { Pt::new(a, b) } else { Pt::new(b, a) });
            }
            points.push(end_at(self.end, i, last, n - 1, to));
            for (k, (w, u)) in points.windows(2).zip(&dirs).enumerate() {
                let [a, b] = w else { continue };
                let far = (b.x - a.x) * u.x + (b.y - a.y) * u.y;
                let onto = (k == 0 && self.start.kind == Kind::Points) || (k + 1 == n && self.end.kind == Kind::Points);
                sound &= cross == Some(k) || far > if onto && n > 1 { self.out - EPS } else { EPS };
            }
            wires.push(corners_only(&points, &[]).0);
        }
        Laid { wires, sound }
    }
}

/// How far along the run each wire steps aside, as a count of places, from its place `from` to its place `to`: one that
/// would run through another's first piece steps after it.
fn depths(from: &[f64], to: &[f64]) -> Vec<i32> {
    let mut order: Vec<usize> = (0..from.len()).collect();
    let at = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(0.0);
    order.sort_by(|a, b| at(from, *a).total_cmp(&at(from, *b)));
    let mut out = vec![0; from.len()];
    // Points in another order at the other end: the wires cross whatever is done, and each has a piece of its own.
    if order.windows(2).any(|w| matches!(w, [a, b] if at(to, *a) > at(to, *b))) {
        for (d, i) in (0..).zip(0..from.len()) {
            if let Some(x) = out.get_mut(i) {
                *x = d;
            }
        }
        return out;
    }
    let mut chain = |ids: &mut dyn Iterator<Item = usize>, s: f64| {
        let mut before: Option<(usize, i32)> = None;
        for i in ids {
            if (at(to, i) - at(from, i)) * s <= EPS {
                before = None;
                continue;
            }
            let after = before.filter(|(j, _)| (at(to, i) - at(from, *j)) * s >= -EPS).map_or(0, |(_, d)| d + 1);
            if let Some(x) = out.get_mut(i) {
                *x = after;
            }
            before = Some((i, after));
        }
    };
    chain(&mut order.iter().rev().copied(), 1.0);
    chain(&mut order.iter().copied(), -1.0);
    out
}
