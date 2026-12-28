// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! What dragging a shape's grips does.
//!
//! # Semantics
//! A grip is a number in the order of [`EntityKind::grips`]. Every function gives the shape as it would be, or `None`
//! when the grip is not there or nothing sensible would be left (a circle of no size). None of them changes a drawing.

use serde::{Deserialize, Serialize};

use super::doc::{EntityKind, LwPolyline};
use super::geom::{Arc, EPS, Mat3, PolyVertex, TAU, Vec2, Vec3, arc_to_bulge, ccw_sweep, norm_angle};

/// What dragging a hot grip does; Space or Enter goes to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GripMode {
    /// Move the grip itself (the object's shape changes).
    #[default]
    Stretch,
    /// Move the whole object by the grip displacement.
    Move,
    /// Rotate the object about the grip; the angle is from the grip to the new point.
    Rotate,
    /// Scale the object about the grip; the factor is the distance from the grip to the new point.
    Scale,
    /// Mirror the object about the line from the grip to the new point.
    Mirror,
}

fn set_xy(p: &mut Vec3, q: Vec2) {
    p.x = q.x;
    p.y = q.y;
}

fn translated(k: &EntityKind, d: Vec2) -> EntityKind {
    let mut k = k.clone();
    k.transform(&Mat3::translate(d));
    k
}

/// What a polyline grip index refers to (matches the order of `EntityKind::grips`).
enum PolyGrip {
    Vertex(usize),
    /// Midpoint of the segment starting at this vertex.
    Mid(usize),
}

fn poly_grip(p: &LwPolyline, index: usize) -> Option<PolyGrip> {
    let n = p.vertices.len();
    // Start vertices of the non-degenerate segments, in the same order as Polyline::segments().
    let count = if p.closed { n } else { n.saturating_sub(1) };
    let mut seg_starts = Vec::with_capacity(count);
    for i in 0..count {
        let (Some(v), Some(w)) = (p.vertices.get(i), p.vertices.get((i + 1) % n.max(1))) else { continue };
        if v.p.near(w.p, EPS) && v.bulge.abs() < 1e-12 {
            continue;
        }
        seg_starts.push(i);
    }
    let mut k = 0usize;
    for i in 0..n {
        if k == index {
            return Some(PolyGrip::Vertex(i));
        }
        k += 1;
        if let Some(start) = seg_starts.get(i) {
            if k == index {
                return Some(PolyGrip::Mid(*start));
            }
            k += 1;
        }
    }
    None
}

/// The bulge of the arc from `a` through `m` to `b`; 0 (straight) when they are in line.
fn bulge_through(a: Vec2, m: Vec2, b: Vec2) -> f64 {
    let Some(arc) = Arc::from_3_points(a, m, b) else { return 0.0 };
    let forward = arc.start_point().near(a, 1e-6 * arc.radius.max(1.0));
    arc_to_bulge(if forward { arc.sweep() } else { -arc.sweep() })
}

/// `kind` with grip `index` dragged to `to`. A picture keeps its shape unless `free`.
pub fn stretch_grip(kind: &EntityKind, index: usize, to: Vec2, free: bool) -> Option<EntityKind> {
    if !to.is_finite() {
        return None;
    }
    let delta = to - *kind.grips().get(index)?;
    let mut k = kind.clone();
    match &mut k {
        EntityKind::Line(l) => match index {
            0 => set_xy(&mut l.a, to),
            1 => return Some(translated(kind, delta)),
            _ => set_xy(&mut l.b, to),
        },
        EntityKind::Point(_) | EntityKind::Text(_) | EntityKind::Paragraph(_) | EntityKind::Insert(_) => return Some(translated(kind, delta)),
        EntityKind::Circle(c) => {
            if index == 0 {
                return Some(translated(kind, delta));
            }
            c.radius = Some(c.center.xy().dist(to)).filter(|r| *r > EPS)?;
        }
        EntityKind::Arc(a) => {
            let g = Arc::new(a.center.xy(), a.radius, a.start, a.end);
            let mut through = [g.start_point(), g.mid_point(), g.end_point()];
            // The last grip is the centre.
            let Some(dragged) = through.get_mut(index) else { return Some(translated(kind, delta)) };
            *dragged = to;
            let [start, mid, end] = through;
            let g = Arc::from_3_points(start, mid, end)?;
            *a = super::doc::Arc { center: g.center.to3(0.0), radius: g.radius, start: g.start, end: g.end };
        }
        EntityKind::LwPolyline(p) => stretch_polyline(p, index, to, delta)?,
        EntityKind::Solid(s) => set_xy(s.corners.get_mut(index)?, to),
        EntityKind::Wipeout(w) => w.drag(index, to)?,
        // The first grip is its middle.
        EntityKind::Picture(p) => match index.checked_sub(1) {
            None => return Some(translated(kind, delta)),
            Some(corner) => *p = p.with_corner(corner, to, free)?,
        },
    }
    Some(k)
}

