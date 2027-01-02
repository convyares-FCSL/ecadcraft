//! Joining the connection points of a symbol to the lines it was put on, or that were drawn through it.
//!
//! # Semantics
//! - A point on a line's free end takes that end; so does a terminal with a point on each side of its circle for an end at
//!   its centre, on the side the line comes from. A point on a T, or on a corner of a line, takes every line that meets
//!   there: a line that runs on through it is cut in two at the point.
//! - A device's symbol on a straight piece of a line is wired into it ([`super::in_line`]): the line is cut, and the piece
//!   between two points of the symbol goes. Of a symbol that can't be wired in, nothing is changed and the reason is given.
//! - A line drawn through symbols is wired into them in the same way.
//! - A line that moved with a symbol, or was joined to it before, is not cut for it. A line a point already lay on before the
//!   edit, without being joined to it, stays as it is until the symbol is moved.
//!
//! Excludes: a terminal placed on a line ([`crate::terminal_strips`]), which turns to lie along it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::derive::shown_by;
use ecad_model::naming::id::{ConnectionPointId, IdAllocator, PageId, RepresentationId, RouteId};
use ecad_model::objects::route::{Route, RouteEnd};
use ecad_model::objects::wire::End;
use ecad_model::{Document, Ledger, Op, Pt, Representation, Subject};

use super::in_line::{self, Body, Cut, Line, Why};
use super::on_wire;
use super::placing::{OnRoute, land_free_ends_on_sides, on_route_of, on_segment, plan_split_in};
use super::routes::RouteEdits;
use crate::CmdError;

/// Points and where each is.
type Shown = Vec<(ConnectionPointId, Pt)>;

/// What joining a symbol to lines, or lines to symbols, changes.
#[derive(Debug, Clone, Default)]
pub struct Joined {
    /// The ops that follow the edit's own.
    pub ops: Vec<Op>,
    /// Each line cut, as it was before, with the symbol it was cut for.
    pub cut: Vec<(RouteId, RepresentationId)>,
    /// The symbols that stand on a line and are not wired in: the symbol, the line and the reason.
    pub not_cut: Vec<(RepresentationId, RouteId, Why)>,
}

/// The ops that follow `ops` to join the points of the symbols they place or move on `page` to the lines those points then
/// lie on. The document of `ledger` is left as it was.
///
/// # Errors
/// As a commit of `ops`, or a line that cannot be cut.
pub fn join(ledger: &mut Ledger, ids: &mut IdAllocator, page: PageId, ops: &[Op]) -> Result<Joined, CmdError> {
    let doc = ledger.document();
    let reps = touched(doc, page, ops);
    if reps.is_empty() {
        return Ok(Joined::default());
    }
    let was: BTreeMap<RepresentationId, Shown> =
        reps.iter().filter_map(|r| Some((*r, shown_by(doc, doc.representations().get(r).filter(|r| r.page == page)?)))).collect();
    let earlier: Shown = was.values().flatten().copied().collect();
    let known = met(doc, page, &earlier);
    let mut standing = Standing { parts: doc.routes_on(page).map(|r| (r, r)).collect(), ..Standing::default() };
    for (rep, shown) in &was {
        standing.apart.extend(shown.iter().flat_map(|(t, _)| doc.routes_at(*t)).map(|r| (r, *rep)));
    }
    let moved = moved_lines(doc, ops);
    standing.parts.retain(|r, _| !moved.contains(r));
    let mut all = ops.to_vec();
    let sides = ledger.with_applied(&all, |doc| {
        let put = reps.iter().filter(|r| doc.representations().get(r).is_some_and(|x| was.get(r).is_none_or(|w| *w != shown_by(doc, x))));
        standing.stand(doc, put.copied());
        on_sides(doc, page, &reps, &was)
    })?;
    all.extend(sides);
    let mut joined = standing.cut(ledger, ids, &mut all)?;
    let mut points: Option<Shown> = None;
    // Each round cuts a line at one point at most, so there are as many as one line has points put on it.
    loop {
        let more = ledger.with_applied(&all, |doc| {
            let points = points.get_or_insert_with(|| {
                let now: Shown = reps.iter().filter_map(|r| doc.representations().get(r)).flat_map(|r| shown_by(doc, r)).collect();
                let hits: BTreeSet<ConnectionPointId> =
                    met(doc, page, &now).into_iter().filter(|(t, r)| !known.contains(&(*t, *r))).map(|(t, _)| t).collect();
                now.into_iter().filter(|(t, _)| hits.contains(t)).collect()
            });
            round(doc, ids, page, points, |t, r| standing.bars(t, r))
        })??;
        if more.is_empty() {
            break;
        }
        all.extend(more);
    }
    joined.ops = all.split_off(ops.len());
    Ok(joined)
}

