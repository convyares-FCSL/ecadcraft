//! A drawing as the bytes of a DXF file, through `craft-dxf`.
//!
//! # Semantics
//! - Everything a page draws is written: lines, polylines, arcs, circles, solids, points, texts and block
//!   references, with their layers, line types, text styles and blocks. A shape of another kind refuses the whole
//!   file by name; nothing is left out in silence.
//! - The drawing's own layer `0` and `Standard` text style take the place of the library's.
//! - The drawing's groups (a device's symbols) are written with their members.
//!
//! Excluded: what an exported page holds ([`super::dxf`]), binary DXF, layouts and block attributes.

use craft_dxf::model::write::{BlockDef, Drawing as Out, Format, fixed};
use craft_dxf::model::{self as m, parse_handle};
use craft_dxf::{Tag as DxfTag, Version};
use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{Common, Drawing, Entity, EntityKind, Group, HVal, Lineweight, Space, Transparency, Wipeout};
use ecad_canvas::geom::{Bounds2, Vec2, Vec3};
use ecad_model::geometry::units::{Degrees, Radians};

use crate::ProjectError;

/// Added to a drawing's handles, so none is one of the library's fixed objects.
const HANDLE_OFFSET: u64 = 0x1000;
/// The code page of the versions before 2007; a character outside it is written as its code.
const CODE_PAGE: &str = "ANSI_1252";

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
        thickness: c.thickness,
        extrusion: point(c.extrusion),
        plot_style: None,
    }
}

/// `e` as the library writes it; `handle` when something names it.
fn entity(e: &Entity, handle: Option<u64>) -> Result<m::Entity, ProjectError> {
    let kind = match &e.kind {
        EntityKind::Line(l) => m::EntityKind::Line { start: point(l.a), end: point(l.b) },
        EntityKind::Circle(c) => m::EntityKind::Circle { center: point(c.center), radius: c.radius },
        EntityKind::Arc(a) => {
            m::EntityKind::Arc { center: point(a.center), radius: a.radius, start_angle: degrees(a.start), end_angle: degrees(a.end) }
        }
        EntityKind::Point(p) => m::EntityKind::Point { location: point(p.p), angle: degrees(p.angle) },
        EntityKind::Solid(s) => m::EntityKind::Solid { corners: s.corners.map(point) },
        EntityKind::Wipeout(w) => m::EntityKind::Wipeout(mask(w)),
        EntityKind::LwPolyline(p) => m::EntityKind::LwPolyline(m::LwPolyline {
            vertices: p
                .vertices
                .iter()
                .map(|v| m::LwVertex { x: v.p.x, y: v.p.y, bulge: v.bulge, start_width: v.start_width, end_width: v.end_width })
                .collect(),
            closed: p.closed,
            plinegen: p.plinegen,
            const_width: p.const_width,
            elevation: p.elevation,
        }),
        EntityKind::Text(t) => m::EntityKind::Text(m::Text {
            insert: point(t.insert),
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
        }),
        EntityKind::Insert(i) if i.attribs.is_empty() && i.clip.is_none() => m::EntityKind::Insert(m::Insert {
            block: i.block.clone(),
            insert: point(i.insert),
            scale: point(i.scale),
            rotation: degrees(i.rotation),
            columns: i64::from(i.cols),
            rows: i64::from(i.rows),
            column_spacing: i.col_spacing,
            row_spacing: i.row_spacing,
            attribs: Vec::new(),
        }),
        other => {
            return Err(ProjectError::refused(format!("The drawing holds a {}, which cannot be written to DXF.", crate::convert::kind_name(other))));
        }
    };
    Ok(m::Entity { common: common(&e.common, handle), kind })
}

fn layers(d: &Drawing) -> Vec<m::Layer> {
    let layer = |l: &ecad_canvas::doc::Layer| m::Layer {
        handle: None,
        name: l.name.clone(),
        color: colour(l.color),
        on: l.on,
        frozen: l.frozen,
        vp_freeze_new: l.vp_freeze_new,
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
    let element = |e: &ecad_canvas::doc::DashElement| m::DashElement {
        length: e.length,
        text: e.text.clone(),
        shape: e.shape,
        style: (e.text.is_some() || e.shape.is_some()).then_some(fixed::STANDARD_STYLE),
        scale: e.scale,
        rotation: degrees(e.rotation),
        offset: [e.offset.x, e.offset.y],
        absolute: e.absolute,
    };
    d.linetypes
        .iter()
        .filter(|l| !fixed_name(&l.name))
        .map(|l| m::Linetype {
            handle: None,
            name: l.name.clone(),
            description: l.description.clone(),
            length: l.pattern.iter().map(|e| e.length.abs()).sum(),
            pattern: l.pattern.iter().map(element).collect(),
        })
        .collect()
}

fn text_styles(d: &Drawing) -> Vec<m::TextStyle> {
    let style = |s: &ecad_canvas::doc::TextStyle| m::TextStyle {
        handle: None,
        name: s.name.clone(),
        font_file: s.font.clone(),
        big_font: s.big_font.clone(),
        typeface: None,
        height: s.height,
        width_factor: s.width_factor,
        oblique: degrees(s.oblique),
        shape_file: false,
        vertical: s.vertical,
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
/// A shape DXF export does not know, by name.
pub(super) fn write(d: &Drawing, version: Version) -> Result<Vec<u8>, ProjectError> {
    let format = Format::from(version);
    let mut blocks = Vec::with_capacity(d.blocks.len());
    for (name, b) in d.blocks.iter() {
        blocks.push(BlockDef {
            name: name.clone(),
            base: point(b.base),
            description: b.description.clone(),
            // No handle: a block's shapes may repeat the model's, and nothing names them.
            entities: b.entities.iter().map(|e| entity(e, None)).collect::<Result<_, _>>()?,
        });
    }
    let entities = d.model.iter().map(|e| entity(e, Some(e.handle.0.saturating_add(HANDLE_OFFSET)))).collect::<Result<_, _>>()?;
    let masks = d.model.iter().chain(d.blocks.values().flat_map(|b| b.entities.iter())).filter(|e| matches!(e.kind, EntityKind::Wipeout(_))).count();
    let b = d.extents(&Space::Model);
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