fn level(p: Vec2, q: Vec2) -> bool {
    (p.y - q.y).abs() < EPS
}

fn plumb(p: Vec2, q: Vec2) -> bool {
    (p.x - q.x).abs() < EPS
}

/// `kind`, when it is a closed polyline of four straight sides, each level or plumb.
pub fn upright_rectangle(kind: &EntityKind) -> Option<&LwPolyline> {
    let EntityKind::LwPolyline(p) = kind else { return None };
    let [a, b, c, d] = p.vertices.as_slice() else { return None };
    let straight = p.closed && p.vertices.iter().all(|v| v.bulge.abs() < 1e-12);
    let (a, b, c, d) = (a.p, b.p, c.p, d.p);
    let across_first = level(a, b) && plumb(b, c) && level(c, d) && plumb(d, a);
    let up_first = plumb(a, b) && level(b, c) && plumb(c, d) && level(d, a);
    (straight && (across_first || up_first)).then_some(p)
}

/// The upright rectangle `rectangle` with grip `index` dragged to `to`, still one: a corner takes the two sides that meet
/// there with it, the middle of a side moves that side alone. `None` when a side would be left with no length.
pub fn stretch_rectangle(rectangle: &LwPolyline, index: usize, to: Vec2) -> Option<EntityKind> {
    if !to.is_finite() {
        return None;
    }
    let corner = |i: usize| rectangle.vertices.get(i % 4).map(|v| v.p);
    let (was, moves_x, moves_y) = match poly_grip(rectangle, index)? {
        PolyGrip::Vertex(i) => (corner(i)?, true, true),
        PolyGrip::Mid(i) => {
            let upright = plumb(corner(i)?, corner(i + 1)?);
            (corner(i)?, upright, !upright)
        }
    };
    let mut out = rectangle.clone();
    for v in &mut out.vertices {
        let at = v.p;
        if moves_x && plumb(at, was) {
            v.p.x = to.x;
        }
        if moves_y && level(at, was) {
            v.p.y = to.y;
        }
    }
    let (a, c) = (out.vertices.first()?.p, out.vertices.get(2)?.p);
    (!level(a, c) && !plumb(a, c)).then_some(EntityKind::LwPolyline(out))
}

fn stretch_polyline(polyline: &mut LwPolyline, index: usize, to: Vec2, delta: Vec2) -> Option<()> {
    let count = polyline.vertices.len();
    match poly_grip(polyline, index)? {
        PolyGrip::Vertex(i) => polyline.vertices.get_mut(i)?.p = to,
        PolyGrip::Mid(i) => {
            let next = (i + 1) % count.max(1);
            let (start, end) = (polyline.vertices.get(i)?.p, polyline.vertices.get(next)?.p);
            if polyline.vertices.get(i)?.bulge.abs() > 1e-12 {
                // Arc segment: reshape through the dragged midpoint.
                polyline.vertices.get_mut(i)?.bulge = bulge_through(start, to, end);
            } else {
                polyline.vertices.get_mut(i)?.p = start + delta;
                polyline.vertices.get_mut(next)?.p = end + delta;
            }
        }
    }
    Some(())
}

