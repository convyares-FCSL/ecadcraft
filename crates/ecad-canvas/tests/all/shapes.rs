//! The pieces, grips and boxes of awkward shapes, what moving, turning, scaling and mirroring make of them, and where the
//! cursor snaps on them.

use std::sync::Arc as Shared;

use ecad_canvas::doc::{
    Arc, Block, Circle, Common, Drawing, Entity, EntityKind, HAlign, Handle, Insert, Line, LwPolyline, Point, Solid, Text, VAlign, Wipeout,
    entity_bounds, extent_bounds,
};
use ecad_canvas::geom::{Mat3, PolyVertex, Vec2, Vec3};
use ecad_canvas::grips::{GripMode, grip_action, grip_actions, mode_matrix, stretch_grip};
use ecad_canvas::snap::{Look, SnapHit, mode, osnap, osnap_all};

use crate::record::{same_as_recorded, sign};

fn v(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn polylines() -> Vec<EntityKind> {
    let mut out = Vec::new();
    // Straight, curved both ways, past a half circle, next to nothing, repeated corners and numbers that are none.
    for bulges in [[0.0; 4], [1.0, -0.4, 0.0, 3.0], [1e-13, -1e-9, 25.0, -1.0], [f64::NAN, f64::INFINITY, 0.2, 0.0]] {
        for (closed, const_width, end_width) in [(false, 0.0, 0.0), (true, 0.0, 1.5), (true, 2.0, 0.5), (false, -1.0, f64::NAN)] {
            let at = [(0.0, 0.0), (10.0, 0.0), (10.0, 0.0), (4.0, 8.0)];
            let vertices = at.iter().zip(bulges).map(|((x, y), bulge)| PolyVertex { p: Vec2::new(*x, *y), bulge, start_width: 0.25, end_width });
            out.push(EntityKind::LwPolyline(LwPolyline { vertices: vertices.collect(), closed, const_width, fill: None }));
        }
    }
    out.push(EntityKind::LwPolyline(LwPolyline { vertices: Vec::new(), closed: true, const_width: 0.0, fill: None }));
    out
}

fn texts() -> Vec<EntityKind> {
    let aligns = [HAlign::Left, HAlign::Center, HAlign::Right, HAlign::Aligned, HAlign::Middle, HAlign::Fit];
    let mut out = Vec::new();
    for (i, halign) in aligns.into_iter().enumerate() {
        for valign in [VAlign::Baseline, VAlign::Bottom, VAlign::Middle, VAlign::Top] {
            for (value, height, width_factor, second) in [
                ("=A1+S1-X2:14", 2.5, 1.0, Some(v(40.0, 12.0))),
                ("%%uunder%%u %%oover%%o %%c12%%d \\U+00B5F 100%", 3.5, 0.8, None),
                ("  ", 2.5, 1.0, Some(v(1.0, 1.0))),
                ("0", 0.0, 0.0, Some(v(5.0, 5.0))),
                ("%%200%%%%%x\u{200B}", f64::NAN, -0.5, Some(v(5.0, 5.001))),
            ] {
                out.push(EntityKind::Text(Text {
                    insert: v(5.0, 5.0),
                    align_pt: second,
                    height,
                    value: value.into(),
                    rotation: i as f64,
                    width_factor,
                    oblique: 0.2,
                    style: "Standard".into(),
                    halign,
                    valign,
                    backwards: i % 2 == 1,
                    upside_down: i % 3 == 1,
                }));
            }
        }
    }
    out
}

fn simple() -> Vec<EntityKind> {
    let corners = [v(0.0, 0.0), v(6.0, 0.0), v(0.0, 3.0), v(6.0, 3.0)];
    let square = [(0.0, 0.0), (8.0, 0.0), (8.0, 6.0), (0.0, 6.0)].map(|(x, y)| Vec2::new(x, y));
    let mut out = vec![
        EntityKind::Line(Line { a: v(1.0, 2.0), b: v(-3.0, 1e7) }),
        EntityKind::Line(Line { a: v(4.0, 4.0), b: v(4.0, 4.0) }),
        EntityKind::Point(Point { p: v(-2.0, 9.0), angle: 0.3 }),
        EntityKind::Circle(Circle { center: v(3.0, 3.0), radius: 4.0, fill: None }),
        EntityKind::Circle(Circle { center: v(3.0, 3.0), radius: 0.0, fill: None }),
        EntityKind::Solid(Solid { corners }),
        EntityKind::Wipeout(Wipeout { boundary: square.to_vec() }),
        EntityKind::Wipeout(Wipeout { boundary: square.iter().copied().chain([square[0]]).collect() }),
        EntityKind::Wipeout(Wipeout { boundary: vec![square[0]] }),
    ];
    for (start, end) in [(0.0, 1.0), (5.5, 0.5), (1.0, 1.0), (-7.0, 20.0), (0.0, 1e-15)] {
        out.push(EntityKind::Arc(Arc { center: v(2.0, -1.0), radius: 7.5, start, end }));
    }
    out
}

/// `shapes` on the page, in a block, and that block placed turned, mirrored and inside another; with `uneven` also with a
/// scale of its own each way.
fn awkward(shapes: &[EntityKind], uneven: bool) -> Drawing {
    let mut d = Drawing::new_metric();
    for (layer, on, frozen) in [("Off", false, false), ("Frozen", true, true)] {
        d.ensure_layer(layer);
        let l = d.layer_mut(layer).unwrap();
        (l.on, l.frozen) = (on, frozen);
    }
    let on = |layer: &str| Common { layer: layer.into(), ..Common::default() };
    let layers = ["0", "Off", "Frozen", "Missing"];
    let mut inner = Block::new("Inner");
    inner.base = v(2.0, 1.0);
    for (i, kind) in shapes.iter().enumerate() {
        let common = on(layers[i % layers.len()]);
        d.add(common.clone(), kind.clone());
        inner.entities.push(Entity { handle: Handle(i as u64 + 1), common, kind: kind.clone() });
    }
    let placed =
        |block: &str, scale: Vec3, rotation: f64| EntityKind::Insert(Insert { block: block.into(), insert: v(30.0, -20.0), scale, rotation });
    let mut outer = Block::new("Outer");
    outer.entities.push(Entity::new(Handle(1), placed("Inner", v(2.0, 2.0), 1.0)));
    outer.entities.push(Entity::new(Handle(2), placed("Outer", v(1.0, 1.0), 0.5)));
    for b in [inner, outer, Block::new("Empty")] {
        d.blocks.insert(b.name.clone(), Shared::new(b));
    }
    for block in ["Inner", "OUTER", "Empty", "Nowhere"] {
        for (scale, rotation) in [(v(1.0, 1.0), 0.0), (v(-1.0, 1.0), 0.7), (v(0.5, 3.0), 4.0), (v(0.0, 1.0), 0.0)] {
            if !uneven && scale.x.abs() != scale.y {
                continue;
            }
            d.add(on("0"), placed(block, scale, rotation));
        }
    }
    d
}

fn every_shape() -> Vec<EntityKind> {
    [simple(), polylines(), texts()].concat()
}

/// Looked at from the line.s end, exactly as far from the middle of the box as from the middle of its upper side.
#[test]
fn a_midpoint_goes_before_the_middle_of_its_shape_when_as_near() {
    let corner = |(x, y)| PolyVertex { p: Vec2::new(x, y), ..PolyVertex::default() };
    let vertices = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (0.0, 1.0)].map(corner).to_vec();
    let square = LwPolyline { vertices, closed: true, const_width: 0.0, fill: None };
    let mut d = Drawing::new_metric();
    for kind in [EntityKind::Line(Line { a: v(1.25, 0.75), b: v(9.0, 9.0) }), EntityKind::LwPolyline(square)] {
        d.add(Common::default(), kind);
    }
    let cursor = Vec2::new(1.25, 0.75);
    let look = Look { cursor, aperture: 1.0, osmode: mode::MID | mode::GCEN, base: None, deferred: false };
    let hit = osnap(&d, &look).unwrap();
    assert_eq!((hit.name, hit.point), ("Midpoint", Vec2::new(1.0, 1.0)));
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

/// Every way to drag every grip of `kind`: stretched, each entry of its menu, and as the base of the other modes.
fn drags(kind: &EntityKind) -> String {
    let mut out = String::new();
    // One past the last: refused.
    for i in 0..=kind.grips().len() {
        let grip = kind.grips().get(i).copied().unwrap_or_default();
        for by in [Vec2::new(3.0, -1.5), Vec2::ZERO, Vec2::new(f64::NAN, 0.0)] {
            let to = grip + by;
            out += &format!("{:?}", stretch_grip(kind, i, to, false));
            for a in grip_actions(kind, i) {
                for value in [None, Some(1.25), Some(-1e6)] {
                    out += &format!("{a:?} {:?}", grip_action(kind, i, a, Some(to), value));
                }
            }
            for m in [GripMode::Stretch, GripMode::Move, GripMode::Rotate, GripMode::Scale, GripMode::Mirror] {
                out += &format!("{m:?} {:?}", mode_matrix(m, grip, to));
            }
        }
    }
    out
}

#[test]
fn awkward_shapes_have_the_pieces_grips_and_boxes_they_had() {
    let _ = crate::picture::page();
    let d = awkward(&every_shape(), true);
    let mut out = vec![format!("> the page: {:?}", d.extents())];
    for e in d.model.iter() {
        out.push(format!("> {} {}", e.kind.type_name(), e.handle.hex()));
        out.push(format!("  box: {:?}, on paper {:?}", entity_bounds(&d, e, 0), extent_bounds(&d, e)));
        out.push(format!("  pieces: {}", sign(&format!("{:?} {:?}", e.kind.prims(), e.kind.grips()))));
        let moved = moves().map(|m| {
            let mut kind = e.kind.clone();
            kind.transform(&m);
            format!("{kind:?}")
        });
        out.push(format!("  moved: {}", sign(&moved.concat())));
        out.push(format!("  dragged: {}", sign(&drags(&e.kind))));
    }
    same_as_recorded("shapes", &out);
}

/// `hits` as they came, but those equally far from the cursor by their kind and where they are: only the last digit
/// of their distance, another on another computer, puts one before the other.
fn in_one_order(mut hits: Vec<SnapHit>, cursor: Vec2) -> Vec<SnapHit> {
    let place = |h: &SnapHit| (h.name, [h.point.x, h.point.y].map(|v| (v * 1e6).round() as i64));
    let alike = |a: &SnapHit, b: &SnapHit| (a.point.dist(cursor) - b.point.dist(cursor)).abs() < 1e-9;
    hits.chunk_by_mut(alike).for_each(|equal| equal.sort_by_key(place));
    hits
}

#[test]
fn awkward_shapes_snap_as_they_did() {
    let some = |shapes: Vec<EntityKind>, every: usize| shapes.into_iter().step_by(every).collect::<Vec<_>>();
    let d = awkward(&[simple(), some(polylines(), 3), some(texts(), 30)].concat(), true);
    let mut at: Vec<Vec2> = Vec::new();
    for e in d.model.iter() {
        let b = entity_bounds(&d, e, 0);
        at.extend(e.kind.grips().into_iter().chain(b.corners()).chain([b.min.mid(b.max)]));
    }
    at.retain(|p| p.is_finite());
    let every = mode::ALL.iter().fold(0, |all, (m, _)| all | m);
    let usual = mode::END | mode::CEN | mode::INT | mode::EXT;
    let mut out = Vec::new();
    // At the shapes and beside them, near and wide.
    for (i, p) in at.iter().step_by(at.len().div_ceil(60)).enumerate() {
        let aside = 0.35 * (i % 4) as f64;
        let cursor = Vec2::new(p.x + aside, p.y - aside / 3.0);
        out.push(format!("> at {cursor:?}"));
        let look = |osmode, base, deferred| Look { cursor, aperture: [0.5, 2.0, 6.0][i % 3], osmode, base, deferred };
        for osmode in mode::ALL.iter().map(|(m, _)| *m).chain([usual, usual | mode::MID | mode::PER | mode::NEA, every]) {
            let from = Some(Vec2::new(p.x - 31.0, p.y + 17.0));
            let found = [(None, false), (from, false), (from, true)].map(|(base, deferred)| {
                let look = look(osmode, base, deferred);
                (osnap(&d, &look), in_one_order(osnap_all(&d, &look), cursor))
            });
            if found.iter().all(|(best, all)| best.is_none() && all.is_empty()) {
                continue;
            }
            let best = found[1].0.as_ref().map(|h| (h.name, h.point));
            out.push(format!("  {osmode}: {best:?}, {}", sign(&format!("{found:?}"))));
        }
    }
    same_as_recorded("snaps", &out);
}
