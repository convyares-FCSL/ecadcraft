//! Conversion between ECAD items and CADCraft entities.
//!
//! Every conversion is checked by converting back: an entity is only accepted when the ECAD item
//! reproduces it exactly (projection fidelity). Anything else is reported as unsupported
//! rather than silently simplified.

use crate::ProjectError;
use cadcraft_engine::doc::{
    Arc as CArc, Circle, Common, Entity, EntityKind, HAlign, Handle, Insert, Line, Lineweight, LwPolyline, Point as CPoint, Text, VAlign,
};
use cadcraft_engine::geom::{PolyVertex, Vec2, Vec3};
use ecad_model::geometry::units::Radians;
use ecad_model::{
    Bulges, Color, DefinitionId, Document, Item, ItemKind, LayerId, PageId, Placement, Primitive, Pt, Style, SymbolInstance, TextHAlign, TextVAlign,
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
    name.strip_prefix(ECAD_PREFIX).and_then(DefinitionId::parse)
}

fn v3(p: Pt) -> Vec3 {
    Vec3::new(p.x, p.y, 0.0)
}
fn pt(v: Vec3) -> Pt {
    Pt::new(v.x, v.y)
}

fn color_to(c: Color) -> cadcraft_engine::doc::color::Color {
    use cadcraft_engine::doc::color::Color as C;
    match c {
        Color::ByLayer => C::ByLayer,
        Color::ByBlock => C::ByBlock,
        Color::Index(i) => C::Index(i),
        Color::Rgb(v) => C::True(cadcraft_engine::doc::color::Rgb::from_u32(v)),
    }
}

fn color_from(c: cadcraft_engine::doc::color::Color) -> Color {
    use cadcraft_engine::doc::color::Color as C;
    match c {
        C::ByLayer => Color::ByLayer,
        C::ByBlock => Color::ByBlock,
        C::Index(i) => Color::Index(i),
        C::True(rgb) => Color::Rgb(rgb.to_u32()),
    }
}

/// CADCraft common properties for an ECAD style.
pub(crate) fn common_for(style: &Style, layer_name: &str) -> Common {
    Common {
        layer: layer_name.to_string(),
        color: color_to(style.color),
        linetype: style.linetype.to_string(),
        lineweight: Lineweight::from_dxf(style.lineweight),
        ..Common::default()
    }
}

/// The CADCraft kind for a primitive.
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
            elevation: 0.0,
            plinegen: false,
        }),
        Primitive::Arc { center, radius, start, end } => EntityKind::Arc(CArc { center: v3(*center), radius: *radius, start: *start, end: *end }),
        Primitive::Circle { center, radius } => EntityKind::Circle(Circle { center: v3(*center), radius: *radius }),
        Primitive::Text { at, height, rotation, value, halign, valign } => {
            // A justified text keeps its alignment point.
            let (h, v) = (engine_halign(*halign), engine_valign(*valign));
            let left = h == HAlign::Left && v == VAlign::Baseline;
            EntityKind::Text(Text {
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
            })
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
        attribs: Vec::new(),
        clip: None,
        cols: 1,
        rows: 1,
        col_spacing: 0.0,
        row_spacing: 0.0,
    })
}

/// The entity for an item, with the given handle.
pub(crate) fn entity_for(doc: &Document, item: &Item, handle: Handle) -> Option<Entity> {
    let layer = doc.layers().get(&item.style.layer)?;
    let mut kind = match &item.kind {
        ItemKind::Primitive(p) => kind_for_primitive(p),
        ItemKind::Symbol(s) => kind_for_symbol(s),
    };
    // A free text on a page is drawn in the `Free` text style's font and weight (its
    // height and colour are the user's own).
    if let EntityKind::Text(t) = &mut kind {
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
        EntityKind::Text(t) => {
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
            Primitive::Text { at: pt(at), height: t.height, rotation: Radians(t.rotation), value: t.value.clone(), halign, valign }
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
        EntityKind::Text(_) => "text",
        EntityKind::Point(_) => "point",
        EntityKind::Insert(_) => "block reference",
        EntityKind::Hatch(_) => "hatch",
        EntityKind::Dimension(_) => "dimension",
        EntityKind::MText(_) => "multiline text",
        _ => "object of this kind",
    }
}

/// The xdata application a revision cloud carries (its arc length and style, for editing it again as a cloud).
const CLOUD_PROPS: &str = "RevcloudProps";

/// `e` without a revision cloud's own xdata. A page records the cloud's outline (its bulged polyline); the arc
/// length it was drawn with is not kept, as nothing printed depends on it.
fn without_cloud_props(e: &Entity) -> Entity {
    let mut e = e.clone();
    let mut keep = true;
    e.common.xdata.retain(|t| {
        if t.code == 1001 {
            keep = !t.value.trim().eq_ignore_ascii_case(CLOUD_PROPS);
        }
        keep
    });
    e
}

/// Refusal of a CADCraft `table` on an ECAD page.
pub const TABLE_REFUSED: &str =
    "Tables can't be placed on ECAD pages. Draw one as lines and text with DRAWTABLE, or add a generated page for lists (New Page ▸ Generated).";

/// Why an entity of `kind` cannot be placed on an ECAD page: each kind has its
/// own plural phrase, never a name with `s` added ("hatchs", "object of this kinds").
pub(crate) fn not_placeable(kind: &EntityKind) -> String {
    match kind {
        EntityKind::Table(_) => TABLE_REFUSED.into(),
        EntityKind::Hatch(_) => "Hatches can't be placed on ECAD pages yet. Draw the outline with lines.".into(),
        EntityKind::Dimension(_) => "Dimensions can't be placed on ECAD pages yet.".into(),
        EntityKind::MText(_) => "Multiline text can't be placed on ECAD pages yet. Use single-line text.".into(),
        _ => "Objects of this kind can't be placed on ECAD pages yet.".into(),
    }
}

/// The ECAD item for an entity on `page`, or why it cannot be recorded.
///
/// # Semantics
/// The entity is accepted only if [`entity_for`] reproduces it exactly from the item.
///
/// # Errors
/// A message naming what ECAD pages do not support yet.
pub fn item_from(doc: &Document, page: PageId, e: &Entity) -> Result<Item, ProjectError> {
    // A table is refused first, whatever its layer, so its words
    // are the ones the user sees; the commit is refused, so nothing is written.
    if matches!(e.kind, EntityKind::Table(_)) {
        return Err(ProjectError::refused(TABLE_REFUSED));
    }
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
    let item = Item { page, style, kind };
    match entity_for(doc, &item, e.handle) {
        Some(back) if back == without_cloud_props(e) => Ok(item),
        _ => Err(ProjectError::refused(format!("this {} has properties ECAD pages do not record yet", kind_name(&e.kind)))),
    }
}
