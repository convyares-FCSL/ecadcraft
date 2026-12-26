//! A drawing as the bytes of a DXF file, through `craft-dxf`.
//!
//! # Semantics
//! - Everything a page draws is written: lines, polylines, arcs, circles, solids, points, texts and block
//!   references, with their layers, line types, text styles and blocks. Nothing is left out in silence.
//! - The drawing's own layer `0` and `Standard` text style take the place of the library's.
//! - A fill is a hatch, before everything it lies under.
//! - A text of several lines is one MTEXT; where that cannot hold it (a text fitted, slanted, mirrored or underlined) each
//!   line is a text.
//! - The drawing's groups (a device's symbols) are written with their members.
//!
//! - A block reference's tag is its attribute, and its block defines it where the first such reference has it.
//!
//! Excluded: what an exported page holds ([`super::dxf`]), binary DXF and layouts.

use craft_dxf::model::write::{BlockDef, Drawing as Out, Format, fixed};
use craft_dxf::model::{self as m, parse_handle};
use craft_dxf::{Tag as DxfTag, Version};
use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{
    Common, Drawing, Entity, EntityKind, EntityStore, Fill, FillPattern, Group, HAlign, HVal, Lineweight, Paragraph, Text, Transparency, VAlign,
    Wipeout,
};
use ecad_canvas::geom::{Bounds2, Vec2, Vec3};
use ecad_canvas::text::{self, Fonts};
use ecad_model::geometry::units::{Degrees, Radians};

use super::dxf_symbols::{Attributes, TAG};
use crate::ProjectError;

/// Added to a drawing's handles, so none is one of the library's fixed objects.
const HANDLE_OFFSET: u64 = 0x1000;
/// The code page of the versions before 2007; a character outside it is written as its code.
const CODE_PAGE: &str = "ANSI_1252";
/// A page is flat.
const UP: m::Point = [0.0, 0.0, 1.0];

fn degrees(r: f64) -> f64 {
    Degrees::from(Radians(r)).0
}

fn point(v: Vec3) -> m::Point {
    [v.x, v.y, v.z]
}

fn colour(c: Color) -> m::Color {
    match c {
        Color::ByLayer => m::Color::ByLayer,
        Color::ByBlock => m::Color::ByBlock,
        Color::Index(i) => m::Color::Index(i),
        Color::True(c) => m::Color::Rgb([c.0, c.1, c.2]),
    }
}

fn weight(w: Lineweight) -> m::Lineweight {
    match w {
        Lineweight::ByLayer => m::Lineweight::ByLayer,
        Lineweight::ByBlock => m::Lineweight::ByBlock,
        Lineweight::Default => m::Lineweight::Default,
        Lineweight::Mm100(v) => m::Lineweight::Hundredths(v),
    }
}

fn common(c: &Common, handle: Option<u64>) -> m::Common {
    m::Common {
        handle,
        owner: None,
        layer: c.layer.clone(),
        linetype: (!c.linetype.eq_ignore_ascii_case("ByLayer")).then(|| c.linetype.clone()),
        color: colour(c.color),
        lineweight: weight(c.lineweight),
        ltscale: c.ltscale,
        visible: c.visible,
        paper_space: false,
        transparency: match c.transparency {
            Transparency::ByLayer => m::Transparency::ByLayer,
            Transparency::ByBlock => m::Transparency::ByBlock,
            Transparency::Percent(p) => m::Transparency::Alpha(ecad_canvas::render::alpha(p)),
        },
        thickness: 0.0,
        extrusion: UP,
        plot_style: None,
    }
}

/// How far a curve's outline may be from the curve where a fill has to follow it, in millimetres.
const FILL_TOLERANCE: f64 = 0.01;

/// The fill of `e`, when it has one.
fn fill(e: &Entity) -> Option<m::Entity> {
    let Fill { pattern, color, .. } = e.kind.fill()?;
    let common = m::Common { linetype: None, ..common(&Common { color, ..e.common.clone() }, None) };
    Some(m::Entity { common, kind: m::EntityKind::Hatch(hatch(&e.kind, pattern)) })
}

