//! A motor circuit breaker is set to the current of its motor (docs/user/checks/power.md, "Supply above its warn level"): a 3.4 A motor on a
//! 4 A breaker is how it should be. Another load on it, or a motor too large, is told.

use serde_json::json;

use crate::common::{Client, writer};

/// A breaker of 2.5 to 4 A on a motor of `amps`.
fn motor_on_its_breaker(amps: f64) -> Client {
    let mut c = writer(0x5_3031);
    c.exec("place", json!({"symbol": "mpcb3", "at": [110, 210], "tag": "Q02"}));
    c.exec("place", json!({"symbol": "motor3", "at": [110, 170], "tag": "M01"}));
    for (i, x) in [105, 110, 115].into_iter().enumerate() {
        c.exec("wire", json!({"points": [[x, 240], [x, 220]], "potential": format!("L{}", i + 1)}));
        c.exec("wire", json!({"points": [[x, 205], [x, 180]]}));
    }
    c.exec("setprop", json!({"device": "-Q02", "key": "rating", "value": "2.5-4 A"}));
    c.exec("setprop", json!({"device": "-M01", "key": "rating", "value": format!("1.5 kW, 400 V, {amps} A")}));
    c
}

/// The rows of check `kind`.
fn rows(c: &mut Client, kind: &str) -> Vec<String> {
    let said = c.exec("checks", json!({}));
    said["checks"].as_array().unwrap().iter().filter(|r| r["kind"] == kind).map(|r| r["which"].as_str().unwrap().to_string()).collect()
}

/// The word of -Q02 in the Power list.
fn word(c: &mut Client) -> String {
    let r = c.exec("power", json!({}));
    r["sources"].as_array().unwrap().iter().find(|s| s["source"] == "-Q02").unwrap_or_else(|| panic!("{r}"))["check"].as_str().unwrap().to_string()
}

#[test]
fn a_motor_near_the_setting_of_its_own_breaker_is_right() {
    let mut c = motor_on_its_breaker(3.4);
    assert_eq!((rows(&mut c, "power-above-warn"), word(&mut c)), (Vec::new(), "ok".to_string()));
    // Too much for it is an error still.
    let mut c = motor_on_its_breaker(4.5);
    assert!(matches!(rows(&mut c, "power-over").as_slice(), [r] if r.contains("-Q02") && r.contains("4.5 A")));
    assert_eq!(word(&mut c), "over");
}

#[test]
fn a_motor_breaker_that_feeds_something_else_too_keeps_its_margin() {
    let mut c = motor_on_its_breaker(3.0);
    c.exec("place", json!({"symbol": "lamp", "at": [150, 185], "tag": "P01"}));
    c.exec("setprop", json!({"device": "-P01", "key": "rating.current", "value": "0.4 A"}));
    c.exec("wire", json!({"points": [[105, 195], [150, 195], [150, 190]]}));
    c.exec("wire", json!({"points": [[150, 180], [150, 175], [130, 175], [130, 190], [110, 190]]}));
    let told = rows(&mut c, "power-above-warn");
    assert!(matches!(told.as_slice(), [r] if r.contains("-Q02") && r.contains("85 %")), "{told:?}");
}
