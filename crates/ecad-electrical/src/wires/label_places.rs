//! Where a page's wire labels stand: the places tried for each along its wire, and what a place keeps clear of.
//!
//! # Semantics
//! - A label takes the first of its usual places that is clear; failing that the clear place nearest the middle of a straight of its
//!   line, on either side of it, the straight it is on first and then the longest. An inline number that has no such place on the wire
//!   stands beside it.
//! - Clear is off every symbol, continuation arrow, cable slash and text of the page, off the labels placed before it and off the
//!   other wires. With no clear place anywhere it takes the one that covers the least: of texts first, then of symbols.
//! - The free lengths of a straight are found in one look at what lies along it, so the work grows with what is near each wire and
//!   not with the page.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::look::{Look, TextKind, TextStyle};
use ecad_model::{CableId, Document, ItemKind, PageId, Primitive, Pt, RepresentationId, Subject, WireId};

use super::LABEL_CLEARANCE;
use super::label_grid::{Bbox, Grid, grown};
use super::labels::{Inline, LabelShape, reading_angle, text_box};
use super::routes::LineWires;
use crate::cables::layout::{self, CableDrawing};
use crate::devices::commands::point_heading;
use crate::devices::texts::PageText;
use crate::references::devices::table::{self, Part};

/// How far, in millimetres, a wire label keeps from another text of the page (a measured text box is a little narrower than its
/// printed letters).
const TEXT_ROOM: f64 = 0.5;
/// How far, in millimetres, a wire label keeps from the box round a symbol or a continuation arrow.
const SYMBOL_ROOM: f64 = 0.5;
/// How far, in millimetres, a wire label keeps from a cable slash: room for the core numbers drawn beside it.
const SLASH_ROOM: f64 = 2.5;
/// How far, in millimetres, an inline label's box keeps from the ends of its straight: room for the point's mark.
const INLINE_END_ROOM: f64 = 0.5;
/// The step between the places tried along a wire, millimetres, and how many are tried each way at most.
const STEP_MM: f64 = 1.0;
const STEPS: usize = 16;
/// How far, in millimetres, a destination starts from the end of its wire.
const END_ROOM: f64 = 1.0;
/// How far, in millimetres, a busbar's tag keeps from its run and from the line at its start (a feed wire).
const BUSBAR_TAG_ROOM: f64 = 1.0;
/// How far from a PLC slot's edge the labels of the wires on it start, so that they stand in one row, mm.
pub(super) const ROW_FROM: f64 = 5.0;
/// How far past the edge of what it keeps clear of a label is put, millimetres, so that rounding never makes the two touch.
const PAST_EDGE: f64 = 0.001;

/// How near two points of a cable's drawing are one, for where its texts stand.
const CABLE_TOLERANCE: f64 = 1e-6;

/// The two ends of a straight of a line.
pub(super) type Straight = (Pt, Pt);

/// Where a label stands across its wire.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    /// On the wire: an inline number.
    On,
    Above,
    Below,
    /// One text height further from the wire.
    FarAbove,
    FarBelow,
}

/// How large a label is, and how it is drawn.
#[derive(Debug, Clone)]
pub(super) struct Size {
    pub(super) w: f64,
    pub(super) h: f64,
    pub(super) shape: LabelShape,
}

/// One place for a label: its point, the box it covers there, and the straight it is on.
#[derive(Debug, Clone, Copy)]
pub(super) struct Spot {
    pub(super) at: Pt,
    pub(super) bx: Bbox,
    pub(super) straight: Straight,
    side: Side,
}

impl Spot {
    /// Whether the label is drawn on its wire here, not beside it.
    pub(super) fn is_on_wire(&self) -> bool {
        self.side == Side::On
    }

    pub(super) fn rotation(&self) -> f64 {
        reading_angle(self.straight.0, self.straight.1)
    }
}

