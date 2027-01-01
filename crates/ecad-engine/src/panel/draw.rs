//! A panel layout page drawn from the records, never stored: its views at the page's scale with
//! their captions and overall dimensions, rails, trunking runs, cut-outs, dimensions and footprints, on the
//! locked layer [`LAYER`], and their labels on [`LABEL_LAYER`]. A panel laid out by hand and one from 3D are drawn alike.
//! Every part is ink and prints; a footprint with no size is drawn in the missing-data colour and a dimension that lost an
//! end in the orphan colour.
//!
//! # Semantics
//! - Positions come from [`ecad_electrical::panel::layout`] (face millimetres to the page) and the outlines
//!   from [`ecad_electrical::panel::geometry`]; a footprint's outline is its device's datasheet size and shape, read
//!   when the page is drawn, so typing a size redraws it with no other op.
//! - What stands further out covers what is behind it: the faces come first, then rails, then trunking runs, each a blank area with its hatch on it, then the
//!   devices, the one furthest back first, each a blank area in its outline with its lines on it. How far out a device stands is what
//!   3D said, else its datasheet depth; one with neither is behind the others, and equal ones stand in ID order. Cut-outs come after the
//!   devices, so that their dashes say what lies under one; dimensions, busbars, labels and notes after them, so nothing covers those.
//! - A hole in a door or wall is drawn on the other side too, mirrored, with the tag of the device in it. Nothing else shows through.
//! - A device or face with a picture from 3D ([`super::views`]) is drawn with it, at its true size, and one without as a
//!   rectangle of its size, or, for a device with a shape, as that ([`ecad_electrical::panel::shape`]). The page's Device detail says whether a picture's inner lines are drawn: Automatic draws them down to 1:5. An outline
//!   from the side has none.
//! - A trunking run or a cut-out the page fills ([`ecad_model::PanelLooks`]) has the fill at its own place in the drawing, so it covers what
//!   came before it and nothing that comes after. A cut-out's fill comes right after the faces, under the rails, trunking and devices. What
//!   the page puts in front comes after the devices, what it puts behind right after the faces. Each text over a fill stands on a
//!   blank patch ([`clear::patch_fills`]).
//! - A tag stands on a blank patch of its device, clear of every line seen there, else beside it with a leader line to its
//!   outline ([`super::patch`]); the same for a rectangle and a picture.
//! - A depth view shows the cabinet cut open from one side ([`super::depth`]).
//! - A page of one face that dimensions its holes is a drilling drawing ([`super::holes`]): the face with its holes alone.
//! - Each part names what it draws ([`PanelObject`]), so a pick on it finds the face, item, footprint or label.
//! - A label placed by hand is drawn there; the others are placed round it on every draw, inline ones first, so where they
//!   stand is never read back from the page.
//! - Paper sizes (offsets, ticks, hatch pitch) are paper millimetres, the same at every scale.
//!
//! The tokens are the Panel layout section of `docs/reference/tokens.md`.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{Common, Entity, EntityKind, EntityStore, HAlign, Handle, Lineweight, Text, VAlign, Wipeout};
use ecad_canvas::geom::{Vec2, Vec3};
use ecad_electrical::checks::{Fill, Sentence};
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::panel::geometry::{Rect, footprint_rect, item_point, item_rect, on_device, plate_views};
use ecad_electrical::panel::layout::{FaceLayout, HeightAt, layout};
use ecad_electrical::panel::notes::NOTE_LINE;
use ecad_electrical::panel::part_view::PartView;
use ecad_electrical::panel::patch::{Block, Front, tag_place};
use ecad_electrical::panel::terminals;
use ecad_electrical::panel::with_item;
use ecad_electrical::panel::{
    BusbarSpan, Footprint, anchor_point, dimension_text, face_title, footprint_area, footprint_size, footprints, hole, leader_box, run_front, stands,
};
use ecad_model::geometry::units::number_text;
use ecad_model::look::TextKind;
use ecad_model::objects::panel::{Axis, CutOutShape, DepthFrom, Face, FacePt, ItemPoint, PanelItemKind, QuarterTurn, Size2, View};
use ecad_model::{
    DeviceEdge, DeviceId, Document, Enclosure, EnclosureId, ItemFill, ItemLook, PageId, PageKind, PanelItemId, Primitive, Pt, RepresentationId,
    ShapeFill,
};

use ecad_electrical::panel::commands::labelled_box;
use ecad_electrical::panel::labels::{self, Box2};
use ecad_electrical::reports::Owner;
use ecad_electrical::wires::label_grid::Grid;
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, Offset, PanelLabels};

use super::clear::{self, Drawn, Seen};
use super::views::{Seat, Views};
use crate::convert::{fill_to, kind_for_primitive};
use crate::styles::draw::{DrawApply, DrawStyles, width_in};

use ecad_electrical::defaults::lines::Stroke;
pub use ecad_electrical::panel::{LABEL_LAYER, LAYER};

pub use ecad_electrical::panel::layout::{CAPTION_OFFSET, OVERALL_OFFSET, TICK};
/// The turn of a text along an upright line, radians: read from the right of the page.
pub(super) const UPWARDS: f64 = std::f64::consts::FRAC_PI_2;
/// The room a tag keeps to every line on its device, in text heights: what it looks for first, and the least.
const TAG_ROOM: [f64; 2] = [0.5, 0.2];

/// What a part of a panel layout page draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanelObject {
    /// A face's outline, caption and overall dimensions.
    Face(EnclosureId, Face),
    /// The outline of the cabinet, its plate and its door in a depth view, with the caption and the dimensions.
    Depth(EnclosureId, DepthFrom),
    /// A rail, trunking run, cut-out or dimension.
    Item(PanelItemId),
    /// A device's footprint, with its hole.
    Footprint(RepresentationId),
    /// A label: a device's tag or a BOM ref, with its line and circle.
    Label(LabelKey),
    /// A shape of a page's background drawing, by underlay: drawn from the kept DXF.
    Underlay(ecad_model::UnderlayId),
}

impl PanelObject {
    /// The footprint it is, or labels.
    pub fn footprint(self) -> Option<RepresentationId> {
        match self {
            PanelObject::Footprint(r) | PanelObject::Label(LabelKey { of: Labelled::Footprint(r), .. }) => Some(r),
            _ => None,
        }
    }

    /// The device it is, or labels: a footprint's, or a laid busbar.
    pub fn device(self, doc: &Document) -> Option<DeviceId> {
        match self {
            PanelObject::Item(i) | PanelObject::Label(LabelKey { of: Labelled::Item(i), .. }) => doc.panel_items().get(&i)?.busbar(),
            _ => match doc.representations().get(&self.footprint()?)?.subject {
                ecad_model::Subject::Device(d) => Some(d),
                _ => None,
            },
        }
    }
}

/// The colour a part is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// `sheet.ink` (ByLayer).
    Ink,
    /// `sheet.ink_2`.
    Ink2,
    /// `sheet.missing_data`: a footprint with no size.
    Missing,
    /// `ecad.orphan`: a dimension that lost an end.
    Orphan,
}

/// One line, circle, text or blank area of a panel layout page.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelPart {
    pub of: PanelObject,
    pub kind: EntityKind,
    pub weight: Stroke,
    pub linetype: &'static str,
    pub tone: Tone,
    /// A text's kind, whose style it takes.
    pub text: Option<TextKind>,
}

/// Draws the parts of one object in one view, in that view's millimetres.
pub(super) struct Pen<'a> {
    pub(super) l: &'a FaceLayout,
    pub(super) draw: &'a DrawStyles,
    pub(super) on: View,
    pub(super) of: PanelObject,
    pub(super) out: &'a mut Vec<PanelPart>,
}

pub(super) const CONTINUOUS: &str = "Continuous";
/// Patterns short enough to show on a hole 22 mm across and on a piece of rail between two devices, at any scale.
pub(super) const DASHED: &str = ecad_model::palette::line::DASHED;
const DASHDOT: &str = ecad_model::palette::line::DASHDOT;

