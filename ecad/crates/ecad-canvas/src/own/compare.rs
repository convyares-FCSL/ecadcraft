//! A CADCraft drawing read into ours, and what differs between the two: for the comparison tests, and only until ECAD
//! switches (the `compare` feature).
//!
//! # Semantics
//! Every difference is a line of text, and none means the two agree to the last bit. What CADCraft holds and ours has no
//! place for is a difference too, so a drawing of ECAD's that uses something left out is found here.

use std::sync::Arc as Shared;

use super::doc::{self, EntityKind as Kind, Prim, color};
use super::geom::{self, Mat3, PolyVertex, Vec2, Vec3};
use super::grips::{self, GripAction, GripMode};
use super::snap::{self, Look, SnapCurve, SnapHit, mode};
use crate::doc as old;
use cadcraft_engine::{geom as old_geom, grips as old_grips, snap as old_snap};

/// What ours has no place for, as it is found.
struct Lost(Vec<String>);

impl Lost {
    fn unless(&mut self, fine: bool, what: &str) {
        if !fine {
            self.0.push(what.into());
        }
    }
}

fn v2(p: old_geom::Vec2) -> Vec2 {
    Vec2::new(p.x, p.y)
}

fn v3(p: old_geom::Vec3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

fn back(m: &Mat3) -> old_geom::Mat3 {
    old_geom::Mat3 { a: m.a, b: m.b, c: m.c, d: m.d, e: m.e, f: m.f }
}

fn colour(c: old::color::Color) -> color::Color {
    match c {
        old::color::Color::ByLayer => color::Color::ByLayer,
        old::color::Color::ByBlock => color::Color::ByBlock,
        old::color::Color::Index(i) => color::Color::Index(i),
        old::color::Color::True(old::color::Rgb(r, g, b)) => color::Color::True(color::Rgb(r, g, b)),
    }
}

fn weight(w: old::Lineweight) -> doc::Lineweight {
    doc::Lineweight::from_dxf(w.to_dxf())
}

fn text(t: &old::Text) -> doc::Text {
    use doc::{HAlign as H, VAlign as V};
    doc::Text {
        insert: v3(t.insert),
        align_pt: t.align_pt.map(v3),
        height: t.height,
        value: t.value.clone(),
        rotation: t.rotation,
        width_factor: t.width_factor,
        oblique: t.oblique,
        style: t.style.clone(),
        halign: match t.halign {
            old::HAlign::Left => H::Left,
            old::HAlign::Center => H::Center,
            old::HAlign::Right => H::Right,
            old::HAlign::Aligned => H::Aligned,
            old::HAlign::Middle => H::Middle,
            old::HAlign::Fit => H::Fit,
        },
        valign: match t.valign {
            old::VAlign::Baseline => V::Baseline,
            old::VAlign::Bottom => V::Bottom,
            old::VAlign::Middle => V::Middle,
            old::VAlign::Top => V::Top,
        },
        backwards: t.backwards,
        upside_down: t.upside_down,
    }
}

/// `k` as ours; `None` for a kind ours does not have.
fn kind(k: &old::EntityKind, lost: &mut Lost) -> Option<Kind> {
    Some(match k {
        old::EntityKind::Line(l) => Kind::Line(doc::Line { a: v3(l.a), b: v3(l.b) }),
        old::EntityKind::Point(p) => Kind::Point(doc::Point { p: v3(p.p), angle: p.angle }),
        old::EntityKind::Circle(c) => Kind::Circle(doc::Circle { center: v3(c.center), radius: c.radius }),
        old::EntityKind::Arc(a) => Kind::Arc(doc::Arc { center: v3(a.center), radius: a.radius, start: a.start, end: a.end }),
        old::EntityKind::LwPolyline(p) => {
            lost.unless(p.elevation == 0.0, "a polyline's elevation");
            lost.unless(!p.plinegen, "a polyline's line type drawn through its corners");
            let vertex = |v: &old_geom::PolyVertex| PolyVertex { p: v2(v.p), bulge: v.bulge, start_width: v.start_width, end_width: v.end_width };
            Kind::LwPolyline(doc::LwPolyline { vertices: p.vertices.iter().map(vertex).collect(), closed: p.closed, const_width: p.const_width })
        }
        old::EntityKind::Text(t) => Kind::Text(text(t)),
        old::EntityKind::Insert(i) => {
            lost.unless(i.attribs.is_empty(), "a placed block's attributes");
            lost.unless(i.clip.is_none(), "a placed block's clip");
            lost.unless(i.cols <= 1 && i.rows <= 1, "a placed block's rows and columns");
            Kind::Insert(doc::Insert { block: i.block.clone(), insert: v3(i.insert), scale: v3(i.scale), rotation: i.rotation })
        }
        old::EntityKind::Solid(s) => Kind::Solid(doc::Solid { corners: s.corners.map(v3) }),
        old::EntityKind::Wipeout(w) => Kind::Wipeout(doc::Wipeout { boundary: w.boundary.iter().map(|p| v2(*p)).collect() }),
        other => {
            lost.0.push(format!("a shape of the kind {}", other.type_name()));
            return None;
        }
    })
}

fn common(c: &old::Common, lost: &mut Lost) -> doc::Common {
    lost.unless(c.thickness == 0.0, "a shape's thickness");
    lost.unless(c.extrusion == old_geom::Vec3::Z, "a shape's plane");
    lost.unless(c.plot_style == "ByLayer", "a shape's plot style");
    lost.unless(c.anno_scales.is_empty() && c.anno_moves.is_empty(), "a shape's annotation scales");
    lost.unless(c.xdata.is_empty(), "a shape's extended data");
    doc::Common {
        layer: c.layer.clone(),
        color: colour(c.color),
        linetype: c.linetype.clone(),
        lineweight: weight(c.lineweight),
        ltscale: c.ltscale,
        transparency: match c.transparency {
            old::Transparency::ByLayer => doc::Transparency::ByLayer,
            old::Transparency::ByBlock => doc::Transparency::ByBlock,
            old::Transparency::Percent(p) => doc::Transparency::Percent(p),
        },
        visible: c.visible,
    }
}

fn store(s: &old::EntityStore, lost: &mut Lost) -> doc::EntityStore {
    let mut out = doc::EntityStore::new();
    for e in s.iter() {
        if let Some(kind) = kind(&e.kind, lost) {
            out.push(doc::Entity { handle: doc::Handle(e.handle.0), common: common(&e.common, lost), kind });
        }
    }
    out
}

fn layer(l: &old::Layer, lost: &mut Lost) -> doc::Layer {
    lost.unless(l.plot_style == "Normal", "a layer's plot style");
    lost.unless(!l.vp_freeze_new, "a layer frozen in new viewports");
    doc::Layer {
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
    }
}

fn block(b: &old::Block, lost: &mut Lost) -> doc::Block {
    lost.unless(b.xref_path.is_none(), "a block from another file");
    lost.unless(b.array.is_none(), "an array block");
    lost.unless(!b.annotative && !b.scale_uniformly, "a block's scaling rules");
    doc::Block {
        name: b.name.clone(),
        base: v3(b.base),
        entities: store(&b.entities, lost),
        description: b.description.clone(),
        explodable: b.explodable,
    }
}

/// `d` as our drawing, and what of it ours has no place for.
pub fn drawing(d: &old::Drawing) -> (doc::Drawing, Vec<String>) {
    let mut lost = Lost(Vec::new());
    lost.unless(d.layouts.iter().all(|l| l.entities.is_empty()), "shapes on a layout");
    lost.unless(d.constraints.is_empty(), "constraints");
    let mut header = doc::Header::default();
    for (name, v) in &d.header.vars {
        let v = match v {
            old::HVal::Int(i) => doc::HVal::Int(*i),
            old::HVal::Real(r) => doc::HVal::Real(*r),
            old::HVal::Str(s) => doc::HVal::Str(s.clone()),
            old::HVal::Point(p) => doc::HVal::Point(v3(*p)),
        };
        header.set(name, v);
    }
    let linetype = |l: &old::Linetype, lost: &mut Lost| {
        lost.unless(l.pattern.iter().all(|e| e.text.is_none() && e.shape.is_none()), "text in a line type");
        doc::Linetype { name: l.name.clone(), description: l.description.clone(), pattern: l.pattern.iter().map(|e| e.length).collect() }
    };
    let style = |s: &old::TextStyle, lost: &mut Lost| {
        lost.unless(s.big_font.is_empty() && !s.vertical && !s.annotative, "a text style's big font, vertical text or annotation scale");
        doc::TextStyle {
            name: s.name.clone(),
            font: s.font.clone(),
            height: s.height,
            width_factor: s.width_factor,
            oblique: s.oblique,
            backwards: s.backwards,
            upside_down: s.upside_down,
        }
    };
    let ours = doc::Drawing {
        header,
        layers: d.layers.iter().map(|l| layer(l, &mut lost)).collect(),
        linetypes: d.linetypes.iter().map(|l| linetype(l, &mut lost)).collect(),
        text_styles: d.text_styles.iter().map(|s| style(s, &mut lost)).collect(),
        blocks: d.blocks.iter().map(|(name, b)| (name.clone(), Shared::new(block(b, &mut lost)))).collect(),
        model: store(&d.model, &mut lost),
        groups: d
            .groups
            .iter()
            .map(|g| doc::Group {
                name: g.name.clone(),
                description: g.description.clone(),
                selectable: g.selectable,
                members: g.members.iter().map(|h| doc::Handle(h.0)).collect(),
            })
            .collect(),
        handseed: d.handseed,
    };
    (ours, lost.0)
}

fn prim(p: &old::Prim) -> Option<Prim> {
    Some(match p {
        old::Prim::Seg(old_geom::Segment::Line(l)) => Prim::Seg(geom::Segment::Line(geom::Line::new(v2(l.a), v2(l.b)))),
        old::Prim::Seg(old_geom::Segment::Arc { arc, ccw }) => {
            Prim::Seg(geom::Segment::Arc { arc: geom::Arc { center: v2(arc.center), radius: arc.radius, start: arc.start, end: arc.end }, ccw: *ccw })
        }
        old::Prim::Circle(c) => Prim::Circle(geom::Circle::new(v2(c.center), c.radius)),
        old::Prim::Point(p) => Prim::Point(v2(*p)),
        old::Prim::Fill(points) => Prim::Fill(points.iter().map(|p| v2(*p)).collect()),
        _ => return None,
    })
}

/// A move, a turn, a scale, a mirror and an uneven scale, as commands and placed blocks make them.
fn moves() -> [Mat3; 5] {
    let base = Vec2::new(37.5, -12.25);
    [
        Mat3::translate(Vec2::new(12.5, -7.25)),
        Mat3::rotate_about(base, 0.7),
        Mat3::scale_about(base, 2.5),
        Mat3::mirror(base, Vec2::new(80.0, 31.0)),
        Mat3::translate(base).then_before(Mat3::scale(-1.5, 0.75)),
    ]
}

/// Everything in which our drawing made from `d` differs from it: what is left out, then for every shape, those in
/// blocks too, its pieces, its grips, the room it takes, and what [`moves`] make of it; and the drawing's extents.
pub fn differences(d: &old::Drawing) -> Vec<String> {
    let (ours, mut out) = drawing(d);
    // Written out, so a number that is not a number equals itself.
    let mut same = |what: String, a: String, b: String| {
        if a != b {
            out.push(format!("{what}: CADCraft {a}, ours {b}"));
        }
    };
    let boxed = |b: old_geom::Bounds2| format!("{:?} {:?}", v2(b.min), v2(b.max));
    let own_box = |b: geom::Bounds2| format!("{:?} {:?}", b.min, b.max);
    same("extents".into(), boxed(d.extents(&old::Space::Model)), own_box(ours.extents()));
    let stores = std::iter::once((String::new(), &d.model, &ours.model));
    let blocks = d.blocks.iter().filter_map(|(n, b)| ours.blocks.get(n).map(|o| (format!("block {n}, "), &b.entities, &o.entities)));
    for (place, theirs, own) in stores.chain(blocks) {
        for a in theirs.iter() {
            // A kind ours does not have is in the list already.
            let Some(b) = own.get(doc::Handle(a.handle.0)) else { continue };
            let what = |of: &str| format!("{place}{} {}: {of}", a.kind.type_name(), a.handle.hex());
            same(what("kind"), a.kind.type_name().into(), b.kind.type_name().into());
            same(
                what("pieces"),
                format!("{:?}", a.kind.prims().iter().map(prim).collect::<Vec<_>>()),
                format!("{:?}", b.kind.prims().into_iter().map(Some).collect::<Vec<_>>()),
            );
            same(what("grips"), format!("{:?}", a.kind.grips().into_iter().map(v2).collect::<Vec<_>>()), format!("{:?}", b.kind.grips()));
            same(what("box"), boxed(old::entity_bounds(d, a, 0)), own_box(doc::entity_bounds(&ours, b, 0)));
            same(what("extents"), boxed(old::extent_bounds(d, a)), own_box(doc::extent_bounds(&ours, b)));
            for (i, m) in moves().iter().enumerate() {
                let (mut a, mut b) = (a.kind.clone(), b.kind.clone());
                a.transform(&back(m));
                b.transform(m);
                same(what(&format!("after move {i}")), format!("{:?}", kind(&a, &mut Lost(Vec::new()))), format!("{:?}", Some(b)));
            }
        }
    }
    out
}

fn snap_hit(h: &old_snap::SnapHit) -> SnapHit {
    let deferred = h.deferred.map(|d| snap::Deferred {
        mode: d.mode,
        curve: match d.curve {
            old_snap::SnapCurve::Circle { center, radius } => SnapCurve::Circle { center: v2(center), radius },
            old_snap::SnapCurve::Arc { center, radius, start, end } => SnapCurve::Arc { center: v2(center), radius, start, end },
            old_snap::SnapCurve::Line { a, b } => SnapCurve::Line { a: v2(a), b: v2(b) },
        },
        at: v2(d.at),
    });
    SnapHit { point: v2(h.point), mode: h.mode, name: h.name, deferred }
}

/// The kinds of snap looked for: each alone, the usual ones together, and all of them.
fn kinds() -> Vec<u32> {
    let every = mode::ALL.iter().fold(0, |all, (m, _)| all | m);
    let usual = mode::END | mode::CEN | mode::INT | mode::EXT;
    mode::ALL.iter().map(|(m, _)| *m).chain([usual, usual | mode::MID | mode::PER | mode::NEA, every]).collect()
}

/// Where the snaps near `d`'s shapes differ, best one and whole list, looked for at up to `most` places spread over the
/// drawing: at the shapes' grips, a little beside them, and on the sides of their boxes.
pub fn snap_differences(d: &old::Drawing, most: usize) -> Vec<String> {
    let (ours, mut out) = drawing(d);
    let mut at: Vec<old_geom::Vec2> = Vec::new();
    for e in d.model.iter() {
        let b = old::entity_bounds(d, e, 0);
        at.extend(e.kind.grips().into_iter().chain(b.corners()).chain([b.min.mid(b.max)]));
    }
    at.retain(|p| p.is_finite());
    let step = at.len().div_ceil(most.max(1)).max(1);
    let places: Vec<(usize, old_geom::Vec2)> = at.into_iter().step_by(step).enumerate().collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    std::thread::scope(|s| {
        let parts: Vec<_> = places
            .chunks(places.len().div_ceil(threads).max(1))
            .map(|part| {
                let ours = &ours;
                s.spawn(move || part.iter().flat_map(|(i, p)| snaps_at(d, ours, *i, *p)).collect::<Vec<_>>())
            })
            .collect();
        for part in parts {
            out.extend(part.join().unwrap_or_else(|_| vec!["a look for snaps panicked".into()]));
        }
    });
    out
}

fn texts(hits: &[SnapHit]) -> Vec<String> {
    hits.iter().map(|h| format!("{h:?}")).collect()
}

/// The differences near place number `i`, `p`: its number chooses how far beside it to look and how wide.
fn snaps_at(d: &old::Drawing, ours: &super::doc::Drawing, i: usize, p: old_geom::Vec2) -> Vec<String> {
    let mut out = Vec::new();
    let aside = 0.35 * (i % 4) as f64;
    let cursor = old_geom::Vec2::new(p.x + aside, p.y - aside / 3.0);
    let aperture = [0.5, 2.0, 6.0][i % 3];
    let from = old_geom::Vec2::new(p.x - 31.0, p.y + 17.0);
    for osmode in kinds() {
        for (base, deferred) in [(None, false), (None, true), (Some(from), false), (Some(from), true)] {
            let look = Look { cursor: v2(cursor), aperture, osmode, base: base.map(v2), deferred };
            let space = old::Space::Model;
            let best = old_snap::osnap(d, &space, cursor, aperture, osmode, base, deferred).map(|h| snap_hit(&h));
            let all: Vec<_> = old_snap::osnap_all(d, &space, cursor, aperture, osmode, base, deferred).iter().map(snap_hit).collect();
            let (own, own_all) = (snap::osnap(ours, &look), snap::osnap_all(ours, &look));
            if format!("{best:?}") != format!("{own:?}") {
                out.push(format!("best snap, {look:?}: CADCraft {best:?}, ours {own:?}"));
            }
            let (all, own_all) = (texts(&all), texts(&own_all));
            if let Some(at) = (0..all.len().max(own_all.len())).find(|i| all.get(*i) != own_all.get(*i)) {
                out.push(format!("snap {at} of {}, {look:?}: CADCraft {:?}, ours {:?}", all.len(), all.get(at), own_all.get(at)));
            }
        }
    }
    out
}

fn old_action(a: GripAction) -> old_grips::GripAction {
    use old_grips::GripAction as O;
    match a {
        GripAction::AddVertex => O::AddVertex,
        GripAction::RemoveVertex => O::RemoveVertex,
        GripAction::ToArc => O::ToArc,
        GripAction::ToLine => O::ToLine,
        GripAction::Lengthen => O::Lengthen,
        GripAction::Radius => O::Radius,
    }
}

/// Where dragging the grips of `d`'s shapes differs: every grip, stretched, with each entry of its menu, and as the
/// base of the other modes.
pub fn grip_differences(d: &old::Drawing) -> Vec<String> {
    let mut out = Vec::new();
    let made = |k: Option<old::EntityKind>| k.map(|k| kind(&k, &mut Lost(Vec::new())));
    for e in d.model.iter() {
        let Some(own) = kind(&e.kind, &mut Lost(Vec::new())) else { continue };
        // One past the last: refused by both.
        for i in 0..=own.grips().len() {
            let grip = own.grips().get(i).copied().unwrap_or_default();
            let mut same = |what: String, a: String, b: String| {
                if a != b {
                    out.push(format!("{} {} grip {i}, {what}: CADCraft {a}, ours {b}", e.kind.type_name(), e.handle.hex()));
                }
            };
            for by in [Vec2::new(3.0, -1.5), Vec2::ZERO, Vec2::new(f64::NAN, 0.0)] {
                let to = grip + by;
                let old_to = old_geom::Vec2::new(to.x, to.y);
                let stretched = grips::stretch_grip(&own, i, to).map(Some);
                same(format!("to {to:?}"), format!("{:?}", made(old_grips::stretch_grip(&e.kind, i, old_to))), format!("{stretched:?}"));
                let actions = grips::grip_actions(&own, i);
                same("menu".into(), format!("{:?}", old_grips::grip_actions(&e.kind, i)), format!("{actions:?}"));
                for a in actions {
                    for value in [None, Some(1.25), Some(-1e6)] {
                        let theirs = made(old_grips::grip_action(&e.kind, i, old_action(a), Some(old_to), value));
                        let ours = grips::grip_action(&own, i, a, Some(to), value).map(Some);
                        same(format!("{a:?} {to:?} {value:?}"), format!("{theirs:?}"), format!("{ours:?}"));
                    }
                }
                let old_grip = old_geom::Vec2::new(grip.x, grip.y);
                for (m, o) in [
                    (GripMode::Stretch, old_grips::GripMode::Stretch),
                    (GripMode::Move, old_grips::GripMode::Move),
                    (GripMode::Rotate, old_grips::GripMode::Rotate),
                    (GripMode::Scale, old_grips::GripMode::Scale),
                    (GripMode::Mirror, old_grips::GripMode::Mirror),
                ] {
                    let theirs = old_grips::mode_matrix(o, old_grip, old_to);
                    same(format!("{m:?} {to:?}"), format!("{theirs:?}"), format!("{:?}", grips::mode_matrix(m, grip, to)));
                }
            }
        }
    }
    out
}
