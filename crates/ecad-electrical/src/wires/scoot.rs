//! Scoot: sliding what stands on wires along them, without changing a connection.
//!
//! # Semantics
//! - What slides: symbols (a device's, a terminal's, a continuation arrow's) and cables' marks, several together. A wire's
//!   number slides by [`super::labels::WireLabel::slid`].
//! - All the wires on it run one way, level or upright. It slides that way only; its wires grow and shrink
//!   ([`super::grab::slide`]) and keep their ends, corners and junctions.
//! - It stops before a corner or a junction of any of its wires, before the next symbol, connection point or cable's mark
//!   on them, and before a symbol beside them it would lie on. It also stops before a junction on its wire would be nearer
//!   to the wire's other end: that end is the one it is wired to ([`ecad_model::connectivity::wire_order`]). Where it would come to rest on a wire that is not its own
//!   it stays on the near side of that wire.
//!
//! # Cost
//! In proportion to the wires on what slides and the symbols and lines of the page, each read once.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::sheet::unit_scale;
use ecad_model::{
    ConnectionPointId, Document, Form, Item, ItemKind, Op, PageId, Placement, Primitive, Pt, Representation, RepresentationId, Route, RouteEnd,
    RouteId, Subject, SymbolInstance,
};

use super::grab::{self, Carried, TEE_SPACE};
use super::routes::RouteEdits;
use crate::CmdError;
use crate::symbols::graphics::POINT_GRID_MM;

/// Within this distance two places are one.
const EPS: f64 = 1e-6;

/// What ends a slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Stop {
    /// A corner of a wire.
    Corner,
    /// A place another wire joins.
    Junction,
    /// A symbol, or a connection point.
    Symbol,
    /// A cable's mark.
    CableMark,
    /// The open end of a line.
    End,
    /// A wire it would lie on.
    Wire,
    /// Further on, a junction would be nearer to the other end of its wire, and be wired to that one.
    WireOrder,
}

impl Stop {
    /// Where it stops, in words.
    pub fn words(self) -> &'static str {
        match self {
            Stop::Corner => "Stops before the corner",
            Stop::Junction => "Stops before the junction",
            Stop::Symbol => "Stops before the next symbol",
            Stop::CableMark => "Stops before the cable's mark",
            Stop::End => "Stops before the end of the line",
            Stop::WireOrder => "Stops here: further on, the order of the wires would change",
            Stop::Wire => "Stops before the wire across it",
        }
    }
}

/// A box on the page, as its span along the way of sliding and its span across.
#[derive(Debug, Clone, Copy)]
struct Span {
    along: (f64, f64),
    across: (f64, f64),
}

/// How far something can slide, and what ends it on either side.
#[derive(Debug, Clone)]
pub struct Reach {
    /// It slides sideways, else up and down.
    pub level: bool,
    /// How far to the left or down (0 or more), and what stops it there; none when nothing does.
    pub back: Option<(f64, Stop)>,
    /// The same to the right or up.
    pub ahead: Option<(f64, Stop)>,
    /// The distances at which it would lie on a wire not its own.
    shut: Vec<(f64, f64)>,
    /// What slides, along the way and across.
    extent: Span,
    grid: f64,
}

impl Reach {
    /// How far it goes for `want`, on the grid, and what stopped it short.
    pub fn go(&self, want: f64) -> (f64, Option<Stop>) {
        let floor = |v: f64| ((v + EPS) / self.grid).floor() * self.grid;
        let mut by = (want / self.grid).round() * self.grid;
        let mut stop = None;
        let limit = if by < 0.0 { self.back } else { self.ahead };
        if let Some((most, why)) = limit
            && by.abs() > most + EPS
        {
            by = floor(most.max(0.0)).copysign(by);
            stop = Some(why);
        }
        // Each step takes it to the near side of one wire, so there are no more steps than wires.
        for _ in 0..self.shut.len() {
            let Some((lo, hi)) = self.shut.iter().find(|(lo, hi)| by > lo + EPS && by < hi - EPS) else { break };
            by = if by > 0.0 { floor(lo.max(0.0)) } else { -floor((-hi).max(0.0)) };
            stop = Some(Stop::Wire);
        }
        // Adding 0 makes a -0 a 0.
        (by + 0.0, stop)
    }

