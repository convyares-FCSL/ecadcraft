//! Joining a symbol just placed to the free points it faces ("Join in line").
//!
//! # Semantics
//! - A connection point faces the way its lead runs out of the symbol; without a lead, the way out of the side of the
//!   symbol's box it is on. Only level and upright ways count.
//! - A free point of the symbol is wired to the first point straight ahead of it when that one is free too, faces back, is
//!   within the distance given and may be joined to it ([`may_join`]). Each point joins by itself.
//! - A point is free when no wire and no line ends on it, no line runs over it, no other point is drawn on it, and it is not
//!   marked not used. A terminal is reached at the two clamps across its row, never along it.
//! - A symbol, a wire or a connection point between the two is in the way, and then nothing is drawn. A text is not, and
//!   neither is a box drawn round both.
//! - What is free and what is in the way is read from the page as it was before the symbol, so what is shown before a click
//!   is what the click draws.
//!
//! The page is filed once ([`Around::of`]); [`find`] then looks only along the way each point faces.
//!
//! Excludes: the wires a symbol is put on ([`super::dropped`]), and keeping the page's file between two looks.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::geometry::geom::crosses_box;
use ecad_model::objects::aid::AidKind;
use ecad_model::objects::devices::Operator;
use ecad_model::{
    ConnectionPointId, Definition, DeviceType, Document, IdAllocator, ItemKind, Op, PageId, PartRole, Placement, PointKey, PointRole, Polarity,
    Primitive, Pt, Representation, RepresentationId, RouteEnd, RouteId, Style, Subject,
};

use super::in_line::{Body, is_earth};
use super::joining::line_potential;
use super::label_grid::{Bbox, Grid};
use super::on_wire;
use super::placing::{drawn_box, on_segment};
use super::routes::add_route;

/// How far a point looks to start with, in millimetres on the page.
pub const WITHIN_MM: f64 = 80.0;
/// The least and the most it can be set to look.
pub const RANGE_MM: std::ops::RangeInclusive<f64> = 5.0..=500.0;

/// How far out of line two points may be and still be straight across.
const STRAIGHT: f64 = 1e-6;

/// What a connection point is, for what may be joined to it.
#[derive(Debug, Clone, Default)]
struct What {
    earth: bool,
    terminal: bool,
    connector: bool,
    /// It is a contact's, or a pole's of a switch or a protective device.
    contact: bool,
    load: bool,
    /// It is on the side of a load away from its feed.
    far: bool,
    /// A supply's output, or the load side of a protective device.
    source: bool,
    polarity: Option<Polarity>,
}

/// A connection point of a symbol, as it faces others.
#[derive(Debug, Clone)]
struct Stub {
    at: Pt,
    /// The way out of the symbol there, one long.
    way: Option<Pt>,
    what: What,
    /// The points of the symbol that are one with it have the same number.
    group: usize,
}

/// A connection point as a symbol or a document gives it.
struct Given<'a> {
    key: Option<&'a PointKey>,
    label: Option<&'a str>,
    polarity: Option<Polarity>,
    role: Option<PointRole>,
    earth: bool,
    /// Its place among the points of the symbol's definition; `None` in a device drawn on the page.
    rank: Option<usize>,
}

/// A symbol as it faces others.
#[derive(Debug, Clone, Default)]
pub struct Facing {
    stubs: Vec<Stub>,
}

impl Facing {
    /// Symbol `def` placed at `placement` for a device of type `ty`.
    pub fn of_definition(def: &Definition, ty: &DeviceType, placement: &Placement) -> Facing {
        let given: Vec<Given<'_>> = def
            .connection_points
            .iter()
            .enumerate()
            .map(|(i, p)| Given {
                rank: Some(i),
                key: Some(&p.key),
                label: p.label.as_deref(),
                polarity: p.polarity,
                role: crate::symbols::starts_on(Some(ty), def, p, p.label.as_deref().unwrap_or_default()),
                earth: crate::symbols::seeds_pe(def, &p.key),
            })
            .collect();
        Facing::new(&Body::of_definition(def, placement, false), ty, def.part_role, &given)
    }