impl Pen<'_> {
    /// Paper millimetres `mm` in face millimetres.
    pub(super) fn on_face(&self, mm: f64) -> f64 {
        mm * self.l.scale.n()
    }

    fn pt(&self, p: FacePt) -> Option<Pt> {
        self.l.view_to_page(self.on, p)
    }

    fn push(&mut self, kind: EntityKind, weight: Stroke, linetype: &'static str, tone: Tone, text: Option<TextKind>) {
        self.out.push(PanelPart { of: self.of, kind, weight, linetype, tone, text });
    }

    pub(super) fn line(&mut self, a: FacePt, b: FacePt, weight: Stroke, linetype: &'static str, tone: Tone) {
        let (Some(a), Some(b)) = (self.pt(a), self.pt(b)) else { return };
        self.push(kind_for_primitive(&Primitive::Line { a, b }), weight, linetype, tone, None);
    }

    pub(super) fn rect(&mut self, r: &Rect, weight: Stroke, linetype: &'static str, tone: Tone) {
        let corners = [FacePt::new(r.x0, r.y0), FacePt::new(r.x1, r.y0), FacePt::new(r.x1, r.y1), FacePt::new(r.x0, r.y1)];
        self.closed(corners.into_iter(), weight, linetype, tone);
    }

    /// The closed path through `corners`.
    pub(super) fn closed(&mut self, corners: impl Iterator<Item = FacePt>, weight: Stroke, linetype: &'static str, tone: Tone) {
        let Some(vertices) = corners.map(|c| self.pt(c)).collect::<Option<Vec<Pt>>>() else { return };
        self.push(
            kind_for_primitive(&Primitive::Polyline { vertices, closed: true, bulges: ecad_model::Bulges::STRAIGHT }),
            weight,
            linetype,
            tone,
            None,
        );
    }

    /// Draws `outline`, one closed shape, filled with `fill`.
    fn filled(&mut self, fill: ShapeFill, outline: impl FnOnce(&mut Self)) {
        let at = self.out.len();
        outline(self);
        if let Some(p) = self.out.get_mut(at) {
            p.kind.set_fill(Some(fill_to(fill, true)));
        }
    }

    /// Hides what is drawn so far in `r`.
    pub(super) fn blank(&mut self, r: &Rect) {
        let Some((lo, hi)) = self.l.view_box(self.on, r) else { return };
        let corners = [(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)].map(|(x, y)| Vec2::new(x, y));
        let area = Wipeout { line: false, ..Wipeout::new(corners.to_vec()) };
        self.push(EntityKind::Wipeout(area), Stroke::Fine, CONTINUOUS, Tone::Ink, None);
    }

    /// The picture `view` with its middle at `at`: its outline `weight` thick, blank inside when it `covers` what is behind
    /// it, and with `lines` the lines seen on it.
    fn picture(&mut self, view: &PartView, at: FacePt, turn: QuarterTurn, weight: Stroke, covers: bool, lines: bool) {
        let mirrored = self.on == View::Face(Face::DoorInside) && matches!(self.of, PanelObject::Face(..));
        let Some(at) = self.pt(at) else { return };
        self.seated(&Seat { view, at, turn, mirrored, unit: self.l.face(0.01) }, weight, covers, lines);
    }

    /// A device's outline from the side, `mirrored` or as it is, with its middle at `at`; blank inside when it `covers` what is behind it.
    pub(super) fn side(&mut self, view: &PartView, at: FacePt, mirrored: bool, covers: bool) {
        let Some(at) = self.pt(at) else { return };
        self.seated(&Seat { view, at, turn: QuarterTurn::R0, mirrored, unit: self.l.face(0.01) }, Stroke::Medium, covers, false);
    }

    fn seated(&mut self, seat: &Seat<'_>, weight: Stroke, covers: bool, lines: bool) {
        let areas: Vec<Wipeout> = seat.areas().collect();
        if covers {
            for a in &areas {
                self.push(EntityKind::Wipeout(a.clone()), Stroke::Fine, CONTINUOUS, Tone::Ink, None);
            }
        }
        for kind in seat.lines().filter(|_| lines) {
            self.push(kind, Stroke::Fine, CONTINUOUS, Tone::Ink, None);
        }
        for o in areas.iter().flat_map(Wipeout::outlines) {
            self.push(o.line(), weight, CONTINUOUS, Tone::Ink, None);
        }
    }

    pub(super) fn circle(&mut self, c: FacePt, diameter: f64, weight: Stroke, linetype: &'static str, tone: Tone) {
        let Some(center) = self.pt(c) else { return };
        self.push(kind_for_primitive(&Primitive::Circle { center, radius: self.l.face(diameter / 2.0) }), weight, linetype, tone, None);
    }

    /// Text `value` of `kind` at `at`, fitted into `room` face millimetres when given.
    pub(super) fn text(&mut self, at: FacePt, value: &str, kind: TextKind, h: HAlign, v: VAlign, rotation: f64, tone: Tone, room: Option<f64>) {
        let Some(p) = self.pt(at) else { return };
        let (shown, wf) = ecad_electrical::pages::frames::fit(value, self.draw.style(kind).height, room.map(|r| self.l.face(r)));
        self.write(p, shown, wf, kind, h, v, rotation, tone);
    }

    /// Text `value` of `kind` at its own size at page point `p`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_at(&mut self, p: Pt, value: &str, kind: TextKind, h: HAlign, v: VAlign, rotation: f64, tone: Tone) {
        self.write(p, value.to_string(), 1.0, kind, h, v, rotation, tone);
    }

    #[allow(clippy::too_many_arguments)]
    fn write(&mut self, p: Pt, shown: String, wf: f64, kind: TextKind, h: HAlign, v: VAlign, rotation: f64, tone: Tone) {
        if shown.is_empty() {
            return;
        }
        let height = self.draw.style(kind).height;
        let p = Vec3::new(p.x, p.y, 0.0);
        let t = Text {
            insert: p,
            align_pt: Some(p),
            height,
            value: shown,
            rotation,
            width_factor: wf,
            oblique: 0.0,
            style: ecad_drawing_style::text::PLACEHOLDER_STYLE.into(),
            halign: h,
            valign: v,
            backwards: false,
            upside_down: false,
        };
        self.push(EntityKind::Text(t), Stroke::Fine, CONTINUOUS, tone, Some(kind));
    }

    /// How wide `value` prints at its own size, page units.
    pub(super) fn wide(&self, value: &str, kind: TextKind) -> f64 {
        width_in(self.draw.fonts_for(kind), self.draw.style(kind), value)
    }

    /// A text's height on the face, face millimetres.
    pub(super) fn text_height(&self, kind: TextKind) -> f64 {
        let unit = self.l.paper(1.0);
        if unit > 0.0 { self.draw.style(kind).height / unit * self.l.scale.n() } else { 0.0 }
    }

    /// A dimension from `a` to `b` along `axis`, its line `offset` face millimetres from `a`.
    pub(super) fn dimension(&mut self, a: FacePt, b: FacePt, axis: Axis, offset: f64, text: Option<&str>, tone: Tone) {
        let tick = self.on_face(TICK);
        let sign = if offset < 0.0 { -1.0 } else { 1.0 };
        match axis {
            Axis::Horizontal => {
                let y = a.y.0 + offset;
                for p in [a, b] {
                    self.line(p, FacePt::new(p.x.0, y + sign * tick), Stroke::Fine, CONTINUOUS, tone);
                    self.line(FacePt::new(p.x.0 - tick, y - tick), FacePt::new(p.x.0 + tick, y + tick), Stroke::Fine, CONTINUOUS, tone);
                }
                self.line(FacePt::new(a.x.0, y), FacePt::new(b.x.0, y), Stroke::Fine, CONTINUOUS, tone);
                let text = text.map_or_else(|| dimension_text((b.x.0 - a.x.0).abs()), str::to_string);
                let mid = FacePt::new((a.x.0 + b.x.0) / 2.0, y + self.on_face(0.8));
                self.text(mid, &text, TextKind::Description, HAlign::Center, VAlign::Bottom, 0.0, tone, None);
            }
            Axis::Vertical => {
                let x = a.x.0 + offset;
                for p in [a, b] {
                    self.line(p, FacePt::new(x + sign * tick, p.y.0), Stroke::Fine, CONTINUOUS, tone);
                    self.line(FacePt::new(x - tick, p.y.0 - tick), FacePt::new(x + tick, p.y.0 + tick), Stroke::Fine, CONTINUOUS, tone);
                }
                self.line(FacePt::new(x, a.y.0), FacePt::new(x, b.y.0), Stroke::Fine, CONTINUOUS, tone);
                let text = text.map_or_else(|| dimension_text((b.y.0 - a.y.0).abs()), str::to_string);
                let mid = FacePt::new(x - self.on_face(0.8), (a.y.0 + b.y.0) / 2.0);
                self.text(mid, &text, TextKind::Description, HAlign::Center, VAlign::Bottom, UPWARDS, tone, None);
            }
        }
    }

    /// The 45° hatch of `r` at the hatch pitch.
    pub(super) fn hatch(&mut self, r: &Rect) {
        let s = self.on_face(self.draw.hatch_gap);
        if s <= 0.0 || !s.is_finite() {
            return;
        }
        // Lines y = x + c, c on multiples of the pitch, clipped to the rectangle.
        let (lo, hi) = (r.y0 - r.x1, r.y1 - r.x0);
        let mut k = (lo / s).ceil();
        while k * s < hi {
            let c = k * s;
            let (x_lo, x_hi) = (r.x0.max(r.y0 - c), r.x1.min(r.y1 - c));
            if x_hi - x_lo > 1e-9 {
                self.line(FacePt::new(x_lo, x_lo + c), FacePt::new(x_hi, x_hi + c), Stroke::Fine, CONTINUOUS, Tone::Ink2);
            }
            k += 1.0;
        }
    }

    /// A cut-out of `shape` centred on `at`, dashed, with a centre cross.
    fn cut_out(&mut self, at: FacePt, shape: &CutOutShape) {
        self.hole(at, shape, DASHED);
    }

    /// The edge of a hole of `shape` centred on `at`.
    fn edge(&mut self, at: FacePt, shape: &CutOutShape, linetype: &'static str) {
        match shape {
            CutOutShape::Rect { .. } => self.rect(&Rect::centred(at, shape.extent()), Stroke::Thin, linetype, Tone::Ink),
            CutOutShape::Round { diameter } => self.circle(at, diameter.0, Stroke::Thin, linetype, Tone::Ink),
        }
    }

    /// The fill of a cut-out of `shape` centred on `at`.
    fn cut_out_fill(&mut self, at: FacePt, shape: &CutOutShape, fill: ShapeFill) {
        self.filled(fill, |pen| pen.edge(at, shape, DASHED));
    }

    /// A hole of `shape` centred on `at`, its edge drawn with `linetype`, with a centre cross.
    pub(super) fn hole(&mut self, at: FacePt, shape: &CutOutShape, linetype: &'static str) {
        self.edge(at, shape, linetype);
        let e = shape.extent();
        let (dx, dy) = (e.width.0 / 2.0 + self.on_face(TICK), e.height.0 / 2.0 + self.on_face(TICK));
        self.line(FacePt::new(at.x.0 - dx, at.y.0), FacePt::new(at.x.0 + dx, at.y.0), Stroke::Fine, CONTINUOUS, Tone::Ink);
        self.line(FacePt::new(at.x.0, at.y.0 - dy), FacePt::new(at.x.0, at.y.0 + dy), Stroke::Fine, CONTINUOUS, Tone::Ink);
    }

    /// A busbar along its devices, holding `lines` where they fit across it ([`BarWords::inside`]).
    fn busbar(&mut self, span: &BusbarSpan, words: &BarWords) {
        let bar = span.bar;
        let (rotation, along) = match span.axis {
            Axis::Horizontal => (0.0, bar.width()),
            Axis::Vertical => (UPWARDS, bar.height()),
        };
        let (linetype, tone) = if span.unsized_bar { (DASHED, Tone::Missing) } else { (CONTINUOUS, Tone::Ink) };
        self.rect(&bar, Stroke::Medium, linetype, tone);
        let c = bar.centre();
        let room = Some(along * 0.95);
        let up = |by: f64| match span.axis {
            Axis::Horizontal => FacePt::new(c.x.0, c.y.0 + by),
            Axis::Vertical => FacePt::new(c.x.0 - by, c.y.0),
        };
        match (words.inside(span, self.l, self.draw), words.under) {
            (0, _) => {}
            (2, Some(under)) => {
                let (first, second) = (self.text_height(TextKind::PanelTag), self.text_height(TextKind::Description));
                self.text(up(0.75 * second), &words.first, TextKind::PanelTag, HAlign::Center, VAlign::Middle, rotation, tone, room);
                self.text(up(-0.85 * first), under, TextKind::Description, HAlign::Center, VAlign::Middle, rotation, tone, room);
            }
            _ => self.text(c, &words.first, TextKind::PanelTag, HAlign::Center, VAlign::Middle, rotation, tone, room),
        }
    }
}

/// What a busbar on a page says.
struct BarWords {
    /// Its tag, with the Item number of its row when that is inline, and `size?` while it has no size.
    first: String,
    /// `CUT TO LENGTH`, for one bought in metres.
    under: Option<&'static str>,
}

impl BarWords {
    fn of(doc: &Document, bar: DeviceId, span: &BusbarSpan, inline: Option<&str>) -> BarWords {
        let lang = Language::of(doc);
        let first = with_item(lang, &ecad_electrical::devices::tags::tag_words(doc, bar), inline);
        let first = if span.unsized_bar { format!("{first} {}", lang.say("size?")) } else { first };
        let part = doc.devices().get(&bar).and_then(|d| d.main.as_ref());
        let metres = part.is_some_and(|p| p.counted_in() == ecad_model::objects::loose_part::ItemUnit::Metres);
        BarWords { first, under: metres.then(|| lang.say(CUT_TO_LENGTH)) }
    }

    /// How many of its lines the bar holds at their own height: none on a bar thinner than its tag, which is then written beside it.
    fn inside(&self, span: &BusbarSpan, l: &FaceLayout, draw: &DrawStyles) -> usize {
        let across = l.face(match span.axis {
            Axis::Horizontal => span.bar.height(),
            Axis::Vertical => span.bar.width(),
        });
        let (first, second) = (draw.style(TextKind::PanelTag).height, draw.style(TextKind::Description).height);
        match () {
            () if across < 1.2 * first => 0,
            () if self.under.is_some() && across >= 1.6 * (first + second) => 2,
            () => 1,
        }
    }
}

/// A device on the page.
struct Stood<'a> {
    f: Footprint,
    /// The middle of its front on its face.
    middle: FacePt,
    /// The room it takes, where it stands.
    area: Rect,
    /// It has no size yet, so `area` is the standard's.
    placeholder: bool,
    /// Its picture: the one from 3D, unless that has a stand-in, else the one of its shape.
    picture: Option<Cow<'a, PartView>>,
    /// The picture is one from 3D.
    from_3d: bool,
    /// The box it is drawn in: the picture's, else `area`.
    drawn: Rect,
    /// How far its foremost point stands from its face, where that is known.
    front: Option<f64>,
}