fn hatch(shape: &EntityKind, pattern: FillPattern) -> m::Hatch {
    let vertices = match shape {
        EntityKind::LwPolyline(p) => p.vertices.iter().map(|v| [v.p.x, v.p.y, v.bulge]).collect(),
        // Two half circles.
        EntityKind::Circle(c) => vec![[c.center.x + c.radius, c.center.y, 1.0], [c.center.x - c.radius, c.center.y, 1.0]],
        _ => Vec::new(),
    };
    let corner = Bounds2::from_points(shape.fill_outline(FILL_TOLERANCE)).min;
    let base = [corner.x, corner.y];
    let (name, pattern_type, angle, scale, lines) = match pattern {
        FillPattern::Solid => ("SOLID", 1, 0.0, 1.0, Vec::new()),
        FillPattern::Lines { spacing } => {
            let step = spacing * std::f64::consts::FRAC_1_SQRT_2;
            ("_USER", 0, 45.0, spacing, vec![m::PatternLine { angle: 45.0, base, offset: [-step, step], dashes: Vec::new() }])
        }
        FillPattern::Dots { spacing } => {
            ("DOTS", 2, 0.0, 1.0, vec![m::PatternLine { angle: 0.0, base, offset: [0.0, spacing], dashes: vec![0.0, -spacing] }])
        }
    };
    m::Hatch {
        pattern: name.into(),
        solid: pattern == FillPattern::Solid,
        associative: false,
        style: 0,
        pattern_type,
        angle,
        scale,
        double: false,
        elevation: 0.0,
        // An outer outline that is a polyline.
        loops: vec![m::HatchLoop { flags: 3, path: m::HatchPath::Polyline { closed: true, vertices }, sources: Vec::new() }],
        pattern_lines: lines,
        seeds: vec![base],
        gradient: None,
    }
}

/// A text of several lines as one MTEXT, or `None` where that would not look the same.
fn paragraph(t: &Text) -> Option<m::MText> {
    let across = match t.halign {
        HAlign::Left => 1,
        HAlign::Center => 2,
        HAlign::Right => 3,
        HAlign::Aligned | HAlign::Middle | HAlign::Fit => return None,
    };
    let lower = t.value.to_ascii_lowercase();
    if t.width_factor != 1.0 || t.oblique != 0.0 || t.backwards || t.upside_down || lower.contains("%%u") || lower.contains("%%o") {
        return None;
    }
    let at = t.justify_point();
    // An MTEXT has no baseline to stand on: its top is one height above the first.
    let (down, at) = match t.valign {
        VAlign::Baseline => (0, at + Vec2::new(0.0, t.height).rotate(t.rotation)),
        VAlign::Top => (0, at),
        VAlign::Middle => (3, at),
        VAlign::Bottom => (6, at),
    };
    // In an MTEXT a backslash and braces are commands; `\U+` and four digits means the same in both.
    let escaped = t.value.replace('\r', "").replace('\\', "\\\\").replace('{', "\\{").replace('}', "\\}");
    Some(m::MText {
        insert: [at.x, at.y, 0.0],
        height: t.height,
        width: 0.0,
        attach: across + down,
        drawing_direction: 1,
        direction: None,
        rotation: degrees(t.rotation),
        style: t.style.clone(),
        contents: escaped.replace("\\\\U+", "\\U+").replace('\n', "\\P"),
        line_spacing: 1.0,
        line_spacing_exact: true,
        background: None,
        columns: None,
    })
}

/// `e` without its fill as the library writes it; `handle` when something names it.
fn entities(d: &Drawing, tags: &Attributes, e: &Entity, handle: Option<u64>) -> Vec<m::Entity> {
    match &e.kind {
        // Broken where the page breaks it: another program's font is as wide as it is.
        EntityKind::Paragraph(p) => {
            let text = text::broken(Fonts::shared(), d, p);
            entities(d, tags, &Entity { kind: EntityKind::Text(text), ..e.clone() }, handle)
        }
        EntityKind::Text(t) if t.value.contains('\n') => {
            if let Some(paragraph) = paragraph(t) {
                return vec![m::Entity { common: common(&e.common, handle), kind: m::EntityKind::MText(paragraph) }];
            }
            let line = |(i, t): (usize, Text)| entity(d, tags, &Entity { kind: EntityKind::Text(t), ..e.clone() }, handle.filter(|_| i == 0));
            t.lines().into_iter().enumerate().map(line).collect()
        }
        // A DXF names its images' files and does not hold them: the export leaves them out.
        EntityKind::Picture(_) => Vec::new(),
        _ => vec![entity(d, tags, e, handle)],
    }
}