fn middle((a, b): Straight) -> Pt {
    Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// The directions along the text on `straight`, and up from its baseline.
fn axes((a, b): Straight) -> (Pt, Pt) {
    let theta = reading_angle(a, b);
    (Pt::new(theta.cos(), theta.sin()), Pt::new(-theta.sin(), theta.cos()))
}

impl Size {
    fn inline(&self) -> Option<&Inline> {
        if let LabelShape::Inline(i) = &self.shape { Some(i) } else { None }
    }

    /// The label at `on`, a point of `straight`, on `side` of it.
    fn spot_at(&self, straight: Straight, on: Pt, side: Side) -> Spot {
        let theta = reading_angle(straight.0, straight.1);
        let (_, n) = axes(straight);
        let (g, far) = (super::gap(self.h), self.h + LABEL_CLEARANCE);
        // Below the line the baseline is a text height and a gap under it.
        let off = match side {
            Side::On => 0.0,
            Side::Above => g,
            Side::Below => -(g + self.h),
            Side::FarAbove => g + far,
            Side::FarBelow => -(g + self.h + far),
        };
        let at = Pt::new(on.x + n.x * off, on.y + n.y * off);
        let bx = match (side, self.inline()) {
            (Side::On, Some(i)) => i.footprint(at, theta),
            _ => text_box(at, theta, self.w, self.h),
        };
        Spot { at, bx, straight, side }
    }

    /// The label `shift` along `straight` from its middle.
    fn spot(&self, straight: Straight, shift: f64, side: Side) -> Spot {
        let (mid, (d, _)) = (middle(straight), axes(straight));
        self.spot_at(straight, Pt::new(mid.x + d.x * shift, mid.y + d.y * shift), side)
    }

    /// The label where a person put it, at point `on` of `straight`.
    pub(super) fn given(&self, straight: Straight, on: Pt) -> Spot {
        self.spot_at(straight, on, if self.inline().is_some() { Side::On } else { Side::Above })
    }

    /// How far from the middle of `straight` the label can slide: a text while it is beside the whole of the straight or whole beside
    /// it, one on the wire while it is whole on it. Below 0 when it has no room on the wire.
    fn slide(&self, straight: Straight, side: Side) -> f64 {
        let len = straight.0.dist(straight.1);
        match (side, self.inline()) {
            (Side::On, Some(i)) => (len - i.length) / 2.0 - INLINE_END_ROOM,
            _ => (len - self.w).abs() / 2.0,
        }
    }

    fn sides(&self) -> &'static [Side] {
        if self.inline().is_some() { &[Side::On] } else { &[Side::Above, Side::Below] }
    }

    /// The usual places on `straight`: its middle, then moved along it, above the line before below it. One on the wire stays
    /// whole on it where it has room.
    pub(super) fn usual(&self, straight: Straight) -> Vec<Spot> {
        if self.inline().is_some() {
            return shifts(self.slide(straight, Side::On)).into_iter().map(|s| self.spot(straight, s, Side::On)).collect();
        }
        self.beside(straight)
    }

    fn beside(&self, straight: Straight) -> Vec<Spot> {
        let len = straight.0.dist(straight.1);
        self.at_shifts(straight, &[0.0, 0.25 * len, -0.25 * len, 0.4 * len, -0.4 * len], [Side::Above, Side::Below])
    }

    /// The places beside `straight` taken when none along it is clear: just past either end of it, then a text height further out.
    fn further(&self, straight: Straight) -> Vec<Spot> {
        let len = straight.0.dist(straight.1);
        let past = len / 2.0 + self.w / 2.0 + LABEL_CLEARANCE;
        let mut out = self.at_shifts(straight, &[past, -past], [Side::Above, Side::Below]);
        let shifts = [0.0, 0.25 * len, -0.25 * len, 0.4 * len, -0.4 * len, past, -past];
        out.extend(self.at_shifts(straight, &shifts, [Side::FarAbove, Side::FarBelow]));
        out
    }

    fn at_shifts(&self, straight: Straight, shifts: &[f64], sides: [Side; 2]) -> Vec<Spot> {
        shifts.iter().flat_map(|s| sides.map(|side| self.spot(straight, *s, side))).collect()
    }

    /// The places of a busbar's tag on `straight`: above its start first, then a wire label's.
    pub(super) fn busbar(&self, straight: Straight) -> Vec<Spot> {
        let ((a, b), (d, n)) = (straight, axes(straight));
        let start = if (b.x - a.x) * d.x + (b.y - a.y) * d.y >= 0.0 { a } else { b };
        let along = self.w / 2.0 + BUSBAR_TAG_ROOM;
        let on = Pt::new(start.x + d.x * along + n.x * BUSBAR_TAG_ROOM, start.y + d.y * along + n.y * BUSBAR_TAG_ROOM);
        let mut out = vec![self.spot_at(straight, on, Side::Above)];
        out.extend(self.usual(straight));
        out
    }

    /// The places of a destination on `straight`, whose first point is the wire's end: beside the line at that end, then further
    /// in along it.
    pub(super) fn at_end(&self, straight: Straight) -> Vec<Spot> {
        let (a, b) = straight;
        let len = a.dist(b);
        let d = Pt::new((b.x - a.x) / len, (b.y - a.y) / len);
        let mut out = Vec::new();
        for step in 0..6 {
            let s = END_ROOM + self.w / 2.0 + f64::from(step) * (self.h + LABEL_CLEARANCE);
            // Past the segment it would read as the next one's.
            if step > 0 && s + self.w / 2.0 > len {
                break;
            }
            out.extend([Side::Above, Side::Below].map(|side| self.spot_at(straight, Pt::new(a.x + d.x * s, a.y + d.y * s), side)));
        }
        out
    }

    /// Whether the label has room in the row of the slot its wire leaves at `end` towards `inner`.
    pub(super) fn fits_row(&self, (end, inner): Straight) -> bool {
        ROW_FROM + self.shape.along(self.w) <= end.dist(inner)
    }

    /// The places in the row of the slot its wire leaves at `end` towards `inner`: at the row's distance from the slot, beside the
    /// wire, then on its other side; an inline number on the wire itself.
    pub(super) fn in_row(&self, (end, inner): Straight) -> Vec<Spot> {
        let up = if inner.y > end.y { 1.0 } else { -1.0 };
        let on = Pt::new(end.x, end.y + up * (ROW_FROM + self.shape.along(self.w) / 2.0));
        self.sides().iter().map(|side| self.spot_at((end, inner), on, *side)).collect()
    }
}

