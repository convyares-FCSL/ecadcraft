//! Photos and logos on a page: drawn under everything else, found by a click where nothing lies on them, and changed by
//! their corners.

use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
use ecad_canvas::doc::color::{Color, Rgb};
use ecad_canvas::doc::{Common, Drawing, EntityKind, Handle, Line, Picture, Source};
use ecad_canvas::geom::{Bounds2, Mat3, Vec2, Vec3};
use ecad_canvas::grips::stretch_grip;
use ecad_canvas::pick::{pick, pick_all, select_window};
use ecad_canvas::render::raster::{RasterOptions, View, render};
use ecad_canvas::render::{Options, build};

/// Left half red, right half see-through.
fn half_red() -> Source {
    let row: Vec<u8> = (0..40).flat_map(|x| if x < 20 { [220, 0, 0, 255] } else { [0, 0, 0, 0] }).collect();
    let image = Image::from_u8(40, 20, ChannelLayout::Rgba, row.repeat(20)).expect("pixels");
    let bytes = encode(&image, Format::Png, &EncodeOptions::default()).expect("a PNG");
    Source { key: [3; 32], px: [40, 20], bytes: Some(bytes.into()) }
}

fn picture(source: Source) -> Picture {
    Picture { center: Vec2::new(50.0, 25.0), size: Vec2::new(40.0, 20.0), rotation: 0.0, name: "Works logo".into(), source }
}

/// A page with a green wire at y = 25, drawn before the picture that lies on the same place.
fn page(source: Source) -> (Drawing, Handle, Handle) {
    let mut d = Drawing::new_metric();
    let green = Common { color: Color::True(Rgb(0, 160, 0)), ..Common::default() };
    let wire = d.add(green, EntityKind::Line(Line { a: Vec3::new(0.0, 25.0, 0.0), b: Vec3::new(100.0, 25.0, 0.0) }));
    let placed = d.add(Common::default(), EntityKind::Picture(picture(source)));
    (d, wire, placed)
}

/// The colour at a page point, four pixels to the unit on white.
fn colour(d: &Drawing, at: Vec2) -> [u8; 3] {
    let view = View { center: Vec2::new(50.0, 25.0), scale: 4.0, width: 400, height: 200 };
    let list = build(d, &Options::default());
    let image = render(&list, &view, &RasterOptions { background: Rgb(255, 255, 255), ..RasterOptions::default() }).unwrap();
    let (x, y) = view.to_screen(at);
    let p = image.pixel(x as u32, y as u32).unwrap();
    [p.red(), p.green(), p.blue()]
}

#[test]
fn a_picture_lies_under_the_wire_and_what_is_see_through_stays_so() {
    let (d, ..) = page(half_red());
    let at = |x, y| colour(&d, Vec2::new(x, y));
    let [red, bare, b] = at(40.0, 30.0);
    assert!(red > 180 && bare < 40 && b < 40, "the red half shows: {red} {bare} {b}");
    assert_eq!(at(60.0, 30.0), [255; 3], "the paper shows through the other half");
    let [r, g, _] = at(40.0, 25.0);
    assert!(g > bare + 40 && r < red - 40, "the wire drawn before it is still seen: {r} {g}");
}

#[test]
fn a_turned_picture_shows_its_left_half_below() {
    let (mut d, _, placed) = page(half_red());
    d.modify_entity(placed, |e| e.kind.transform(&Mat3::rotate_about(Vec2::new(50.0, 25.0), std::f64::consts::FRAC_PI_2))).unwrap();
    assert!(colour(&d, Vec2::new(45.0, 12.0))[1] < 40, "red below");
    assert_eq!(colour(&d, Vec2::new(45.0, 38.0)), [255; 3], "see-through above");
}

#[test]
fn a_lost_picture_is_a_frame_with_its_name() {
    let (d, _, placed) = page(Source { px: [40, 20], ..Source::default() });
    let list = build(&d, &Options::default());
    let marks: Vec<_> = list.marks.iter().filter(|m| m.handle == placed).collect();
    assert!(marks.len() > "Works logo".len() / 2, "the frame and the letters of its name: {}", marks.len());
    let frame = Bounds2::from_points(list.points(marks[0]).iter().copied());
    assert_eq!((frame.min, frame.max), (Vec2::new(30.0, 15.0), Vec2::new(70.0, 35.0)));
    let letters = marks[1..].iter().flat_map(|m| list.points(m)).all(|p| frame.contains(*p));
    assert!(letters, "the name stays inside");
    let edge = colour(&d, Vec2::new(30.0, 30.0));
    assert_ne!(edge, [255; 3]);
}

#[test]
fn a_picture_whose_file_cannot_be_read_still_shows_where_it_is() {
    let (d, ..) = page(Source { key: [9; 32], px: [40, 20], bytes: Some(b"no picture".to_vec().into()) });
    assert_ne!(colour(&d, Vec2::new(30.0, 30.0)), [255; 3]);
}

#[test]
fn a_click_takes_the_wire_before_the_picture_under_it() {
    let mut d = Drawing::new_metric();
    let placed = d.add(Common::default(), EntityKind::Picture(picture(half_red())));
    let wire = d.add(Common::default(), EntityKind::Line(Line { a: Vec3::new(0.0, 25.0, 0.0), b: Vec3::new(100.0, 25.0, 0.0) }));
    assert_eq!(pick(&d, Vec2::new(50.0, 25.2), 0.5), Some(wire));
    assert_eq!(pick_all(&d, Vec2::new(50.0, 25.2), 0.5), [wire, placed]);
    assert_eq!(pick(&d, Vec2::new(50.0, 30.0), 0.5), Some(placed), "anywhere inside it");
    assert_eq!(pick(&d, Vec2::new(80.0, 30.0), 0.5), None);
    assert_eq!(select_window(&d, Bounds2::new(Vec2::new(29.0, 14.0), Vec2::new(71.0, 36.0)), false), [placed]);
}

#[test]
fn a_corner_keeps_the_shape_unless_told_not_to_and_the_opposite_one_stays() {
    let p = picture(half_red());
    let turned = Picture { rotation: std::f64::consts::FRAC_PI_2, ..p.clone() };
    for p in [p, turned] {
        let kind = EntityKind::Picture(p.clone());
        for corner in 0..4 {
            let (from, fixed) = (p.corners()[corner], p.corners()[(corner + 2) % 4]);
            let to = fixed + (from - fixed) * 1.5 + Vec2::new(2.0, 1.0);
            let dragged = |free| match stretch_grip(&kind, corner + 1, to, free) {
                Some(EntityKind::Picture(p)) => p,
                other => panic!("{other:?}"),
            };
            let kept = dragged(false);
            assert!((kept.size.x / kept.size.y - 2.0).abs() < 1e-9, "{:?}", kept.size);
            assert!(kept.size.x > p.size.x);
            assert!(kept.corners()[(corner + 2) % 4].near(fixed, 1e-9));
            let free = dragged(true);
            assert!(free.corners()[corner].near(to, 1e-9), "with Shift the corner is where the pointer is");
            assert!(free.corners()[(corner + 2) % 4].near(fixed, 1e-9));
            assert!(stretch_grip(&kind, corner + 1, fixed, false).is_none(), "nothing would be left");
        }
    }
}
