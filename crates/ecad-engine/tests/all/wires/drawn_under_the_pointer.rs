//! A wire and several wires under the pointer: what is on the page is read once, and each is seen in its own colour
//! (docs/user/wires.md, "Several wires at once").

use ecad_canvas::Input;
use ecad_canvas::doc::EntityKind;
use ecad_canvas::doc::color::Color;
use ecad_canvas::geom::Vec2;
use ecad_electrical::dev::{Counted, counted};
use ecad_electrical::wires::multi::Wires;
use serde_json::json;

use crate::common::{H, place};

/// The pointer moves over a page of symbols and wires, and the page is read for the way of the wires no more than once.
#[test]
fn the_page_is_read_once_however_far_the_pointer_goes() {
    let mut h = H::new(0x0960_0001);
    for i in 0..6 {
        place(&mut h, "no", (40.0 + 30.0 * f64::from(i), 100.0));
        h.run("wire", json!({"points": [[20.0, 20.0 + 5.0 * f64::from(i)], [300.0, 20.0 + 5.0 * f64::from(i)]]})).unwrap();
    }
    h.cfg(|p| p.defaults.multi.kind = Wires::Dc);
    for tool in ["multiwire", "wire"] {
        h.s.start(tool).unwrap();
        h.s.input(Input::Point(Vec2::new(30.0, 200.0))).unwrap();
        let before = counted(Counted::PageForRuns);
        for i in 0..40 {
            let at = Vec2::new(50.0 + 5.0 * f64::from(i), 180.0 - 2.0 * f64::from(i));
            h.s.cursor = at;
            assert!(!h.s.preview(at).is_empty(), "{tool} at {at:?}");
            h.s.says(at);
        }
        let read = counted(Counted::PageForRuns) - before;
        assert!(read <= 1, "{tool}: the page was read {read} times");
        h.s.cancel();
    }
}

/// A wire given PE is drawn green with yellow dashes, and one whose colour nothing says as the plain band.
#[test]
fn a_wire_is_seen_in_the_colours_of_its_potential() {
    let mut h = H::new(0x0960_0002);
    let mut seen = |potential: Option<&str>| {
        h.cfg(|p| p.defaults.wire_potential = potential.map(str::to_string));
        h.s.start("wire").unwrap();
        h.s.input(Input::Point(Vec2::new(30.0, 200.0))).unwrap();
        let lines = h.s.preview(Vec2::new(90.0, 200.0));
        h.s.cancel();
        let mut own: Vec<String> = lines
            .iter()
            .filter(|e| matches!(e.kind, EntityKind::Line(_)))
            .filter_map(|e| if let Color::True(c) = e.common.color { Some(format!("{c:?}")) } else { None })
            .collect();
        own.dedup();
        own.len()
    };
    assert_eq!((seen(Some("PE")), seen(Some("24V")), seen(None)), (2, 1, 0));
}

/// A colour and a size by hand are on both wires of a line drawn through a contact; and the tool says so where a line with a
/// free end has no wire to keep them on.
#[test]
fn what_is_by_hand_is_on_every_piece_of_a_line() {
    let mut h = H::new(0x0960_0003);
    place(&mut h, "no", (40.0, 100.0));
    h.points_at(&[(40.0, 200.0), (40.0, 0.0)]);
    h.run("wire", json!({"points": [[40.0, 200.0], [40.0, 0.0]], "colour": "RD", "size": "1.5"})).unwrap();
    let doc = h.doc();
    assert_eq!(doc.wires().len(), 2, "one on each side of the contact");
    for w in doc.wires().values() {
        assert_eq!((w.colours.as_ref().map(ToString::to_string), w.size.map(|s| s.to_string())), (Some("RD".into()), Some("1.5".into())));
    }
    h.cfg(|p| p.defaults.wire_by_hand.size = ecad_electrical::wires::by_hand::size("1.5").ok());
    h.s.start("wire").unwrap();
    for at in [Vec2::new(200.0, 200.0), Vec2::new(240.0, 200.0)] {
        h.s.input(Input::Point(at)).unwrap();
    }
    h.s.input(Input::Enter).unwrap();
    assert!(h.s.log.iter().any(|l| l.contains("is not kept on a line with an open end")), "{:?}", h.s.log);
}
