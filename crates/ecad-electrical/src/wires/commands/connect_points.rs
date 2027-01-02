//! `connectpoints`: one wire between two connection points, from their IDs alone. The route is
//! worked out from where the points are shown, clear of the page's symbols and wires ([`crate::wires::router`]), drawn as `wire` draws a
//! line whose ends land on connection points, and refused where joining the two nets would not
//! be electrically sensible.
//!
//! Excludes: drawing by clicks (the `wire` command and its tool), joining other wires' ends.

use std::collections::BTreeSet;

use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::connectivity::wiring::{net_fixed, net_number, net_potential};
use ecad_model::{ConnectionPointId, Document, End, Op, PageId, Pt, RouteId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::Point;
use crate::commands::run::{Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::wires::commands::nets::NetReply;
use crate::wires::commands::wires::net_view;
use crate::wires::joining::{WireInput, plan_wire};
use crate::wires::kept_number::{KeptNumber, NumbersBefore};
use crate::wires::routes::wire_between;
use crate::wires::words::point_words;

/// The way out of a join that would short two potentials.
pub const SHORT_WAY_OUT: &str = "Nothing was changed. Connect points of one potential, or change a potential first (`potential`).";

/// The way out of a join of two fixed wire numbers.
pub const FIXED_WAY_OUT: &str = "Nothing was changed. Change one net's number first (`wirenumber`).";

/// One wire between two connection points shown on one page. The route runs from `from` to
/// `to`: through the `via` points when given, else clear of the page's symbols and wires (never along another wire
/// or through a symbol), straight when it can be, with as few bends as it can, across first among equals; a point
/// whose wire already leaves it straight out is joined by a tee on that wire a step out. A terminal is reached across
/// the row it sits on: on its top or bottom (in its own frame), whichever faces the other end, whichever of its sides
/// is named. Refused when the points are the same, are already
/// joined by a wire, are not shown on one page, or carry different potentials or fixed numbers.
/// Any other join of two numbered nets keeps one number: the one fixed by hand, else the lower.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ConnectpointsParams {
    /// The connection point the wire starts at.
    pub from: ConnectionPointId,
    /// The connection point it ends at.
    pub to: ConnectionPointId,
    /// The page to draw it on, when both points are shown on more than one page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// The points the route passes through, in order, between the two ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<Vec<Point>>,
}

/// What `connectpoints` drew.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ConnectpointsReply {
    /// The new route (the drawn line).
    pub route: RouteId,
    /// The page it is drawn on.
    pub page: PageId,
    /// The wire it carries.
    pub wire: Option<WireId>,
    /// The wire number of its net (none: not numbered).
    pub number: Option<String>,
    /// Its net, as `net` reads it (none: the wire could not be found).
    pub net: Option<NetReply>,
    /// The number the net keeps and the ones dropped, when it joined nets with different numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_number: Option<KeptNumber>,
}
impl Reply for ConnectpointsReply {}

/// `connectpoints`: one wire between two connection points.
pub enum Connectpoints {}
impl Request for Connectpoints {
    const ID: &'static str = "connectpoints";
    type Params = ConnectpointsParams;
    type Reply = ConnectpointsReply;
}

impl Generic for Connectpoints {
    const TITLE: &'static str = "Connect Points";
    const PAGES: Pages = Pages::Any;

    fn run(p: ConnectpointsParams, cx: &mut Cx<'_>) -> Result<Outcome<ConnectpointsReply>, CmdError> {
        let via: Vec<Pt> = p.via.unwrap_or_default().into_iter().map(|v| v.0).collect();
        let doc = cx.doc;
        let drawn = Drawn { style: cx.plain.clone(), tol: cx.tolerance };
        let (page, ops, route) = plan(doc, cx.ids, &drawn, Ask { from: p.from, to: p.to, page: p.page, via })?;
        let label = format!("Connect {} to {}", point_words(cx.doc, p.from), point_words(cx.doc, p.to));
        let (from, to) = (p.from, p.to);
        let numbers = NumbersBefore::of(doc, &ops);
        Ok(Outcome::edit_then(label, ops, move |doc| {
            // A terminal's sides are one point: the wire may end on another side than the one named.
            let sides = |t: ConnectionPointId| -> Vec<ConnectionPointId> {
                std::iter::once(t).chain(doc.connection_points().keys().copied().filter(|x| *x != t && same_terminal(doc, *x, t))).collect()
            };
            let wire = sides(from).into_iter().flat_map(|a| sides(to).into_iter().map(move |b| (a, b))).find_map(|(a, b)| wire_between(doc, a, b));
            let conn = doc.connectivity();
            let net = wire.and_then(|w| conn.net_of_conductor(w)).and_then(|n| conn.net(n));
            let number = wire.and_then(|w| ecad_model::connectivity::earthing::of_part_with(doc, w, |part| net_number(doc, part))?);
            ConnectpointsReply { route, page, wire, number, net: net.map(|n| net_view(doc, n)), kept_number: numbers.kept(doc) }
        }))
    }
}