/// All of `store`: first the fills that lie under everything, then the shapes, a fill in place just under its own.
fn shapes(d: &Drawing, tags: &Attributes, store: &EntityStore, handle: &dyn Fn(&Entity) -> Option<u64>) -> Vec<m::Entity> {
    let in_place = |e: &Entity| e.kind.fill().is_some_and(|f| f.in_place);
    let under = store.iter().filter(|e| !in_place(e)).filter_map(|e| fill(e));
    let rest = store.iter().flat_map(|e| fill(e).filter(|_| in_place(e)).into_iter().chain(entities(d, tags, e, handle(e))));
    under.chain(rest).collect()
}

/// `t` as the library writes it.
fn line_text(d: &Drawing, t: &Text) -> m::Text {
    m::Text {
        // Where its baseline starts, also when it is placed by another point: some programs read only this one.
        insert: if t.align_pt.is_some() { point(text::place(Fonts::shared(), d, t).start.to3(0.0)) } else { point(t.insert) },
        align: t.align_pt.map(point),
        height: t.height,
        value: t.value.clone(),
        rotation: degrees(t.rotation),
        width_factor: t.width_factor,
        oblique: degrees(t.oblique),
        style: t.style.clone(),
        generation: if t.backwards { 2 } else { 0 } + if t.upside_down { 4 } else { 0 },
        halign: t.halign as i64,
        valign: t.valign as i64,
    }
}

/// Text `t` as the tag attribute of a reference, or with `value` empty as its definition in the block.
fn tag(d: &Drawing, t: &Text) -> m::Attrib {
    m::Attrib { tag: TAG.into(), text: line_text(d, t), prompt: "Tag".into(), flags: 0, lock_position: false, multiline: None }
}

/// The tag `e` of a reference.
fn attribute(d: &Drawing, e: &Entity) -> Option<(m::Common, m::Attrib)> {
    let EntityKind::Text(t) = &e.kind else { return None };
    Some((common(&e.common, Some(e.handle.0.saturating_add(HANDLE_OFFSET))), tag(d, t)))
}

/// The definition of the tag in block `name`, where the first reference that has one has it.
fn tag_definition(d: &Drawing, tags: &Attributes, name: &str) -> Option<m::Entity> {
    let (i, e) = d.model.iter().find_map(|e| match &e.kind {
        EntityKind::Insert(i) if i.block == name => Some((i, tags.get(&e.handle)?)),
        _ => None,
    })?;
    let mut kind = e.kind.clone();
    kind.transform(&i.transform(d.blocks.get(name)?.base.xy()).inverse()?);
    let EntityKind::Text(t) = kind else { return None };
    let attribute = tag(d, &Text { value: String::new(), ..t });
    Some(m::Entity { common: common(&e.common, None), kind: m::EntityKind::AttDef(attribute) })
}

