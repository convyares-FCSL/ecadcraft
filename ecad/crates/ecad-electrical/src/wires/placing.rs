//! Placing a wire on a route: tagless runs, hits and splits.

use super::*;

/// A planned continuation (a drawing aid).
#[derive(Debug, Clone)]
pub struct Tagless {
    pub ops: Vec<Op>,
    pub aid: AidId,
    pub connection_point: ConnectionPointId,
    pub item: ItemId,
    pub representation: RepresentationId,
    pub definition: DefinitionId,
    /// Free route ends found at the point, now on it.
    pub attached: Vec<(RouteId, End)>,
}

/// Plan aid `aid` drawn with starter `s` at `placement` on `page` (a continuation: its symbol,
/// its one connection point); free route ends lying on its connection point land on it.
///
/// # Errors
/// The starter definition cannot be built (never expected).
pub fn plan_tagless(
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: Style, s: &Starter, placement: Placement, aid: Aid,
) -> Result<Tagless, CmdError> {
    let mut ops = Vec::new();
    let definition = match symbols::catalogue::embedded(doc, s) {
        Some(d) => d,
        None => {
            let d: DefinitionId = ids.fresh();
            ops.push(Op::EmbedDefinition { id: d, definition: s.definition()?.clone() });
            d
        }
    };
    let (id, connection_point, item, representation): (AidId, ConnectionPointId, ItemId, RepresentationId) =
        (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    ops.push(Op::CreateAid { id, aid });
    ops.push(Op::AddConnectionPoint {
        id: connection_point,
        connection_point: ConnectionPoint {
            owner: id.into(),
            label: None,
            key: Some(ecad_model::PointKey::def("1")),
            accepts: Default::default(),
            protective_earth: false,
            role: None,
        },
    });
    ops.push(Op::AddItem { id: item, item: Item { page, style, kind: ItemKind::Symbol(SymbolInstance { definition, placement }) } });
    ops.push(Op::LinkRepresentation {
        id: representation,
        rep: Representation {
            texts: Default::default(),
            subject: Subject::Aid(id),
            page,
            form: Form::Symbol,
            role: ecad_model::Role::Part(s.part_role()),
            items: vec![item],
            connection_points: BTreeMap::new(),
        },
    });
    let attached = loose_ends_at(doc, page, placement.origin, ON_WIRE);
    let mut edits = RouteEdits::new(doc);
    for (r, end) in &attached {
        edits.set_end(*r, *end, RouteEnd::Point(connection_point));
    }
    ops.extend(edits.ops());
    Ok(Tagless { ops, aid: id, connection_point, item, representation, definition, attached })
}

/// The ops that land free route ends on a symbol just planned: each free end on `page` lying on
/// one of `points` (the new connection points, each with where it sits in the symbol's frame)
/// once placed at `placement` lands on that point, as a continuation's point takes them. Ends
/// already on a point or on another route are left alone. Returns the ops and the ends landed.
pub fn land_free_ends(
    doc: &Document, page: PageId, placement: &Placement, points: impl IntoIterator<Item = (Pt, ConnectionPointId)>,
) -> (Vec<Op>, Vec<(RouteId, End)>) {
    let mut edits = RouteEdits::new(doc);
    let mut landed = Vec::new();
    for (local, t) in points {
        for (r, end) in loose_ends_at(doc, page, placement.apply(local), ON_WIRE) {
            if !landed.contains(&(r, end)) {
                edits.set_end(r, end, RouteEnd::Point(t));
                landed.push((r, end));
            }
        }
    }
    (edits.ops(), landed)
}

/// [`land_free_ends`] for a terminal with a point on each side of its circle (`sides`: each point where its
/// definition draws it): a free line end at the terminal's centre or on one of its sides lands on the side facing the
/// line's next point, and the end is moved onto it, so the line stops at the circle.
pub fn land_free_ends_on_sides(
    doc: &Document, page: PageId, placement: &Placement, sides: &[(Pt, ConnectionPointId)],
) -> (Vec<Op>, Vec<(RouteId, End)>) {
    let mut edits = RouteEdits::new(doc);
    let mut landed: Vec<(RouteId, End)> = Vec::new();
    let c = placement.origin;
    let shown: Vec<(Pt, ConnectionPointId)> = sides.iter().map(|(p, t)| (placement.apply(*p), *t)).collect();
    for at in std::iter::once(c).chain(shown.iter().map(|(p, _)| *p)) {
        for (r, end) in loose_ends_at(doc, page, at, ON_WIRE) {
            if landed.contains(&(r, end)) {
                continue;
            }
            let Some(route) = doc.routes().get(&r) else { continue };
            let n = route.points.len();
            let toward = if end == End::A { route.points.get(1) } else { n.checked_sub(2).and_then(|k| route.points.get(k)) };
            let Some(q) = toward.copied() else { continue };
            let dot = |p: Pt| (p.x - c.x) * (q.x - c.x) + (p.y - c.y) * (q.y - c.y);
            let Some((p, t)) = shown.iter().copied().max_by(|a, b| dot(a.0).total_cmp(&dot(b.0))) else { continue };
            if let Some(x) = edits.get(r) {
                let i = if end == End::A { 0 } else { x.points.len().saturating_sub(1) };
                if let Some(v) = x.points.get_mut(i) {
                    *v = p;
                }
                if let Some(e) = x.ends.get_mut(if end == End::A { 0 } else { 1 }) {
                    *e = RouteEnd::Point(t);
                }
            }
            landed.push((r, end));
        }
    }
    (edits.ops(), landed)
}

/// The nearest point to `p` on segment `a`-`b`, and its distance.
pub(super) fn on_segment(p: Pt, a: Pt, b: Pt) -> (Pt, f64) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let q = Pt::new(a.x + t * dx, a.y + t * dy);
    (q, q.dist(p))
}

