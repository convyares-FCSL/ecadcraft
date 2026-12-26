//! Blank areas with holes, and without their line: what shows, what a click takes and what a grip does.

use std::sync::Arc;

use ecad_canvas::doc::color::{Color, Rgb};
use ecad_canvas::doc::{Block, Common, Corner, Drawing, EntityKind, Handle, Insert, LwPolyline, Outline, Wipeout, entity_bounds};
use ecad_canvas::geom::{Bounds2, Circle, Mat3, PolyVertex, Vec2, Vec3};
use ecad_canvas::grips::stretch_grip;
use ecad_canvas::pick::{pick, select_window};
use ecad_canvas::render::{Kind, Options, build, raster};

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn path(corners: &[(f64, f64, f64)]) -> Outline {
    Outline::Path(corners.iter().map(|(x, y, bulge)| Corner { p: v(*x, *y), bulge: *bulge }).collect())
}

/// 40 by 30 with a half round right side, a round hole on the left and a slot with round ends beside it.
fn plate(line: bool) -> Wipeout {
    Wipeout {
        boundary: path(&[(0.0, 0.0, 0.0), (40.0, 0.0, 1.0), (40.0, 30.0, 0.0), (0.0, 30.0, 0.0)]),
        holes: vec![
            Outline::Circle(Circle::new(v(10.0, 15.0), 5.0)),
            path(&[(22.0, 12.0, 0.0), (32.0, 12.0, 1.0), (32.0, 18.0, 0.0), (22.0, 18.0, 1.0)]),
        ],
        line,
    }
}

/// In the area, in the round hole, in the slot, and beside it all.
const IN_AREA: [f64; 2] = [18.0, 14.0];
const IN_HOLES: [[f64; 2]; 2] = [[10.0, 14.0], [27.0, 14.0]];
const BESIDE: [f64; 2] = [-3.0, 14.0];

/// A thick red line across the whole page at the height of the points above, under what `over` adds.
fn over_a_line(over: impl FnOnce(&mut Drawing) -> Handle) -> (Drawing, Handle, Handle) {
    let mut d = Drawing::new_metric();
    let vertices = [v(-10.0, 14.0), v(70.0, 14.0)].map(PolyVertex::new).to_vec();
    let line = EntityKind::LwPolyline(LwPolyline { vertices, closed: false, const_width: 1.0, fill: None });
    let line = d.add(Common { color: Color::True(Rgb(200, 0, 0)), ..Common::default() }, line);
    let over = over(&mut d);
    (d, line, over)
}

fn loose(d: &mut Drawing) -> Handle {
    d.add(Common::default(), EntityKind::Wipeout(plate(true)))
}

fn in_a_block(d: &mut Drawing) -> Handle {
    let mut b = Block::new("plate");
    b.entities.push(ecad_canvas::doc::Entity::new(Handle(1), EntityKind::Wipeout(plate(true))));
    d.blocks.insert(b.name.clone(), Arc::new(b));
    let scale = Vec3::new(1.0, 1.0, 1.0);
    d.add(Common::default(), EntityKind::Insert(Insert { block: "plate".into(), insert: Vec3::ZERO, scale, rotation: 0.0 }))
}

#[test]
fn what_is_behind_shows_through_the_holes_and_the_area_has_the_pages_colour() {
    for place in [loose, in_a_block] {
        let (d, ..) = over_a_line(place);
        let list = build(&d, &Options::default());
        for ground in [raster::RasterOptions::DARK_BACKGROUND, Rgb(255, 255, 255)] {
            let view = raster::View { center: v(20.0, 15.0), scale: 10.0, width: 800, height: 400 };
            let image = raster::render(&list, &view, &raster::RasterOptions { background: ground, ..Default::default() }).unwrap();
            let at = |[x, y]: [f64; 2]| {
                let p = image.pixel((400.0 + (x - 20.0) * 10.0) as u32, (200.0 - (y - 15.0) * 10.0) as u32).unwrap();
                Rgb(p.red(), p.green(), p.blue())
            };
            assert_eq!(at(IN_AREA), ground);
            for p in IN_HOLES.into_iter().chain([BESIDE]) {
                assert_eq!(at(p), Rgb(200, 0, 0), "{p:?} on {ground:?}");
            }
        }
    }
}

#[test]
fn an_area_without_its_line_covers_the_same_and_draws_no_line() {
    let marks = |line: bool| {
        let mut d = Drawing::new_metric();
        d.add(Common::default(), EntityKind::Wipeout(plate(line)));
        let list = build(&d, &Options::default());
        let masks: Vec<Vec<Vec2>> = list.marks.iter().filter(|m| m.kind == Kind::Mask).map(|m| list.points(m).to_vec()).collect();
        (masks, list.marks.iter().filter(|m| m.kind == Kind::Polyline).count())
    };
    let ((with, lines), (without, none)) = (marks(true), marks(false));
    assert_eq!((lines, none), (3, 0), "one line for each outline");
    assert_eq!(with, without);
    let covered: f64 = with.iter().flat_map(|m| m.as_chunks::<3>().0).map(|[a, b, c]| (*b - *a).cross(*c - *a).abs() / 2.0).sum();
    let pi = std::f64::consts::PI;
    let area = 40.0 * 30.0 + pi * 15.0 * 15.0 / 2.0 - pi * 25.0 - (10.0 * 6.0 + pi * 9.0);
    assert!((covered - area).abs() < area * 1e-3, "{covered} of {area}");
}

