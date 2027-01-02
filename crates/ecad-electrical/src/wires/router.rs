//! The run of a new wire between two points on a page, clear of what is already drawn there: every symbol's body, and
//! every wire already on the page. A new run never lies along an existing one (no stacked runs), never passes through
//! another run's corner or end, and never goes through a symbol; it may cross a run at right angles. A wire leaves a
//! pin straight out of its symbol; when a wire already leaves the pin that way, the new one joins it a step out (a
//! junction) and goes on from there ([`run`]). Of the runs that are clear it takes the one with the fewest corners,
//! then the shortest, then the way the mouse points. A run closer than [`APART_MM`] beside another, or with a jog shorter
//! than that, is taken only where there is no other.
//!
//! The runs tried are orthogonal with at most three corners (two more than the plain one-corner run), each also
//! stepped straight out of the body an end is on ([`super::placing::CLEAR_OF_BODY`]); the corners sit on the
//! coordinates of the ends, of the bodies' sides (one step out), of the existing runs (one step beside them) and of
//! a 2.5 mm grid round the ends, the nearest to the middle first, so a run goes round what is in its way and not
//! further. With nothing clear, the plain run the mouse points at
//! ([`super::placing::elbow`]) is kept: the router never refuses a wire. Cost: O(runs tried × obstacles near the
//! ends), with the obstacles read once per page ([`Obstacles::of_page`]).
//!
//! Excludes: cables, buses and runs across pages; what the run lands on (that is [`super::joining`]'s).

use ecad_model::geometry::geom::part_in_box;
use ecad_model::{Document, PageId, Pt};

pub use super::grab::simple;
use super::placing::{CLEAR_OF_BODY, elbow};

/// A corner costs this much more than a millimetre of run: one corner fewer is worth a run this much longer.
pub(super) const CORNER_MM: f64 = 20.0;
/// The least room between two runs side by side, and the shortest piece between two corners.
pub const APART_MM: f64 = 2.5;
/// Running too close beside another run, or a jog, counts as this much run, in millimetres: more than going round.
const TOO_CLOSE_MM: f64 = 200.0;
/// A middle piece off the [`GRID_MM`] grid and in line with neither end counts as this much run, in millimetres.
const OFF_GRID_MM: f64 = GRID_MM;
/// The most coordinates tried for a middle corner on each axis (the nearest to the ends first).
const MAX_COORDS: usize = 96;
/// The grid a middle corner may also sit on, in millimetres (half the usual 5 mm wire pitch), between and round the ends.
const GRID_MM: f64 = 2.5;
/// Within this distance two coordinates, or a point and a run, are one.
const EPS: f64 = 1e-6;
/// A body is grown by this much when a run is tested against it: a run onto a point on its edge is inside it for this
/// much only.
const BODY_MARGIN: f64 = 0.5;

/// What a new run must keep clear of on one page.
#[derive(Debug, Clone)]
pub struct Obstacles {
    /// Each symbol's body (its placed box).
    pub bodies: Vec<(Pt, Pt)>,
    /// Each existing run's straight pieces.
    pub runs: Vec<(Pt, Pt)>,
    /// Each existing run's ends and corners.
    pub vertices: Vec<Pt>,
    /// How large the page draws a millimetre of a symbol ([`drawn_scale`](crate::symbols::drawn_scale)): the distances of this module
    /// are those of its steps.
    pub scale: f64,
}

impl Default for Obstacles {
    fn default() -> Self {
        Obstacles { bodies: Vec::new(), runs: Vec::new(), vertices: Vec::new(), scale: 1.0 }
    }
}