/// A route found under a point: the route, the segment index and the point on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnRoute {
    pub route: RouteId,
    pub segment: usize,
    pub at: Pt,
}

/// Where a terminal placed at `at` lands on a route, or `None` when `at` is on no route (or on a
/// route's free end): it is then placed on its own.
pub fn landing_point(doc: &Document, page: PageId, at: Pt) -> Option<OnRoute> {
    let on = route_at(doc, page, at, ON_WIRE, None)?;
    let route = doc.routes().get(&on.route)?;
    let [first, last] = route.end_points()?;
    for (p, e) in [first, last].into_iter().zip(route.ends) {
        if p.near(on.at, ON_WIRE) && e == RouteEnd::Free {
            return None;
        }
    }
    Some(on)
}

/// The route on `page` passing within `tol` of `p` (the nearest; never `except`), with the point
/// snapped to a route vertex within `tol`. Reads the page's routes through the index.
pub fn route_at(doc: &Document, page: PageId, p: Pt, tol: f64, except: Option<RouteId>) -> Option<OnRoute> {
    let mut best: Option<(f64, OnRoute)> = None;
    for r in doc.routes_on(page) {
        if Some(r) == except {
            continue;
        }
        let Some(v) = doc.routes().get(&r).map(|x| &x.points) else { continue };
        let (first, last) = (v.first().copied(), v.last().copied());
        for (i, w) in v.windows(2).enumerate() {
            let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
            let (q, d) = on_segment(p, *a, *b);
            // Hostile geometry (an overflowing segment) gives NaN: never a route there.
            if !(d <= tol && q.is_finite()) {
                continue;
            }
            // A route's interior wins over another route's end at the same point.
            let at_end = first.is_some_and(|f| f.near(q, tol)) || last.is_some_and(|l| l.near(q, tol));
            let d = if at_end { d + tol } else { d };
            if best.is_none_or(|(bd, _)| d < bd) {
                let at = v.iter().copied().find(|x| x.near(q, tol)).unwrap_or(q);
                best = Some((d, OnRoute { route: r, segment: i, at }));
            }
        }
    }
    best.map(|(_, w)| w)
}

/// The route `r` met at `at`: its segment there, when `at` lies within [`ON_WIRE`] of it.
pub fn on_route_of(doc: &Document, r: RouteId, at: Pt) -> Option<OnRoute> {
    let v = &doc.routes().get(&r)?.points;
    let mut best: Option<(f64, usize)> = None;
    for (i, w) in v.windows(2).enumerate() {
        let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
        let (_, d) = on_segment(at, *a, *b);
        if d.is_finite() && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, i));
        }
    }
    let (d, segment) = best?;
    (d <= ON_WIRE).then_some(OnRoute { route: r, segment, at })
}

/// A route split in two at a point.
#[derive(Debug, Clone)]
pub struct Split {
    pub ops: Vec<Op>,
    /// The route, which keeps its first end and its points up to the split.
    pub route: RouteId,
    /// The new second part, from the split to the route's old last end.
    pub new: RouteId,
    /// The second part's item.
    pub new_item: ItemId,
}

