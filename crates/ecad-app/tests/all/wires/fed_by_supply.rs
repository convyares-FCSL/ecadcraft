//! A wire on the + of a power supply with no protective device between, on a page added to the demo: it is judged by the
//! supply's own output current (docs/user/circuits.md, "Where In comes from: protection").

use ecad_model::WireId;
use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{demo, device, rows, run};
use super::ways_to_a_load::line;
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;

pub(super) fn manual(h: &mut H, w: WireId, amps: &str) {
    run(h, "rating", json!({"wire": w.hex(), "basis": "manual", "manual": amps}));
}

fn output_current(h: &mut H, value: Value) {
    let supply = device(h, "G95");
    run(h, "setprop", json!({"device": supply.hex(), "key": "rating.current", "value": value}));
}

/// What protects wire `w`, as `ratings` answers it.
fn protected(h: &mut H, w: WireId) -> Value {
    run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0]["device"]["tag"].clone()
}

/// The supply -G95 of 20 A feeds the lamp -H95 straight and the lamp -H96 through the 2 A breaker -F95, both back to its -.
#[test]
fn a_wire_with_no_breaker_is_judged_by_its_supply() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let page: ecad_model::PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Supply"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    for (symbol, tag, at) in
        [("psu", "G95", [100.0, 240.0]), ("lamp", "H95", [80.0, 180.0]), ("mcb1", "F95", [60.0, 210.0]), ("lamp", "H96", [60.0, 180.0])]
    {
        run(h, "place", json!({"symbol": symbol, "at": at, "tag": tag}));
    }
    let breaker = device(h, "F95");
    run(h, "setprop", json!({"device": breaker.hex(), "key": "rating", "value": "C2"}));
    let at = |h: &mut H, tag: &str, point: &str| pin(h, page, tag, point);
    let (plus, minus) = (at(h, "G95", "+"), at(h, "G95", "-"));
    let (lamp, back) = (at(h, "H95", "X1"), at(h, "H95", "X2"));
    let (fed, out, past) = (at(h, "F95", "1"), at(h, "F95", "2"), at(h, "H96", "X1"));
    let straight = line(h, &[plus, [plus[0], 225.0], [lamp[0], 225.0], lamp], Some("24V")).unwrap();
    let to_breaker = line(h, &[plus, [plus[0], 228.0], [fed[0], 228.0], fed], None).unwrap();
    let past_breaker = line(h, &[out, past], None).unwrap();
    let returned = line(h, &[back, [back[0], 165.0], [minus[0], 165.0], minus], Some("0V")).unwrap();
    for w in [straight, to_breaker, past_breaker, returned] {
        manual(h, w, "3");
    }
    // Nothing of a supply whose output current is not typed is compared: one row says which value is missing.
    let of_supply = |rows: Vec<String>| rows.into_iter().filter(|r| r.contains("-G95")).collect::<Vec<_>>();
    assert!(of_supply(rows(h, "rating-under")).is_empty());
    let unread = of_supply(rows(h, "rating-device-unread"));
    assert!(unread.len() == 1 && unread[0].contains("output current"), "{unread:?}");
    let named = json!({"wire": returned.hex(), "protected_by": "-G95"});
    let refused = h.state_mut().cad.run("rating", named.clone()).unwrap_err().to_string();
    assert!(refused.contains("-G95") && refused.contains("Output current"), "{refused}");

    output_current(h, json!("20 A"));
    assert!(of_supply(rows(h, "rating-device-unread")).is_empty());
    let under = of_supply(rows(h, "rating-under"));
    assert_eq!(under.len(), 2, "the wire to the lamp and the one back; the one to the breaker is sized for its 2 A: {under:?}");
    assert!(under.iter().any(|r| r.contains("carries 3 A; -G95 is 20 A")), "{under:?}");
    assert!(under.iter().any(|r| r.contains("carries 3 A; it is the return of -G95, 20 A")), "{under:?}");
    assert_eq!(protected(h, to_breaker), json!("-G95"));
    assert_eq!(protected(h, past_breaker), json!("-F95"), "a breaker between comes first");
    assert_eq!(protected(h, returned), Value::Null, "the way back is fed through the + side");
    run(h, "rating", named);
    assert_eq!(protected(h, returned), json!("-G95"));
    assert!(of_supply(rows(h, "rating-named-device")).is_empty(), "a supply may be named");

    // A smaller supply protects them.
    output_current(h, json!("2 A"));
    assert!(of_supply(rows(h, "rating-under")).is_empty());

    // With no rating of its own the wire is counted, as one past a breaker is.
    let count = |h: &mut H| rows(h, "rating-no-data").iter().filter_map(|r| r.split(' ').next()?.parse::<usize>().ok()).sum::<usize>();
    let before = count(h);
    run(h, "rating", json!({"wire": straight.hex(), "basis": null, "manual": null}));
    assert_eq!(count(h), before + 1);
}