fn entity(d: &Drawing, tags: &Attributes, e: &Entity, handle: Option<u64>) -> m::Entity {
    let kind = match &e.kind {
        EntityKind::Line(l) => m::EntityKind::Line { start: point(l.a), end: point(l.b) },
        EntityKind::Circle(c) => m::EntityKind::Circle { center: point(c.center), radius: c.radius },
        EntityKind::Arc(a) => {
            m::EntityKind::Arc { center: point(a.center), radius: a.radius, start_angle: degrees(a.start), end_angle: degrees(a.end) }
        }
        EntityKind::Point(p) => m::EntityKind::Point { location: point(p.p), angle: degrees(p.angle) },
        EntityKind::Solid(s) => m::EntityKind::Solid { corners: s.corners.map(point) },
        EntityKind::Wipeout(w) => m::EntityKind::Wipeout(mask(w)),
        EntityKind::Picture(p) => m::EntityKind::Point { location: point(p.center.to3(0.0)), angle: 0.0 },
        EntityKind::LwPolyline(p) => m::EntityKind::LwPolyline(m::LwPolyline {
            vertices: p
                .vertices
                .iter()
                .map(|v| m::LwVertex { x: v.p.x, y: v.p.y, bulge: v.bulge, start_width: v.start_width, end_width: v.end_width })
                .collect(),
            closed: p.closed,
            plinegen: false,
            const_width: p.const_width,
            elevation: 0.0,
        }),
        EntityKind::Text(t) | EntityKind::Paragraph(Paragraph { text: t, .. }) => m::EntityKind::Text(line_text(d, t)),
        EntityKind::Insert(i) => m::EntityKind::Insert(m::Insert {
            block: i.block.clone(),
            insert: point(i.insert),
            scale: point(i.scale),
            rotation: degrees(i.rotation),
            columns: 1,
            rows: 1,
            column_spacing: 0.0,
            row_spacing: 0.0,
            attribs: tags.get(&e.handle).and_then(|a| attribute(d, a)).into_iter().collect(),
        }),
    };
    m::Entity { common: common(&e.common, handle), kind }
}

fn layers(d: &Drawing) -> Vec<m::Layer> {
    let layer = |l: &ecad_canvas::doc::Layer| m::Layer {
        handle: None,
        name: l.name.clone(),
        color: colour(l.color),
        on: l.on,
        frozen: l.frozen,
        vp_freeze_new: false,
        locked: l.locked,
        plot: l.plot,
        linetype: l.linetype.clone(),
        lineweight: weight(l.lineweight),
        plot_style: None,
        transparency: if l.transparency == 0 { m::Transparency::ByLayer } else { m::Transparency::Alpha(ecad_canvas::render::alpha(l.transparency)) },
        description: (!l.description.is_empty()).then(|| l.description.clone()),
    };
    d.layers.iter().map(layer).collect()
}

fn linetypes(d: &Drawing) -> Vec<m::Linetype> {
    let fixed_name = |n: &str| ["ByBlock", "ByLayer", "Continuous"].iter().any(|k| k.eq_ignore_ascii_case(n));
    let element = |length: &f64| m::DashElement {
        length: *length,
        text: None,
        shape: None,
        style: None,
        scale: 1.0,
        rotation: 0.0,
        offset: [0.0, 0.0],
        absolute: false,
    };
    d.linetypes
        .iter()
        .filter(|l| !fixed_name(&l.name))
        .map(|l| m::Linetype {
            handle: None,
            name: l.name.clone(),
            description: l.description.clone(),
            length: l.pattern_length(),
            pattern: l.pattern.iter().map(element).collect(),
        })
        .collect()
}

fn text_styles(d: &Drawing) -> Vec<m::TextStyle> {
    let style = |s: &ecad_canvas::doc::TextStyle| m::TextStyle {
        handle: None,
        name: s.name.clone(),
        // The sheet font's styles name its font files.
        font_file: super::dxf::sheet_font_file(&s.font).unwrap_or_else(|| s.font.clone()),
        big_font: String::new(),
        typeface: None,
        height: s.height,
        width_factor: s.width_factor,
        oblique: degrees(s.oblique),
        shape_file: false,
        vertical: false,
        backwards: s.backwards,
        upside_down: s.upside_down,
        annotative: false,
    };
    d.text_styles.iter().map(style).collect()
}

/// The header variables of `d` that say how it looks or where it is placed.
fn header(d: &Drawing) -> Vec<(String, Vec<DxfTag>)> {
    let mut out: Vec<(String, Vec<DxfTag>)> = Vec::new();
    for (name, code) in [("LWDISPLAY", 290), ("LWDEFAULT", 370), ("LUNITS", 70)] {
        if let Some(v) = d.header.get(name).and_then(HVal::as_i64) {
            out.push((format!("${name}"), vec![DxfTag::i(code, v)]));
        }
    }
    if let Some(v) = d.header.get("LTSCALE").and_then(HVal::as_f64) {
        out.push(("$LTSCALE".into(), vec![DxfTag::f(40, v)]));
    }
    if let Some(p) = d.header.point("INSBASE") {
        out.push(("$INSBASE".into(), vec![DxfTag::f(10, p.x), DxfTag::f(20, p.y), DxfTag::f(30, p.z)]));
    }
    out
}

