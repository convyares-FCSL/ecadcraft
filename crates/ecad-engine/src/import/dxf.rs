//! Reading a DXF a person brings in: title blocks, logos and background drawings.
//!
//! # Semantics
//! - The file is read with `craft-dxf` and its model space exploded through block references, to a depth of
//!   [`Caps::max_depth`]; a deeper or cyclic block stops there and is counted as skipped.
//! - Lines, polylines, arcs, circles, solids and texts are kept as primitives, each with its layer (an entity on
//!   layer `0` inside a block takes the reference's layer, as DXF says). With [`Caps::curves`] ellipses and
//!   splines are kept as polylines and mtexts as one text per line. Everything else is skipped and counted by kind
//!   (`hatches`, `dimensions`, `images`…).
//! - Caps come before work: a file over [`Caps::max_bytes`] is refused unread; reading stops ([`Read::over`])
//!   past [`Caps::max_shapes`] kept, [`Caps::max_points`] points kept, or [`Caps::max_visits`] entities visited
//!   (kept or skipped, block references included), so a small file whose blocks fan out stops early; a shape with
//!   a coordinate that is not finite or beyond [`Caps::max_coord`] is skipped and counted; texts are cut to
//!   [`Caps::max_text`] characters.
//! - The attributes of a block reference are texts, as they stand in the drawing.
//! - Nothing the DXF names outside itself (xrefs, images, fonts) is opened.
//!
//! Excludes: what each caller does with the shapes (title-block items, a logo, an underlay's drawing).

use std::collections::{BTreeMap, HashMap};

use ecad_canvas::doc::{EntityKind, Prim};
use ecad_canvas::geom::{Mat3, Segment, Vec2};
use ecad_model::geometry::units::Radians;

use ecad_model::{Primitive, Pt, TextHAlign, TextVAlign};

use super::curves::Paragraph;
use super::dxf_file::{self, Shape};
use crate::ProjectError;

/// What a read keeps and how far it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caps {
    /// Largest file read, in bytes.
    pub max_bytes: usize,
    /// Most shapes kept; reading stops past it.
    pub max_shapes: usize,
    /// Most points kept, all shapes together; reading stops past it.
    pub max_points: usize,
    /// Most entities visited, kept or skipped, block references included; reading stops past it.
    pub max_visits: usize,
    /// Deepest block nesting exploded.
    pub max_depth: usize,
    /// Largest coordinate kept, either way, in drawing units.
    pub max_coord: f64,
    /// Longest text kept, in characters.
    pub max_text: usize,
    /// Keep ellipses and splines (as polylines) and mtexts (as texts).
    pub curves: bool,
}

impl Caps {
    /// Title blocks and logos.
    pub const TITLE_BLOCK: Caps = Caps {
        max_bytes: 16 * 1024 * 1024,
        max_shapes: 50_000,
        max_points: 1_000_000,
        max_visits: 2_000_000,
        max_depth: 8,
        max_coord: 1.0e9,
        max_text: 1_000,
        curves: false,
    };
    /// A page's background drawing.
    pub const UNDERLAY: Caps = Caps {
        max_bytes: 16 * 1024 * 1024,
        max_shapes: 200_000,
        max_points: 4_000_000,
        max_visits: 2_000_000,
        max_depth: 8,
        max_coord: 10_000.0,
        max_text: 1_000,
        curves: true,
    };
}

/// Which cap stopped a read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    /// More shapes than [`Caps::max_shapes`].
    Shapes,
    /// More points than [`Caps::max_points`].
    Points,
    /// More entities than [`Caps::max_visits`] after the blocks are exploded.
    Visits,
}

impl Over {
    /// The refusal in words, with the cap of `caps` that was passed.
    pub fn words(self, caps: &Caps) -> String {
        let n = ecad_model::objects::title_block::group;
        match self {
            Over::Shapes => format!("The drawing has more than {} shapes.", n(caps.max_shapes)),
            Over::Points => format!("The drawing has more than {} points.", n(caps.max_points)),
            Over::Visits => format!("The drawing has more than {} entities after its blocks are exploded.", n(caps.max_visits)),
        }
    }
}

/// What a DXF holds, exploded: its shapes in drawing units with their layers, and what was skipped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    pub prims: Vec<Primitive>,
    /// Each shape's layer, an index into [`Read::layer_names`].
    pub layers: Vec<u16>,
    pub layer_names: Vec<String>,
    /// How many entities were skipped in all.
    pub skipped: usize,
    /// The skipped entities by kind, in words (`hatches`).
    pub skipped_kinds: BTreeMap<&'static str, usize>,
    /// The cap that stopped reading, when one did.
    pub over: Option<Over>,
}

