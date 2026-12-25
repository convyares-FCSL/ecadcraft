//! Words typed to help give a point.

use serde_json::json;

use crate::own::doc::EntityKind;
use crate::own::geom::Vec2;
use crate::own::session::Session;

/// Where a line ends when its second point is typed as `words`.
fn point(words: &[&str]) -> Vec2 {
    let mut s = Session::empty();
    s.new_drawing();
    s.execute("line", &json!({ "points": [[0, 0], [40, 0]] })).unwrap();
    for typed in ["line", "-50,-50"].iter().chain(words).chain(&[""]) {
        s.cmdline(typed).unwrap();
    }
    match &s.doc().unwrap().model.iter().last().unwrap().kind {
        EntityKind::Line(line) => line.b.xy(),
        other => panic!("no line but {other:?}"),
    }
}

#[test]
fn a_point_is_given_from_others() {
    assert_eq!(point(&["from", "10,10", "@5,0"]), Vec2::new(15.0, 10.0));
    assert_eq!(point(&["m2p", "0,0", "10,20"]), Vec2::new(5.0, 10.0));
    assert_eq!(point(&[".x", "3,4", "5,6"]), Vec2::new(3.0, 6.0));
    assert_eq!(point(&[".y", "3,4", "5,6"]), Vec2::new(5.0, 4.0));
    assert_eq!(point(&["m2p", "from", "1,1", "@1,1", "4,4"]), Vec2::new(3.0, 3.0));
}

#[test]
fn a_snap_named_is_the_only_one() {
    assert_eq!(point(&["mid", "20.1,0"]), Vec2::new(20.0, 0.0));
    // Enter gives the word up, and a snap that finds nothing asks again.
    assert_eq!(point(&["mid", "", "7,7"]), Vec2::new(7.0, 7.0));
    assert_eq!(point(&["cen", "300,300", "non", "39.9,0"]), Vec2::new(39.9, 0.0));
}
