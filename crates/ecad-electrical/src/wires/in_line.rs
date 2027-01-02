//! Where symbols stand on lines, and the lines cut for them.
//!
//! # Semantics
//! - A symbol stands on a line where a connection point of it lies on a straight piece of the line. Which way the symbol is
//!   from the point is read from the lead drawn to the point; without a lead, from the box round the symbol.
//! - A piece of the line that runs through the symbol from one point to another is taken out, so a contact on a line leaves two
//!   wires. A point with the line past it on the outside takes both parts of the line. So does the only point of a symbol.
//! - A symbol is wired in at every place it stands, or at none ([`Why`]).
//! - What lies on a line's end, corner or T alone is [`super::dropped`]'s.
//!
//! Excludes: which symbols and lines are looked at, and the edit ([`super::dropped`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::derive::shown_by;
use ecad_model::{
    ConnectionPointId, Definition, DeviceType, Document, ItemKind, PageId, Placement, Primitive, Pt, Representation, RouteEnd, RouteId, Subject,
};

use super::on_wire;
use super::placing::on_segment;

/// How close to a lead's direction a line has to run to run along it, as a cosine.
const ALONG: f64 = 0.99;

/// Why a symbol that stands on a line is not wired into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// The line is an earth wire, and the symbol is no terminal and no connector.
    Earth,
    /// The line enters the symbol at a connection point and leaves it, or ends in it, where there is none.
    NoPoint,
    /// Another line joins the line inside the symbol.
    JoinedInside,
    /// Two lines pass one connection point.
    Crossing,
    /// The line ends on a connection point there: whoever drew it chose that point.
    EndsThere,
}

impl Why {
    /// The reason, in words.
    pub fn words(self) -> &'static str {
        match self {
            Why::Earth => "Not wired in: a PE wire is cut only by a terminal or a connector",
            Why::NoPoint => "Not wired in: the wire has a connection point on one side of the symbol only",
            Why::JoinedInside => "Not wired in: another wire joins the wire inside the symbol",
            Why::Crossing => "Not wired in: two wires pass the same connection point",
            Why::EndsThere => "Not wired in: the wire ends on another connection point there",
        }
    }
}

/// A symbol as lines meet it.
#[derive(Debug, Clone, Default)]
pub struct Body {
    points: Vec<Pt>,
    /// For each point, the ways its leads run from it.
    leads: Vec<Vec<Pt>>,
    corners: Option<(Pt, Pt)>,
    /// Where it was put, when it is a symbol of a definition.
    stands: Option<Pt>,
    /// A terminal or a connector: it may stand in an earth wire.
    earths: bool,
    /// How near a place counts as on it ([`on_wire`]).
    near: f64,
}

