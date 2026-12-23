//! The bytes of a DXF file as shapes and as a drawing, through `craft-dxf`.
//!
//! # Semantics
//! - [`shape`] places one object of the file in the drawing: an object drawn in a plane of its own (DXF's
//!   extrusion direction) comes out as seen from above, and one drawn from behind comes out mirrored, its text
//!   still readable.
//! - An object that is not one of our shapes is named in words, for the caller to count or refuse.
//! - [`read`] makes a whole drawing: its layers, line types, text styles, blocks, groups and model space. It
//!   refuses a file with an object it cannot keep, by name.
//!
//! How an object's own plane, a mirrored text or a tilted line is placed follows CADCraft's DXF reader
//! (`crates/io/src/dxf_read`, MIT or Apache-2.0).
//!
//! Excluded: how much of a file is read ([`super::dxf::Caps`]), exploding blocks ([`super::dxf`]), layouts, and
//! drawings other than DXF.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use craft_dxf::model::{self as m, Document as DxfDocument, ocs_to_wcs};
use craft_dxf::{DxfError, Tag as DxfTag};
use ecad_canvas::doc::color::{Color, Rgb};
use ecad_canvas::doc::{
    Arc as ArcShape, Block, Circle, Common, DashElement, Drawing, Ellipse, Entity, EntityKind, Group, HAlign, HVal, Handle, Insert, Layer, Line,
    Linetype, Lineweight, LwPolyline, MText, Point, Polyline3d, Solid, Text, TextStyle, Transparency, VAlign, Wipeout,
};
use ecad_canvas::geom::{PolyVertex, Spline, Vec2, Vec3};
use ecad_model::geometry::units::{Degrees, Radians};

use super::dxf::unreadable;
use crate::ProjectError;

use std::f64::consts::{PI, TAU};

/// How far a plane's direction may be off upright and still count as upright.
const UPRIGHT: f64 = 1e-3;
/// Longest step along an arc that is drawn as points, as an angle.
const ARC_STEP: f64 = PI / 36.0;

/// The file's groups.
///
/// # Errors
/// Why the file does not read, in words.
pub fn tags(bytes: &[u8]) -> Result<Vec<DxfTag>, ProjectError> {
    craft_dxf::parse(bytes).map_err(|e| match e {
        DxfError::TooLarge { .. } | DxfError::OutOfMemory { .. } => unreadable("it is too large"),
        e => unreadable(&e.to_string()),
    })
}

/// The file `tags` hold.
///
/// # Errors
/// It has no sections, so it is not a drawing.
pub fn document(tags: &[DxfTag]) -> Result<DxfDocument<'_>, ProjectError> {
    let doc = DxfDocument::read(tags);
    if doc.sections == 0 { Err(unreadable("it holds no drawing")) } else { Ok(doc) }
}

fn radians(d: f64) -> f64 {
    Radians::from(Degrees(d)).0
}

fn vec(p: m::Point) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

fn angle(a: f64) -> f64 {
    a.rem_euclid(TAU)
}

/// The plane an object is drawn in.
#[derive(Clone, Copy)]
struct Plane(m::Point);

impl Plane {
    /// `p` of the plane in the drawing.
    fn at(self, p: m::Point) -> Vec3 {
        vec(ocs_to_wcs(self.0, p))
    }

    /// Seen from behind.
    fn mirrored(self) -> bool {
        self.0[2] < 0.0
    }

    /// Neither flat nor flat from behind.
    fn tilted(self) -> bool {
        let [x, y, z] = self.0;
        let len = (x * x + y * y + z * z).sqrt();
        len.is_finite() && len > 1e-12 && x.hypot(y) > UPRIGHT * len
    }

    /// Where direction `a` of the plane runs, seen from above; `a` itself when it is seen end on.
    fn direction(self, a: f64) -> f64 {
        let (sin, cos) = a.sin_cos();
        let d = self.at([cos, sin, 0.0]);
        if d.x.hypot(d.y) > 1e-12 { d.y.atan2(d.x) } else { a }
    }
}

