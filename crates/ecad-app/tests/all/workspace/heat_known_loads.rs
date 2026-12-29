//! Heat that rests on the loads whose current is known only, on the demo (docs/user/power.md, "Heat"): the card, the
//! table and its CSV, Properties, the location's temperature and Checks say `at least`, find what is over already, and say
//! so when the check cannot be made.
//!
//! -G01, 5 A, feeds the lamp -H02, and through -Q03 the coil -K01 and the lamp -H01. It gives off 40 W at its rated load.

use ecad_app::shell::ListsView;
use ecad_model::PageId;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;
use crate::wires::known_loads::{of, source};
use crate::wires::power_lines::painted;
use crate::wires::rating::{H, show};
use crate::wires::volt_drop::{all_supplies, demo, device, draws, run};

/// The demo's enclosure with its heat sources.
fn heat(h: &mut H) -> (Value, Value) {
    let r = run(h, "heat", json!({"enclosure": "+CP1"}));
    let g = r["sources"].as_array().unwrap().iter().find(|s| s["device"] == "-G01").unwrap_or_else(|| panic!("-G01 in {r}")).clone();
    (r["enclosures"][0].clone(), g)
}

#[test]
fn heat_from_the_known_loads_only_says_so() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    all_supplies(&mut h);
    let g = device(&mut h, "G01");
    for (key, v) in [("heat_loss", "40"), ("location", "+CP1")] {
        run(&mut h, "setprop", json!({"device": g.hex(), "key": key, "value": v}));
    }
    // Its capacity is 5 W/K × (40 − 30) K = 50 W.
    run(&mut h, "enclosure", json!({"location": "+CP1", "ambient": 30, "inside_limit": 40, "transfer": "5 W/K"}));
    draws(&mut h, "K01", Some("1.5"));

    // 2 A known of 5 A, 0.5 A of them the PLC's side: 40 W × 2 / 5 = 16 W, and the lamps add to it. 30 + 16 / 5 = 33.2 °C.
    let (card, row) = heat(&mut h);
    assert_eq!((card["heat_loss"].as_f64(), card["at_least"].as_bool()), (Some(16.0), Some(true)), "{card}");
    assert_eq!((row["heat_loss"].as_f64(), row["at_least"].as_bool()), (Some(16.0), Some(true)), "{row}");
    assert_eq!(card["check"], json!("no load data"), "within its capacity proves nothing: {card}");
    let said = of(&mut h, "heat-load-missing", "+CP1");
    assert!(matches!(said.as_slice(), [r] if r.contains("at least 16 W") && r.contains("not checked against its capacity of 50 W")), "{said:?}");

    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    show(&mut h, ListsView::Power);
    let at = h.query_all_by_label("Heat").find(|n| n.accesskit_node().role() == egui::accesskit::Role::Tab).unwrap().rect().center();
    crate::common::click(&mut h, at);
    h.run_steps(4);
    let e = h.state().dialogs.reports.as_ref().unwrap().power.cards[0].0;
    h.state_mut().dialogs.reports.as_mut().unwrap().power.select_enclosure(e);
    h.run_steps(8);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("pan26.png"));
    }
    for words in ["at least 16 W", "at least 33.2 \u{b0}C", "known loads only"] {
        assert!(painted(&h, words), "{words} in the window");
    }
    let csv = h.state().dialogs.reports.as_ref().unwrap().power.csv();
    assert!(csv.lines().any(|l| l.contains("-G01") && l.contains("at least 16 W") && l.contains("known loads only")), "{csv}");

    // Its capacity is 1 W/K × 10 K = 10 W: over by the coil alone, whatever the lamps draw.
    run(&mut h, "enclosure", json!({"location": "+CP1", "transfer": "1 W/K"}));
    let over = of(&mut h, "heat-over", "+CP1");
    assert!(matches!(over.as_slice(), [r] if r.contains("heat loss is at least 16 W") && r.contains("capacity is 10 W")), "{over:?}");
    assert!(of(&mut h, "heat-load-missing", "+CP1").is_empty(), "found over, so checked");

    // Every current known: 2 + 0.3 + 0.2 = 2.5 A of 5 A, 20 W, said as it is.
    run(&mut h, "enclosure", json!({"location": "+CP1", "transfer": "5 W/K"}));
    draws(&mut h, "H01", Some("0.3"));
    draws(&mut h, "H02", Some("0.2"));
    let (card, row) = heat(&mut h);
    assert_eq!((card["heat_loss"].as_f64(), card["at_least"].as_bool(), row["at_least"].as_bool()), (Some(20.0), Some(false), Some(false)));
    assert_eq!(card["check"], json!("ok"), "{card}");
    assert!(of(&mut h, "heat-load-missing", "+CP1").is_empty());
}

