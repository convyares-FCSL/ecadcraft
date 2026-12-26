//! What a panel layout page leaves out so that it can be read on paper: no line of the layout runs through a text, and a
//! cropped view shows nothing past its window. Nothing moves; lines are cut where they would cross. What a device covers is
//! not cut: the device has a blank area ([`super::draw`]).

use ecad_canvas::doc::{Corner, EntityKind, HAlign, Outline, VAlign, Wipeout};
use ecad_canvas::geom::{Arc, Polyline, Vec2};
use ecad_electrical::cables::layout::clip_outside;
use ecad_electrical::panel::labels::{apart, around};
use ecad_model::{Primitive, Pt};

use super::draw::{PanelObject, PanelPart};
use crate::convert::kind_for_primitive;
use crate::styles::draw::{DrawStyles, width_in};

/// The clear space round a text, in text heights.
const ROOM: f64 = 0.12;
/// Letters that reach below the line a text stands on.
const BELOW_THE_LINE: &[char] = &['g', 'j', 'p', 'q', 'y', ',', ';', '(', ')', '[', ']'];
const TOL: f64 = 1e-9;
/// How far a straight piece may be from the curve it is cut from, page units.
const CURVE: f64 = 0.005;
/// How far a hole cut at a window's edge stays inside it, page units: a hole lies within its area.
const RIM: f64 = 0.005;

/// A box on the page, turned by `cos`, `sin` about `at`.
#[derive(Clone, Copy)]
pub(super) struct Area {
    at: Pt,
    cos: f64,
    sin: f64,
    lo: Pt,
    hi: Pt,
}

impl Area {
    /// The box the text `part` is drawn in with its clear space; `None` for anything but a text.
    pub(super) fn of_text(part: &PanelPart, draw: &DrawStyles) -> Option<Area> {
        let (EntityKind::Text(t), Some(kind)) = (&part.kind, part.text) else { return None };
        let h = t.height;
        let w = width_in(draw.fonts_for(kind), draw.style(kind), &t.value) * t.width_factor;
        let x = match t.halign {
            HAlign::Center | HAlign::Middle => -w / 2.0,
            HAlign::Right => -w,
            _ => 0.0,
        };
        // Where the renderer puts the line the text stands on.
        let y = match t.valign {
            VAlign::Baseline => 0.0,
            VAlign::Bottom => h / 3.0,
            VAlign::Middle => -h / 2.0,
            VAlign::Top => -h,
        };
        let below = below(&t.value, h);
        let at = t.align_pt.unwrap_or(t.insert);
        let room = ROOM * h;
        Some(Area {
            at: Pt::new(at.x, at.y),
            cos: t.rotation.cos(),
            sin: t.rotation.sin(),
            lo: Pt::new(x - room, y - below - room),
            hi: Pt::new(x + w + room, y + h + room),
        })
    }

    /// `p` in the box's own axes.
    fn within(&self, p: Pt) -> Pt {
        let (x, y) = (p.x - self.at.x, p.y - self.at.y);
        Pt::new(x * self.cos + y * self.sin, y * self.cos - x * self.sin)
    }

    fn on_page(&self, p: Pt) -> Pt {
        Pt::new(self.at.x + p.x * self.cos - p.y * self.sin, self.at.y + p.x * self.sin + p.y * self.cos)
    }

    /// The upright box round it.
    pub(super) fn around(&self) -> (Pt, Pt) {
        let corners = [self.lo, Pt::new(self.hi.x, self.lo.y), self.hi, Pt::new(self.lo.x, self.hi.y)].map(|p| self.on_page(p));
        around(&corners)
    }

    /// The pieces of the path `points` outside it; `None` when it does not enter.
    fn cut_path(&self, points: &[Pt]) -> Option<Vec<Vec<Pt>>> {
        let own: Vec<Pt> = points.iter().map(|p| self.within(*p)).collect();
        let long = |v: &[Pt]| v.windows(2).map(|w| w[0].dist(w[1])).sum::<f64>();
        let left = clip_outside(&own, self.lo, self.hi, TOL);
        (left.iter().map(|p| long(p)).sum::<f64>() < long(&own) - 1e-6)
            .then(|| left.into_iter().map(|p| p.into_iter().map(|q| self.on_page(q)).collect()).collect())
    }