#[test]
fn a_hole_is_not_part_of_the_area_for_a_click_or_a_window() {
    for place in [loose, in_a_block] {
        let (d, line, plate) = over_a_line(place);
        for [x, y] in IN_HOLES {
            assert_eq!(pick(&d, v(x, y), 0.3), Some(line), "the line behind the hole");
            let small = Bounds2::new(v(x - 0.5, y - 0.5), v(x + 0.5, y + 0.5));
            assert_eq!(select_window(&d, small, true), [line]);
        }
        // A click on the edge of the area or of a hole takes it.
        for p in [v(0.0, 25.0), v(10.0, 20.0), v(27.0, 18.0), v(55.0, 15.0)] {
            assert_eq!(pick(&d, p, 0.3), Some(plate), "{p:?}");
        }
        // Nowhere else, wherever it is cut into triangles.
        for p in (3..50).flat_map(|x| (20..29).map(move |y| v(f64::from(x), f64::from(y) + 0.5))) {
            let edge = [10.0, 15.0, 5.0, 40.0, 15.0, 15.0].as_chunks::<3>().0.iter().any(|[x, y, r]| (p.dist(v(*x, *y)) - r).abs() < 1.0);
            assert!(edge || p.y > 29.0 || pick(&d, p, 0.3).is_none(), "{p:?}");
        }
    }
}

#[test]
fn every_grip_goes_where_it_is_dragged_and_a_circle_keeps_a_size() {
    let k = EntityKind::Wipeout(plate(false));
    // Four corners, a circle's middle and quarters, and the slot's corners.
    assert_eq!(k.grips().len(), 4 + 5 + 4);
    for (i, grip) in k.grips().into_iter().enumerate() {
        let to = grip + v(0.5, 0.25);
        let dragged = stretch_grip(&k, i, to, false).unwrap();
        let EntityKind::Wipeout(w) = &dragged else { panic!("{dragged:?}") };
        let changed = w.outlines().zip(plate(false).outlines()).map(|(a, b)| a != b).collect::<Vec<_>>();
        assert_eq!(changed, [i < 4, (4..9).contains(&i), i >= 9], "grip {i} changes its own outline only");
        let there = dragged.grips().iter().any(|g| g.near(to, 1e-9)) || w.outlines().any(|o| o.points(1e-6).iter().any(|p| p.near(to, 1e-2)));
        assert!(there, "grip {i}");
    }
    assert!(stretch_grip(&k, 13, Vec2::ZERO, false).is_none());
    assert!(stretch_grip(&k, 5, k.grips()[4], false).is_none(), "a circle of no size");
}

#[test]
fn moved_turned_scaled_and_mirrored_it_keeps_its_shape() {
    let of = |w: &Wipeout| w.outlines().map(|o| o.points(1e-3)).collect::<Vec<_>>();
    for m in [
        Mat3::translate(v(5.0, 9.0)),
        Mat3::rotate_about(v(1.0, 2.0), 0.7),
        Mat3::scale_about(v(3.0, 1.0), 2.0),
        Mat3::mirror(v(0.0, 5.0), v(9.0, 7.0)),
    ] {
        let mut k = EntityKind::Wipeout(plate(false));
        k.transform(&m);
        let EntityKind::Wipeout(w) = &k else { panic!("{k:?}") };
        assert!(!w.line);
        for (is, was) in of(w).iter().zip(of(&plate(false))) {
            let far = was
                .iter()
                .map(|p| m.apply(*p))
                .map(|p| is.windows(2).map(|s| ecad_canvas::geom::Line::new(s[0], s[1]).dist(p)).fold(f64::MAX, f64::min));
            assert!(far.fold(0.0, f64::max) < 0.01, "{m:?}");
        }
    }
}

#[test]
fn it_takes_the_room_of_its_round_side_too() {
    let mut d = Drawing::new_metric();
    let h = d.add(Common::default(), EntityKind::Wipeout(plate(false)));
    let b = entity_bounds(&d, d.entity(h).unwrap(), 0);
    assert!(b.min.near(Vec2::ZERO, 1e-9) && b.max.near(v(55.0, 30.0), 1e-9), "{b:?}");
}

#[test]
fn it_reads_back_as_it_was_written_out_and_a_plain_one_is_just_its_points() {
    for w in [plate(true), plate(false), Wipeout::new(vec![Vec2::ZERO, v(2.0, 0.0), v(2.0, 1.0)])] {
        let written = serde_json::to_value(&w).unwrap();
        assert_eq!(serde_json::from_value::<Wipeout>(written).unwrap(), w);
    }
    let plain = serde_json::to_value(Wipeout::new(vec![Vec2::ZERO, v(2.0, 0.0)])).unwrap();
    assert_eq!(plain, serde_json::json!({"boundary": [Vec2::ZERO, v(2.0, 0.0)]}));
}
