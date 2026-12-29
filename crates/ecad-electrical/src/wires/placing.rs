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
    doc: &Document, ids: &mut IdAllocator, page: PageId, style: Style, symbol: crate::continuations::ArrowSymbol, placement: Placement, aid: Aid,
) -> Result<Tagless, CmdError> {
    use crate::continuations::ArrowSymbol;
    let mut ops = Vec::new();
    let s = match symbol {
        ArrowSymbol::Starter(s) => s,
        ArrowSymbol::Project(_) => continuation_starter(),
    };
    let definition = match symbol {
        ArrowSymbol::Project(id) => id,
        ArrowSymbol::Starter(s) => match symbols::catalogue::embedded(doc, s) {
            Some(d) => d,
            None => {
                let d: DefinitionId = ids.fresh();
                ops.push(Op::EmbedDefinition { id: d, definition: s.definition()?.clone() });
                d
            }
        },
    };
    let (id, connection_point, tip, item, representation): (AidId, ConnectionPointId, ConnectionPointId, ItemId, RepresentationId) =
        (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    ops.push(Op::CreateAid { id, aid });
    for (point, key) in [(connection_point, "1"), (tip, "2")] {
        ops.push(Op::AddConnectionPoint {
            id: point,
            connection_point: ConnectionPoint {
                owner: id.into(),
                label: None,
                key: Some(ecad_model::PointKey::def(key)),
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        });
    }
    ops.push(Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Symbol(SymbolInstance { definition, placement })) });
    ops.push(Op::LinkRepresentation {
        id: representation,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Aid(id),
            page,
            form: Form::Symbol,
            role: ecad_model::Role::Part(s.part_role()),
            items: vec![item],
            connection_points: BTreeMap::new(),
            locked: false,
        },
    });
    let tip_local = arrow_tip_local(doc, symbol)?;
    // Free ends at the tail land on it; when there are none, those at the tip land on the tip (a wire lands on one of the
    // two places, never both).
    let mut attached = loose_ends_at(doc, page, placement.origin, ON_WIRE);
    let mut landing = connection_point;
    if attached.is_empty() {
        attached = loose_ends_at(doc, page, placement.apply(tip_local), ON_WIRE);
        landing = tip;
    }
    let mut edits = RouteEdits::new(doc);
    for (r, end) in &attached {
        edits.set_end(*r, *end, RouteEnd::Point(landing));
    }
    ops.extend(edits.ops());
    Ok(Tagless { ops, aid: id, connection_point, item, representation, definition, attached })
}

/// Where arrow `symbol`'s tip is in its own frame.
///
/// # Errors
/// The starter definition cannot be built (never expected).
pub fn arrow_tip_local(doc: &Document, symbol: crate::continuations::ArrowSymbol) -> Result<Pt, CmdError> {
    use crate::continuations::ArrowSymbol;
    Ok(match symbol {
        ArrowSymbol::Project(id) => doc.definitions().get(&id).map_or(Pt::new(0.0, -5.0), crate::continuations::tip_local),
        ArrowSymbol::Starter(s) => crate::continuations::tip_local(s.definition()?),
    })
}

/// The origin that puts arrow `symbol`'s tip at `tip` when it is placed turned by `rotation` (mirrored or not): the arrow
/// body sits behind the wire end it points into.
///
/// # Errors
/// As [`arrow_tip_local`].
pub fn origin_for_tip(
    doc: &Document, symbol: crate::continuations::ArrowSymbol, tip: Pt, rotation: ecad_model::geometry::units::Radians, mirror: bool,
) -> Result<Pt, CmdError> {
    let local = arrow_tip_local(doc, symbol)?;
    let offset = Placement { origin: Pt::new(0.0, 0.0), rotation, mirror, scale: 1.0 }.apply(local);
    Ok(Pt::new(tip.x - offset.x, tip.y - offset.y))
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
/// The returned ops add the new route; the changes to existing routes (the route itself, and the routes teed onto it)
/// go to `edits`, so that splits planned together change a route they share once: a wire teed onto two wires that
/// are both split is one edit, not two recording the same value. The caller adds `edits.ops()` after every split's
/// ops.
///
/// # Errors
/// No such route, or the point at one of its ends.
pub(crate) fn plan_split_in(
    doc: &Document, ids: &mut IdAllocator, on: &OnRoute, first: (RouteEnd, Pt), second: (RouteEnd, Pt), edits: &mut RouteEdits<'_>,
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
    // A corner under an end is that end.
    keep.pop_if(|p| p.near(first.1, 1e-9));
    if rest.first().is_some_and(|p| p.near(second.1, 1e-9)) {
        rest.remove(0);
    }
    keep.push(first.1);
    rest.insert(0, second.1);
    let style = route_item(doc, r).map(|(_, _, i)| i.style.clone()).ok_or(CmdError::refused("The wire has no drawing on this page."))?;
    let (new, new_item, mut ops) = add_route(ids, route.page, style, rest, [second.0, route.ends[1]]);
    // Its number is drawn as it was on both parts.
    if let Some(Op::AddRoute { route: part, .. }) = ops.first_mut() {
        part.label_form = route.label_form;
    }
    let split_at = route.along(on.at).map_or(0.0, |(s, _)| s);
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
    drawn_box(doc, doc.representations().get(&rep)?)
}

/// The page box of symbol `r`: its definition's graphics and points, placed.
pub fn drawn_box(doc: &Document, r: &Representation) -> Option<(Pt, Pt)> {
    let (def, placement) = crate::devices::tags::rep_definition(doc, r)?;
    crate::devices::texts::placed_box(def, &placement)
}
