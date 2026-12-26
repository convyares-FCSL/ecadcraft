// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! The shapes a page is drawn with, and what they have in common.
//!
//! # Semantics
//! A page is flat: a point's height is carried and never used. Angles are radians, counter-clockwise.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::color::Color;
use super::{Fill, Picture};
use crate::own::geom::{self, Mat3, PolyVertex, Polyline, Segment, Vec2, Vec3, norm_angle};

/// A shape's number, unique in its drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Handle(pub u64);

impl Handle {
    pub fn hex(self) -> String {
        format!("{:X}", self.0)
    }
    pub fn parse_hex(s: &str) -> Option<Handle> {
        let s = s.trim();
        if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(s, 16).ok().map(Handle)
    }
}

/// Lineweight in hundredths of a millimetre, or a logical value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lineweight {
    #[default]
    ByLayer,
    ByBlock,
    Default,
    /// 0..=211 (hundredths of mm).
    Mm100(u16),
}

impl Lineweight {
    /// The standard lineweight values (mm × 100).
    pub const STANDARD: [u16; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];
    pub fn to_dxf(self) -> i16 {
        match self {
            Lineweight::ByLayer => -1,
            Lineweight::ByBlock => -2,
            Lineweight::Default => -3,
            Lineweight::Mm100(v) => v.min(211) as i16,
        }
    }
    pub fn from_dxf(v: i16) -> Lineweight {
        match v {
            -2 => Lineweight::ByBlock,
            -3 => Lineweight::Default,
            0..=211 => Lineweight::Mm100(v as u16),
            _ => Lineweight::ByLayer,
        }
    }
    pub fn name(self) -> String {
        match self {
            Lineweight::ByLayer => "ByLayer".into(),
            Lineweight::ByBlock => "ByBlock".into(),
            Lineweight::Default => "Default".into(),
            Lineweight::Mm100(v) => format!("{:.2} mm", f64::from(v) / 100.0),
        }
    }
}

/// Transparency: ByLayer, ByBlock, or 0..=90 percent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Transparency {
    #[default]
    ByLayer,
    ByBlock,
    Percent(u8),
}

impl Transparency {
    /// "ByLayer", "ByBlock" or the percentage ("50").
    pub fn name(&self) -> String {
        match self {
            Transparency::ByLayer => "ByLayer".into(),
            Transparency::ByBlock => "ByBlock".into(),
            Transparency::Percent(p) => p.to_string(),
        }
    }
}

/// What every shape has: its layer and its look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Common {
    pub layer: String,
    pub color: Color,
    pub linetype: String,
    pub lineweight: Lineweight,
    /// The line type's own scale for this shape.
    pub ltscale: f64,
    pub transparency: Transparency,
    pub visible: bool,
}

impl Default for Common {
    fn default() -> Self {
        Common {
            layer: "0".into(),
            color: Color::ByLayer,
            linetype: "ByLayer".into(),
            lineweight: Lineweight::ByLayer,
            ltscale: 1.0,
            transparency: Transparency::ByLayer,
            visible: true,
        }
    }
}

/// One shape of a drawing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub handle: Handle,
    #[serde(default)]
    pub common: Common,
    pub kind: EntityKind,
}

impl Entity {
    /// A shape on layer 0 with everything "by layer".
    pub fn new(handle: Handle, kind: EntityKind) -> Self {
        Entity { handle, common: Common::default(), kind }
    }

    /// Whether every number in it is one: none infinite or undefined.
    pub fn is_finite(&self) -> bool {
        let p3 = |p: &Vec3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
        let all = |numbers: &[f64]| numbers.iter().all(|n| n.is_finite());
        let vertex = |v: &PolyVertex| v.p.is_finite() && all(&[v.bulge, v.start_width, v.end_width]);
        let text = |t: &Text| p3(&t.insert) && t.align_pt.as_ref().is_none_or(p3) && all(&[t.height, t.rotation, t.width_factor, t.oblique]);
        self.common.ltscale.is_finite()
            && match &self.kind {
                EntityKind::Line(l) => p3(&l.a) && p3(&l.b),
                EntityKind::Point(p) => p3(&p.p) && p.angle.is_finite(),
                EntityKind::Circle(c) => p3(&c.center) && c.radius.is_finite(),
                EntityKind::Arc(a) => p3(&a.center) && all(&[a.radius, a.start, a.end]),
                EntityKind::LwPolyline(p) => p.const_width.is_finite() && p.vertices.iter().all(vertex),
                EntityKind::Text(t) => text(t),
                EntityKind::Paragraph(p) => text(&p.text) && p.width.is_finite(),
                EntityKind::Insert(i) => p3(&i.insert) && p3(&i.scale) && i.rotation.is_finite(),
                EntityKind::Solid(s) => s.corners.iter().all(p3),
                EntityKind::Wipeout(w) => w.boundary.iter().all(|p| p.is_finite()),
                EntityKind::Picture(p) => p.center.is_finite() && p.size.is_finite() && p.rotation.is_finite(),
            }
    }
}

