//! A panel layout page drawn from the records, never stored: the plate and the door at the page's scale with
//! their captions and overall dimensions, rails, trunking runs, cut-outs, dimensions and footprints, on the
//! locked layer [`LAYER`]. Every part is ink and prints; a footprint with no size is drawn in the missing-data
//! colour and a dimension that lost an end in the orphan colour.
//!
//! # Semantics
//! - Positions come from [`ecad_electrical::panel::layout`] (face millimetres to the page) and the outlines
//!   from [`ecad_electrical::panel::geometry`]; a footprint's outline is its device's datasheet size, read
//!   when the page is drawn, so typing a size redraws it with no other op.
//! - Each part names what it draws ([`PanelObject`]), so a pick on it finds the face, item or footprint.
//! - Paper sizes (offsets, ticks, hatch pitch) are paper millimetres, the same at every scale.
//!
//! The tokens are the Panel layout section of `docs/reference/tokens.md`.

use cadcraft_engine::doc::color::Color;
use cadcraft_engine::doc::{Common, Entity, EntityKind, HAlign, Handle, Lineweight, Text, VAlign};
use cadcraft_engine::geom::Vec3;
use ecad_electrical::panel::geometry::{Rect, item_point, item_rect};
use ecad_electrical::panel::layout::{FaceLayout, layout};
use ecad_electrical::panel::{anchor_point, footprint_area, footprint_size, footprints};
use ecad_model::geometry::units::number_text;
use ecad_model::look::TextKind;
use ecad_model::objects::panel::{Axis, CutOutShape, Face, FacePt, ItemPoint, Mounting, PanelItemKind};
use ecad_model::{Document, Enclosure, EnclosureId, PageId, PageKind, PanelItemId, Primitive, Pt, RepresentationId};

use crate::convert::kind_for_primitive;
use crate::styles::draw::{DrawApply, DrawStyles};

pub use ecad_electrical::panel::LAYER;

/// `ecad.panel.face`: plate and door outlines, `ecad.wire-weight`.
pub const FACE_WEIGHT: u16 = 25;
/// `ecad.panel.footprint`: footprint outlines, medium.
pub const FOOTPRINT_WEIGHT: u16 = 35;
/// Rails, trunking, dimensions and centre crosses: thin.
pub const THIN_WEIGHT: u16 = 13;
/// `ecad.panel.trunking`: the hatch pitch, paper millimetres.
pub const HATCH_PITCH: f64 = 10.0;
pub use ecad_electrical::panel::layout::{CAPTION_OFFSET, OVERALL_OFFSET};
/// A dimension's tick and extension overshoot, paper millimetres.
pub const TICK: f64 = 1.5;

/// What a part of a panel layout page draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanelObject {
    /// A face's outline, caption and overall dimensions.
    Face(EnclosureId, Face),
    /// A rail, trunking run, cut-out or dimension.
    Item(PanelItemId),
    /// A device's footprint, with its door cut-out.
    Footprint(RepresentationId),
    /// A shape of a drawing from 3D on its page, by underlay: drawn from the kept DXF.
    Underlay(ecad_model::UnderlayId),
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

/// One line, circle or text of a panel layout page.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelPart {
    pub of: PanelObject,
    pub kind: EntityKind,
    /// Hundredths of a millimetre.
    pub weight: u16,
    pub linetype: &'static str,
    pub tone: Tone,
    /// A text's kind, whose style it takes.
    pub text: Option<TextKind>,
}

/// Draws the parts of one object on one face.
struct Pen<'a> {
    l: &'a FaceLayout,
    draw: &'a DrawStyles,
    face: Face,
    of: PanelObject,
    out: &'a mut Vec<PanelPart>,
}

const CONTINUOUS: &str = "Continuous";
const DASHED: &str = "DASHED";
const DASHDOT: &str = "DASHDOT";