    /// The arcs of the circle between the angles `start` and `end`, cut at its sides: start, end, and whether it is inside.
    fn arcs(&self, centre: Pt, radius: f64, start: f64, end: f64) -> Vec<(f64, f64, bool)> {
        use std::f64::consts::TAU;
        let c = self.within(centre);
        let turn = self.sin.atan2(self.cos);
        // Every angle at which the circle meets a side's line, between the arc's ends.
        let mut cuts = vec![start, end];
        let mut meet = |a: f64| {
            let a = start + (a + turn - start).rem_euclid(TAU);
            if a < end {
                cuts.push(a);
            }
        };
        for x in [self.lo.x, self.hi.x].map(|x| (x - c.x) / radius).into_iter().filter(|x| x.abs() <= 1.0) {
            meet(x.acos());
            meet(-x.acos());
        }
        for y in [self.lo.y, self.hi.y].map(|y| (y - c.y) / radius).into_iter().filter(|y| y.abs() <= 1.0) {
            meet(y.asin());
            meet(std::f64::consts::PI - y.asin());
        }
        cuts.sort_by(f64::total_cmp);
        let inside = |a: f64| {
            let p = self.within(Pt::new(centre.x + radius * a.cos(), centre.y + radius * a.sin()));
            p.x > self.lo.x && p.x < self.hi.x && p.y > self.lo.y && p.y < self.hi.y
        };
        cuts.windows(2).map(|w| (w[0], w[1])).filter(|(a, b)| b - a > TOL).map(|(a, b)| (a, b, inside((a + b) / 2.0))).collect()
    }

    /// What of `part` is outside it; `None` when the part does not enter it (a text never does).
    pub(super) fn cut(&self, part: &PanelPart) -> Option<Vec<PanelPart>> {
        let like = |p: Primitive| PanelPart { kind: kind_for_primitive(&p), ..part.clone() };
        if let Some(points) = path_of(part) {
            let piece = |v: Vec<Pt>| match v.as_slice() {
                [a, b] => like(Primitive::Line { a: *a, b: *b }),
                _ => like(Primitive::Polyline { vertices: v, closed: false, bulges: ecad_model::Bulges::STRAIGHT }),
            };
            return self.cut_path(&points).map(|v| v.into_iter().map(piece).collect());
        }
        let (centre, radius, start, end) = round(part)?;
        let arcs = self.arcs(centre, radius, start, end);
        let outside = arcs.iter().filter(|a| !a.2).map(|(start, end, _)| like(Primitive::Arc { center: centre, radius, start: *start, end: *end }));
        arcs.iter().any(|a| a.2).then(|| outside.collect())
    }
}

/// The circle or arc `part` draws: its middle, its radius and the angles it runs between.
fn round(part: &PanelPart) -> Option<(Pt, f64, f64, f64)> {
    match &part.kind {
        EntityKind::Circle(c) => Some((Pt::new(c.center.x, c.center.y), c.radius, 0.0, std::f64::consts::TAU)),
        EntityKind::Arc(a) => Some((Pt::new(a.center.x, a.center.y), a.radius, a.start, a.end)),
        _ => None,
    }
}

/// The lines `part` draws, as straight pieces that follow its curves to within [`CURVE`]; none for a text or a blank area.
pub(super) fn pieces(part: &PanelPart) -> Vec<(Pt, Pt)> {
    let points = path_of(part).or_else(|| {
        let (c, radius, start, end) = round(part)?;
        let mut points = Vec::new();
        Arc { center: Vec2::new(c.x, c.y), radius, start, end }.tessellate(CURVE, &mut points);
        Some(points.into_iter().map(|p| Pt::new(p.x, p.y)).collect())
    });
    points.unwrap_or_default().windows(2).map(|w| (w[0], w[1])).collect()
}

/// The outline and the holes of a blank area, as straight pieces; none for anything else.
pub(super) fn rims(part: &PanelPart) -> Vec<(Pt, Pt)> {
    let EntityKind::Wipeout(w) = &part.kind else { return Vec::new() };
    let round = |o: &Outline| {
        let points = o.points(CURVE);
        points.iter().zip(points.iter().cycle().skip(1)).map(|(a, b)| (Pt::new(a.x, a.y), Pt::new(b.x, b.y))).collect::<Vec<_>>()
    };
    w.outlines().flat_map(round).collect()
}

