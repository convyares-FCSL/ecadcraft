use super::*;
use crate::export::dxf_file::write;
use crate::import::dxf_file::read;
use craft_dxf::Version;
use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{Block, Handle, Insert};
use ecad_canvas::geom::{Vec3, point_in_polygon};

const VERSIONS: [Version; 6] = [Version::R2000, Version::R2004, Version::R2007, Version::R2010, Version::R2013, Version::R2018];

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn square(side: f64) -> Vec<Vec2> {
    vec![v(0.0, 0.0), v(side, 0.0), v(side, side), v(0.0, side)]
}

/// Round on the right, with two round holes, one behind the other, and a slot above them.
fn plate(line: bool) -> Wipeout {
    let path = |corners: &[(f64, f64, f64)]| Outline::Path(corners.iter().map(|(x, y, bulge)| Corner { p: v(*x, *y), bulge: *bulge }).collect());
    let circle = |x: f64, r: f64| Outline::Circle(Circle::new(v(x, 10.0), r));
    Wipeout {
        boundary: path(&[(0.0, 0.0, 0.0), (40.0, 0.0, 1.0), (40.0, 30.0, 0.0), (0.0, 30.0, 0.0)]),
        holes: vec![circle(8.0, 4.0), circle(25.0, 6.0), path(&[(10.0, 20.0, 0.0), (30.0, 20.0, 1.0), (30.0, 26.0, 0.0), (10.0, 26.0, 1.0)])],
        line,
    }
}

fn kinds(d: &Drawing) -> Vec<EntityKind> {
    d.model.iter().map(|e| e.kind.clone()).collect()
}

fn drawing(areas: impl IntoIterator<Item = Wipeout>) -> Drawing {
    let mut d = Drawing::new_metric();
    d.add(Common::default(), EntityKind::Line(ecad_canvas::doc::Line { a: Vec3::ZERO, b: Vec3::new(50.0, 20.0, 0.0) }));
    for w in areas {
        d.add(Common { color: Color::Index(3), linetype: "ByBlock".into(), ..Common::default() }, EntityKind::Wipeout(w));
    }
    d
}

fn records(bytes: &[u8], kind: &str) -> usize {
    craft_dxf::parse(bytes).unwrap().iter().filter(|t| t.code == 0 && t.str_ref() == Some(kind)).count()
}

#[test]
fn plain_areas_are_wipeouts_that_draw_their_own_lines_and_nothing_more() {
    let d = drawing([Wipeout::new(square(10.0)), Wipeout::new(square(5.0))]);
    let bytes = write(&d, &Default::default(), Version::R2018).unwrap();
    assert_eq!((records(&bytes, "WIPEOUT"), records(&bytes, "WIPEOUTVARIABLES"), records(&bytes, "LWPOLYLINE")), (2, 0, 0));
    assert!(!String::from_utf8_lossy(&bytes).contains(OURS));
    assert_eq!(kinds(&read(&bytes).unwrap()), kinds(&d));
}

#[test]
fn holes_arcs_and_areas_without_their_line_come_back_as_they_went() {
    let mut d = drawing([plate(true), plate(false), Wipeout::new(square(10.0)), Wipeout { line: false, ..Wipeout::new(square(5.0)) }]);
    let mut b = Block::new("plate");
    b.entities.push(Entity::new(Handle(1), EntityKind::Wipeout(plate(true))));
    d.blocks.insert(b.name.clone(), std::sync::Arc::new(b));
    let placed = Insert { block: "plate".into(), insert: Vec3::new(80.0, 0.0, 0.0), scale: Vec3::new(1.0, 1.0, 1.0), rotation: 0.3 };
    d.add(Common::default(), EntityKind::Insert(placed));
    for version in VERSIONS {
        let bytes = write(&d, &Default::default(), version).unwrap();
        assert_eq!((records(&bytes, "WIPEOUT"), records(&bytes, "WIPEOUTVARIABLES")), (5, 1));
        // Four outlines of the lined plate, on the page and in the block, and the square.
        assert_eq!(records(&bytes, "CIRCLE") + records(&bytes, "LWPOLYLINE"), 4 + 4 + 1);
        let back = read(&bytes).unwrap();
        for (is, was) in kinds(&back).iter().zip(kinds(&d)) {
            if matches!(was, EntityKind::Wipeout(_)) {
                assert_eq!(*is, was, "{version:?}");
            }
        }
        assert_eq!(back.model.iter().count(), d.model.iter().count());
        assert_eq!(back.block("plate").unwrap().entities.iter().map(|e| e.kind.clone()).collect::<Vec<_>>(), [EntityKind::Wipeout(plate(true))]);
        assert_eq!(kinds(&read(&write(&back, &Default::default(), version).unwrap()).unwrap()), kinds(&back), "and again");
    }
}