impl Pen<'_> {
    /// Paper millimetres `mm` in face millimetres.
    fn on_face(&self, mm: f64) -> f64 {
        mm * self.l.scale.n()
    }

    fn pt(&self, p: FacePt) -> Option<Pt> {
        self.l.to_page(self.face, p)
    }

    fn push(&mut self, kind: EntityKind, weight: u16, linetype: &'static str, tone: Tone, text: Option<TextKind>) {
        self.out.push(PanelPart { of: self.of, kind, weight, linetype, tone, text });
    }

    fn line(&mut self, a: FacePt, b: FacePt, weight: u16, linetype: &'static str, tone: Tone) {
        let (Some(a), Some(b)) = (self.pt(a), self.pt(b)) else { return };
        self.push(kind_for_primitive(&Primitive::Line { a, b }), weight, linetype, tone, None);
    }

    fn rect(&mut self, r: &Rect, weight: u16, linetype: &'static str, tone: Tone) {
        let corners = [FacePt::new(r.x0, r.y0), FacePt::new(r.x1, r.y0), FacePt::new(r.x1, r.y1), FacePt::new(r.x0, r.y1)];
        let Some(vertices) = corners.into_iter().map(|c| self.pt(c)).collect::<Option<Vec<Pt>>>() else { return };
        self.push(kind_for_primitive(&Primitive::Polyline { vertices, closed: true }), weight, linetype, tone, None);
    }

    fn circle(&mut self, c: FacePt, diameter: f64, weight: u16, linetype: &'static str, tone: Tone) {
        let Some(center) = self.pt(c) else { return };
        self.push(kind_for_primitive(&Primitive::Circle { center, radius: self.l.face(diameter / 2.0) }), weight, linetype, tone, None);
    }

    /// Text `value` of `kind` at `at`, fitted into `room` face millimetres when given.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, at: FacePt, value: &str, kind: TextKind, h: HAlign, v: VAlign, rotation: f64, tone: Tone, room: Option<f64>) {
        let Some(p) = self.pt(at) else { return };
        if value.is_empty() {
            return;
        }
        let height = self.draw.style(kind).height;
        let (shown, wf) = ecad_electrical::pages::frames::fit(value, height, room.map(|r| self.l.face(r)));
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
        self.push(EntityKind::Text(t), THIN_WEIGHT, CONTINUOUS, tone, Some(kind));
    }

    /// A text's height on the face, face millimetres.
    fn text_height(&self, kind: TextKind) -> f64 {
        let unit = self.l.paper(1.0);
        if unit > 0.0 { self.draw.style(kind).height / unit * self.l.scale.n() } else { 0.0 }
    }

    /// A dimension from `a` to `b` along `axis`, its line `offset` face millimetres from `a`.
    fn dimension(&mut self, a: FacePt, b: FacePt, axis: Axis, offset: f64, tone: Tone) {
        let tick = self.on_face(TICK);
        let sign = if offset < 0.0 { -1.0 } else { 1.0 };
        match axis {
            Axis::Horizontal => {
                let y = a.y.0 + offset;
                for p in [a, b] {
                    self.line(p, FacePt::new(p.x.0, y + sign * tick), THIN_WEIGHT, CONTINUOUS, tone);
                    self.line(FacePt::new(p.x.0 - tick, y - tick), FacePt::new(p.x.0 + tick, y + tick), THIN_WEIGHT, CONTINUOUS, tone);
                }
                self.line(FacePt::new(a.x.0, y), FacePt::new(b.x.0, y), THIN_WEIGHT, CONTINUOUS, tone);
                let text = number_text((b.x.0 - a.x.0).abs().round(), "");
                let mid = FacePt::new((a.x.0 + b.x.0) / 2.0, y + self.on_face(0.8));
                self.text(mid, &text, TextKind::Description, HAlign::Center, VAlign::Bottom, 0.0, tone, None);
            }
            Axis::Vertical => {
                let x = a.x.0 + offset;
                for p in [a, b] {
                    self.line(p, FacePt::new(x + sign * tick, p.y.0), THIN_WEIGHT, CONTINUOUS, tone);
                    self.line(FacePt::new(x - tick, p.y.0 - tick), FacePt::new(x + tick, p.y.0 + tick), THIN_WEIGHT, CONTINUOUS, tone);
                }
                self.line(FacePt::new(x, a.y.0), FacePt::new(x, b.y.0), THIN_WEIGHT, CONTINUOUS, tone);
                let text = number_text((b.y.0 - a.y.0).abs().round(), "");
                let mid = FacePt::new(x - self.on_face(0.8), (a.y.0 + b.y.0) / 2.0);
                self.text(mid, &text, TextKind::Description, HAlign::Center, VAlign::Bottom, 90.0, tone, None);
            }
        }
    }

    /// The 45° hatch of `r` at the hatch pitch.
    fn hatch(&mut self, r: &Rect) {
        let s = self.on_face(HATCH_PITCH);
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
                self.line(FacePt::new(x_lo, x_lo + c), FacePt::new(x_hi, x_hi + c), THIN_WEIGHT, CONTINUOUS, Tone::Ink2);
            }
            k += 1.0;
        }
    }

    /// A cut-out of `shape` centred on `at`, dashed, with a centre cross.
    fn cut_out(&mut self, at: FacePt, shape: &CutOutShape) {
        match shape {
            CutOutShape::Rect { .. } => self.rect(&Rect::centred(at, shape.extent()), FACE_WEIGHT, DASHED, Tone::Ink),
            CutOutShape::Round { diameter } => self.circle(at, diameter.0, FACE_WEIGHT, DASHED, Tone::Ink),
        }
        let e = shape.extent();
        let (dx, dy) = (e.width.0 / 2.0 + self.on_face(TICK), e.height.0 / 2.0 + self.on_face(TICK));
        self.line(FacePt::new(at.x.0 - dx, at.y.0), FacePt::new(at.x.0 + dx, at.y.0), THIN_WEIGHT, CONTINUOUS, Tone::Ink);
        self.line(FacePt::new(at.x.0, at.y.0 - dy), FacePt::new(at.x.0, at.y.0 + dy), THIN_WEIGHT, CONTINUOUS, Tone::Ink);
    }
}

