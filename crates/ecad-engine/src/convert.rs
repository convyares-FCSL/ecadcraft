//! Conversion between ECAD items and canvas entities.
//!
//! Every conversion is checked by converting back: an entity is only accepted when the ECAD item
//! reproduces it exactly (projection fidelity). Anything else is reported as unsupported
//! rather than silently simplified.

use crate::ProjectError;
use ecad_canvas::doc::{
    Arc as CArc, Circle, Common, Entity, EntityKind, Fill, FillPattern as CPattern, HAlign, Handle, Insert, Line, Lineweight, LwPolyline, Paragraph,
    Point as CPoint, Text, VAlign,
};
use ecad_canvas::geom::{PolyVertex, Vec2, Vec3};
use ecad_model::geometry::units::Radians;
use ecad_model::{
    Bulges, Color, DefinitionId, Document, FillPattern, Item, ItemKind, LayerId, PageId, Placement, Primitive, Pt, ShapeFill, Style, SymbolInstance,
    TextHAlign, TextVAlign,
};

/// Layer that carries terminal markers in projected drawings. Reserved: users' edits on it are refused.
pub(crate) const MARKER_LAYER: &str = "ECAD-TERMINALS";
/// Prefix of projected block and group names. Reserved.
pub(crate) const ECAD_PREFIX: &str = "ECAD$";

/// Block name for a definition.
pub(crate) fn block_name(def: DefinitionId) -> String {
    format!("{ECAD_PREFIX}{:032x}", def.0)
}

/// Definition for a block name, if it is one of ours.
pub(crate) fn definition_of_block(name: &str) -> Option<DefinitionId> {
    let of = name.strip_prefix(ECAD_PREFIX)?;
    DefinitionId::parse(of.split_once('_').map_or(of, |(of, _)| of))
}

/// The block of item `id`, which places `def`: one of its own where it draws something else than its symbol starts with.
pub(crate) fn block_of(doc: &Document, id: ecad_model::ItemId, def: DefinitionId) -> String {
    doc.picture_of(id).map_or_else(|| block_name(def), |d| format!("{}_{:016x}", block_name(d.of), d.code))
}

/// The symbol a block of ours shows, as it is drawn there.
pub(crate) fn symbol_of_block<'a>(doc: &'a Document, name: &str) -> Option<&'a ecad_model::Definition> {
    let of = definition_of_block(name)?;
    let Some((_, code)) = name.strip_prefix(ECAD_PREFIX)?.split_once('_') else { return doc.definitions().get(&of) };
    doc.kept_pictures().find(|d| d.of == of && format!("{:016x}", d.code) == code).map(|d| &d.definition)
}

fn v3(p: Pt) -> Vec3 {
    Vec3::new(p.x, p.y, 0.0)
}
fn pt(v: Vec3) -> Pt {
    Pt::new(v.x, v.y)
}

fn color_to(c: Color) -> ecad_canvas::doc::color::Color {
    use ecad_canvas::doc::color::Color as C;
    match c {
        Color::ByLayer => C::ByLayer,
        Color::ByBlock => C::ByBlock,
        Color::Index(i) => C::Index(i),
        Color::Rgb(v) => C::True(ecad_canvas::doc::color::Rgb::from_u32(v)),
    }
}

fn color_from(c: ecad_canvas::doc::color::Color) -> Color {
    use ecad_canvas::doc::color::Color as C;
    match c {
        C::ByLayer => Color::ByLayer,
        C::ByBlock => Color::ByBlock,
        C::Index(i) => Color::Index(i),
        C::True(rgb) => Color::Rgb(rgb.to_u32()),
    }
}

/// A shape's fill on the canvas: one that is `in_place` covers what is behind it, any other lies under the drawing.
pub(crate) fn fill_to(f: ShapeFill, in_place: bool) -> Fill {
    let pattern = match f.pattern {
        FillPattern::Solid => CPattern::Solid,
        FillPattern::Lines { spacing } => CPattern::Lines { spacing },
        FillPattern::Dots { spacing } => CPattern::Dots { spacing },
    };
    Fill { pattern, color: color_to(f.color), in_place }
}