impl Obstacles {
    /// The same in steps of 5, whatever the page is drawn in.
    fn in_steps(&self) -> std::borrow::Cow<'_, Obstacles> {
        if self.scale == 1.0 {
            return std::borrow::Cow::Borrowed(self);
        }
        let pairs = |v: &[(Pt, Pt)]| v.iter().map(|(a, b)| (self.step(*a), self.step(*b))).collect();
        let vertices = self.vertices.iter().map(|p| self.step(*p)).collect();
        std::borrow::Cow::Owned(Obstacles { bodies: pairs(&self.bodies), runs: pairs(&self.runs), vertices, scale: 1.0 })
    }

    fn step(&self, p: Pt) -> Pt {
        Pt::new(p.x / self.scale, p.y / self.scale)
    }

    fn page(&self, p: Pt) -> Pt {
        Pt::new(p.x * self.scale, p.y * self.scale)
    }

    /// The symbols and wires drawn on `page`. O(symbols and routes on the page).
    pub fn of_page(doc: &Document, page: PageId) -> Obstacles {
        #[cfg(feature = "test-counts")]
        crate::dev::count(crate::dev::Counted::PageForRuns);
        let mut o = Obstacles { scale: crate::symbols::drawn_scale(doc), ..Obstacles::default() };
        for (_, r) in doc.representations_on(page) {
            if let Some((def, placement)) = crate::devices::tags::rep_definition(doc, r)
                && let Some(b) = crate::devices::texts::placed_box(def, &placement)
            {
                o.bodies.push(b);
            }
        }
        for id in doc.routes_on(page) {
            let Some(r) = doc.routes().get(&id) else { continue };
            o.vertices.extend(r.points.iter().copied());
            o.runs.extend(r.points.windows(2).filter_map(|w| if let [a, b] = w { Some((*a, *b)) } else { None }));
        }
        o
    }
}

/// A planned run: where it starts and ends (a pin, or a junction on the wire already leaving it) and its corners.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub start: Pt,
    pub corners: Vec<Pt>,
    pub end: Pt,
}

/// The run of a new wire from `last` to `to`, the mouse at `mouse`, clear of `o` (`start`: the body `last` is on,
/// `end`: the body `to` is on, both also in `o`). See the module for the rules. A wire leaves a pin straight out of
/// its body; when an existing wire already leaves the pin that way and `junctions` is on, the run starts (or ends) on
/// that wire [`CLEAR_OF_BODY`] out from the pin instead (a junction) and goes on from there.
pub fn run(last: Pt, to: Pt, mouse: Pt, start: Option<(Pt, Pt)>, end: Option<(Pt, Pt)>, o: &Obstacles, junctions: bool) -> Run {
    let joined = |p: Pt, body: Option<(Pt, Pt)>| -> Option<Pt> { if junctions { body.and_then(|b| junction(p, b, o)) } else { None } };
    let (s, e) = (joined(last, start), joined(to, end));
    let (a, b) = (s.unwrap_or(last), e.unwrap_or(to));
    // A run from a junction has no body of its own to leave.
    let (sb, eb) = (if s.is_some() { None } else { start }, if e.is_some() { None } else { end });
    Run { start: a, corners: corners(a, b, mouse, sb, eb, o), end: b }
}

/// Where a new wire joins the wire already leaving pin `p` straight out of body `b`: on that wire, [`CLEAR_OF_BODY`] out
/// (or at its first corner when it turns sooner). `None` when no wire leaves the pin that way.
fn junction(p: Pt, b: (Pt, Pt), o: &Obstacles) -> Option<Pt> {
    let out = step_out(p, b);
    let (dx, dy) = ((out.x - p.x) / CLEAR_OF_BODY, (out.y - p.y) / CLEAR_OF_BODY);
    o.runs.iter().find_map(|(a, c)| {
        let (from, other) = if a.near(p, EPS) {
            (*a, *c)
        } else if c.near(p, EPS) {
            (*c, *a)
        } else {
            return None;
        };
        let (ux, uy) = (other.x - from.x, other.y - from.y);
        let len = ux.hypot(uy);
        // The piece leaves the pin straight out: along the way out, not back into the body.
        let straight_out = len > EPS && (ux / len - dx).abs() < 1e-6 && (uy / len - dy).abs() < 1e-6;
        straight_out.then(|| {
            let d = len.min(CLEAR_OF_BODY * o.scale);
            Pt::new(p.x + dx * d, p.y + dy * d)
        })
    })
}

