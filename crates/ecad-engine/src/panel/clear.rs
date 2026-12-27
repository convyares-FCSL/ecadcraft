//! What a panel layout page leaves out so that it can be read on paper: no line of the layout runs through a text, and a
//! cropped view shows nothing past its window. Nothing moves; lines are cut where they would cross. What a device covers is
//! not cut: the device has a blank area ([`super::draw`]).

use std::collections::BTreeMap;

use ecad_canvas::doc::{Corner, EntityKind, HAlign, Outline, VAlign, Wipeout};
use ecad_canvas::geom::{Arc, Polyline, Vec2};
use ecad_electrical::cables::layout::clip_outside;
use ecad_electrical::panel::labels::{Box2, apart, around, round_all};
use ecad_electrical::panel::patch::Front;
use ecad_electrical::wires::label_grid::{Grid, grown};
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

    /// Its corners on the page, in turn.
    fn corners(&self) -> [Pt; 4] {
        [self.lo, Pt::new(self.hi.x, self.lo.y), self.hi, Pt::new(self.lo.x, self.hi.y)].map(|p| self.on_page(p))
    }

    /// The upright box round it.
    pub(super) fn around(&self) -> (Pt, Pt) {
        around(&self.corners())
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
    let mut out = Vec::new();
    add_pieces(part, &mut out);
    out
}

/// [`pieces`], put in `out`.
pub(super) fn add_pieces(part: &PanelPart, out: &mut Vec<(Pt, Pt)>) {
    if let EntityKind::Line(l) = &part.kind {
        out.push((Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y)));
        return;
    }
    let points = path_of(part).or_else(|| {
        let (c, radius, start, end) = round(part)?;
        let mut points = Vec::new();
        Arc { center: Vec2::new(c.x, c.y), radius, start, end }.tessellate(CURVE, &mut points);
        Some(points.into_iter().map(|p| Pt::new(p.x, p.y)).collect())
    });
    out.extend(points.unwrap_or_default().windows(2).map(|w| (w[0], w[1])));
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
    // Most of a page: the lines of the pictures.
    if let EntityKind::Line(l) = &part.kind {
        return Some(around(&[Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y)]));
    }
    if let Some(points) = path_of(part) {
        return Some(around(&points));
    }
    let (c, r, ..) = round(part)?;
    Some((Pt::new(c.x - r, c.y - r), Pt::new(c.x + r, c.y + r)))
}

/// What is seen of a device by itself.
pub(super) struct Seen {
    /// How many parts it is drawn with.
    parts: usize,
    pub(super) front: Front,
    /// The box round its lines and texts.
    pub(super) around: Option<Box2>,
}

impl Seen {
    /// What `parts`, those of one device, show.
    pub(super) fn on(parts: &[PanelPart], draw: &DrawStyles) -> Seen {
        let mut front = Front::default();
        for p in parts {
            match &p.kind {
                EntityKind::Wipeout(_) => front.outline.extend(rims(p)),
                EntityKind::Text(_) => front.taken.extend(box_of(p, draw)),
                _ => add_pieces(p, &mut front.lines),
            }
        }
        Seen { parts: parts.len(), around: round_all(parts.iter().filter_map(|p| box_of(p, draw))), front }
    }

    /// Whether one of its lines may enter the box `b`.
    fn enters(&self, b: Box2) -> bool {
        // Its curves are read as straight pieces.
        let b = grown(&b, 2.0 * CURVE);
        self.front.lines.iter().any(|(p, q)| !apart(around(&[*p, *q]), b))
    }
}

/// Where `devices` are in `parts`, a page's in drawing order: they follow each other from the first part of a device on. A device's
/// tag beside its hole, on the other side of a wall, is written after them and is not among them.
fn devices_in(parts: &[PanelPart], devices: &[Seen]) -> std::ops::Range<usize> {
    let first = parts.iter().position(|p| matches!(p.of, PanelObject::Footprint(_))).unwrap_or(parts.len());
    first..(first + devices.iter().map(|d| d.parts).sum::<usize>()).min(parts.len())
}

/// The parts of `parts`, a page's in drawing order, among which its texts are. `devices` as in [`runs`]: a device has a text on it
/// only on a cropped view.
pub(super) fn lettered<'a>(parts: &'a [PanelPart], devices: &[Seen]) -> impl Iterator<Item = &'a PanelPart> + use<'a> {
    let skip = if devices.is_empty() { 0..0 } else { devices_in(parts, devices) };
    parts.get(..skip.start).unwrap_or(&[]).iter().chain(parts.get(skip.end..).unwrap_or(&[]))
}

/// The parts of one object, which follow each other.
struct Run<'a> {
    /// Where the first one is.
    first: usize,
    parts: &'a [PanelPart],
    /// The box round their lines and texts.
    around: Option<Box2>,
    /// What is seen of a device, where that was read.
    seen: Option<&'a Seen>,
}