/// `e` as a shape of the drawing, or what it is, in words (`hatches`).
///
/// # Errors
/// An object that is not one of our shapes, by its kind.
pub fn shape(e: &m::Entity) -> Result<EntityKind, &'static str> {
    let plane = Plane(e.common.extrusion);
    Ok(match &e.kind {
        m::EntityKind::Line { start, end } => EntityKind::Line(Line { a: vec(*start), b: vec(*end) }),
        m::EntityKind::Point { location, angle } => EntityKind::Point(Point { p: vec(*location), angle: radians(*angle) }),
        m::EntityKind::Circle { center, radius } => EntityKind::Circle(Circle { center: plane.at(*center), radius: radius.abs() }),
        m::EntityKind::Arc { center, radius, start_angle, end_angle } => {
            let (mut start, mut end) = (radians(*start_angle), radians(*end_angle));
            if plane.mirrored() {
                (start, end) = (angle(PI - end), angle(PI - start));
            }
            EntityKind::Arc(ArcShape { center: plane.at(*center), radius: radius.abs(), start, end })
        }
        m::EntityKind::Ellipse { center, major, ratio, start, end } => {
            let (mut s, mut t) = (*start, *end);
            // Drawn from behind, an ellipse runs the other way; a whole one looks the same.
            if plane.mirrored() && ((t - s).abs() - TAU).abs() > 1e-9 {
                (s, t) = (angle(-t), angle(-s));
            }
            EntityKind::Ellipse(Ellipse { center: vec(*center), major: vec(*major), ratio: ratio.clamp(1e-9, 1.0), start: s, end: t })
        }
        m::EntityKind::LwPolyline(p) => {
            let vertex = |v: &m::LwVertex| PolyVertex { p: Vec2::new(v.x, v.y), bulge: v.bulge, start_width: v.start_width, end_width: v.end_width };
            let line = p.vertices.iter().map(vertex).collect();
            EntityKind::LwPolyline(polyline(plane, line, p.closed, p.const_width, p.elevation, p.plinegen))
        }
        m::EntityKind::Polyline(p) if p.flags & (16 | 64) != 0 => return Err("other shapes"),
        m::EntityKind::Polyline(p) => {
            // Vertices that only steer a smoothed line are not on it.
            let on_it = p.vertices.iter().filter(|v| v.flags & 16 == 0);
            let closed = p.flags & 1 != 0;
            if p.flags & 8 != 0 {
                EntityKind::Polyline3d(Polyline3d { points: on_it.map(|v| vec(v.location)).collect(), closed })
            } else {
                let vertex = |v: &m::Vertex| PolyVertex {
                    p: Vec2::new(v.location[0], v.location[1]),
                    bulge: v.bulge,
                    start_width: v.start_width,
                    end_width: v.end_width,
                };
                let width = p.start_width.min(p.end_width).max(0.0);
                EntityKind::LwPolyline(polyline(plane, on_it.map(vertex).collect(), closed, width, p.elevation, p.flags & 128 != 0))
            }
        }
        m::EntityKind::Spline(s) => EntityKind::Spline(spline(s)),
        m::EntityKind::Text(t) => EntityKind::Text(text(plane, t)),
        m::EntityKind::MText(t) => EntityKind::MText(mtext(plane, t)),
        m::EntityKind::Insert(i) => EntityKind::Insert(insert(plane, i)),
        m::EntityKind::Solid { corners } | m::EntityKind::Trace { corners } => EntityKind::Solid(Solid { corners: corners.map(|c| plane.at(c)) }),
        m::EntityKind::Hatch(_) => return Err("hatches"),
        m::EntityKind::Dimension(_) => return Err("dimensions"),
        m::EntityKind::Image(_) => return Err("images"),
        // A picture without a file: its outline is in pixels from the middle of the top left one, y down.
        m::EntityKind::Wipeout(i) => {
            let (o, u, v) = (vec(i.insert), vec(i.u), vec(i.v));
            let at = |[x, y]: &[f64; 2]| {
                let p = o + u * (x + 0.5) + v * (0.5 - y);
                Vec2::new(p.x, p.y)
            };
            EntityKind::Wipeout(Wipeout { boundary: i.clip.iter().map(at).collect() })
        }
        m::EntityKind::Leader(_) | m::EntityKind::MLeader(_) => return Err("leaders"),
        m::EntityKind::Table(_) => return Err("tables"),
        _ => return Err("other shapes"),
    })
}

fn polyline(plane: Plane, mut vertices: Vec<PolyVertex>, closed: bool, const_width: f64, elevation: f64, plinegen: bool) -> LwPolyline {
    if plane.tilted() {
        vertices = flat(plane, &vertices, closed, elevation);
    } else if plane.mirrored() {
        for v in &mut vertices {
            v.p.x = -v.p.x;
            v.bulge = -v.bulge;
        }
    }
    LwPolyline { vertices, closed, const_width, elevation, plinegen }
}

