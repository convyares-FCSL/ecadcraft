// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

use std::sync::Arc as Shared;

use super::*;
use crate::own::geom::{self, Bounds2, Mat3, PolyVertex, Vec2, Vec3};

fn plain_insert(block: &str) -> EntityKind {
    EntityKind::Insert(Insert { block: block.into(), insert: Vec3::ZERO, scale: Vec3::new(1.0, 1.0, 1.0), rotation: 0.0 })
}

fn text(value: &str) -> Text {
    Text {
        insert: Vec3::ZERO,
        align_pt: None,
        height: 1.0,
        value: value.into(),
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: "Standard".into(),
        halign: HAlign::Left,
        valign: VAlign::Baseline,
        backwards: false,
        upside_down: false,
    }
}

fn line(a: (f64, f64), b: (f64, f64)) -> EntityKind {
    EntityKind::Line(Line { a: Vec3::new(a.0, a.1, 0.0), b: Vec3::new(b.0, b.1, 0.0) })
}

#[test]
fn add_and_extents() {
    let mut d = Drawing::new_metric();
    d.add(Common::default(), line((0.0, 0.0), (10.0, 5.0)));
    d.add(Common::default(), EntityKind::Circle(Circle { center: Vec3::new(20.0, 0.0, 0.0), radius: 2.0, fill: None }));
    let b = d.extents();
    assert_eq!(b.min, Vec2::new(0.0, -2.0));
    assert_eq!(b.max, Vec2::new(22.0, 5.0));
}

#[test]
fn frozen_layers_are_left_out_of_extents_and_layers_turned_off_are_not() {
    let mut d = Drawing::new_metric();
    let c = Common { layer: "Hidden".into(), ..Default::default() };
    d.add(c, line((100.0, 100.0), (200.0, 200.0)));
    d.add(Common::default(), line((0.0, 0.0), (1.0, 1.0)));
    d.layer_mut("Hidden").unwrap().on = false;
    assert_eq!(d.extents().max, Vec2::new(200.0, 200.0));
    d.layer_mut("Hidden").unwrap().frozen = true;
    assert_eq!(d.extents().max, Vec2::new(1.0, 1.0));
}

#[test]
fn transform_arc_mirror_keeps_shape() {
    let mut k = EntityKind::Arc(Arc { center: Vec3::ZERO, radius: 1.0, start: 0.0, end: std::f64::consts::FRAC_PI_2 });
    k.transform(&Mat3::mirror(Vec2::ZERO, Vec2::Y));
    if let EntityKind::Arc(a) = k {
        let g = geom::Arc::new(a.center.xy(), a.radius, a.start, a.end);
        assert!(g.mid_point().near(Vec2::from_angle(3.0 * std::f64::consts::FRAC_PI_4), 1e-9));
    } else {
        panic!()
    }
}

fn wide_pline(verts: &[(f64, f64, f64, f64, f64)], closed: bool, const_width: f64) -> Bounds2 {
    // (x, y, start width, end width, bulge) per vertex.
    let mut d = Drawing::new_metric();
    let vertices = verts.iter().map(|&(x, y, s, e, b)| PolyVertex { p: Vec2::new(x, y), bulge: b, start_width: s, end_width: e }).collect();
    let kind = EntityKind::LwPolyline(LwPolyline { vertices, closed, const_width, fill: None });
    d.add(Common::default(), kind);
    d.extents()
}

fn near_bounds(b: Bounds2, min: (f64, f64), max: (f64, f64)) -> bool {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    close(b.min.x, min.0) && close(b.min.y, min.1) && close(b.max.x, max.0) && close(b.max.y, max.1)
}