/// The parts of `parts`, a page's in drawing order, object by object. `devices` is what is seen of each device, in the same order; with
/// none, they are read as the others are.
fn runs<'a>(parts: &'a [PanelPart], devices: &'a [Seen], draw: &DrawStyles) -> Vec<Run<'a>> {
    let others = |from: usize, to: usize| {
        let mut first = from;
        let runs = parts.get(from..to).unwrap_or(&[]).chunk_by(|a, b| a.of == b.of);
        let read = runs.map(move |run| {
            let at = first;
            first += run.len();
            Run { first: at, parts: run, around: round_all(run.iter().filter_map(|p| box_of(p, draw))), seen: None }
        });
        read.collect::<Vec<_>>()
    };
    if devices.is_empty() {
        return others(0, parts.len());
    }
    let within = devices_in(parts, devices);
    let mut out = others(0, within.start);
    let mut first = within.start;
    for d in devices {
        out.push(Run { first, parts: parts.get(first..first + d.parts).unwrap_or(&[]), around: d.around, seen: Some(d) });
        first += d.parts;
    }
    out.extend(others(within.end, parts.len()));
    out
}

/// What is left of each of `parts` that enters one of `areas`, by its place, in order; an area comes with the only object it cuts,
/// or `None` for all of them.
fn cuts(parts: &[PanelPart], areas: &[(Area, Option<PanelObject>)], devices: &[Seen], draw: &DrawStyles) -> Vec<(usize, Vec<PanelPart>)> {
    let mut near = Grid::default();
    for (area, of) in areas {
        let b = area.around();
        near.insert(b, (*area, b, *of));
    }
    let mut cut: Vec<(usize, Vec<PanelPart>)> = Vec::new();
    // What the parts of one object may enter is looked up once for them all.
    for Run { first, parts: run, around, seen } in runs(parts, devices, draw) {
        let (Some(of), Some(around)) = (run.first().map(|p| p.of), around) else { continue };
        let enters = |b: Box2| !apart(b, around) && seen.is_none_or(|s| s.enters(b));
        let here: Vec<_> = near.near(&around).into_iter().filter(|a| a.2.is_none_or(|o| o == of) && enters(a.1)).collect();
        if here.is_empty() {
            continue;
        }
        for (i, part) in run.iter().enumerate() {
            // A filled shape stays whole: a patch on it clears the text ([`patch_fills`]).
            let Some(e) = extent(part).filter(|_| part.kind.fill().is_none()) else { continue };
            let mut left: Option<Vec<PanelPart>> = None;
            for (area, ..) in here.iter().filter(|a| !apart(a.1, e)) {
                left = match left {
                    None => area.cut(part),
                    Some(v) => Some(v.into_iter().flat_map(|p| area.cut(&p).unwrap_or_else(|| vec![p])).collect()),
                };
            }
            cut.extend(left.map(|v| (first + i, v)));
        }
    }
    cut
}

/// The parts of a page, with what is left of those that are cut: most are whole, and none of those is moved.
#[derive(Default)]
pub(crate) struct Drawn {
    parts: Vec<PanelPart>,
    cut: Vec<(usize, Vec<PanelPart>)>,
}

impl Drawn {
    /// Its parts, in drawing order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &PanelPart> {
        let ends = self.cut.iter().map(|c| c.0).chain([self.parts.len()]);
        let starts = std::iter::once(0).chain(self.cut.iter().map(|c| c.0 + 1));
        let left = self.cut.iter().map(|c| c.1.as_slice()).chain([[].as_slice()]);
        starts.zip(ends).zip(left).flat_map(|((a, b), left)| self.parts.get(a..b).unwrap_or(&[]).iter().chain(left))
    }

    pub(super) fn into_parts(self) -> Vec<PanelPart> {
        if self.cut.is_empty() { self.parts } else { self.iter().cloned().collect() }
    }
}

/// Keeps the hatch of the trunking runs in `edges` off their own texts by half a text's height, or by a run's edge, the page units
/// from the text to the run's edges, where that is less: the outline stays whole.
pub(super) fn hatch_off(parts: &mut Vec<PanelPart>, edges: &BTreeMap<PanelObject, f64>, draw: &DrawStyles) {
    let ground = |p: &PanelPart| {
        let EntityKind::Text(t) = &p.kind else { return None };
        let edge = edges.get(&p.of)?;
        let a = Area::of_text(p, draw)?;
        let along = 0.5 * t.height;
        let across = along.min(edge - 1e-6) - ROOM * t.height;
        let area = Area { lo: Pt::new(a.lo.x - along, a.lo.y - across.max(0.0)), hi: Pt::new(a.hi.x + along, a.hi.y + across.max(0.0)), ..a };
        Some((area, Some(p.of)))
    };
    let areas: Vec<(Area, Option<PanelObject>)> = parts.iter().filter_map(ground).collect();
    if areas.is_empty() {
        return;
    }
    // The runs are drawn before the first device.
    let runs = parts.iter().position(|p| matches!(p.of, PanelObject::Footprint(_))).unwrap_or(parts.len());
    let under = parts.get(..runs).unwrap_or(&[]).to_vec();
    let cut = cuts(&under, &areas, &[], draw);
    if !cut.is_empty() {
        parts.splice(..runs, Drawn { parts: under, cut }.into_parts());
    }
}

