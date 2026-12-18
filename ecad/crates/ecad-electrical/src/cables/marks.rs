//! The marks a cable's slash carries in traditional view, all drawn from stored data: the screen's dashed
//! ovals round the slash's crossings (its [`Shield`]: overall, each pair, or both), the drain's dashed line
//! from the screen to the drain core's crossing, and each twisted pair (a group of two cores) shown by its two
//! wires themselves: just past the slash each line bends across to the other's line and back, so the two
//! wires cross, open and cross again. Nothing here is stored; the stored routes keep their own geometry.
//!
//! Sizes are millimetres on paper, measured on a reference drawing set: a pair oval 2 mm high, the overall
//! oval 4 mm, the twist 10 mm long starting 3 mm past the slash on the side away from the core labels.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::styles::cable::Shield;
use ecad_model::{CableId, CorePosition, Document, ItemId, ItemKind, LengthUnit, Primitive, Pt};

use crate::cables::layout::{PageIndex, Part, Role, Shape, Weight, add, dot, key, mul, path_of, rot90, sub};

/// Half the height of a pair's oval.
const PAIR_HALF: f64 = 1.0;
/// Half the height of the overall oval.
const OVERALL_HALF: f64 = 2.0;
/// How far a pair's oval reaches past its outer crossings along the slash.
const PAIR_PAST: f64 = 1.25;
/// How far the overall oval reaches past the outer crossings, round the pairs' ovals.
const OVERALL_PAST: f64 = 2.5;
/// A dash of an oval or of the drain line, and the gap after it.
const DASH: f64 = 0.8;
const GAP: f64 = 0.5;
/// From the slash to where a pair's twist starts, along the wires.
const TWIST_FROM: f64 = 3.0;
/// The twist's length along the wires.
const TWIST_LENGTH: f64 = 10.0;
/// The radius of the dot where the drain line meets its core.
const DOT: f64 = 0.4;
/// The drain line's colour (ACI 8, grey).
pub const DRAIN_ACI: u8 = 8;
/// Points on each half circle of an oval.
const ARC_STEPS: usize = 12;

/// What [`at_slashes`] adds to a cable's traditional drawing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marks {
    pub parts: Vec<Part>,
    /// Route items drawn along another path (a twisted pair's lines).
    pub bent: BTreeMap<ItemId, Vec<Pt>>,
}