impl<'a> Stood<'a> {
    fn new(doc: &Document, f: Footprint, views: &'a Views) -> Stood<'a> {
        let size = footprint_size(doc, f.device);
        let (area, middle) = (footprint_area(doc, &f), doc.middle_of(f.device, &f.place));
        let from_3d = views.of_device(doc, &f).ok().flatten();
        let shaped = || {
            let sheet = doc.sheet_of(f.device)?;
            ecad_electrical::panel::shape::view(&sheet.size?, sheet.shape.as_ref())
        };
        let picture = from_3d.map(Cow::Borrowed).or_else(|| shaped().map(Cow::Owned));
        let drawn = picture.as_ref().map_or(area, |v| {
            let [w, h] = v.size().map(|n| f64::from(n) / 100.0);
            Rect::centred(middle, if f.place.turn.is_sideways() { Size2::new(h, w) } else { Size2::new(w, h) })
        });
        // What 3D said holds for the face it said it of.
        let in_3d = f.place.in_3d.as_ref().filter(|d| d.face == f.place.face).and_then(|d| Some(d.shape?.front.0));
        let depth = || Some(doc.sheet_of(f.device)?.size?.depth?.0);
        let front = in_3d.or_else(depth);
        Stood { area, placeholder: size.placeholder, from_3d: from_3d.is_some(), picture, drawn, front, middle, f }
    }
}

/// The places in `devices` in drawing order: the one furthest back first.
fn back_to_front(devices: &[Stood<'_>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..devices.len()).collect();
    let front = |i: &usize| devices.get(*i).and_then(|d| d.front).unwrap_or(f64::NEG_INFINITY);
    order.sort_by(|a, b| front(a).total_cmp(&front(b)));
    order
}

/// What a page's faces are drawn with.
pub(super) struct Sheet<'a> {
    pub(super) l: &'a FaceLayout,
    pub(super) draw: &'a DrawStyles,
    pub(super) views: &'a Views,
    /// Pictures are drawn with their inner lines.
    pub(super) detail: bool,
}

/// What a busbar bought in metres says under its tag.
const CUT_TO_LENGTH: &str = "CUT TO LENGTH";

/// Every part of panel layout page `page`, in drawing order; empty for any other page. The pictures from 3D are those of
/// `views`. The cable-entry list reads the cable rows of `kept`, the kept report models (none: no list).
pub fn parts_on_page(
    doc: &Document, page: PageId, draw: &DrawStyles, views: &Views, kept: Option<&ecad_electrical::reports::kept::ReportModels>,
) -> Vec<PanelPart> {
    drawn_on_page(doc, page, draw, views, kept).into_parts()
}

/// [`parts_on_page`], as it is put on the page.
pub(crate) fn drawn_on_page(
    doc: &Document, page: PageId, draw: &DrawStyles, views: &Views, kept: Option<&ecad_electrical::reports::kept::ReportModels>,
) -> Drawn {
    let Some(PageKind::PanelLayout { enclosure, .. }) = doc.pages().get(&page).map(|p| p.kind) else { return Drawn::default() };
    let Some(enc) = doc.enclosures().get(&enclosure) else { return Drawn::default() };
    let Some(l) = layout(doc, page, enc) else { return super::holes::plate_gone(doc, page, enclosure, draw) };
    if let Some((of, corner)) = l.view.drilling() {
        return super::holes::drilling(doc, page, enclosure, &Sheet { l: &l, draw, views, detail: false }, of, corner);
    }
    let mut out = Vec::new();
    let Some((shown, looks)) = doc.pages().get(&page).map(|p| (&p.panel_labels, &p.panel_looks)) else { return Drawn::default() };
    let look = |id: &PanelItemId| looks.get(id).copied().unwrap_or_default();
    let refs = BomRefs::of(doc, shown, kept);
    // A cropped view draws its face's outline only (cut to the window), no overall dimensions or caption.
    let on_caption = refs.inline(Labelled::Enclosure, Owner::Enclosure(enclosure));
    let lang = Language::of(doc);
    let detail = l.view.device_detail.has_lines(l.scale);
    let captions = faces(lang, enclosure, enc, &Sheet { l: &l, draw, views, detail }, &mut out, l.window.is_none().then_some(on_caption.as_deref()));
    let drafted = ecad_electrical::panel::notes::drafted_texts(doc, page);
    let stood: Vec<Stood<'_>> = footprints(doc, enclosure).into_iter().map(|f| Stood::new(doc, f, views)).collect();
    let order = back_to_front(&stood);
    let boxes: Vec<Option<Box2>> = stood.iter().map(|d| l.box_on_page(d.f.place.face, &d.drawn)).collect();
    // The boxes of the devices drawn over the one at `i`: filed in drawing order, so they come after its own.
    let mut in_order: Grid<(usize, Box2)> = Grid::default();
    order.iter().filter_map(|n| Some((*n, (*boxes.get(*n)?)?))).for_each(|(n, b)| in_order.insert(b, (n, b)));
    let over = |i: usize| -> Vec<Box2> {
        let Some(Some(own)) = boxes.get(i) else { return Vec::new() };
        let after = in_order.near(own).into_iter().skip_while(|(n, _)| *n != i).skip(1);
        after.map(|(_, b)| *b).filter(|b| !labels::apart(*own, *b)).collect()
    };
    let (usual, mut moved): (Vec<_>, Vec<_>) =
        doc.panel_items().iter().filter(|(_, it)| it.enclosure == enclosure).partition(|(id, _)| look(id).order == 0);
    moved.sort_by_key(|(id, _)| look(id).order);
    let (behind, in_front) = moved.split_at(moved.partition_point(|(id, _)| look(id).order < 0));
    let (mut runs, others): (Vec<_>, Vec<_>) = usual.into_iter().partition(|(_, it)| run_front(&it.kind).is_some());
    runs.sort_by(|a, b| run_front(&a.1.kind).unwrap_or(0.0).total_cmp(&run_front(&b.1.kind).unwrap_or(0.0)));
    let items = |which: &[(&PanelItemId, &ecad_model::PanelItem)], out: &mut Vec<PanelPart>| {
        for (id, it) in which {
            let mut pen = Pen { l: &l, draw, on: View::Face(it.face), of: PanelObject::Item(**id), out: &mut *out };
            item(doc, enc, it, look(id), refs.inline(Labelled::Item(**id), ecad_electrical::panel::bom_owner(**id, it)).as_deref(), &mut pen);
        }
    };
    fitted_plates(doc, enclosure, enc, &l, draw, &mut out);
    items(behind, &mut out);
    for (id, it) in &others {
        if let (PanelItemKind::CutOut { at, shape }, ItemFill::Own(fill)) = (&it.kind, look(id).fill) {
            Pen { l: &l, draw, on: View::Face(it.face), of: PanelObject::Item(**id), out: &mut out }.cut_out_fill(*at, shape, fill);
        }
    }
    items(&runs, &mut out);
    out.reserve(if detail { stood.iter().filter_map(|d| d.picture.as_ref()).map(|v| v.lines().count() + 4).sum() } else { 0 });
    // What is seen on each device, in drawing order, read as it is drawn: a device has hundreds of lines. And which of these is whose.
    let mut seen: Vec<Seen> = Vec::with_capacity(stood.len());
    let mut whose: Vec<usize> = vec![0; stood.len()];
    for (i, d) in order.iter().filter_map(|i| Some((*i, stood.get(*i)?))) {
        let f = &d.f;
        let first = out.len();
        let mut pen = Pen { l: &l, draw, on: View::Face(f.place.face), of: PanelObject::Footprint(f.rep), out: &mut out };
        match &d.picture {
            Some(view) => pen.picture(view, d.middle, f.place.turn, Stroke::Medium, true, detail),
            None => {
                let (linetype, tone) = if d.placeholder { (DASHED, Tone::Missing) } else { (CONTINUOUS, Tone::Ink) };
                pen.blank(&d.area);
                pen.rect(&d.area, Stroke::Medium, linetype, tone);
            }
        }
        // The hole of a device through a door or wall lies under it: its dashes show through.
        if let Some(shape) = hole(doc, f) {
            pen.cut_out(d.area.centre(), &shape);
        }
        // A detail view: the device's front, generated from its size and connection points; on a picture, only a strip's numbers.
        if l.window.is_some_and(|w| w.face == f.place.face) && !d.placeholder {
            let start = pen.out.len();
            device_front(doc, f, d.from_3d, &mut pen);
            let over = over(i);
            if !over.is_empty() {
                let over = labels::boxes_at(&over);
                let front = out.split_off(start);
                out.extend(front.into_iter().filter(|p| clear::off_devices(p, &over, draw)));
            }
        }
        if let Some(own) = whose.get_mut(i) {
            *own = seen.len();
        }
        seen.push(Seen::on(out.get(first..).unwrap_or(&[]), draw));
    }
    let over_devices = out.len();
    items(in_front, &mut out);
    items(&others, &mut out);
    let through = holes_behind(doc, enclosure, enc, &l, draw, &stood, &mut out);
    // The labels: those placed by hand where they were put, then the inline ones on a blank patch of their device; what has
    // none there stands outside.
    let mut outside: Vec<(Words, Box2)> = Vec::new();
    let mut by_hand: Vec<PanelPart> = Vec::new();
    let mut inline: Vec<(Words, usize, Box2)> = Vec::new();
    for (i, (d, to)) in stood.iter().zip(&boxes).enumerate() {
        let (f, Some(to)) = (&d.f, *to) else { continue };
        let tone = if d.placeholder { Tone::Missing } else { Tone::Ink };
        for shows in <LabelShows as ecad_model::Word>::ALL {
            let key = LabelKey { of: Labelled::Footprint(f.rep), shows: *shows };
            let Some((look, place)) = shown.shown(key) else { continue };
            let (text, under) = match shows {
                LabelShows::Tag => {
                    let under = d.placeholder.then(|| (lang.say("size?").to_string(), TextKind::ManufacturerPartNo, Tone::Missing));
                    ((ecad_electrical::devices::tags::tag_words(doc, f.device), TextKind::PanelTag, tone), under)
                }
                // Kept off the BOM on purpose: nothing is missing, so there is nothing to say.
                LabelShows::BomRef if ecad_electrical::reports::left_out(doc, Owner::Device(f.device)) => continue,
                LabelShows::BomRef => (refs.text(Owner::Device(f.device)), None),
            };
            let of = PanelObject::Label(key);
            let mut words = Words { of, face: f.place.face, tag: text, under, whole: false, ring: look == LabelLook::Balloon, rim: Vec::new() };
            match place {
                LabelPlace::ByHand(at) if l.shows_middle(enc, f.place.face, to) => words.put(&l, draw, to, at, &mut by_hand),
                LabelPlace::ByHand(_) => {}
                LabelPlace::Auto if look == LabelLook::Inline => inline.push((words, i, to)),
                LabelPlace::Auto => {
                    words.rim = whose.get(i).and_then(|n| seen.get(*n)).map(|s| s.front.outline.clone()).unwrap_or_default();
                    outside.push((words, leader_box(doc, f, to)));
                }
            }
        }
    }
    // What is drawn over the devices, by where it is: its lines, or `None` for what is solid (a text, a balloon, a busbar).
    let mark = |p: &PanelPart| {
        let around = clear::box_of(p, draw)?;
        let solid = p.text.is_some()
            || matches!((&p.of, &p.kind), (PanelObject::Label(_), EntityKind::Circle(_)))
            || matches!(p.of, PanelObject::Item(id) if doc.panel_items().get(&id).is_some_and(|it| matches!(it.kind, PanelItemKind::Busbar { .. })));
        Some((around, (!solid).then(|| clear::pieces(p))))
    };
    let mut above: Grid<(Box2, Option<Vec<(Pt, Pt)>>)> = Grid::default();
    if !inline.is_empty() || !through.is_empty() {
        out.get(over_devices..).unwrap_or(&[]).iter().chain(&by_hand).filter_map(mark).for_each(|m| above.insert(m.0, m));
    }
    let mut in_place: Vec<PanelPart> = Vec::new();
    for (mut words, i, to) in inline {
        let Some(d) = stood.get(i).filter(|_| l.shows_middle(enc, words.face, to)) else { continue };
        let mut front = whose.get(i).and_then(|n| seen.get(*n)).map(|s| s.front.clone()).unwrap_or_default();
        if !front.large_enough(&words.block(draw), words.turns()) {
            words.rim = front.outline;
            outside.push((words, leader_box(doc, &d.f, to)));
            continue;
        }
        front.taken.extend(over(i));
        for (around, lines) in above.near(&to).into_iter().filter(|m| !labels::apart(m.0, to)) {
            match lines {
                Some(lines) => front.lines.extend(lines),
                None => front.taken.push(*around),
            }
        }
        // On a cropped view, not past its edge.
        if let Some((lo, hi)) = l.window.and_then(|_| l.shown_box(enc, words.face)) {
            let (least, most) = (f64::NEG_INFINITY, f64::INFINITY);
            let past = [((least, least), (lo.x, most)), ((hi.x, least), (most, most)), ((least, least), (most, lo.y)), ((least, hi.y), (most, most))];
            front.taken.extend(past.map(|(a, b)| (Pt::new(a.0, a.1), Pt::new(b.0, b.1))));
        }
        let Some(middle) = l.to_page(words.face, d.area.centre()) else { continue };
        let first = in_place.len();
        let mut pen = Pen { l: &l, draw, on: View::Face(words.face), of: words.of, out: &mut in_place };
        if words.inside(&front, middle, &mut pen) {
            in_place.get(first..).unwrap_or(&[]).iter().filter_map(mark).for_each(|m| above.insert(m.0, m));
        } else {
            words.rim = front.outline;
            outside.push((words, leader_box(doc, &d.f, to)));
        }
    }
    let devices: Vec<Box2> = boxes.iter().flatten().copied().collect();
    let devices_at = labels::boxes_at(&devices);
    // The tag of the device in a hole seen from its other side: in the hole where it has room, else beside it.
    for h in through {
        let words = Words {
            of: PanelObject::Footprint(h.rep),
            face: h.face,
            tag: (ecad_electrical::devices::tags::tag_words(doc, h.device), TextKind::PanelTag, Tone::Ink),
            under: None,
            whole: false,
            ring: false,
            rim: h.front.outline.clone(),
        };
        let mut front = h.front;
        front.taken.extend(devices_at.near(&h.around).into_iter().filter(|b| !labels::apart(**b, h.around)));
        for (around, lines) in above.near(&h.around).into_iter().filter(|m| !labels::apart(m.0, h.around)) {
            match lines {
                Some(lines) => front.lines.extend(lines),
                None => front.taken.push(*around),
            }
        }
        let middle = Pt::new((h.around.0.x + h.around.1.x) / 2.0, (h.around.0.y + h.around.1.y) / 2.0);
        let mut pen = Pen { l: &l, draw, on: View::Face(h.face), of: words.of, out: &mut in_place };
        if !(front.large_enough(&words.block(draw), true) && words.inside(&front, middle, &mut pen)) {
            outside.push((words, h.around));
        }
    }
    out.append(&mut in_place);
    // The tag of a busbar too thin to hold it.
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == enclosure && l.has(it.face)) {
        let (Some(bar), Some(span)) = (it.busbar(), ecad_electrical::panel::busbar_span(doc, it)) else { continue };
        let words = BarWords::of(doc, bar, &span, refs.inline(Labelled::Item(*id), Owner::Device(bar)).as_deref());
        let Some(to) = l.box_on_page(it.face, &span.bar).filter(|_| words.inside(&span, &l, draw) == 0) else { continue };
        let tone = if span.unsized_bar { Tone::Missing } else { Tone::Ink };
        let under = words.under.map(|u| (u.to_string(), TextKind::Description, tone));
        let of = PanelObject::Item(*id);
        outside
            .push((Words { of, face: it.face, tag: (words.first, TextKind::PanelTag, tone), under, whole: false, ring: false, rim: Vec::new() }, to));
    }
    // The BOM refs beside a busbar, rail or trunking run, and the enclosure's.
    let mut on_enclosure: Option<Words> = None;
    let items = doc
        .panel_items()
        .iter()
        .filter(|(_, it)| it.enclosure == enclosure)
        .map(|(id, it)| (Labelled::Item(*id), ecad_electrical::panel::bom_owner(*id, it), it.face));
    let first_face = l.main_face().unwrap_or_default();
    for (of, owner, face) in items.chain([(Labelled::Enclosure, Owner::Enclosure(enclosure), first_face)]) {
        let key = LabelKey { of, shows: LabelShows::BomRef };
        let Some((look, place)) = shown.shown(key) else { continue };
        // A busbar on no row says `?`, as a device does; a rail, trunking run or enclosure is only then unlabelled.
        let busbar = matches!(of, Labelled::Item(i) if doc.panel_items().get(&i).is_some_and(|it| matches!(it.kind, PanelItemKind::Busbar { .. })));
        let missing = busbar && !ecad_electrical::reports::left_out(doc, owner);
        if !missing && !refs.refs.contains_key(&owner) {
            continue;
        }
        let Some(to) = labelled_box(doc, page, of) else { continue };
        let words = Words {
            of: PanelObject::Label(key),
            face,
            tag: refs.text(owner),
            under: None,
            whole: false,
            ring: look == LabelLook::Balloon,
            rim: Vec::new(),
        };
        match (place, look, of) {
            (LabelPlace::ByHand(at), _, _) if l.shows_middle(enc, face, to) => words.put(&l, draw, to, at, &mut by_hand),
            (LabelPlace::ByHand(_), _, _) | (LabelPlace::Auto, LabelLook::Inline, _) => {}
            (LabelPlace::Auto, _, Labelled::Enclosure) => on_enclosure = l.window.is_none().then_some(words),
            // Its leader goes to its box, or to where the run is not under a device.
            (LabelPlace::Auto, _, _) if busbar => outside.push((words, to)),
            (LabelPlace::Auto, _, _) => outside.push((words, labels::free_stretch(to, &devices_at))),
        }
    }
    // A device with no size is drawn dashed at the placeholder size, marked `size?`: a line under a caption, the plate's where it
    // shows, says so while the page has one.
    if stood.iter().any(|d| d.placeholder && l.has(d.f.place.face))
        && let Some(size) = enc.face(first_face)
    {
        let mut pen = Pen { l: &l, draw, on: View::Face(first_face), of: PanelObject::Face(enclosure, first_face), out: &mut out };
        let p = ecad_electrical::defaults::panel::placeholder(doc);
        let words = lang.said(
            &Sentence::new("Dashed, size?: no size yet, drawn {width} \u{d7} {height}. Give the device its size to draw it to scale.")
                .with("width", number_text(p.width.0, ""))
                .with("height", number_text(p.height.0, "")),
        );
        let below = pen.on_face(CAPTION_OFFSET) + captions * 1.6 * pen.text_height(TextKind::Description);
        pen.text(FacePt::new(size.width.0 / 2.0, -below), &words, TextKind::Description, HAlign::Center, VAlign::Top, 0.0, Tone::Missing, None);
    }
    // A cropped view: everything cut to its window, and its caption under it.
    if let Some(w) = l.window
        && let (Some(lo), Some(hi)) = (l.to_page(w.face, w.lo), l.to_page(w.face, w.hi))
    {
        out = out.into_iter().flat_map(|p| clear::clipped(p, lo, hi)).collect();
        seen.clear();
        let face = face_title(w.face);
        let rail = match doc.pages().get(&page).map(|p| p.kind) {
            Some(PageKind::PanelLayout { view, .. }) => match view.crop() {
                Some(ecad_model::objects::panel::Crop::Rail(r)) => {
                    ecad_electrical::panel::checks::run_names(doc, enclosure).into_iter().find(|(x, _)| *x == r).map(|(_, n)| n.sentence())
                }
                _ => None,
            },
            _ => None,
        };
        let caption = match rail {
            Some(n) => Sentence::new("{face}, {rail} (detail)").with("face", Fill::Word(face)).with("rail", n),
            None => Sentence::new("{face} (detail)").with("face", Fill::Word(face)),
        };
        let caption = lang.said(&caption);
        let at = Pt::new((lo.x + hi.x) / 2.0, lo.y - l.paper(CAPTION_OFFSET));
        page_text(&mut out, draw, PanelObject::Face(enclosure, w.face), at, &caption, TextKind::Description, HAlign::Center, VAlign::Top);
    }
    let mut leaders = by_hand.iter().filter_map(leader_of).collect::<Vec<_>>();
    out.append(&mut by_hand);
    // Notes first; the cable-entry list fills the column below the lowest one.
    let plan = ecad_electrical::panel::notes::plan(doc, page, enclosure, &l, draw.style(TextKind::Description).height);
    leaders.extend(notes(&plan, draw, &mut out));
    let ceiling = plan.bottom().map(|b| b - l.paper(NOTE_LINE));
    cable_entry(doc, enc, &l, draw, &mut out, kept, PanelObject::Face(enclosure, Face::Plate), ceiling);
    // The names last, so they keep clear of everything else: trunking sizes, rails, then the tags that stand outside
    // their devices.
    if let Some(words) = on_enclosure {
        words.at_corner(enc, &l, draw, &mut leaders, &mut out);
    }
    let sizes = trunking_sizes(doc, enclosure, &l, draw, &refs, &drafted, &devices_at, &mut out);
    let rails = rail_names(doc, enc, enclosure, &l, draw, &refs, &devices_at, &seen, &mut out);
    let (rings, outside): (Vec<_>, Vec<_>) = outside.into_iter().partition(|(w, _)| w.ring);
    for wanted in [sizes, rails, outside, rings] {
        beside(doc, enc, &l, draw, &devices, &drafted, &seen, wanted, &mut leaders, &mut out);
    }
    clear::patch_fills(&mut out, &seen, draw);
    super::depth::views(doc, enclosure, enc, &Sheet { l: &l, draw, views, detail }, &mut out);
    clear::off_texts(out, &seen, draw)
}