/// A straight line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub a: Vec3,
    pub b: Vec3,
}

/// A point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub p: Vec3,
    /// How its mark is turned.
    #[serde(default)]
    pub angle: f64,
}

/// A circle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Circle {
    pub center: Vec3,
    pub radius: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Fill>,
}

/// An arc, counter-clockwise from `start` to `end`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arc {
    pub center: Vec3,
    pub radius: f64,
    pub start: f64,
    pub end: f64,
}

/// Straight and curved pieces joined at their ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LwPolyline {
    pub vertices: Vec<PolyVertex>,
    pub closed: bool,
    /// One width all along; 0: each piece has its own.
    #[serde(default)]
    pub const_width: f64,
    /// Drawn while it is closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Fill>,
}

impl LwPolyline {
    pub(in crate::own) fn outline(&self) -> Polyline {
        Polyline { vertices: self.vertices.clone(), closed: self.closed }
    }
}

/// A filled shape of four corners. The third and fourth are the far side, in the order of the first two.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Solid {
    pub corners: [Vec3; 4],
}

/// A closed area that hides what was drawn before it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wipeout {
    /// The corners in order. The last may repeat the first, which closes it and is not a corner.
    pub boundary: Vec<Vec2>,
}

impl Wipeout {
    /// Editable vertices, excluding one exactly repeated closing point, without changing storage.
    pub fn vertices(&self) -> &[Vec2] {
        match self.boundary.split_last() {
            Some((last, vertices)) if vertices.first() == Some(last) => vertices,
            _ => &self.boundary,
        }
    }

    /// An explicitly closed outline for geometry, rendering and export. Already closed or
    /// empty/single-point boundaries are borrowed; otherwise one closing point is appended.
    pub fn closed_boundary(&self) -> Cow<'_, [Vec2]> {
        if self.vertices().len() < self.boundary.len() || self.boundary.len() < 2 {
            Cow::Borrowed(&self.boundary)
        } else {
            let mut points = self.boundary.clone();
            points.extend(self.boundary.first());
            Cow::Owned(points)
        }
    }

    /// Move an editable vertex, carrying an existing closing marker with vertex zero. If an
    /// implicit boundary's endpoints meet, add a marker so both corners remain addressable.
    /// Invalid indices/non-finite points leave the boundary unchanged.
    pub fn set_vertex(&mut self, index: usize, to: Vec2) -> Option<()> {
        let count = self.vertices().len();
        if index >= count || !to.is_finite() {
            return None;
        }
        let explicit = count < self.boundary.len();
        *self.boundary.get_mut(index)? = to;
        if explicit
            && index == 0
            && let Some(last) = self.boundary.last_mut()
        {
            *last = to;
        }
        if !explicit && self.vertices().len() < count {
            // The moved endpoint is a logical corner, not the newly implied closing marker.
            if let Some(first) = self.boundary.first().copied() {
                self.boundary.push(first);
            }
        }
        Some(())
    }
}

/// Where a text stands along its line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
    Aligned,
    Middle,
    Fit,
}

/// Where a text stands across its line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VAlign {
    #[default]
    Baseline,
    Bottom,
    Middle,
    Top,
}

/// How far the lines of a text are apart, in text heights.
pub const LINE_STEP: f64 = 5.0 / 3.0;

/// A text in one font and height, of one line or several.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    pub insert: Vec3,
    #[serde(default)]
    pub align_pt: Option<Vec3>,
    pub height: f64,
    pub value: String,
    #[serde(default)]
    pub rotation: f64,
    #[serde(default = "one")]
    pub width_factor: f64,
    #[serde(default)]
    pub oblique: f64,
    #[serde(default = "standard")]
    pub style: String,
    #[serde(default)]
    pub halign: HAlign,
    #[serde(default)]
    pub valign: VAlign,
    /// Mirrored left to right. New text takes it from its
    /// style; later style changes don't change it.
    #[serde(default)]
    pub backwards: bool,
    /// Mirrored top to bottom.
    #[serde(default)]
    pub upside_down: bool,
}