/// How far from the middle of a straight a label is tried, nearest first, up to `most` each way.
fn shifts(most: f64) -> Vec<f64> {
    let most = most.max(0.0);
    let steps = ((most / STEP_MM).ceil() as usize).min(STEPS);
    let each = (1..=steps).flat_map(|k| [1.0, -1.0].map(|way| way * most * k as f64 / steps as f64));
    std::iter::once(0.0).chain(each).collect()
}

/// The area two boxes share.
fn overlap_area(a: &Bbox, b: &Bbox) -> f64 {
    count();
    let w = a.1.x.min(b.1.x) - a.0.x.max(b.0.x);
    let h = a.1.y.min(b.1.y) - a.0.y.max(b.0.y);
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

fn count() {
    #[cfg(feature = "test-counts")]
    crate::dev::count_box();
}

fn boxes_meet(a: &Bbox, b: &Bbox, clearance: f64) -> bool {
    count();
    a.0.x < b.1.x + clearance && b.0.x < a.1.x + clearance && a.0.y < b.1.y + clearance && b.0.y < a.1.y + clearance
}

/// The box round segment `p`-`q`.
fn box_of(p: Pt, q: Pt) -> Bbox {
    (Pt::new(p.x.min(q.x), p.y.min(q.y)), Pt::new(p.x.max(q.x), p.y.max(q.y)))
}

/// Whether segment `p`-`q` comes within `clearance` of box `b` (its own box test, then the
/// segment sampled: labels are short, so a few samples are enough).
fn segment_meets(b: &Bbox, p: Pt, q: Pt, clearance: f64) -> bool {
    let grown = grown(b, clearance);
    if !boxes_meet(&grown, &box_of(p, q), 0.0) {
        return false;
    }
    let len = p.dist(q);
    let steps = ((len / 0.5).ceil() as usize).clamp(1, 2_000);
    (0..=steps).any(|i| {
        let t = i as f64 / steps as f64;
        let x = Pt::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t);
        x.x >= grown.0.x && x.x <= grown.1.x && x.y >= grown.0.y && x.y <= grown.1.y
    })
}

/// The box round the part of segment `p`-`q` within `clearance` of `strip`, grown by it.
fn part_near(strip: &Bbox, p: Pt, q: Pt, clearance: f64) -> Option<Bbox> {
    count();
    let (lo, hi) = grown(strip, clearance + PAST_EDGE);
    let (from, to) = crate::cables::layout::inside_interval(p, q, lo, hi)?;
    let on = |t: f64| Pt::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t);
    Some(grown(&box_of(on(from), on(to)), clearance))
}