/// A line of a tilted plane as seen from above: its arcs, no longer round, as short straight pieces.
fn flat(plane: Plane, vertices: &[PolyVertex], closed: bool, elevation: f64) -> Vec<PolyVertex> {
    let mut out = Vec::with_capacity(vertices.len());
    let mut put = |p: Vec2| {
        let q = plane.at([p.x, p.y, elevation]);
        out.push(PolyVertex { p: Vec2::new(q.x, q.y), ..PolyVertex::default() });
    };
    for (i, v) in vertices.iter().enumerate() {
        put(v.p);
        let next = vertices.get(i + 1).or(if closed { vertices.first() } else { None });
        if let Some(next) = next.filter(|_| v.bulge != 0.0 && v.bulge.is_finite()) {
            // The arc from `v` to `next` turns by four times the angle whose tangent is the bulge.
            let turn = 4.0 * v.bulge.atan();
            let chord = next.p - v.p;
            let centre = v.p + chord * 0.5 + Vec2::new(-chord.y, chord.x) * ((1.0 - v.bulge * v.bulge) / (4.0 * v.bulge));
            let from = v.p - centre;
            let steps = (turn.abs() / ARC_STEP).ceil().max(1.0);
            let mut k = 1.0;
            while k < steps {
                let (sin, cos) = (turn * k / steps).sin_cos();
                put(centre + Vec2::new(from.x * cos - from.y * sin, from.x * sin + from.y * cos));
                k += 1.0;
            }
        }
    }
    out
}

fn spline(s: &m::Spline) -> Spline {
    let flat = |ps: &[m::Point]| ps.iter().map(|p| Vec2::new(p[0], p[1])).collect::<Vec<_>>();
    let closed = s.flags & 1 != 0;
    let mut fit = flat(&s.fit);
    // A closed curve names its first point again at the end.
    if closed && fit.len() > 3 && fit.first() == fit.last() {
        fit.pop();
    }
    let degree = usize::try_from(s.degree.clamp(1, 10)).unwrap_or(3);
    let mut out = Spline { degree, knots: s.knots.clone(), control: flat(&s.control), weights: s.weights.clone(), fit, closed, ..Spline::default() };
    if out.is_valid() {
        return out;
    }
    if out.fit.len() >= 2 {
        let tangent = |t: Option<m::Point>| t.map(|p| Vec2::new(p[0], p[1]));
        out.fit_opts.start_tangent = tangent(s.start_tangent);
        out.fit_opts.end_tangent = tangent(s.end_tangent);
        out.fit_opts.tolerance = if s.fit_tolerance > 1e-10 { s.fit_tolerance } else { 0.0 };
        return Spline::fit_with_end_derivatives(&out.fit, closed, out.fit_opts);
    }
    if out.control.len() >= 2 { Spline::from_control(out.control, degree) } else { out }
}

fn text(plane: Plane, t: &m::Text) -> Text {
    let halign = match t.halign {
        1 => HAlign::Center,
        2 => HAlign::Right,
        3 => HAlign::Aligned,
        4 => HAlign::Middle,
        5 => HAlign::Fit,
        _ => HAlign::Left,
    };
    let valign = match t.valign {
        1 => VAlign::Bottom,
        2 => VAlign::Middle,
        3 => VAlign::Top,
        _ => VAlign::Baseline,
    };
    let rotation = radians(t.rotation);
    let mut out = Text {
        insert: plane.at(t.insert),
        align_pt: t.align.map(|p| plane.at(p)),
        height: if t.height > 0.0 { t.height } else { 0.2 },
        value: t.value.clone(),
        rotation: if plane.tilted() && !plane.mirrored() { plane.direction(rotation) } else { rotation },
        width_factor: t.width_factor,
        oblique: radians(t.oblique),
        style: t.style.clone(),
        halign,
        valign,
        backwards: t.generation & 2 != 0,
        upside_down: t.generation & 4 != 0,
    };
    if plane.mirrored() {
        // The text runs the other way from its point: turned round to read, it ends there instead.
        out.rotation = angle(-rotation);
        let (insert, align) = (out.insert, out.align_pt.unwrap_or(out.insert));
        match halign {
            HAlign::Left => {
                out.halign = HAlign::Right;
                out.align_pt = Some(if valign == VAlign::Baseline { insert } else { align });
            }
            HAlign::Right => {
                out.halign = HAlign::Left;
                (out.insert, out.align_pt) = (align, Some(align));
            }
            HAlign::Aligned | HAlign::Fit => (out.insert, out.align_pt) = (align, Some(insert)),
            HAlign::Center | HAlign::Middle => {}
        }
    }
    if out.halign == HAlign::Left && valign == VAlign::Baseline {
        out.align_pt = None;
    }
    out
}