/// The hole of a device, seen from the other side of the door or wall it is in.
struct HoleBehind {
    face: Face,
    device: ecad_model::DeviceId,
    rep: RepresentationId,
    front: Front,
    around: Box2,
}

/// Draws each hole of enclosure `e` whose other side the page shows on that side, mirrored: the cut-outs, and the holes of the
/// devices in `stood` that go through a door or wall. Returns the holes a device stands in, each device once.
fn holes_behind(
    doc: &Document, e: EnclosureId, enc: &Enclosure, l: &FaceLayout, draw: &DrawStyles, stood: &[Stood<'_>], out: &mut Vec<PanelPart>,
) -> Vec<HoleBehind> {
    let mut found = Vec::new();
    let draw_it = |face: Face, other: Face, of: PanelObject, at: FacePt, shape: &CutOutShape, out: &mut Vec<PanelPart>| {
        let size = enc.face(face)?;
        let first = out.len();
        let mut pen = Pen { l, draw, on: View::Face(other), of, out };
        pen.cut_out(face.mirrored(at, size), shape);
        // Its dashed edge is what a tag in it keeps within, the cross what it keeps clear of.
        let parts = out.get(first..).unwrap_or(&[]);
        let (edge, cross) = parts.split_at_checked(1)?;
        let around = clear::extent(edge.first()?)?;
        let front = Front {
            outline: edge.iter().flat_map(clear::pieces).collect(),
            lines: cross.iter().flat_map(clear::pieces).collect(),
            taken: Vec::new(),
        };
        Some((front, around))
    };
    for other in l.faces() {
        let Some(face) = other.other_side() else { continue };
        let mut named = std::collections::BTreeSet::new();
        for h in ecad_electrical::panel::holes::drawn_from(doc, e, face, stood.iter().map(|d| (&d.f, d.area))) {
            let of = match (h.item, h.device) {
                (Some(i), _) => PanelObject::Item(i),
                (None, Some((rep, _))) => PanelObject::Footprint(rep),
                (None, None) => continue,
            };
            let Some((front, around)) = draw_it(face, other, of, h.at, &h.shape, out) else { continue };
            if let Some((rep, device)) = h.device.filter(|d| named.insert(d.1)) {
                found.push(HoleBehind { face: other, device, rep, front, around });
            }
        }
    }
    found
}

/// Each face's outline, with the holes and, in detail, the lines 3D gave it, and, on a view that is not cropped (`whole`),
/// its overall dimensions and its caption, the main one's ([`FaceLayout::main_face`]) with the enclosure's BOM ref when that is inline. A
/// caption wider than its view has room for is on two lines; returns how many the main one is on.
pub(super) fn faces(
    lang: Language, e: EnclosureId, enc: &Enclosure, sheet: &Sheet<'_>, out: &mut Vec<PanelPart>, whole: Option<Option<&str>>,
) -> f64 {
    let Sheet { l, draw, views, detail } = *sheet;
    let mut on_main = 1.0;
    for face in l.faces() {
        let Some(s) = enc.face(face) else { continue };
        let mut pen = Pen { l, draw, on: View::Face(face), of: PanelObject::Face(e, face), out };
        let (w, h) = (s.width.0, s.height.0);
        match views.of_face(enc, face) {
            Ok(Some(view)) => pen.picture(view, FacePt::new(w / 2.0, h / 2.0), QuarterTurn::R0, Stroke::Thin, false, detail),
            _ => pen.rect(&Rect { x0: 0.0, y0: 0.0, x1: w, y1: h }, Stroke::Thin, CONTINUOUS, Tone::Ink),
        }
        if whole.is_none() {
            continue;
        }
        let off = pen.on_face(OVERALL_OFFSET);
        pen.dimension(FacePt::new(0.0, 0.0), FacePt::new(w, 0.0), Axis::Horizontal, -off, None, Tone::Ink2);
        match l.height_at(View::Face(face)) {
            Some(HeightAt::Left) => pen.dimension(FacePt::new(0.0, 0.0), FacePt::new(0.0, h), Axis::Vertical, -off, None, Tone::Ink2),
            Some(HeightAt::Right) => pen.dimension(FacePt::new(w, 0.0), FacePt::new(w, h), Axis::Vertical, off, None, Tone::Ink2),
            None => {}
        }
        let main = l.main_face() == Some(face);
        let size = format!("{} \u{d7} {}", number_text(w, ""), number_text(h, ""));
        let size = with_item(lang, &size, whole.flatten().filter(|_| main));
        let title = lang.say(face_title(face));
        let one = format!("{title} {size}");
        let lines =
            if pen.wide(&one, TextKind::Description) <= l.caption_width(enc, View::Face(face)) { vec![one] } else { vec![title.to_string(), size] };
        if main {
            on_main = lines.len() as f64;
        }
        let mut below = pen.on_face(CAPTION_OFFSET);
        for line in lines {
            pen.text(FacePt::new(w / 2.0, -below), &line, TextKind::Description, HAlign::Center, VAlign::Top, 0.0, Tone::Ink, None);
            below += 1.6 * pen.text_height(TextKind::Description);
        }
    }
    on_main
}

/// Where along `span`, the shown part of a trunking run, its size label (`long` face millimetres) stands inside it: the
/// middle, else the place along it nearest the middle (a quarter of the label apart) where the label's box is clear of
/// every device on it and text drafted over it (page boxes) by the label's height; `None` with no such place.
fn size_label_at(span: &Rect, axis: Axis, long: f64, drafted: &[Box2], devices: &Grid<Box2>, pen: &Pen<'_>) -> Option<FacePt> {
    let h = pen.text_height(TextKind::Description);
    let across = if axis == Axis::Horizontal { span.height() } else { span.width() };
    if across < 1.3 * h || span.along(axis).1 - span.along(axis).0 < long {
        return None;
    }
    let (lo, hi) = span.along(axis);
    let c = span.centre();
    let clear = |at: FacePt| {
        let (dx, dy) = match axis {
            Axis::Horizontal => (long / 2.0, h / 2.0),
            Axis::Vertical => (h / 2.0, long / 2.0),
        };
        let (Some(a), Some(b)) = (pen.pt(FacePt::new(at.x.0 - dx, at.y.0 - dy)), pen.pt(FacePt::new(at.x.0 + dx, at.y.0 + dy))) else { return true };
        // Kept its own height clear of a drafted text all round: a drafted text in a heavy font prints wider than measured.
        let pad = pen.draw.style(TextKind::Description).height;
        let (a, b) = (Pt::new(a.x.min(b.x) - pad, a.y.min(b.y) - pad), Pt::new(a.x.max(b.x) + pad, a.y.max(b.y) + pad));
        drafted.iter().all(|t| labels::apart((a, b), *t)) && !devices.any_near(&(a, b), |t| !labels::apart((a, b), *t))
    };
    // Places a quarter of the label apart, outwards from the middle, both ways in turn, to the run's ends.
    let half = long / 2.0;
    let (first, last) = (lo + half, (hi - half).max(lo + half));
    let mid = (first + last) / 2.0;
    let step = (long / 4.0).max(1e-3);
    let steps = ((last - first) / 2.0 / step).ceil() as i64;
    (0..=steps)
        .flat_map(|i| [mid + i as f64 * step, mid - i as f64 * step])
        .map(|t| t.clamp(first, last))
        .map(|t| match axis {
            Axis::Horizontal => FacePt::new(t, c.y.0),
            Axis::Vertical => FacePt::new(c.x.0, t),
        })
        .find(|at| clear(*at))
}

/// Each trunking run's size (`60\u{d7}80`), with its BOM ref when that is inline, inside it, along it, on clear ground. Those with
/// no room there, to stand beside it.
#[allow(clippy::too_many_arguments)]
fn trunking_sizes(
    doc: &Document, e: EnclosureId, l: &FaceLayout, draw: &DrawStyles, refs: &BomRefs<'_>, drafted: &[Box2], devices: &Grid<Box2>,
    out: &mut Vec<PanelPart>,
) -> Vec<(Words, Box2)> {
    let mut outside = Vec::new();
    // How far the size of each run that has it inside is from the run's edges.
    let mut edges = BTreeMap::new();
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e) {
        let PanelItemKind::Trunking { width, depth, axis, .. } = &it.kind else { continue };
        let Some(r) = item_rect(&it.kind) else { continue };
        let span = match l.window {
            Some(w) if w.face != it.face => continue,
            Some(w) => Rect { x0: r.x0.max(w.lo.x.0), y0: r.y0.max(w.lo.y.0), x1: r.x1.min(w.hi.x.0), y1: r.y1.min(w.hi.y.0) },
            None => r,
        };
        let Some(to) = l.box_on_page(it.face, &span).filter(|_| span.x0 < span.x1 && span.y0 < span.y1) else { continue };
        let size = format!("{}\u{d7}{}", number_text(width.0, ""), number_text(depth.0, ""));
        let size = with_item(Language::of(doc), &size, refs.inline(Labelled::Item(*id), Owner::PanelItem(*id)).as_deref());
        let mut pen = Pen { l, draw, on: View::Face(it.face), of: PanelObject::Item(*id), out };
        let long = pen.wide(&size, TextKind::Description) / l.face(1.0);
        if let Some(at) = size_label_at(&span, *axis, long, drafted, devices, &pen) {
            let rotation = if *axis == Axis::Vertical { UPWARDS } else { 0.0 };
            pen.text(at, &size, TextKind::Description, HAlign::Center, VAlign::Middle, rotation, Tone::Ink2, None);
            // The hatch stops short of it, more than another line does: it is all round it.
            let across = if *axis == Axis::Horizontal { span.height() } else { span.width() };
            let edge = (l.face(across) - draw.style(TextKind::Description).height) / 2.0;
            edges.insert(PanelObject::Item(*id), edge);
        } else {
            let words = Words {
                of: PanelObject::Item(*id),
                face: it.face,
                tag: (size, TextKind::Description, Tone::Ink2),
                under: None,
                whole: false,
                ring: false,
                rim: Vec::new(),
            };
            outside.push((words, labels::free_stretch(to, devices)));
        }
    }
    clear::hatch_off(out, &edges, draw);
    outside
}