impl Text {
    /// The point the text is placed by, as the Insertion snap and the grip show it: the alignment
    /// point of justified text, the start point of left-baseline,
    /// aligned and fit text.
    pub fn justify_point(&self) -> Vec2 {
        match (self.halign, self.valign) {
            (HAlign::Left, VAlign::Baseline) | (HAlign::Aligned | HAlign::Fit, _) => self.insert.xy(),
            _ => self.align_pt.unwrap_or(self.insert).xy(),
        }
    }

    /// Its lines, each a text of its own standing where the line is drawn. The vertical alignment is of all of them
    /// together: a text aligned to its top has its first line there, one aligned to its bottom its last.
    pub fn lines(&self) -> Vec<Text> {
        let after = self.value.split('\n').count().saturating_sub(1) as f64;
        let up = match (self.halign, self.valign) {
            (HAlign::Middle, _) | (_, VAlign::Middle) => after / 2.0,
            (_, VAlign::Bottom) => after,
            (_, VAlign::Baseline | VAlign::Top) => 0.0,
        };
        let turn = match self.align_pt {
            Some(to) if matches!(self.halign, HAlign::Aligned | HAlign::Fit) => self.insert.xy().angle_to(to.xy()),
            _ => self.rotation,
        };
        let step = Vec2::new(0.0, if self.upside_down { -LINE_STEP } else { LINE_STEP } * self.height).rotate(turn);
        let line = |(i, value): (usize, &str)| {
            let by = step * (up - i as f64);
            let moved = |p: Vec3| Vec3::new(p.x + by.x, p.y + by.y, p.z);
            Text { insert: moved(self.insert), align_pt: self.align_pt.map(moved), value: value.trim_end_matches('\r').into(), ..self.clone() }
        };
        self.value.split('\n').enumerate().map(line).collect()
    }
}

/// A text whose lines are broken at a width.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Paragraph {
    pub text: Text,
    /// The most a line is wide.
    pub width: f64,
}

impl Paragraph {
    /// Its text with every line broken between words where the next word would go past the width. `measure` gives how wide
    /// some words are. A word wider than the width has a line to itself.
    pub fn broken(&self, measure: impl Fn(&str) -> f64) -> Text {
        let mut value = String::with_capacity(self.text.value.len());
        let space = measure("a a") - measure("aa");
        for (i, line) in self.text.value.split('\n').enumerate() {
            if i > 0 {
                value.push('\n');
            }
            // The indent of a line counts as part of its first word.
            let indent = line.len() - line.trim_start().len();
            let (first, rest) = line.split_at(indent + line.get(indent..).unwrap_or_default().find(' ').unwrap_or(line.len() - indent));
            value.push_str(first);
            let mut used = measure(first);
            for word in rest.split(' ').filter(|w| !w.is_empty()) {
                let wide = measure(word);
                if used + space + wide > self.width {
                    value.push('\n');
                    used = wide;
                } else {
                    value.push(' ');
                    used += space + wide;
                }
                value.push_str(word);
            }
        }
        Text { value, ..self.text.clone() }
    }
}

fn one() -> f64 {
    1.0
}

/// The name of the text style every drawing has.
pub(super) fn standard() -> String {
    "Standard".into()
}

fn unit_scale() -> Vec3 {
    Vec3::new(1.0, 1.0, 1.0)
}

/// A block placed on the page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Insert {
    pub block: String,
    pub insert: Vec3,
    /// Below 0 on X: mirrored.
    #[serde(default = "unit_scale")]
    pub scale: Vec3,
    #[serde(default)]
    pub rotation: f64,
}

impl Insert {
    /// From the block's coordinates to the page's, for a block with this base point.
    pub fn transform(&self, base: Vec2) -> Mat3 {
        Mat3::translate(self.insert.xy())
            .then_before(Mat3::rotate(self.rotation))
            .then_before(Mat3::scale(self.scale.x, self.scale.y))
            .then_before(Mat3::translate(-base))
    }
}

/// Every kind of shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum EntityKind {
    Line(Line),
    Point(Point),
    Circle(Circle),
    Arc(Arc),
    LwPolyline(LwPolyline),
    Text(Text),
    Paragraph(Paragraph),
    Insert(Insert),
    Solid(Solid),
    Wipeout(Wipeout),
    Picture(Picture),
}