fn mtext(plane: Plane, t: &m::MText) -> MText {
    let mut rotation = match t.direction {
        Some([x, y, _]) if x != 0.0 || y != 0.0 => y.atan2(x),
        _ => radians(t.rotation),
    };
    let mut attach = t.attach.clamp(1, 9);
    if plane.mirrored() {
        // Turned round to read, its left and right change places.
        rotation = angle(rotation + PI);
        attach = match attach {
            1 | 4 | 7 => attach + 2,
            3 | 6 | 9 => attach - 2,
            middle => middle,
        };
    }
    MText {
        insert: vec(t.insert),
        height: if t.height > 0.0 { t.height } else { 0.2 },
        width: t.width,
        attach,
        rotation,
        style: t.style.clone(),
        contents: t.contents.clone(),
        line_spacing: t.line_spacing,
        line_spacing_exact: t.line_spacing_exact,
        columns: None,
        background: None,
    }
}

fn insert(plane: Plane, i: &m::Insert) -> Insert {
    // Only flat from behind: a tilted reference cannot be held, and stays where the file puts it.
    let mirrored = plane.mirrored() && !plane.tilted();
    let sign = if mirrored { -1.0 } else { 1.0 };
    let count = |n: i64| u32::try_from(n.clamp(1, 10_000)).unwrap_or(1);
    let [x, y, z] = i.scale;
    Insert {
        block: i.block.clone(),
        insert: if mirrored { plane.at(i.insert) } else { vec(i.insert) },
        scale: Vec3::new(sign * x, y, z),
        rotation: sign * radians(i.rotation),
        attribs: Vec::new(),
        cols: count(i.columns),
        rows: count(i.rows),
        col_spacing: sign * i.column_spacing,
        row_spacing: i.row_spacing,
        clip: None,
    }
}

fn colour(c: m::Color) -> Color {
    match c {
        m::Color::ByLayer => Color::ByLayer,
        m::Color::ByBlock => Color::ByBlock,
        m::Color::Index(i) => Color::Index(i),
        m::Color::Rgb([r, g, b]) => Color::True(Rgb(r, g, b)),
    }
}

fn weight(w: m::Lineweight) -> Lineweight {
    match w {
        m::Lineweight::ByLayer => Lineweight::ByLayer,
        m::Lineweight::ByBlock => Lineweight::ByBlock,
        m::Lineweight::Default => Lineweight::Default,
        m::Lineweight::Hundredths(v) => Lineweight::Mm100(v),
    }
}

/// The transparency in percent of an opacity of 0 to 255.
fn percent(alpha: u8) -> u8 {
    u8::try_from(((255 - u32::from(alpha)) * 100 + 127) / 255).unwrap_or(0).min(90)
}

fn common(c: &m::Common) -> Common {
    Common {
        layer: c.layer.clone(),
        color: colour(c.color),
        linetype: c.linetype.clone().unwrap_or_else(|| "ByLayer".into()),
        lineweight: weight(c.lineweight),
        ltscale: c.ltscale,
        transparency: match c.transparency {
            m::Transparency::ByLayer => Transparency::ByLayer,
            m::Transparency::ByBlock => Transparency::ByBlock,
            m::Transparency::Alpha(a) => Transparency::Percent(percent(a)),
        },
        visible: c.visible,
        // The shape's points are the drawing's own by now ([`shape`]).
        ..Common::default()
    }
}

/// The objects of a file, each with a handle no other has.
struct Handles {
    taken: HashSet<u64>,
}

impl Handles {
    fn entity(&mut self, d: &mut Drawing, e: &m::EntityRecord<'_>) -> Result<Entity, ProjectError> {
        let e = m::Entity::read(e);
        let kind = shape(&e).map_err(|what| unreadable(&format!("it holds {what}, which a page cannot keep")))?;
        let own = e.common.handle.filter(|h| self.taken.insert(*h)).map(Handle);
        let handle = own.unwrap_or_else(|| {
            let h = d.new_handle();
            self.taken.insert(h.0);
            h
        });
        Ok(Entity { handle, common: common(&e.common), kind })
    }
}

