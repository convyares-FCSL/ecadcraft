//! The headings over groups of a device's connection points, as a page shows them.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::look::{Look, TextKind, TextStyle};
use ecad_model::{ConnectionPointId, Document, Form, ItemKind, PageId, Pt, Representation, RepresentationId, Subject};

use crate::devices::texts::{PageText, TextOf, drawn_lines, label_gap};
use crate::references::devices::table::{HAlign, Part, Shape, VAlign};

/// The first index of the headings' parts among their symbol's derived parts (clear of the not used crosses).
const HEADING_INDEX: u32 = 1 << 22;

/// How far the line runs past the outer points of its group, in millimetres.
const PAST: f64 = 1.5;

/// The side of a body a point is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    /// The side of the box `(lo, hi)` nearest to `p`.
    fn of(p: Pt, (lo, hi): (Pt, Pt)) -> Side {
        [(p.x - lo.x, Side::Left), (hi.x - p.x, Side::Right), (hi.y - p.y, Side::Top), (p.y - lo.y, Side::Bottom)]
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(Side::Bottom, |(_, s)| s)
    }

    /// `p` as (how far into the body, how far along the side).
    fn read(self, p: Pt) -> (f64, f64) {
        match self {
            Side::Left => (p.x, p.y),
            Side::Right => (-p.x, p.y),
            Side::Top => (-p.y, p.x),
            Side::Bottom => (p.y, p.x),
        }
    }

    /// [`Side::read`] back to the page.
    fn place(self, into: f64, along: f64) -> Pt {
        match self {
            Side::Left => Pt::new(into, along),
            Side::Right => Pt::new(-into, along),
            Side::Top => Pt::new(along, -into),
            Side::Bottom => Pt::new(along, into),
        }
    }
}

/// What a device's symbol draws, as lines on the page.
fn lines_of(doc: &Document, r: &Representation) -> Vec<(Pt, Pt)> {
    if r.form == Form::Symbol {
        let placed = crate::devices::tags::rep_definition(doc, r).filter(|(_, pl)| pl.is_valid());
        return placed.map(|(def, pl)| drawn_lines(def.graphics.iter().map(|g| &g.shape), |p| pl.apply(p))).unwrap_or_default();
    }
    let shape = |i| match &doc.items().get(i)?.kind {
        ItemKind::Primitive(p) => Some(p),
        _ => None,
    };
    drawn_lines(r.items.iter().filter_map(shape), |p| p)
}

/// Where the body begins on the way in from `p`: the first line that crosses the way, else `p` itself.
fn body_at(side: Side, p: Pt, lines: &[(Pt, Pt)]) -> f64 {
    let (from, along) = side.read(p);
    let crossed = lines.iter().filter_map(|(a, b)| {
        let ((ia, sa), (ib, sb)) = (side.read(*a), side.read(*b));
        // A line along the way in is the point's own lead.
        if (sa - sb).abs() < 1e-6 || along < sa.min(sb) - 1e-6 || along > sa.max(sb) + 1e-6 {
            return None;
        }
        let at = ia + (ib - ia) * (along - sa) / (sb - sa);
        (at >= from - 1e-6).then_some(at)
    });
    crossed.min_by(f64::total_cmp).unwrap_or(from)
}

/// The headings on `page`, derived on every draw: for each group a line and its words. `texts` are the page's derived
/// texts, whose shown labels a heading keeps clear of.
pub fn headings_on_page(doc: &Document, page: PageId, texts: &[PageText], m: &dyn Look) -> Vec<Part> {
    let has = |r: &Representation| match r.subject {
        Subject::Device(c) => matches!(r.form, Form::Symbol | Form::Drawn) && doc.connection_points_of(c).any(|(_, x)| x.heading.is_some()),
        _ => false,
    };
    let reps: BTreeSet<RepresentationId> = doc.representations_on(page).filter(|(_, r)| has(r)).map(|(id, _)| id).collect();
    if reps.is_empty() {
        return Vec::new();
    }
    let mut points: BTreeMap<RepresentationId, Vec<(ConnectionPointId, Pt)>> = BTreeMap::new();
    for (t, rep, at) in connection_point_positions(doc, page).into_iter().filter(|(_, rep, at)| reps.contains(rep) && at.is_finite()) {
        points.entry(rep).or_default().push((t, at));
    }
    // The far edges of each point's shown label.
    let mut labels: BTreeMap<(RepresentationId, ConnectionPointId), (Pt, Pt)> = BTreeMap::new();
    for t in texts.iter().filter(|t| t.shown && reps.contains(&t.text.rep)).map(|t| &t.text) {
        let TextOf::ConnectionPoint(p) = t.of else { continue };
        let w = m.width(doc, t.kind, TextStyle { height: t.height, ..m.text_style(doc, t.kind) }, &t.value);
        labels.insert((t.rep, p), crate::devices::text_place::turned_box(w, t.height, t.at, t.halign, t.valign, t.rotation));
    }
    let height = m.text_style(doc, TextKind::PointLabel).height;
    let gap = label_gap(doc, height);
    let mut out = Vec::new();
    for (rep, points) in points {
        let Some(r) = doc.representations().get(&rep) else { continue };
        let lines = lines_of(doc, r);
        let all = lines.iter().flat_map(|(a, b)| [*a, *b]).chain(points.iter().map(|(_, p)| *p));
        let far = (Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY));
        let around = all.fold(far, |(lo, hi), p| (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y))));
        let mut sides: BTreeMap<Side, Vec<(ConnectionPointId, Pt)>> = BTreeMap::new();
        for (t, at) in points {
            sides.entry(Side::of(at, around)).or_default().push((t, at));
        }
        let mut index = HEADING_INDEX;
        for (side, mut points) in sides {
            points.sort_by(|a, b| side.read(a.1).1.total_cmp(&side.read(b.1).1));
            let heading = |t: &ConnectionPointId| doc.connection_points().get(t).and_then(|x| x.heading.as_ref());
            for group in points.chunk_by(|a, b| heading(&a.0) == heading(&b.0)) {
                let (Some((first, from)), Some((_, to))) = (group.first(), group.last()) else { continue };
                let Some(words) = heading(first) else { continue };
                let past = |(t, at): &(ConnectionPointId, Pt)| {
                    let body = body_at(side, *at, &lines);
                    labels.get(&(rep, *t)).map_or(body, |(lo, hi)| body.max(side.read(*lo).0).max(side.read(*hi).0))
                };
                let into = group.iter().map(past).fold(f64::NEG_INFINITY, f64::max) + gap;
                let (from, to) = (side.read(*from).1 - PAST, side.read(*to).1 + PAST);
                let (upward, valign) = match side {
                    Side::Left => (true, VAlign::Top),
                    Side::Right => (true, VAlign::Bottom),
                    Side::Top => (false, VAlign::Top),
                    Side::Bottom => (false, VAlign::Bottom),
                };
                let text = Shape::Text {
                    kind: TextKind::PointLabel,
                    at: side.place(into + gap, (from + to) / 2.0),
                    value: words.to_string(),
                    height,
                    halign: HAlign::Center,
                    valign,
                    rotation: if upward { std::f64::consts::FRAC_PI_2 } else { 0.0 },
                };
                for shape in [Shape::Line(side.place(into, from), side.place(into, to)), text] {
                    out.push(Part { rep, index, shape, aci: None, row: None, bar: false, place: false });
                    index += 1;
                }
            }
        }
    }
    out
}