/// The ops that follow `ops` to wire the lines they draw on `page` into the symbols those lines run through. The document of
/// `ledger` is left as it was.
///
/// # Errors
/// As a commit of `ops`, or a line that cannot be cut.
pub fn through(ledger: &mut Ledger, ids: &mut IdAllocator, page: PageId, ops: &[Op]) -> Result<Joined, CmdError> {
    let mut drawn = moved_lines(ledger.document(), ops);
    drawn.extend(ops.iter().filter_map(|op| if let Op::AddRoute { id, .. } = op { Some(*id) } else { None }));
    let mut standing = Standing { parts: drawn.iter().map(|r| (*r, *r)).collect(), ..Standing::default() };
    let before: Vec<(RouteId, Vec<Pt>)> = drawn.iter().filter_map(|r| Some((*r, ledger.document().routes().get(r)?.points.clone()))).collect();
    let mut all = ops.to_vec();
    ledger.with_applied(&all, |doc| {
        let reps = doc.representations_on(page).filter(|(_, r)| matches!(r.subject, Subject::Device(_))).map(|(id, _)| id);
        standing.stand(doc, reps);
    })?;
    // What a line already ran over before it was drawn on stays as it is.
    let near = on_wire(ledger.document());
    for (r, points) in &before {
        let over = |p: &Pt| points.windows(2).any(|w| matches!(w, [a, b] if on_segment(*p, *a, *b).1 <= near));
        let reps = standing.bodies.iter().filter(|(_, b, _)| b.points().iter().any(over)).map(|(rep, ..)| (*r, *rep));
        standing.apart.extend(reps.collect::<Vec<_>>());
    }
    let mut joined = standing.cut(ledger, ids, &mut all)?;
    joined.ops = all.split_off(ops.len());
    Ok(joined)
}

/// The lines whose way `ops` change.
fn moved_lines(doc: &Document, ops: &[Op]) -> BTreeSet<RouteId> {
    let same = |a: &[Pt], b: &[Pt]| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.near(*q, on_wire(doc)));
    let changed = ops.iter().filter_map(|op| match op {
        Op::ModifyRoute { id, after, .. } => Some((*id, after)),
        _ => None,
    });
    changed.filter(|(id, after)| doc.routes().get(id).is_none_or(|r| !same(&r.points, &after.points))).map(|(id, _)| id).collect()
}

/// The symbols and the lines of one edit, while the lines are cut.
#[derive(Default)]
struct Standing {
    bodies: Vec<(RepresentationId, Body, Vec<ConnectionPointId>)>,
    /// Each line, and the line it was a part of before it was cut.
    parts: BTreeMap<RouteId, RouteId>,
    /// The lines that are not cut for a symbol.
    apart: BTreeSet<(RouteId, RepresentationId)>,
    /// The points of the symbols that are not wired in, each with the line it is on.
    barred: BTreeSet<(ConnectionPointId, RouteId)>,
}

impl Standing {
    /// The symbols `reps` as `doc` draws them.
    fn stand(&mut self, doc: &Document, reps: impl Iterator<Item = RepresentationId>) {
        self.bodies = reps.filter_map(|r| Body::of(doc, doc.representations().get(&r)?).map(|(b, t)| (r, b, t))).collect();
    }

    /// Whether point `t` is not to be joined to line `r`.
    fn bars(&self, t: ConnectionPointId, r: RouteId) -> bool {
        !self.barred.is_empty() && self.barred.contains(&(t, self.parts.get(&r).copied().unwrap_or(r)))
    }