fn fill_from(f: Fill) -> ShapeFill {
    let pattern = match f.pattern {
        CPattern::Solid => FillPattern::Solid,
        CPattern::Lines { spacing } => FillPattern::Lines { spacing },
        CPattern::Dots { spacing } => FillPattern::Dots { spacing },
    };
    ShapeFill { pattern, color: color_from(f.color) }
}

/// Canvas common properties for an ECAD style.
pub(crate) fn common_for(style: &Style, layer_name: &str) -> Common {
    Common {
        layer: layer_name.to_string(),
        color: color_to(style.color),
        linetype: style.linetype.to_string(),
        lineweight: Lineweight::from_dxf(style.lineweight),
        ..Common::default()
    }
}

/// The canvas kind for a primitive.
pub(crate) fn kind_for_primitive(p: &Primitive) -> EntityKind {
    match p {
        Primitive::Line { a, b } => EntityKind::Line(Line { a: v3(*a), b: v3(*b) }),
        Primitive::Polyline { vertices, closed, bulges } => EntityKind::LwPolyline(LwPolyline {
            vertices: vertices
                .iter()
                .enumerate()
                .map(|(i, p)| PolyVertex { p: Vec2::new(p.x, p.y), bulge: bulges.at(i), start_width: 0.0, end_width: 0.0 })
                .collect(),
            closed: *closed,
            const_width: 0.0,
            fill: None,
        }),
        Primitive::Arc { center, radius, start, end } => EntityKind::Arc(CArc { center: v3(*center), radius: *radius, start: *start, end: *end }),
        Primitive::Circle { center, radius } => EntityKind::Circle(Circle { center: v3(*center), radius: *radius, fill: None }),
        Primitive::Text { at, height, rotation, value, halign, valign, width } => {
            // A justified text keeps its alignment point.
            let (h, v) = (engine_halign(*halign), engine_valign(*valign));
            let left = h == HAlign::Left && v == VAlign::Baseline;
            let text = Text {
                insert: v3(*at),
                align_pt: (!left).then(|| v3(*at)),
                height: *height,
                value: value.clone(),
                rotation: rotation.0,
                width_factor: 1.0,
                oblique: 0.0,
                style: ecad_drawing_style::text::PLACEHOLDER_STYLE.into(),
                halign: h,
                valign: v,
                backwards: false,
                upside_down: false,
            };
            match width {
                Some(width) => EntityKind::Paragraph(Paragraph { text, width: *width }),
                None => EntityKind::Text(text),
            }
        }
        Primitive::Point { at } => EntityKind::Point(CPoint { p: v3(*at), angle: 0.0 }),
    }
}

/// The engine's horizontal alignment of an ECAD one.
pub(crate) fn engine_halign(h: TextHAlign) -> HAlign {
    match h {
        TextHAlign::Left => HAlign::Left,
        TextHAlign::Center => HAlign::Center,
        TextHAlign::Right => HAlign::Right,
    }
}

/// The engine's vertical alignment of an ECAD one.
pub(crate) fn engine_valign(v: TextVAlign) -> VAlign {
    match v {
        TextVAlign::Baseline => VAlign::Baseline,
        TextVAlign::Bottom => VAlign::Bottom,
        TextVAlign::Middle => VAlign::Middle,
        TextVAlign::Top => VAlign::Top,
    }
}

fn kind_for_symbol(s: &SymbolInstance) -> EntityKind {
    let sx = if s.placement.mirror { -s.placement.scale } else { s.placement.scale };
    EntityKind::Insert(Insert {
        block: block_name(s.definition),
        insert: v3(s.placement.origin),
        scale: Vec3::new(sx, s.placement.scale, 1.0),
        rotation: s.placement.rotation.0,
    })
}