/// A multifunctional grip option besides Stretch (the menu a polyline, line or arc grip shows).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GripAction {
    /// Polyline: insert a vertex after this vertex, or on this segment.
    AddVertex,
    /// Polyline: remove this vertex.
    RemoveVertex,
    /// Polyline: make this straight segment an arc through a picked point.
    ToArc,
    /// Polyline: make this arc segment straight.
    ToLine,
    /// Line or arc end: lengthen or shorten the object along itself.
    Lengthen,
    /// Arc midpoint: change the radius, keeping the center and angles.
    Radius,
}

impl GripAction {
    /// The command-line keyword at the hot-grip prompt.
    pub fn keyword(self) -> &'static str {
        match self {
            GripAction::AddVertex => "Add vertex",
            GripAction::RemoveVertex => "Remove vertex",
            GripAction::ToArc => "conVert to arc",
            GripAction::ToLine => "conVert to line",
            GripAction::Lengthen => "Lengthen",
            GripAction::Radius => "Radius",
        }
    }
    /// The grip menu label.
    pub fn label(self) -> &'static str {
        match self {
            GripAction::AddVertex => "Add Vertex",
            GripAction::RemoveVertex => "Remove Vertex",
            GripAction::ToArc => "Convert to Arc",
            GripAction::ToLine => "Convert to Line",
            GripAction::Lengthen => "Lengthen",
            GripAction::Radius => "Radius",
        }
    }
    /// The mode name on the command line ("** ADD VERTEX **").
    pub fn title(self) -> &'static str {
        match self {
            GripAction::AddVertex => "** ADD VERTEX **",
            GripAction::RemoveVertex => "** REMOVE VERTEX **",
            GripAction::ToArc => "** CONVERT TO ARC **",
            GripAction::ToLine => "** CONVERT TO LINE **",
            GripAction::Lengthen => "** LENGTHEN **",
            GripAction::Radius => "** RADIUS **",
        }
    }
    /// Whether the option needs a point (or value); the others act at once.
    pub fn needs_point(self) -> bool {
        !matches!(self, GripAction::RemoveVertex | GripAction::ToLine)
    }
}

/// The multifunctional options of grip `index` of `kind` (empty when it has only Stretch):
/// polyline vertices Add/Remove Vertex, polyline segment midpoints Add Vertex and Convert to
/// Arc/Line, line and arc ends Lengthen, the arc midpoint Radius.
pub fn grip_actions(kind: &EntityKind, index: usize) -> Vec<GripAction> {
    match kind {
        EntityKind::LwPolyline(p) => match poly_grip(p, index) {
            Some(PolyGrip::Vertex(_)) if p.vertices.len() > 2 => vec![GripAction::AddVertex, GripAction::RemoveVertex],
            Some(PolyGrip::Vertex(_)) => vec![GripAction::AddVertex],
            Some(PolyGrip::Mid(i)) => {
                let arc = p.vertices.get(i).is_some_and(|v| v.bulge.abs() > 1e-12);
                vec![GripAction::AddVertex, if arc { GripAction::ToLine } else { GripAction::ToArc }]
            }
            None => Vec::new(),
        },
        EntityKind::Line(_) if index == 0 || index == 2 => vec![GripAction::Lengthen],
        EntityKind::Arc(_) if index == 0 || index == 2 => vec![GripAction::Lengthen],
        EntityKind::Arc(_) if index == 1 => vec![GripAction::Radius],
        _ => Vec::new(),
    }
}