impl EntityKind {
    /// The text of a text or a paragraph.
    pub fn text(&self) -> Option<&Text> {
        match self {
            EntityKind::Text(t) => Some(t),
            EntityKind::Paragraph(p) => Some(&p.text),
            _ => None,
        }
    }

    pub fn text_mut(&mut self) -> Option<&mut Text> {
        match self {
            EntityKind::Text(t) => Some(t),
            EntityKind::Paragraph(p) => Some(&mut p.text),
            _ => None,
        }
    }
}

/// A piece of a shape that can be measured, picked and snapped to.
#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Seg(Segment),
    Circle(geom::Circle),
    Point(Vec2),
    /// A filled area.
    Fill(Vec<Vec2>),
}

impl Prim {
    /// Adds it to `lines`, curves as straight pieces to within `tolerance` and a point as one point, or to `areas`.
    pub fn trace(&self, tolerance: f64, lines: &mut Vec<Vec<Vec2>>, areas: &mut Vec<Vec<Vec2>>) {
        let mut pts = Vec::new();
        match self {
            Prim::Seg(s) => s.tessellate(tolerance, &mut pts),
            Prim::Circle(c) => c.tessellate(tolerance, &mut pts),
            Prim::Point(p) => pts.push(*p),
            Prim::Fill(area) => return areas.push(area.clone()),
        }
        lines.push(pts);
    }
}

/// Lines from each point to the next.
fn joined(points: &[Vec2]) -> Vec<Prim> {
    points.iter().zip(points.iter().skip(1)).map(|(a, b)| Prim::Seg(Segment::Line(geom::Line::new(*a, *b)))).collect()
}