    /// Cuts the lines for the symbols, adding the ops to `all`: a line at one symbol in each round.
    fn cut(&mut self, ledger: &mut Ledger, ids: &mut IdAllocator, all: &mut Vec<Op>) -> Result<Joined, CmdError> {
        let mut joined = Joined::default();
        if self.bodies.is_empty() || self.parts.is_empty() {
            return Ok(joined);
        }
        let mut first = true;
        loop {
            let more = ledger.with_applied(all, |doc| self.round(doc, ids, &mut joined, std::mem::take(&mut first)))??;
            if more.is_empty() {
                return Ok(joined);
            }
            all.extend(more);
        }
    }

    /// Whether each end of line `r` was on a connection point before the cuts `cut`.
    fn landed(&self, doc: &Document, r: RouteId, cut: &[(RouteId, RepresentationId)]) -> [bool; 2] {
        let whole = self.parts.get(&r).copied().unwrap_or(r);
        let by_a_cut = |t| self.bodies.iter().any(|(rep, _, points)| points.contains(&t) && cut.contains(&(whole, *rep)));
        doc.routes().get(&r).map_or([false; 2], |x| x.ends.map(|e| e.point().is_some_and(|t| !by_a_cut(t))))
    }

    fn round(&mut self, doc: &Document, ids: &mut IdAllocator, joined: &mut Joined, first: bool) -> Result<Vec<Op>, CmdError> {
        let (routes, mut lines): (Vec<RouteId>, Vec<Line>) = self.parts.keys().filter_map(|r| Some((*r, Line::of(doc, *r)?))).unzip();
        for (r, line) in routes.iter().zip(&mut lines).filter(|_| !first) {
            line.landed = self.landed(doc, *r, &joined.cut);
        }
        let bodies: Vec<Body> = self.bodies.iter().map(|(_, b, _)| b.clone()).collect();
        let whole = |l: usize| routes.get(l).map(|r| self.parts.get(r).copied().unwrap_or(*r));
        let pair = |l: usize, b: usize| Some((whole(l)?, self.bodies.get(b)?.0));
        let found = in_line::find(
            &bodies,
            &lines,
            |l| routes.get(l).is_some_and(|r| in_line::is_earth(doc, *r)),
            |l, b| pair(l, b).is_none_or(|p| self.apart.contains(&p)),
        );
        // Which symbols are not wired in is settled before the first cut.
        if first {
            joined.not_cut = found.refused.iter().filter_map(|(b, (_, l, why))| pair(*l, *b).map(|(r, rep)| (rep, r, *why))).collect();
            let stands = found.stands.iter().filter_map(|(l, b)| Some((whole(*l)?, self.bodies.get(*b)?)));
            self.barred = stands.flat_map(|(r, (_, _, points))| points.iter().map(move |t| (*t, r))).collect();
        }
        let refused: Vec<(RouteId, RepresentationId)> =
            found.refused.keys().filter_map(|b| Some(self.bodies.get(*b)?.0)).flat_map(|rep| self.parts.values().map(move |r| (*r, rep))).collect();
        let mut edits = RouteEdits::new(doc);
        let mut ops = Vec::new();
        let mut taken = BTreeSet::new();
        let cuts: Vec<_> = found.cuts.iter().filter_map(|((l, b), cuts)| Some((*routes.get(*l)?, pair(*l, *b)?, *b, *cuts.first()?))).collect();
        for (r, p, b, cut) in cuts {
            let Some((_, body, points)) = self.bodies.get(b) else { continue };
            if !taken.insert(r) {
                continue;
            }
            if !joined.cut.contains(&p) {
                joined.cut.push(p);
            }
            let made = cut_at(doc, ids, r, cut, |i| points.get(i).copied().zip(body.points().get(i).copied()), &mut edits)?;
            ops.extend(made.ops);
            self.parts.extend(made.new.map(|new| (new, p.0)));
        }
        self.apart.extend(refused);
        ops.extend(edits.ops());
        Ok(ops)
    }
}

/// A line cut for a symbol.
#[derive(Default)]
struct CutLine {
    ops: Vec<Op>,
    /// Its second part.
    new: Option<RouteId>,
}