/// The corners of a new run from `last` to `to`, the mouse at `mouse`, clear of `o` (`start`: the body `last` is on,
/// `end`: the body `to` is on, both also in `o`). Each end leaves its body straight out. A straight run between points
/// on one line that is clear is kept as it is.
pub fn corners(last: Pt, to: Pt, mouse: Pt, start: Option<(Pt, Pt)>, end: Option<(Pt, Pt)>, o: &Obstacles) -> Vec<Pt> {
    clear_corners(last, to, mouse, start, end, o, 0.0, 0.0, &|_| true).unwrap_or_else(|| elbow(last, to, mouse).into_iter().collect())
}

/// [`corners`], or `None` when no run tried is clear. A run that crosses another counts `crossing` millimetres longer for
/// each crossing, and only a run `wanted` takes (its whole path, ends included) is chosen. `room`: how much further round
/// the ends a corner may be, for a run that others go beside.
#[allow(clippy::too_many_arguments)]
pub(super) fn clear_corners(
    last: Pt, to: Pt, mouse: Pt, start: Option<(Pt, Pt)>, end: Option<(Pt, Pt)>, o: &Obstacles, crossing: f64, room: f64,
    wanted: &dyn Fn(&[Pt]) -> bool,
) -> Option<Vec<Pt>> {
    if o.scale != 1.0 {
        let (s, body) = (|p: Pt| o.step(p), |b: Option<(Pt, Pt)>| b.map(|(a, b)| (o.step(a), o.step(b))));
        // A corner in line with an end is exactly so.
        let back = |p: &Pt| {
            let p = o.page(*p);
            let on = |v: f64, ends: [f64; 2]| ends.into_iter().find(|e| (e - v).abs() < EPS).unwrap_or(v);
            Pt::new(on(p.x, [last.x, to.x]), on(p.y, [last.y, to.y]))
        };
        let wanted = |path: &[Pt]| wanted(&path.iter().map(back).collect::<Vec<_>>());
        let found = clear_corners(s(last), s(to), s(mouse), body(start), body(end), &o.in_steps(), crossing, room / o.scale, &wanted)?;
        return Some(found.iter().map(back).collect());
    }
    // Only what lies near the two ends can be in the way.
    let reach = (last.x - to.x).abs().max((last.y - to.y).abs()) + 4.0 * CLEAR_OF_BODY + room;
    let near = |p: Pt| {
        p.x >= last.x.min(to.x) - reach && p.x <= last.x.max(to.x) + reach && p.y >= last.y.min(to.y) - reach && p.y <= last.y.max(to.y) + reach
    };
    let bodies: Vec<(Pt, Pt)> =
        o.bodies.iter().copied().filter(|(a, b)| near(*a) || near(*b) || near(Pt::new(a.x, b.y)) || near(Pt::new(b.x, a.y))).collect();
    // A long run past the ends may have neither of its own ends near.
    let (lo, hi) = (Pt::new(last.x.min(to.x) - reach, last.y.min(to.y) - reach), Pt::new(last.x.max(to.x) + reach, last.y.max(to.y) + reach));
    let passes = |a: Pt, b: Pt| a.x.min(b.x) <= hi.x && a.x.max(b.x) >= lo.x && a.y.min(b.y) <= hi.y && a.y.max(b.y) >= lo.y;
    let runs: Vec<(Pt, Pt)> = o.runs.iter().copied().filter(|(a, b)| passes(*a, *b)).collect();
    let vertices: Vec<Pt> = o.vertices.iter().copied().filter(|v| near(*v)).collect();
    // A path's pieces, from `last` through `c` to `to`, are clear.
    let clear = |path: &[Pt]| -> bool {
        path.windows(2).all(|w| {
            let (a, b) = (w[0], w[1]);
            bodies.iter().all(|body| !through_body(a, b, *body))
                && runs.iter().all(|r| !along(a, b, *r))
                && vertices.iter().all(|v| !inside(a, b, *v))
        })
    };
    // The coordinates a middle corner may sit on: the ends', the bodies' sides one step out, the runs' one step beside.
    let mut xs = vec![last.x, to.x];
    let mut ys = vec![last.y, to.y];
    // The grid between the ends and a few steps round them.
    let grid = |a: f64, b: f64| -> Vec<f64> {
        let (lo, hi) = (a.min(b) - 4.0 * CLEAR_OF_BODY - room, a.max(b) + 4.0 * CLEAR_OF_BODY + room);
        // Further apart where there would be more of them than are tried.
        let step = if room > 0.0 { GRID_MM * ((hi - lo) / (GRID_MM * MAX_COORDS as f64)).ceil().max(1.0) } else { GRID_MM };
        let first = (lo / step).ceil();
        (0..400).map(|k| (first + f64::from(k)) * step).take_while(|v| *v <= hi).collect()
    };
    xs.extend(grid(last.x, to.x));
    ys.extend(grid(last.y, to.y));
    for (a, b) in &bodies {
        xs.extend([a.x - CLEAR_OF_BODY, b.x + CLEAR_OF_BODY]);
        ys.extend([a.y - CLEAR_OF_BODY, b.y + CLEAR_OF_BODY]);
    }
    for (a, b) in &runs {
        if (a.x - b.x).abs() < EPS {
            xs.extend([a.x - CLEAR_OF_BODY, a.x + CLEAR_OF_BODY]);
        }
        if (a.y - b.y).abs() < EPS {
            ys.extend([a.y - CLEAR_OF_BODY, a.y + CLEAR_OF_BODY]);
        }
    }
    let nearest = |v: &mut Vec<f64>, a: f64, b: f64| {
        v.sort_by(|p, q| p.total_cmp(q));
        v.dedup_by(|p, q| (*p - *q).abs() < EPS);
        let mid = (a + b) / 2.0;
        v.sort_by(|p, q| (p - mid).abs().total_cmp(&(q - mid).abs()));
        v.truncate(MAX_COORDS);
    };
    nearest(&mut xs, last.x, to.x);
    nearest(&mut ys, last.y, to.y);
    // Runs between `a` and `b`: straight, both one-corner runs, and two-corner runs over each coordinate.
    let between = |a: Pt, b: Pt| -> Vec<Vec<Pt>> {
        let mut out: Vec<Vec<Pt>> = Vec::new();
        if (a.x - b.x).abs() < EPS || (a.y - b.y).abs() < EPS {
            out.push(Vec::new());
        }
        out.push(vec![Pt::new(b.x, a.y)]);
        out.push(vec![Pt::new(a.x, b.y)]);
        for x in &xs {
            out.push(vec![Pt::new(*x, a.y), Pt::new(*x, b.y)]);
        }
        for y in &ys {
            out.push(vec![Pt::new(a.x, *y), Pt::new(b.x, *y)]);
        }
        out
    };
    let out_start = start.map(|b| step_out(last, b));
    let out_end = end.map(|b| step_out(to, b));
    let mut tries: Vec<Vec<Pt>> = between(last, to);
    if let Some(e) = out_end {
        tries.extend(between(last, e).into_iter().map(|mut c| {
            c.push(e);
            c
        }));
    }
    if let Some(s) = out_start {
        tries.extend(between(s, to).into_iter().map(|c| std::iter::once(s).chain(c).collect()));
        if let Some(e) = out_end {
            tries.extend(between(s, e).into_iter().map(|c| std::iter::once(s).chain(c).chain(std::iter::once(e)).collect()));
        }
    }
    // The mouse's way first among equals: across first when it is further across.
    let across_first = (mouse.x - last.x).abs() >= (mouse.y - last.y).abs();
    let cost = |path: &[Pt]| -> f64 {
        let length: f64 = path.windows(2).map(|w| (w[1].x - w[0].x).abs() + (w[1].y - w[0].y).abs()).sum();
        let first_across = path.get(1).is_some_and(|p| (p.y - last.y).abs() < EPS);
        length + CORNER_MM * path.len().saturating_sub(2) as f64 + if first_across == across_first { 0.0 } else { 0.5 }
    };
    let mut best: Option<(f64, Vec<Pt>)> = None;
    for mut c in tries {
        c.dedup_by(|a, b| a.near(*b, EPS));
        c.retain(|p| !p.near(last, EPS) && !p.near(to, EPS));
        let path: Vec<Pt> = std::iter::once(last).chain(c.iter().copied()).chain(std::iter::once(to)).collect();
        // What costs too much anyway is not tested.
        let better = |k: f64| best.as_ref().is_none_or(|(b, _)| k < *b - EPS);
        let mut k = cost(&path);
        if !better(k) || !orthogonal(&path) || doubles_back(&path) || !wanted(&path) || !clear(&path) {
            continue;
        }
        k += extra(&path, &runs, crossing);
        if better(k) {
            best = Some((k, c));
        }
    }
    best.map(|(_, c)| c)
}