/// The entity for an item, with the given handle.
///
/// `id`: the item's, where it is in the document: a symbol that draws itself is drawn as it is there.
pub(crate) fn entity_for(doc: &Document, id: Option<ecad_model::ItemId>, item: &Item, handle: Handle) -> Option<Entity> {
    let layer = doc.layers().get(&item.style.layer)?;
    let mut kind = match &item.kind {
        ItemKind::Primitive(p) => kind_for_primitive(p),
        ItemKind::Symbol(s) => kind_for_symbol(s),
    };
    if let (EntityKind::Insert(i), Some(id), ItemKind::Symbol(s)) = (&mut kind, id, &item.kind) {
        i.block = block_of(doc, id, s.definition);
    }
    kind.set_fill(item.fill.map(|f| fill_to(f, item.order > 0)));
    // A free text on a page is drawn in the `Free` text style's font and weight (its
    // height and colour are the user's own).
    if let Some(t) = kind.text_mut() {
        t.style = ecad_drawing_style::text::text_style(doc, ecad_model::look::TextKind::Free).style_name.to_string();
    }
    Some(Entity { handle, common: common_for(&item.style, &layer.name), kind })
}

/// A terminal marker entity.
pub(crate) fn marker_entity(at: Pt, handle: Handle) -> Entity {
    Entity { handle, common: Common { layer: MARKER_LAYER.into(), ..Common::default() }, kind: EntityKind::Point(CPoint { p: v3(at), angle: 0.0 }) }
}

/// Position of a marker entity, if it is one.
pub fn marker_position(e: &Entity) -> Option<Pt> {
    match &e.kind {
        EntityKind::Point(p) if e.common.layer == MARKER_LAYER => Some(pt(p.p)),
        _ => None,
    }
}

pub(crate) fn primitive_from(kind: &EntityKind) -> Option<Primitive> {
    Some(match kind {
        EntityKind::Line(l) => Primitive::Line { a: pt(l.a), b: pt(l.b) },
        EntityKind::LwPolyline(p) => Primitive::Polyline {
            vertices: p.vertices.iter().map(|v| Pt::new(v.p.x, v.p.y)).collect(),
            closed: p.closed,
            // An open polyline's last vertex starts no segment, so its bulge is not kept (the round trip refuses one).
            bulges: Bulges::from_values(
                p.vertices.iter().take(if p.closed { p.vertices.len() } else { p.vertices.len().saturating_sub(1) }).map(|v| v.bulge),
            ),
        },
        EntityKind::Arc(a) => Primitive::Arc { center: pt(a.center), radius: a.radius, start: a.start, end: a.end },
        EntityKind::Circle(c) => Primitive::Circle { center: pt(c.center), radius: c.radius },
        EntityKind::Text(_) | EntityKind::Paragraph(_) => {
            let t = kind.text()?;
            // Left, centre and right with any vertical alignment are recorded at
            // their alignment point; Aligned, Middle and Fit are not (the round trip refuses them).
            let halign = match t.halign {
                HAlign::Left => TextHAlign::Left,
                HAlign::Center => TextHAlign::Center,
                HAlign::Right => TextHAlign::Right,
                _ => return None,
            };
            let valign = match t.valign {
                VAlign::Baseline => TextVAlign::Baseline,
                VAlign::Bottom => TextVAlign::Bottom,
                VAlign::Middle => TextVAlign::Middle,
                VAlign::Top => TextVAlign::Top,
            };
            let at = t.align_pt.filter(|_| !(halign == TextHAlign::Left && valign == TextVAlign::Baseline)).unwrap_or(t.insert);
            let width = if let EntityKind::Paragraph(p) = kind { Some(p.width) } else { None };
            Primitive::Text { at: pt(at), height: t.height, rotation: Radians(t.rotation), value: t.value.clone(), halign, valign, width }
        }
        EntityKind::Point(p) => Primitive::Point { at: pt(p.p) },
        _ => return None,
    })
}

fn symbol_from(kind: &EntityKind) -> Option<SymbolInstance> {
    let EntityKind::Insert(i) = kind else { return None };
    let definition = definition_of_block(&i.block)?;
    let scale = i.scale.y;
    Some(SymbolInstance { definition, placement: Placement { origin: pt(i.insert), rotation: Radians(i.rotation), mirror: i.scale.x < 0.0, scale } })
}