/// What a page writes for a device, rail or trunking run: its tag, name or size, and `size?` under the tag of a device
/// that has none.
pub(super) struct Words {
    pub(super) of: PanelObject,
    pub(super) face: Face,
    pub(super) tag: (String, TextKind, Tone),
    pub(super) under: Option<(String, TextKind, Tone)>,
    /// Its second line is never left out.
    pub(super) whole: bool,
    /// In a circle, when it stands outside.
    pub(super) ring: bool,
    /// The outline of the device it names, for its leader to end on; with none, that is on the box round what it names.
    pub(super) rim: Vec<(Pt, Pt)>,
}

/// The room the one line `tag` of `kind` takes, written level.
fn tag_block(tag: &str, kind: TextKind, draw: &DrawStyles) -> Block {
    let h = draw.style(kind).height;
    let half = width_in(draw.fonts_for(kind), draw.style(kind), tag) / 2.0;
    Block { half, up: h / 2.0, down: h / 2.0 + clear::below(tag, h), rooms: TAG_ROOM.map(|r| r * h), step: h / 4.0 }
}

/// A tag on the front of a device by itself, millimetres of the device from the middle of its front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TagOnFront {
    /// Its middle and its turn in radians; `None` where it has no room, so that a layout writes it beside the device.
    pub place: Option<(Pt, f64)>,
    pub height: f64,
}

/// Where a layout of `doc` at the scale a new one has writes `tag` on a front of `size` with the `hole` it stands in and `taken` by what else is
/// written on it.
pub fn tag_on_front(doc: &Document, size: Size2, hole: Option<&CutOutShape>, taken: &[Box2], tag: &str) -> TagOnFront {
    let draw = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    let n = ecad_model::Scale::default().n();
    let on_paper = |p: Pt| Pt::new(p.x / n, p.y / n);
    let round = |s: Size2| {
        let (x, y) = (s.width.0 / 2.0, s.height.0 / 2.0);
        let corners = [(-x, -y), (x, -y), (x, y), (-x, y)].map(|(x, y)| on_paper(Pt::new(x, y)));
        corners.into_iter().zip(corners.into_iter().cycle().skip(1)).collect::<Vec<_>>()
    };
    let mut front = Front { outline: round(size), lines: round(size), taken: taken.iter().map(|(a, b)| (on_paper(*a), on_paper(*b))).collect() };
    if let Some(hole) = hole {
        let extent = hole.extent();
        let (x, y) = (extent.width.0 / 2.0 / n + TICK, extent.height.0 / 2.0 / n + TICK);
        front.lines.extend([(Pt::new(-x, 0.0), Pt::new(x, 0.0)), (Pt::new(0.0, -y), Pt::new(0.0, y))]);
        match hole {
            CutOutShape::Rect { .. } => front.lines.extend(round(extent)),
            CutOutShape::Round { diameter } => {
                let at = |i: u32| {
                    let (y, x) = (f64::from(i) * std::f64::consts::TAU / 48.0).sin_cos();
                    on_paper(Pt::new(x * diameter.0 / 2.0, y * diameter.0 / 2.0))
                };
                front.lines.extend((0..48).map(|i| (at(i), at(i + 1))));
            }
        }
    }
    let place = tag_place(&front, &tag_block(tag, TextKind::PanelTag, &draw), Pt::new(0.0, 0.0), true);
    TagOnFront {
        place: place.map(|(p, upwards)| (Pt::new(p.x * n, p.y * n), if upwards { UPWARDS } else { 0.0 })),
        height: draw.style(TextKind::PanelTag).height * n,
    }
}

/// A balloon's diameter in text heights, wider for a number that needs it.
const RING: f64 = 2.8;

impl Words {
    /// The diameter of its circle, page units.
    fn diameter(&self, draw: &DrawStyles) -> f64 {
        let (value, kind, _) = &self.tag;
        let h = draw.style(*kind).height;
        (width_in(draw.fonts_for(*kind), draw.style(*kind), value) + 1.2 * h).max(RING * h)
    }

    /// The room its tag takes, written level.
    fn block(&self, draw: &DrawStyles) -> Block {
        tag_block(&self.tag.0, self.tag.1, draw)
    }

    /// Whether it may be written upwards on its device: not a BOM ref, nor a tag with a second line.
    fn turns(&self) -> bool {
        self.under.is_none() && !matches!(self.of, PanelObject::Label(LabelKey { shows: LabelShows::BomRef, .. }))
    }

    /// Writes the words on a blank patch of the device `front`, the one nearest its `middle`, at their own size: the tag with
    /// its second line, else the tag alone, else the tag turned to read from the right, each on a roomy patch before a tight
    /// one; `false` when it has no patch at all, or none for both lines where neither may be left out. A BOM ref is never turned: one or two figures on their side are misread.
    pub(super) fn inside(&self, front: &Front, middle: Pt, pen: &mut Pen<'_>) -> bool {
        let (tag, kind, tone) = &self.tag;
        let h = pen.draw.style(*kind).height;
        let alone = self.block(pen.draw);
        if let Some((value, k, t)) = &self.under {
            let gap = 0.15 * h;
            let half = alone.half.max(pen.wide(value, *k) / 2.0);
            // The tag's own line is a third of its height over the point a text is placed by from below.
            let both = Block { half, up: gap + h * 4.0 / 3.0, down: gap + pen.draw.style(*k).height, ..alone };
            if let Some(p) = front.patch(&both, middle) {
                pen.text_at(Pt::new(p.x, p.y + gap), tag, *kind, HAlign::Center, VAlign::Bottom, 0.0, *tone);
                pen.text_at(Pt::new(p.x, p.y - gap), value, *k, HAlign::Center, VAlign::Top, 0.0, *t);
                return true;
            }
            if self.whole {
                return false;
            }
        }
        let Some((p, upwards)) = tag_place(front, &alone, middle, self.turns()) else { return false };
        let rotation = if upwards { UPWARDS } else { 0.0 };
        pen.text_at(p, tag, *kind, HAlign::Center, VAlign::Middle, rotation, *tone);
        true
    }

    /// Where a leader placed to end at `end`, on the box round what it names, meets that thing's outline.
    fn landing(&self, end: Pt) -> Pt {
        let front = Front { outline: self.rim.clone(), ..Front::default() };
        front.edge_at(end.x, end.y).unwrap_or(end)
    }

