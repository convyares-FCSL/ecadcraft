//! What of a drawn symbol moves or fills while its circuit is tried: its body, and the blades of its contacts.
//!
//! # Semantics
//! - It is read from the shapes the symbol draws and from its connection points, never from which symbol it is, so one a person drew
//!   moves too.
//! - The **body** is the largest circle or closed outline of the symbol: a lamp's bulb, a coil's box, a motor's ring.
//! - The **blade** of a contact is the slanted line that has one end in line with one of its two points. A contact with none (a relay
//!   drawn as a box) has no blade, and whoever paints it says otherwise that it is closed.
//! - A contact that moved is drawn as the library draws one that stands so ([`Pair`]): an NO contact that is closed as an NC one, and the
//!   other way round, in the same place and the same way up. A pole, with marks that no such pair has, keeps them, and only its blade goes
//!   over; so does that of a change-over contact.

use std::collections::BTreeMap;

use ecad_electrical::circuits::simulation::model::{Kind, Moves, Part, Way};
use ecad_electrical::circuits::simulation::read::Read;
use ecad_electrical::devices::tags::rep_definition;
use ecad_electrical::references::devices::classify::connection_point_points;
use ecad_electrical::symbols::{StarterKey, catalogue::starter};
use ecad_model::geometry::geom::placed;
use ecad_model::{Document, Form, ItemKind, PageId, Primitive, Pt, Representation, RepresentationId, Subject};

/// The least a body measures, in millimetres: smaller shapes are marks on it.
const LEAST_BODY: f64 = 2.0;
/// How far the end of a blade lies from the point it is in line with, at most.
const LEAD: f64 = 7.5;
/// How far a blade goes to the side and along, at least.
const SLANT: [f64; 2] = [1.5, 4.0];
/// How far the blade of a pole that closed goes past its other side, and beside it.
const PAST: f64 = 1.2;
const BESIDE: f64 = 0.8;
/// How far a pole that opened is swung out, in radians.
const SWING: f64 = 0.42;
/// Two places that are one.
const SAME: f64 = 0.05;

/// The outline a symbol is filled in when it works.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Body {
    Round { center: Pt, radius: f64 },
    Corners(Vec<Pt>),
}

impl Body {
    fn size(&self) -> f64 {
        match self {
            Body::Round { radius, .. } => 2.0 * radius,
            Body::Corners(corners) => {
                let span = |of: fn(&Pt) -> f64| {
                    let (lo, hi) = corners.iter().map(of).fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)));
                    hi - lo
                };
                span(|p| p.x).min(span(|p| p.y))
            }
        }
    }
}

/// The part of a contact that moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Blade {
    /// Where it turns.
    pub(crate) pivot: Pt,
    /// Its other end, as it is drawn.
    pub(crate) tip: Pt,
    /// Where it lies when it is closed.
    pub(crate) to: Pt,
    /// Which of the two ends of its contact it turns at.
    pub(crate) at: usize,
}

/// A contact as its symbol draws it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Drawn {
    pub(crate) closed: bool,
    /// Whether it is closed in its default state: as it is drawn, but for a breaker or a disconnect, which is on then.
    pub(crate) by_default: bool,
    pub(crate) blade: Option<Blade>,
    /// What of it is not seen any more once it moved.
    pub(crate) goes: Vec<[Pt; 2]>,
    /// What is seen in its place: its blade, and what that lies on.
    pub(crate) comes: Vec<[Pt; 2]>,
}

/// The contacts of the library that are open and closed at rest, each with what of it moves or is touched.
struct Pair {
    open: (Blade, Vec<[Pt; 2]>),
    closed: (Blade, Vec<[Pt; 2]>),
}

impl Pair {
    /// `None`: the library has them otherwise than as two leads and a blade.
    fn of_library() -> Option<Pair> {
        let of = |key: StarterKey| {
            let definition = starter(key).definition().ok()?;
            let lines: Vec<[Pt; 2]> = definition.graphics.iter().filter_map(straight).collect();
            let mut points = definition.connection_points.iter().map(|p| p.at);
            let ends = [points.next()?, points.next()?];
            let is_lead = |[a, b]: &[Pt; 2]| ends.iter().any(|end| a.dist(*end) < SAME || b.dist(*end) < SAME);
            Some((blade(&lines, ends)?, lines.iter().filter(|l| !is_lead(l)).copied().collect()))
        };
        Some(Pair { open: of(StarterKey::No)?, closed: of(StarterKey::Nc)? })
    }

