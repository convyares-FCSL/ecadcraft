//! The marks drawn over a page: connection point rings, wire end dots and squares, cable slash
//! crossings, cable reference rings and the Checks tab's go-to ring. Display only; none prints.

use ecad_canvas::Session;
use ecad_canvas::ext::{Mark, MarkShape};
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{Pt, RouteEnd};

use super::pick::{pixel, pt, v2};
use crate::project::Project;

/// The tools whose clicks land on connection points: every point's ring shows while one runs.
const NEED_POINTS: &[&str] = &[
    "wire",
    "multiwire",
    "connect",
    "disconnect",
    "potentialline",
    "bridge",
    "jumperbar",
    "accessory",
    "pointnotused",
    "addconnectionpoint",
    "place",
    "connector",
];

/// [`overlay_marks`] as window `s` shows them. With the points hidden their rings and dots still show while a tool that needs them
/// runs, and those under the pointer always do.
pub(crate) fn overlay_shown(p: &Project, s: &Session, uid: u64) -> Vec<Mark> {
    let needed = s.running.as_ref().is_some_and(|r| NEED_POINTS.iter().any(|n| r.id.eq_ignore_ascii_case(n)));
    if needed || p.display.show_points {
        return marks(p, uid, |_| true);
    }
    let reach = pixel(s).map_or(0.0, |px| px * s.settings.aperture.max(1.0));
    let pointer = pt(s.pointed_at().unwrap_or(s.cursor));
    marks(p, uid, |at| at.dist(pointer) <= reach)
}

/// Crossing dot of a cable slash on a member wire (`ecad.crossing-size`).
const CROSSING_PX: f32 = 5.0;

/// The marks shown over page drawing `uid`: a ring on every connection point, with a dot in it where
/// a wire ends, while the display's `show_points` is on; a square on every loose wire end; a magenta dot
/// where a cable slash crosses one of its own members; and a bold ring past the point of
/// every cable reference's flag, magenta when linked and red for an orphan, with no end mark on a
/// wire end that leaves toward a reference. Display only.
pub fn overlay_marks(p: &Project, uid: u64) -> Vec<Mark> {
    marks(p, uid, |_| p.display.show_points)
}

/// The marks, with the rings and dots of the connection points that are `ringed`.
fn marks(p: &Project, uid: u64, ringed: impl Fn(Pt) -> bool) -> Vec<Mark> {
    // Colours and sizes from the canvas palette (`ecad_model::palette`) by meaning, on the sheet the
    // project is shown on. An orphan reference (error) and an end that looks connected (warning) are painted by the app in
    // shapes these marks lack (`draw::painted_marks`); none of them is an entity, so none prints.
    use ecad_model::palette::marker::{CONNECTION_POINT_PX, LOOSE_END_PX, WIRE_END_ATTACHED_PX};
    let Some(page) = p.page_of(uid) else { return Vec::new() };
    if p.pages.get(&page).is_none_or(|v| v.unavailable) {
        return Vec::new();
    }
    let sheet = p.display.sheet;
    let colour = |m: ecad_model::palette::Meaning| crate::cables::draw::rgb(sheet.color(m));
    let doc = p.ledger.document();
    let positions = connection_point_positions(doc, page);
    let ring = colour(ecad_model::palette::Meaning::ConnectionPoint);
    // A cable reference's named points are drawn by its marker, never as rings or dots.
    let mut out: Vec<Mark> = positions
        .iter()
        .filter(|(t, _, at)| ringed(*at) && doc.named_points(*t).is_none())
        .map(|(_, _, at)| Mark { at: v2(*at), shape: MarkShape::Ring, size: CONNECTION_POINT_PX, stroke: 1.0, color: ring })
        .collect();
    // Rings at the flags of the reference ends; loose-end squares are left out where a cable stops
    // at a reference or a wire leaves for another page
    // (the `quiet` ends).
    let references = ecad_electrical::references::cables::marks_on_page(doc, page, &crate::styles::draw::LOOK);
    let quiet = p.pages.get(&page).map(|v| v.map.quiet_ends()).unwrap_or_default();
    for (r, a, b) in ecad_electrical::wires::routes::route_ends(doc, page) {
        let Some(route) = doc.routes().get(&r) else { continue };
        for (at, landed) in [a, b].into_iter().zip(route.ends) {
            match landed {
                // An end on a connection point shown on this page: a dot on the point.
                RouteEnd::Point(t) => {
                    if let Some((_, _, q)) = positions.iter().find(|(x, _, q)| *x == t && ringed(*q) && doc.named_points(t).is_none()) {
                        let color = colour(ecad_model::palette::Meaning::WireEndAttached);
                        out.push(Mark { at: v2(*q), shape: MarkShape::Dot, size: WIRE_END_ATTACHED_PX, stroke: 0.0, color });
                    }
                }
                // A T: its dot is drawn with the page (`wires::routes::tees_on_page`).
                RouteEnd::On { .. } => {}
                RouteEnd::Free if quiet.iter().any(|q| q.near(at, p.tolerance)) => {}
                RouteEnd::Free => {
                    let color = colour(ecad_model::palette::Meaning::LooseEnd);
                    out.push(Mark { at: v2(at), shape: MarkShape::Square, size: LOOSE_END_PX, stroke: 1.0, color });
                }
            }
        }
    }
    let cable = colour(ecad_model::palette::Meaning::Cable);
    let map = p.pages.get(&page).map(|v| &v.map);
    let shown = |i| map.is_some_and(|m| m.item(i).is_some());
    out.extend(ecad_electrical::cables::slash::member_crossing_points_where(doc, page, p.tolerance, shown).into_iter().map(|at| Mark {
        at: v2(at),
        shape: MarkShape::Dot,
        size: CROSSING_PX,
        stroke: 0.0,
        color: cable,
    }));
    out.extend(references.into_iter().filter(|(orphan, _)| !orphan).map(|(_, at)| Mark {
        at: v2(at),
        shape: MarkShape::Ring,
        size: ecad_electrical::references::cables::RING_PX,
        stroke: ecad_electrical::references::cables::BOLD_PX,
        color: cable,
    }));
    // The Checks tab's go-to ring, in the row's severity colour.
    if let Some((_, at, sev)) = p.display.goto_ring.filter(|(pg, _, _)| *pg == page) {
        let color = colour(match sev {
            ecad_electrical::checks::Severity::Error => ecad_model::palette::Meaning::Error,
            ecad_electrical::checks::Severity::Warning => ecad_model::palette::Meaning::Warning,
            ecad_electrical::checks::Severity::Note => ecad_model::palette::Meaning::Ink2,
        });
        out.push(Mark { at: v2(at), shape: MarkShape::Ring, size: 24.0, stroke: 2.0, color });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::NEED_POINTS;

    #[test]
    fn the_tools_that_need_the_points_are_tools() {
        let tools = crate::commands::specs();
        for name in NEED_POINTS {
            assert!(tools.iter().any(|t| t.id == *name && t.interactive.is_some()), "{name}");
        }
    }
}