/// What a page's wire labels keep clear of besides each other.
pub(super) struct Near<'a> {
    routes: &'a [(RepresentationId, WireId, Vec<Pt>)],
    /// The page's line segments, each with the number of its line in `routes`.
    segments: Grid<(usize, Pt, Pt)>,
    texts: Grid<Bbox>,
    /// Cable slashes, with their core numbers beside them.
    slashes: Grid<(Pt, Pt)>,
    /// The symbols, continuation arrows among them.
    symbols: Grid<Bbox>,
}

/// What a caller that draws a page has worked out of it already, which its wire labels keep clear of; what is `None` is worked out
/// again.
#[derive(Debug, Default, Clone, Copy)]
pub struct Drawn<'a> {
    /// The symbols' tags and point labels ([`crate::devices::texts::all_texts_measured`]).
    pub texts: Option<&'a [PageText]>,
    /// The references and contact tables ([`crate::references::devices::table::parts_on_page_measured`]).
    pub references: Option<&'a [Part]>,
    /// The headings over points ([`crate::devices::commands::point_heading::headings_on_page`]).
    pub headings: Option<&'a [Part]>,
    /// The cables as the page shows them ([`crate::cables::layout::cables_drawn`]).
    pub cables: Option<&'a BTreeMap<CableId, CableDrawing>>,
}

// The tests need the boxes to meet within the clearance, so looking only at what is filed near the box grown by it finds
// everything that could touch.
impl<'a> Near<'a> {
    /// What is drawn on `page`, whose lines are `routes` and stand for the wires `lines`.
    pub(super) fn new(
        doc: &Document, lines: &LineWires<'_>, page: PageId, routes: &'a [(RepresentationId, WireId, Vec<Pt>)], drawn: Drawn<'_>, m: &dyn Look,
    ) -> Near<'a> {
        let mut near = Near { routes, segments: Grid::default(), texts: Grid::default(), slashes: Grid::default(), symbols: Grid::default() };
        for (k, (_, _, v)) in routes.iter().enumerate() {
            for s in v.windows(2) {
                if let (Some(p), Some(q)) = (s.first(), s.get(1)) {
                    near.segments.insert(box_of(*p, *q), (k, *p, *q));
                }
            }
        }
        // The page's other texts, all placed without looking at wire labels, so this never goes round in a circle.
        for bx in texts_on(doc, lines, page, drawn, m).into_iter().filter(|b| b.0.is_finite() && b.1.is_finite()) {
            near.texts.insert(bx, bx);
        }
        for (_, r) in doc.representations_on(page) {
            if matches!(r.subject, Subject::Cable(_)) {
                for i in &r.items {
                    if let Some(ItemKind::Primitive(Primitive::Line { a, b })) = doc.items().get(i).map(|x| &x.kind) {
                        near.slashes.insert(box_of(*a, *b), (*a, *b));
                    }
                }
            } else if r.form == ecad_model::Form::Symbol {
                let drawn = crate::devices::tags::rep_definition(doc, r).and_then(|(def, pl)| crate::devices::texts::placed_box(def, &pl));
                if let Some(bx) = drawn {
                    near.symbols.insert(bx, bx);
                }
            }
        }
        near
    }

    fn is_clear_of_texts(&self, bx: &Bbox) -> bool {
        !self.texts.any_near(&grown(bx, TEXT_ROOM), |q| boxes_meet(bx, q, TEXT_ROOM))
    }

    fn is_line_of(&self, k: usize, rep: RepresentationId) -> bool {
        self.routes.get(k).is_some_and(|(r, _, _)| *r == rep)
    }

    /// Clear of every line but that of `rep`.
    fn is_clear_of_wires(&self, bx: &Bbox, rep: RepresentationId) -> bool {
        let room = LABEL_CLEARANCE / 2.0;
        !self.segments.any_near(&grown(bx, room), |(k, p, q)| !self.is_line_of(*k, rep) && segment_meets(bx, *p, *q, room))
    }

    /// Off the line of `rep` itself, which a text beside one straight of it can reach at a corner.
    fn is_off_own_line(&self, bx: &Bbox, rep: RepresentationId) -> bool {
        !self.segments.any_near(bx, |(k, p, q)| self.is_line_of(*k, rep) && segment_meets(bx, *p, *q, 0.0))
    }

    fn is_clear_of_slashes(&self, bx: &Bbox) -> bool {
        !self.slashes.any_near(&grown(bx, SLASH_ROOM), |(p, q)| segment_meets(bx, *p, *q, SLASH_ROOM))
    }

    fn is_clear_of_symbols(&self, bx: &Bbox) -> bool {
        !self.symbols.any_near(&grown(bx, SYMBOL_ROOM), |q| boxes_meet(bx, q, SYMBOL_ROOM))
    }

    /// Clear of all of these but the other wires.
    fn is_clear_but_of_wires(&self, bx: &Bbox, off_symbols: bool) -> bool {
        self.is_clear_of_texts(bx) && self.is_clear_of_slashes(bx) && (!off_symbols || self.is_clear_of_symbols(bx))
    }

    /// Clear of all of these, for a label on the line of `rep`.
    fn is_clear(&self, bx: &Bbox, rep: RepresentationId, off_symbols: bool) -> bool {
        self.is_clear_but_of_wires(bx, off_symbols) && self.is_clear_of_wires(bx, rep)
    }

    /// What lies in `strip`, each with the room a label of the line of `rep` keeps from it.
    fn in_strip(&self, strip: &Bbox, rep: RepresentationId, side: Side) -> Vec<Bbox> {
        let mut out: Vec<Bbox> = self.texts.near(&grown(strip, TEXT_ROOM)).into_iter().map(|q| grown(q, TEXT_ROOM)).collect();
        out.extend(self.symbols.near(&grown(strip, SYMBOL_ROOM)).into_iter().map(|q| grown(q, SYMBOL_ROOM)));
        let wires = self.segments.near(&grown(strip, LABEL_CLEARANCE / 2.0));
        out.extend(wires.into_iter().filter_map(|(k, p, q)| match self.is_line_of(*k, rep) {
            true if side == Side::On => None,
            true => part_near(strip, *p, *q, 0.0),
            false => part_near(strip, *p, *q, LABEL_CLEARANCE / 2.0),
        }));
        out.extend(self.slashes.near(&grown(strip, SLASH_ROOM)).into_iter().filter_map(|(p, q)| part_near(strip, *p, *q, SLASH_ROOM)));
        out.retain(|q| boxes_meet(strip, q, 0.0));
        out
    }
}