/// A polyline's extents enclose its drawn band, whether the width is constant or per segment.
#[test]
fn wide_polyline_extents_follow_the_band() {
    // Constant width, the same band from per-segment widths, a taper,
    // two segments of different widths, and a width on the open end vertex (which draws nothing).
    let b = wide_pline(&[(0.0, 0.0, 0.0, 0.0, 0.0), (10.0, 0.0, 0.0, 0.0, 0.0)], false, 2.0);
    assert!(near_bounds(b, (0.0, -1.0), (10.0, 1.0)), "{b:?}");
    let b = wide_pline(&[(0.0, 0.0, 2.0, 2.0, 0.0), (10.0, 0.0, 2.0, 2.0, 0.0)], false, 0.0);
    assert!(near_bounds(b, (0.0, -1.0), (10.0, 1.0)), "{b:?}");
    let b = wide_pline(&[(0.0, 0.0, 0.0, 4.0, 0.0), (10.0, 0.0, 4.0, 0.0, 0.0)], false, 0.0);
    assert!(near_bounds(b, (0.0, -2.0), (10.0, 2.0)), "{b:?}");
    let b = wide_pline(&[(0.0, 0.0, 2.0, 2.0, 0.0), (10.0, 0.0, 6.0, 6.0, 0.0), (20.0, 0.0, 0.0, 0.0, 0.0)], false, 0.0);
    assert!(near_bounds(b, (0.0, -3.0), (20.0, 3.0)), "{b:?}");
    let b = wide_pline(&[(0.0, 0.0, 0.0, 0.0, 0.0), (10.0, 0.0, 6.0, 6.0, 0.0)], false, 0.0);
    assert!(near_bounds(b, (0.0, 0.0), (10.0, 0.0)), "{b:?}");
    // A diagonal band: its exact corners, not the centre line padded by the half-width.
    let h = std::f64::consts::FRAC_1_SQRT_2;
    let b = wide_pline(&[(0.0, 0.0, 0.0, 0.0, 0.0), (10.0, 10.0, 0.0, 0.0, 0.0)], false, 2.0);
    assert!(near_bounds(b, (-h, -h), (10.0 + h, 10.0 + h)), "{b:?}");
    // A closed polyline's closing segment counts (here the only wide one).
    let sq = [(0.0, 0.0, 0.0, 0.0, 0.0), (10.0, 0.0, 0.0, 0.0, 0.0), (10.0, 10.0, 0.0, 0.0, 0.0), (0.0, 10.0, 2.0, 2.0, 0.0)];
    assert!(near_bounds(wide_pline(&sq, true, 0.0), (-1.0, 0.0), (10.0, 10.0)));
    assert!(near_bounds(wide_pline(&sq, false, 0.0), (0.0, 0.0), (10.0, 10.0)), "open: the end vertex starts no segment");
    // Non-finite or negative widths count as zero.
    let b = wide_pline(&[(0.0, 0.0, f64::NAN, f64::INFINITY, 0.0), (10.0, 0.0, 0.0, 0.0, 0.0)], false, 0.0);
    assert!(near_bounds(b, (0.0, 0.0), (10.0, 0.0)), "{b:?}");
    let b = wide_pline(&[(0.0, 0.0, -4.0, -4.0, 0.0), (10.0, 0.0, 0.0, 0.0, 0.0)], false, 0.0);
    assert!(near_bounds(b, (0.0, 0.0), (10.0, 0.0)), "{b:?}");
}

/// A wide arc segment reaches its outer edge (radius plus half the width), never less, and only
/// by the sampling tolerance more.
#[test]
fn wide_arc_segment_extents_reach_the_outer_edge() {
    // A half circle below the axis (bulge 1, counter-clockwise from (0,0) to (10,0)), radius 5.
    let exact_min = (-1.0, -6.0);
    let exact_max = (11.0, 0.0);
    for b in [
        wide_pline(&[(0.0, 0.0, 0.0, 0.0, 1.0), (10.0, 0.0, 0.0, 0.0, 0.0)], false, 2.0),
        wide_pline(&[(0.0, 0.0, 2.0, 2.0, 1.0), (10.0, 0.0, 0.0, 0.0, 0.0)], false, 0.0),
    ] {
        assert!(b.min.x <= exact_min.0 && b.min.y <= exact_min.1 && b.max.x >= exact_max.0 && b.max.y >= exact_max.1, "never smaller: {b:?}");
        assert!(
            b.min.x > exact_min.0 - 1e-3 && b.min.y > exact_min.1 - 1e-3 && b.max.x < exact_max.0 + 1e-3 && b.max.y < exact_max.1 + 1e-3,
            "tight: {b:?}"
        );
    }
    // A taper along the arc (0 to 4 wide): compared with a brute-force sampling of both band
    // edges, since the extremes of a tapering curve lie between the obvious points.
    let b = wide_pline(&[(0.0, 0.0, 0.0, 4.0, 1.0), (10.0, 0.0, 0.0, 0.0, 0.0)], false, 0.0);
    let mut exact = Bounds2::EMPTY;
    for k in 0..=100_000 {
        let t = f64::from(k) / 100_000.0;
        // Counter-clockwise from angle pi (the start, (0,0)) to 2 pi (the end, (10,0)).
        let a = std::f64::consts::PI * (1.0 + t);
        let dir = Vec2::new(a.cos(), a.sin());
        let h = 2.0 * t;
        exact.add(Vec2::new(5.0, 0.0) + dir * (5.0 + h));
        exact.add(Vec2::new(5.0, 0.0) + dir * (5.0 - h));
    }
    for (got, want, outward) in [(b.min.x, exact.min.x, -1.0), (b.min.y, exact.min.y, -1.0), (b.max.x, exact.max.x, 1.0), (b.max.y, exact.max.y, 1.0)]
    {
        let over = (got - want) * outward;
        assert!(over > -1e-6 && over < 1e-3, "got {b:?}, exact {exact:?}");
    }
}

