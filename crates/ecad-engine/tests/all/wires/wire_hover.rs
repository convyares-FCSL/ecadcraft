//! What hovering a wire says of its number, potential, size and colour (docs/user/wires.md, "The wire a potential takes").

use ecad_model::{ConnectionPointId, WireId};
use serde_json::json;

use crate::common::{H, id, pts};

/// The hover of `w` from its number on.
fn said(h: &mut H, w: WireId) -> Vec<String> {
    let doc = h.doc();
    let page = *doc.pages().keys().next().unwrap();
    let lines = ecad_electrical::wires::hover::wire_lines(&doc, Some(w), None, page);
    lines.into_iter().map(|l| l.text).skip_while(|t| !t.starts_with("Wire number") && t != "Unnumbered").collect()
}

/// Each value says whether it is the wire's own, its potential's or that of the one that feeds it, and follows an edit of the
/// potential at once.
#[test]
fn a_wires_hover_says_where_its_size_and_colour_come_from() {
    let mut h = H::new(0x41_0001);
    let _: Vec<ConnectionPointId> = h.points_at(&[(0.0, 100.0), (0.0, 0.0), (60.0, 100.0), (60.0, 0.0)]);
    h.run("place", json!({"symbol": "no", "at": [0, 50], "tag": "-K1"})).unwrap();
    let doc = h.doc();
    let page = *doc.pages().keys().next().unwrap();
    let place = |t: &ConnectionPointId| ecad_model::connectivity::derive::connection_point_position(&doc, page, *t);
    let mut ends: Vec<_> = doc.connection_points().keys().filter_map(place).filter(|p| p.x == 0.0 && p.y > 1.0 && p.y < 99.0).collect();
    ends.sort_by(|a, b| a.y.total_cmp(&b.y));
    let wire = |h: &mut H, a, b, potential: Option<&str>| -> WireId {
        let mut p = json!({"points": pts(&[a, b])});
        if let Some(name) = potential {
            p["potential"] = json!(name);
        }
        id(&h.run("wire", p).unwrap(), "wire")
    };
    let given = wire(&mut h, (0.0, 100.0), (0.0, ends[1].y), Some("24V"));
    let fed = wire(&mut h, (0.0, ends[0].y), (0.0, 0.0), None);
    let by_hand = wire(&mut h, (60.0, 100.0), (60.0, 0.0), Some("24V"));
    h.run("setprop", json!({"wire": by_hand, "key": "size", "value": "1"})).unwrap();
    let lines = |size: &str, colour: &str| {
        let (potential, number) = ("Potential 24V", "Unnumbered");
        let fed_by = "(from 24V, which feeds it)";
        [
            [
                number,
                potential,
                &format!("Size {size} (from 24V) \u{b7} Colour {colour} (from 24V)"),
                "Net (unnumbered) \u{b7} 1 wire \u{b7} (no tag):1, -K01:13",
            ]
            .map(str::to_string)
            .to_vec(),
            [number, &format!("Size {size} {fed_by} \u{b7} Colour {colour} {fed_by}"), "Net (unnumbered) \u{b7} 1 wire \u{b7} (no tag):2, -K01:14"]
                .map(str::to_string)
                .to_vec(),
            [number, potential, &format!("Size 1 \u{b7} Colour {colour} (from 24V)"), "Net (unnumbered) \u{b7} 1 wire \u{b7} (no tag):3, (no tag):4"]
                .map(str::to_string)
                .to_vec(),
        ]
    };
    assert_eq!([given, fed, by_hand].map(|w| said(&mut h, w)), lines("0.5", "BU"));
    h.change_potential("24V", &json!({"colour": "OG", "smallest_size": "0.75"})).unwrap();
    assert_eq!([given, fed, by_hand].map(|w| said(&mut h, w)), lines("0.75", "OG"), "after the edit");
}