/// Plan splitting route `on.route` at `on.at`: the route keeps
/// its first end and ends on `first` (an end and the point it is drawn to); a new route starts on
/// `second` and keeps the old last end. Routes landing on the second part land on the new route.
///
/// # Errors
/// No such route, or the point at one of its ends.
pub(crate) fn plan_split(
    doc: &Document, ids: &mut IdAllocator, on: &OnRoute, first: (RouteEnd, Pt), second: (RouteEnd, Pt),
) -> Result<Split, CmdError> {
    let r = on.route;
    let route = doc.routes().get(&r).ok_or(CmdError::NotFound(Noun::Wire))?;
    let v = &route.points;
    let [a, b] = route.end_points().ok_or(CmdError::refused("empty route"))?;
    if on.at.near(a, ON_WIRE) || on.at.near(b, ON_WIRE) {
        return Err(CmdError::refused("That is the end of the wire. Click along the wire, away from its ends, or on empty space."));
    }
    let seg = on.segment;
    let mut keep: Vec<Pt> = v.get(..=seg).unwrap_or_default().to_vec();
    let mut rest: Vec<Pt> = v.get(seg + 1..).unwrap_or_default().to_vec();
    if keep.last().is_some_and(|p| p.near(on.at, 1e-9)) {
        keep.pop();
    }
    if rest.first().is_some_and(|p| p.near(on.at, 1e-9)) {
        rest.remove(0);
    }
    keep.push(first.1);
    rest.insert(0, second.1);
    let style = route_item(doc, r).map(|(_, _, i)| i.style.clone()).ok_or(CmdError::refused("The wire has no drawing on this page."))?;
    let (new, new_item, mut ops) = add_route(ids, route.page, style, rest, [second.0, route.ends[1]]);
    let split_at = route.along(on.at).map_or(0.0, |(s, _)| s);
    let mut edits = RouteEdits::new(doc);
    // The routes landing on the second part land on the new route.
    for t in doc.tees_of(r).collect::<Vec<_>>() {
        if let Some(x) = edits.get(t) {
            for e in x.ends.iter_mut() {
                if let RouteEnd::On { route: h, at } = *e
                    && h == r
                    && route.along(at).is_some_and(|(s, _)| s > split_at)
                {
                    *e = RouteEnd::On { route: new, at };
                }
            }
        }
    }
    if let Some(x) = edits.get(r) {
        x.points = keep;
        x.ends[1] = first.0;
    }
    ops.extend(edits.ops());
    Ok(Split { ops, route: r, new, new_item })
}

/// The corner of an orthogonal run from `last` to `to`, none when they share a horizontal or vertical line: the
/// horizontal leg first when `mouse` is further from `last` along X than along Y (the vertical leg then takes the Y
/// difference), the vertical leg first otherwise. Moving the mouse picks the corner.
///
/// # Example
/// ```
/// use ecad_electrical::wires::placing::elbow;
/// use ecad_model::Pt;
/// let (last, to) = (Pt::new(0.0, 0.0), Pt::new(30.0, 10.0));
/// assert_eq!(elbow(last, to, to), Some(Pt::new(30.0, 0.0)), "further across: across first");
/// assert_eq!(elbow(last, to, Pt::new(5.0, 20.0)), Some(Pt::new(0.0, 10.0)), "further up: up first");
/// assert_eq!(elbow(last, Pt::new(30.0, 0.0), to), None, "on one line: no corner");
/// ```
pub fn elbow(last: Pt, to: Pt, mouse: Pt) -> Option<Pt> {
    if (to.x - last.x).abs() < 1e-9 || (to.y - last.y).abs() < 1e-9 {
        return None;
    }
    if (mouse.x - last.x).abs() >= (mouse.y - last.y).abs() { Some(Pt::new(to.x, last.y)) } else { Some(Pt::new(last.x, to.y)) }
}

/// How far out of a symbol's body a run steps before it turns, when it must go round the body to reach a point on
/// it: one grid step, in millimetres.
pub const CLEAR_OF_BODY: f64 = 5.0;

/// The page box of the symbol connection point `t` is drawn on, on `page`: its definition's graphics and points,
/// placed. `None` for a point drawn on no symbol there.
pub fn body_of(doc: &Document, page: PageId, t: ConnectionPointId) -> Option<(Pt, Pt)> {
    let (_, rep, _) = ecad_model::connectivity::derive::connection_point_positions(doc, page).into_iter().find(|(x, _, _)| *x == t)?;
    let r = doc.representations().get(&rep)?;
    let (def, placement) = crate::devices::tags::rep_definition(doc, r)?;
    crate::devices::texts::placed_box(def, &placement)
}

