//! The marks over a page: the connection points' rings follow the display's `show_points` (View ▸ Points), and
//! the other marks stay.

use crate::common::{H, place};
use cadcraft_engine::ext::MarkShape;
use ecad_engine::pointer::marks::overlay_marks;

#[test]
fn the_rings_follow_show_points_and_the_wire_ends_stay() {
    let mut h = H::new(4_242);
    place(&mut h, "coil", (100.0, 100.0));
    h.wire_pp(&[(100.0, 110.0), (100.0, 130.0)]).unwrap();
    let page = h.first_page();
    let uid = h.p(|p| p.pages[&page].uid).expect("page open");
    let rings = |h: &mut H| h.p(|p| overlay_marks(p, uid)).into_iter().filter(|m| m.shape == MarkShape::Ring).count();
    let others = |h: &mut H| h.p(|p| overlay_marks(p, uid)).into_iter().filter(|m| m.shape != MarkShape::Ring).count();
    let (on, ends) = (rings(&mut h), others(&mut h));
    assert!(on > 0 && ends > 0, "rings {on}, other marks {ends}");
    h.cfg(|p| p.display.show_points = false);
    assert_eq!(rings(&mut h), 0, "no rings with Points off");
    assert_eq!(others(&mut h), ends, "the wire ends' marks stay");
    h.cfg(|p| p.display.show_points = true);
    assert_eq!(rings(&mut h), on);
}
