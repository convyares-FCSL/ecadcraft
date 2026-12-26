//! Joining the connection points of a symbol to the lines it was put on.
//!
//! # Semantics
//! - A point on a line's free end takes that end; so does a terminal with a point on each side of its circle for an end at
//!   its centre, on the side the line comes from. A point on a T, or on a corner of a line, takes every line that meets
//!   there: a line that runs on through it is cut in two at the point.
//! - A point on a straight piece of a line joins nothing: the line only passes it.
//! - A line a point already lay on before the edit, without being joined to it, stays as it is.
//!
//! Excludes: a terminal placed on a line ([`crate::terminal_strips`]), which takes it wherever it is.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::derive::shown_by;
use ecad_model::naming::id::{ConnectionPointId, IdAllocator, PageId, RepresentationId, RouteId};
use ecad_model::objects::route::{Route, RouteEnd};
use ecad_model::objects::wire::End;
use ecad_model::{Document, Ledger, Op, Pt, Representation, Subject};

use super::ON_WIRE;
use super::placing::{OnRoute, land_free_ends_on_sides, on_route_of, plan_split_in};
use super::routes::RouteEdits;
use crate::CmdError;

/// Points and where each is.
type Shown = Vec<(ConnectionPointId, Pt)>;

/// The ops that follow `ops` to join the points of the symbols they place or move on `page` to the lines those points then
/// lie on. The document of `ledger` is left as it was.
///
/// # Errors
/// As a commit of `ops`, or a line that cannot be cut.
pub fn join(ledger: &mut Ledger, ids: &mut IdAllocator, page: PageId, ops: &[Op]) -> Result<Vec<Op>, CmdError> {
    let doc = ledger.document();
    let reps = touched(doc, page, ops);
    if reps.is_empty() {
        return Ok(Vec::new());
    }
    let was: BTreeMap<RepresentationId, Shown> =
        reps.iter().filter_map(|r| Some((*r, shown_by(doc, doc.representations().get(r).filter(|r| r.page == page)?)))).collect();
    let earlier: Shown = was.values().flatten().copied().collect();
    let known = met(doc, page, &earlier);
    let mut all = ops.to_vec();
    let sides = ledger.with_applied(&all, |doc| on_sides(doc, page, &reps, &was))?;
    all.extend(sides);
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
            round(doc, ids, page, points)
        })??;
        if more.is_empty() {
            break;
        }
        all.extend(more);
    }
    Ok(all.split_off(ops.len()))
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
        let first = sorted.partition_point(|(_, p)| p.x < at.x - ON_WIRE);
        for (t, _) in sorted.iter().skip(first).take_while(|(_, p)| p.x <= at.x + ON_WIRE).filter(|(_, p)| p.near(at, ON_WIRE)) {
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

/// Joins `points` to the lines they meet, one point on each line.
fn round(doc: &Document, ids: &mut IdAllocator, page: PageId, points: &[(ConnectionPointId, Pt)]) -> Result<Vec<Op>, CmdError> {
    let places: BTreeMap<ConnectionPointId, Pt> = points.iter().copied().collect();
    let mut edits = RouteEdits::new(doc);
    let mut ops = Vec::new();
    let mut taken: BTreeSet<RouteId> = BTreeSet::new();
    for (t, r) in met(doc, page, points) {
        let (Some(at), Some(route)) = (places.get(&t).copied(), doc.routes().get(&r)) else { continue };
        if !taken.insert(r) {
            continue;
        }
        let ends = route.end_points().into_iter().flatten().zip(End::BOTH).zip(route.ends);
        let free: Vec<End> = ends.filter(|((p, _), e)| *e == RouteEnd::Free && p.near(at, ON_WIRE)).map(|((_, end), _)| end).collect();
        if !free.is_empty() {
            free.into_iter().for_each(|end| land(edits.get(r), end, t, at));
            continue;
        }
        let Some(on) = on_route_of(doc, r, at) else { continue };
        let tees: Vec<RouteId> = doc.tees_of(r).collect();
        ops.extend(plan_split_in(doc, ids, &OnRoute { at, ..on }, (RouteEnd::Point(t), at), (RouteEnd::Point(t), at), &mut edits)?.ops);
        for tee in tees {
            let Some(branch) = doc.routes().get(&tee) else { continue };
            for ((p, end), e) in branch.end_points().into_iter().flatten().zip(End::BOTH).zip(branch.ends) {
                if e.route() == Some(r) && p.near(at, ON_WIRE) {
                    land(edits.get(tee), end, t, at);
                }
            }
        }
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