/// What `path` costs besides its length and corners, in millimetres: `crossing` for each of `runs` it crosses, and more for
/// running too close beside one, for a jog and for a piece off the grid.
fn extra(path: &[Pt], runs: &[(Pt, Pt)], crossing: f64) -> f64 {
    let mut k = 0.0;
    for w in path.windows(2) {
        let close = |r: &&(Pt, Pt)| apart(w[0], w[1], r.0, r.1).is_some_and(|gap| gap > EPS && gap < APART_MM - EPS);
        k += TOO_CLOSE_MM * runs.iter().filter(close).count() as f64;
        if crossing > 0.0 {
            k += crossing * runs.iter().filter(|r| crosses(w[0], w[1], **r)).count() as f64;
        }
    }
    let (Some(from), Some(to)) = (path.first(), path.last()) else { return k };
    let off = |v: f64, a: f64, b: f64| {
        let steps = v / GRID_MM;
        (steps - steps.round()).abs() > 1e-6 && (v - a).abs() > EPS && (v - b).abs() > EPS
    };
    for w in path.windows(4) {
        let (a, b) = (w[1], w[2]);
        if a.dist(b) < APART_MM - EPS {
            k += TOO_CLOSE_MM;
        }
        if if (a.x - b.x).abs() < EPS { off(a.x, from.x, to.x) } else { off(a.y, from.y, to.y) } {
            k += OFF_GRID_MM;
        }
    }
    k
}