    /// Writes it with its middle at `at` from the middle of `to`, with a line to `to` when it stands off it and is not
    /// inline there.
    fn put(&self, l: &FaceLayout, draw: &DrawStyles, to: Box2, at: Offset, out: &mut Vec<PanelPart>) {
        let (value, kind, tone) = &self.tag;
        let c = Pt::new((to.0.x + to.1.x) / 2.0 + l.paper(at.x.0), (to.0.y + to.1.y) / 2.0 + l.paper(at.y.0));
        let h = draw.style(*kind).height;
        let mut pen = Pen { l, draw, on: View::Face(self.face), of: self.of, out: &mut *out };
        pen.text_at(c, value, *kind, HAlign::Center, VAlign::Middle, 0.0, *tone);
        if let Some((value, kind, tone)) = self.under.as_ref().filter(|_| !self.ring) {
            pen.text_at(Pt::new(c.x, c.y - 1.3 * h), value, *kind, HAlign::Center, VAlign::Middle, 0.0, *tone);
        }
        if self.ring {
            let radius = self.diameter(draw) / 2.0;
            pen.push(kind_for_primitive(&Primitive::Circle { center: c, radius }), Stroke::Fine, CONTINUOUS, *tone, None);
        }
        let end = Pt::new(c.x.clamp(to.0.x, to.1.x), c.y.clamp(to.0.y, to.1.y));
        // To the middle of the side it stands off, as an automatic one goes, when it stands within that side.
        let end = if end.x == c.x && c.dist(end) > 0.0 { Pt::new((to.0.x + to.1.x) / 2.0, end.y) } else { end };
        out.extend(self.leader(c, end, h, draw));
    }

    /// The line from its circle or text, centred at `c`, to `end`; `None` when `end` lies under it.
    fn leader(&self, c: Pt, end: Pt, h: f64, draw: &DrawStyles) -> Option<PanelPart> {
        let (dx, dy, long) = (end.x - c.x, end.y - c.y, c.dist(end));
        let reach = if self.ring {
            self.diameter(draw) / 2.0
        } else {
            // Out of the text's box, a little clear of it.
            let (value, kind, _) = &self.tag;
            let (hw, hh) = (width_in(draw.fonts_for(*kind), draw.style(*kind), value) / 2.0 + 0.35 * h, 0.85 * h);
            let along = |half: f64, d: f64| if d.abs() > 1e-9 { half * long / d.abs() } else { f64::INFINITY };
            along(hw, dx).min(along(hh, dy))
        };
        (long > reach + 1e-6).then(|| line_part(self.of, Pt::new(c.x + dx * reach / long, c.y + dy * reach / long), end))
    }

    /// Writes the enclosure's label off a corner of the face it is on, in the first place clear of what the page shows:
    /// past the lower right corner, the upper right, the upper left, the lower left.
    fn at_corner(&self, enc: &Enclosure, l: &FaceLayout, draw: &DrawStyles, leaders: &mut Vec<(Pt, Pt)>, out: &mut Vec<PanelPart>) {
        let Some((lo, hi)) = l.shown_box(enc, self.face) else { return };
        let h = draw.style(self.tag.1).height;
        let off = 0.5 * self.diameter(draw) + 1.5 * h;
        let corners = [(hi.x, lo.y, 1.0, -1.0), (hi.x, hi.y, 1.0, 1.0), (lo.x, hi.y, -1.0, 1.0), (lo.x, lo.y, -1.0, -1.0)];
        let boxed = |p: &PanelPart| clear::Area::of_text(p, draw).map(|a| a.around()).or_else(|| clear::extent(p));
        // The outline's own box is the whole face: a place off its corner is clear of it.
        let taken: Vec<Box2> = out.iter().filter_map(boxed).collect();
        let mut tries = corners.into_iter().map(|(x, y, sx, sy)| {
            let c = Pt::new(x + sx * off, y + sy * off);
            let mut one = Vec::new();
            self.put(l, draw, (c, c), Offset::default(), &mut one);
            let clear = one.iter().filter_map(boxed).all(|own| taken.iter().all(|b| labels::apart(own, *b)));
            one.extend(self.leader(c, Pt::new(x, y), h, draw));
            (clear, one)
        });
        let first = tries.next();
        let place = match first {
            Some((false, one)) => tries.find(|t| t.0).map(|t| t.1).or(Some(one)),
            other => other.map(|t| t.1),
        };
        if let Some(one) = place {
            leaders.extend(one.iter().filter_map(leader_of));
            out.extend(one);
        }
    }
}

/// Writes each of `wanted` beside what it names, with a leader line to it ([`ecad_electrical::panel::labels`]); with no
/// place anywhere, turned up over it. `leaders` are the leaders on the page, these added; `drawn` is what is seen of each device,
/// in drawing order.
#[allow(clippy::too_many_arguments)]
pub(super) fn beside(
    doc: &Document, enc: &Enclosure, l: &FaceLayout, draw: &DrawStyles, devices: &[Box2], drafted: &[Box2], drawn: &[Seen],
    wanted: Vec<(Words, Box2)>, leaders: &mut Vec<(Pt, Pt)>, out: &mut Vec<PanelPart>,
) {
    let height = draw.style(TextKind::PanelTag).height;
    let gap = 0.3 * height;
    let size = |(value, kind, _): &(String, TextKind, Tone)| (width_in(draw.fonts_for(*kind), draw.style(*kind), value), draw.style(*kind).height);
    for face in l.faces() {
        let Some(bounds) = l.shown_box(enc, face) else { continue };
        // On a view cropped to a window, only what has its middle in it.
        let here: Vec<&(Words, Box2)> = wanted
            .iter()
            .filter(|(w, to)| {
                let (x, y) = ((to.0.x + to.1.x) / 2.0, (to.0.y + to.1.y) / 2.0);
                w.face == face && (l.window.is_none() || (x > bounds.0.x && x < bounds.1.x && y > bounds.0.y && y < bounds.1.y))
            })
            .collect();
        if here.is_empty() {
            continue;
        }
        let run = |p: &PanelPart| match p.of {
            PanelObject::Item(i) => doc.panel_items().get(&i).and_then(|it| item_rect(&it.kind).and_then(|r| l.box_on_page(it.face, &r))),
            _ => None,
        };
        let others: Vec<&PanelPart> = clear::lettered(out, drawn).collect();
        let lines = others.iter().filter(|p| matches!(p.of, PanelObject::Item(_)) && p.text.is_none());
        let circles =
            others.iter().filter(|p| matches!((&p.of, &p.kind), (PanelObject::Label(_), EntityKind::Circle(_)))).filter_map(|p| clear::extent(p));
        let rings = here.iter().any(|(w, _)| w.ring);
        let mut around = labels::Around {
            // A row of labels clears the devices of its own view, not a taller one beside it.
            devices: devices.iter().copied().filter(|d| !labels::apart(*d, bounds)).collect(),
            texts: others
                .iter()
                .filter_map(|p| clear::Area::of_text(p, draw))
                .map(|a| a.around())
                .chain(circles)
                .chain(drafted.iter().copied())
                .collect(),
            leaders: leaders.clone(),
            runs: lines.filter_map(|p| run(p).or_else(|| clear::extent(p))).collect(),
            bounds: Some(bounds),
            height,
            balloons: None,
        };
        if rings && l.window.is_none() {
            // Balloons may stand above the face, in the drawing area, clear of its edge.
            let edge = bounds.1.y;
            around.bounds = Some((bounds.0, Pt::new(bounds.1.x, (edge + 9.0 * height).min(l.paper(l.area.3)))));
            around.runs.push((Pt::new(bounds.0.x, edge - 0.01 * height), Pt::new(bounds.1.x, edge + 0.01 * height)));
        }
        if rings {
            let trunking = doc.panel_items().values().filter(|it| it.face == face && matches!(it.kind, PanelItemKind::Trunking { .. }));
            around.balloons = Some(trunking.filter_map(|it| item_rect(&it.kind).and_then(|r| l.box_on_page(face, &r))).collect());
        }
        let forms = |w: &Words| {
            if w.ring {
                let d = w.diameter(draw);
                return vec![(d, d)];
            }
            let (tag, under) = (size(&w.tag), w.under.as_ref().map(size));
            under.map(|u| (tag.0.max(u.0), tag.1 + gap + u.1)).into_iter().chain((!w.whole || under.is_none()).then_some(tag)).collect()
        };
        let asked: Vec<labels::Wanted> = here.iter().map(|(w, to)| labels::Wanted { to: *to, forms: forms(w) }).collect();
        for ((w, to), place) in here.iter().zip(labels::place(&asked, &around)) {
            let (value, kind, tone) = &w.tag;
            let Some(p) = place else {
                let mut pen = Pen { l, draw, on: View::Face(face), of: w.of, out: &mut *out };
                let over = Pt::new((to.0.x + to.1.x) / 2.0, to.1.y + l.paper(1.0));
                let both = w.under.as_ref().filter(|_| w.whole).map(|u| format!("{value} {}", u.0));
                pen.text_at(over, both.as_ref().unwrap_or(value), *kind, HAlign::Left, VAlign::Middle, UPWARDS, *tone);
                continue;
            };
            let end = w.landing(p.leader.1);
            let mut pen = Pen { l, draw, on: View::Face(face), of: w.of, out: &mut *out };
            let x = (p.area.0.x + p.area.1.x) / 2.0;
            if w.ring {
                let c = Pt::new(x, (p.area.0.y + p.area.1.y) / 2.0);
                let radius = (p.area.1.x - p.area.0.x) / 2.0;
                let to = end;
                let long = c.dist(to).max(radius);
                let from = Pt::new(c.x + (to.x - c.x) * radius / long, c.y + (to.y - c.y) * radius / long);
                pen.push(kind_for_primitive(&Primitive::Circle { center: c, radius }), Stroke::Fine, CONTINUOUS, *tone, None);
                pen.text_at(c, value, *kind, HAlign::Center, VAlign::Middle, 0.0, *tone);
                page_line(out, w.of, from, to);
                leaders.push((from, to));
                continue;
            }
            let tag_h = draw.style(*kind).height;
            pen.text_at(Pt::new(x, p.area.1.y - tag_h / 2.0), value, *kind, HAlign::Center, VAlign::Middle, 0.0, *tone);
            if let Some((value, kind, tone)) = w.under.as_ref().filter(|_| p.form == 0) {
                let h = draw.style(*kind).height;
                pen.text_at(Pt::new(x, p.area.0.y + h / 2.0), value, *kind, HAlign::Center, VAlign::Middle, 0.0, *tone);
            }
            page_line(out, w.of, p.leader.0, end);
            leaders.push((p.leader.0, end));
        }
    }
}

/// The outline of each fitted plate, behind all that stands on it: solid on its own face, dashed on the other side.
fn fitted_plates(doc: &Document, e: EnclosureId, enc: &Enclosure, l: &FaceLayout, draw: &DrawStyles, out: &mut Vec<PanelPart>) {
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == e && it.is_fitted_plate()) {
        for (face, r) in plate_views(enc, it).into_iter().filter(|(f, _)| l.has(*f)) {
            let mut pen = Pen { l, draw, on: View::Face(face), of: PanelObject::Item(*id), out: &mut *out };
            pen.rect(&r, Stroke::Thin, if face == it.face { CONTINUOUS } else { DASHED }, Tone::Ink);
        }
    }
}

