//! What a picture must do; what awkward shapes look like is recorded in this crate's `tests` folder.

use std::sync::Arc as Shared;

use super::*;
use crate::own::doc::color::Color;
use crate::own::doc::{Block, Common, EntityKind, Fill, FillPattern, Insert, Line, LwPolyline};
use crate::own::geom::{PolyVertex, Vec3};

/// Blocks placed twice in each other, `deep` deep, with a line in the innermost.
fn nested(deep: usize) -> Drawing {
    let mut d = Drawing::new_metric();
    let line = EntityKind::Line(Line { a: Vec3::default(), b: Vec3::new(1.0, 0.0, 0.0) });
    let placed =
        |i: usize| EntityKind::Insert(Insert { block: format!("b{i}"), insert: Vec3::default(), scale: Vec3::new(1.0, 1.0, 1.0), rotation: 0.0 });
    for i in 0..deep {
        let mut b = Block::new(&format!("b{i}"));
        let inside = if i == 0 { line.clone() } else { placed(i - 1) };
        b.entities.push(Entity::new(Handle(1), inside.clone()));
        b.entities.push(Entity::new(Handle(2), inside));
        d.blocks.insert(b.name.clone(), Shared::new(b));
    }
    d.add(Common::default(), placed(deep - 1));
    d
}

#[test]
fn blocks_in_blocks_end_however_deep_they_are_and_one_in_itself_too() {
    assert_eq!(build(&nested(4), &Options::default()).marks.len(), 16);
    let mut d = nested(3);
    let itself = d.blocks.get("b2").cloned().unwrap();
    d.blocks.insert("b0".into(), itself);
    let list = build(&d, &Options::default());
    assert!(list.marks.is_empty());
}

#[test]
fn a_shape_that_is_not_a_number_does_not_stop_the_picture() {
    let mut d = Drawing::new_metric();
    for x in [f64::NAN, f64::INFINITY, 1e300, 1.0] {
        d.add(Common::default(), EntityKind::Line(Line { a: Vec3::new(x, 0.0, 0.0), b: Vec3::new(0.0, x, 0.0) }));
    }
    let list = build(&d, &Options::default());
    let view = raster::View { center: Vec2::ZERO, scale: 10.0, width: 40, height: 40 };
    let image = raster::render(&list, &view, &raster::RasterOptions::default()).unwrap();
    let ground = image.pixels().first().copied();
    assert!(image.pixels().iter().any(|p| Some(*p) != ground), "the good line is drawn");
}

/// A drawing of a line and then a square over it, filled with `pattern` in grey.
fn filled(pattern: FillPattern) -> Drawing {
    let mut d = Drawing::new_metric();
    d.add(Common::default(), EntityKind::Line(Line { a: Vec3::default(), b: Vec3::new(10.0, 10.0, 0.0) }));
    let vertices = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)].map(|(x, y)| PolyVertex::new(Vec2::new(x, y))).to_vec();
    let fill = Some(Fill { pattern, color: Color::True(Rgb(200, 200, 200)), in_place: false });
    d.add(Common::default(), EntityKind::LwPolyline(LwPolyline { vertices, closed: true, const_width: 0.0, fill }));
    d
}

#[test]
fn a_fill_lies_under_what_was_drawn_before_its_shape() {
    for pattern in [FillPattern::Solid, FillPattern::Lines { spacing: 1.0 }, FillPattern::Dots { spacing: 1.0 }] {
        let d = filled(pattern);
        let [line, square] = d.model.iter().map(|e| e.handle).collect::<Vec<_>>()[..] else { panic!("two shapes") };
        let list = build(&d, &Options::default());
        let (first, last) = (list.marks.first().unwrap(), list.marks.last().unwrap());
        assert_eq!((first.handle, first.color), (square, Rgb(200, 200, 200)), "{pattern:?}");
        assert_eq!(last.handle, square, "its outline is drawn last");
        assert!(list.marks.iter().any(|m| m.handle == line));
    }
}

#[test]
fn a_fill_in_place_covers_what_was_drawn_before_its_shape() {
    let mut d = filled(FillPattern::Solid);
    let [line, square] = d.model.iter().map(|e| e.handle).collect::<Vec<_>>()[..] else { panic!("two shapes") };
    d.modify_entity(square, |e| {
        let fill = e.kind.fill().map(|f| Fill { in_place: true, ..f });
        e.kind.set_fill(fill);
    })
    .unwrap();
    let list = build(&d, &Options::default());
    let kinds: Vec<_> = list.marks.iter().map(|m| (m.handle, m.kind)).collect();
    assert_eq!(kinds.first().unwrap().0, line, "the line is under the fill: {kinds:?}");
    let at = kinds.iter().position(|k| *k == (square, Kind::Tris)).unwrap();
    assert!(kinds[at..].iter().all(|k| k.0 == square) && at + 1 < kinds.len(), "the outline is over its own fill: {kinds:?}");
    assert_eq!(kinds.iter().filter(|k| **k == (square, Kind::Tris)).count(), 1, "filled once");
}

#[test]
fn a_solid_fill_printed_black_keeps_its_grey_and_a_coloured_one_becomes_grey() {
    let fill_of = |d: &Drawing| build(d, &Options { mono: true, printing: true, ..Options::default() }).marks.first().unwrap().color;
    let mut d = filled(FillPattern::Solid);
    let Rgb(r, g, b) = fill_of(&d);
    assert!(r == g && g == b && r > 150);
    let square = d.model.iter().last().unwrap().handle;
    d.modify_entity(square, |e| {
        e.kind.set_fill(Some(Fill { pattern: FillPattern::Solid, color: Color::Index(3), in_place: false }));
    })
    .unwrap();
    let Rgb(r, g, b) = fill_of(&d);
    assert!(r == g && g == b && r > 0);
}

#[test]
fn a_fill_in_a_placed_block_is_drawn_and_an_open_polyline_has_none() {
    let mut d = filled(FillPattern::Solid);
    let mut b = Block::new("filled");
    d.model.iter().for_each(|e| b.entities.push(Entity::clone(e)));
    let mut d2 = Drawing::new_metric();
    d2.blocks.insert(b.name.clone(), Shared::new(b));
    d2.add(
        Common::default(),
        EntityKind::Insert(Insert { block: "filled".into(), insert: Vec3::default(), scale: Vec3::new(1.0, 1.0, 1.0), rotation: 0.0 }),
    );
    assert_eq!(build(&d2, &Options::default()).marks.first().unwrap().kind, Kind::Tris);
    let square = d.model.iter().last().unwrap().handle;
    d.modify_entity(square, |e| {
        if let EntityKind::LwPolyline(p) = &mut e.kind {
            p.closed = false;
        }
    })
    .unwrap();
    assert!(build(&d, &Options::default()).marks.iter().all(|m| m.kind == Kind::Polyline));
}