/// Cuts line `r` as `cut` says, `point` giving each point of the symbol and its place. What joined the line at one of those
/// points is on the point after it.
fn cut_at(
    doc: &Document, ids: &mut IdAllocator, r: RouteId, cut: Cut, point: impl Fn(usize) -> Option<(ConnectionPointId, Pt)>, edits: &mut RouteEdits<'_>,
) -> Result<CutLine, CmdError> {
    let mut made = CutLine::default();
    let Some(route) = doc.routes().get(&r) else { return Ok(made) };
    let (a, b, segment) = match cut {
        Cut::At { point: i, segment } => (point(i), point(i), segment),
        Cut::Between { points: [i, j], segment } => (point(i), point(j), segment),
    };
    let (Some((from, p)), Some((to, q)), Some([start, end])) = (a, b, route.end_points()) else { return Ok(made) };
    if from != to && end.near(q, on_wire(doc)) && segment + 2 == route.points.len() {
        if let Some(x) = edits.get(r) {
            x.points.truncate(segment + 1);
            x.points.pop_if(|last| last.near(p, 1e-9));
            x.points.push(p);
            x.ends[1] = RouteEnd::Point(from);
        }
    } else if from != to && start.near(p, on_wire(doc)) && segment == 0 {
        if let Some(x) = edits.get(r) {
            x.points.remove(0);
            if !x.points.first().is_some_and(|next| next.near(q, 1e-9)) {
                x.points.insert(0, q);
            }
            x.ends[0] = RouteEnd::Point(to);
        }
    } else {
        let at = Pt::new((p.x + q.x) / 2.0, (p.y + q.y) / 2.0);
        let split = plan_split_in(doc, ids, &OnRoute { route: r, segment, at }, (RouteEnd::Point(from), p), (RouteEnd::Point(to), q), edits)?;
        (made.ops, made.new) = (split.ops, Some(split.new));
    }
    land_tees(doc, r, from, p, edits);
    land_tees(doc, r, to, q, edits);
    Ok(made)
}

/// The lines that join line `r` at `at` stop at point `t` there.
fn land_tees(doc: &Document, r: RouteId, t: ConnectionPointId, at: Pt, edits: &mut RouteEdits<'_>) {
    for tee in doc.tees_of(r).collect::<Vec<_>>() {
        let Some(branch) = doc.routes().get(&tee) else { continue };
        for ((p, end), e) in branch.end_points().into_iter().flatten().zip(End::BOTH).zip(branch.ends) {
            if e.route() == Some(r) && p.near(at, on_wire(doc)) {
                land(edits.get(tee), end, t, at);
            }
        }
    }
}

/// The symbols of devices and continuations on `page` that `ops` place, move or change.
fn touched(doc: &Document, page: PageId, ops: &[Op]) -> BTreeSet<RepresentationId> {
    let shows = |r: &Representation| r.page == page && matches!(r.subject, Subject::Device(_) | Subject::Aid(_));
    ops.iter()
        .filter_map(|op| match op {
            Op::LinkRepresentation { id, rep } | Op::ModifyRepresentation { id, after: rep, .. } => shows(rep).then_some(*id),
            Op::ModifyItem { id, .. } => doc.representation_of_item(*id).filter(|(_, r)| shows(r)).map(|(id, _)| id),
            _ => None,
        })
        .collect()
}

/// Lands the free ends at the centres of the terminals of `reps` that have a point on each side, those that were not in the
/// same place before.
fn on_sides(doc: &Document, page: PageId, reps: &BTreeSet<RepresentationId>, was: &BTreeMap<RepresentationId, Shown>) -> Vec<Op> {
    let mut out = Vec::new();
    for id in reps {
        let Some(r) = doc.representations().get(id) else { continue };
        let Some((_, placement)) = crate::devices::tags::rep_definition(doc, r) else { continue };
        let edged = |t: &ConnectionPointId| doc.connection_points().get(t).and_then(|x| x.key.as_ref()).is_some_and(|k| k.edge().is_some());
        let sides: Vec<(Pt, ConnectionPointId)> = r.connection_points.iter().filter(|(t, _)| edged(t)).map(|(t, p)| (*p, *t)).collect();
        if sides.is_empty() || was.get(id).is_some_and(|w| *w == shown_by(doc, r)) {
            continue;
        }
        out.extend(land_free_ends_on_sides(doc, page, &placement, &sides).0);
    }
    out
}