impl EntityKind {
    /// The kind's name, as the reads an agent uses give it.
    pub fn type_name(&self) -> &'static str {
        match self {
            EntityKind::Line(_) => "Line",
            EntityKind::Point(_) => "Point",
            EntityKind::Circle(_) => "Circle",
            EntityKind::Arc(_) => "Arc",
            EntityKind::LwPolyline(_) => "Polyline",
            EntityKind::Text(_) | EntityKind::Paragraph(_) => "Text",
            EntityKind::Insert(_) => "Block Reference",
            EntityKind::Solid(_) => "2D Solid",
            EntityKind::Wipeout(_) => "Wipeout",
            EntityKind::Picture(_) => "Image",
        }
    }

    /// The kind's name in a DXF.
    pub fn dxf_name(&self) -> &'static str {
        match self {
            EntityKind::Line(_) => "LINE",
            EntityKind::Point(_) => "POINT",
            EntityKind::Circle(_) => "CIRCLE",
            EntityKind::Arc(_) => "ARC",
            EntityKind::LwPolyline(_) => "LWPOLYLINE",
            EntityKind::Text(_) => "TEXT",
            EntityKind::Paragraph(_) => "MTEXT",
            EntityKind::Insert(_) => "INSERT",
            EntityKind::Solid(_) => "SOLID",
            EntityKind::Wipeout(_) => "WIPEOUT",
            EntityKind::Picture(_) => "IMAGE",
        }
    }

    /// Its pieces on the page. A text and a placed block give only the point they stand on.
    pub fn prims(&self) -> Vec<Prim> {
        match self {
            EntityKind::Line(l) => joined(&[l.a.xy(), l.b.xy()]),
            EntityKind::Point(p) => vec![Prim::Point(p.p.xy())],
            EntityKind::Circle(c) => vec![Prim::Circle(geom::Circle::new(c.center.xy(), c.radius))],
            EntityKind::Arc(a) => vec![Prim::Seg(Segment::Arc { arc: geom::Arc::new(a.center.xy(), a.radius, a.start, a.end), ccw: true })],
            EntityKind::LwPolyline(p) => p.outline().segments().into_iter().map(Prim::Seg).collect(),
            EntityKind::Text(t) | EntityKind::Paragraph(Paragraph { text: t, .. }) => vec![Prim::Point(t.insert.xy())],
            EntityKind::Insert(i) => vec![Prim::Point(i.insert.xy())],
            EntityKind::Solid(s) => {
                let [a, b, c, d] = s.corners;
                vec![Prim::Fill([a, b, d, c].map(Vec3::xy).to_vec())]
            }
            EntityKind::Wipeout(w) => joined(&w.closed_boundary()),
            EntityKind::Picture(p) => vec![Prim::Fill(p.corners().to_vec())],
        }
    }

    /// Moves, turns, scales or mirrors it. Scaled unevenly, a radius, a width and a height take the mean scale.
    pub fn transform(&mut self, m: &Mat3) {
        let place = |p: &mut Vec3| (p.x, p.y) = (m.apply(p.xy()).x, m.apply(p.xy()).y);
        let (s, turn, mirror) = (m.scale_factor(), m.rotation(), m.is_mirroring());
        if let EntityKind::Paragraph(p) = self {
            p.width *= s;
        }
        match self {
            EntityKind::Line(l) => {
                place(&mut l.a);
                place(&mut l.b);
            }
            EntityKind::Point(p) => place(&mut p.p),
            EntityKind::Circle(c) => {
                place(&mut c.center);
                c.radius *= s;
            }
            EntityKind::Arc(a) => {
                let ends = [a.start, a.end].map(|angle| m.apply(Vec2::polar(a.center.xy(), a.radius, angle)));
                place(&mut a.center);
                a.radius *= s;
                let [start, end] = ends.map(|p| a.center.xy().angle_to(p));
                // Mirrored, the arc runs the other way round.
                (a.start, a.end) = if mirror { (end, start) } else { (start, end) };
            }
            EntityKind::LwPolyline(p) => {
                for v in &mut p.vertices {
                    v.p = m.apply(v.p);
                    v.start_width *= s;
                    v.end_width *= s;
                    if mirror {
                        v.bulge = -v.bulge;
                    }
                }
                p.const_width *= s;
            }
            EntityKind::Text(t) | EntityKind::Paragraph(Paragraph { text: t, .. }) => {
                place(&mut t.insert);
                if let Some(a) = &mut t.align_pt {
                    place(a);
                }
                t.height *= s;
                // Mirrored text keeps reading left to right.
                t.rotation = norm_angle(t.rotation + if mirror { 0.0 } else { turn });
            }
            EntityKind::Insert(i) => {
                place(&mut i.insert);
                (i.scale.x, i.scale.y, i.scale.z) = (i.scale.x * s, i.scale.y * s, i.scale.z * s);
                // Mirrored: the X scale changes sign, and the rotation is half a turn plus twice the mirror line's
                // angle (`turn`) less the old one.
                i.rotation = if mirror {
                    i.scale.x = -i.scale.x;
                    let turned = norm_angle(i.rotation + turn);
                    norm_angle(geom::PI + turn - (turned - turn))
                } else {
                    norm_angle(i.rotation + turn)
                };
            }
            EntityKind::Solid(so) => so.corners.iter_mut().for_each(place),
            EntityKind::Wipeout(w) => w.boundary.iter_mut().for_each(|p| *p = m.apply(*p)),
            EntityKind::Picture(p) => {
                p.center = m.apply(p.center);
                p.size = p.size * s;
                // A mirrored picture still reads left to right, as a text does.
                p.rotation = norm_angle(p.rotation + if mirror { 0.0 } else { turn });
            }
        }
    }

    /// The points it is changed by, in the order they are shown.
    pub fn grips(&self) -> Vec<Vec2> {
        match self {
            EntityKind::Line(l) => vec![l.a.xy(), l.a.xy().mid(l.b.xy()), l.b.xy()],
            EntityKind::Point(p) => vec![p.p.xy()],
            EntityKind::Circle(c) => {
                let (o, r) = (c.center.xy(), c.radius);
                vec![o, o + Vec2::X * r, o + Vec2::Y * r, o - Vec2::X * r, o - Vec2::Y * r]
            }
            EntityKind::Arc(a) => {
                let g = geom::Arc::new(a.center.xy(), a.radius, a.start, a.end);
                vec![g.start_point(), g.mid_point(), g.end_point(), a.center.xy()]
            }
            EntityKind::LwPolyline(p) => {
                let pieces = p.outline().segments();
                p.vertices.iter().enumerate().flat_map(|(i, v)| [Some(v.p), pieces.get(i).map(Segment::mid)]).flatten().collect()
            }
            EntityKind::Text(t) | EntityKind::Paragraph(Paragraph { text: t, .. }) => vec![t.justify_point()],
            EntityKind::Insert(i) => vec![i.insert.xy()],
            EntityKind::Solid(s) => s.corners.map(Vec3::xy).to_vec(),
            EntityKind::Wipeout(w) => w.vertices().to_vec(),
            EntityKind::Picture(p) => std::iter::once(p.center).chain(p.corners()).collect(),
        }
    }
}