    /// The other of the two than `drawn`, which is `closed` or open, where `drawn` is.
    fn other(&self, drawn: &Blade, closed: bool) -> Vec<[Pt; 2]> {
        let (own, (from, lines)) = if closed { (&self.closed.0, &self.open) } else { (&self.open.0, &self.closed) };
        let (Some(at), Some(of)) = (Frame::of(drawn), Frame::of(from)) else { return Vec::new() };
        // The other one has its blade on the other side. One that closes stays on its own, clear of its numbers and against the link of what
        // works it; one that opens goes over, unless it is drawn mirrored.
        let as_library = if closed { side(own) } else { side(from) };
        let mirror = if side(drawn) * as_library < 0.0 { -1.0 } else { 1.0 };
        let scale = at.long / of.long;
        let place = |p: Pt| {
            let (along, across) = of.read(p);
            at.place(along * scale, across * scale * mirror)
        };
        lines.iter().map(|[a, b]| [place(*a), place(*b)]).collect()
    }
}

/// Along a contact from where its blade turns to its other side, and across it.
struct Frame {
    from: Pt,
    way: [f64; 2],
    long: f64,
}

impl Frame {
    fn of(b: &Blade) -> Option<Frame> {
        let long = b.pivot.dist(b.to);
        (long > SAME).then(|| Frame { from: b.pivot, way: [(b.to.x - b.pivot.x) / long, (b.to.y - b.pivot.y) / long], long })
    }

    fn read(&self, p: Pt) -> (f64, f64) {
        let ([x, y], [dx, dy]) = (self.way, [p.x - self.from.x, p.y - self.from.y]);
        (dx * x + dy * y, dy * x - dx * y)
    }

    fn place(&self, along: f64, across: f64) -> Pt {
        let [x, y] = self.way;
        Pt::new(self.from.x + along * x - across * y, self.from.y + along * y + across * x)
    }
}

/// On which side of the way through a contact its blade is drawn, by the sign.
fn side(b: &Blade) -> f64 {
    Frame::of(b).map_or(0.0, |f| f.read(b.tip).1)
}

/// The blade of a pole that closed: against its other side and a little past it, so that it is no part of the wire.
fn rests(b: &Blade) -> Option<[Pt; 2]> {
    let f = Frame::of(b)?;
    Some([b.pivot, f.place(f.long + PAST, BESIDE.copysign(side(b)))])
}

/// The blade of a pole that opened: swung on, away from what it lay on.
fn opened(b: &Blade) -> [Pt; 2] {
    let turn = |a: f64| {
        let (dx, dy) = (b.tip.x - b.pivot.x, b.tip.y - b.pivot.y);
        Pt::new(b.pivot.x + dx * a.cos() - dy * a.sin(), b.pivot.y + dx * a.sin() + dy * a.cos())
    };
    let (one, other) = (turn(SWING), turn(-SWING));
    [b.pivot, if one.dist(b.to) > other.dist(b.to) { one } else { other }]
}

/// One part a symbol draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Look {
    pub(crate) body: Option<Body>,
    /// In the order of the contacts of the symbol's picture.
    pub(crate) contacts: Vec<Drawn>,
}

/// Each part that each symbol of a page draws.
pub(crate) type Looks = BTreeMap<(RepresentationId, Part), Look>;

/// What the symbols of `page` look like.
pub(crate) fn looks(doc: &Document, read: &Read, page: PageId) -> Looks {
    let mut out = Looks::new();
    let pair = Pair::of_library();
    for (id, r) in doc.representations_on(page) {
        let Subject::Device(device) = r.subject else { continue };
        if matches!(r.form, Form::Footprint(_)) {
            continue;
        }
        let shapes = shapes(doc, r);
        let body = body(&shapes);
        let lines: Vec<[Pt; 2]> = shapes.iter().filter_map(straight).collect();
        let shown = connection_point_points(doc, device, r);
        let place: BTreeMap<usize, Pt> = shown.iter().filter_map(|(t, p)| Some((read.point_of(*t)?, *p))).collect();
        for part in read.devices_of(device) {
            let Some(of) = read.circuit.devices.get(*part) else { continue };
            // As the picture lists them: those with both points on the symbol.
            let both = |way: &Way| Some([*place.get(&way.ends[0])?, *place.get(&way.ends[1])?]);
            let is_switch = matches!(of.kind, Some(Kind::Breaker(_) | Kind::Disconnect));
            let ways: Vec<(&Way, Option<Blade>)> = of.ways.iter().filter_map(|way| Some((way, blade(&lines, both(way)?)))).collect();
            let contacts = ways.iter().enumerate().map(|(i, (way, blade))| {
                let closed = way.closed_at_rest;
                let by_default = closed != (is_switch && way.moves == Moves::WithDevice);
                let Some(b) = blade else { return Drawn { closed, by_default, blade: None, goes: Vec::new(), comes: Vec::new() } };
                let is_same = |o: &Blade| o.pivot.dist(b.pivot) < SAME && o.tip.dist(b.tip) < SAME;
                let is_shared = ways.iter().enumerate().any(|(n, (_, other))| n != i && other.as_ref().is_some_and(is_same));
                let drawn = [b.pivot, b.tip];
                let (goes, comes) = match (&pair, is_shared) {
                    // Of a change-over contact the side it goes to draws the blade.
                    (_, true) if closed => (Vec::new(), Vec::new()),
                    (_, true) => (vec![drawn], rests(b).into_iter().collect()),
                    (Some(pair), false) if !way.power => {
                        // What a closed one lies on goes with it.
                        let touched = lines.iter().filter(|[x, y]| closed && is_touched(b, [*x, *y], both(way)));
                        (std::iter::once(drawn).chain(touched.copied()).collect(), pair.other(b, closed))
                    }
                    (_, false) if closed => (vec![drawn], vec![opened(b)]),
                    (_, false) => (vec![drawn], rests(b).into_iter().collect()),
                };
                Drawn { closed, by_default, blade: Some(*b), goes, comes }
            });
            out.insert((id, Part(*part)), Look { body: body.clone(), contacts: contacts.collect() });
        }
    }
    out
}

