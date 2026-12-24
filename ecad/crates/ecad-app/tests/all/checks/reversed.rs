//! A DC device connected the wrong way round (docs/user/checks.md, "Wiring that can't work"), drawn on a new page of the
//! demo: which point is + and which is - is what the points say, from their symbol or set by hand.

use ecad_electrical::checks::Kind;
use serde_json::json;

use super::miswired::Drawn;

/// A 3-wire sensor `tag` at `x`: its + (point 1) wired to a terminal above on `plus`, its - (3) to one below on `minus`.
fn sensor(d: &mut Drawn, tag: &str, x: f64, plus: &str, minus: &str) {
    d.place("prox3", tag, [x, 200.0]);
    for (y, end, potential) in [(230.0, 205.0, plus), (170.0, 195.0, minus)] {
        d.place("terminal_block", "X91", [x - 5.0, y]);
        d.live(&[[x - 5.0, y], [x - 5.0, end]], potential);
    }
}

#[test]
fn a_sensor_with_its_supply_reversed_is_one_error_and_the_right_way_round_says_nothing() {
    let mut d = Drawn::new("reversed");
    assert!(d.rows(Kind::Reversed).is_empty(), "the demo is wired right");
    sensor(&mut d, "B91", 100.0, "24V", "0V");
    assert!(d.rows(Kind::Reversed).is_empty(), "the right way round");
    sensor(&mut d, "B92", 150.0, "0V", "24V");
    let rows = d.rows(Kind::Reversed);
    assert_eq!(rows.len(), 1, "one mistake, one row: {rows:?}");
    assert!(rows[0].contains("-B92") && rows[0].contains("1 (+) is on 0V") && rows[0].contains("3 (-) is on 24V"), "{rows:?}");
    d.run("u", json!({}));
    let rows = d.rows(Kind::Reversed);
    assert!(rows.len() == 1 && rows[0].contains("-B92: 1 is a + point") && rows[0].contains("on 0V"), "its - has no wire: {rows:?}");
}

/// A coil says nothing until one of its points is given a pole, and nothing again once that is cleared.
#[test]
fn a_device_with_no_polarity_says_nothing_until_it_is_given_one() {
    let mut d = Drawn::new("reversed-coil");
    d.place("coil", "K91", [100.0, 200.0]);
    for (y, end, potential) in [(230.0, 205.0, "0V"), (170.0, 195.0, "24V")] {
        d.place("terminal_block", "X91", [100.0, y]);
        d.live(&[[100.0, y], [100.0, end]], potential);
    }
    assert!(d.rows(Kind::Reversed).is_empty());
    d.run("pointrole", json!({"device": "-K91", "point": "A2", "polarity": "minus"}));
    let rows = d.rows(Kind::Reversed);
    assert!(rows.len() == 1 && rows[0].contains("A2 is a - point") && rows[0].contains("24V"), "{rows:?}");
    d.run("pointrole", json!({"device": "-K91", "point": "A2", "polarity": "none"}));
    assert!(d.rows(Kind::Reversed).is_empty());
}

/// What a point is on is followed through a fuse, and kept right as the far side changes; a contact is not crossed.
#[test]
fn a_reversed_supply_is_found_through_a_fuse_but_not_through_a_contact() {
    for (symbol, found) in [("fuse", 1), ("no", 0)] {
        let mut d = Drawn::new(&format!("reversed-{symbol}"));
        d.place("prox3", "B91", [105.0, 200.0]);
        d.place(symbol, "F91", [100.0, 230.0]);
        d.place("terminal_block", "X91", [100.0, 260.0]);
        d.wire(&[[100.0, 225.0], [100.0, 205.0]]);
        assert!(d.rows(Kind::Reversed).is_empty(), "nothing feeds it yet");
        d.live(&[[100.0, 260.0], [100.0, 235.0]], "0V");
        assert_eq!(d.rows(Kind::Reversed).len(), found, "{symbol}");
        d.run("u", json!({}));
        d.live(&[[100.0, 260.0], [100.0, 235.0]], "24V");
        assert!(d.rows(Kind::Reversed).is_empty());
    }
}

/// A supply standing on another has its - on that one's line: the + is on a higher line, not on 0V.
#[test]
fn a_supply_on_top_of_another_is_not_reversed() {
    let mut d = Drawn::new("reversed-stacked");
    d.place("psu", "G91", [100.0, 200.0]);
    for (i, potential) in ["L1", "24V"].iter().enumerate() {
        let x = 100.0 + 5.0 * i as f64;
        let y = 170.0 - 20.0 * i as f64;
        d.place("terminal_block", "X91", [x, y]);
        d.live(&[[x, 195.0], [x, y]], potential);
    }
    assert!(d.rows(Kind::Reversed).is_empty());
}

#[test]
fn a_reversed_device_is_ignored_or_the_check_turned_off() {
    let mut d = Drawn::new("reversed-ignored");
    sensor(&mut d, "B91", 100.0, "0V", "24V");
    let answer = |d: &mut Drawn| d.run("checks", json!({"kinds": ["reversed"]}));
    let open = answer(&mut d)["checks"].clone();
    assert_eq!(open.as_array().map(Vec::len), Some(1), "{open}");
    d.run("ignorecheck", json!({"finding": open[0]["finding"], "reason": "A negative supply"}));
    assert!(d.rows(Kind::Reversed).is_empty());
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::Reversed).len(), 1);
    d.run("checkrule", json!({"check": "reversed", "on": "no"}));
    assert_eq!(answer(&mut d)["checks"], json!([]));
}