    /// The middle of what slides.
    pub fn middle(&self) -> Pt {
        let Span { along: (a, b), across: (c, d) } = self.extent;
        let (x, y) = ((a + b) / 2.0, (c + d) / 2.0);
        if self.level { Pt::new(x, y) } else { Pt::new(y, x) }
    }

    /// `by` as a move on the page.
    pub fn step(&self, by: f64) -> Pt {
        if self.level { Pt::new(by, 0.0) } else { Pt::new(0.0, by) }
    }

    /// How far a move from `from` to `to` is along the way.
    pub fn along(&self, from: Pt, to: Pt) -> f64 {
        if self.level { to.x - from.x } else { to.y - from.y }
    }

    /// The bars that show where it stops on each side: across the way, at the furthest its edge comes.
    pub fn bars(&self) -> Vec<(Pt, Pt)> {
        let at = |v: f64| {
            let (a, b) = self.extent.across;
            if self.level { (Pt::new(v, a), Pt::new(v, b)) } else { (Pt::new(a, v), Pt::new(b, v)) }
        };
        let (lo, hi) = self.extent.along;
        let back = self.back.map(|_| at(lo + self.go(f64::MIN / 4.0).0));
        let ahead = self.ahead.map(|_| at(hi + self.go(f64::MAX / 4.0).0));
        back.into_iter().chain(ahead).collect()
    }
}

/// Something that slides, as it is named to a person.
fn name(doc: &Document, r: &Representation) -> String {
    match r.subject {
        Subject::Device(c) => crate::devices::tags::tag_words(doc, c),
        Subject::Cable(k) => crate::references::cables::cable_words(doc, k),
        _ => "The arrow".to_string(),
    }
}

/// Whether `r` is something that can stand on wires: a symbol, or a cable's mark.
pub fn stands_on_wires(r: &Representation) -> bool {
    !matches!(r.subject, Subject::Route(_) | Subject::Wire(_)) && !matches!(r.form, Form::Footprint(_))
}

fn on_axis(level: bool, p: Pt) -> (f64, f64) {
    if level { (p.x, p.y) } else { (p.y, p.x) }
}

fn span(level: bool, a: Pt, b: Pt) -> Span {
    let ((a, c), (b, d)) = (on_axis(level, a), on_axis(level, b));
    Span { along: (a.min(b), a.max(b)), across: (c.min(d), c.max(d)) }
}

/// A straight a sliding thing is on: its line, the leg of it, and the place on that leg.
struct On {
    route: RouteId,
    leg: usize,
    at: Pt,
    /// The end of the line that slides, when it is one.
    end: Option<usize>,
}

/// The line drawn by a cable's mark.
fn mark_line(doc: &Document, r: &Representation) -> Option<(Pt, Pt)> {
    r.form.slash()?;
    r.items.iter().find_map(|i| match doc.items().get(i).map(|x| &x.kind) {
        Some(ItemKind::Primitive(Primitive::Line { a, b })) => Some((*a, *b)),
        _ => None,
    })
}

/// Where the straight from `a` to `b` meets the line from `c` to `d`, along the way.
fn meets(level: bool, a: Pt, b: Pt, c: Pt, d: Pt) -> Option<f64> {
    let s = span(level, a, b);
    let ((x0, y0), (x1, y1)) = (on_axis(level, c), on_axis(level, d));
    let y = s.across.0;
    if (y0 - y) * (y1 - y) > 0.0 || (y1 - y0).abs() < EPS {
        return None;
    }
    let x = x0 + (x1 - x0) * (y - y0) / (y1 - y0);
    (x >= s.along.0 - EPS && x <= s.along.1 + EPS).then_some(x)
}