/// A blank area as DXF holds it: a picture of one pixel over the area's extents, without a file, cut to its outline.
fn mask(w: &Wipeout) -> m::Image {
    let b = Bounds2::from_points(w.boundary.iter().copied());
    let lo = if b.is_empty() { Vec2::ZERO } else { b.min };
    let side = |length: f64| if length > 0.0 { length } else { 1.0 };
    let (width, height) = (side(b.width()), side(b.height()));
    m::Image {
        insert: [lo.x, lo.y, 0.0],
        u: [width, 0.0, 0.0],
        v: [0.0, height, 0.0],
        size: [1.0, 1.0],
        image_def: None,
        // Shown, at any angle, cut to the outline.
        display: 7,
        clipping: true,
        brightness: 50,
        contrast: 50,
        fade: 0,
        clip_type: 2,
        // In pixels from the middle of the top left one, y down.
        clip: w.closed_boundary().iter().map(|p| [(p.x - lo.x) / width - 0.5, 0.5 - (p.y - lo.y) / height]).collect(),
        clip_inverted: false,
    }
}

/// What a program needs to know about [`mask`]'s kind of object before it reads one: DXF has it as an addition, which
/// a file declares, with how many it holds.
fn mask_class(format: Format, count: usize) -> Vec<DxfTag> {
    let mut out =
        vec![DxfTag::s(0, "CLASS"), DxfTag::s(1, "WIPEOUT"), DxfTag::s(2, "AcDbWipeout"), DxfTag::s(3, "ObjectDBX Classes"), DxfTag::i(90, 127)];
    if format >= Format::R2004 {
        out.push(DxfTag::i(91, i64::try_from(count).unwrap_or(0)));
    }
    out.extend([DxfTag::i(280, 0), DxfTag::i(281, 1)]);
    out
}

/// `d`'s model space, with what it uses, as a DXF file of `version`.
///
/// # Errors
/// A shape the version cannot hold.
pub(super) fn write(d: &Drawing, tags: &Attributes, version: Version) -> Result<Vec<u8>, ProjectError> {
    let format = Format::from(version);
    let mut blocks = Vec::with_capacity(d.blocks.len());
    for (name, b) in d.blocks.iter() {
        blocks.push(BlockDef {
            name: name.clone(),
            base: point(b.base),
            description: b.description.clone(),
            // No handle: a block's shapes may repeat the model's, and nothing names them.
            entities: shapes(d, tags, &b.entities, &|_| None).into_iter().chain(tag_definition(d, tags, name)).collect(),
        });
    }
    let entities = shapes(d, tags, &d.model, &|e| Some(e.handle.0.saturating_add(HANDLE_OFFSET)));
    let masks = d.model.iter().chain(d.blocks.values().flat_map(|b| b.entities.iter())).filter(|e| matches!(e.kind, EntityKind::Wipeout(_))).count();
    let b = d.extents();
    let extents = if b.is_empty() { [0.0; 4] } else { [b.min.x, b.min.y, b.max.x, b.max.y] };
    let corner = |k: &str| d.header.point(k).unwrap_or(Vec3::ZERO);
    let (lo, hi) = (corner("LIMMIN"), corner("LIMMAX"));
    let out = Out {
        format,
        code_page: CODE_PAGE.into(),
        insunits: d.header.i64("INSUNITS", 4),
        metric: d.header.i64("MEASUREMENT", 1) == 1,
        extents,
        limits: [lo.x, lo.y, hi.x, hi.y],
        header: header(d),
        layers: layers(d),
        linetypes: linetypes(d),
        styles: text_styles(d),
        blocks,
        entities,
        raw_classes: if masks > 0 { mask_class(format, masks) } else { Vec::new() },
        ..Out::default()
    };
    let (mut tags, left_out) = out.tags();
    if left_out > 0 {
        return Err(ProjectError::refused(format!("{left_out} shapes cannot be written to DXF {}.", version.year())));
    }
    for l in d.layers.iter() {
        keep_ours(&mut tags, "LAYER", &l.name);
    }
    for s in d.text_styles.iter() {
        keep_ours(&mut tags, "STYLE", &s.name);
    }
    write_groups(&mut tags, &d.groups);
    Ok(if format.utf8() { craft_dxf::write_ascii_as(&tags, true).into_bytes() } else { craft_dxf::write_ascii_in(&tags, CODE_PAGE) })
}