/// The object after the multifunctional `action` on grip `index`, with the picked point `to`
/// (Add Vertex: the new vertex; Convert to Arc: a point on the arc; Lengthen: the new end,
/// projected onto the object; Radius: a point on the new circle) or the typed `value` (Lengthen:
/// the change in length; Radius: the new radius). `None` when the option doesn't apply or the
/// result would be degenerate.
pub fn grip_action(kind: &EntityKind, index: usize, action: GripAction, to: Option<Vec2>, value: Option<f64>) -> Option<EntityKind> {
    if !grip_actions(kind, index).contains(&action) || to.is_some_and(|p| !p.is_finite()) || value.is_some_and(|v| !v.is_finite()) {
        return None;
    }
    let mut k = kind.clone();
    match (&mut k, action) {
        (EntityKind::LwPolyline(p), GripAction::AddVertex) => {
            let to = to?;
            let at = match poly_grip(p, index)? {
                PolyGrip::Vertex(i) | PolyGrip::Mid(i) => i,
            };
            if at >= p.vertices.len() {
                return None;
            }
            let v = p.vertices.get_mut(at)?;
            // The segment is split in two straight ones.
            v.bulge = 0.0;
            let nv = PolyVertex { p: to, bulge: 0.0, ..*v };
            p.vertices.insert(at + 1, nv);
        }
        (EntityKind::LwPolyline(p), GripAction::RemoveVertex) => {
            let PolyGrip::Vertex(i) = poly_grip(p, index)? else { return None };
            if p.vertices.len() <= 2 || i >= p.vertices.len() {
                return None;
            }
            p.vertices.remove(i);
            // The segment into the removed vertex now runs to the next one: straight.
            let n = p.vertices.len();
            let prev = if i == 0 { if p.closed { n - 1 } else { return Some(k) } } else { i - 1 };
            p.vertices.get_mut(prev)?.bulge = 0.0;
        }
        (EntityKind::LwPolyline(p), GripAction::ToArc) => {
            let PolyGrip::Mid(i) = poly_grip(p, index)? else { return None };
            let j = (i + 1) % p.vertices.len().max(1);
            let (a, b) = (p.vertices.get(i)?.p, p.vertices.get(j)?.p);
            let bulge = bulge_through(a, to?, b);
            if bulge.abs() < 1e-12 || !bulge.is_finite() {
                return None;
            }
            p.vertices.get_mut(i)?.bulge = bulge;
        }
        (EntityKind::LwPolyline(p), GripAction::ToLine) => {
            let PolyGrip::Mid(i) = poly_grip(p, index)? else { return None };
            p.vertices.get_mut(i)?.bulge = 0.0;
        }
        (EntityKind::Line(l), GripAction::Lengthen) => {
            let (fixed, end) = if index == 0 { (l.b.xy(), l.a.xy()) } else { (l.a.xy(), l.b.xy()) };
            let len = fixed.dist(end);
            let dir = (end - fixed).normalized();
            if dir == Vec2::ZERO {
                return None;
            }
            let new_len = match (value, to) {
                (Some(d), _) => len + d,
                (None, Some(p)) => (p - fixed).dot(dir),
                _ => return None,
            };
            if !(new_len > EPS && new_len.is_finite()) {
                return None;
            }
            let q = fixed + dir * new_len;
            set_xy(if index == 0 { &mut l.a } else { &mut l.b }, q);
        }
        (EntityKind::Arc(a), GripAction::Lengthen) => {
            let c = a.center.xy();
            let ang = match (value, to) {
                (Some(d), _) if a.radius > EPS => {
                    let da = d / a.radius;
                    if index == 0 { a.start - da } else { a.end + da }
                }
                (None, Some(p)) if !p.near(c, EPS) => c.angle_to(p),
                _ => return None,
            };
            let ang = norm_angle(ang);
            if index == 0 {
                a.start = ang;
            } else {
                a.end = ang;
            }
            let sweep = ccw_sweep(a.start, a.end);
            if !(sweep > 1e-9 && sweep < TAU - 1e-9) {
                return None;
            }
        }
        (EntityKind::Arc(a), GripAction::Radius) => {
            let r = match (value, to) {
                (Some(r), _) => r,
                (None, Some(p)) => a.center.xy().dist(p),
                _ => return None,
            };
            if !(r > EPS && r.is_finite()) {
                return None;
            }
            a.radius = r;
        }
        _ => return None,
    }
    Some(k)
}

/// The transform for a multi-functional grip mode about `base` with the dragged point `to`.
pub fn mode_matrix(mode: GripMode, base: Vec2, to: Vec2) -> Option<Mat3> {
    match mode {
        GripMode::Stretch => None,
        GripMode::Move => Some(Mat3::translate(to - base)),
        GripMode::Rotate => Some(Mat3::rotate_about(base, base.angle_to(to))),
        GripMode::Scale => {
            let f = base.dist(to);
            (f > EPS && f.is_finite()).then(|| Mat3::scale_about(base, f))
        }
        GripMode::Mirror => (!base.near(to, EPS)).then(|| Mat3::mirror(base, to)),
    }
}

#[cfg(test)]
mod tests;