/// The boxes of the texts of `page` but its wire labels.
fn texts_on(doc: &Document, lines: &LineWires<'_>, page: PageId, drawn: Drawn<'_>, m: &dyn Look) -> Vec<Bbox> {
    let mut out = written_on(doc, page, m);
    // Where a contact, a coil and an arrow go on, contact tables, and headings over points; tags, point labels and names.
    let references = drawn.references.map_or_else(|| table::parts_on_page_measured(doc, page, m).into(), Cow::Borrowed);
    let texts = drawn.texts.map_or_else(|| crate::devices::texts::texts_beside(doc, page, None, &references, m).into(), Cow::Borrowed);
    out.extend(texts.iter().filter(|t| t.shown).map(|t| crate::devices::text_place::drawn_box(doc, &t.text, m)));
    let headings = drawn.headings.map_or_else(|| point_heading::headings_on_page(doc, page, &texts, m).into(), Cow::Borrowed);
    out.extend(references.iter().chain(headings.iter()).filter_map(|part| part_box(doc, part, m)));
    // A cable's tag, its cores' labels and its references.
    let measure = |text: &str| m.stroke_width(text, 1.0);
    let cables = drawn
        .cables
        .map_or_else(|| Cow::Owned(layout::cables_drawn(doc, lines, page, &BTreeSet::new(), CABLE_TOLERANCE, &measure, m).0), Cow::Borrowed);
    out.extend(cables.values().flat_map(|c| &c.parts).filter_map(|part| match &part.shape {
        layout::Shape::Text { at, rotation, value } => {
            let kind = if part.role == layout::Role::ReferenceText { TextKind::Reference } else { TextKind::CableText };
            let h = m.text_style(doc, kind).height;
            Some(turned(*at, *rotation, (0.0, 0.0), measure(value) * h, h))
        }
        _ => None,
    }));
    out
}

/// The box round `part` when it is a text.
pub(crate) fn part_box(doc: &Document, part: &Part, m: &dyn Look) -> Option<Bbox> {
    let table::Shape::Text { kind, at, value, height, halign, valign, rotation } = &part.shape else { return None };
    let w = m.width(doc, *kind, TextStyle { height: *height, ..m.text_style(doc, *kind) }, value);
    let x = match halign {
        table::HAlign::Left => 0.0,
        table::HAlign::Center => -w / 2.0,
        table::HAlign::Right => -w,
    };
    let y = match valign {
        table::VAlign::Baseline | table::VAlign::Bottom => 0.0,
        table::VAlign::Middle => -height / 2.0,
        table::VAlign::Top => -height,
    };
    Some(turned(*at, *rotation, (x, y), w, *height))
}