fn extents_pair(d: &Drawing) -> (Vec2, Vec2) {
    let b = d.extents();
    (b.min, b.max)
}

/// #706: block A reaches B once through a chain of 14 blocks (B at depth 15, its line's block E at
/// 16, past the limit) and once directly (B at depth 1). `children` picks which of the two A holds.
fn deep_and_shallow(children: &[&str]) -> Drawing {
    let mut d = Drawing::new_metric();
    let mut add = |name: &str, kids: Vec<EntityKind>| {
        let mut blk = Block::new(name);
        for (i, k) in kids.into_iter().enumerate() {
            blk.entities.push(Entity::new(Handle(i as u64 + 1), k));
        }
        d.blocks.insert(name.into(), std::sync::Arc::new(blk));
    };
    add("E", vec![line((1000.0, 1000.0), (2000.0, 1000.0))]);
    add("B", vec![plain_insert("E")]);
    for i in 1..=14 {
        let next = if i == 14 { "B".to_string() } else { format!("C{}", i + 1) };
        add(&format!("C{i}"), vec![plain_insert(&next)]);
    }
    add("A", children.iter().map(|c| plain_insert(c)).collect());
    d.add(Common::default(), plain_insert("A"));
    d
}

#[test]
fn deep_block_visit_does_not_hide_a_shallow_reference() {
    let line = (Vec2::new(1000.0, 1000.0), Vec2::new(2000.0, 1000.0));
    // Control: past the limit, the deep path alone contributes nothing.
    assert!(deep_and_shallow(&["C1"]).extents().is_empty());
    assert_eq!(extents_pair(&deep_and_shallow(&["B"])), line);
    assert_eq!(extents_pair(&deep_and_shallow(&["B", "C1"])), line);
    assert_eq!(extents_pair(&deep_and_shallow(&["C1", "B"])), line);
}

#[test]
fn aligned_and_fit_text_extents_span_their_two_points() {
    // Drawn from the first point to the second whatever rotation is stored: Fit at its own height,
    // Aligned at the height that keeps its proportions.
    let ext = |halign: HAlign, second: Option<Vec3>| {
        let mut t = text("T");
        t.value = "AB".into();
        (t.halign, t.align_pt) = (halign, second);
        let mut d = Drawing::new_metric();
        d.add(Common::default(), EntityKind::Text(t));
        extents_pair(&d)
    };
    let left = ext(HAlign::Left, None);
    // Along x to a far second point: both reach it; only Aligned grows taller.
    let far = Some(Vec3::new(20.0, 0.0, 0.0));
    let (fit, aligned) = (ext(HAlign::Fit, far), ext(HAlign::Aligned, far));
    assert!((fit.1.x - 20.0).abs() < 1e-9 && (aligned.1.x - 20.0).abs() < 1e-9, "{fit:?} {aligned:?}");
    assert!(fit.1.x > left.1.x + 10.0, "wider than the same text left-justified");
    assert_eq!(fit.1.y, left.1.y, "Fit keeps its height");
    assert!(aligned.1.y > left.1.y * 5.0, "Aligned scales its height with its width");
    // Straight up: the line turns to run to the second point.
    let up = ext(HAlign::Fit, Some(Vec3::new(0.0, 20.0, 0.0)));
    assert!((up.1.y - 20.0).abs() < 1e-9 && up.1.x < 1.0 && up.0.x < -0.5, "{up:?}");
    // No second point, or one on the first: placed like left-justified text.
    assert_eq!(ext(HAlign::Fit, None), left);
    assert_eq!(ext(HAlign::Aligned, Some(Vec3::ZERO)), left);
}