/// A length in metres as the slash writes it: whole metres with no decimals (`2`), else up to two (`2.5`).
pub fn metres(m: f64) -> String {
    if (m - m.round()).abs() < 1e-9 {
        format!("{}", m.round())
    } else {
        let s = format!("{m:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Millimetres on paper in the project's length unit.
pub(crate) fn scale(doc: &Document) -> f64 {
    match doc.settings().length_unit {
        LengthUnit::Millimetre => 1.0,
        LengthUnit::Inch => 1.0 / 25.4,
    }
}

/// The screen, drain and twist marks of `cable` at each of its slashes on the page.
pub(crate) fn at_slashes(doc: &Document, idx: &PageIndex<'_>, cable: CableId, tol: f64) -> Marks {
    let mut out = Marks::default();
    let Some(c) = doc.cables().get(&cable) else { return out };
    let shield = crate::cables::shield(doc, cable).map_or(Shield::None, |(s, _)| s);
    let overall = matches!(shield, Shield::Overall | Shield::OverallAndPairs);
    let pairs = matches!(shield, Shield::Pairs | Shield::OverallAndPairs);
    let group_of: BTreeMap<CorePosition, u16> = c.cores.iter().filter_map(|m| Some((key(m.position), m.group?))).collect();
    if !overall && !pairs && group_of.is_empty() {
        return out;
    }
    let drains: BTreeSet<CorePosition> = c.cores.iter().filter(|m| m.is_drain()).map(|m| key(m.position)).collect();
    let k = scale(doc);
    for (_, r) in idx.cable_reps(cable) {
        if r.role != ecad_model::Role::Slash {
            continue;
        }
        for item in &r.items {
            let Some(ItemKind::Primitive(Primitive::Line { a, b })) = doc.items().get(item).map(|x| &x.kind) else { continue };
            let (a, b) = (*a, *b);
            let len = a.dist(b);
            if !(len.is_finite() && len > tol.max(1e-9)) {
                continue;
            }
            let u = mul(sub(b, a), 1.0 / len);
            let v = rot90(u);
            let along = |p: Pt| dot(sub(p, a), u);
            let crossings = crate::cables::slash::member_crossings_with(c, &[(a, b)], |w| idx.route_prims(w), tol);
            let mut groups: BTreeMap<u16, Vec<(CorePosition, Pt, Pt)>> = BTreeMap::new();
            let mut screened: Vec<f64> = Vec::new();
            let mut drain_at: Vec<(CorePosition, Pt)> = Vec::new();
            for (w, p, dir) in crossings {
                if drains.contains(&key(w)) {
                    drain_at.push((w, p));
                    continue;
                }
                screened.push(along(p));
                if let Some(g) = group_of.get(&key(w)) {
                    groups.entry(*g).or_default().push((w, p, dir));
                }
            }
            // The ovals, and where each reaches along the slash (the drain line starts at the nearest).
            let mut reach: Vec<f64> = Vec::new();
            if pairs {
                for g in groups.values().filter(|g| g.len() >= 2) {
                    let (lo, hi) = span(g.iter().map(|(_, p, _)| along(*p)));
                    let (lo, hi) = (lo - PAIR_PAST * k, hi + PAIR_PAST * k);
                    out.parts.extend(oval(a, u, v, lo, hi, PAIR_HALF * k, k));
                    reach.extend([lo, hi]);
                }
            }
            if overall && !screened.is_empty() {
                let (lo, hi) = span(screened.iter().copied());
                let (lo, hi) = (lo - OVERALL_PAST * k, hi + OVERALL_PAST * k);
                out.parts.extend(oval(a, u, v, lo, hi, OVERALL_HALF * k, k));
                reach = vec![lo, hi];
            }
            if !reach.is_empty() {
                for (w, d) in drain_at {
                    let t = along(d);
                    let Some(e) = reach.iter().copied().min_by(|x, y| (x - t).abs().total_cmp(&(y - t).abs())) else { continue };
                    let from = add(a, mul(u, e));
                    for dash in dashes(&[from, d], DASH * k, GAP * k) {
                        let mut p = Part::new(Role::Drain, Shape::Path { points: dash, closed: false }, Weight::Wire).of_core(w);
                        p.color = Some(DRAIN_ACI);
                        out.parts.push(p);
                    }
                    let tau = std::f64::consts::TAU;
                    let mut mark = Part::new(Role::Drain, Shape::Arc { center: d, radius: DOT * k, start: 0.0, end: tau }, Weight::Wire).of_core(w);
                    mark.color = Some(DRAIN_ACI);
                    out.parts.push(mark);
                }
            }
            for g in groups.values().filter(|g| g.len() == 2) {
                if let [x, y] = g.as_slice() {
                    twist(idx, &mut out.bent, *x, *y, k, tol);
                }
            }
        }
    }
    out
}

/// The lowest and highest of `ts`.
fn span(ts: impl Iterator<Item = f64>) -> (f64, f64) {
    ts.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), t| (lo.min(t), hi.max(t)))
}

/// A dashed oval along the slash from `lo` to `hi` (distances from `a` along `u`), `half` high each side; `k` is a
/// paper millimetre.
fn oval(a: Pt, u: Pt, v: Pt, lo: f64, hi: f64, half: f64, k: f64) -> Vec<Part> {
    // Its two half circles' centres; a short oval is a circle.
    let (c0, c1) = if hi - lo > 2.0 * half {
        (lo + half, hi - half)
    } else {
        let m = (lo + hi) / 2.0;
        (m, m)
    };
    let at = |t: f64, s: f64| add(add(a, mul(u, t)), mul(v, s));
    let mut ring = Vec::with_capacity(2 * ARC_STEPS + 3);
    // Along the top, round the far end, back along the bottom, round the near end.
    for i in 0..=ARC_STEPS {
        let th = std::f64::consts::FRAC_PI_2 - std::f64::consts::PI * i as f64 / ARC_STEPS as f64;
        ring.push(at(c1 + half * th.cos(), half * th.sin()));
    }
    for i in 0..=ARC_STEPS {
        let th = -std::f64::consts::FRAC_PI_2 - std::f64::consts::PI * i as f64 / ARC_STEPS as f64;
        ring.push(at(c0 + half * th.cos(), half * th.sin()));
    }
    if let Some(first) = ring.first().copied() {
        ring.push(first);
    }
    dashes(&ring, DASH * k, GAP * k).into_iter().map(|d| Part::new(Role::Shield, Shape::Path { points: d, closed: false }, Weight::Wire)).collect()
}

/// `path` cut into dashes `dash` long with `gap` between them.
pub(crate) fn dashes(path: &[Pt], dash: f64, gap: f64) -> Vec<Vec<Pt>> {
    let mut out = Vec::new();
    if !(dash.is_finite() && gap.is_finite() && dash > 0.0 && gap >= 0.0) {
        return out;
    }
    let mut on = true;
    let mut left = dash;
    let mut cur: Vec<Pt> = path.first().copied().into_iter().collect();
    for w in path.windows(2) {
        let (mut p, q) = (w[0], w[1]);
        let mut seg = p.dist(q);
        while seg > 1e-12 {
            let step = left.min(seg);
            let next = add(p, mul(sub(q, p), step / seg));
            if on {
                cur.push(next);
            }
            seg -= step;
            left -= step;
            p = next;
            if left <= 1e-12 {
                if on && cur.len() >= 2 {
                    out.push(std::mem::take(&mut cur));
                }
                on = !on;
                left = if on { dash } else { gap };
                cur = if on { vec![p] } else { Vec::new() };
            }
        }
    }
    if on && cur.len() >= 2 {
        out.push(cur);
    }
    out
}

/// Bends pair `x`, `y`'s lines across each other just past the slash: each line runs from its own line to the
/// other's at the twist's middle and back, so the two cross, open and cross again. Both are bent or neither: the
/// two wires must run parallel and straight for the whole twist.
fn twist(idx: &PageIndex<'_>, bent: &mut BTreeMap<ItemId, Vec<Pt>>, x: (CorePosition, Pt, Pt), y: (CorePosition, Pt, Pt), k: f64, tol: f64) {
    let unit = |d: Pt| {
        let l = d.x.hypot(d.y);
        (l.is_finite() && l > 0.0).then(|| mul(d, 1.0 / l))
    };
    let (Some(dx), Some(dy)) = (unit(x.2), unit(y.2)) else { return };
    if (dx.x * dy.y - dx.y * dy.x).abs() > 1e-6 {
        return;
    }
    // Away from the core labels, which sit along the wire's rightward (or upward) direction.
    let mut e = dx;
    if e.x > 1e-12 || (e.x.abs() <= 1e-12 && e.y > 0.0) {
        e = mul(e, -1.0);
    }
    let (sx, sy) = (dot(x.1, e), dot(y.1, e));
    let base = sx.max(sy) + TWIST_FROM * k;
    let l = TWIST_LENGTH * k;
    let on = |p: Pt, s0: f64, s: f64| add(p, mul(e, s - s0));
    let (x0, x1, x2) = (on(x.1, sx, base), on(x.1, sx, base + l / 2.0), on(x.1, sx, base + l));
    let (y0, y1, y2) = (on(y.1, sy, base), on(y.1, sy, base + l / 2.0), on(y.1, sy, base + l));
    let bx = bend(idx, bent, x.0, [x0, y1, x2], tol);
    let by = bend(idx, bent, y.0, [y0, x1, y2], tol);
    if let (Some((ix, px)), Some((iy, py))) = (bx, by) {
        bent.insert(ix, px);
        bent.insert(iy, py);
    }
}

/// The path of `w`'s route item that holds `run`'s first and last points on one of its straight segments, with
/// `run` put in there; `None` when no item does.
fn bend(idx: &PageIndex<'_>, bent: &BTreeMap<ItemId, Vec<Pt>>, w: CorePosition, run: [Pt; 3], tol: f64) -> Option<(ItemId, Vec<Pt>)> {
    let near = tol.max(1e-6);
    for (item, prim) in idx.route_items(w) {
        if matches!(prim, Primitive::Polyline { closed: true, .. }) {
            continue;
        }
        let Some(path) = bent.get(item).cloned().or_else(|| path_of(prim)) else { continue };
        for i in 0..path.len().saturating_sub(1) {
            let (q0, q1) = (path[i], path[i + 1]);
            let seg = q0.dist(q1);
            if seg.is_nan() || seg <= near {
                continue;
            }
            let along = |p: Pt| dot(sub(p, q0), sub(q1, q0)) / seg;
            let off = |p: Pt| ((q1.x - q0.x) * (p.y - q0.y) - (q1.y - q0.y) * (p.x - q0.x)).abs() / seg;
            let (t0, t2) = (along(run[0]), along(run[2]));
            let inside = |t: f64| t > near && t < seg - near;
            if off(run[0]) > near || off(run[2]) > near || !inside(t0) || !inside(t2) {
                continue;
            }
            let mut out: Vec<Pt> = path[..=i].to_vec();
            if t0 <= t2 {
                out.extend(run);
            } else {
                out.extend(run.iter().rev());
            }
            out.extend_from_slice(&path[i + 1..]);
            return Some((*item, out));
        }
    }
    None
}