/// A rail, trunking run, cut-out, dimension or busbar, as `look` says; `inline`, the BOM ref a busbar's box holds. The fill of a cut-out at
/// its usual place is not drawn here: it lies under what is on the panel ([`drawn_on_page`]).
pub(super) fn item(doc: &Document, enc: &Enclosure, it: &ecad_model::PanelItem, look: ItemLook, inline: Option<&str>, pen: &mut Pen<'_>) {
    let kind = &it.kind;
    match kind {
        PanelItemKind::Rail { from, .. } => {
            let Some(r) = item_rect(kind) else { return };
            pen.rect(&r, Stroke::Fine, CONTINUOUS, Tone::Ink2);
            if let Some(e) = item_point(kind, ItemPoint::End) {
                pen.line(*from, e, Stroke::Fine, DASHDOT, Tone::Ink2);
            }
        }
        PanelItemKind::Trunking { .. } => {
            let Some(r) = item_rect(kind) else { return };
            pen.blank(&r);
            let edge = |pen: &mut Pen<'_>| pen.rect(&r, Stroke::Fine, CONTINUOUS, Tone::Ink2);
            match look.fill {
                ItemFill::Own(fill) => pen.filled(fill, edge),
                ItemFill::Usual => {
                    edge(pen);
                    pen.hatch(&r);
                }
                ItemFill::None => edge(pen),
            }
        }
        PanelItemKind::CutOut { at, shape, .. } => {
            if let (ItemFill::Own(fill), true) = (look.fill, look.order != 0) {
                pen.cut_out_fill(*at, shape, fill);
            }
            pen.cut_out(*at, shape);
        }
        PanelItemKind::Dimension { a, b, axis, offset } => {
            let (pa, pb) = (anchor_point(doc, enc, a), anchor_point(doc, enc, b));
            match (pa, pb) {
                (Some((fa, pa)), Some((fb, pb))) if fa == fb => {
                    pen.on = View::Face(fa);
                    pen.dimension(pa, pb, *axis, offset.0, it.note.as_ref().map(|n| n.as_str()), Tone::Ink2);
                }
                // An end is gone: `?` where the other one still is.
                (Some((f, p)), _) | (None, Some((f, p))) => {
                    pen.on = View::Face(f);
                    pen.text(p, "?", TextKind::Description, HAlign::Center, VAlign::Bottom, 0.0, Tone::Orphan, None);
                }
                (None, None) => {}
            }
        }
        PanelItemKind::Busbar { .. } => {
            if let (Some(bar), Some(span)) = (it.busbar(), ecad_electrical::panel::busbar_span(doc, it)) {
                pen.busbar(&span, &BarWords::of(doc, bar, &span, inline));
            }
        }
        // Behind everything ([`fitted_plates`]).
        PanelItemKind::FittedPlate { .. } => {}
    }
}

/// A terminal screw on a generated device front, paper millimetres: its diameter and its distance in from the edge.
const SCREW: f64 = 1.4;
const SCREW_IN: f64 = 2.2;
/// Most terminals drawn along one edge of a generated device front.
const MAX_SCREWS: usize = 24;

/// A text of `kind` at page position `at`, for `of`.
#[allow(clippy::too_many_arguments)]
pub(super) fn page_text(out: &mut Vec<PanelPart>, draw: &DrawStyles, of: PanelObject, at: Pt, value: &str, kind: TextKind, h: HAlign, v: VAlign) {
    let p = Vec3::new(at.x, at.y, 0.0);
    let t = Text {
        insert: p,
        align_pt: Some(p),
        height: draw.style(kind).height,
        value: value.to_string(),
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: ecad_drawing_style::text::PLACEHOLDER_STYLE.into(),
        halign: h,
        valign: v,
        backwards: false,
        upside_down: false,
    };
    out.push(PanelPart { of, kind: EntityKind::Text(t), weight: Stroke::Fine, linetype: CONTINUOUS, tone: Tone::Ink, text: Some(kind) });
}

fn page_line(out: &mut Vec<PanelPart>, of: PanelObject, a: Pt, b: Pt) {
    out.push(line_part(of, a, b));
}

pub(super) fn line_part(of: PanelObject, a: Pt, b: Pt) -> PanelPart {
    PanelPart { of, kind: kind_for_primitive(&Primitive::Line { a, b }), weight: Stroke::Fine, linetype: CONTINUOUS, tone: Tone::Ink, text: None }
}

/// The ends of a label's line; `None` for its circle and text.
fn leader_of(part: &PanelPart) -> Option<(Pt, Pt)> {
    match &part.kind {
        EntityKind::Line(x) => Some((Pt::new(x.a.x, x.a.y), Pt::new(x.b.x, x.b.y))),
        _ => None,
    }
}

/// The BOM refs a page shows.
struct BomRefs<'a> {
    shown: &'a PanelLabels,
    refs: std::collections::BTreeMap<Owner, String>,
}

