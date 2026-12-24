//! Our drawing as a CADCraft drawing, so that a page ECAD draws on our canvas can still be held against CADCraft's.

use std::sync::Arc as Shared;

use super::{old, old_geom};
use crate::own::doc::{self, EntityKind as Kind, color};
use crate::own::geom::{PolyVertex, Vec2, Vec3};

fn v2(p: Vec2) -> old_geom::Vec2 {
    old_geom::Vec2::new(p.x, p.y)
}

fn v3(p: Vec3) -> old_geom::Vec3 {
    old_geom::Vec3::new(p.x, p.y, p.z)
}

fn colour(c: color::Color) -> old::color::Color {
    match c {
        color::Color::ByLayer => old::color::Color::ByLayer,
        color::Color::ByBlock => old::color::Color::ByBlock,
        color::Color::Index(i) => old::color::Color::Index(i),
        color::Color::True(color::Rgb(r, g, b)) => old::color::Color::True(old::color::Rgb(r, g, b)),
    }
}

fn weight(w: doc::Lineweight) -> old::Lineweight {
    old::Lineweight::from_dxf(w.to_dxf())
}

fn text(t: &doc::Text) -> old::Text {
    use old::{HAlign as H, VAlign as V};
    old::Text {
        insert: v3(t.insert),
        align_pt: t.align_pt.map(v3),
        height: t.height,
        value: t.value.clone(),
        rotation: t.rotation,
        width_factor: t.width_factor,
        oblique: t.oblique,
        style: t.style.clone(),
        halign: match t.halign {
            doc::HAlign::Left => H::Left,
            doc::HAlign::Center => H::Center,
            doc::HAlign::Right => H::Right,
            doc::HAlign::Aligned => H::Aligned,
            doc::HAlign::Middle => H::Middle,
            doc::HAlign::Fit => H::Fit,
        },
        valign: match t.valign {
            doc::VAlign::Baseline => V::Baseline,
            doc::VAlign::Bottom => V::Bottom,
            doc::VAlign::Middle => V::Middle,
            doc::VAlign::Top => V::Top,
        },
        backwards: t.backwards,
        upside_down: t.upside_down,
    }
}

fn kind(k: &Kind) -> old::EntityKind {
    match k {
        Kind::Line(l) => old::EntityKind::Line(old::Line { a: v3(l.a), b: v3(l.b) }),
        Kind::Point(p) => old::EntityKind::Point(old::Point { p: v3(p.p), angle: p.angle }),
        Kind::Circle(c) => old::EntityKind::Circle(old::Circle { center: v3(c.center), radius: c.radius }),
        Kind::Arc(a) => old::EntityKind::Arc(old::Arc { center: v3(a.center), radius: a.radius, start: a.start, end: a.end }),
        Kind::LwPolyline(p) => {
            let vertex = |v: &PolyVertex| old_geom::PolyVertex { p: v2(v.p), bulge: v.bulge, start_width: v.start_width, end_width: v.end_width };
            let vertices = p.vertices.iter().map(vertex).collect();
            old::EntityKind::LwPolyline(old::LwPolyline { vertices, closed: p.closed, elevation: 0.0, const_width: p.const_width, plinegen: false })
        }
        Kind::Text(t) => old::EntityKind::Text(text(t)),
        Kind::Insert(i) => {
            let placed = old::Insert { block: i.block.clone(), insert: v3(i.insert), scale: v3(i.scale), rotation: i.rotation, ..Default::default() };
            old::EntityKind::Insert(placed)
        }
        Kind::Solid(s) => old::EntityKind::Solid(old::Solid { corners: s.corners.map(v3) }),
        Kind::Wipeout(w) => old::EntityKind::Wipeout(old::Wipeout { boundary: w.boundary.iter().map(|p| v2(*p)).collect() }),
    }
}

fn common(c: &doc::Common) -> old::Common {
    old::Common {
        layer: c.layer.clone(),
        color: colour(c.color),
        linetype: c.linetype.clone(),
        lineweight: weight(c.lineweight),
        ltscale: c.ltscale,
        transparency: match c.transparency {
            doc::Transparency::ByLayer => old::Transparency::ByLayer,
            doc::Transparency::ByBlock => old::Transparency::ByBlock,
            doc::Transparency::Percent(p) => old::Transparency::Percent(p),
        },
        visible: c.visible,
        ..Default::default()
    }
}

fn store(s: &doc::EntityStore) -> old::EntityStore {
    let mut out = old::EntityStore::new();
    for e in s.iter() {
        let mut given = old::Entity::new(old::Handle(e.handle.0), kind(&e.kind));
        given.common = common(&e.common);
        out.push(given);
    }
    out
}

/// `d` as a CADCraft drawing, with its shapes, blocks, layers, line types, text styles, groups and settings.
pub(super) fn in_cadcraft(d: &doc::Drawing) -> old::Drawing {
    let mut out = old::Drawing::new_metric();
    out.header.vars = d
        .header
        .vars
        .iter()
        .map(|(name, v)| {
            let v = match v {
                doc::HVal::Int(i) => old::HVal::Int(*i),
                doc::HVal::Real(r) => old::HVal::Real(*r),
                doc::HVal::Str(s) => old::HVal::Str(s.clone()),
                doc::HVal::Point(p) => old::HVal::Point(v3(*p)),
            };
            (name.clone(), v)
        })
        .collect();
    let layer = |l: &doc::Layer| old::Layer {
        name: l.name.clone(),
        color: colour(l.color),
        linetype: l.linetype.clone(),
        lineweight: weight(l.lineweight),
        on: l.on,
        frozen: l.frozen,
        locked: l.locked,
        plot: l.plot,
        transparency: l.transparency,
        description: l.description.clone(),
        ..Default::default()
    };
    let style = |s: &doc::TextStyle| old::TextStyle {
        name: s.name.clone(),
        font: s.font.clone(),
        height: s.height,
        width_factor: s.width_factor,
        oblique: s.oblique,
        backwards: s.backwards,
        upside_down: s.upside_down,
        ..Default::default()
    };
    out.layers = d.layers.iter().map(layer).collect();
    out.linetypes = d.linetypes.iter().map(|l| old::Linetype::simple(&l.name, &l.description, &l.pattern)).collect();
    out.text_styles = d.text_styles.iter().map(style).collect();
    let block = |b: &doc::Block| {
        let mut given = old::Block::new(&b.name);
        given.base = v3(b.base);
        given.entities = store(&b.entities);
        given.description.clone_from(&b.description);
        given.explodable = b.explodable;
        given
    };
    out.blocks = d.blocks.iter().map(|(name, b)| (name.clone(), Shared::new(block(b)))).collect();
    out.model = store(&d.model);
    let members = |g: &doc::Group| g.members.iter().map(|h| old::Handle(h.0)).collect();
    let group =
        |g: &doc::Group| old::Group { name: g.name.clone(), description: g.description.clone(), selectable: g.selectable, members: members(g) };
    out.groups = d.groups.iter().map(group).collect();
    out.handseed = d.handseed;
    out
}