/// Every part of panel layout page `page`, in drawing order (faces, items, footprints); empty for any
/// other page.
pub fn parts_on_page(doc: &Document, page: PageId, draw: &DrawStyles) -> Vec<PanelPart> {
    let Some(PageKind::PanelLayout { enclosure, .. }) = doc.pages().get(&page).map(|p| p.kind) else { return Vec::new() };
    let Some(enc) = doc.enclosures().get(&enclosure) else { return Vec::new() };
    let Some(l) = layout(doc, page, enc) else { return Vec::new() };
    let mut out = Vec::new();
    faces(enclosure, enc, &l, draw, &mut out);
    for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == enclosure) {
        let mut pen = Pen { l: &l, draw, face: it.face, of: PanelObject::Item(*id), out: &mut out };
        item(doc, enc, &it.kind, &mut pen);
    }
    for f in footprints(doc, enclosure) {
        let mut pen = Pen { l: &l, draw, face: f.place.face, of: PanelObject::Footprint(f.rep), out: &mut out };
        let r = footprint_area(doc, &f);
        let size = footprint_size(doc, f.device);
        let device = doc.devices().get(&f.device);
        // A door device's cut-out lies under it.
        if f.place.face == Face::Door
            && let Some(d) = device
            && d.datasheet.mounting == Some(Mounting::Door)
            && let Some(shape) = &d.datasheet.cut_out
        {
            pen.cut_out(r.centre(), shape);
        }
        let (linetype, tone) = if size.placeholder { (DASHED, Tone::Missing) } else { (CONTINUOUS, Tone::Ink) };
        pen.rect(&r, FOOTPRINT_WEIGHT, linetype, tone);
        let tag = ecad_electrical::devices::tags::tag_words(doc, f.device);
        let width = r.width() * 0.9;
        let tag_h = pen.text_height(TextKind::Tag);
        let under = if size.placeholder {
            Some(("size?".to_string(), TextKind::PartNumber, Tone::Missing))
        } else {
            device.and_then(|d| d.part_number.as_ref()).map(|p| (p.as_str().to_string(), TextKind::PartNumber, Tone::Ink))
        };
        let c = r.centre();
        match under {
            // Tag above the centre, the second line under it, when both fit the height.
            Some((value, kind, t)) if r.height() >= 2.6 * tag_h => {
                pen.text(FacePt::new(c.x.0, c.y.0 + 0.15 * tag_h), &tag, TextKind::Tag, HAlign::Center, VAlign::Bottom, 0.0, tone, Some(width));
                pen.text(FacePt::new(c.x.0, c.y.0 - 0.15 * tag_h), &value, kind, HAlign::Center, VAlign::Top, 0.0, t, Some(width));
            }
            _ => pen.text(c, &tag, TextKind::Tag, HAlign::Center, VAlign::Middle, 0.0, tone, Some(width)),
        }
    }
    // A device with no size is drawn dashed at the placeholder size, marked `size?`: a line under the plate's
    // caption says so, while the page has one.
    if footprints(doc, enclosure).iter().any(|f| footprint_size(doc, f.device).placeholder)
        && let Some(plate) = enc.face(Face::Plate)
    {
        let mut pen = Pen { l: &l, draw, face: Face::Plate, of: PanelObject::Face(enclosure, Face::Plate), out: &mut out };
        let p = ecad_electrical::defaults::panel::placeholder(doc);
        let words = format!(
            "Dashed, size?: no size yet, drawn {} \u{d7} {}. Give the device its size to draw it to scale.",
            number_text(p.width.0, ""),
            number_text(p.height.0, "")
        );
        let below = pen.on_face(CAPTION_OFFSET) + 1.6 * pen.text_height(TextKind::Description);
        pen.text(FacePt::new(plate.width.0 / 2.0, -below), &words, TextKind::Description, HAlign::Center, VAlign::Top, 0.0, Tone::Missing, None);
    }
    out
}