impl Read {
    /// The layer of shape `i`.
    pub fn layer(&self, i: usize) -> &str {
        self.layers.get(i).and_then(|l| self.layer_names.get(usize::from(*l))).map_or("0", String::as_str)
    }

    /// The skipped kinds in words, most first: `412 hatches, 3 dimensions`.
    pub fn skipped_words(&self) -> String {
        let mut kinds: Vec<(&str, usize)> = self.skipped_kinds.iter().map(|(k, n)| (*k, *n)).collect();
        kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        kinds.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", ")
    }
}

/// The refusal for a file that does not read.
pub fn unreadable(reason: &str) -> ProjectError {
    ProjectError::refused(format!("This file is not a DXF we can read: {}.", reason.trim_end_matches('.')))
}

/// Read `bytes` as a DXF and explode its model space within `caps`.
///
/// # Errors
/// The file is larger than the caps allow, or does not read as a DXF, in words.
pub fn read(bytes: &[u8], caps: &Caps) -> Result<Read, ProjectError> {
    if bytes.len() > caps.max_bytes {
        return Err(unreadable(&format!("it is larger than {} MB", caps.max_bytes / (1024 * 1024))));
    }
    let tags = dxf_file::tags(bytes)?;
    let doc = dxf_file::document(&tags)?;
    let mut blocks = HashMap::new();
    for b in &doc.blocks {
        // Names are the same in any case; the last block of a name counts.
        let block =
            Block { base: Vec2::new(b.base()[0], b.base()[1]), xref: b.is_xref(), objects: b.entities.iter().flat_map(Object::read).collect() };
        blocks.insert(b.name.to_uppercase(), block);
    }
    let model: Vec<Object> = doc.entities.iter().filter(|e| !e.paper_space()).flat_map(Object::read).collect();
    let mut w = Walk { blocks: &blocks, caps, out: Read::default(), names: BTreeMap::new(), points: 0, visits: 0 };
    w.walk(&model, Mat3::translate(Vec2::new(0.0, 0.0)), 0, None);
    Ok(w.out)
}

/// One object of the file: its layer, and its shape or what it is in words.
struct Object {
    layer: String,
    shape: Result<Shape, &'static str>,
}

impl Object {
    /// The object, then the attributes it shows. The definition of an attribute is no shape.
    fn read(e: &craft_dxf::model::EntityRecord<'_>) -> Vec<Object> {
        if dxf_file::is_definition(e) {
            return Vec::new();
        }
        let e = craft_dxf::model::Entity::read(e);
        let texts = dxf_file::attributes(&e).into_iter().map(|(c, kind)| Object { layer: c.layer, shape: Ok(Shape::Drawn(kind)) });
        std::iter::once(Object { shape: dxf_file::shape(&e), layer: e.common.layer.clone() }).chain(texts).collect()
    }
}

struct Block {
    base: Vec2,
    /// Another file's drawing, which is not opened.
    xref: bool,
    objects: Vec<Object>,
}

struct Walk<'a> {
    /// By name, in capitals.
    blocks: &'a HashMap<String, Block>,
    caps: &'a Caps,
    out: Read,
    names: BTreeMap<String, u16>,
    /// Points kept so far.
    points: usize,
    /// Entities visited so far.
    visits: usize,
}