#[test]
fn aligned_text_extents_keep_the_proportions_of_a_narrow_width_factor() {
    // The fonts shape with the width factor as stored, so a text ten times narrower fitted over
    // the same span is drawn ten times taller: its extents grow with it.
    let top = |width_factor: f64| {
        let mut t = text("T");
        t.value = "AB".into();
        (t.halign, t.align_pt, t.width_factor) = (HAlign::Aligned, Some(Vec3::new(20.0, 0.0, 0.0)), width_factor);
        let mut d = Drawing::new_metric();
        d.add(Common::default(), EntityKind::Text(t));
        extents_pair(&d).1.y
    };
    assert!(top(0.001) > top(0.01) * 5.0, "{} {}", top(0.001), top(0.01));
}

#[test]
fn aligned_and_fit_text_extents_follow_how_unusable_sizes_are_drawn() {
    let ext = |halign: HAlign, height: f64, width_factor: f64| {
        let mut t = text("T");
        t.value = "AB".into();
        (t.halign, t.align_pt, t.height, t.width_factor) = (halign, Some(Vec3::new(1000.0, 0.0, 0.0)), height, width_factor);
        let mut d = Drawing::new_metric();
        d.add(Common::default(), EntityKind::Text(t));
        extents_pair(&d)
    };
    // A height of 0 is drawn as a height of 1: Aligned text still spans its points and has room.
    let flat = ext(HAlign::Aligned, 0.0, 1.0);
    assert!((flat.1.x - 1000.0).abs() < 1e-9 && flat.1.y > flat.0.y, "{flat:?}");
    assert_eq!(flat, ext(HAlign::Aligned, 1.0, 1.0));
    // Fit text with a width factor of 0 is not stretched to the second point.
    assert!(ext(HAlign::Fit, 1.0, 0.0).1.x < 100.0);
    assert!((ext(HAlign::Fit, 1.0, 1.0).1.x - 1000.0).abs() < 1e-9);
}

/// A missing block, an empty one and one that places itself take no room, and none of them hangs.
#[test]
fn blocks_with_nothing_to_draw_take_no_room() {
    let mut d = Drawing::new_metric();
    d.add(Common::default(), line((0.0, 0.0), (1.0, 1.0)));
    let before = d.extents();
    let mut own = Block::new("Self");
    own.entities.push(Entity::new(Handle(1), plain_insert("Self")));
    d.blocks.insert("Self".into(), Shared::new(own));
    d.blocks.insert("Empty".into(), Shared::new(Block::new("Empty")));
    for name in ["Self", "Empty", "Missing"] {
        d.add(Common::default(), plain_insert(name));
    }
    assert_eq!(d.extents(), before);
}

/// A damaged file may name the last handle there is: new shapes still get handles of their own.
#[test]
fn handles_stay_unique_when_the_numbers_run_out() {
    let mut d = Drawing::new_metric();
    d.model.push(Entity::new(Handle(u64::MAX), line((0.0, 0.0), (1.0, 0.0))));
    d.bump_handseed(Handle(u64::MAX));
    let (a, b) = (d.add(Common::default(), line((0.0, 0.0), (2.0, 0.0))), d.add(Common::default(), line((0.0, 0.0), (3.0, 0.0))));
    assert_ne!(a, b);
    assert_eq!(d.model.len(), 3, "no shape took another's place");
}

/// An undo step keeps a copy: changing the drawing leaves the copy as it was.
#[test]
fn a_copy_does_not_follow_later_changes() {
    let mut d = Drawing::new_metric();
    let h = d.add(Common::default(), line((0.0, 0.0), (1.0, 0.0)));
    let copy = d.clone();
    d.modify_entity(h, |e| e.common.layer = "Later".into()).unwrap();
    d.remove_entity(h);
    assert_eq!(copy.entity(h).map(|e| e.common.layer.as_str()), Some("0"));
    assert_eq!(d.modify_entity(h, |_| ()), Err(DocError::NoEntity(h)));
}

/// Names are found without case, and an exact match wins over another case.
#[test]
fn tables_are_looked_up_without_case() {
    let mut d = Drawing::new_metric();
    assert!(d.ensure_layer("Wires"));
    assert!(!d.ensure_layer("WIRES"), "the same layer");
    for name in ["PUMP", "pump"] {
        d.blocks.insert(name.into(), Shared::new(Block::new(name)));
    }
    assert_eq!(d.block("pump").map(|b| b.name.as_str()), Some("pump"));
    assert!(d.block("Pump").is_some());
}