/// A breaker with no rating has no share of it to scale its heat loss by: it counts in full, so nothing is left out.
#[test]
fn a_loss_counted_at_rated_is_whole() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    let q = device(&mut h, "Q03");
    for (key, v) in [("heat_loss", "3"), ("location", "+CP1")] {
        run(&mut h, "setprop", json!({"device": q.hex(), "key": key, "value": v}));
    }
    let r = run(&mut h, "heat", json!({"enclosure": "+CP1"}));
    let row = r["sources"].as_array().unwrap().iter().find(|s| s["device"] == "-Q03").unwrap();
    assert_eq!((row["heat_loss"].as_f64(), row["at_least"].as_bool()), (Some(3.0), Some(false)), "{row}");
}

/// A supply derated by an inside temperature that rests on the known loads only: it may give less, and says so.
#[test]
fn a_supply_derated_by_such_a_temperature_gives_at_most() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    all_supplies(&mut h);
    let g = device(&mut h, "G01");
    for (key, v) in [("heat_loss", "40"), ("location", "+CP1"), ("derating", "30C 5%/K")] {
        run(&mut h, "setprop", json!({"device": g.hex(), "key": key, "value": v}));
    }
    run(&mut h, "enclosure", json!({"location": "+CP1", "ambient": 30, "inside_limit": 60, "transfer": "5 W/K"}));
    // With the 0.5 A of the PLC's side, 2.5 A.
    for (tag, amps) in [("K01", "1.5"), ("H01", "0.3"), ("H02", "0.2")] {
        draws(&mut h, tag, Some(amps));
    }
    let g01 = |h: &mut H| source(h, "-G01");

    // All known: 2.5 A of 5 A, 20 W, 30 + 20 / 5 = 34 °C, and 5 A × (1 − 4 × 5 %) = 4 A.
    let whole = g01(&mut h);
    assert_eq!((whole["capacity"].as_f64(), whole["capacity_at_most"].as_bool(), whole["check"].as_str()), (Some(4.0), Some(false), Some("ok")));

    // Another supply in the enclosure feeds a load not known: -G01's own loads are known, but not how warm it stands.
    let page: PageId = serde_json::from_value(run(&mut h, "newpage", json!({"title": "More"}))["page"].clone()).unwrap();
    run(&mut h, "openpage", json!({"page": page.hex()}));
    run(&mut h, "place", json!({"symbol": "mcb1", "at": [100.0, 200.0], "tag": "Q94"}));
    let from = pin(&mut h, page, "Q94", "2");
    for (tag, x, amps) in [("H93", 100.0, Some("0.6")), ("H94", 140.0, None)] {
        run(&mut h, "place", json!({"symbol": "lamp", "at": [x, 150.0], "tag": tag}));
        let to = pin(&mut h, page, tag, "X1");
        run(&mut h, "wire", json!({"points": [from, [to[0], from[1]], to]}));
        draws(&mut h, tag, amps);
    }
    let q = device(&mut h, "Q94");
    for (key, v) in [("heat_loss", "0.1"), ("location", "+CP1"), ("rating", "C6")] {
        run(&mut h, "setprop", json!({"device": q.hex(), "key": key, "value": v}));
    }
    let row = g01(&mut h);
    assert_eq!((row["at_least"].as_bool(), row["capacity_at_most"].as_bool()), (Some(false), Some(true)), "{row}");
    assert_eq!(row["check"], json!("no load data"), "within what its capacity is at most proves nothing: {row}");
    let said = of(&mut h, "power-load-missing", "-G01");
    assert!(matches!(said.as_slice(), [r] if r.contains("draw 2.5 A") && r.contains("at most 4 A")), "{said:?}");

    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    show(&mut h, ListsView::Power);
    h.state_mut().dialogs.reports.as_mut().unwrap().power.select_device(g);
    h.run_steps(8);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("pan27.png"));
    }
    for words in ["at most 4 A", "at least 34 \u{b0}C"] {
        assert!(painted(&h, words), "{words} in the window");
    }

    // Over what its capacity is at most is over, whatever the lamp draws.
    draws(&mut h, "K01", Some("4.2"));
    let over = of(&mut h, "power-over", "-G01");
    assert!(matches!(over.as_slice(), [r] if r.contains("its capacity is at most")), "{over:?}");

    // Below the start of its derating too: it may be warmer than that.
    draws(&mut h, "K01", Some("2"));
    run(&mut h, "setprop", json!({"device": g.hex(), "key": "derating", "value": "50C 5%/K"}));
    let row = g01(&mut h);
    assert_eq!((row["capacity"].as_f64(), row["capacity_at_most"].as_bool()), (Some(5.0), Some(true)), "{row}");

    // The lamp's current known: all of it is.
    draws(&mut h, "H94", Some("0.1"));
    assert_eq!(g01(&mut h)["check"], json!("ok"));
    assert!(of(&mut h, "power-load-missing", "-G01").is_empty());
}
