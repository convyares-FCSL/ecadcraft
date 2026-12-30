//! What is worked out from a wire's size on the demo: its current against what it carries, its volt drop, and the ferrules it
//! takes (docs/design/wires.md, "What reads which figure").

use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{all_supplies, close, demo, run};
use crate::canvas::mouse::{Deltas, doc};

/// The demo with made-up figures for the sizes of its wire type, each wire 20 m long.
fn figures(h: &mut H) {
    all_supplies(h);
    run(h, "setstyle", json!({"catalogue": "wire", "id": "panel", "fields": {"amps_are": "continuous", "rated_at": 30}}));
    for (size, amps) in [("0.5", 4), ("0.75", 6), ("1.5", 10), ("2.5", 20)] {
        let ferrule = json!({"manufacturer_part_no": format!("F-{size}"), "wire_sizes": "0.5-1.5"});
        run(h, "wiresize", json!({"wire_type": "Panel wire", "size": size, "amps": amps, "ferrule": ferrule}));
    }
    for w in doc(h).wires().keys().copied().collect::<Vec<_>>() {
        super::volt_drop::length(h, w, Some("20"));
        run(h, "rating", json!({"wire": w.hex(), "current_drawn": "8"}));
    }
}

/// What `ratings` says of the wire labelled `label`.
fn rating_of(all: &Value, label: &str) -> Value {
    all["ratings"].as_array().unwrap().iter().find(|r| r["subject"]["wire"] == label).unwrap().clone()
}

/// The texts of the rows of Checks of `kind` that are about the wire labelled `label`.
fn rows(checks: &Value, kind: &str, label: &str) -> Vec<String> {
    let all = checks["checks"].as_array().unwrap().iter().filter(|c| c["kind"] == kind);
    all.filter_map(|c| c["text"].as_str()).filter(|t| t.starts_with(&format!("{label} "))).map(str::to_string).collect()
}

/// 0.5 mm² carries 4 A at 30 °C, × 0.87 at 40 °C = 3.48 A. Its 40 Ω/km are 40 × (1 + 0.00393 × 50) = 47.86 Ω/km at 70 °C, and
/// 8 A out and back over 20 m drop 47.86 × 16 × 20 / 1000 = 15.3152 V.
#[test]
fn the_figures_of_a_size_give_its_current_its_volt_drop_and_its_ferrule() {
    let (_t, mut h) = demo(Deltas::default());
    figures(&mut h);
    let (all, checks) = (run(&mut h, "ratings", json!({})), run(&mut h, "checks", json!({})));
    let thin = rating_of(&all, "24V-01");
    assert_eq!((&thin["size"], &thin["rated"]), (&json!(0.5), &json!({"amps": 4.0, "at": 30.0})));
    close(thin["iz"].as_f64().unwrap(), 3.48);
    close(thin["voltdrop"]["volts"].as_f64().unwrap(), 15.3152);
    // Several wires are labelled 24V-01: each has its row.
    let labelled = all["ratings"].as_array().unwrap().iter().filter(|r| r["subject"]["wire"] == "24V-01").count();
    assert!(labelled >= 2);
    assert_eq!(rows(&checks, "rating-under", "24V-01"), vec!["24V-01 carries 3.5 A; -G01 is 5 A"; labelled]);
    let thick = rating_of(&all, "L2-01");
    assert_eq!((&thick["size"], &thick["rated"]), (&json!(2.5), &json!({"amps": 20.0, "at": 30.0})));
    close(thick["iz"].as_f64().unwrap(), 17.4);
    assert_eq!(rows(&checks, "wire-size-not-taken", "24V-01"), Vec::<String>::new());
    assert_eq!(rows(&checks, "wire-size-not-taken", "L1-01"), ["L1-01 is 2.5 mm²; its ferrule takes 0.5-1.5"]);
}

/// The type gives amps, and none for one size: the size is named, and nothing is worked out from the sizes beside it.
#[test]
fn a_size_without_amps_is_named_and_none_is_guessed() {
    let (_t, mut h) = demo(Deltas::default());
    figures(&mut h);
    run(&mut h, "wiresize", json!({"wire_type": "Panel wire", "size": "0.5", "amps": null}));
    let (all, checks) = (run(&mut h, "ratings", json!({})), run(&mut h, "checks", json!({})));
    let thin = rating_of(&all, "24V-01");
    assert_eq!((&thin["iz"], &thin["rated"]), (&Value::Null, &Value::Null));
    close(thin["voltdrop"]["volts"].as_f64().unwrap(), 15.3152);
    let said = checks["checks"].as_array().unwrap().iter().filter_map(|c| c["text"].as_str());
    let said: Vec<&str> = said.filter(|t| t.contains("gives no amps for")).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Panel wire gives no amps for 0.5"), "{said:?}");
}