/// Whether `path` is square and clear of `o`, apart from the runs beside it and without a jog.
pub(super) fn is_tidy(path: &[Pt], o: &Obstacles) -> bool {
    let (path, o) = (&path.iter().map(|p| o.step(*p)).collect::<Vec<_>>(), &*o.in_steps());
    orthogonal(path) && !doubles_back(path) && is_clear(path, o) && extra(path, &o.runs, 0.0) < TOO_CLOSE_MM
}

/// Whether straight piece `a`-`b` lies along none of `o`'s runs and passes through none of their corners or ends: a
/// straight leg a person drew is kept when this holds.
pub fn straight_clear(a: Pt, b: Pt, o: &Obstacles) -> bool {
    o.runs.iter().all(|r| !along(a, b, *r)) && o.vertices.iter().all(|v| !inside(a, b, *v))
}

/// Whether `path` turns back on itself (a piece running back over the one before).
pub(super) fn doubles_back(path: &[Pt]) -> bool {
    path.windows(3).any(|w| {
        let (u, v) = ((w[1].x - w[0].x, w[1].y - w[0].y), (w[2].x - w[1].x, w[2].y - w[1].y));
        // Collinear and opposite.
        (u.0 * v.1 - u.1 * v.0).abs() < EPS && u.0 * v.0 + u.1 * v.1 < 0.0
    })
}

/// Where a potential's line from `from` towards `to` ends: straight across or straight up, whichever is longer.
pub fn squared(from: Pt, to: Pt) -> Pt {
    if (to.x - from.x).abs() >= (to.y - from.y).abs() { Pt::new(to.x, from.y) } else { Pt::new(from.x, to.y) }
}