/// The straights `moving` stands on.
fn straights(doc: &Document, page: PageId, moving: &BTreeSet<RepresentationId>, paths: &mut BTreeMap<RouteId, Vec<Pt>>, tol: f64) -> Vec<On> {
    let mut out = Vec::new();
    let mut path = |r: RouteId| -> Option<Vec<Pt>> {
        let route = doc.routes().get(&r).filter(|x| x.page == page)?;
        Some(paths.entry(r).or_insert_with(|| grab::simple(&route.points)).clone())
    };
    for id in moving {
        let Some(r) = doc.representations().get(id) else { continue };
        for (t, at) in ecad_model::connectivity::derive::shown_by(doc, r) {
            for x in doc.routes_at(t) {
                let (Some(p), Some(route)) = (path(x), doc.routes().get(&x)) else { continue };
                for (end, e) in route.ends.iter().enumerate() {
                    let here = if end == 0 { p.first() } else { p.last() };
                    if e.point() == Some(t) && p.len() > 1 && here.is_some_and(|q| q.near(at, tol)) {
                        out.push(On { route: x, leg: if end == 0 { 0 } else { p.len() - 2 }, at, end: Some(end) });
                    }
                }
            }
        }
        if let Some((a, b)) = mark_line(doc, r) {
            for m in crate::cables::slash::crossings(doc, page, a, b, tol).members {
                let Some(p) = path(m.route) else { continue };
                let on = |w: &[Pt]| super::placing::on_segment(m.at, w[0], w[1]).1;
                let leg = (0..p.len().saturating_sub(1)).min_by(|i, j| on(&p[*i..=*i + 1]).total_cmp(&on(&p[*j..=*j + 1])));
                if let Some(leg) = leg {
                    out.push(On { route: m.route, leg, at: m.at, end: None });
                }
            }
        }
    }
    out
}