impl Body {
    /// The symbol drawn with `graphics`, with its connection points at `points`, placed at `placement`. `earths`: it is a
    /// terminal or a connector.
    pub fn new<'a>(graphics: impl Iterator<Item = &'a Primitive>, points: &[Pt], placement: &Placement, earths: bool) -> Body {
        let mut leads = vec![Vec::new(); points.len()];
        let mut lead = |a: Pt, b: Pt| {
            for (p, out) in points.iter().zip(&mut leads) {
                let (from, to) = (placement.apply(a), placement.apply(b));
                if let Some(u) = way(from, to).filter(|_| p.near(a, 1e-3)) {
                    out.push(u);
                }
            }
        };
        let (mut lo, mut hi) = (Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
        let mut cover = |p: Pt| {
            let p = placement.apply(p);
            (lo, hi) = (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)));
        };
        points.iter().for_each(|p| cover(*p));
        for g in graphics {
            match g {
                Primitive::Line { a, b } => {
                    lead(*a, *b);
                    lead(*b, *a);
                    cover(*a);
                    cover(*b);
                }
                Primitive::Polyline { vertices, closed, .. } => {
                    vertices.iter().for_each(|p| cover(*p));
                    if let (false, [a, b, ..], [.., d, c]) = (*closed, vertices.as_slice(), vertices.as_slice()) {
                        lead(*a, *b);
                        lead(*c, *d);
                    }
                }
                Primitive::Circle { center, radius } | Primitive::Arc { center, radius, .. } => {
                    for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                        cover(Pt::new(center.x + x * radius, center.y + y * radius));
                    }
                }
                _ => {}
            }
        }
        let corners = (lo.is_finite() && hi.is_finite()).then_some((lo, hi));
        Body {
            points: points.iter().map(|p| placement.apply(*p)).collect(),
            leads,
            corners,
            stands: None,
            earths,
            near: super::ON_WIRE_MM * placement.scale,
        }
    }

    /// Definition `def` placed at `placement`.
    pub fn of_definition(def: &Definition, placement: &Placement, earths: bool) -> Body {
        let points: Vec<Pt> = def.connection_points.iter().map(|p| p.at).collect();
        Body::new(def.graphics.iter().map(|g| &g.shape), &points, placement, earths)
    }

    /// The symbol `r` draws, with its connection points in the order of the body's; `None` when it is no device's.
    pub fn of(doc: &Document, r: &Representation) -> Option<(Body, Vec<ConnectionPointId>)> {
        let Subject::Device(c) = r.subject else { return None };
        let shown = shown_by(doc, r);
        if shown.is_empty() {
            return None;
        }
        let earths = doc.devices().get(&c).is_some_and(|d| stands_in_earth(&d.device_type));
        let at: Vec<Pt> = shown.iter().map(|(_, p)| *p).collect();
        let still = Placement { origin: Pt::default(), rotation: ecad_model::geometry::units::Radians(0.0), mirror: false, scale: 1.0 };
        let mut body = match crate::devices::tags::rep_definition(doc, r) {
            Some((def, placement)) => {
                let placed: Vec<Primitive> = def.graphics.iter().filter_map(|g| ecad_model::geometry::geom::placed(g, &placement)).collect();
                Body { stands: Some(placement.origin), ..Body::new(placed.iter(), &at, &still, earths) }
            }
            None => {
                let drawn = r.items.iter().filter_map(|i| match &doc.items().get(i)?.kind {
                    ItemKind::Primitive(p) => Some(p),
                    ItemKind::Symbol(_) => None,
                });
                Body::new(drawn, &at, &still, earths)
            }
        };
        body.near = on_wire(doc);
        Some((body, shown.into_iter().map(|(t, _)| t).collect()))
    }

    /// The symbol with every place in it taken to `to` of it.
    #[must_use]
    pub fn taken(&self, to: impl Fn(Pt) -> Pt) -> Body {
        let origin = to(Pt::default());
        let turned = |u: &Pt| way(origin, to(*u)).unwrap_or(*u);
        let corners = self.corners.map(|(a, b)| {
            let all = [a, Pt::new(b.x, a.y), b, Pt::new(a.x, b.y)].map(&to);
            all.iter().fold((all[0], all[0]), |(lo, hi), p| (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y))))
        });
        Body {
            points: self.points.iter().map(|p| to(*p)).collect(),
            leads: self.leads.iter().map(|l| l.iter().map(turned).collect()).collect(),
            corners,
            stands: self.stands.map(&to),
            earths: self.earths,
            near: self.near,
        }
    }

    /// Where it was put, when it is a symbol of a definition.
    pub fn stands(&self) -> Option<Pt> {
        self.stands
    }

    /// Where its connection points are.
    pub fn points(&self) -> &[Pt] {
        &self.points
    }

    /// The box round its shapes and its connection points, texts left out.
    pub(crate) fn corners(&self) -> Option<(Pt, Pt)> {
        self.corners
    }

    /// The way straight out of the symbol at point `i`, level or upright: against its lead, or without one out of the side of
    /// the box it is on. `None` when neither says.
    pub(crate) fn way_out(&self, i: usize) -> Option<Pt> {
        let square = |u: Pt| (u.x.abs() < 1e-6 || u.y.abs() < 1e-6).then(|| Pt::new(u.x.round(), u.y.round()));
        if let Some([first, rest @ ..]) = self.leads.get(i).map(Vec::as_slice)
            && rest.iter().all(|u| u.near(*first, 1e-6))
        {
            return square(Pt::new(-first.x, -first.y));
        }
        let (p, (lo, hi)) = (*self.points.get(i)?, self.corners?);
        let sides =
            [(p.x - lo.x, Pt::new(-1.0, 0.0)), (hi.x - p.x, Pt::new(1.0, 0.0)), (p.y - lo.y, Pt::new(0.0, -1.0)), (hi.y - p.y, Pt::new(0.0, 1.0))];
        let mut on = sides.into_iter().filter(|(d, _)| d.abs() <= self.near).map(|(_, u)| u);
        on.next().filter(|_| on.next().is_none())
    }

    /// Whether a line that leaves point `i` in direction `u` runs into the symbol.
    fn inside(&self, i: usize, u: Pt) -> bool {
        // All of a line is outside a symbol with one point: there is nothing it could bridge.
        if self.points.len() < 2 {
            return false;
        }
        match self.leads.get(i) {
            Some(l) if !l.is_empty() => l.iter().any(|v| u.x * v.x + u.y * v.y > ALONG),
            _ => self.points.get(i).zip(self.corners).is_some_and(|(p, (lo, hi))| {
                let q = Pt::new(p.x + u.x * self.near, p.y + u.y * self.near);
                let in_it = |v: f64, a: f64, b: f64| v > a + 1e-6 && v < b - 1e-6;
                in_it(q.x, lo.x, hi.x) && in_it(q.y, lo.y, hi.y)
            }),
        }
    }
}