impl Walk<'_> {
    fn skip(&mut self, kind: &'static str) {
        self.out.skipped += 1;
        *self.out.skipped_kinds.entry(kind).or_insert(0) += 1;
    }

    fn layer_index(&mut self, name: &str) -> u16 {
        if let Some(i) = self.names.get(name) {
            return *i;
        }
        let i = u16::try_from(self.out.layer_names.len()).unwrap_or(u16::MAX);
        if i < u16::MAX {
            self.out.layer_names.push(name.to_string());
            self.names.insert(name.to_string(), i);
        }
        i
    }

    fn push(&mut self, p: Primitive, layer: &str) {
        if self.out.prims.len() >= self.caps.max_shapes {
            self.out.over = Some(Over::Shapes);
            return;
        }
        let points = match &p {
            Primitive::Line { .. } => 2,
            Primitive::Polyline { vertices, .. } => vertices.len(),
            _ => 1,
        };
        if self.points + points > self.caps.max_points {
            self.out.over = Some(Over::Points);
            return;
        }
        if !self.fits(&p) {
            self.skip("shapes outside the sheet");
            return;
        }
        let p = match p {
            Primitive::Text { at, height, rotation, value, halign, valign, width } => {
                Primitive::Text { at, height, rotation, value: value.chars().take(self.caps.max_text).collect(), halign, valign, width }
            }
            p => p,
        };
        let l = self.layer_index(layer);
        self.points += points;
        self.out.prims.push(p);
        self.out.layers.push(l);
    }

    fn walk(&mut self, objects: &[Object], m: Mat3, depth: usize, inherited: Option<&str>) {
        for e in objects {
            if self.out.over.is_some() {
                return;
            }
            self.visits += 1;
            if self.visits > self.caps.max_visits {
                self.out.over = Some(Over::Visits);
                return;
            }
            let own = e.layer.as_str();
            let layer = match inherited {
                Some(outer) if own == "0" || own.is_empty() => outer.to_string(),
                _ => own.to_string(),
            };
            let shape = match &e.shape {
                Ok(shape) => shape,
                Err(what) => {
                    self.skip(what);
                    continue;
                }
            };
            if let Shape::Drawn(EntityKind::Insert(i)) = shape {
                let Some(block) = self.blocks.get(&i.block.to_uppercase()) else {
                    self.skip("references to missing blocks");
                    continue;
                };
                if block.xref {
                    self.skip("xrefs");
                    continue;
                }
                if depth >= self.caps.max_depth {
                    self.skip("blocks nested too deep");
                    continue;
                }
                let local = Mat3::translate(Vec2::new(i.insert.x, i.insert.y))
                    .then_before(Mat3::rotate(i.rotation))
                    .then_before(Mat3::scale(i.scale.x, i.scale.y))
                    .then_before(Mat3::translate(Vec2::new(-block.base.x, -block.base.y)));
                self.walk(&block.objects, m.then_before(local), depth + 1, Some(&layer));
                continue;
            }
            self.shape(shape, &m, &layer);
        }
    }

    /// `shape` where `m` puts it.
    fn shape(&mut self, shape: &Shape, m: &Mat3, layer: &str) {
        match shape {
            Shape::Drawn(kind) => {
                let mut kind = kind.clone();
                kind.transform(m);
                self.entity(&kind, layer);
            }
            Shape::Paragraph(_) if !self.caps.curves => self.skip("mtexts"),
            _ if !self.caps.curves => self.skip("curves"),
            Shape::Ellipse(e) => self.line(&e.points(m), e.whole(), layer),
            Shape::Spline(s) => self.line(&s.points(m), false, layer),
            Shape::Lines { points, closed } => {
                let ends = points.iter().skip(1).chain(points.first().filter(|_| *closed));
                for (a, b) in points.iter().zip(ends) {
                    let (a, b) = (m.apply(*a), m.apply(*b));
                    self.push(Primitive::Line { a: Pt::new(a.x, a.y), b: Pt::new(b.x, b.y) }, layer);
                }
            }
            Shape::Paragraph(t) => self.paragraph(t, m, layer),
        }
    }

    fn line(&mut self, points: &[Vec2], closed: bool, layer: &str) {
        let vertices = points.iter().map(|p| Pt::new(p.x, p.y)).collect();
        self.push(Primitive::Polyline { vertices, closed, bulges: ecad_model::Bulges::STRAIGHT }, layer);
    }

    /// A paragraph as one text for each of its lines.
    fn paragraph(&mut self, t: &Paragraph, m: &Mat3, layer: &str) {
        let (along, up) = (m.apply_vec(Vec2::from_angle(t.rotation)), m.apply_vec(Vec2::from_angle(t.rotation).perp()));
        let (height, rotation) = (t.height * up.len(), along.angle());
        let spacing = if t.line_spacing.is_finite() && t.line_spacing > 0.0 { t.line_spacing } else { 1.0 };
        let down = Vec2::from_angle(rotation).perp() * -(height * 1.667 * spacing);
        let mut at = m.apply(t.at);
        for value in mtext_lines(&t.contents) {
            let (halign, valign) = (TextHAlign::Left, TextVAlign::Top);
            self.push(Primitive::Text { at: Pt::new(at.x, at.y), height, rotation: Radians(rotation), value, halign, valign, width: None }, layer);
            at += down;
        }
    }

    fn entity(&mut self, kind: &EntityKind, layer: &str) {
        match kind {
            EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle(_) | EntityKind::Text(_) | EntityKind::Paragraph(_) => {
                match crate::convert::primitive_from(kind) {
                    Some(p) => self.push(p, layer),
                    None => self.skip("texts with an alignment not kept"),
                }
            }
            EntityKind::LwPolyline(p) if p.vertices.iter().all(|v| v.bulge == 0.0) => {
                self.push(
                    Primitive::Polyline {
                        vertices: p.vertices.iter().map(|v| Pt::new(v.p.x, v.p.y)).collect(),
                        closed: p.closed,
                        bulges: ecad_model::Bulges::STRAIGHT,
                    },
                    layer,
                );
            }
            EntityKind::LwPolyline(_) => self.prims(kind, layer),
            EntityKind::Solid(s) => {
                // DXF corner order 1, 2, 4, 3 around the outline.
                let order = [0usize, 1, 3, 2];
                let v: Vec<Pt> = order.iter().filter_map(|i| s.corners.get(*i)).map(|c| Pt::new(c.x, c.y)).collect();
                self.push(Primitive::Polyline { vertices: v, closed: true, bulges: ecad_model::Bulges::STRAIGHT }, layer);
            }
            EntityKind::Wipeout(_) => self.skip("wipeouts"),
            // Placed by [`Walk::walk`].
            EntityKind::Insert(_) | EntityKind::Point(_) | EntityKind::Picture(_) => self.skip("other shapes"),
        }
    }

    /// Whether every coordinate of `p` is finite and within the caps either way.
    fn fits(&self, p: &Primitive) -> bool {
        let max = self.caps.max_coord;
        let ok = |v: f64| v.is_finite() && v.abs() <= max;
        let pt = |p: &Pt| ok(p.x) && ok(p.y);
        match p {
            Primitive::Line { a, b } => pt(a) && pt(b),
            Primitive::Polyline { vertices, .. } => !vertices.is_empty() && vertices.iter().all(pt),
            Primitive::Arc { center, radius, start, end } => pt(center) && ok(*radius) && start.is_finite() && end.is_finite(),
            Primitive::Circle { center, radius } => pt(center) && ok(*radius),
            Primitive::Text { at, height, rotation, width, .. } => pt(at) && ok(*height) && rotation.0.is_finite() && width.is_none_or(ok),
            Primitive::Point { at } => pt(at),
        }
    }

    /// `kind` as its straight and round pieces.
    fn prims(&mut self, kind: &EntityKind, layer: &str) {
        for prim in kind.prims() {
            match prim {
                Prim::Seg(Segment::Line(l)) => self.push(Primitive::Line { a: Pt::new(l.a.x, l.a.y), b: Pt::new(l.b.x, l.b.y) }, layer),
                Prim::Seg(Segment::Arc { arc, .. }) => {
                    self.push(
                        Primitive::Arc { center: Pt::new(arc.center.x, arc.center.y), radius: arc.radius, start: arc.start, end: arc.end },
                        layer,
                    );
                }
                // A drawing's other pieces are placed by [`Walk::entity`].
                Prim::Circle(_) | Prim::Point(_) | Prim::Fill(_) => self.skip("curves"),
            }
        }
    }
}