/// The box round a text `w` long and `h` high whose lower left corner is `from` its point `at`, turned `rotation` about it.
fn turned(at: Pt, rotation: f64, from: (f64, f64), w: f64, h: f64) -> Bbox {
    let (s, c) = rotation.sin_cos();
    let corner = |x: f64, y: f64| Pt::new(at.x + x * c - y * s, at.y + x * s + y * c);
    let (x, y) = from;
    crate::panel::labels::around(&[corner(x, y), corner(x + w, y), corner(x, y + h), corner(x + w, y + h)])
}

/// The boxes of the texts written on `page` itself: its location boxes' labels and what a person drafted.
pub(crate) fn written_on(doc: &Document, page: PageId, m: &dyn Look) -> Vec<Bbox> {
    let style = m.text_style(doc, TextKind::LocationLabel);
    let labels = crate::locations::labels_on_page(doc, page).into_iter().map(|l| {
        let w = m.width(doc, TextKind::LocationLabel, style, &l.text);
        crate::devices::text_place::turned_box(w, style.height, l.at, l.halign, l.valign, l.rotation)
    });
    labels.chain(crate::panel::notes::drafted_texts(doc, page)).collect()
}

/// A label to place.
pub(super) struct Wanted {
    pub(super) rep: RepresentationId,
    pub(super) size: Size,
    /// The places tried first, in order.
    pub(super) first: Vec<Spot>,
    /// The straights it may slide along when none of those is clear, its own first; none for one that has only those places.
    pub(super) straights: Vec<Straight>,
    /// Whether it stays off symbols: all but where a wire goes, which is written at the symbol when it has no place off them.
    pub(super) off_symbols: bool,
}

/// A label placed, and whether the program may put it elsewhere on its straight.
struct Label {
    rep: RepresentationId,
    size: Size,
    spot: Spot,
    may_move: bool,
}

/// The labels placed so far, by their number.
#[derive(Default)]
pub(super) struct Placed {
    labels: Vec<Label>,
    /// Their numbers by cell; a label that moved is filed at its old place too.
    cells: Grid<usize>,
}

/// Where a label goes, and the labels that make way for it, each with its new place.
type Found = (Spot, Vec<(usize, Spot)>);

impl Placed {
    /// Place label `wanted`: where it goes, and the labels that moved for it with their new points. None when it has no place at all.
    pub(super) fn place(&mut self, wanted: &Wanted, may_move: impl Fn(&Spot) -> bool, near: &Near<'_>) -> Option<(Spot, Vec<(usize, Pt)>)> {
        let (spot, moved) = self.find(wanted, near)?;
        for (k, to) in &moved {
            if let Some(l) = self.labels.get_mut(*k) {
                l.spot = *to;
                self.cells.insert(to.bx, *k);
            }
        }
        self.labels.push(Label { rep: wanted.rep, size: wanted.size.clone(), spot, may_move: may_move(&spot) });
        self.cells.insert(spot.bx, self.labels.len() - 1);
        Some((spot, moved.into_iter().map(|(k, to)| (k, to.at)).collect()))
    }