/// Whether a device of this type may stand in an earth wire: a terminal strip or a connector.
pub fn stands_in_earth(t: &DeviceType) -> bool {
    matches!(t, DeviceType::TerminalStrip(_) | DeviceType::Connector(_))
}

/// The direction from `a` to `b`, one long.
fn way(a: Pt, b: Pt) -> Option<Pt> {
    let d = a.dist(b);
    (d.is_finite() && d > 1e-9).then(|| Pt::new((b.x - a.x) / d, (b.y - a.y) / d))
}

/// A line as symbols stand on it.
#[derive(Debug, Clone, Default)]
pub struct Line {
    pub points: Vec<Pt>,
    /// Where other lines join it.
    pub tees: Vec<Pt>,
    /// Whether each end is on a connection point: it was put there, so it stays there.
    pub landed: [bool; 2],
    /// How near a place counts as on it ([`on_wire`]).
    pub near: f64,
}

impl Line {
    /// Line `r` of `doc`.
    pub fn of(doc: &Document, r: RouteId) -> Option<Line> {
        let route = doc.routes().get(&r)?;
        let points = route.points.clone();
        let landed = route.ends.map(|e| e.point().is_some());
        let ends = doc.tees_of(r).filter_map(|t| doc.routes().get(&t)).flat_map(|t| t.ends);
        let tees = ends.filter_map(|e| if let RouteEnd::On { route, at } = e { (route == r).then_some(at) } else { None }).collect();
        Some(Line { points, tees, landed, near: on_wire(doc) })
    }
}

/// How much less than [`Line::near`] a point of a symbol is off a line that it is on: a symbol put clear of a line by [`on_wire`] is
/// not on it.
const BESIDE: f64 = 1e-6;

/// Most lines gone along, one joined to the next, to tell whether one with a free end is an earth wire.
const MAX_JOINED: usize = 16;

/// Whether the potential named `name` is an earth.
fn earth_potential(doc: &Document, name: &str) -> bool {
    doc.settings().wiring.potential(name).is_some_and(|p| p.kind == Some(ecad_model::connectivity::wiring::PotentialKind::Earth))
}

