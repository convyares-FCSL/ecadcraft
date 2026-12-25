//! The volt drop added up from the supply (docs/user/circuits.md, "From the supply").
//!
//! **Every resistance here is made up**, as in [`super::volt_drop`]: 14.358 Ω/km for 1.5 mm² at 70 °C.

use ecad_app::shell::ListsView;
use ecad_model::{CableId, PageId, WireId};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use super::rating::{H, show};
use super::volt_drop::{all_supplies, demo, draws, length, run, wire as wire_at};
use super::ways_to_a_load::lamp;
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;

fn from_supply(h: &mut H, what: Value) -> Value {
    run(h, "ratings", what)["ratings"][0]["from_supply"].clone()
}

fn close(row: &Value, percent: f64) {
    let got = row["percent"].as_f64().unwrap_or_else(|| panic!("a figure: {row}"));
    assert!((got - percent).abs() < 1e-4, "{row}, worked out by hand {percent} %");
}

/// The incoming cable -W89 (10 m) feeds -Q90, -W90 (20 m) goes on to -Q91, and -W91 (40 m) to the lamp -H91 of 2 A.
///
/// -W89: 2 × 14.358 Ω/km × 2 A × 10 m / 1000 = 0.57432 V; of 230 V, 0.24970 %. -W90 is twice as long: 0.49941 %. -W91 is
/// twice that: 0.99882 %. At the lamp: 1.74793 %.
#[test]
fn the_drop_adds_up_from_the_supply_to_the_load() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    all_supplies(&mut h);
    let page: PageId = serde_json::from_value(run(&mut h, "newpage", json!({"title": "Yard light"}))["page"].clone()).unwrap();
    run(&mut h, "openpage", json!({"page": page.hex()}));
    run(&mut h, "place", json!({"symbol": "terminal_block", "at": [100.0, 270.0]}));
    for (tag, y) in [("Q90", 240.0), ("Q91", 180.0)] {
        run(&mut h, "place", json!({"symbol": "mcb1", "at": [100.0, y], "tag": tag}));
    }
    let x1 = lamp(&mut h, page, "H91", [100.0, 110.0], "2");
    let at = ["Q90", "Q91"].map(|q| [pin(&mut h, page, q, "1"), pin(&mut h, page, q, "2")]);
    let mut line = |from: [f64; 2], to: [f64; 2]| -> WireId {
        serde_json::from_value(run(&mut h, "wire", json!({"points": [from, to], "join": false}))["wire"].clone()).unwrap()
    };
    let feed = line([at[0][0][0], 270.0], at[0][0]);
    line(at[0][1], at[1][0]);
    line(at[1][1], x1);
    run(&mut h, "potential", json!({"wire": feed.hex(), "value": "L1"}));
    let mut cable = |tag: &str, y: f64| -> CableId {
        let k = run(&mut h, "cableslash", json!({"from": [x1[0] - 5.0, y], "to": [x1[0] + 5.0, y], "tag": tag}))["cable"].clone();
        let k: CableId = serde_json::from_value(k).unwrap();
        run(&mut h, "setprop", json!({"cable": k.hex(), "key": "type", "value": "H07RN-F 3G1.5"}));
        k
    };
    let (w89, w90, w91) = (cable("-W89", 255.0), cable("-W90", 210.0), cable("-W91", 145.0));
    run(&mut h, "setprop", json!({"cable": w91.hex(), "key": "length", "value": "40 m"}));
    // Above the first breaker nothing says what the cable carries and how it is fed: typed on it.
    run(&mut h, "setprop", json!({"cable": w89.hex(), "key": "length", "value": "10 m"}));
    run(&mut h, "rating", json!({"cable": w89.hex(), "load": "2", "voltage": "230", "system": "ac1"}));

    let own = run(&mut h, "ratings", json!({"cable": w89.hex()}))["ratings"][0].clone();
    assert_eq!(own["voltdrop"]["shown"], json!("0.2 %"), "{own}");
    // -W90 has no length: what is left out is said, by its name.
    let row = from_supply(&mut h, json!({"cable": w91.hex()}));
    close(&row, 0.24970 + 0.99882);
    assert_eq!((&row["shown"], &row["missing"]), (&json!("at least 1.2 %"), &json!(["-W90 has no volt drop"])));
    show(&mut h, ListsView::Cables);
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    let l = h.state_mut().dialogs.reports.as_mut().unwrap();
    let k = l.cables.ids.iter().position(|c| *c == w91).unwrap();
    l.cables.table.selection.set([k]);
    h.run_steps(8);
    assert!(h.query_by_label_contains("From the supply: at least 1.2 % -W90 not counted").is_some(), "the panel says so too");

    run(&mut h, "setprop", json!({"cable": w90.hex(), "key": "length", "value": "20 m"}));
    let row = from_supply(&mut h, json!({"cable": w91.hex()}));
    close(&row, 1.74793);
    assert_eq!((&row["shown"], &row["missing"]), (&json!("1.7 %"), &json!([])));
    close(&from_supply(&mut h, json!({"cable": w90.hex()})), 0.24970 + 0.49941);
    let load = run(&mut h, "power", json!({"source": "-Q91"}))["loads"][0].clone();
    assert_eq!((&load["device"], &load["from_supply"]), (&json!("-H91"), &row), "the load has the same");
    h.run_steps(8);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("from-supply.png"));
    }
    assert!(h.query_by_label_contains("From the supply: 1.7 %").is_some(), "the panel follows the length");
}

/// The 24 V side starts at 0 at -G01's output: what drops on its mains side is not in it.
#[test]
fn the_drop_starts_again_at_a_power_supply() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    draws(&mut h, "K01", Some("0.2"));
    draws(&mut h, "H01", Some("0.3"));
    let mains = wire_at(&mut h, "Q02:2", "G01:L");
    length(&mut h, mains, Some("50"));
    run(&mut h, "rating", json!({"wire": mains.hex(), "load": "2"}));
    let control = wire_at(&mut h, "Q03:2", "S01:11");
    length(&mut h, control, Some("10"));
    // 2 × 47.86 Ω/km × 0.5 A × 10 m / 1000 = 0.4786 V; of 24 V, 1.99417 %. The wire from -G01 has no length yet.
    let row = from_supply(&mut h, json!({"wire": control.hex()}));
    close(&row, 1.99417);
    assert_eq!((&row["shown"], &row["missing"]), (&json!("at least 2.0 %"), &json!(["a wire on the way has no volt drop"])));
}