/// What to connect: the two points, the page when given, and the points the route passes through.
#[derive(Debug, Clone)]
pub struct Ask {
    pub from: ConnectionPointId,
    pub to: ConnectionPointId,
    pub page: Option<PageId>,
    pub via: Vec<Pt>,
}

/// What a drawn line takes from the project: the style of new items and the snap tolerance.
#[derive(Debug, Clone)]
pub struct Drawn {
    pub style: ecad_model::Style,
    pub tol: f64,
}

/// The page, the ops and the new route of a wire between `ask.from` and `ask.to`, from the
/// document and new IDs alone.
///
/// # Errors
/// The refusals listed on [`ConnectpointsParams`], in words; nothing is planned then.
pub fn plan(doc: &Document, ids: &mut ecad_model::IdAllocator, drawn: &Drawn, ask: Ask) -> Result<(PageId, Vec<Op>, RouteId), CmdError> {
    let Ask { from, to, page, via } = ask;
    for t in [from, to] {
        if !doc.connection_points().contains_key(&t) {
            return Err(CmdError::not_found("connection point", format!("There is no connection point {}. Nothing was changed.", t.hex())));
        }
    }
    let (a, b) = (point_words(doc, from), point_words(doc, to));
    if from == to {
        return Err(CmdError::refused(format!("{a} is one connection point; a wire needs two. Nothing was changed.")));
    }
    if wire_between(doc, from, to).is_some() {
        return Err(CmdError::refused(format!("{a} and {b} are already joined by a wire. Nothing was changed.")));
    }
    join_sense(doc, from, to, &a, &b)?;
    let page = page_of(doc, from, to, page, &a, &b)?;
    let (Some(pa), Some(pb)) = (connection_point_position(doc, page, from), connection_point_position(doc, page, to)) else {
        return Err(CmdError::refused(format!("{a} and {b} are not both shown on that page. Nothing was changed.")));
    };
    // A terminal is reached across its row, on the side facing the other end; `via` points set the run as given.
    let ((from, pa), (to, pb)) =
        if via.is_empty() { (across_the_row(doc, page, from, pa, pb), across_the_row(doc, page, to, pb, pa)) } else { ((from, pa), (to, pb)) };
    // Clear of the page's symbols and wires, across first among equals; an end whose pin already has its wire leaving
    // straight out joins that wire a step out (a junction).
    let (points, joins) = if via.is_empty() {
        let body = |t| crate::wires::placing::body_of(doc, page, t);
        let mut o = crate::wires::router::Obstacles::of_page(doc, page);
        // An arrow this wire turns to face away (the first wire to land on it): the run goes where its body will be.
        let (mut bf, mut bt) = (body(from), body(to));
        for (t, at, other, b) in [(from, pa, pb, &mut bf), (to, pb, pa, &mut bt)] {
            if crate::continuations::face_away(doc, page, t, other).is_some()
                && let Some(old) = *b
            {
                let new = crate::continuations::turned_box(old, at);
                if let Some(x) = o.bodies.iter_mut().find(|x| **x == old) {
                    *x = new;
                }
                *b = Some(new);
            }
        }
        let run = crate::wires::router::run(pa, pb, Pt::new(pb.x, pa.y), bf, bt, &o, true);
        let joins = [!run.start.near(pa, 1e-9), !run.end.near(pb, 1e-9)];
        (std::iter::once(run.start).chain(run.corners).chain(std::iter::once(run.end)).collect::<Vec<Pt>>(), joins)
    } else {
        (std::iter::once(pa).chain(via).chain(std::iter::once(pb)).collect(), [false, false])
    };
    let max_points = ecad_model::objects::route::MAX_POINTS;
    let join = joins.iter().any(|j| *j);
    let input = WireInput { page, style: drawn.style.clone(), points, potential: None, join, tol: drawn.tol, quiet: &[], max_points };
    let plan = plan_wire(doc, ids, input)?;
    // A terminal's side facing the other end counts as the terminal: its four sides are one point. An end at a junction
    // lands on the wire leaving its point.
    let at_point = |end: End, want: ConnectionPointId| plan.attached.iter().any(|(e, t)| *e == end && (*t == want || same_terminal(doc, *t, want)));
    let on_its_wire = |end: End, want: ConnectionPointId| {
        plan.joined.iter().any(|(e, r, _)| *e == end && doc.routes().get(r).is_some_and(|x| x.ends.iter().any(|q| q.point() == Some(want))))
    };
    let lands = |end: End, want: ConnectionPointId| at_point(end, want) || (joins[usize::from(end == End::B)] && on_its_wire(end, want));
    if !lands(End::A, from) || !lands(End::B, to) {
        return Err(CmdError::refused(format!(
            "The wire's ends would not land on {a} and {b} (another point is shown at the same place). Nothing was changed."
        )));
    }
    Ok((page, plan.ops, plan.route))
}

