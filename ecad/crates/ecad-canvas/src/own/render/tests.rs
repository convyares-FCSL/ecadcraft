//! What a picture of ours must do whatever CADCraft's does; the two are compared in this crate's `tests` folder.

use std::sync::Arc as Shared;

use super::*;
use crate::own::doc::{Block, Common, EntityKind, Insert, Line};
use crate::own::geom::Vec3;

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