/// Each face's outline, its overall dimensions and its caption.
fn faces(e: EnclosureId, enc: &Enclosure, l: &FaceLayout, draw: &DrawStyles, out: &mut Vec<PanelPart>) {
    for face in [Face::Plate, Face::Door] {
        let Some(s) = enc.face(face) else { continue };
        let mut pen = Pen { l, draw, face, of: PanelObject::Face(e, face), out };
        let (w, h) = (s.width.0, s.height.0);
        pen.rect(&Rect { x0: 0.0, y0: 0.0, x1: w, y1: h }, FACE_WEIGHT, CONTINUOUS, Tone::Ink);
        let off = pen.on_face(OVERALL_OFFSET);
        pen.dimension(FacePt::new(0.0, 0.0), FacePt::new(w, 0.0), Axis::Horizontal, -off, Tone::Ink2);
        // The plate's height on its left, the door's on its right: the gap between them stays clear.
        match face {
            Face::Plate => pen.dimension(FacePt::new(0.0, 0.0), FacePt::new(0.0, h), Axis::Vertical, -off, Tone::Ink2),
            Face::Door => pen.dimension(FacePt::new(w, 0.0), FacePt::new(w, h), Axis::Vertical, off, Tone::Ink2),
        }
        let caption = match face {
            Face::Plate => format!("Mounting plate {} \u{d7} {}", number_text(w, ""), number_text(h, "")),
            Face::Door => format!("Door (outside) {} \u{d7} {}", number_text(w, ""), number_text(h, "")),
        };
        let at = FacePt::new(w / 2.0, -pen.on_face(CAPTION_OFFSET));
        pen.text(at, &caption, TextKind::Description, HAlign::Center, VAlign::Top, 0.0, Tone::Ink, None);
    }
}

/// A rail, trunking run, cut-out or dimension.
fn item(doc: &Document, enc: &Enclosure, kind: &PanelItemKind, pen: &mut Pen<'_>) {
    match kind {
        PanelItemKind::Rail { from, .. } => {
            let Some(r) = item_rect(kind) else { return };
            pen.rect(&r, THIN_WEIGHT, CONTINUOUS, Tone::Ink2);
            if let Some(e) = item_point(kind, ItemPoint::End) {
                pen.line(*from, e, THIN_WEIGHT, DASHDOT, Tone::Ink2);
            }
        }
        PanelItemKind::Trunking { width, depth, axis, .. } => {
            let Some(r) = item_rect(kind) else { return };
            pen.rect(&r, THIN_WEIGHT, CONTINUOUS, Tone::Ink2);
            pen.hatch(&r);
            let size = format!("{}\u{d7}{}", number_text(width.0, ""), number_text(depth.0, ""));
            let rotation = if *axis == Axis::Vertical { 90.0 } else { 0.0 };
            let along = match axis {
                Axis::Horizontal => r.width(),
                Axis::Vertical => r.height(),
            };
            pen.text(r.centre(), &size, TextKind::Description, HAlign::Center, VAlign::Middle, rotation, Tone::Ink2, Some(along * 0.9));
        }
        PanelItemKind::CutOut { at, shape, .. } => pen.cut_out(*at, shape),
        PanelItemKind::Dimension { a, b, axis, offset } => {
            let (pa, pb) = (anchor_point(doc, enc, a), anchor_point(doc, enc, b));
            match (pa, pb) {
                (Some((fa, pa)), Some((fb, pb))) if fa == fb => {
                    pen.face = fa;
                    pen.dimension(pa, pb, *axis, offset.0, Tone::Ink2);
                }
                // An end is gone: `?` where the other one still is.
                (Some((f, p)), _) | (None, Some((f, p))) => {
                    pen.face = f;
                    pen.text(p, "?", TextKind::Description, HAlign::Center, VAlign::Bottom, 0.0, Tone::Orphan, None);
                }
                (None, None) => {}
            }
        }
    }
}

/// The entity of `part` with `handle`, in the colours of `sheet`.
pub fn entity(draw: &DrawStyles, part: &PanelPart, handle: Handle, sheet: &ecad_model::palette::Sheet) -> Entity {
    let mut e = Entity {
        handle,
        common: Common { layer: LAYER.into(), linetype: part.linetype.into(), lineweight: Lineweight::Mm100(part.weight), ..Common::default() },
        kind: part.kind.clone(),
    };
    if let Some(kind) = part.text {
        draw.apply(&mut e, kind);
    }
    let meaning = match part.tone {
        Tone::Ink => None,
        Tone::Ink2 => Some(ecad_model::palette::Meaning::Ink2),
        Tone::Missing => Some(ecad_model::palette::Meaning::MissingData),
        Tone::Orphan => {
            e.common.color = Color::Index(ecad_electrical::references::cables::ORPHAN_ACI);
            None
        }
    };
    if let Some(m) = meaning {
        e.common.color = Color::True(crate::cables::draw::rgb(sheet.color(m)));
    } else if part.tone == Tone::Ink {
        e.common.color = Color::ByLayer;
    }
    e
}

/// The new layer [`LAYER`]: locked, so CADCraft's own edits and grips never touch the computed drawing.
pub fn layer() -> cadcraft_engine::doc::Layer {
    let mut l = cadcraft_engine::doc::Layer::new(LAYER);
    l.locked = true;
    l
}
