//! A CADCraft drawing read into ours, and what differs between the two: for the comparison tests, and only until ECAD
//! switches (the `compare` feature).
//!
//! # Semantics
//! Every difference is a line of text, and none means the two agree to the last bit. What CADCraft holds and ours has no
//! place for is a difference too, so a drawing of ECAD's that uses something left out is found here.

mod given_back;
mod session;

use std::collections::HashSet;
use std::sync::Arc as Shared;

use super::doc::{self, EntityKind as Kind, Prim, color};
use super::geom::{self, Mat3, PolyVertex, Vec2, Vec3};
use super::grips::{self, GripAction, GripMode};
use super::snap::{self, Look, SnapCurve, SnapHit, mode};
use super::{render as own_render, text as own_text};
use crate::cadcraft::doc as old;
use cadcraft_engine::{geom as old_geom, grips as old_grips, snap as old_snap};
pub use session::session_differences;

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
        old::EntityKind::Circle(c) => Kind::Circle(doc::Circle { center: v3(c.center), radius: c.radius, fill: None }),
        old::EntityKind::Arc(a) => Kind::Arc(doc::Arc { center: v3(a.center), radius: a.radius, start: a.start, end: a.end }),
        old::EntityKind::LwPolyline(p) => {
            lost.unless(p.elevation == 0.0, "a polyline's elevation");
            lost.unless(!p.plinegen, "a polyline's line type drawn through its corners");
            let vertex = |v: &old_geom::PolyVertex| PolyVertex { p: v2(v.p), bulge: v.bulge, start_width: v.start_width, end_width: v.end_width };
            Kind::LwPolyline(doc::LwPolyline {
                vertices: p.vertices.iter().map(vertex).collect(),
                closed: p.closed,
                const_width: p.const_width,
                fill: None,
            })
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

/// Our drawing `d` as a CADCraft drawing to hold the comparisons against, and what did not come through both ways.
pub fn in_cadcraft(d: &doc::Drawing) -> (old::Drawing, Vec<String>) {
    let theirs = given_back::in_cadcraft(d);
    let (again, mut lost) = drawing(&theirs);
    if again != *d {
        lost.push("the drawing is not the same after CADCraft and back".into());
    }
    (theirs, lost)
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

/// Give CADCraft the faces the program gave ours. Whether it has them now, and there are any.
pub fn same_faces() -> bool {
    use cadcraft_engine::fonts::ttf::{EmbeddedFace, embedder_faces, register_faces};
    let theirs = |f: &own_text::OwnFace| EmbeddedFace { family: f.family, style: f.style, bytes: f.bytes };
    let faces: Vec<EmbeddedFace> = crate::fonts::ttf::embedder_faces().iter().map(theirs).collect();
    // Kept for as long as the test runs. Given before by another test of the same program, they are the same ones.
    let _ = register_faces(Vec::leak(faces));
    !embedder_faces().is_empty()
}

/// Both look for SHX fonts in `folder`.
pub fn look_in(folder: &std::path::Path) {
    cadcraft_engine::fonts::shx::set_font_dirs(vec![folder.into()]);
    own_text::Fonts::shared().look_in(vec![folder.into()]);
}

/// Let CADCraft look for a character a text's font lacks in the fonts ours looks in, best first. By itself it takes an
/// East Asian font first, even for a Latin letter; ours does not, on purpose.
pub fn same_stand_ins() {
    cadcraft_engine::fonts::ttf::set_fallback_fonts(&own_text::STAND_INS.join(","));
}

/// The strokes of `b` in the order of `a`'s: ours puts underlines last, and the order of strokes in one colour shows nothing.
fn in_order_of(a: &[Vec<Vec2>], mut b: Vec<Vec<Vec2>>, near: f64) -> Vec<Vec<Vec2>> {
    let mut out = Vec::new();
    for s in a {
        let same = |t: &Vec<Vec2>| t.len() == s.len() && t.iter().zip(s).all(|(p, q)| p.dist(*q) <= near);
        if let Some(i) = b.iter().position(same) {
            out.push(b.remove(i));
        }
    }
    out.extend(b);
    out
}

/// How two lists of outlines or strokes differ.
fn far_apart(a: &[Vec<Vec2>], b: &[Vec<Vec2>], near: f64) -> Option<String> {
    if a.len() != b.len() {
        return Some(format!("{} pieces, ours {}", a.len(), b.len()));
    }
    let apart = |(a, b): (&Vec<Vec2>, &Vec<Vec2>)| a.len() != b.len() || a.iter().zip(b).any(|(p, q)| p.dist(*q) > near);
    let i = a.iter().zip(b).position(apart)?;
    Some(format!("piece {i}: {:?}, ours {:?}", a.get(i), b.get(i)))
}

/// Where the texts of `d`, those in blocks too, are drawn differently: their strokes, outlines, box and width, the start
/// of their baseline, and what a file that keeps text as text is told they say. `near` is how far apart two points may
/// be, as a part of the text's height: a font's own units are scaled at another moment.
pub fn text_differences(d: &old::Drawing, fonts: &own_text::Fonts, near: f64) -> Vec<String> {
    use cadcraft_engine::{fonts as old_fonts, render as old_render};
    let (ours, mut out) = drawing(d);
    let points = |lines: &[Vec<old_geom::Vec2>]| lines.iter().map(|l| l.iter().map(|p| v2(*p)).collect()).collect::<Vec<Vec<Vec2>>>();
    for e in d.model.iter().chain(d.blocks.values().flat_map(|b| b.entities.iter())) {
        let old::EntityKind::Text(t) = &e.kind else { continue };
        let (theirs, bounds) = old_render::place_text_entity(d, t, &t.value);
        let own = own_text::place(fonts, &ours, &text(t));
        let near = near * t.height.abs().max(own.height) * own.width_factor.abs().max(1.0);
        let mut differs = |what: &str, how: String| out.push(format!("text {:?} in {}, {what}: CADCraft {how}", t.value, t.style));
        let strokes = points(&theirs.strokes);
        if let Some(how) = far_apart(&strokes, &in_order_of(&strokes, own.shaped.strokes.clone(), near), near) {
            differs("strokes", how);
        }
        // CADCraft keeps a place for a character that draws nothing; ours has none.
        let drawn: Vec<_> = theirs.glyphs.iter().flatten().map(|o| o.iter().map(|p| v2(*p)).collect()).collect();
        let own_drawn: Vec<_> = own.shaped.glyphs.iter().flat_map(own_text::PlacedGlyph::outlines).collect();
        if let Some(how) = far_apart(&drawn, &own_drawn, near) {
            differs("outlines", how);
        }
        let (theirs_say, ours_say): (String, String) =
            (theirs.text.iter().map(|g| g.ch).filter(|c| !c.is_whitespace()).collect(), own.shaped.glyphs.iter().map(|g| g.says.as_str()).collect());
        if theirs_say != ours_say {
            differs("words", format!("{theirs_say:?}, ours {ours_say:?}"));
        }
        if (theirs.width - own.shaped.width).abs() > near {
            differs("width", format!("{}, ours {}", theirs.width, own.shaped.width));
        }
        if v2(bounds.min).dist(own.bounds().min) > near || v2(bounds.max).dist(own.bounds().max) > near {
            differs("box", format!("{bounds:?}, ours {:?}", own.bounds()));
        }
        let style = d.text_style(&t.style).cloned().unwrap_or_default();
        let font = old_fonts::TextFont::resolve(&style.font);
        let fitted = old_render::fitted_text_entity(d, t, &t.value);
        if [(fitted.height, own.height), (fitted.width_factor, own.width_factor), (fitted.rotation, own.rotation)]
            .iter()
            .any(|(a, b)| (a - b).abs() > 1e-9)
        {
            differs(
                "fit",
                format!("{} {} {}, ours {} {} {}", fitted.height, fitted.width_factor, fitted.rotation, own.height, own.width_factor, own.rotation),
            );
        }
        let flat = old_fonts::text_width(&font, &t.value, t.height, t.width_factor);
        let own_font = ours.text_style(&t.style).and_then(|s| fonts.find(&s.font));
        let own_flat = own_text::width(fonts, own_font.as_ref(), &t.value, t.height, t.width_factor);
        // Of a line in two directions CADCraft measures less than it draws; ours measures what it draws.
        let measured_as_drawn = (flat * fitted.height / t.height * fitted.width_factor / t.width_factor - theirs.width).abs() <= near;
        if t.height > 0.0 && measured_as_drawn && (flat - own_flat).abs() > near {
            differs("measured width", format!("{flat}, ours {own_flat}"));
        }
    }
    out
}

/// The ways a page is drawn: on the screen near and far, as a small preview, and on paper in colour and in black.
fn ways(d: &old::Drawing) -> Vec<(&'static str, own_render::Options, cadcraft_engine::render::Options)> {
    use cadcraft_engine::render as old_render;
    let all = d.model.iter().filter(|e| d.is_visible(e)).fold(old_geom::Bounds2::EMPTY, |b, e| b.union(&old::entity_bounds(d, e, 0)));
    let size = Some(all.width().max(all.height())).filter(|s| s.is_finite() && *s > 0.0).unwrap_or(100.0);
    let near = old_geom::Bounds2::new(all.center() - old_geom::Vec2::new(size, size) * 0.1, all.center() + old_geom::Vec2::new(size, size) * 0.1);
    let mono = old::plot_style_table(d, "monochrome.ctb").map(Shared::new);
    let way = |pixel: f64, on_screen, printing, mono: Option<Shared<cadcraft_engine::doc::PlotStyleTable>>, view: Option<old_geom::Bounds2>| {
        let ours = own_render::Options {
            tolerance: pixel * 0.5,
            min_dash: if printing { 0.0 } else { pixel * 2.0 },
            lineweights: true,
            transparency: true,
            on_screen,
            printing,
            mono: mono.is_some(),
            view: view.map(|b| geom::Bounds2::new(v2(b.min), v2(b.max))),
            ..own_render::Options::default()
        };
        let theirs = old_render::Options {
            tolerance: ours.tolerance,
            min_dash: ours.min_dash,
            lineweights: true,
            transparency: true,
            on_screen,
            plot_style_table: mono,
            view,
            ..old_render::Options::default()
        };
        (ours, theirs)
    };
    [
        ("on the screen", way(size / 1600.0, true, false, None, None)),
        ("on the screen, near", way(size / 8000.0, true, false, None, Some(near))),
        ("as a preview", way(size / 200.0, false, false, None, None)),
        ("on paper", way(0.05, false, true, None, None)),
        ("on paper in black", way(0.05, false, true, mono, None)),
    ]
    .map(|(name, (ours, theirs))| (name, ours, theirs))
    .into()
}

fn area(triangles: &[Vec2]) -> f64 {
    triangles.as_chunks::<3>().0.iter().map(|[a, b, c]| (*b - *a).cross(*c - *a).abs() / 2.0).sum()
}

/// Where the picture of `d` differs: every mark in order, its colour, thickness and layer, and its points; of a filled area
/// its box and size, as the two cut it into other triangles. `near` is how far apart two points may be, on the page. On the
/// screen a filled area may be off by a quarter of a pixel: both draw small letters that much simpler, and which point of a
/// curve they keep can turn on the last digit.
pub fn picture_differences(d: &old::Drawing, near: f64) -> Vec<String> {
    use cadcraft_engine::render as old_render;
    let (ours, mut out) = drawing(d);
    for (way, own_options, options) in ways(d) {
        let theirs = if own_options.printing {
            old_render::build_plot(d, &old::Space::Model, &options)
        } else {
            old_render::build(d, &old::Space::Model, &options)
        };
        let own = own_render::build(&ours, &own_options);
        if (theirs.prims.len(), theirs.truncated, theirs.undashed) != (own.marks.len(), own.truncated, own.undashed) {
            out.push(format!(
                "{way}: CADCraft {} marks, {} lines undashed, cut short {}; ours {}, {}, {}",
                theirs.prims.len(),
                theirs.undashed,
                theirs.truncated,
                own.marks.len(),
                own.undashed,
                own.truncated
            ));
        }
        for (i, (a, b)) in theirs.prims.iter().zip(&own.marks).enumerate() {
            let kind = match a.kind {
                old_render::Kind::Polyline => Some(own_render::Kind::Polyline),
                old_render::Kind::Tris => Some(own_render::Kind::Tris),
                old_render::Kind::Mask => Some(own_render::Kind::Mask),
                old_render::Kind::Point => Some(own_render::Kind::Point),
                _ => None,
            };
            let old::color::Rgb(r, g, bl) = a.color;
            let look = (kind, a.handle.0, color::Rgb(r, g, bl), a.aci7, a.lw, a.transparency);
            let own_look = (Some(b.kind), b.handle.0, b.color, b.aci7, b.lw, b.transparency);
            let layer = theirs.prim_layers.get(i).copied();
            if look != own_look || (own_options.printing && layer != b.layer) {
                out.push(format!("{way}, mark {i}: CADCraft {look:?} on layer {layer:?}, ours {own_look:?} on layer {:?}", b.layer));
                break;
            }
            let (pts, own_pts): (Vec<Vec2>, _) = (theirs.points(a).iter().map(|p| v2(*p)).collect(), own.points(b));
            let odd = |p: &Vec2| !p.is_finite();
            let same = if matches!(b.kind, own_render::Kind::Tris | own_render::Kind::Mask) {
                let (x, y) = (geom::Bounds2::from_points(pts.iter().copied()), geom::Bounds2::from_points(own_pts.iter().copied()));
                let near = near.max(own_options.min_dash / 8.0);
                let edge = (x.width() + x.height()).max(near);
                x.min.dist(y.min) <= near && x.max.dist(y.max) <= near && (area(&pts) - area(own_pts)).abs() <= near * edge * 4.0
            } else {
                pts.len() == own_pts.len() && pts.iter().zip(own_pts).all(|(p, q)| p.dist(*q) <= near || (odd(p) && odd(q)))
            };
            if !same {
                let few =
                    |p: &[Vec2]| (p.len(), area(p), geom::Bounds2::from_points(p.iter().copied()), p.iter().take(3).copied().collect::<Vec<_>>());
                out.push(format!("{way}, mark {i} {:?} of {:?}: CADCraft {:?}, ours {:?}", b.kind, b.handle, few(&pts), few(own_pts)));
            }
        }
        // What a file that keeps text as text is told: which mark says what. CADCraft names each character of a joined one.
        let mut said: Vec<(u32, String)> = Vec::new();
        for t in theirs.texts.iter().filter(|t| t.glyph.gid != 0) {
            match said.last_mut().filter(|(mark, _)| *mark == t.prim) {
                Some((_, s)) => s.push(t.glyph.ch),
                None => said.push((t.prim, t.glyph.ch.to_string())),
            }
        }
        let own_said: Vec<_> = own.texts.iter().filter(|t| !t.glyph.says.is_empty()).map(|t| (t.mark, t.glyph.says.clone())).collect();
        if said != own_said {
            let i = said.iter().zip(&own_said).position(|(a, b)| a != b);
            let at = i.unwrap_or(said.len().min(own_said.len()));
            out.push(format!("{way}, text {at}: CADCraft {:?}, ours {:?}", said.get(at), own_said.get(at)));
        }
    }
    out
}

/// Where the images of `d` differ, `side` pixels wide and high: how many pixels by more than `shade` of 255. None may with
/// every letter drawn in full; with small ones drawn simpler, as the screen has them, up to `most` in a thousand of the pixels that are drawn on.
pub fn image_differences(d: &old::Drawing, side: u32, shade: u8, most: usize) -> Vec<String> {
    use cadcraft_engine::render as old_render;
    let (ours, mut out) = drawing(d);
    let mut whole = old_render::build(d, &old::Space::Model, &old_render::Options::default()).bounds;
    if whole.is_empty() || !whole.min.is_finite() || !whole.max.is_finite() {
        whole = old_geom::Bounds2::new(old_geom::Vec2::ZERO, old_geom::Vec2::new(100.0, 100.0));
    }
    // All of it, and a tenth of it from the middle.
    for (zoom, background, simpler) in [(1.0, [33, 40, 48], false), (1.0, [33, 40, 48], true), (10.0, [255, 255, 255], true)] {
        let theirs_view = old_render::raster::View::fit(&whole, side, side, 0.05);
        let theirs_view = old_render::raster::View { scale: theirs_view.scale * zoom, ..theirs_view };
        let view = own_render::raster::View { center: v2(theirs_view.center), scale: theirs_view.scale, width: side, height: side };
        let options = old_render::Options {
            tolerance: 0.5 / view.scale,
            min_dash: if simpler { 2.0 / view.scale } else { 0.0 },
            lineweights: true,
            transparency: true,
            view: Some(theirs_view.world_bounds()),
            ..old_render::Options::default()
        };
        let own_options = own_render::Options {
            tolerance: options.tolerance,
            min_dash: options.min_dash,
            lineweights: true,
            transparency: true,
            view: Some(view.world_bounds()),
            ..own_render::Options::default()
        };
        let [r, g, b] = background;
        let theirs = old_render::raster::RasterOptions { background: old::color::Rgb(r, g, b), px_per_mm: 3.0, ..Default::default() };
        let own = own_render::raster::RasterOptions { background: color::Rgb(r, g, b), px_per_mm: 3.0, ..Default::default() };
        let old_image = old_render::raster::render(&old_render::build(d, &old::Space::Model, &options), &theirs_view, &theirs);
        let own_image = own_render::raster::render(&own_render::build(&ours, &own_options), &view, &own);
        let (Some(a), Some(b)) = (old_image, own_image) else {
            out.push(format!("at {zoom} times: one of them has no image"));
            continue;
        };
        let differ = |(p, q): (&[u8; 4], &[u8; 4])| p.iter().zip(q).any(|(x, y)| x.abs_diff(*y) > shade);
        let pairs = || a.data().as_chunks::<4>().0.iter().zip(b.data().as_chunks::<4>().0);
        let apart = pairs().filter(|p| differ(*p)).count();
        let paper = a.pixel(0, 0);
        let drawn = a.pixels().iter().filter(|p| Some(**p) != paper).count();
        if apart > if simpler { drawn * most / 1000 } else { 0 } {
            let first = pairs().position(differ).unwrap_or_default();
            let side = side as usize;
            out.push(format!("at {zoom} times, simpler {simpler}: {apart} pixels differ, the first at {}, {}", first % side, first / side));
        }
    }
    out
}

/// The handles of `picked` CADCraft's canvas and ours must agree on: all but those in `guessed`.
fn agreed<'a>(picked: impl IntoIterator<Item = &'a u64>, guessed: &HashSet<u64>) -> Vec<u64> {
    picked.into_iter().copied().filter(|h| !guessed.contains(h)).collect()
}

/// The shapes that hold a text, themselves or in a placed block. CADCraft guesses a text's box from its number of letters, and
/// ours takes what is drawn, so the two select them differently on purpose. So with a polyline of one corner, which draws nothing:
/// CADCraft's window takes it. `turned`: also a placed block that is turned, of which CADCraft wants the whole box in a window
/// and ours what it draws.
fn guessed(d: &old::Drawing, turned: bool) -> HashSet<u64> {
    fn holds_text(d: &old::Drawing, e: &old::Entity, turned: bool, depth: usize) -> bool {
        match &e.kind {
            old::EntityKind::Text(_) => true,
            old::EntityKind::LwPolyline(p) => p.vertices.len() < 2,
            old::EntityKind::Insert(i) => {
                (turned && (i.rotation / std::f64::consts::FRAC_PI_2).fract().abs() > 1e-9)
                    || d.block(&i.block).is_some_and(|b| depth > 0 && b.entities.iter().any(|e| holds_text(d, e, turned, depth - 1)))
            }
            _ => false,
        }
    }
    d.model.iter().filter(|e| holds_text(d, e, turned, 16)).map(|e| e.handle.0).collect()
}

/// Where a click, a window, a fence and a polygon select differently, tried at `most` places spread over the shapes of `d`,
/// each at a few sizes. Then how many selections were compared, and how many shapes they took.
pub fn pick_differences(d: &old::Drawing, most: usize) -> (Vec<String>, [usize; 2]) {
    use cadcraft_engine::select as old_select;
    let (ours, mut out) = drawing(d);
    let (texts, loose) = (guessed(d, false), guessed(d, true));
    let model = &old::Space::Model;
    let boxes: Vec<_> = d.model.iter().map(|e| old::entity_bounds(d, e, 0)).filter(|b| !b.is_empty() && b.width().is_finite()).collect();
    let mut count = [0, 0];
    let handles = |v: Vec<old::Handle>| v.into_iter().map(|h| h.0).collect::<Vec<_>>();
    let own_handles = |v: Vec<doc::Handle>| v.into_iter().map(|h| h.0).collect::<Vec<_>>();
    for (i, b) in boxes.iter().step_by(boxes.len().div_ceil(most.max(1)).max(1)).enumerate() {
        // On its edge, beside it and in its middle, in turn.
        let at = [b.min, old_geom::Vec2::new(b.max.x, b.center().y), b.center(), b.max + old_geom::Vec2::new(0.4, 0.3)];
        for (j, p) in at.into_iter().enumerate() {
            let size = [0.7, 3.1, 11.3, 40.7][(i + j) % 4];
            let q = v2(p);
            let reach = old_geom::Vec2::new(size, size * 0.6);
            let window = old_geom::Bounds2::new(p - reach, p + reach);
            let own_window = geom::Bounds2::new(v2(window.min), v2(window.max));
            let corner = |x: f64, y: f64| p + old_geom::Vec2::new(x * size, y * size);
            let zigzag = [corner(-1.0, -0.8), corner(0.3, 1.1), corner(0.9, -0.2)];
            let own_zigzag = zigzag.map(v2);
            let mut check = |what: &str, theirs: Vec<u64>, own: Vec<u64>, except: &HashSet<u64>| {
                let (a, b) = (agreed(&theirs, except), agreed(&own, except));
                (count[0], count[1]) = (count[0] + 1, count[1] + a.len());
                if a != b {
                    let odd = |x: &[u64], y: &[u64]| x.iter().filter(|h| !y.contains(h)).take(3).copied().collect::<Vec<_>>();
                    out.push(format!("{what} at {p:?}, {size}: CADCraft alone {:?}, ours alone {:?}", odd(&a, &b), odd(&b, &a)));
                }
            };
            let theirs = handles(old_select::pick_all(d, model, p, size / 4.0));
            let own = own_handles(super::pick::pick_all(&ours, q, size / 4.0));
            let first = super::pick::pick(&ours, q, size / 4.0).map(|h| h.0);
            check("the top one", own.first().copied().into_iter().collect(), first.into_iter().collect(), &HashSet::new());
            check("a click", theirs, own, &texts);
            // CADCraft follows a curve this closely in a polygon; ours is closer when a shape must be inside.
            let as_close = super::pick::tolerance(&geom::Bounds2::from_points(own_zigzag));
            for crossing in [false, true] {
                let except = if crossing { &texts } else { &loose };
                let theirs = handles(old_select::select_window(d, model, window, crossing));
                check(
                    if crossing { "a crossing window" } else { "a window" },
                    theirs,
                    own_handles(super::pick::select_window(&ours, own_window, crossing)),
                    except,
                );
                let theirs = handles(old_select::select_polygon(d, model, &zigzag, crossing));
                check(
                    if crossing { "a crossing polygon" } else { "a polygon" },
                    theirs,
                    own_handles(super::pick::select_polygon_at(&ours, &own_zigzag, crossing, as_close)),
                    except,
                );
            }
            let theirs = handles(old_select::select_fence(d, model, &zigzag));
            check("a fence", theirs, own_handles(super::pick::select_fence(&ours, &own_zigzag)), &texts);
        }
    }
    (out, count)
}
