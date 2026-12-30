//! A DC device connected the wrong way round (docs/user/checks/wiring.md), drawn on a new page of the
//! demo: which point is + and which is - is the symbol's, and whether the device minds is its **Has polarity**.

use ecad_electrical::checks::Kind;
use serde_json::{Value, json};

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

fn has_polarity(d: &mut Drawn, tag: &str, value: &str) {
    d.run("setprop", json!({"device": tag, "key": "has_polarity", "value": value}));
}

/// A plain coil works either way round, so only one said to have a polarity is reported.
#[test]
fn a_reversed_coil_says_nothing_until_it_has_a_polarity() {
    let mut d = Drawn::new("reversed-coil");
    d.place("coil", "K91", [100.0, 200.0]);
    for (y, end, potential) in [(230.0, 205.0, "0V"), (170.0, 195.0, "24V")] {
        d.place("terminal_block", "X91", [100.0, y]);
        d.live(&[[100.0, y], [100.0, end]], potential);
    }
    assert!(d.rows(Kind::Reversed).is_empty());
    has_polarity(&mut d, "-K91", "yes");
    let rows = d.rows(Kind::Reversed);
    assert!(rows.len() == 1 && rows[0].contains("A1 (+) is on 0V and A2 (-) is on 24V"), "{rows:?}");
    d.run("u", json!({}));
    assert!(d.rows(Kind::Reversed).is_empty(), "one undo step");
}

/// The device's own answer is over its symbol's, either way, until it is given back.
#[test]
fn a_devices_own_has_polarity_wins_over_its_symbols() {
    let mut d = Drawn::new("reversed-own");
    sensor(&mut d, "B91", 100.0, "0V", "24V");
    for (value, rows) in [("no", 0), ("yes", 1), ("no", 0), ("as_symbol", 1)] {
        has_polarity(&mut d, "-B91", value);
        assert_eq!(d.rows(Kind::Reversed).len(), rows, "{value}");
    }
}

/// A coil may be switched on either side of it.
#[test]
fn a_coil_switched_on_its_minus_side_is_not_reversed() {
    let mut d = Drawn::new("reversed-low-side");
    d.place("coil", "K91", [100.0, 200.0]);
    has_polarity(&mut d, "-K91", "yes");
    d.place("no", "S91", [100.0, 170.0]);
    for y in [230.0, 140.0] {
        d.place("terminal_block", "X91", [100.0, y]);
    }
    d.live(&[[100.0, 230.0], [100.0, 205.0]], "24V");
    d.wire(&[[100.0, 195.0], [100.0, 175.0]]);
    d.live(&[[100.0, 165.0], [100.0, 140.0]], "0V");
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
    // Each potential has the supply its name says, and no more.
    d.run("setdefault", json!({"key": "wiring.incoming_supply", "reset": true}));
    d.place("psu", "G91", [100.0, 200.0]);
    for (i, potential) in ["L1", "24V"].iter().enumerate() {
        let x = 100.0 + 5.0 * i as f64;
        let y = 170.0 - 20.0 * i as f64;
        d.place("terminal_block", "X91", [x, y]);
        d.live(&[[x, 195.0], [x, y]], potential);
    }
    assert!(d.rows(Kind::Reversed).is_empty());
}

/// A line with a negative supply is below 0V: a - point belongs on it, and a + point does not.
#[test]
fn a_negative_line_takes_the_minus() {
    let mut d = Drawn::new("reversed-negative");
    let supply = |d: &mut Drawn, supply: &str| {
        let mut rows = d.run("wiresettings", json!({}))["potentials"].clone();
        let table = rows.as_array_mut().unwrap();
        table.retain(|r| r["name"] != json!("NEG"));
        for r in table.iter_mut().filter_map(Value::as_object_mut) {
            r.retain(|_, v| !v.is_null());
            r.entry("prefix").or_insert(json!(""));
        }
        table.push(json!({"name": "NEG", "prefix": "NEG-", "kind": "dc_plus", "supply": supply}));
        d.run("wiresettings", json!({"potentials": rows}));
    };
    supply(&mut d, "-15 V DC");
    sensor(&mut d, "B91", 100.0, "0V", "NEG");
    assert_eq!(d.rows(Kind::Reversed), [""; 0], "a supply of -15 V");
    sensor(&mut d, "B92", 150.0, "NEG", "0V");
    let rows = d.rows(Kind::Reversed);
    assert!(rows.len() == 1 && rows[0].contains("-B92: 1 is a + point, but it is on NEG"), "{rows:?}");
    // The same line above 0V: the other one is wrong.
    supply(&mut d, "15 V DC");
    let rows = d.rows(Kind::Reversed);
    assert!(rows.len() == 1 && rows[0].contains("-B91 is reversed"), "{rows:?}");
}

/// Between two lines the + belongs on the higher voltage; a line with no voltage typed is not compared.
#[test]
fn between_two_lines_the_plus_belongs_on_the_higher_voltage() {
    let mut d = Drawn::new("reversed-two-lines");
    let mut table = d.run("wiresettings", json!({}))["potentials"].clone();
    for r in table.as_array_mut().unwrap().iter_mut().filter_map(Value::as_object_mut) {
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
    }
    table.as_array_mut().unwrap().extend([
        json!({"name": "48V", "prefix": "48V-", "kind": "dc_plus", "supply": "48 V DC"}),
        json!({"name": "AUX", "prefix": "AUX-", "kind": "dc_plus"}),
    ]);
    d.run("wiresettings", json!({"potentials": table}));
    sensor(&mut d, "B91", 100.0, "48V", "24V");
    sensor(&mut d, "B92", 150.0, "24V", "AUX");
    assert_eq!(d.rows(Kind::Reversed), [""; 0], "the + on the higher line, and a line of no known voltage");
    sensor(&mut d, "B93", 200.0, "24V", "48V");
    let rows = d.rows(Kind::Reversed);
    assert!(rows.len() == 1 && rows[0].contains("-B93 is reversed") && rows[0].contains("on 24V") && rows[0].contains("on 48V"), "{rows:?}");
}

#[test]
fn a_reversed_device_is_ignored_or_the_check_turned_off() {
    let mut d = Drawn::new("reversed-ignored");
    sensor(&mut d, "B91", 100.0, "0V", "24V");
    let answer = |d: &mut Drawn| d.run("checks", json!({"kinds": ["reversed"]}));
    let open = answer(&mut d)["checks"].clone();
    assert_eq!(open.as_array().map(Vec::len), Some(1), "{open}");
    d.run("ignorecheck", json!({"finding": open[0]["finding"], "reason": "Wired this way on purpose"}));
    assert!(d.rows(Kind::Reversed).is_empty());
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::Reversed).len(), 1);
    d.run("checkrule", json!({"check": "reversed", "on": "no"}));
    assert_eq!(answer(&mut d)["checks"], json!([]));
}