/// The corners of a wire's run from `last` to `to`, the mouse at `mouse`, kept off the bodies of the symbols its ends
/// are on (`start`: the body `last` is on, `end`: the body `to` is on).
///
/// # Semantics
/// The run is orthogonal. Its corner is where the mouse picks it ([`elbow`]) unless that run would cross a body;
/// then the other corner. Where both would (a point on the far side of its body), the run steps
/// [`CLEAR_OF_BODY`] straight out of the side the point is on, and goes round from there. With no way clear of the
/// bodies, the mouse's corner. A straight run (both points on one line) is kept as it is.
///
/// # Example
/// ```
/// use ecad_electrical::wires::placing::corners;
/// use ecad_model::Pt;
/// // A point on top of a 20 × 10 body, reached from below and to the left: round the body, in from above.
/// let body = (Pt::new(0.0, 0.0), Pt::new(20.0, 10.0));
/// let to = Pt::new(10.0, 10.0);
/// let c = corners(Pt::new(-30.0, -20.0), to, to, None, Some(body));
/// assert_eq!(c, vec![Pt::new(-30.0, 15.0), Pt::new(10.0, 15.0)]);
/// ```
pub fn corners(last: Pt, to: Pt, mouse: Pt, start: Option<(Pt, Pt)>, end: Option<(Pt, Pt)>) -> Vec<Pt> {
    let bodies: Vec<(Pt, Pt)> = start.into_iter().chain(end).collect();
    let preferred: Vec<Pt> = elbow(last, to, mouse).into_iter().collect();
    // A straight run goes where it was pointed; only a corner is chosen.
    if bodies.is_empty() || preferred.is_empty() {
        return preferred;
    }
    let clear = |c: &[Pt]| {
        let path: Vec<Pt> = std::iter::once(last).chain(c.iter().copied()).chain(std::iter::once(to)).collect();
        path.windows(2).all(|w| bodies.iter().all(|b| !crosses(w[0], w[1], *b)))
    };
    // Both corners between two points, the mouse's first (one when they are on one line).
    let both = |a: Pt, b: Pt| -> Vec<Vec<Pt>> {
        match elbow(a, b, mouse) {
            None => vec![Vec::new()],
            Some(c) => {
                let other = if c.x == b.x && c.y == a.y { Pt::new(a.x, b.y) } else { Pt::new(b.x, a.y) };
                vec![vec![c], vec![other]]
            }
        }
    };
    let out_start = start.map(|b| step_out(last, b));
    let out_end = end.map(|b| step_out(to, b));
    let mut tries: Vec<Vec<Pt>> = both(last, to);
    if let Some(e) = out_end {
        tries.extend(both(last, e).into_iter().map(|mut c| {
            c.push(e);
            c
        }));
    }
    if let Some(s) = out_start {
        tries.extend(both(s, to).into_iter().map(|c| std::iter::once(s).chain(c).collect()));
        if let Some(e) = out_end {
            tries.extend(both(s, e).into_iter().map(|c| std::iter::once(s).chain(c).chain(std::iter::once(e)).collect()));
        }
    }
    let mut found = tries.into_iter().find(|c| clear(c)).unwrap_or(preferred);
    // No corner on an end, and none twice in a row.
    found.dedup_by(|a, b| a.near(*b, 1e-9));
    found.retain(|c| !c.near(last, 1e-9) && !c.near(to, 1e-9));
    found
}

/// The point [`CLEAR_OF_BODY`] straight out of the side of body `b` that `p` is on (its nearest side).
fn step_out(p: Pt, b: (Pt, Pt)) -> Pt {
    let (lo, hi) = b;
    let sides = [(p.x - lo.x, -1.0, 0.0), (hi.x - p.x, 1.0, 0.0), (p.y - lo.y, 0.0, -1.0), (hi.y - p.y, 0.0, 1.0)];
    let (_, dx, dy) = sides.into_iter().min_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap_or((0.0, 0.0, 1.0));
    Pt::new(p.x + dx * CLEAR_OF_BODY, p.y + dy * CLEAR_OF_BODY)
}

/// Whether segment `a`-`b` runs through box `body` or along its edge: it may only come straight onto the edge (a
/// point there), never pass through or along it.
fn crosses(a: Pt, b: Pt, body: (Pt, Pt)) -> bool {
    // The box grown by a margin: a run onto a point on the edge is inside it for the margin only.
    const MARGIN: f64 = 0.5;
    let (lo, hi) = (Pt::new(body.0.x - MARGIN, body.0.y - MARGIN), Pt::new(body.1.x + MARGIN, body.1.y + MARGIN));
    // The part of the segment inside the box (Liang–Barsky).
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-dx, a.x - lo.x), (dx, hi.x - a.x), (-dy, a.y - lo.y), (dy, hi.y - a.y)] {
        if p.abs() < 1e-12 {
            if q <= 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    (t1 - t0) * dx.hypot(dy) > MARGIN + 1e-6
}