/// Where the record starting at `start` ends.
fn record_end(tags: &[DxfTag], start: usize) -> usize {
    tags.iter().skip(start + 1).position(|t| t.code == 0).map_or(tags.len(), |n| start + 1 + n)
}

fn is(t: &DxfTag, code: i32, value: &str) -> bool {
    t.code == code && t.str_ref().is_some_and(|s| s.eq_ignore_ascii_case(value))
}

/// The starts of the `kind` records whose name is `name`.
fn named(tags: &[DxfTag], kind: &str, name: &str) -> Vec<usize> {
    let starts = tags.iter().enumerate().filter(|(_, t)| is(t, 0, kind)).map(|(i, _)| i);
    starts.filter(|i| tags.get(*i..record_end(tags, *i)).is_some_and(|r| r.iter().any(|t| is(t, 2, name)))).collect()
}

/// The library first writes a layer and a text style of its own. When the drawing's `name` is one of them, the
/// drawing's record takes its place and its handle; any other name is left alone.
fn keep_ours(tags: &mut Vec<DxfTag>, kind: &str, name: &str) {
    let [theirs, ours] = named(tags, kind, name)[..] else { return };
    let handle = tags.get(theirs..record_end(tags, theirs)).and_then(|r| r.iter().find(|t| t.code == 5)).cloned();
    let mut record: Vec<DxfTag> = tags.drain(ours..record_end(tags, ours)).collect();
    if let (Some(h), Some(own)) = (handle, record.iter_mut().find(|t| t.code == 5)) {
        *own = h;
    }
    let end = record_end(tags, theirs);
    tags.splice(theirs..end, record);
    // One record fewer in the table.
    if let Some(table) = named(tags, "TABLE", kind).first().copied()
        && let Some(count) = tags.iter_mut().skip(table).find(|t| t.code == 70)
    {
        *count = DxfTag::i(70, count.i64() - 1);
    }
}