/// The path a line or outline draws, its arcs followed to within [`CURVE`].
fn path_of(part: &PanelPart) -> Option<Vec<Pt>> {
    match &part.kind {
        EntityKind::Line(l) => Some(vec![Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y)]),
        EntityKind::LwPolyline(p) if p.vertices.iter().any(|v| v.bulge != 0.0) => {
            let line = Polyline { vertices: p.vertices.clone(), closed: p.closed };
            Some(line.tessellate(CURVE).into_iter().map(|p| Pt::new(p.x, p.y)).collect())
        }
        EntityKind::LwPolyline(p) => {
            let mut v: Vec<Pt> = p.vertices.iter().map(|v| Pt::new(v.p.x, v.p.y)).collect();
            if p.closed {
                v.extend(v.first().copied());
            }
            Some(v)
        }
        _ => None,
    }
}

/// How far letters of `value`, `h` high, reach below the line it stands on.
pub(super) fn below(value: &str, h: f64) -> f64 {
    if value.contains(BELOW_THE_LINE) { h / 4.0 } else { 0.0 }
}

/// The upright box round what `part` draws, a text with its clear space; `None` for a blank area, which draws no line.
pub(super) fn box_of(part: &PanelPart, draw: &DrawStyles) -> Option<(Pt, Pt)> {
    Area::of_text(part, draw).map(|a| a.around()).or_else(|| extent(part))
}

/// The upright box round what `part` draws; `None` for a text, and for a blank area, which draws no line.
pub(super) fn extent(part: &PanelPart) -> Option<(Pt, Pt)> {
    if let Some(points) = path_of(part) {
        return Some(around(&points));
    }
    let (c, r, ..) = round(part)?;
    Some((Pt::new(c.x - r, c.y - r), Pt::new(c.x + r, c.y + r)))
}

/// `parts`, each that `hides` says yes to cut where it enters one of `areas`.
fn keep_out(parts: Vec<PanelPart>, areas: &[Area], hides: &dyn Fn(&PanelPart) -> bool) -> Vec<PanelPart> {
    let boxes: Vec<(Area, (Pt, Pt))> = areas.iter().map(|a| (*a, a.around())).collect();
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        let Some(e) = extent(&part).filter(|_| hides(&part)) else {
            out.push(part);
            continue;
        };
        let mut left = vec![part];
        for (area, _) in boxes.iter().filter(|(_, b)| !apart(*b, e)) {
            left = left.into_iter().flat_map(|p| area.cut(&p).unwrap_or_else(|| vec![p])).collect();
        }
        out.append(&mut left);
    }
    out
}

/// `parts` with trunking run `of`'s hatch kept off its own text by half the text's height, or by `edge`, the page units
/// from the text to the run's edges, where that is less: the outline stays whole.
pub(super) fn hatch_off(parts: Vec<PanelPart>, of: PanelObject, edge: f64, draw: &DrawStyles) -> Vec<PanelPart> {
    let ground = |p: &PanelPart| {
        let (a, EntityKind::Text(t)) = (Area::of_text(p, draw)?, &p.kind) else { return None };
        let along = 0.5 * t.height;
        let across = along.min(edge - 1e-6) - ROOM * t.height;
        Some(Area { lo: Pt::new(a.lo.x - along, a.lo.y - across.max(0.0)), hi: Pt::new(a.hi.x + along, a.hi.y + across.max(0.0)), ..a })
    };
    let areas: Vec<Area> = parts.iter().filter(|p| p.of == of).filter_map(ground).collect();
    keep_out(parts, &areas, &|p| p.of == of)
}

/// `parts` with no line running through a text.
pub(super) fn off_texts(parts: Vec<PanelPart>, draw: &DrawStyles) -> Vec<PanelPart> {
    let texts: Vec<Area> = parts.iter().filter_map(|p| Area::of_text(p, draw)).collect();
    keep_out(parts, &texts, &|_| true)
}