/// Puts a blank patch on each fill of `parts` where a text stands over it, so that the text is read on the ground whatever the fill is.
/// It comes right after the fill, so it hides nothing else. `devices` as in [`off_texts`].
pub(super) fn patch_fills(parts: &mut Vec<PanelPart>, devices: &[Seen], draw: &DrawStyles) {
    if !parts.iter().any(|p| p.kind.fill().is_some()) {
        return;
    }
    let mut texts: Grid<(Area, Box2)> = Grid::default();
    for area in lettered(parts, devices).filter_map(|p| Area::of_text(p, draw)) {
        texts.insert(area.around(), (area, area.around()));
    }
    let mut out = Vec::with_capacity(parts.len());
    for part in parts.drain(..) {
        let filled = part.kind.fill().and_then(|_| extent(&part));
        let patches: Vec<PanelPart> = filled.map_or_else(Vec::new, |b| {
            let over = texts.near(&b).into_iter().filter(|(_, t)| !apart(*t, b));
            let patch = |(area, _): &(Area, Box2)| Wipeout { line: false, ..Wipeout::new(area.corners().map(|p| Vec2::new(p.x, p.y)).to_vec()) };
            over.map(|t| PanelPart { kind: EntityKind::Wipeout(patch(t)), ..part.clone() }).collect()
        });
        out.push(part);
        out.extend(patches);
    }
    *parts = out;
}

/// `parts` with no line running through a text.
pub(super) fn off_texts(parts: Vec<PanelPart>, devices: &[Seen], draw: &DrawStyles) -> Drawn {
    let texts: Vec<(Area, Option<PanelObject>)> = lettered(&parts, devices).filter_map(|p| Some((Area::of_text(p, draw)?, None))).collect();
    let cut = cuts(&parts, &texts, devices, draw);
    Drawn { parts, cut }
}

/// Whether the text `part` stands clear of every one of `devices`.
pub(super) fn off_devices(part: &PanelPart, devices: &Grid<Box2>, draw: &DrawStyles) -> bool {
    Area::of_text(part, draw).is_none_or(|area| {
        let own = area.around();
        !devices.any_near(&own, |d| !apart(own, *d))
    })
}

/// The lines and texts of a page, each object's found by where it is.
pub(super) struct Shown(Grid<std::ops::Range<usize>>);

impl Shown {
    pub(super) fn new(parts: &[PanelPart], devices: &[Seen], draw: &DrawStyles) -> Shown {
        let mut shown = Shown(Grid::default());
        shown.add(runs(parts, devices, draw), 0);
        shown
    }

    /// Those the page has from the one at `from` on, by themselves in `more`.
    pub(super) fn more(&mut self, more: &[PanelPart], from: usize, draw: &DrawStyles) {
        self.add(runs(more, &[], draw), from);
    }

    fn add(&mut self, runs: Vec<Run<'_>>, from: usize) {
        for run in runs {
            if let Some(b) = run.around {
                self.0.insert(b, from + run.first..from + run.first + run.parts.len());
            }
        }
    }

    /// Whether the text `part` stands clear of every line and text of `parts`, the page these are of.
    pub(super) fn clear_of(&self, part: &PanelPart, parts: &[PanelPart], draw: &DrawStyles) -> bool {
        let Some(area) = Area::of_text(part, draw) else { return true };
        let own = area.around();
        let meets = |p: &PanelPart| box_of(p, draw).is_some_and(|b| !apart(own, b)) && (p.text.is_some() || area.cut(p).is_some());
        !self.0.any_near(&own, |run| parts.get(run.clone()).unwrap_or(&[]).iter().any(meets))
    }
}

/// `part` cut to the page rectangle `lo`–`hi`: a line, curve or blank area to its parts inside, a text kept when its anchor is
/// inside; nothing when none of it is.
pub(super) fn clipped(part: PanelPart, lo: Pt, hi: Pt) -> Vec<PanelPart> {
    let inside = |p: &Pt| p.x >= lo.x - TOL && p.x <= hi.x + TOL && p.y >= lo.y - TOL && p.y <= hi.y + TOL;
    let within = |b: (Pt, Pt)| inside(&b.0) && inside(&b.1);
    let like = |kind: EntityKind| PanelPart { kind, ..part.clone() };
    if let Some(fill) = part.kind.fill() {
        if extent(&part).is_some_and(within) {
            return vec![part];
        }
        let left = polygon_inside(part.kind.fill_outline(CURVE), Vec2::new(lo.x, lo.y), Vec2::new(hi.x, hi.y));
        if ecad_canvas::geom::shoelace(&left).abs() <= TOL {
            return Vec::new();
        }
        let vertices = left.iter().map(|p| Pt::new(p.x, p.y)).collect();
        let mut kind = kind_for_primitive(&Primitive::Polyline { vertices, closed: true, bulges: ecad_model::Bulges::STRAIGHT });
        kind.set_fill(Some(fill));
        return vec![like(kind)];
    }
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
