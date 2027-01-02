//! Placing a wire on a route: tagless runs, hits and splits.

use super::*;

pub use crate::wires::routes::{OnRoute, Split, landing_point, route_at};
pub(crate) use crate::wires::routes::{on_segment, plan_split_in};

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
            draws: Default::default(),
        },
    });
    let tip_local = arrow_tip_local(doc, symbol)?;
    // Free ends at the tail land on it; when there are none, those at the tip land on the tip (a wire lands on one of the
    // two places, never both).
    let mut attached = loose_ends_at(doc, page, placement.origin, on_wire(doc));
    let mut landing = connection_point;
    if attached.is_empty() {
        attached = loose_ends_at(doc, page, placement.apply(tip_local), on_wire(doc));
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
    let offset = Placement { origin: Pt::new(0.0, 0.0), rotation, mirror, scale: crate::symbols::drawn_scale(doc) }.apply(local);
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
        for (r, end) in loose_ends_at(doc, page, placement.apply(local), on_wire(doc)) {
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
        for (r, end) in loose_ends_at(doc, page, at, on_wire(doc)) {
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

/// The route `r` met at `at`: its segment there, when `at` lies within [`on_wire`] of it.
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
    (d <= on_wire(doc)).then_some(OnRoute { route: r, segment, at })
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