/// Whether the text `part` stands clear of every device in `devices` and of every line and text of `parts`.
pub(super) fn stands_clear(part: &PanelPart, parts: &[PanelPart], devices: &[(Pt, Pt)], draw: &DrawStyles) -> bool {
    let Some(area) = Area::of_text(part, draw) else { return true };
    let own = area.around();
    devices.iter().all(|d| apart(own, *d))
        && parts.iter().all(|p| match Area::of_text(p, draw) {
            Some(other) => apart(own, other.around()),
            None => extent(p).is_none_or(|e| apart(own, e)) || area.cut(p).is_none(),
        })
}

/// `part` cut to the page rectangle `lo`–`hi`: a line, curve or blank area to its parts inside, a text kept when its anchor is
/// inside; nothing when none of it is.
pub(super) fn clipped(part: PanelPart, lo: Pt, hi: Pt) -> Vec<PanelPart> {
    let inside = |p: &Pt| p.x >= lo.x - TOL && p.x <= hi.x + TOL && p.y >= lo.y - TOL && p.y <= hi.y + TOL;
    let within = |b: (Pt, Pt)| inside(&b.0) && inside(&b.1);
    let like = |kind: EntityKind| PanelPart { kind, ..part.clone() };
    if let Some(points) = path_of(&part) {
        if within(around(&points)) {
            return vec![part];
        }
        let piece = |v: Vec<Pt>| match v.as_slice() {
            [a, b] => kind_for_primitive(&Primitive::Line { a: *a, b: *b }),
            _ => kind_for_primitive(&Primitive::Polyline { vertices: v, closed: false, bulges: ecad_model::Bulges::STRAIGHT }),
        };
        return ecad_electrical::panel::geometry::paths_inside(&points, lo, hi).into_iter().map(|v| like(piece(v))).collect();
    }
    if let Some((centre, radius, start, end)) = round(&part) {
        if extent(&part).is_some_and(within) {
            return vec![part];
        }
        let window = Area { at: Pt::new(0.0, 0.0), cos: 1.0, sin: 0.0, lo, hi };
        let kept = window.arcs(centre, radius, start, end).into_iter().filter(|a| a.2);
        return kept.map(|(start, end, _)| like(kind_for_primitive(&Primitive::Arc { center: centre, radius, start, end }))).collect();
    }
    match &part.kind {
        EntityKind::Wipeout(w) => area_inside(w, lo, hi).map(|w| like(EntityKind::Wipeout(w))).into_iter().collect(),
        EntityKind::Text(t) => {
            let at = t.align_pt.unwrap_or(t.insert);
            if inside(&Pt::new(at.x, at.y)) { vec![part] } else { Vec::new() }
        }
        _ => Vec::new(),
    }
}

/// What of `w` is inside the rectangle; its curves stay curves when all of it is.
fn area_inside(w: &Wipeout, lo: Pt, hi: Pt) -> Option<Wipeout> {
    let inside = |o: &Outline, rim: f64| {
        let points = o.points(CURVE);
        let (lo, hi) = (Vec2::new(lo.x + rim, lo.y + rim), Vec2::new(hi.x - rim, hi.y - rim));
        if points.iter().all(|p| p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y) {
            return Some(o.clone());
        }
        let left = polygon_inside(points, lo, hi);
        (ecad_canvas::geom::shoelace(&left).abs() > TOL).then(|| Outline::Path(left.into_iter().map(|p| Corner { p, bulge: 0.0 }).collect()))
    };
    Some(Wipeout { boundary: inside(&w.boundary, -TOL)?, holes: w.holes.iter().filter_map(|h| inside(h, RIM)).collect(), line: w.line })
}

/// The closed polygon `points` cut to the rectangle, one side of it after the other (Sutherland–Hodgman).
fn polygon_inside(mut points: Vec<Vec2>, lo: Vec2, hi: Vec2) -> Vec<Vec2> {
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    // How far a point is inside each side.
    let sides: [&dyn Fn(Vec2) -> f64; 4] = [&|p| p.x - lo.x, &|p| hi.x - p.x, &|p| p.y - lo.y, &|p| hi.y - p.y];
    for depth in sides {
        let next = points.iter().cycle().skip(1);
        let mut kept = Vec::with_capacity(points.len());
        for (a, b) in points.iter().zip(next) {
            let (da, db) = (depth(*a), depth(*b));
            if da >= 0.0 {
                kept.push(*a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                kept.push(*a + (*b - *a) * (da / (da - db)));
            }
        }
        points = kept;
    }
    points
}
