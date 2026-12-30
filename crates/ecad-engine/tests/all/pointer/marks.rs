//! The marks over a page: the connection points' rings, and the dots of the wires that end on them, follow the display's
//! `show_points` (View ▸ Points); the marks of loose ends stay.

use crate::common::{H, place};
use ecad_canvas::ext::MarkShape;
use ecad_engine::pointer::marks::overlay_marks;
use serde_json::json;

#[test]
fn the_rings_and_their_dots_follow_show_points_and_the_loose_ends_stay() {
    let mut h = H::new(4_242);
    place(&mut h, "coil", (100.0, 100.0));
    h.wire_pp(&[(100.0, 110.0), (100.0, 130.0)]).unwrap();
    h.run("wire", json!({"points": [[200.0, 110.0], [200.0, 130.0]]})).unwrap();
    let page = h.first_page();
    let uid = h.p(|p| p.pages[&page].uid).expect("page open");
    let rings = |h: &mut H| h.p(|p| overlay_marks(p, uid)).into_iter().filter(|m| m.shape == MarkShape::Ring).count();
    let others = |h: &mut H| {
        let all = h.p(|p| overlay_marks(p, uid));
        let of = |shape| all.iter().map(|m| m.shape).filter(move |s| *s == shape);
        of(MarkShape::Dot).chain(of(MarkShape::Square)).collect::<Vec<_>>()
    };
    let on = rings(&mut h);
    assert!(on > 0, "rings {on}");
    assert_eq!(others(&mut h), [MarkShape::Dot, MarkShape::Dot, MarkShape::Square, MarkShape::Square], "one wire landed, one loose");
    h.cfg(|p| p.display.show_points = false);
    assert_eq!(rings(&mut h), 0, "no rings with Points off");
    assert_eq!(others(&mut h), [MarkShape::Square; 2], "the loose ends are still marked");
    h.cfg(|p| p.display.show_points = true);
    assert_eq!((rings(&mut h), others(&mut h).len()), (on, 4));
}