/// An mtext's contents as plain lines: paragraph breaks (`\P`) split lines, formatting codes (`\fArial|b1;`,
/// `\H2.5;`, braces) are dropped, and `\\`, `\{`, `\}` and `%%` codes stand for their character.
pub(crate) fn mtext_lines(contents: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut chars = contents.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => match chars.next() {
                Some('P') | Some('n') => lines.push(String::new()),
                Some(x @ ('\\' | '{' | '}')) => lines.last_mut().into_iter().for_each(|l| l.push(x)),
                Some('~') => lines.last_mut().into_iter().for_each(|l| l.push(' ')),
                Some('S') => {
                    // A stacked fraction `\S1/2;`: written as `1/2`.
                    for x in chars.by_ref() {
                        if x == ';' {
                            break;
                        }
                        let x = if x == '^' || x == '#' { '/' } else { x };
                        lines.last_mut().into_iter().for_each(|l| l.push(x));
                    }
                }
                // A character by its number: `\U+00B5`.
                Some('U' | 'u') if chars.next_if_eq(&'+').is_some() => {
                    let code = u32::from_str_radix(&chars.by_ref().take(4).collect::<String>(), 16).ok().and_then(char::from_u32);
                    lines.last_mut().into_iter().for_each(|l| l.push(code.unwrap_or('?')));
                }
                Some('L' | 'l' | 'O' | 'o' | 'K' | 'k') | None => {}
                Some(_) => {
                    // A code with a value up to `;` (`\fArial|b1;`, `\H2.5x;`, `\C1;`).
                    for x in chars.by_ref() {
                        if x == ';' {
                            break;
                        }
                    }
                }
            },
            c => lines.last_mut().into_iter().for_each(|l| l.push(c)),
        }
    }
    lines.into_iter().map(|l| l.trim_end().to_string()).filter(|l| !l.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::mtext_lines;

    #[test]
    fn mtext_codes_are_dropped_and_paragraphs_split() {
        assert_eq!(mtext_lines(r"{\fArial|b1;-K01}\P\H2.5;3RT2016\~1BB41 \S1/2;"), vec!["-K01", "3RT2016 1BB41 1/2"]);
        assert_eq!(mtext_lines(r"a\\b\{c\}"), vec![r"a\b{c}"]);
        assert!(mtext_lines(r"\P\P").is_empty());
    }
}