impl<'a> BomRefs<'a> {
    /// Those of a page with labels `shown`, from `kept`, or worked out here when the caller has no kept report models.
    fn of(doc: &Document, shown: &'a PanelLabels, kept: Option<&ecad_electrical::reports::kept::ReportModels>) -> BomRefs<'a> {
        let refs = match kept {
            _ if !shown.shows_bom_refs() => std::collections::BTreeMap::new(),
            Some(k) => k.bom_refs(doc),
            None => ecad_electrical::reports::kept::ReportModels::build(doc).bom_refs(doc),
        };
        BomRefs { shown, refs }
    }

    /// What a label for `owner` says: its Item number, or `?` with no part, so no row.
    fn text(&self, owner: Owner) -> (String, TextKind, Tone) {
        match self.refs.get(&owner) {
            Some(n) => (n.clone(), TextKind::PanelTag, Tone::Ink),
            None => ("?".to_string(), TextKind::PanelTag, Tone::Missing),
        }
    }

    /// The Item number written with the name of what `of` is, when its label is inline there.
    fn inline(&self, of: Labelled, owner: Owner) -> Option<String> {
        let inline = self.shown.shown(LabelKey { of, shows: LabelShows::BomRef }) == Some((LabelLook::Inline, LabelPlace::Auto));
        self.refs.get(&owner).filter(|_| inline).cloned()
    }
}

/// Each rail's name, and each fitted plate's on either side of the wall, above its left end, or, with something there, against
/// it where it is clear; on a view showing the whole face, the page that shows it in detail. A rail's detail page names only its
/// rail. Those with no room against what they name, to stand beside it.
#[allow(clippy::too_many_arguments)]
fn rail_names(
    doc: &Document, enc: &Enclosure, e: EnclosureId, l: &FaceLayout, draw: &DrawStyles, refs: &BomRefs<'_>, devices: &Grid<Box2>, drawn: &[Seen],
    out: &mut Vec<PanelPart>,
) -> Vec<(Words, Box2)> {
    let mut outside = Vec::new();
    let book = ecad_model::document::book::Book::of(doc);
    let lang = Language::of(doc);
    let there = |(id, name): (PanelItemId, _)| {
        let it = doc.panel_items().get(&id)?;
        let on = if it.is_rail() { item_rect(&it.kind).map(|r| (it.face, r)).into_iter().collect() } else { plate_views(enc, it) };
        Some(on.into_iter().map(move |(face, r)| (id, face, r, name)))
    };
    let names: Vec<_> = ecad_electrical::panel::checks::run_names(doc, e).into_iter().filter_map(there).flatten().collect();
    if names.is_empty() {
        return outside;
    }
    let mut on_page = clear::Shown::new(out, drawn, draw);
    for (id, face, r, name) in names {
        let Some((lo, hi)) = l.box_on_page(face, &r).filter(|_| l.has(face)) else { continue };
        // A rail's detail page names only its rail; a view cropped to a rectangle, each rail whose name's corner
        // lies in it.
        let shown = match (l.window, l.view.crop()) {
            (None, _) => true,
            (Some(_), Some(ecad_model::objects::panel::Crop::Rail(rail))) => rail == id,
            (Some(w), _) => w.face == face && r.x0 >= w.lo.x.0 && r.x0 <= w.hi.x.0 && r.y1 >= w.lo.y.0 && r.y1 <= w.hi.y.0,
        };
        if !shown {
            continue;
        }
        let name = with_item(lang, &lang.said(&name.sentence()), refs.inline(Labelled::Item(id), Owner::PanelItem(id)).as_deref());
        let words = match ecad_electrical::panel::detail_page_of(doc, id).filter(|_| l.window.is_none()) {
            Some(p) => lang.said(&Sentence::new("{name} \u{b7} detail: page {page}").with("name", name).with("page", book.number(doc, p))),
            None => name,
        };
        let named = |at: Pt, h: HAlign, v: VAlign| {
            let mut one = Vec::new();
            page_text(&mut one, draw, PanelObject::Item(id), at, &words, TextKind::Description, h, v);
            one
        };
        let gap = l.paper(0.8);
        let mid = (lo.y + hi.y) / 2.0;
        let first = named(Pt::new(lo.x, hi.y + gap), HAlign::Left, VAlign::Bottom);
        let places = [
            named(Pt::new(lo.x - gap, mid), HAlign::Right, VAlign::Middle),
            named(Pt::new(hi.x + gap, mid), HAlign::Left, VAlign::Middle),
            named(Pt::new(lo.x, lo.y - gap), HAlign::Left, VAlign::Top),
        ];
        let shown = l.shown_box(enc, face);
        let on_view = |p: &PanelPart| {
            let (Some((lo, hi)), Some((a, b))) = (shown, clear::Area::of_text(p, draw).map(|a| a.around())) else { return false };
            a.x > lo.x && a.y > lo.y && b.x < hi.x && b.y < hi.y
        };
        let is_clear = |v: &Vec<PanelPart>| v.iter().all(|p| clear::off_devices(p, devices, draw) && on_page.clear_of(p, out, draw));
        let place = if is_clear(&first) { Some(first) } else { places.into_iter().find(|v| v.iter().all(on_view) && is_clear(v)) };
        match place {
            Some(name) => {
                on_page.more(&name, out.len(), draw);
                out.extend(name);
            }
            None => {
                let part = shown.map_or((lo, hi), |s| (Pt::new(lo.x.max(s.0.x), lo.y.max(s.0.y)), Pt::new(hi.x.min(s.1.x), hi.y.min(s.1.y))));
                let words = Words {
                    of: PanelObject::Item(id),
                    face,
                    tag: (words, TextKind::Description, Tone::Ink),
                    under: None,
                    whole: false,
                    ring: false,
                    rim: Vec::new(),
                };
                outside.push((words, labels::free_stretch(part, devices)));
            }
        }
    }
    outside
}

/// The notes the view prints ([`ecad_electrical::panel::notes`]), each with its leader. Returns the leaders.
fn notes(plan: &ecad_electrical::panel::notes::NotePlan, draw: &DrawStyles, out: &mut Vec<PanelPart>) -> Vec<(Pt, Pt)> {
    use ecad_electrical::panel::notes::Side;
    for n in &plan.placed {
        let h = if n.side == Side::Left { HAlign::Right } else { HAlign::Left };
        for (i, text) in n.lines.iter().enumerate() {
            let y = n.top - plan.line * i as f64;
            page_text(out, draw, PanelObject::Item(n.item), Pt::new(n.x, y), text, TextKind::Description, h, VAlign::Top);
        }
        if let Some((from, to)) = n.leader {
            page_line(out, PanelObject::Item(n.item), from, to);
        }
    }
    plan.placed.iter().filter_map(|n| n.leader).collect()
}

/// The cables with an end at the enclosure's location, in the side column beside the view: `Cable entry`, then one line
/// each (tag, type, gland, the far end), when the view lists cables. The list keeps to its box: from the view's foot up
/// to `ceiling` (under the notes, which come first) or else the top of the drawing area, left of the view to the drawing
/// area's left edge; with no room for its heading and a line it prints nothing. Rows too many for one column go on in further columns to the
/// left, all as wide as the widest row; rows too many for the box end in one line counting the rest and naming the
/// cable schedule's page (`and 12 more: Cable schedule, page 08`).
#[allow(clippy::too_many_arguments)]
fn cable_entry(
    doc: &Document, enc: &Enclosure, l: &FaceLayout, draw: &DrawStyles, out: &mut Vec<PanelPart>,
    kept: Option<&ecad_electrical::reports::kept::ReportModels>, of: PanelObject, ceiling: Option<f64>,
) {
    let (Some(right), Some((lo, _))) = (l.column_right(enc), l.shown_rect(enc)) else { return };
    if !l.has(Face::Plate) || l.view.cable_entry == ecad_model::objects::panel::CableEntry::Hidden {
        return;
    }
    let code = ecad_electrical::panel::checks::code(doc, enc);
    let Some(reports) = kept else { return };
    let lang = Language::of(doc);
    let rows: Vec<String> = reports
        .cables()
        .into_iter()
        .filter_map(|r| {
            let side = if r.from_location.as_deref() == Some(code.as_str()) {
                ecad_electrical::cables::Side::From
            } else if r.to_location.as_deref() == Some(code.as_str()) {
                ecad_electrical::cables::Side::To
            } else {
                return None;
            };
            let far = match side {
                ecad_electrical::cables::Side::From => r.to_location.clone(),
                ecad_electrical::cables::Side::To => r.from_location.clone(),
            };
            let gland = ecad_electrical::cables::glands::size_at(doc, r.cable, side);
            let words: Vec<String> =
                [r.tag.clone(), r.kind.clone(), gland, far.filter(|f| *f != code).map(|f| lang.said(&Sentence::new("to {far}").with("far", f)))]
                    .into_iter()
                    .flatten()
                    .collect();
            Some(words.join("  "))
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    let height = draw.style(TextKind::Description).height;
    let line = height + l.paper(NOTE_LINE);
    let left = l.paper(l.area.0);
    let ceiling = ceiling.unwrap_or(f64::INFINITY).min(l.paper(l.area.3));
    // The box's floor is the view's foot: below it the list would run down the rest of the page.
    let base = lo.y;
    // How many rows a column holds from the floor up, with the heading above them, below the ceiling.
    let per = (((ceiling - base - height) / line).floor().max(0.0) as usize).saturating_sub(1);
    if per == 0 {
        return;
    }
    let gap = l.paper(4.0);
    let schedule = doc
        .page_order()
        .iter()
        .find(|p| {
            let shown = doc.pages().get(p).and_then(|pg| pg.kind.report()).and_then(|id| ecad_model::objects::report::report(doc, id));
            shown.is_some_and(|r| matches!(r.lists, ecad_model::objects::report::Lists::Cables(_)))
        })
        .map(|p| ecad_model::document::book::page_number(doc, *p));
    let more = |n: usize| {
        lang.said(&match &schedule {
            Some(page) => Sentence::new("and {n} more: Cable schedule, page {page}").with("n", n).with("page", page.as_str()),
            None => Sentence::new("and {n} more").with("n", n),
        })
    };
    // Every column as wide as the widest row, or the last line when it is wider.
    let widest = rows
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(more(rows.len()).as_str()))
        .map(|r| crate::styles::draw::text_width(doc, TextKind::Description, r))
        .fold(0.0, f64::max);
    // The columns that fit between the view and the drawing area's left edge (the first always shows).
    let columns = (((right - left + gap) / (widest + gap)).floor().max(1.0)) as usize;
    let room = per * columns;
    let total = rows.len();
    let mut shown = rows;
    if total > room {
        shown.truncate(room - 1);
        shown.push(more(total - shown.len()));
    }
    // Every column starts under the heading, at one top.
    let top = base + line * shown.len().min(per) as f64;
    let mut column_right = right;
    for (c, column) in shown.chunks(per).enumerate() {
        if c == 0 {
            page_text(out, draw, of, Pt::new(right, top + line), lang.say("Cable entry"), TextKind::Description, HAlign::Right, VAlign::Bottom);
        }
        for (i, row) in column.iter().enumerate() {
            page_text(out, draw, of, Pt::new(column_right, top - line * i as f64), row, TextKind::Description, HAlign::Right, VAlign::Top);
        }
        column_right -= widest + gap;
    }
}

/// A device front drawn from its size, its shape and the terminals that are printed on it ([`terminals::printed`]): along each edge its own, each
/// with its label, and further rows inwards from the edge; with none, the front is blank. The front turns with the device; its labels stay
/// level. Lines on two edges across from each other have their places in line, as far apart as the longer one's. A further row with no room before the middle
/// of the front is not drawn. A terminal strip's front is its positions in strip order (1, 2, 3 …) along both edges, however the
/// schematics draw them. On a `picture` from 3D only a strip's numbers are written: the picture shows where the screws are, and
/// labels spread evenly along an edge would stand at the wrong ones.
fn device_front(doc: &Document, f: &Footprint, picture: bool, pen: &mut Pen<'_>) {
    let size = footprint_size(doc, f.device).size;
    if ecad_electrical::terminal_strips::strip_of(doc, f.device).is_some() {
        return strip_front(doc, f, size, picture, pen);
    }
    if picture {
        return;
    }
    let sheet = doc.sheet_of(f.device);
    // The edge of what is drawn there: a shape does not reach the edge of its size everywhere.
    let inset = |edge, along| {
        let shaped = sheet.as_ref().and_then(|s| Some((s.size?, s.shape.as_ref()?)));
        shaped.map_or(0.0, |(size, shape)| ecad_electrical::panel::shape::inset(&size, Some(shape), edge, along))
    };
    let stands = stands(doc, f);
    let lines = terminals::printed(doc, f.device);
    let places = |edges: [DeviceEdge; 2]| {
        let here = lines.iter().zip(terminals::EDGES).filter(|(_, (e, _))| edges.contains(e));
        here.map(|(l, _)| l.places()).max().unwrap_or(0)
    };
    let (level, upright) = (places([DeviceEdge::Top, DeviceEdge::Bottom]), places([DeviceEdge::Left, DeviceEdge::Right]));
    for (line, (edge, _)) in lines.iter().zip(terminals::EDGES) {
        let is_level = matches!(edge, DeviceEdge::Top | DeviceEdge::Bottom);
        let (long, across) = if is_level { (size.width.0, size.height.0) } else { (size.height.0, size.width.0) };
        let count = if is_level { level } else { upright };
        if count == 0 || usize::from(count) > MAX_SCREWS {
            continue;
        }
        let step = long / f64::from(count);
        // `along` the edge from its left or its top, `inwards` from it.
        let at = |along: f64, inwards: f64| {
            let (x, y) = match edge {
                DeviceEdge::Top => (along, size.height.0 - inwards),
                DeviceEdge::Bottom => (along, inwards),
                DeviceEdge::Left => (inwards, size.height.0 - along),
                DeviceEdge::Right => (size.width.0 - inwards, size.height.0 - along),
            };
            on_device(size, stands, x, y)
        };
        let (from, to) = (at(0.0, 0.0), at(0.0, 1.0));
        let (dx, dy) = (to.x.0 - from.x.0, to.y.0 - from.y.0);
        let (d, height) = (pen.on_face(SCREW), pen.text_height(TextKind::PointLabel));
        let mut inwards = pen.on_face(SCREW_IN);
        for (nth, row) in line.rows.values().enumerate() {
            // How far a label reaches inwards: its height, or its width where the way in is level on the page.
            let wide = |l: &String| pen.wide(l, TextKind::PointLabel) / pen.l.face(1.0);
            let reach = if dx.abs() > 0.5 { row.values().map(wide).fold(0.0, f64::max) } else { height };
            if nth > 0 && inwards + d > across / 2.0 {
                break;
            }
            for (n, label) in row {
                let along = step * (f64::from(*n) + 0.5);
                let inwards = inwards + inset(edge, along);
                pen.circle(at(along, inwards), d, Stroke::Fine, CONTINUOUS, Tone::Ink);
                let (h, v, room) = match () {
                    () if dx > 0.5 => (HAlign::Left, VAlign::Middle, across / 2.0 - inwards - d),
                    () if dx < -0.5 => (HAlign::Right, VAlign::Middle, across / 2.0 - inwards - d),
                    () if dy < 0.0 => (HAlign::Center, VAlign::Top, step * 0.95),
                    () => (HAlign::Center, VAlign::Bottom, step * 0.95),
                };
                pen.text(at(along, inwards + d), label, TextKind::PointLabel, h, v, 0.0, Tone::Ink, Some(room));
            }
            inwards += 2.0 * d + reach;
        }
    }
}

/// [`device_front`] of a terminal strip, whose positions stand in the middle of the room it takes, with its end brackets beside them.
/// Every position is numbered while the screws keep apart.
fn strip_front(doc: &Document, f: &Footprint, size: Size2, picture: bool, pen: &mut Pen<'_>) {
    let r = footprint_rect(size, stands(doc, f));
    let labels = ecad_electrical::terminal_strips::accessories::positions(doc, f.device);
    let (inset, d) = (pen.on_face(SCREW_IN), pen.on_face(SCREW));
    let step = r.width() / labels.len().max(1) as f64;
    if step < 1.5 * d {
        return;
    }
    for (y, v) in [(r.y1 - inset, VAlign::Top), (r.y0 + inset, VAlign::Bottom)] {
        for (i, label) in labels.iter().enumerate() {
            let x = r.x0 + step * (i as f64 + 0.5);
            if !picture {
                pen.circle(FacePt::new(x, y), d, Stroke::Fine, CONTINUOUS, Tone::Ink);
            }
            let ty = if v == VAlign::Top { y - d } else { y + d };
            pen.text(FacePt::new(x, ty), label, TextKind::PointLabel, HAlign::Center, v, 0.0, Tone::Ink, Some(step * 0.95));
        }
    }
}

/// What the group of `of`'s parts is called: a device, rail, trunking run, cut-out, busbar or dimension is one thing, however
/// many lines it is drawn with. `None` for a label, which has a group of its own kind, and for what is no object of the panel.
pub(crate) fn group_name(doc: &Document, of: PanelObject) -> Option<String> {
    match of {
        PanelObject::Footprint(rep) => Some(format!("{:032x}", rep.0)),
        PanelObject::Item(i) => {
            let run = doc.panel_items().get(&i).is_some_and(|it| matches!(it.kind, PanelItemKind::Trunking { .. }));
            Some(format!("{}{:032x}", if run { "trunking" } else { "item" }, i.0))
        }
        _ => None,
    }
}

/// Adds to `out` the entities of `run`, parts of one object, with `handles`, in the colours of `sheet`: each that `before`, the
/// page as it was drawn, already holds is that one.
pub(crate) fn entities(
    draw: &DrawStyles, run: &[&PanelPart], handles: &[Handle], before: &EntityStore, sheet: &ecad_model::palette::Sheet, out: &mut Vec<Arc<Entity>>,
) {
    let mut drawn = handles.first().into_iter().flat_map(|h| before.iter_from(*h));
    // Most parts look as the one before them.
    let mut look: Option<(&PanelPart, Common)> = None;
    for (part, h) in run.iter().copied().zip(handles) {
        let was = drawn.next().filter(|e| e.handle == *h);
        if part.text.is_some() {
            out.push(Arc::new(entity(draw, part, *h, sheet)));
            continue;
        }
        if look.as_ref().is_none_or(|(p, _)| (p.weight, p.linetype, p.tone) != (part.weight, part.linetype, part.tone)) {
            look = Some((part, common(draw, part, sheet)));
        }
        let Some((_, common)) = &look else { continue };
        let was = was.filter(|e| e.kind == part.kind && e.common == *common).cloned();
        out.push(was.unwrap_or_else(|| Arc::new(drawn_as(draw, part, *h, common.clone()))));
    }
}

/// How `part` is drawn, in the colours of `sheet`.
fn common(draw: &DrawStyles, part: &PanelPart, sheet: &ecad_model::palette::Sheet) -> Common {
    let color = match part.tone {
        Tone::Ink => Color::ByLayer,
        Tone::Ink2 => Color::True(crate::cables::draw::rgb(sheet.color(ecad_model::palette::Meaning::Ink2))),
        Tone::Missing => Color::True(crate::cables::draw::rgb(sheet.color(ecad_model::palette::Meaning::MissingData))),
        Tone::Orphan => Color::Index(ecad_electrical::references::cables::ORPHAN_ACI),
    };
    Common {
        layer: if matches!(part.of, PanelObject::Label(_)) { LABEL_LAYER } else { LAYER }.into(),
        color,
        linetype: part.linetype.into(),
        lineweight: Lineweight::Mm100(draw.lines.get(part.weight)),
        ..Common::default()
    }
}

/// The entity of `part` with `handle`, in the colours of `sheet`.
pub(crate) fn entity(draw: &DrawStyles, part: &PanelPart, handle: Handle, sheet: &ecad_model::palette::Sheet) -> Entity {
    drawn_as(draw, part, handle, common(draw, part, sheet))
}

/// The entity of `part` with `handle`, drawn as `common` says.
fn drawn_as(draw: &DrawStyles, part: &PanelPart, handle: Handle, common: Common) -> Entity {
    let color = common.color;
    let mut e = Entity { handle, common, kind: part.kind.clone() };
    if let Some(kind) = part.text {
        draw.apply(&mut e, kind);
        e.common.color = color;
    }
    e
}

/// The new layer [`LAYER`]: locked, so the canvas's own edits and grips never touch the computed drawing.
pub fn layer() -> ecad_canvas::doc::Layer {
    let mut l = ecad_canvas::doc::Layer::new(LAYER);
    l.locked = true;
    l
}

/// Whether panel layout page `page` lists cables: it shows the plate and the project has cables.
pub use ecad_electrical::panel::layout::lists_cables;