/// Why an entity cannot be recorded.
pub fn kind_name(kind: &EntityKind) -> &'static str {
    match kind {
        EntityKind::Line(_) => "line",
        EntityKind::LwPolyline(_) => "polyline",
        EntityKind::Arc(_) => "arc",
        EntityKind::Circle(_) => "circle",
        EntityKind::Text(_) | EntityKind::Paragraph(_) => "text",
        EntityKind::Point(_) => "point",
        EntityKind::Insert(_) => "block reference",
        EntityKind::Solid(_) => "filled shape",
        EntityKind::Wipeout(_) => "wipeout",
        EntityKind::Picture(_) => "image",
    }
}

/// Why an entity of `kind` cannot be placed on an ECAD page: each kind has its
/// own plural phrase, never a name with `s` added ("hatchs", "object of this kinds").
pub(crate) fn not_placeable(kind: &EntityKind) -> String {
    match kind {
        EntityKind::Solid(_) => "Filled shapes can't be placed on ECAD pages yet.".into(),
        EntityKind::Wipeout(_) => "Wipeouts can't be placed on ECAD pages yet.".into(),
        _ => "Objects of this kind can't be placed on ECAD pages yet.".into(),
    }
}

/// The ECAD item for an entity on `page` at `order` ([`Item::order`]), or why it cannot be recorded.
///
/// # Semantics
/// The entity is accepted only if [`entity_for`] reproduces it exactly from the item. Two things of a fill are not the
/// entity's to say: whether it covers what is behind it goes by `order`, and a polyline that is open now has none.
///
/// # Errors
/// A message naming what ECAD pages do not support yet.
pub fn item_from(doc: &Document, page: PageId, e: &Entity, order: i32) -> Result<Item, ProjectError> {
    if e.common.layer == MARKER_LAYER {
        return Err(ProjectError::refused(format!("the {MARKER_LAYER} layer is reserved for connection point markers")));
    }
    if e.common.layer == crate::cables::views::LAYER {
        return Err(ProjectError::refused(crate::cables::views::LAYER_RESERVED));
    }
    let layer: LayerId = doc
        .layers()
        .iter()
        .find(|(_, l)| l.name.as_str() == e.common.layer)
        .map(|(id, _)| *id)
        .ok_or_else(|| format!("layer {} is not part of the project (layer edits are not supported yet)", e.common.layer))
        .map_err(ProjectError::refused)?;
    let linetype = ecad_model::LinetypeName::new(&e.common.linetype)
        .map_err(|err| format!("linetype `{}`: {err}", ecad_model::naming::text::clip(&e.common.linetype, 32)))
        .map_err(ProjectError::refused)?;
    let style = Style { layer, color: color_from(e.common.color), linetype, lineweight: e.common.lineweight.to_dxf() };
    let kind = match (primitive_from(&e.kind), symbol_from(&e.kind)) {
        (Some(p), _) => ItemKind::Primitive(p),
        (_, Some(s)) => ItemKind::Symbol(s),
        _ => return Err(ProjectError::refused(not_placeable(&e.kind))),
    };
    let fill = e.kind.fill().map(fill_from);
    let item = Item { fill, order, ..Item::new(page, style, kind) };
    let mut as_kept = e.clone();
    match &mut as_kept.kind {
        EntityKind::Circle(c) => c.fill = fill.map(|f| fill_to(f, order > 0)),
        EntityKind::LwPolyline(p) => p.fill = fill.map(|f| fill_to(f, order > 0)),
        _ => {}
    }
    // Which of its pictures a symbol shows is said where it is placed, not by its item.
    if let (EntityKind::Insert(i), ItemKind::Symbol(s)) = (&mut as_kept.kind, &item.kind) {
        i.block = block_name(s.definition);
    }
    match entity_for(doc, None, &item, e.handle) {
        Some(back) if back == as_kept => Ok(item),
        _ => Err(ProjectError::refused(format!("this {} has properties ECAD pages do not record yet", kind_name(&e.kind)))),
    }
}
