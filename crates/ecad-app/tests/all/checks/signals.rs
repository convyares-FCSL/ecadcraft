//! A PLC input on one supply and its sensor on another (docs/user/checks/wiring.md, "Signal between supplies with no common
//! 0 V"), drawn on a new page of the demo.

use ecad_electrical::checks::Kind;
use serde_json::json;

use super::miswired::Drawn;

/// The demo with a second 0 V, `0V2`, and an input slot -A91 whose - is on `0V` when `powered`.
fn two_supplies(tag: &str, powered: bool) -> Drawn {
    let mut d = Drawn::new(tag);
    let mut table = d.run("wiresettings", json!({}))["potentials"].clone();
    let rows = table.as_array_mut().unwrap();
    let mut second = rows.iter().find(|p| p["name"] == "0V").expect("the demo has 0V").clone();
    second["name"] = json!("0V2");
    second.as_object_mut().unwrap().remove("id");
    rows.push(second);
    d.run("wiresettings", json!({"potentials": table}));
    // In no node: the demo's PLC has a node, which would take it.
    d.run("place", json!({"symbol": "plcdi", "at": [60.0, 60.0], "tag": "A91", "node": null}));
    d.run("plcchannels", json!({"slot": "-A91", "rest": true, "at": [40.0, 150.0]}));
    d.place("terminal_block", "X91", [70.0, 110.0]);
    if powered {
        d.live(&[[70.0, 85.0], [70.0, 110.0]], "0V");
    }
    d
}

/// Sensor `tag` on the channel drawn at `x`, its - on potential `zero`.
fn sensor(d: &mut Drawn, tag: &str, x: f64, zero: &str) {
    d.place("prox3", tag, [x - 5.0, 200.0]);
    d.wire(&[[x, 195.0], [x, 155.0]]);
    d.place("terminal_block", &format!("X{tag}"), [x - 10.0, 180.0]);
    d.live(&[[x - 10.0, 195.0], [x - 10.0, 180.0]], zero);
}

#[test]
fn a_sensor_on_another_supply_than_its_input_is_one_row_until_the_two_are_joined() {
    let mut d = two_supplies("signal-supplies", true);
    assert!(d.rows(Kind::SignalNoReturn).is_empty(), "the demo is wired right");
    sensor(&mut d, "B91", 40.0, "0V2");
    let rows = d.rows(Kind::SignalNoReturn);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("0V and 0V2") || rows[0].contains("0V2 and 0V"), "{rows:?}");
    assert!(rows[0].contains("this signal") && rows[0].contains("-B91:4 to -A91:1"), "{rows:?}");
    // A second signal between the same two is in the same row; one on the slot's own supply is in none.
    sensor(&mut d, "B92", 120.0, "0V2");
    sensor(&mut d, "B93", 200.0, "0V");
    let rows = d.rows(Kind::SignalNoReturn);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("these signals") && rows[0].contains("-B92:4 to -A91:5") && !rows[0].contains("-B93"), "{rows:?}");
    // The two 0 V joined, far from the slot and the sensors.
    d.wire(&[[70.0, 110.0], [70.0, 125.0], [10.0, 125.0], [10.0, 180.0], [30.0, 180.0]]);
    assert!(d.rows(Kind::SignalNoReturn).is_empty());
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::SignalNoReturn).len(), 1);
}

#[test]
fn both_0_v_bonded_to_one_earth_are_joined() {
    let mut d = two_supplies("signal-earthed", true);
    sensor(&mut d, "B91", 40.0, "0V2");
    assert_eq!(d.rows(Kind::SignalNoReturn).len(), 1);
    d.place("terminal_block", "X95", [90.0, 110.0]);
    d.live(&[[70.0, 110.0], [90.0, 110.0]], "PE");
    assert_eq!(d.rows(Kind::SignalNoReturn).len(), 1, "one of them earthed joins nothing");
    d.place("terminal_block", "X96", [10.0, 180.0]);
    d.live(&[[30.0, 180.0], [10.0, 180.0]], "PE");
    assert!(d.rows(Kind::SignalNoReturn).is_empty());
}

#[test]
fn a_supply_that_is_not_known_gives_no_row() {
    let mut d = two_supplies("signal-unknown", false);
    sensor(&mut d, "B91", 40.0, "0V2");
    assert!(d.rows(Kind::SignalNoReturn).is_empty(), "the slot's - goes nowhere yet");
    d.live(&[[70.0, 85.0], [70.0, 110.0]], "0V");
    assert_eq!(d.rows(Kind::SignalNoReturn).len(), 1);
}

#[test]
fn an_output_and_the_lamp_it_drives_on_another_supply_are_a_row() {
    let mut d = two_supplies("signal-output", false);
    d.run("place", json!({"symbol": "plcdq", "at": [260.0, 60.0], "tag": "A92", "node": null}));
    d.run("plcchannels", json!({"slot": "-A92", "rest": true, "at": [40.0, 230.0]}));
    d.place("terminal_block", "X97", [270.0, 110.0]);
    d.live(&[[270.0, 85.0], [270.0, 110.0]], "0V");
    d.place("lamp", "H91", [40.0, 200.0]);
    d.place("terminal_block", "X98", [40.0, 180.0]);
    d.live(&[[40.0, 195.0], [40.0, 180.0]], "0V2");
    assert!(d.rows(Kind::SignalNoReturn).is_empty(), "no signal yet");
    d.wire(&[[40.0, 205.0], [40.0, 235.0]]);
    let rows = d.rows(Kind::SignalNoReturn);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("-A92:1 to -H91"), "{rows:?}");
}