    /// The symbol `r` draws, with its connection points in the same order; `None` when it is no device's.
    fn of(doc: &Document, r: &Representation) -> Option<(Facing, Vec<ConnectionPointId>, Body)> {
        let Subject::Device(c) = r.subject else { return None };
        let (body, points) = Body::of(doc, r)?;
        let ty = &doc.devices().get(&c)?.device_type;
        let def = crate::devices::tags::rep_definition(doc, r).map(|(d, _)| d);
        let part = def.map_or(PartRole::Other, |d| d.part_role);
        let given: Vec<Given<'_>> = points
            .iter()
            .map(|t| {
                let x = doc.connection_points().get(t);
                let key = x.and_then(|x| x.key.as_ref());
                Given {
                    rank: key.and_then(|k| def?.connection_points.iter().position(|p| p.key == *k)),
                    key,
                    label: x.and_then(|x| x.label.as_deref()),
                    polarity: x.and_then(|x| x.polarity),
                    role: doc.point_role(*t),
                    earth: x.is_some_and(|x| x.protective_earth),
                }
            })
            .collect();
        let mut facing = Facing::new(&body, ty, part, &given);
        // A point something is wired to already, or that is marked not used, faces nothing.
        for (stub, t) in facing.stubs.iter_mut().zip(&points) {
            if doc.has_ends(*t) || doc.routes_at(*t).next().is_some() || doc.connection_points().get(t).is_none_or(|x| x.not_used) {
                stub.way = None;
            }
        }
        Some((facing, points, body))
    }