/// Whether line `r` is an earth wire: by its potential, or as it reaches a connection point for protective earth. One with a
/// free end is what the line it joins is.
pub fn is_earth(doc: &Document, r: RouteId) -> bool {
    earth_within(doc, r, MAX_JOINED)
}

/// Whether a line about to be drawn on `page` along `path`, given `potential`, is an earth wire.
pub fn will_be_earth(doc: &Document, page: PageId, path: &[Pt], potential: Option<&str>) -> bool {
    let joins = |p: &Pt| super::placing::route_at(doc, page, *p, on_wire(doc), None).is_some_and(|on| is_earth(doc, on.route));
    potential.is_some_and(|n| earth_potential(doc, n)) || path.first().into_iter().chain(path.last()).any(joins)
}

fn earth_within(doc: &Document, r: RouteId, most: usize) -> bool {
    if super::joining::line_potential(doc, r).is_some_and(|n| earth_potential(doc, &n)) {
        return true;
    }
    let is_pe = |t: &ConnectionPointId| doc.connection_points().get(t).is_some_and(|x| x.protective_earth);
    match super::joining::route_net(doc, r) {
        // Of a return joined to earth, each line is what its own wire carries.
        Some(net) if ecad_model::connectivity::earthing::is_earthed(doc, net) => false,
        Some(net) => net.connection_points.iter().any(is_pe),
        None => doc.routes().get(&r).is_some_and(|x| {
            let on = |host: RouteId| most > 0 && earth_within(doc, host, most - 1);
            x.ends.iter().any(|e| e.point().is_some_and(|t| is_pe(&t)) || e.route().is_some_and(on))
        }),
    }
}

/// What a line's cut at a symbol is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cut {
    /// Both parts end on this point, on piece `segment` of the line.
    At { point: usize, segment: usize },
    /// The piece between two points, in the line's direction, goes; both are on piece `segment` of the line.
    Between { points: [usize; 2], segment: usize },
}

impl Cut {
    /// The points of the symbol the line is wired to.
    pub fn points(self) -> impl Iterator<Item = usize> {
        let (a, b) = match self {
            Cut::At { point, .. } => (point, None),
            Cut::Between { points: [a, b], .. } => (a, Some(b)),
        };
        std::iter::once(a).chain(b)
    }
}

/// How a point lies on a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum On {
    Straight,
    /// At a corner or a T.
    Meeting,
    End,
}

/// A point of a symbol on a line.
#[derive(Debug, Clone, Copy)]
struct Hit {
    point: usize,
    /// How far along the line it is.
    along: f64,
    /// The pieces of the line before and after it: the same one, but at a corner.
    before: usize,
    after: usize,
    on: On,
    /// The end of the line it is at was on a connection point already.
    landed: bool,
}

/// What symbols do to lines: by the places of both in the lists given.
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// The cuts, by line and symbol.
    pub cuts: BTreeMap<(usize, usize), Vec<Cut>>,
    /// The symbols that are not wired in, each with the point, the line and the reason.
    pub refused: BTreeMap<usize, (usize, usize, Why)>,
    /// The lines each symbol not wired in stands on.
    pub stands: BTreeSet<(usize, usize)>,
}