/// Where a wire from `other` reaches the point `t` shown at `at` on `page`: for a terminal (points on the sides of its
/// circle), its top or bottom point in its own frame (the clamps across the row it sits on), whichever lies further
/// towards `other`, so the wire never runs along the row between the terminals; any other point is itself.
fn across_the_row(doc: &Document, page: PageId, t: ConnectionPointId, at: Pt, other: Pt) -> (ConnectionPointId, Pt) {
    use ecad_model::geometry::point::Compass;
    let Some(cp) = doc.connection_points().get(&t) else { return (t, at) };
    if cp.key.as_ref().and_then(|k| k.edge()).is_none() {
        return (t, at);
    }
    let side = |c: Compass| {
        doc.connection_points_of(cp.owner)
            .find(|(_, x)| x.label == cp.label && x.key.as_ref().and_then(|k| k.edge()) == Some(c))
            .and_then(|(x, _)| connection_point_position(doc, page, x).map(|p| (x, p)))
    };
    let (Some(n), Some(s)) = (side(Compass::N), side(Compass::S)) else { return (t, at) };
    let mid = Pt::new((n.1.x + s.1.x) / 2.0, (n.1.y + s.1.y) / 2.0);
    let towards = |p: Pt| (p.x - mid.x) * (other.x - mid.x) + (p.y - mid.y) * (other.y - mid.y);
    if towards(s.1) > towards(n.1) { s } else { n }
}

/// Whether `a` and `b` are two sides of one terminal: points on the sides of its circle (`PointKey::Edge`) of one
/// device with one label.
fn same_terminal(doc: &Document, a: ConnectionPointId, b: ConnectionPointId) -> bool {
    let side = |t: ConnectionPointId| doc.connection_points().get(&t).filter(|x| x.key.as_ref().is_some_and(|k| k.edge().is_some()));
    match (side(a), side(b)) {
        (Some(x), Some(y)) => x.owner == y.owner && x.label == y.label,
        _ => false,
    }
}

/// The page to draw on: `page` when given and both points are shown there, else the one page
/// both are shown on.
fn page_of(doc: &Document, from: ConnectionPointId, to: ConnectionPointId, page: Option<PageId>, a: &str, b: &str) -> Result<PageId, CmdError> {
    let shown = |t: ConnectionPointId| -> BTreeSet<PageId> {
        doc.page_order().iter().copied().filter(|pg| connection_point_position(doc, *pg, t).is_some()).collect()
    };
    let both: Vec<PageId> = shown(from).intersection(&shown(to)).copied().collect();
    match (page, both.as_slice()) {
        (Some(p), _) if both.contains(&p) => Ok(p),
        (Some(_), _) => Err(CmdError::refused(format!("{a} and {b} are not both shown on that page. Nothing was changed."))),
        (None, [p]) => Ok(*p),
        (None, []) => Err(CmdError::refused(format!(
            "{a} and {b} are not shown on one page; a wire is drawn on one page. Join pages with a reference. Nothing was changed."
        ))),
        (None, _) => {
            Err(CmdError::refused(format!("{a} and {b} are both shown on {} pages; say which with `page`. Nothing was changed.", both.len())))
        }
    }
}

/// Refuse joining the nets of `from` and `to` when they carry different potentials or both have
/// fixed numbers that differ. A return may be joined to earth: each keeps its own name and number.
fn join_sense(doc: &Document, from: ConnectionPointId, to: ConnectionPointId, a: &str, b: &str) -> Result<(), CmdError> {
    let conn = doc.connectivity();
    let (Some(ka), Some(kb)) = (conn.net_of_connection_point(from), conn.net_of_connection_point(to)) else { return Ok(()) };
    if ka == kb {
        return Ok(());
    }
    let (Some(x), Some(y)) = (conn.net(ka), conn.net(kb)) else { return Ok(()) };
    if let (Some(px), Some(py)) = (net_potential(doc, x).name, net_potential(doc, y).name)
        && !px.eq_ignore_ascii_case(&py)
    {
        if ecad_model::connectivity::earthing::earths(doc, &px, &py) {
            return Ok(());
        }
        return Err(CmdError::refused(format!("{a} carries {px} and {b} carries {py}; joining them would short them. {SHORT_WAY_OUT}")));
    }
    if net_fixed(x) && net_fixed(y) {
        let (fx, fy) = (net_number(doc, x).unwrap_or_default(), net_number(doc, y).unwrap_or_default());
        if fx != fy {
            return Err(CmdError::refused(format!("{a} and {b} have fixed wire numbers of their own ({fx} and {fy}). {FIXED_WAY_OUT}")));
        }
    }
    Ok(())
}