    fn new(body: &Body, ty: &DeviceType, part: PartRole, given: &[Given<'_>]) -> Facing {
        let ways: Vec<Option<Pt>> = (0..given.len()).map(|i| body.way_out(i)).collect();
        let contact = part == PartRole::Contact
            || match ty {
                DeviceType::Protection(_) => true,
                DeviceType::Switching(s) => matches!(s.operator, Operator::Manual),
                _ => false,
            };
        let load = !contact
            && match ty {
                DeviceType::Load(_) | DeviceType::Motor(_) | DeviceType::Indicator(_) | DeviceType::Sensor(_) => true,
                DeviceType::PlcNode(_) | DeviceType::PlcSlot(_) => part != PartRole::Channel,
                DeviceType::Switching(s) => matches!(s.operator, Operator::Coil(_) | Operator::SolidState(_)),
                _ => false,
            };
        let far = if load { far_side(given, &ways) } else { BTreeSet::new() };
        let mut groups: BTreeMap<(u8, &str), usize> = BTreeMap::new();
        let stubs = given.iter().zip(&ways).zip(body.points()).enumerate().map(|(i, ((g, way), at))| {
            let one = match (g.key.and_then(PointKey::edge), g.key.and_then(PointKey::level)) {
                (Some(_), _) => Some((0, g.label.unwrap_or_default())),
                (None, Some((level, _))) => Some((level.saturating_add(1), "")),
                (None, None) => None,
            };
            // Along the row of terminals nothing is wired.
            let along = g
                .key
                .and_then(PointKey::edge)
                .is_some_and(|e| !matches!(e, ecad_model::geometry::point::Compass::N | ecad_model::geometry::point::Compass::S));
            Stub {
                at: *at,
                way: way.filter(|_| !along),
                group: one.map_or(i, |k| *groups.entry(k).or_insert(i)),
                what: What {
                    earth: g.earth,
                    terminal: matches!(ty, DeviceType::TerminalStrip(_)),
                    connector: matches!(ty, DeviceType::Connector(_)),
                    contact,
                    load,
                    far: far.contains(&i),
                    source: g.role == Some(PointRole::Output) && !g.earth && matches!(ty, DeviceType::PowerSupply(_) | DeviceType::Protection(_)),
                    polarity: g.polarity,
                },
            }
        });
        Facing { stubs: stubs.collect() }
    }
}

/// The points of a load on the side away from its feed: its minus, or of two points without polarity the second in its definition, where it is on
/// the side of the symbol opposite the other.
fn far_side(given: &[Given<'_>], ways: &[Option<Pt>]) -> BTreeSet<usize> {
    let live: Vec<usize> = given.iter().enumerate().filter(|(_, g)| !g.earth).map(|(i, _)| i).collect();
    let is = |i: usize, p: Polarity| given.get(i).is_some_and(|g| g.polarity == Some(p));
    let (near, away): (Vec<usize>, Vec<usize>) = match live.as_slice() {
        [a, b] if given.iter().all(|g| g.polarity.is_none()) => {
            let rank = |i: usize| given.get(i).and_then(|g| g.rank);
            match rank(*a).zip(rank(*b)) {
                Some((x, y)) if x < y => (vec![*a], vec![*b]),
                Some(_) => (vec![*b], vec![*a]),
                None => return BTreeSet::new(),
            }
        }
        _ => (live.iter().copied().filter(|i| is(*i, Polarity::Plus)).collect(), live.iter().copied().filter(|i| is(*i, Polarity::Minus)).collect()),
    };
    let way = |i: usize| ways.get(i).copied().flatten();
    let opposite = |i: usize| near.iter().any(|n| way(*n).zip(way(i)).is_some_and(|(u, v)| against(u, v)));
    away.into_iter().filter(|i| opposite(*i)).collect()
}

/// Whether two ways are opposite.
fn against(u: Pt, v: Pt) -> bool {
    u.x * v.x + u.y * v.y < STRAIGHT - 1.0
}

/// What a point carries already, by the points that are one with it.
#[derive(Debug, Clone, Default)]
struct Carries {
    potential: Option<String>,
    earth: bool,
}

/// Whether two free points may be wired together: never two terminals or two connectors, an earth to anything else, two
/// potentials, + to −, two supplies, or the far side of a load to a contact or another load.
fn may_join((p, on_p): (&What, &Carries), (q, on_q): (&What, &Carries)) -> bool {
    let two_potentials = matches!((&on_p.potential, &on_q.potential), (Some(a), Some(b)) if !a.eq_ignore_ascii_case(b));
    let poles = matches!((p.polarity, q.polarity), (Some(a), Some(b)) if a != b);
    let past = |a: &What, b: &What| a.far && (b.contact || b.load);
    !((p.terminal && q.terminal)
        || (p.connector && q.connector)
        || (p.earth || on_p.earth) != (q.earth || on_q.earth)
        || two_potentials
        || poles
        || (p.source && q.source)
        || past(p, q)
        || past(q, p))
}

/// A connection point of the page.
#[derive(Debug, Clone)]
struct There {
    point: ConnectionPointId,
    symbol: RepresentationId,
    stub: Stub,
}

/// What is on a page, filed by where it is.
#[derive(Debug, Clone, Default)]
pub struct Around {
    points: Grid<There>,
    symbols: Grid<(Option<RepresentationId>, Bbox)>,
    lines: Grid<(Option<RouteId>, Pt, Pt)>,
    /// A millimetre in the page's units.
    mm: f64,
    /// How near a place counts as on a line ([`on_wire`]).
    near: f64,
}

fn boxed(a: Pt, b: Pt, by: f64) -> Bbox {
    (Pt::new(a.x.min(b.x) - by, a.y.min(b.y) - by), Pt::new(a.x.max(b.x) + by, a.y.max(b.y) + by))
}

impl Around {
    /// What is drawn on `page` of `doc`.
    pub fn of(doc: &Document, page: PageId) -> Around {
        let mut out = Around { mm: ecad_model::document::sheet::unit_scale(doc.settings().length_unit), near: on_wire(doc), ..Around::default() };
        for (id, r) in doc.representations_on(page) {
            match r.subject {
                Subject::Device(_) => match Facing::of(doc, r) {
                    Some((facing, points, body)) => {
                        for (stub, point) in facing.stubs.into_iter().zip(points) {
                            out.points.insert(boxed(stub.at, stub.at, 0.0), There { point, symbol: id, stub });
                        }
                        if let Some(b) = body.corners() {
                            out.symbols.insert(b, (Some(id), b));
                        }
                    }
                    None => out.block(drawn_box(doc, r)),
                },
                // A box, an outline or a cloud goes round things: a wire runs over its edge.
                Subject::Aid(a) if doc.aids().get(&a).is_some_and(|a| a.kind() == AidKind::Continuation) => out.block(drawn_box(doc, r)),
                Subject::Cable(_) => {
                    for item in r.items.iter().filter_map(|i| doc.items().get(i)) {
                        let ItemKind::Primitive(p) = &item.kind else { continue };
                        match p {
                            Primitive::Line { a, b } => out.line(None, *a, *b),
                            Primitive::Polyline { vertices, .. } => vertices.windows(2).for_each(|w| out.line(None, w[0], w[1])),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        for id in doc.routes_on(page) {
            let Some(route) = doc.routes().get(&id) else { continue };
            route.points.windows(2).for_each(|w| out.line(Some(id), w[0], w[1]));
        }
        out
    }

    fn block(&mut self, body: Option<Bbox>) {
        if let Some(b) = body {
            self.symbols.insert(b, (None, b));
        }
    }

    fn line(&mut self, route: Option<RouteId>, a: Pt, b: Pt) {
        self.lines.insert(boxed(a, b, self.near), (route, a, b));
    }

    /// The line that runs over or ends at `p`.
    fn line_at(&self, p: Pt, looked: &mut usize) -> Option<RouteId> {
        let near = self.lines.near(&boxed(p, p, self.near));
        *looked += near.len();
        near.into_iter().filter(|(_, a, b)| on_segment(p, *a, *b).1 <= self.near).find_map(|(r, ..)| *r)
    }

    /// Whether a line, or a symbol other than `but`, is in the way from `a` to `b`.
    fn blocked(&self, a: Pt, b: Pt, but: RepresentationId, looked: &mut usize) -> bool {
        let within = |p: Pt, (lo, hi): &Bbox| p.x > lo.x && p.x < hi.x && p.y > lo.y && p.y < hi.y;
        let symbol = self.symbols.any_along(a, b, |(id, x)| {
            *looked += 1;
            *id != Some(but) && !(within(a, x) && within(b, x)) && crosses_box(a, b, x.0, x.1)
        });
        symbol
            || self.lines.any_along(a, b, |(_, c, d)| {
                *looked += 1;
                meet(a, b, *c, *d)
            })
    }
}

/// Whether two straight pieces cross or touch.
fn meet(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let side = |p: Pt, q: Pt, v: Pt| (q.x - p.x) * (v.y - p.y) - (q.y - p.y) * (v.x - p.x);
    let near = |p: Pt, q: Pt, v: Pt| on_segment(v, p, q).1 <= STRAIGHT;
    (side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0) || near(a, b, c) || near(a, b, d) || near(c, d, a) || near(c, d, b)
}

/// A wire a symbol would be given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Across {
    /// The point of the symbol, by its place among its points.
    pub from: usize,
    pub to: ConnectionPointId,
    /// Where it runs, from the symbol placed.
    pub ends: [Pt; 2],
}

/// The wires a symbol would be given.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub wires: Vec<Across>,
    /// How many things of the page were looked at.
    pub looked: usize,
}

/// The wires `placed` would be given on the page `around`, before it is on it, up to `within` millimetres long.
pub fn find(doc: &Document, around: &Around, placed: &Facing, within: f64) -> Found {
    let mut found = Found::default();
    let far = within * around.mm;
    if !(far.is_finite() && far > 0.0) {
        return found;
    }
    // What each point of the symbol carries by the lines it is put on, then by the wires it is given.
    let mut carries: BTreeMap<usize, Vec<(What, Carries)>> = BTreeMap::new();
    let mut free = Vec::new();
    for (i, s) in placed.stubs.iter().enumerate() {
        if let Some(r) = around.line_at(s.at, &mut found.looked) {
            carries.entry(s.group).or_default().push((What::default(), Carries { potential: line_potential(doc, r), earth: is_earth(doc, r) }));
        } else if s.way.is_some() {
            free.push((i, s));
        }
    }
    for (i, s) in free {
        let Some(way) = s.way else { continue };
        let Some(there) = ahead(around, placed, i, way, far, &mut found.looked) else { continue };
        let to = &there.stub;
        let faces = to.way.is_some_and(|w| against(way, w));
        let taken = found.wires.iter().any(|w| w.to == there.point);
        if !faces || taken || around.line_at(to.at, &mut found.looked).is_some() || around.blocked(s.at, to.at, there.symbol, &mut found.looked) {
            continue;
        }
        let on_to = carried(doc, there.point);
        let own = carries.entry(s.group).or_default();
        let before = own
            .iter()
            .fold(Carries::default(), |c, (_, x)| Carries { potential: c.potential.or_else(|| x.potential.clone()), earth: c.earth || x.earth });
        // Two wires on one terminal are one net: what is at their other ends has to go together too.
        let together = own.iter().filter(|(w, _)| w.is_known()).all(|(w, on)| may_join((w, on), (&to.what, &on_to)));
        if may_join((&s.what, &before), (&to.what, &on_to)) && together {
            own.push((What { terminal: false, connector: false, ..to.what.clone() }, on_to));
            found.wires.push(Across { from: i, to: there.point, ends: [s.at, to.at] });
        }
    }
    found
}

impl What {
    /// Whether it says anything of a point, not only of a line.
    fn is_known(&self) -> bool {
        self.contact || self.load || self.source || self.earth || self.polarity.is_some()
    }
}

/// The first point straight ahead of point `i` of `placed`, going `way`, no further than `far`: `None` too where a point is
/// beside the way, where two are on one place, or where the symbol's own is before it.
fn ahead<'a>(around: &'a Around, placed: &Facing, i: usize, way: Pt, far: f64, looked: &mut usize) -> Option<&'a There> {
    let from = placed.stubs.get(i)?.at;
    let along = |p: Pt| ((p.x - from.x) * way.x + (p.y - from.y) * way.y, ((p.x - from.x) * way.y - (p.y - from.y) * way.x).abs());
    let near = around.points.near(&boxed(from, Pt::new(from.x + way.x * far, from.y + way.y * far), around.near));
    *looked += near.len();
    let mut on: Vec<(f64, f64, &There)> = near
        .into_iter()
        .map(|t| (along(t.stub.at), t))
        .filter(|((d, off), _)| *off <= around.near && *d >= -around.near && *d <= far + STRAIGHT)
        .map(|((d, off), t)| (d, off, t))
        .collect();
    on.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (d, off, first) = *on.first()?;
    let crowded = on.get(1).is_some_and(|(next, ..)| next - d <= around.near);
    let own =
        placed.stubs.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, s)| along(s.at)).any(|(x, off)| off <= around.near && x > 0.0 && x < d);
    (d > around.near && off <= STRAIGHT && !crowded && !own).then_some(first)
}

/// What point `t` carries by the points that are one with it.
fn carried(doc: &Document, t: ConnectionPointId) -> Carries {
    let conn = doc.connectivity();
    let net = conn.net_of_connection_point(t).and_then(|n| conn.net(n));
    let mut out = net.map_or_else(Carries::default, |net| Carries {
        potential: ecad_model::connectivity::earthing::potential_at(doc, t).and_then(|p| p.name),
        earth: net.routes.iter().next().is_some_and(|r| is_earth(doc, *r)),
    });
    // A line with a free end is in no net.
    for r in crate::checks::nets::one_point(doc, t).into_iter().flat_map(|x| doc.routes_at(x).collect::<Vec<_>>()) {
        out.potential = out.potential.or_else(|| line_potential(doc, r));
        out.earth |= is_earth(doc, r);
    }
    out
}

/// The symbol just placed, as `doc`, the document with it, draws it; with its connection points.
pub fn placed(doc: &Document, rep: RepresentationId) -> Option<(Facing, Vec<ConnectionPointId>)> {
    Facing::of(doc, doc.representations().get(&rep)?).map(|(f, points, _)| (f, points))
}

/// The ops that draw `wires` on `page` from the points `points` of the symbol, and each line with the points it joins.
pub fn draw(
    ids: &mut IdAllocator, page: PageId, style: &Style, points: &[ConnectionPointId], wires: &[Across],
) -> (Vec<Op>, Vec<(RouteId, [ConnectionPointId; 2])>) {
    let (mut ops, mut lines) = (Vec::new(), Vec::new());
    for w in wires {
        let Some(from) = points.get(w.from).copied() else { continue };
        let (route, _, add) = add_route(ids, page, style.clone(), w.ends.to_vec(), [RouteEnd::Point(from), RouteEnd::Point(w.to)]);
        ops.extend(add);
        lines.push((route, [from, w.to]));
    }
    (ops, lines)
}