/// How far `moving` can slide together along the wires of `page` it stands on.
///
/// # Errors
/// It stands on no wire, its wires run different ways, or a symbol of it is locked in place.
pub fn reach(doc: &Document, page: PageId, moving: &BTreeSet<RepresentationId>, tol: f64) -> Result<Reach, CmdError> {
    let reps: Vec<(RepresentationId, &Representation)> =
        moving.iter().filter_map(|id| Some((*id, doc.representations().get(id).filter(|r| r.page == page && stands_on_wires(r))?))).collect();
    let Some((_, first)) = reps.first() else { return Err(CmdError::NotFound(ecad_model::Noun::Symbol)) };
    let locked: BTreeSet<RepresentationId> = reps.iter().filter(|(_, r)| r.locked).map(|(id, _)| *id).collect();
    if !locked.is_empty() {
        return Err(CmdError::refused(crate::symbols::lock::stayed(doc, &locked, true)));
    }
    let who = if reps.len() == 1 { name(doc, first) } else { "What is selected".to_string() };
    let mut paths = BTreeMap::new();
    let on = straights(doc, page, moving, &mut paths, tol);
    let leg = |x: &On| paths.get(&x.route).and_then(|p| Some((*p.get(x.leg)?, *p.get(x.leg + 1)?)));
    let ways: Vec<(bool, bool)> = on.iter().filter_map(leg).map(|(a, b): (Pt, Pt)| ((a.y - b.y).abs() < EPS, (a.x - b.x).abs() < EPS)).collect();
    if ways.is_empty() {
        return Err(CmdError::refused(format!("{who} stands on no wire to slide along. Move or Grab takes it anywhere.")));
    }
    let level = ways.iter().all(|w| w.0);
    if !level && !ways.iter().all(|w| w.1) {
        return Err(CmdError::refused(format!(
            "{who} has wires that leave it both up and sideways, so it cannot slide. Grab moves it with its wires."
        )));
    }
    let k = unit_scale(doc.settings().length_unit);
    let gap = TEE_SPACE * k;
    let mut limits: [Option<(f64, Stop)>; 2] = [None, None];
    let mut limit = |ahead: bool, far: f64, why: Stop| {
        if let Some(l) = limits.get_mut(usize::from(ahead))
            && l.is_none_or(|(d, _)| far < d)
        {
            *l = Some((far.max(0.0), why));
        }
    };
    let slides = |t: ConnectionPointId| on.iter().any(|x| x.end.is_some_and(|e| ends_on(doc, x.route, e) == Some(t)));
    let marks: Vec<(Pt, Pt)> = doc.representations_on(page).filter(|(id, _)| !moving.contains(id)).filter_map(|(_, r)| mark_line(doc, r)).collect();
    // Along the wires.
    for x in &on {
        let (Some((a, b)), Some(route), Some(path)) = (leg(x), doc.routes().get(&x.route), paths.get(&x.route)) else { continue };
        let here = on_axis(level, x.at).0;
        let mut there: Vec<(f64, Stop)> = Vec::new();
        for (p, i, end) in [(a, x.leg, 0), (b, x.leg + 1, 1)] {
            if x.end == Some(end) && (i == 0 || i + 1 == path.len()) {
                continue;
            }
            let at = on_axis(level, p).0;
            if i > 0 && i + 1 < path.len() {
                there.push((at, Stop::Corner));
                continue;
            }
            match route.ends.get(end) {
                Some(RouteEnd::Point(t)) if slides(*t) => {}
                Some(RouteEnd::Point(_)) => there.push((at, Stop::Symbol)),
                Some(RouteEnd::On { .. }) => there.push((at, Stop::Junction)),
                _ => there.push((at, Stop::End)),
            }
        }
        for t in doc.tees_of(x.route).filter_map(|t| doc.routes().get(&t)) {
            for e in &t.ends {
                if let RouteEnd::On { route: r, at } = e
                    && *r == x.route
                    && super::placing::on_segment(*at, a, b).1 < tol.max(EPS)
                {
                    there.push((on_axis(level, *at).0, Stop::Junction));
                }
            }
        }
        there.extend(marks.iter().filter_map(|(c, d)| meets(level, a, b, *c, *d)).map(|v| (v, Stop::CableMark)));
        // The side of its point the wire is on: what stands at the point itself is there too.
        let wire_ahead = x.end.map(|e| on_axis(level, if e == 0 { b } else { a }).0 > here);
        for (at, why) in there {
            let d = at - here;
            let ahead = if d.abs() < EPS { wire_ahead.unwrap_or(d > 0.0) } else { d > 0.0 };
            limit(ahead, d.abs() - gap, why);
        }
    }
    for r in on.iter().map(|x| x.route).collect::<BTreeSet<_>>() {
        for v in turns(doc, r, &on, &paths, level) {
            limit(v > 0.0, v.abs() - 10.0 * EPS, Stop::WireOrder);
        }
    }
    // Beside the wires: the other symbols of the page.
    let body = |r: &Representation| {
        let placed = crate::devices::tags::rep_definition(doc, r).and_then(|(def, pl)| crate::devices::texts::placed_box(def, &pl));
        placed.or_else(|| mark_line(doc, r)).map(|(a, b)| span(level, a, b))
    };
    let mine: Vec<Span> = reps.iter().filter_map(|(_, r)| body(r)).collect();
    let across = |a: &Span, b: &Span| a.across.0 < b.across.1 - EPS && b.across.0 < a.across.1 - EPS;
    for (_, r) in doc.representations_on(page).filter(|(id, r)| !moving.contains(id) && stands_on_wires(r) && r.form.slash().is_none()) {
        let Some(other) = body(r) else { continue };
        for m in mine.iter().filter(|m| across(m, &other)) {
            if other.along.0 >= m.along.1 - EPS {
                limit(true, other.along.0 - m.along.1 - gap, Stop::Symbol);
            } else if other.along.1 <= m.along.0 + EPS {
                limit(false, m.along.0 - other.along.1 - gap, Stop::Symbol);
            }
        }
    }
    // Wires of others it would lie on.
    let own: BTreeSet<RouteId> = on.iter().map(|x| x.route).collect();
    let mut shut = Vec::new();
    for route in doc.routes_on(page).filter(|r| !own.contains(r)).filter_map(|r| doc.routes().get(&r)) {
        for w in route.points.windows(2) {
            let run = span(level, w[0], w[1]);
            for m in &mine {
                let (lo, hi) = (run.along.0 - m.along.1, run.along.1 - m.along.0);
                let inside = m.across.0 < run.across.1 - EPS && run.across.0 < m.across.1 - EPS;
                // One it lies on already is no reason to stay.
                if inside && !(lo < EPS && hi > -EPS) {
                    shut.push((lo - EPS, hi + EPS));
                }
            }
        }
    }
    let first = on_axis(level, on.first().map_or_else(Pt::default, |x| x.at));
    let mut extent = Span { along: (first.0, first.0), across: (first.1 - gap, first.1 + gap) };
    for m in &mine {
        extent.along = (extent.along.0.min(m.along.0), extent.along.1.max(m.along.1));
        extent.across = (extent.across.0.min(m.across.0), extent.across.1.max(m.across.1));
    }
    let [back, ahead] = limits;
    Ok(Reach { level, back, ahead, shut, extent, grid: POINT_GRID_MM * k })
}