#[test]
fn every_handle_and_name_of_the_file_is_there_once() {
    let bytes = write(&drawing([plate(true)]), &Default::default(), Version::R2018).unwrap();
    let tags = craft_dxf::parse(&bytes).unwrap();
    let mut handles: Vec<u64> = tags.iter().filter(|t| t.code == 5).filter_map(|t| parse_handle(&t.str())).collect();
    // The header's seed comes first and is above them all.
    let seed = handles.remove(0);
    handles.sort_unstable();
    assert!(handles.windows(2).all(|w| w[0] < w[1]) && handles.last().is_some_and(|h| *h < seed));
    let names: Vec<String> = Document::read(&tags).app_ids().into_iter().map(|a| a.name).collect();
    assert_eq!(names, ["ACAD", OURS]);
}

/// The wipeout itself, for a program that knows nothing of our data.
#[test]
fn a_hole_is_cut_out_of_the_one_outline_a_wipeout_has() {
    let w = plate(false);
    let outline = clip_of(&wipeout(&w));
    for x in 1..55 {
        for y in 1..30 {
            let p = v(f64::from(x) + 0.37, f64::from(y) + 0.41);
            let inside = |o: &Outline| point_in_polygon(&o.points(1e-3), p);
            assert_eq!(point_in_polygon(&outline, p), inside(&w.boundary) && !w.holes.iter().any(inside), "{p:?}");
        }
    }
    // Out and back along each cut: what it encloses going round is the area.
    let of = |o: &Outline| twice_area(&o.points(TOLERANCE)).abs();
    let area = of(&w.boundary) - w.holes.iter().map(of).sum::<f64>();
    assert!((twice_area(&outline).abs() - area).abs() < 1e-6);
}

#[test]
fn an_area_changed_by_another_program_or_too_long_to_carry_still_looks_the_same() {
    // Moved: a wipeout's own numbers change, our data does not.
    let mut tags = craft_dxf::parse(&write(&drawing([plate(true)]), &Default::default(), Version::R2018).unwrap()).unwrap();
    let at = tags.iter().position(|t| t.code == 0 && t.str_ref() == Some("WIPEOUT")).unwrap();
    let x = tags.iter_mut().skip(at).find(|t| t.code == 10).unwrap();
    *x = DxfTag::f(10, x.f64() + 100.0);
    let moved = kinds(&read(craft_dxf::write_ascii_as(&tags, true).as_bytes()).unwrap());
    let [_, EntityKind::Wipeout(w), lines @ ..] = moved.as_slice() else { panic!("{moved:?}") };
    assert!(!w.line && w.holes.is_empty());
    assert_eq!(lines.len(), 4, "the lines stay where they are, as lines");
    let boundary = w.boundary.points(TOLERANCE);
    assert!(point_in_polygon(&boundary, v(115.0, 2.0)) && !point_in_polygon(&boundary, v(108.0, 10.0)));

    let round = |i: i32| Vec2::from_angle(f64::from(i) * std::f64::consts::TAU / 2000.0) * 50.0;
    let long = Wipeout { holes: vec![Outline::Circle(Circle::new(Vec2::ZERO, 9.0))], ..Wipeout::new((0..2000).map(round).collect::<Vec<_>>()) };
    let back = kinds(&read(&write(&drawing([long]), &Default::default(), Version::R2018).unwrap()).unwrap());
    let [_, EntityKind::Wipeout(w), EntityKind::LwPolyline(_), EntityKind::Circle(_)] = back.as_slice() else { panic!("{back:?}") };
    let boundary = w.boundary.points(TOLERANCE);
    assert!(!w.line && point_in_polygon(&boundary, v(20.0, 3.0)) && !point_in_polygon(&boundary, v(2.0, 3.0)));
}
