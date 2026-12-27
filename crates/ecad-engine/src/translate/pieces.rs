//! A wire's line cut into pieces (TRIM, BREAK): the pieces are lines of the wire too.
//!
//! # Semantics
//! - The line keeps one of its pieces; each other one is a new line that keeps the old line's end, where it has it.
//! - An end made by the cut lands on what is there, as the end of any line drawn there would: on the wire it was cut at it
//!   joins that wire. Lines that landed on the old line land on the piece that is there now.

use ecad_canvas::doc::{Entity, Handle};
use ecad_electrical::wires::labels::path_vertices;
use ecad_electrical::wires::routes::add_route;
use ecad_model::{End, ItemKind, Pt, Route, RouteEnd, RouteId, Subject};

use super::{Ctx, Translation};
use crate::ProjectError;
use crate::convert::item_from;
use crate::project::Mapped;

/// Two places nearer than this are one.
const SAME: f64 = 1e-6;

/// The lines among `changed`, as they were before the edit.
pub(super) fn cut_routes(cx: &Ctx<'_>, changed: impl Iterator<Item = Handle>) -> Vec<Route> {
    let doc = cx.ledger.document();
    let route = |h: Handle| {
        let Some(Mapped::Item(i)) = cx.map.get(h) else { return None };
        let Subject::Route(r) = doc.representation_of_item(i)?.1.subject else { return None };
        doc.routes().get(&r).cloned()
    };
    changed.filter_map(route).collect()
}

/// Whether every corner and end of `points` is on `route`.
fn lies_on(route: &Route, points: &[Pt]) -> bool {
    let on = |p: &Pt| route.along(*p).and_then(|(s, _)| route.point_at(s)).is_some_and(|(_, _, q)| q.near(*p, SAME));
    points.len() >= 2 && points.iter().all(on)
}

/// Makes `e`, drawn by the edit, a line of its own when it is a piece of one of `cut`; `false`: it is something else.
pub(super) fn add_piece(
    cx: &mut Ctx<'_>, cut: &[Route], h: Handle, e: &Entity, t: &mut Translation, fresh_ends: &mut Vec<(RouteId, End)>,
) -> Result<bool, ProjectError> {
    if cut.is_empty() {
        return Ok(false);
    }
    let item = item_from(cx.ledger.document(), cx.page, e, 0)?;
    let ItemKind::Primitive(p) = &item.kind else { return Ok(false) };
    let Some(points) = path_vertices(p) else { return Ok(false) };
    let Some(old) = cut.iter().find(|r| lies_on(r, &points)) else { return Ok(false) };
    let (Some(was), Some(first), Some(last)) = (old.end_points(), points.first().copied(), points.last().copied()) else { return Ok(false) };
    // The end it has of the old line, by its place there; one the cut made is on nothing yet.
    let kept = |p: Pt| was.iter().zip(old.ends).find(|(q, _)| q.near(p, SAME)).map(|(_, end)| end);
    let ends = [kept(first), kept(last)];
    let (route, id, ops) = add_route(cx.ids, cx.page, item.style, points, ends.map(|e| e.unwrap_or(RouteEnd::Free)));
    fresh_ends.extend(End::BOTH.into_iter().zip(ends).filter(|(_, kept)| kept.is_none()).map(|(end, _)| (route, end)));
    t.ops.extend(ops);
    t.new_items.push((id, h));
    // It is drawn as every wire's line is.
    t.amended.insert(h);
    Ok(true)
}