/// Whether `path` has only straight pieces across or up.
pub fn orthogonal(path: &[Pt]) -> bool {
    path.windows(2).all(|w| (w[0].x - w[1].x).abs() < EPS || (w[0].y - w[1].y).abs() < EPS)
}

/// The point [`CLEAR_OF_BODY`] straight out of the side of body `b` that `p` is on: its nearest side; on a corner (two
/// sides as near), the body's short side, the way a symbol's lead points (a contact 2 mm wide and 10 mm tall is left
/// by its top or bottom).
fn step_out(p: Pt, b: (Pt, Pt)) -> Pt {
    let u = out_of(p, b);
    Pt::new(p.x + u.x * CLEAR_OF_BODY, p.y + u.y * CLEAR_OF_BODY)
}

/// The way straight out of body `b` at `p` on its side, as [`step_out`] goes.
fn out_of(p: Pt, b: (Pt, Pt)) -> Pt {
    ways_out(p, b).first().copied().unwrap_or(Pt::new(0.0, 1.0))
}

/// Every way straight out of body `b` at `p` on its side: two on a corner, the one [`step_out`] goes first.
pub(super) fn ways_out(p: Pt, b: (Pt, Pt)) -> Vec<Pt> {
    let (lo, hi) = b;
    let tall = hi.y - lo.y >= hi.x - lo.x;
    let near = |d: f64| (d.abs() * 1000.0).round();
    // (distance, not a short side, way): the nearest first, then a short side.
    let mut sides = [
        (near(p.x - lo.x), tall, Pt::new(-1.0, 0.0)),
        (near(hi.x - p.x), tall, Pt::new(1.0, 0.0)),
        (near(p.y - lo.y), !tall, Pt::new(0.0, -1.0)),
        (near(hi.y - p.y), !tall, Pt::new(0.0, 1.0)),
    ];
    sides.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let least = sides[0].0;
    sides.into_iter().filter(|s| s.0 == least).map(|s| s.2).collect()
}

/// Whether piece `a`-`b` runs for more than [`BODY_MARGIN`] within that margin of symbol body `body`: it may only come straight onto
/// its edge, and not run along it.
pub(super) fn through_body(a: Pt, b: Pt, body: (Pt, Pt)) -> bool {
    // Just short of the margin, so that a run that far off is clear of it.
    let (lo, hi) = super::label_grid::grown(&body, BODY_MARGIN - EPS);
    part_in_box(a, b, lo, hi).is_some_and(|(from, to)| (to - from) * a.dist(b) > BODY_MARGIN + EPS)
}

/// Whether `path` goes through no body of `o`, along none of its runs and over none of their corners and ends.
pub fn is_clear(path: &[Pt], o: &Obstacles) -> bool {
    if o.scale != 1.0 {
        return is_clear(&path.iter().map(|p| o.step(*p)).collect::<Vec<_>>(), &o.in_steps());
    }
    path.windows(2).all(|w| {
        o.bodies.iter().all(|b| !through_body(w[0], w[1], *b))
            && o.runs.iter().all(|r| !along(w[0], w[1], *r))
            && o.vertices.iter().all(|v| !inside(w[0], w[1], *v))
    })
}