/// Every place where `bodies` stand on `lines`. `earth` says of a line whether it is an earth wire, asked only of the lines a
/// symbol stands on; `skip` leaves out a line (first) for a symbol (second). In the pieces of the lines, and the points near
/// each.
pub fn find(bodies: &[Body], lines: &[Line], earth: impl Fn(usize) -> bool, skip: impl Fn(usize, usize) -> bool) -> Found {
    let mut found = Found::default();
    let mut passed: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for ((l, b), hits) in hits(bodies, lines, skip) {
        let (Some(line), Some(body)) = (lines.get(l), bodies.get(b)) else { continue };
        for h in hits.iter().filter(|h| h.on != On::End) {
            *passed.entry((b, h.point)).or_default() += 1;
        }
        match cuts(body, line, &hits, || earth(l)) {
            Ok(cuts) if cuts.is_empty() => {}
            Ok(cuts) => drop(found.cuts.insert((l, b), cuts)),
            Err((point, why)) => {
                found.stands.insert((l, b));
                found.refused.entry(b).or_insert((point, l, why));
            }
        }
    }
    for ((l, b), cuts) in &found.cuts {
        if let Some(point) = cuts.iter().flat_map(|c| c.points()).find(|p| passed.get(&(*b, *p)).is_some_and(|n| *n > 1)) {
            found.refused.entry(*b).or_insert((point, *l, Why::Crossing));
        }
    }
    let Found { cuts, refused, stands } = &mut found;
    cuts.retain(|(l, b), _| {
        let keep = !refused.contains_key(b);
        if !keep {
            stands.insert((*l, *b));
        }
        keep
    });
    found
}

/// The points of each of `bodies` that each of `lines` passes, by line and symbol, in order along the line.
pub(crate) fn passes(bodies: &[Body], lines: &[Line]) -> BTreeMap<(usize, usize), Vec<usize>> {
    let passed = hits(bodies, lines, |_, _| false).into_iter();
    let passed = passed.map(|(at, h)| (at, h.into_iter().filter(|h| h.on != On::End).map(|h| h.point).collect::<Vec<_>>()));
    passed.filter(|(_, points)| !points.is_empty()).collect()
}

/// The points of `bodies` that `lines` pass or end at, by line and symbol, in order along the line.
fn hits(bodies: &[Body], lines: &[Line], skip: impl Fn(usize, usize) -> bool) -> BTreeMap<(usize, usize), Vec<Hit>> {
    let mut by_x: Vec<(Pt, usize, usize)> = bodies
        .iter()
        .enumerate()
        .flat_map(|(b, x)| x.points.iter().enumerate().map(move |(i, p)| (*p, b, i)))
        .filter(|(p, ..)| p.is_finite())
        .collect();
    let mut by_y = by_x.clone();
    by_x.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    by_y.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    let mut out: BTreeMap<(usize, usize), Vec<Hit>> = BTreeMap::new();
    if by_x.is_empty() {
        return out;
    }
    for (l, line) in lines.iter().enumerate() {
        let last = line.points.len().saturating_sub(2);
        let mut start = 0.0;
        for (segment, w) in line.points.windows(2).enumerate() {
            let [a, b] = *w else { continue };
            // The points in the narrower of the two bands the piece lies in.
            let upright = (a.x - b.x).abs() <= (a.y - b.y).abs();
            let (sorted, of): (_, fn(Pt) -> f64) = if upright { (&by_x, |p| p.x) } else { (&by_y, |p| p.y) };
            let (lo, hi) = (of(a).min(of(b)) - line.near, of(a).max(of(b)) + line.near);
            let first = sorted.partition_point(|(p, ..)| of(*p) < lo);
            for (p, body, point) in sorted.iter().skip(first).take_while(|(p, ..)| of(*p) <= hi) {
                let (q, off) = on_segment(*p, a, b);
                if !(off < line.near - BESIDE && q.is_finite()) || skip(l, *body) {
                    continue;
                }
                let (from, to) = (p.near(a, line.near), p.near(b, line.near));
                let here = out.entry((l, *body)).or_default();
                // A corner is on two pieces: one hit, on both.
                if let Some(h) = here.iter_mut().find(|h| h.point == *point && h.after + 1 == segment && from) {
                    h.after = segment;
                    continue;
                }
                let on = if (from && segment == 0) || (to && segment == last) {
                    On::End
                } else if (from && turns(line, segment)) || (to && turns(line, segment + 1)) || line.tees.iter().any(|t| t.near(*p, line.near)) {
                    On::Meeting
                } else {
                    On::Straight
                };
                let landed = (from && segment == 0 && line.landed[0]) || (to && segment == last && line.landed[1]);
                here.push(Hit { landed, point: *point, along: start + a.dist(q), before: segment, after: segment, on });
            }
            start += a.dist(b);
        }
    }
    out.values_mut().for_each(|h| h.sort_by(|a, b| a.along.total_cmp(&b.along)));
    out
}

