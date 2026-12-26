//! A panel wire is rated at the temperature Heat gives its enclosure where that is above the one typed, on the demo with an
//! enclosure added. Every value is made up.

use serde_json::json;

use super::rating::H;
use super::sized_upstream::{of, same_afresh, set};
use super::volt_drop::{demo, run, wire};
use crate::canvas::mouse::Deltas;

/// The wire from -Q03 to -S01 carries 20 A at 30 °C and may be 70 °C: at 40 °C it carries 0.87 × 20 = 17.4 A, at 50 °C
/// 0.71 × 20 = 14.2 A, under the 16 A of -Q03.
#[test]
fn a_panel_wire_is_rated_at_the_temperature_heat_gives_where_it_is_higher() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let w = wire(h, "Q03:2", "S01:11");
    let fields = json!({"size": 2.5, "rated_current": 20, "rated_at": 30, "max_temperature": 70});
    let made = run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Made up", "fields": fields}));
    run(h, "wiretype", json!({"wire": w.hex(), "value": made["id"]}));
    run(h, "rating", json!({"wire": w.hex(), "bundling": "1"}));
    set(h, "Q03", "rating", json!("C16"));
    run(h, "place", json!({"symbol": "coil", "at": [300.0, 60.0], "tag": "K95"}));
    for tag in ["Q03", "S01", "K95"] {
        set(h, tag, "location", json!("+HOT"));
    }
    let rated = |h: &mut H| {
        let r = run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone();
        let panel = r["factors"].as_array().unwrap().iter().find(|f| f["name"] == "panel").unwrap().clone();
        (r["iz"].as_f64().map(|x| (x * 10.0).round() / 10.0), panel["input"].clone(), panel["from"].as_str().unwrap().to_string())
    };
    let typed = rated(h);
    assert_eq!((typed.0, &typed.1), (Some(17.4), &json!("40 \u{b0}C")));

    // 800 × 1200 × 300 on a wall is 2.16 m² of 5.5 W/m²K: 11.88 W/K. 20 W make it 36.7 °C in 35 °C, below the 40 °C typed.
    run(h, "setstyle", json!({"catalogue": "heattransfer", "new": true, "name": "Made up", "fields": {"k": "5.5", "source": "made up"}}));
    set(h, "K95", "dissipation", json!("20 W"));
    let enclosure = json!({"location": "+HOT", "size": "800x1200x300", "installation": "wall", "ambient": 35, "transfer": "Made up"});
    run(h, "enclosure", enclosure);
    assert_eq!(rated(h), typed);
    assert!(of(h, "rating-under", "-Q03 is 16 A").is_empty());

    // 178.2 W make it 50 °C.
    set(h, "K95", "dissipation", json!("178.2 W"));
    assert_eq!(rated(h), (Some(14.2), json!("50 \u{b0}C"), "Heat, +HOT".into()));
    let under = of(h, "rating-under", "-Q03 is 16 A");
    assert!(matches!(under.as_slice(), [r] if r.ends_with("carries 14.2 A; -Q03 is 16 A")), "{under:?}");
    same_afresh(h);

    // In colder air it is 40 °C again, and what is hotter by hand counts.
    run(h, "enclosure", json!({"location": "+HOT", "ambient": 20}));
    assert_eq!(rated(h), typed);
    same_afresh(h);
    run(h, "enclosure", json!({"location": "+HOT", "ambient": 35}));
    run(h, "setdefault", json!({"key": "rating.panel_temperature", "level": "project", "value": "55"}));
    assert_eq!(rated(h).1, json!("55 \u{b0}C"));

    // Out of the enclosure it goes by the project's.
    run(h, "setdefault", json!({"key": "rating.panel_temperature", "level": "project", "reset": true}));
    assert_eq!(rated(h).1, json!("50 \u{b0}C"));
    for tag in ["Q03", "S01"] {
        set(h, tag, "location", json!("+COLD"));
    }
    assert_eq!(rated(h), typed);
    same_afresh(h);
}
