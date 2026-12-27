//! A box's four corners and four sides are grips, and it stays a rectangle.

use ecad_canvas::geom::Vec2;
use serde_json::json;

use crate::common::{H, id};

/// The box round (50, 60) to (110, 130) with the grip at `from` dragged to `to`: its extent.
fn dragged(command: &str, from: (f64, f64), to: (f64, f64)) -> [f64; 4] {
    let mut h = H::new(0x72f_d200);
    h.run("place", json!({"symbol": "coil", "at": [75, 95], "tag": "-K77"})).unwrap();
    let mut params = json!({"corners": [[50, 60], [110, 130]]});
    if command == "deviceoutline" {
        params["tag"] = json!("-K77");
    }
    let item: ecad_model::ItemId = id(&h.run(command, params).unwrap(), "item");
    let page = h.first_page();
    let handle = h.handle_of(page, item);
    let grips = h.s.doc().unwrap().entity(handle).unwrap().kind.grips();
    assert_eq!(grips.len(), 8, "four corners and the middles of four sides");
    let grip = grips.iter().position(|g| g.near(Vec2::new(from.0, from.1), 1e-9)).expect("a grip there");
    h.s.set_selection(vec![handle]);
    h.run("grip.stretch", json!({"handle": handle.hex(), "index": grip, "to": [to.0, to.1]})).unwrap();
    let doc = h.doc();
    let ecad_model::ItemKind::Primitive(ecad_model::Primitive::Polyline { vertices, .. }) = &doc.items()[&item].kind else { panic!("a polyline") };
    assert_eq!(vertices.len(), 4);
    let of = |f: fn(f64, f64) -> f64, start: f64, y: bool| vertices.iter().map(|v| if y { v.y } else { v.x }).fold(start, f);
    let out = [of(f64::min, f64::MAX, false), of(f64::min, f64::MAX, true), of(f64::max, f64::MIN, false), of(f64::max, f64::MIN, true)];
    assert!(vertices.iter().all(|v| (v.x == out[0] || v.x == out[2]) && (v.y == out[1] || v.y == out[3])), "still a rectangle: {vertices:?}");
    h.check();
    out
}

#[test]
fn a_corner_takes_its_two_sides_and_a_side_moves_alone() {
    for command in ["locationbox", "deviceoutline"] {
        assert_eq!(dragged(command, (50.0, 60.0), (40.0, 45.0)), [40.0, 45.0, 110.0, 130.0], "{command}");
        assert_eq!(dragged(command, (110.0, 130.0), (125.0, 140.0)), [50.0, 60.0, 125.0, 140.0], "{command}");
        assert_eq!(dragged(command, (110.0, 95.0), (130.0, 100.0)), [50.0, 60.0, 130.0, 130.0], "{command}");
        assert_eq!(dragged(command, (80.0, 60.0), (85.0, 50.0)), [50.0, 50.0, 110.0, 130.0], "{command}");
    }
}
