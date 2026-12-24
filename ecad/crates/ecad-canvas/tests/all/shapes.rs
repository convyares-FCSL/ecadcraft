//! Awkward shapes read into our drawing and compared with CADCraft's, to the last bit: their pieces, grips and boxes,
//! and what moving, turning, scaling and mirroring make of them. The demo's pages go the same way in `ecad-app`.

use std::sync::Arc as Shared;

use ecad_canvas::cadcraft::doc::{
    Arc, Block, Circle, Common, Drawing, Entity, EntityKind, HAlign, Handle, Insert, Line, LwPolyline, Point, Solid, Space, Text, VAlign, Wipeout,
};
use ecad_canvas::cadcraft::geom::{PolyVertex, Vec2, Vec3};
use ecad_canvas::own::compare::{differences, grip_differences, snap_differences};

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
            out.push(EntityKind::LwPolyline(LwPolyline { vertices: vertices.collect(), closed, const_width, elevation: 0.0, plinegen: false }));
        }
    }
    out.push(EntityKind::LwPolyline(LwPolyline { vertices: Vec::new(), closed: true, const_width: 0.0, elevation: 0.0, plinegen: false }));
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
        EntityKind::Circle(Circle { center: v(3.0, 3.0), radius: 4.0 }),
        EntityKind::Circle(Circle { center: v(3.0, 3.0), radius: 0.0 }),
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
        d.add(&Space::Model, common.clone(), kind.clone()).unwrap();
        inner.entities.push(Entity { handle: Handle(i as u64 + 1), common, kind: kind.clone() });
    }
    let placed = |block: &str, scale: Vec3, rotation: f64| {
        EntityKind::Insert(Insert {
            block: block.into(),
            insert: v(30.0, -20.0),
            scale,
            rotation,
            attribs: Vec::new(),
            cols: 1,
            rows: 1,
            col_spacing: 0.0,
            row_spacing: 0.0,
            clip: None,
        })
    };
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
            d.add(&Space::Model, on("0"), placed(block, scale, rotation)).unwrap();
        }
    }
    d
}

fn every_shape() -> Vec<EntityKind> {
    [simple(), polylines(), texts()].concat()
}

fn none(found: &[String]) {
    assert!(found.is_empty(), "{} differences:\n{}", found.len(), found.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn awkward_shapes_are_the_same_in_both_canvases() {
    none(&differences(&awkward(&every_shape(), true)));
}

#[test]
fn awkward_shapes_have_the_same_grips_in_both_canvases() {
    none(&grip_differences(&awkward(&every_shape(), true)));
}

/// Without unevenly placed blocks: there ours follows a circle as short lines, and CADCraft as an ellipse. And with
/// fewer shapes: both look for crossings among the first 200 pieces only, and CADCraft counts a text's point as one.
#[test]
fn awkward_shapes_snap_the_same_in_both_canvases() {
    let some = |shapes: Vec<EntityKind>, every: usize| shapes.into_iter().step_by(every).collect::<Vec<_>>();
    none(&snap_differences(&awkward(&[simple(), some(polylines(), 3), some(texts(), 30)].concat(), false), 150));
}

/// The first look is from the line's end, exactly as far from the middle of the box as from the middle of its upper side.
#[test]
fn a_midpoint_goes_before_the_middle_of_its_shape_when_as_near() {
    let corner = |(x, y)| PolyVertex { p: Vec2::new(x, y), ..PolyVertex::default() };
    let vertices = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (0.0, 1.0)].map(corner).to_vec();
    let square = LwPolyline { vertices, closed: true, const_width: 0.0, elevation: 0.0, plinegen: false };
    let mut d = Drawing::new_metric();
    for kind in [EntityKind::Line(Line { a: v(1.25, 0.75), b: v(9.0, 9.0) }), EntityKind::LwPolyline(square)] {
        d.add(&Space::Model, Common::default(), kind).unwrap();
    }
    none(&snap_differences(&d, 100));
}

/// The comparison itself: a shape our canvas has no kind for is told, not passed over.
#[test]
fn what_ours_has_no_place_for_is_told() {
    let mut d = Drawing::new_metric();
    let common = Common { thickness: 2.0, ..Common::default() };
    d.add(&Space::Model, common, EntityKind::Circle(Circle { center: v(0.0, 0.0), radius: 1.0 })).unwrap();
    d.add(
        &Space::Model,
        Common::default(),
        EntityKind::Polyline3d(ecad_canvas::cadcraft::doc::Polyline3d { points: vec![v(0.0, 0.0), v(1.0, 1.0)], closed: false }),
    )
    .unwrap();
    let found = differences(&d);
    assert!(found.iter().any(|l| l.contains("thickness")) && found.iter().any(|l| l.contains("3D Polyline")), "{found:?}");
}