/// How far apart the level or upright pieces `a`-`b` and `c`-`d` run side by side; `None` when they don't.
pub fn apart(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<f64> {
    let beside = |p0: f64, p1: f64, q0: f64, q1: f64| p0.max(p1).min(q0.max(q1)) - p0.min(p1).max(q0.min(q1)) > EPS;
    let level = |p: Pt, q: Pt| (p.y - q.y).abs() < EPS;
    let upright = |p: Pt, q: Pt| (p.x - q.x).abs() < EPS;
    if level(a, b) && level(c, d) && beside(a.x, b.x, c.x, d.x) {
        return Some((a.y - c.y).abs());
    }
    (upright(a, b) && upright(c, d) && beside(a.y, b.y, c.y, d.y)).then(|| (a.x - c.x).abs())
}

/// Whether piece `a`-`b` lies along run `r` (both on one line, overlapping for more than a point).
pub(super) fn along(a: Pt, b: Pt, r: (Pt, Pt)) -> bool {
    let (c, d) = r;
    let overlap = |p0: f64, p1: f64, q0: f64, q1: f64| p0.max(p1).min(q0.max(q1)) - p0.min(p1).max(q0.min(q1)) > EPS;
    if (a.x - b.x).abs() < EPS && (c.x - d.x).abs() < EPS && (a.x - c.x).abs() < EPS {
        return overlap(a.y, b.y, c.y, d.y);
    }
    if (a.y - b.y).abs() < EPS && (c.y - d.y).abs() < EPS && (a.y - c.y).abs() < EPS {
        return overlap(a.x, b.x, c.x, d.x);
    }
    false
}

/// Whether piece `a`-`b` and run `r` cross in the middle of both.
fn crosses(a: Pt, b: Pt, r: (Pt, Pt)) -> bool {
    let side = |p: Pt, q: Pt, v: Pt| (q.x - p.x) * (v.y - p.y) - (q.y - p.y) * (v.x - p.x);
    side(a, b, r.0) * side(a, b, r.1) < -EPS && side(r.0, r.1, a) * side(r.0, r.1, b) < -EPS
}

/// Whether point `v` lies on piece `a`-`b` strictly between its ends.
pub(super) fn inside(a: Pt, b: Pt, v: Pt) -> bool {
    if v.near(a, EPS) || v.near(b, EPS) {
        return false;
    }
    let on_line = if (a.x - b.x).abs() < EPS { (v.x - a.x).abs() < EPS } else { (v.y - a.y).abs() < EPS };
    on_line && v.x >= a.x.min(b.x) - EPS && v.x <= a.x.max(b.x) + EPS && v.y >= a.y.min(b.y) - EPS && v.y <= a.y.max(b.y) + EPS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_never_lies_along_an_existing_one() {
        // An existing run straight down from (10, 0) to (10, -40); a new one from (0, 0) to (10, -40) going across first
        // would run down along it.
        let o =
            Obstacles { bodies: Vec::new(), runs: vec![(Pt::new(10.0, 0.0), Pt::new(10.0, -40.0))], vertices: vec![Pt::new(10.0, 0.0)], scale: 1.0 };
        let c = corners(Pt::new(0.0, 0.0), Pt::new(10.0, -40.0), Pt::new(10.0, -40.0), None, None, &o);
        let path: Vec<Pt> = std::iter::once(Pt::new(0.0, 0.0)).chain(c).chain(std::iter::once(Pt::new(10.0, -40.0))).collect();
        assert!(path.windows(2).all(|w| !along(w[0], w[1], o.runs[0])), "{path:?}");
    }

    #[test]
    fn a_run_keeps_2_5_mm_from_the_ones_beside_it_and_has_no_jog() {
        // Between two symbols' points 40 mm apart, a run stands 1 mm beside the way straight across the middle.
        let beside = (Pt::new(21.0, -30.0), Pt::new(21.0, 30.0));
        let o = Obstacles { bodies: Vec::new(), runs: vec![beside], vertices: Vec::new(), scale: 1.0 };
        let (from, to) = (Pt::new(0.0, 0.0), Pt::new(40.0, 10.0));
        // Only a run that leaves both ends level is wanted, so its middle piece goes past that one.
        let leaves_level = |p: &[Pt]| p.len() > 3 && p[0].y == p[1].y && p[p.len() - 2].y == p[p.len() - 1].y;
        let c = clear_corners(from, to, to, None, None, &o, 0.0, 0.0, &leaves_level).expect("a run");
        let path: Vec<Pt> = std::iter::once(from).chain(c).chain(std::iter::once(to)).collect();
        for w in path.windows(2) {
            assert!(apart(w[0], w[1], beside.0, beside.1).is_none_or(|gap| gap >= APART_MM), "{path:?}");
        }
        assert!(path.windows(4).all(|w| w[1].dist(w[2]) >= APART_MM), "{path:?}");
        assert!(path.iter().all(|p| (p.x / GRID_MM).fract() == 0.0), "on the grid: {path:?}");
    }
}