/// Whether the blade `b` lies on `line`: it begins where the contact is closed, and is not the lead to one of its `ends`.
fn is_touched(b: &Blade, line: [Pt; 2], ends: Option<[Pt; 2]>) -> bool {
    let is_at = |p: Pt| line.iter().any(|end| end.dist(p) < SAME);
    is_at(b.to) && !ends.into_iter().flatten().any(is_at)
}

/// The shapes `r` draws, where they are on the page.
fn shapes(doc: &Document, r: &Representation) -> Vec<Primitive> {
    match rep_definition(doc, r) {
        Some((definition, at)) if at.is_valid() => definition.graphics.iter().filter_map(|p| placed(p, &at)).collect(),
        Some(_) => Vec::new(),
        None => {
            let items = r.items.iter().filter_map(|i| doc.items().get(i));
            items.filter_map(|i| if let ItemKind::Primitive(p) = &i.kind { Some(p.clone()) } else { None }).collect()
        }
    }
}

fn body(shapes: &[Primitive]) -> Option<Body> {
    let outlines = shapes.iter().filter_map(|p| match p {
        Primitive::Circle { center, radius } => Some(Body::Round { center: *center, radius: *radius }),
        Primitive::Polyline { vertices, closed: true, .. } => Some(Body::Corners(vertices.clone())),
        Primitive::Polyline { closed: false, .. }
        | Primitive::Line { .. }
        | Primitive::Arc { .. }
        | Primitive::Text { .. }
        | Primitive::Point { .. } => None,
    });
    outlines.filter(|b| b.size() >= LEAST_BODY).max_by(|a, b| a.size().total_cmp(&b.size()))
}

fn straight(p: &Primitive) -> Option<[Pt; 2]> {
    match p {
        Primitive::Line { a, b } => Some([*a, *b]),
        Primitive::Polyline { vertices, closed: false, .. } => <[Pt; 2]>::try_from(vertices.as_slice()).ok(),
        Primitive::Polyline { closed: true, .. }
        | Primitive::Arc { .. }
        | Primitive::Circle { .. }
        | Primitive::Text { .. }
        | Primitive::Point { .. } => None,
    }
}

/// The blade among `lines` of the contact between `ends`.
fn blade(lines: &[[Pt; 2]], ends: [Pt; 2]) -> Option<Blade> {
    let slants = |[a, b]: &[Pt; 2]| {
        let (dx, dy) = ((a.x - b.x).abs(), (a.y - b.y).abs());
        dx.min(dy) >= SLANT[0] && dx.max(dy) >= SLANT[1]
    };
    // The lead of an end: the line that begins at its point.
    let lead = |end: Pt| {
        let of = lines.iter().find_map(|[a, b]| if a.dist(end) < SAME { Some(*b) } else { (b.dist(end) < SAME).then_some(*a) });
        of.filter(|p| p.dist(end) <= LEAD)
    };
    let found = lines.iter().filter(|l| slants(l)).flat_map(|[a, b]| [(*a, *b), (*b, *a)]).filter_map(|(pivot, tip)| {
        let at = ends.iter().position(|end| lead(*end).is_some_and(|p| p.dist(pivot) < SAME))?;
        let other = *ends.get(1 - at)?;
        // It lies between the two, and not on another contact of the symbol.
        let reach = ends[0].dist(ends[1]);
        (tip.dist(other) < reach).then(|| (tip.dist(other), Blade { pivot, tip, to: lead(other).unwrap_or(other), at }))
    });
    found.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, blade)| blade)
}
