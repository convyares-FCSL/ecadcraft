//! What of a drawn symbol moves or fills while its circuit is tried: its body, and the blades of its contacts.
//!
//! # Semantics
//! - It is read from the shapes the symbol draws and from its connection points, never from which symbol it is, so one a person drew
//!   moves too.
//! - The **body** is the largest circle or closed outline of the symbol: a lamp's bulb, a coil's box, a motor's ring.
//! - The **blade** of a contact is the slanted line that has one end in line with one of its two points. A contact with none (a relay
//!   drawn as a box) has no blade, and whoever paints it says otherwise that it is closed.

use std::collections::BTreeMap;

use ecad_electrical::circuits::simulation::model::{Part, Way};
use ecad_electrical::circuits::simulation::read::Read;
use ecad_electrical::devices::tags::rep_definition;
use ecad_electrical::references::devices::classify::connection_point_points;
use ecad_model::geometry::geom::placed;
use ecad_model::{Document, Form, ItemKind, PageId, Primitive, Pt, Representation, RepresentationId, Subject};

/// The least a body measures, in millimetres: smaller shapes are marks on it.
const LEAST_BODY: f64 = 2.0;
/// How far the end of a blade lies from the point it is in line with, at most.
const LEAD: f64 = 7.5;
/// How far a blade goes to the side and along, at least.
const SLANT: [f64; 2] = [1.5, 4.0];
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
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drawn {
    pub(crate) closed: bool,
    pub(crate) blade: Option<Blade>,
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
            let contacts = of.ways.iter().filter_map(|way| Some(Drawn { closed: way.closed_at_rest, blade: blade(&lines, both(way)?) }));
            out.insert((id, Part(*part)), Look { body: body.clone(), contacts: contacts.collect() });
        }
    }
    out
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