/// The points of `points` that lie on a free end, a T or a corner of a line of `page` they are not joined to, each with that
/// line. In n log n of the points and what is drawn.
fn met(doc: &Document, page: PageId, points: &[(ConnectionPointId, Pt)]) -> BTreeSet<(ConnectionPointId, RouteId)> {
    let mut out = BTreeSet::new();
    let mut sorted: Shown = points.iter().copied().filter(|(_, p)| p.is_finite()).collect();
    if sorted.is_empty() {
        return out;
    }
    sorted.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let mut meets = |at: Pt, r: RouteId| {
        let first = sorted.partition_point(|(_, p)| p.x < at.x - on_wire(doc));
        for (t, _) in sorted.iter().skip(first).take_while(|(_, p)| p.x <= at.x + on_wire(doc)).filter(|(_, p)| p.near(at, on_wire(doc))) {
            if doc.routes().get(&r).is_some_and(|x| !x.ends.contains(&RouteEnd::Point(*t))) {
                out.insert((*t, r));
            }
        }
    };
    for r in doc.routes_on(page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        for (at, e) in route.end_points().into_iter().flatten().zip(route.ends) {
            match e {
                RouteEnd::Free => meets(at, r),
                RouteEnd::On { route: host, .. } => meets(at, host),
                RouteEnd::Point(_) => {}
            }
        }
        for w in route.points.windows(3) {
            if let [a, b, c] = w
                && turns(*a, *b, *c)
            {
                meets(*b, r);
            }
        }
    }
    out
}

/// Whether a line through three points turns at the middle one.
fn turns(a: Pt, b: Pt, c: Pt) -> bool {
    let (u, v) = (Pt::new(b.x - a.x, b.y - a.y), Pt::new(c.x - b.x, c.y - b.y));
    (u.x * v.y - u.y * v.x).abs() > 1e-6 * u.x.hypot(u.y) * v.x.hypot(v.y)
}

/// Joins `points` to the lines they meet, one point on each line, but for those `barred`.
fn round(
    doc: &Document, ids: &mut IdAllocator, page: PageId, points: &[(ConnectionPointId, Pt)], barred: impl Fn(ConnectionPointId, RouteId) -> bool,
) -> Result<Vec<Op>, CmdError> {
    let places: BTreeMap<ConnectionPointId, Pt> = points.iter().copied().collect();
    let mut edits = RouteEdits::new(doc);
    let mut ops = Vec::new();
    let mut taken: BTreeSet<RouteId> = BTreeSet::new();
    for (t, r) in met(doc, page, points).into_iter().filter(|(t, r)| !barred(*t, *r)) {
        let (Some(at), Some(route)) = (places.get(&t).copied(), doc.routes().get(&r)) else { continue };
        if !taken.insert(r) {
            continue;
        }
        let ends = route.end_points().into_iter().flatten().zip(End::BOTH).zip(route.ends);
        let free: Vec<End> = ends.filter(|((p, _), e)| *e == RouteEnd::Free && p.near(at, on_wire(doc))).map(|((_, end), _)| end).collect();
        if !free.is_empty() {
            free.into_iter().for_each(|end| land(edits.get(r), end, t, at));
            continue;
        }
        let Some(on) = on_route_of(doc, r, at) else { continue };
        ops.extend(plan_split_in(doc, ids, &OnRoute { at, ..on }, (RouteEnd::Point(t), at), (RouteEnd::Point(t), at), &mut edits)?.ops);
        land_tees(doc, r, t, at, &mut edits);
    }
    ops.extend(edits.ops());
    Ok(ops)
}

/// End `end` of `route` stops at point `t`, shown at `at`.
fn land(route: Option<&mut Route>, end: End, t: ConnectionPointId, at: Pt) {
    let Some(route) = route else { return };
    let (p, e) = match end {
        End::A => (route.points.first_mut(), route.ends.first_mut()),
        End::B => (route.points.last_mut(), route.ends.last_mut()),
    };
    if let (Some(p), Some(e)) = (p, e) {
        (*p, *e) = (at, RouteEnd::Point(t));
    }
}