/// Whether the line turns at its point `i`.
fn turns(line: &Line, i: usize) -> bool {
    let at = |i: Option<usize>| line.points.get(i?).copied();
    let (Some(a), Some(b), Some(c)) = (at(i.checked_sub(1)), at(Some(i)), at(Some(i + 1))) else { return false };
    way(a, b).zip(way(b, c)).is_none_or(|(u, v)| u.x * v.x + u.y * v.y < 1.0 - 1e-9)
}

/// The cuts of `line` at the points `hits` of `body`; none where the line only meets it at an end, a corner or a T. The
/// error is the point and the reason it can't be wired in.
fn cuts(body: &Body, line: &Line, hits: &[Hit], earth: impl Fn() -> bool) -> Result<Vec<Cut>, (usize, Why)> {
    let dir = |segment: usize| line.points.get(segment).zip(line.points.get(segment + 1)).and_then(|(a, b)| way(*a, *b));
    let on = |h: &Hit| dir(h.after).is_some_and(|u| body.inside(h.point, u));
    let back = |h: &Hit| dir(h.before).is_some_and(|u| body.inside(h.point, Pt::new(-u.x, -u.y)));
    let mut out = Vec::new();
    let mut wrong = None;
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for (i, w) in hits.windows(2).enumerate() {
        let [a, b] = w else { continue };
        match (on(a), back(b)) {
            (true, true) if a.after == b.before => {
                let within = |t: &&Pt| {
                    let at = line.points.get(a.after).map_or(f64::NAN, |s| s.dist(**t));
                    let from = line.points.get(a.after).copied().unwrap_or_default();
                    let to = line.points.get(a.after + 1).copied().unwrap_or_default();
                    let (Some(p), Some(q)) = (body.points.get(a.point), body.points.get(b.point)) else { return false };
                    on_segment(**t, from, to).1 <= line.near && at > from.dist(*p) + line.near && at < from.dist(*q) - line.near
                };
                if line.tees.iter().any(|t| within(&t)) {
                    wrong = wrong.or(Some((a.point, Why::JoinedInside)));
                }
                // A line from one point to the other is a link the person drew.
                if (a.on, b.on) != (On::End, On::End) {
                    out.push(Cut::Between { points: [a.point, b.point], segment: a.after });
                }
                used.extend([i, i + 1]);
            }
            (false, false) => {}
            _ => wrong = wrong.or(Some((a.point, Why::NoPoint))),
        }
    }
    let first = hits.first().filter(|h| h.on != On::End && back(h));
    let last = hits.last().filter(|h| h.on != On::End && on(h));
    wrong = wrong.or(first.or(last).map(|h| (h.point, Why::NoPoint)));
    out.extend(
        hits.iter()
            .enumerate()
            .filter(|(i, h)| h.on == On::Straight && !used.contains(i))
            .map(|(_, h)| Cut::At { point: h.point, segment: h.before }),
    );
    if let Some(h) = hits.iter().find(|h| h.landed && h.on == On::End) {
        wrong = Some((h.point, Why::EndsThere));
    }
    let stands = !out.is_empty() || hits.iter().any(|h| h.on == On::Straight);
    match wrong {
        _ if !stands => Ok(Vec::new()),
        Some(w) => Err(w),
        None => match out.first().and_then(|c| c.points().next()) {
            Some(p) if !body.earths && earth() => Err((p, Why::Earth)),
            _ => Ok(out),
        },
    }
}