/// `bytes` as a drawing.
///
/// # Errors
/// Why the file does not read, or the kind of object in it that a page cannot keep, in words.
pub fn read(bytes: &[u8]) -> Result<Drawing, ProjectError> {
    let tags = tags(bytes)?;
    let doc = document(&tags)?;
    let mut d = Drawing::new_metric();
    header(&mut d, &doc);
    tables(&mut d, &doc);
    // New handles start above every handle of the file.
    let used = tags.iter().filter(|t| t.code == 5).filter_map(|t| m::parse_handle(&t.str())).max().unwrap_or(0);
    d.handseed = d.handseed.max(used.saturating_add(1));
    let mut handles = Handles { taken: HashSet::new() };
    for e in doc.entities.iter().filter(|e| !e.paper_space()) {
        let e = handles.entity(&mut d, e)?;
        d.model.push(e);
    }
    for b in doc.blocks.iter().filter(|b| !b.name.is_empty() && !is_space(b.name)) {
        let mut block = Block::new(b.name);
        block.base = vec(b.base());
        block.description = b.description().unwrap_or_default();
        for e in &b.entities {
            block.entities.push(handles.entity(&mut d, e)?);
        }
        d.blocks.insert(b.name.to_string(), Arc::new(block));
    }
    let names = doc.dictionary_names();
    for g in doc.objects_of("GROUP") {
        let groups = g.groups();
        let Some(name) = g.handle().and_then(|h| names.get(&h)) else { continue };
        let members = g.tags.iter().filter(|t| t.code == 340).filter_map(|t| m::parse_handle(&t.str())).map(Handle).collect();
        let description = groups.s(300).unwrap_or_default();
        d.groups.push(Group { name: (*name).to_string(), description, selectable: groups.i_or(71, 1) != 0, members });
    }
    Ok(d)
}

/// A block that holds the model or a layout, not a block of the drawing.
pub fn is_space(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    name.starts_with("*MODEL_SPACE") || name.starts_with("*PAPER_SPACE")
}

fn header(d: &mut Drawing, doc: &DxfDocument<'_>) {
    for name in ["INSUNITS", "MEASUREMENT", "LWDISPLAY", "LWDEFAULT", "LUNITS"] {
        if let Some(v) = doc.header.i(name) {
            d.header.set_i64(name, v);
        }
    }
    d.header.set_f64("LTSCALE", doc.header.ltscale());
    for name in ["LIMMIN", "LIMMAX", "INSBASE"] {
        if let Some(p) = doc.header.point(name) {
            d.header.set(name, HVal::Point(vec(p)));
        }
    }
}

/// The tables of the file; one it leaves out stays as in a new drawing.
fn tables(d: &mut Drawing, doc: &DxfDocument<'_>) {
    let styles: HashMap<u64, &str> = doc.table_names("STYLE");
    let layers: Vec<Layer> = doc
        .layers()
        .into_iter()
        .map(|l| Layer {
            name: l.name,
            color: colour(l.color),
            linetype: l.linetype,
            lineweight: weight(l.lineweight),
            on: l.on,
            frozen: l.frozen,
            locked: l.locked,
            plot: l.plot,
            transparency: if let m::Transparency::Alpha(a) = l.transparency { percent(a) } else { 0 },
            description: l.description.unwrap_or_default(),
            vp_freeze_new: l.vp_freeze_new,
            ..Layer::default()
        })
        .collect();
    if !layers.is_empty() {
        d.layers = layers.into();
    }
    let element = |e: m::DashElement| DashElement {
        length: e.length,
        text: e.text,
        shape: e.shape,
        style: e.style.and_then(|h| styles.get(&h)).map(|s| (*s).to_string()),
        scale: e.scale,
        rotation: radians(e.rotation),
        offset: Vec2::new(e.offset[0], e.offset[1]),
        absolute: e.absolute,
    };
    for l in doc.linetypes() {
        if d.linetypes.iter().all(|x| !x.name.eq_ignore_ascii_case(&l.name)) {
            d.linetypes.push(Linetype { name: l.name, description: l.description, pattern: l.pattern.into_iter().map(element).collect() });
        }
    }
    let text_styles: Vec<TextStyle> = doc
        .text_styles()
        .into_iter()
        .filter(|s| !s.shape_file)
        .map(|s| TextStyle {
            name: s.name,
            font: s.font_file,
            big_font: s.big_font,
            height: s.height,
            width_factor: s.width_factor,
            oblique: radians(s.oblique),
            backwards: s.backwards,
            upside_down: s.upside_down,
            vertical: s.vertical,
            annotative: s.annotative,
        })
        .collect();
    if !text_styles.is_empty() {
        d.text_styles = text_styles.into();
    }
}