/// Write `groups` as GROUP objects, listed in the group dictionary the library leaves empty.
fn write_groups(tags: &mut Vec<DxfTag>, groups: &[Group]) {
    let hex = |h: u64| format!("{h:X}");
    let dictionary = hex(fixed::GROUPS);
    let seed = tags.iter().position(|t| is(t, 9, "$HANDSEED")).map(|i| i + 1);
    let Some((seed, first)) = seed.and_then(|i| Some((i, parse_handle(&tags.get(i)?.str())?))) else { return };
    let Some(start) = tags
        .iter()
        .enumerate()
        .find(|(i, t)| is(t, 0, "DICTIONARY") && tags.get(*i..record_end(tags, *i)).is_some_and(|r| r.iter().any(|t| is(t, 5, &dictionary))))
        .map(|(i, _)| i)
    else {
        return;
    };
    let (mut entries, mut objects) = (Vec::new(), Vec::new());
    let mut next = first;
    for g in groups {
        entries.extend([DxfTag::s(3, g.name.as_str()), DxfTag::s(350, hex(next))]);
        objects.extend([
            DxfTag::s(0, "GROUP"),
            DxfTag::s(5, hex(next)),
            DxfTag::s(330, dictionary.as_str()),
            DxfTag::s(100, "AcDbGroup"),
            DxfTag::s(300, g.description.as_str()),
            DxfTag::i(70, 0),
            DxfTag::i(71, i64::from(g.selectable)),
        ]);
        objects.extend(g.members.iter().map(|h| DxfTag::s(340, hex(h.0.saturating_add(HANDLE_OFFSET)))));
        next += 1;
    }
    let end = record_end(tags, start);
    entries.append(&mut objects);
    tags.splice(end..end, entries);
    if let Some(t) = tags.get_mut(seed) {
        *t = DxfTag::s(5, hex(next));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_dxf::model::Document;
    use ecad_canvas::doc::Circle;

    fn read_back(d: &Drawing) -> Vec<m::EntityKind> {
        let tags = craft_dxf::parse(&write(d, &Default::default(), Version::R2018).unwrap()).unwrap();
        Document::read(&tags).entities.iter().map(|e| m::Entity::read(e).kind).collect()
    }

    fn text(value: &str, oblique: f64) -> EntityKind {
        EntityKind::Text(Text {
            insert: Vec3::new(10.0, 20.0, 0.0),
            align_pt: None,
            height: 2.5,
            value: value.into(),
            rotation: 0.0,
            width_factor: 1.0,
            oblique,
            style: "Standard".into(),
            halign: HAlign::Left,
            valign: VAlign::Baseline,
            backwards: false,
            upside_down: false,
        })
    }

    #[test]
    fn a_fill_is_a_hatch_under_the_shapes_with_the_spacing_it_has_here() {
        for pattern in [FillPattern::Solid, FillPattern::Lines { spacing: 3.0 }, FillPattern::Dots { spacing: 3.0 }] {
            let mut d = Drawing::new_metric();
            d.add(Common::default(), text("under", 0.0));
            let fill = Some(Fill { pattern, color: Color::Index(8), in_place: false });
            d.add(Common::default(), EntityKind::Circle(Circle { center: Vec3::new(5.0, 5.0, 0.0), radius: 4.0, fill }));
            let back = read_back(&d);
            let [m::EntityKind::Hatch(h), m::EntityKind::Text(_), m::EntityKind::Circle { .. }] = back.as_slice() else { panic!("{back:?}") };
            assert_eq!(h.solid, pattern == FillPattern::Solid);
            for line in &h.pattern_lines {
                assert!((line.offset[0].hypot(line.offset[1]) - 3.0).abs() < 1e-9, "{line:?}");
            }
            assert_eq!(h.pattern_lines.is_empty(), h.solid);
        }
    }

    #[test]
    fn a_fill_in_place_is_a_hatch_just_under_its_shape() {
        let mut d = Drawing::new_metric();
        d.add(Common::default(), text("covered", 0.0));
        let fill = Some(Fill { pattern: FillPattern::Solid, color: Color::Index(8), in_place: true });
        d.add(Common::default(), EntityKind::Circle(Circle { center: Vec3::new(5.0, 5.0, 0.0), radius: 4.0, fill }));
        let back = read_back(&d);
        assert!(matches!(back.as_slice(), [m::EntityKind::Text(_), m::EntityKind::Hatch(_), m::EntityKind::Circle { .. }]), "{back:?}");
    }

    #[test]
    fn a_text_of_several_lines_is_one_text_and_never_a_text_with_a_line_break() {
        let mut d = Drawing::new_metric();
        d.add(Common::default(), text("first {a}\nC:\\second \\U+00B5", 0.0));
        d.add(Common::default(), text("one\ntwo", 0.2));
        let back = read_back(&d);
        let [m::EntityKind::MText(t), m::EntityKind::Text(one), m::EntityKind::Text(two)] = back.as_slice() else { panic!("{back:?}") };
        assert_eq!(crate::import::dxf::mtext_lines(&t.contents), ["first {a}", "C:\\second µ"]);
        assert_eq!((one.value.as_str(), two.value.as_str()), ("one", "two"));
        assert!(two.insert[1] < one.insert[1]);
    }

    #[test]
    fn a_text_placed_by_its_middle_also_says_where_its_baseline_starts() {
        let mut d = Drawing::new_metric();
        let EntityKind::Text(t) = text("K1", 0.0) else { panic!("a text") };
        let align_pt = Some(t.insert);
        d.add(Common::default(), EntityKind::Text(Text { align_pt, halign: HAlign::Center, valign: VAlign::Middle, ..t }));
        let back = read_back(&d);
        let [m::EntityKind::Text(t)] = back.as_slice() else { panic!("{back:?}") };
        let by = t.align.unwrap();
        assert!(t.insert[0] < by[0] && t.insert[1] < by[1], "{:?} {by:?}", t.insert);
    }
}
