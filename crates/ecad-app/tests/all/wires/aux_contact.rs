//! The auxiliary contact of a breaker on a page added to the demo: what is wired to it belongs to the breaker that feeds the
//! contact, never to the one it is part of (docs/user/checks/ratings.md, "Wire or cable rated below its protective device").

use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{demo, device, rows, run};
use super::ways_to_a_load::{lamp, line, page};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;

fn rate(h: &mut H, tag: &str, value: &str) {
    let c = device(h, tag);
    run(h, "setprop", json!({"device": c.hex(), "key": "rating", "value": value}));
}

fn sized(h: &mut H, w: ecad_model::WireId) -> (Value, Value) {
    let r = run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone();
    (r["device"]["tag"].clone(), r["sized_for"]["amps"].clone())
}

/// The 16 A breaker -Q92 has a contact 13/14 that the 2 A breaker -Q93 feeds: the lamp past 14 and its wire are -Q93's.
#[test]
fn a_wire_on_a_breakers_contact_is_sized_for_what_feeds_the_contact() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, out) = page(h);
    rate(h, "Q92", "B16");
    run(h, "place", json!({"symbol": "mcb1", "at": [120.0, 250.0], "tag": "Q93"}));
    rate(h, "Q93", "C2");
    let q92 = device(h, "Q92");
    run(h, "place", json!({"symbol": "no", "at": [120.0, 200.0], "device": q92.hex()}));
    let (feed, com, no) = (pin(h, page, "Q93", "2"), pin(h, page, "Q92", "13"), pin(h, page, "Q92", "14"));

    let x1 = lamp(h, page, "H91", [60.0, 150.0], "5 A");
    let own = line(h, &[out, x1], None).unwrap();
    let x1 = lamp(h, page, "H92", [120.0, 150.0], "3 A");
    let to_contact = line(h, &[feed, com], None).unwrap();
    let past = line(h, &[no, x1], None).unwrap();

    assert_eq!(sized(h, own), (json!("-Q92"), json!(16.0)));
    assert_eq!(sized(h, to_contact), (json!("-Q93"), json!(2.0)));
    assert_eq!(sized(h, past), (json!("-Q93"), json!(2.0)));
    // 3 A past the contact is over the 2 A of what feeds it.
    let over = rows(h, "power-over");
    assert!(over.iter().any(|r| r.contains("-Q93") && r.contains("3 A")), "{over:?}");
    assert!(!over.iter().any(|r| r.contains("-Q92")), "{over:?}");

    // The side is the point's own, not its number: typed as an output it is what the breaker protects.
    run(h, "pointrole", json!({"device": "-Q92", "point": "14", "role": "output"}));
    assert_eq!(sized(h, past), (json!("-Q92"), json!(16.0)));
}