/// The distances, back and ahead, at which a junction on line `r` comes to be nearer to the line's other end: a line
/// between two points has what lands on it wired to the nearer one, halfway to the one that is read first.
fn turns(doc: &Document, r: RouteId, on: &[On], paths: &BTreeMap<RouteId, Vec<Pt>>, level: bool) -> Vec<f64> {
    let (Some(route), Some(path)) = (doc.routes().get(&r), paths.get(&r)) else { return Vec::new() };
    let ([a, .., b], true) = (path.as_slice(), route.ends.iter().all(|e| e.point().is_some())) else { return Vec::new() };
    // How much further a junction is from the first end than from the last, for each millimetre slid ahead.
    let grows: f64 = on
        .iter()
        .filter(|x| x.route == r)
        .filter_map(|x| {
            let (p, q) = (path.get(x.leg)?, path.get(x.leg + 1)?);
            let way = (on_axis(level, *q).0 - on_axis(level, *p).0).signum();
            x.end.map(|_| -way)
        })
        .sum();
    if grows.abs() < EPS {
        return Vec::new();
    }
    let len = grab::length(path);
    let last_reads_first = b.y > a.y + EPS || ((a.y - b.y).abs() < EPS && b.x < a.x);
    let lands = doc.tees_of(r).filter_map(|t| doc.routes().get(&t)).flat_map(|t| &t.ends);
    lands
        .filter_map(|e| match e {
            RouteEnd::On { route, at } if *route == r => Some(2.0 * grab::along(path, *at) - len),
            _ => None,
        })
        .map(|further| {
            if further.abs() > EPS {
                return -further / grows;
            }
            // Halfway now: only the way that takes it off the end it counts to is a turn.
            let off = if last_reads_first { -grows } else { grows };
            off.signum() * 5.0 * EPS
        })
        .collect()
}

fn ends_on(doc: &Document, r: RouteId, end: usize) -> Option<ConnectionPointId> {
    doc.routes().get(&r)?.ends.get(end)?.point()
}

/// The lines of `page` that change when `moving` slides by `by`, as they are afterwards.
pub fn lines(doc: &Document, page: PageId, moving: &BTreeSet<RepresentationId>, by: Pt) -> BTreeMap<RouteId, Route> {
    let mut carried = Carried::default();
    for id in moving {
        let Some(r) = doc.representations().get(id) else { continue };
        carried.symbols.insert(*id, by);
        carried.points.extend(ecad_model::connectivity::derive::shown_by(doc, r).into_iter().map(|(t, _)| (t, by)));
    }
    grab::slide(doc, page, &carried)
}

/// The edit that slides `moving` by `by`.
pub fn ops(doc: &Document, page: PageId, moving: &BTreeSet<RepresentationId>, by: Pt) -> Vec<Op> {
    let mut ops = Vec::new();
    for id in moving {
        let Some(r) = doc.representations().get(id) else { continue };
        for (i, item) in r.items.iter().filter_map(|i| Some((*i, doc.items().get(i)?))) {
            let kind = match &item.kind {
                ItemKind::Primitive(p) => ItemKind::Primitive(crate::symbols::commands::shifted(p, Pt::new(-by.x, -by.y))),
                ItemKind::Symbol(s) => {
                    let o = s.placement.origin;
                    let placement = Placement { origin: Pt::new(o.x + by.x, o.y + by.y), ..s.placement };
                    ItemKind::Symbol(SymbolInstance { placement, ..s.clone() })
                }
            };
            ops.push(Op::ModifyItem { id: i, before: item.clone(), after: Item { kind, ..item.clone() } });
        }
        // A symbol's points go with its placement; those of a drawn box are places on the page.
        if !matches!(r.form, Form::Symbol) && !r.connection_points.is_empty() {
            let points = r.connection_points.iter().map(|(t, p)| (*t, Pt::new(p.x + by.x, p.y + by.y))).collect();
            ops.push(Op::ModifyRepresentation { id: *id, before: r.clone(), after: Representation { connection_points: points, ..r.clone() } });
        }
    }
    let mut edits = RouteEdits::new(doc);
    for (r, after) in lines(doc, page, moving, by) {
        if let Some(route) = edits.get(r) {
            *route = after;
        }
    }
    ops.extend(edits.ops());
    ops
}