    fn find(&self, wanted: &Wanted, near: &Near<'_>) -> Option<Found> {
        let clear = |s: &&Spot| near.is_clear(&s.bx, wanted.rep, wanted.off_symbols) && self.is_clear(&s.bx, None);
        let alone = |s: Spot| (s, Vec::new());
        let off_all = |s: &&Spot| near.is_clear_of_symbols(&s.bx) && clear(s);
        if let Some(s) = wanted.first.iter().find(off_all).or_else(|| wanted.first.iter().find(clear)) {
            return Some(alone(*s));
        }
        let mut tried = wanted.first.clone();
        if let Some(own) = wanted.straights.first() {
            if wanted.size.inline().is_some() {
                let on = wanted.straights.iter().find_map(|s| self.free_along(wanted, *s, &[Side::On], near)).map(alone);
                // On its wire over another wire, before beside it.
                let over_a_wire = |s: &&Spot| near.is_clear_but_of_wires(&s.bx, wanted.off_symbols) && self.is_clear(&s.bx, None);
                let on = on.or_else(|| self.make_room(wanted, near)).or_else(|| wanted.first.iter().find(over_a_wire).map(|s| alone(*s)));
                if on.is_some() {
                    return on;
                }
                let beside = wanted.size.beside(*own);
                if let Some(s) = beside.iter().find(clear) {
                    return Some(alone(*s));
                }
                tried.extend(beside);
            }
            if let Some(s) = wanted.straights.iter().find_map(|s| self.free_along(wanted, *s, &[Side::Above, Side::Below], near)) {
                return Some(alone(s));
            }
            let further = wanted.size.further(*own);
            if let Some(s) = further.iter().find(clear) {
                return Some(alone(*s));
            }
            if let Some(s) = self.free_along(wanted, *own, &[Side::FarAbove, Side::FarBelow], near) {
                return Some(alone(s));
            }
            tried.extend(further);
            tried.extend(wanted.straights.iter().skip(1).flat_map(|s| wanted.size.usual(*s)));
        }
        // Nowhere clear: the place that covers the least.
        let covers = |s: &Spot| self.covered(&s.bx, wanted, near);
        let less = |x: &Cover, y: &Cover| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.total_cmp(&y.2)).then(x.3.cmp(&y.3));
        tried.into_iter().map(|s| (covers(&s), s)).min_by(|x, y| less(&x.0, &y.0)).map(|(_, s)| alone(s))
    }

    /// The clear place on `straight`, on one of `sides`, nearest its middle.
    fn free_along(&self, wanted: &Wanted, straight: Straight, sides: &[Side], near: &Near<'_>) -> Option<Spot> {
        let size = &wanted.size;
        let (d, _) = axes(straight);
        // How far a box reaches along the straight, from the page's origin.
        let reach = |b: &Bbox| {
            let ends = [b.0, Pt::new(b.0.x, b.1.y), b.1, Pt::new(b.1.x, b.0.y)].map(|p| p.x * d.x + p.y * d.y);
            (ends.iter().copied().fold(f64::INFINITY, f64::min), ends.iter().copied().fold(f64::NEG_INFINITY, f64::max))
        };
        let mut open: Vec<(f64, Spot)> = Vec::new();
        for side in sides {
            let most = size.slide(straight, *side);
            let mid = size.spot(straight, 0.0, *side);
            if !(most >= 0.0 && mid.at.is_finite()) {
                continue;
            }
            let (from, to) = (size.spot(straight, -most, *side).bx, size.spot(straight, most, *side).bx);
            let strip = (Pt::new(from.0.x.min(to.0.x), from.0.y.min(to.0.y)), Pt::new(from.1.x.max(to.1.x), from.1.y.max(to.1.y)));
            let mut taken = near.in_strip(&strip, wanted.rep, *side);
            taken.extend(self.near(&grown(&strip, LABEL_CLEARANCE)).map(|(_, l)| grown(&l.spot.bx, LABEL_CLEARANCE)));
            taken.retain(|q| boxes_meet(&strip, q, 0.0));
            let (lo, hi) = reach(&mid.bx);
            // The shifts at which the label would meet each, from the first to the last; between them it is free.
            let mut closed: Vec<(f64, f64)> = taken.iter().map(reach).map(|(a, b)| (a - hi - PAST_EDGE, b - lo + PAST_EDGE)).collect();
            closed.sort_by(|x, y| x.0.total_cmp(&y.0));
            closed.push((f64::INFINITY, f64::INFINITY));
            let mut start = -most;
            for (a, b) in closed {
                let end = a.min(most);
                if start <= end {
                    let shift = 0.0_f64.clamp(start, end);
                    open.push((shift.abs(), size.spot(straight, shift, *side)));
                }
                start = start.max(b);
            }
        }
        open.sort_by(|x, y| x.0.total_cmp(&y.0));
        let clear = |s: &Spot| {
            near.is_clear(&s.bx, wanted.rep, wanted.off_symbols)
                && self.is_clear(&s.bx, None)
                && (s.is_on_wire() || near.is_off_own_line(&s.bx, wanted.rep))
        };
        open.into_iter().map(|(_, s)| s).find(clear)
    }

    /// What box `bx` covers.
    fn covered(&self, bx: &Bbox, wanted: &Wanted, near: &Near<'_>) -> Cover {
        let wide = grown(bx, LABEL_CLEARANCE);
        let labels: f64 = self.near(&wide).map(|(_, l)| overlap_area(&wide, &l.spot.bx)).sum();
        let room = grown(bx, TEXT_ROOM);
        let texts: f64 = near.texts.near(&room).into_iter().map(|q| overlap_area(&room, q)).sum();
        let symbols: f64 = if wanted.off_symbols { near.symbols.near(bx).into_iter().map(|q| overlap_area(bx, q)).sum() } else { 0.0 };
        (labels + texts, !near.is_clear_of_slashes(bx), symbols, !near.is_clear_of_wires(bx, wanted.rep))
    }

    fn near(&self, bx: &Bbox) -> impl Iterator<Item = (usize, &Label)> + '_ {
        let mut found: Vec<usize> = self.cells.near(bx).into_iter().copied().collect();
        found.sort_unstable();
        found.dedup();
        found.into_iter().filter_map(|k| Some((k, self.labels.get(k)?)))
    }

    /// The labels too near box `bx`, but label `but`.
    fn meeting(&self, bx: &Bbox, but: Option<usize>) -> Vec<usize> {
        let near = self.near(&grown(bx, LABEL_CLEARANCE)).filter(|(k, l)| Some(*k) != but && boxes_meet(bx, &l.spot.bx, LABEL_CLEARANCE));
        near.map(|(k, _)| k).collect()
    }

    fn is_clear(&self, bx: &Bbox, but: Option<usize>) -> bool {
        self.meeting(bx, but).is_empty()
    }

    /// A first place of `wanted` that the labels in it can make way for along their own wires, with the least of moving; none when
    /// there is no such place.
    fn make_room(&self, wanted: &Wanted, near: &Near<'_>) -> Option<Found> {
        let mut best: Option<(f64, Found)> = None;
        for spot in wanted.first.iter().filter(|s| near.is_clear(&s.bx, wanted.rep, wanted.off_symbols)) {
            let mut moved: Vec<(usize, Spot)> = Vec::new();
            let mut cost = 0.0;
            let all = self.meeting(&spot.bx, None).into_iter().all(|k| match self.way_for(k, &spot.bx, &moved, near) {
                Some((by, to)) => {
                    cost += by;
                    moved.push((k, to));
                    true
                }
                None => false,
            });
            if all && best.as_ref().is_none_or(|(least, _)| cost < *least) {
                best = Some((cost, (*spot, moved)));
            }
        }
        best.map(|(_, found)| found)
    }

    /// The nearest place on its straight that label `k` can move to, on either side of it, clear of everything, of the label to come in
    /// `box_of_it` and of what has `moved`; and how far that is.
    fn way_for(&self, k: usize, box_of_it: &Bbox, moved: &[(usize, Spot)], near: &Near<'_>) -> Option<(f64, Spot)> {
        let label = self.labels.get(k).filter(|l| l.may_move)?;
        let straight = label.spot.straight;
        let sides: &[Side] = if label.spot.is_on_wire() { &[Side::On] } else { &[Side::Above, Side::Below] };
        let now = middle(label.spot.bx);
        // At the steps along the wire, and as near its ends as the symbols there leave room for.
        let tried = |side: Side| {
            let most = label.size.slide(straight, side);
            let end = (most - SYMBOL_ROOM - PAST_EDGE).max(0.0);
            shifts(most).into_iter().chain([end, -end])
        };
        let places = sides.iter().flat_map(|side| tried(*side).map(|s| label.size.spot(straight, s, *side)));
        let mut places: Vec<(f64, Spot)> = places.map(|s| (middle(s.bx).dist(now), s)).collect();
        places.sort_by(|x, y| x.0.total_cmp(&y.0));
        places.into_iter().find(|(_, s)| {
            !boxes_meet(&s.bx, box_of_it, LABEL_CLEARANCE)
                && moved.iter().all(|(_, m)| !boxes_meet(&s.bx, &m.bx, LABEL_CLEARANCE))
                && self.meeting(&s.bx, Some(k)).into_iter().all(|o| moved.iter().any(|(m, _)| *m == o))
                && near.is_clear(&s.bx, label.rep, true)
        })
    }
}

/// What a place covers: of texts, mm²; whether it is on a cable slash; of symbols, mm²; whether it is on another wire.
type Cover = (f64, bool, f64, bool);
