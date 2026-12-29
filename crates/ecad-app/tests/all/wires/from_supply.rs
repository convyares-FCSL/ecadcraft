//! The volt drop added up from the supply (docs/user/circuits.md, "From the supply").
//!
//! **Every resistance here is made up**, as in [`super::volt_drop`]: 14.358 Ω/km for 1.5 mm² at 70 °C.

use ecad_app::shell::ListsView;
use ecad_model::{CableId, PageId, WireId};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use super::rating::{H, show};
use super::volt_drop::{all_supplies, demo, device, draws, length, run, wire as wire_at};
use super::ways_to_a_load::lamp;
use crate::cables::worst_line::{board_on, lamps, pin};
use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::doc;

fn from_supply(h: &mut H, what: Value) -> Value {
    run(h, "ratings", what)["ratings"][0]["from_supply"].clone()
}

/// The wire on point `at` (`Q90:1`).
fn above(h: &mut H, at: &str) -> WireId {
    let (tag, label) = at.split_once(':').unwrap();
    let c = device(h, tag);
    let d = doc(h);
    let point = d.connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some(label)).unwrap().0;
    *d.wires().iter().find(|(_, w)| w.ends.contains(&point)).unwrap().0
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
        run(&mut h, "setprop", json!({"cable": k.hex(), "key": "cable_type", "value": "H07RN-F 3G1.5"}));
        k
    };
    let (w89, w90, w91) = (cable("-W89", 255.0), cable("-W90", 210.0), cable("-W91", 145.0));
    run(&mut h, "setprop", json!({"cable": w91.hex(), "key": "length", "value": "40 m"}));
    // Above the first breaker nothing says what the cable carries and how it is fed: typed on it.
    run(&mut h, "setprop", json!({"cable": w89.hex(), "key": "length", "value": "10 m"}));
    run(&mut h, "rating", json!({"cable": w89.hex(), "current_drawn": "2", "voltage": "230", "system": "ac1"}));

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
    // On the wire from -G01 too, past -Q03.
    draws(&mut h, "H02", Some("0.3"));
    let mains = wire_at(&mut h, "Q02:2", "G01:L");
    length(&mut h, mains, Some("50"));
    run(&mut h, "rating", json!({"wire": mains.hex(), "current_drawn": "2"}));
    let control = wire_at(&mut h, "Q03:2", "S01:11");
    length(&mut h, control, Some("10"));
    // 2 × 47.86 Ω/km × 0.5 A × 10 m / 1000 = 0.4786 V; of 24 V, 1.99417 %. The wire from -G01 has no length yet.
    let row = from_supply(&mut h, json!({"wire": control.hex()}));
    close(&row, 1.99417);
    assert_eq!((&row["shown"], &row["missing"]), (&json!("at least 2.0 %"), &json!(["1 panel wire has no length"])));
}

/// The lamps' page on a supply of its own, `2L1` to `2L3`: the demo's `L1` comes in at another place.
fn own_supply(h: &mut H) -> (PageId, CableId) {
    let mut rows = run(h, "wiresettings", json!({}))["potentials"].clone();
    for r in rows.as_array_mut().unwrap() {
        r.as_object_mut().unwrap().retain(|_, v| !v.is_null());
    }
    let more = ["2L1", "2L2", "2L3"]
        .map(|name| json!({"name": name, "prefix": "", "kind": "dc_plus", "supply": "400/230 V 3~ 50 Hz", "wire_type": "Panel wire"}));
    rows.as_array_mut().unwrap().extend(more);
    run(h, "wiresettings", json!({"potentials": rows}));
    board_on(h, false, ["2L1", "2L2", "2L3"])
}

/// Single-phase lamps of 4, 10 and 1 A on L1, L2 and L3 past -Q91 and -Q90 ([`own_supply`]), with the incoming cable -W89 (10 m) and the
/// same cable -W90 (20 m) after -Q90. Nothing is typed on -W89 but its length: Power gives it 4, 10 and 1 A and the neutral
/// √63 = 7.93725 A, so L2 drops (10 + 7.93725) A × 14.358 Ω/km × 10 m / 1000 = 2.57543 V; of 230 V, 1.11975 %. -W90 is twice
/// as long: 2.23950 %. Together 3.35925 %.
#[test]
fn a_cable_above_the_first_breaker_is_worked_out_line_by_line() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, w90) = own_supply(&mut h);
    lamps(&mut h, ["4", "10", "1"]);
    let x = pin(&mut h, page, "Q90", "1")[0];
    let k = run(&mut h, "cableslash", json!({"from": [x - 4.0, 256.0], "to": [x + 24.0, 256.0], "tag": "-W89"}))["cable"].clone();
    let w89: CableId = serde_json::from_value(k).unwrap();
    run(&mut h, "cableedit", json!({"cable": w89.hex(), "set": {"cable_type": "H07RN-F 5G1.5", "length": "10 m"}}));
    let own = run(&mut h, "ratings", json!({"cable": w89.hex()}))["ratings"][0].clone();
    assert_eq!((&own["current_drawn"]["amps"], &own["current_drawn"]["from"]), (&json!(10.0), &json!("power")), "{own}");
    assert_eq!((&own["voltdrop"]["line"], &own["voltdrop"]["supply"]), (&json!("2L2"), &json!("400/230 V 3~")), "{own}");
    let row = from_supply(&mut h, json!({"cable": w90.hex()}));
    close(&row, 3.35925);
    assert_eq!((&row["shown"], &row["cables"], &row["missing"]), (&json!("3.4 %"), &json!(2), &json!([])));
}

/// The same feeds as panel wires, from one terminal strip to -Q90. L2's own wire (10 m, 1.5 mm²) drops as the cable's line
/// did: (10 + 7.93725) A × 0.14358 Ω = 2.57543 V. L1's: (4 + 7.93725) A × 0.14358 Ω = 1.71395 V. With no length on them the sum
/// says how many panel wires that is, and that the cable is in it.
#[test]
fn a_panel_wire_above_the_first_breaker_goes_by_its_own_line() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (_, w90) = own_supply(&mut h);
    lamps(&mut h, ["4", "10", "1"]);
    for pole in ["Q90:1", "Q90:3", "Q90:5"] {
        let w = above(&mut h, pole);
        run(&mut h, "setprop", json!({"wire": w.hex(), "key": "size", "value": "1.5"}));
    }
    let row = from_supply(&mut h, json!({"cable": w90.hex()}));
    close(&row, 2.23950);
    assert_eq!((&row["cables"], &row["missing"]), (&json!(1), &json!(["1 panel wire has no length"])), "{row}");
    for (pole, line, volts) in [("Q90:3", "2L2", 2.57543), ("Q90:1", "2L1", 1.71395)] {
        let w = above(&mut h, pole);
        length(&mut h, w, Some("10"));
        let r = run(&mut h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone();
        assert_eq!(r["voltdrop"]["line"], json!(line), "{r}");
        crate::wires::volt_drop::close(r["voltdrop"]["volts"].as_f64().unwrap(), volts);
    }
}

/// The cable -W95 (20 m) goes from the breaker -Q92 out to the push button -S95 and comes back in the same cable. The lamp
/// -H95 of 2 A is where it started, its neutral not in the cable. The current goes 20 m out and 20 m back:
/// 14.358 Ω/km × 2 A × (20 + 20) m / 1000 = 1.14864 V; of 230 V, 0.49941 %. That is the cable's own figure, once.
#[test]
fn a_cable_out_to_a_button_and_back_counts_once() {
    let (_tmp, mut h) = demo(Deltas::default());
    let own = button_and_lamp(&mut h, false);
    close(&own["voltdrop"], 0.49941);
    close(&own["from_supply"], 0.49941);
}

/// The same, with the lamp at the far end of the cable, its line and its neutral in it: 20 m four times,
/// 14.358 Ω/km × 2 A × 80 m / 1000 = 2.29728 V; of 230 V, 0.99882 %.
#[test]
fn a_load_past_the_button_at_the_far_end_counts_the_cable_twice() {
    let (_tmp, mut h) = demo(Deltas::default());
    let own = button_and_lamp(&mut h, true);
    close(&own["voltdrop"], 0.49941);
    close(&own["from_supply"], 0.99882);
}

/// The button, its cable and the lamp at the `far` end of the cable or at the near one; what `ratings` says of the cable.
fn button_and_lamp(h: &mut H, far: bool) -> Value {
    let (page, out) = super::ways_to_a_load::page(h);
    let [top, bottom] = super::ways_to_a_load::contact(h, page, "S95", [out[0], out[1] - 60.0]);
    let x1 = lamp(h, page, "H95", [140.0, out[1] - 60.0], "2");
    let (at, above, back) = (out[1] - 20.0, out[1] - 5.0, out[0] + 30.0);
    run(h, "place", json!({"symbol": "terminal_block", "at": [back, above]}));
    let mut line = |points: &[[f64; 2]]| super::ways_to_a_load::line(h, points, None).unwrap();
    // The cable is crossed at `at`; the line comes back up through it to a terminal, and goes from there to the lamp.
    line(&[out, top]);
    let low = bottom[1] - 5.0;
    line(&[bottom, [bottom[0], low], [back, low], [back, above]]);
    line(&[[back, above], [x1[0], above], x1]);
    let mut right = back + 5.0;
    if far {
        let x2 = pin(h, page, "H95", "X2");
        let (down, up) = ([x2[0], x2[1] - 15.0], [x1[0] + 30.0, above]);
        run(h, "place", json!({"symbol": "terminal_block", "at": up}));
        super::ways_to_a_load::line(h, &[down, [up[0], down[1]], up], Some("N"));
        right = up[0] + 5.0;
    }
    let k = run(h, "cableslash", json!({"from": [out[0] - 5.0, at], "to": [right, at], "tag": "-W95"}))["cable"].clone();
    run(h, "cableedit", json!({"cable": k, "set": {"cable_type": "H07RN-F 5G1.5", "length": "20 m"}}));
    run(h, "ratings", json!({"cable": k}))["ratings"][0].clone()
}

/// The line goes from the breaker -Q92 out to the button -S95 in the cable -W95 (20 m) and comes back to the terminal strip
/// -X92 in the cable -W96 (40 m); the lamp -H95 of 2 A is at the strip, its neutral in neither cable. The current goes 20 m
/// out and 40 m back: 14.358 Ω/km × 2 A × (20 + 40) m / 1000 = 1.72296 V; of 230 V, 0.74911 %. That is half of each
/// cable's own figure, 0.49941 % and 0.99882 %. With no locations, or with the strip somewhere else than the breaker, -W96
/// goes on to another place, and each counts in full: 1.49823 %.
#[test]
fn out_in_one_cable_and_back_in_another_counts_one_way_of_each() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, out) = super::ways_to_a_load::page(h);
    let [top, bottom] = super::ways_to_a_load::contact(h, page, "S95", [out[0], out[1] - 60.0]);
    let x1 = lamp(h, page, "H95", [140.0, out[1] - 60.0], "2");
    let (at, above, back) = (out[1] - 20.0, out[1] - 5.0, out[0] + 30.0);
    run(h, "place", json!({"symbol": "terminal_block", "at": [back, above], "tag": "X92"}));
    let low = bottom[1] - 5.0;
    for points in [vec![out, top], vec![bottom, [bottom[0], low], [back, low], [back, above]], vec![[back, above], [x1[0], above], x1]] {
        super::ways_to_a_load::line(h, &points, None).unwrap();
    }
    let [w95, w96] = [("-W95", out[0], "20 m"), ("-W96", back, "40 m")].map(|(tag, x, length)| {
        let k = run(h, "cableslash", json!({"from": [x - 5.0, at], "to": [x + 5.0, at], "tag": tag}))["cable"].clone();
        run(h, "cableedit", json!({"cable": k, "set": {"cable_type": "H07RN-F 3G1.5", "length": length}}));
        k
    });
    let own = |h: &mut H, k: &Value| run(h, "ratings", json!({"cable": k}))["ratings"][0].clone();
    close(&own(h, &w96)["from_supply"], 1.49823);
    let put = |h: &mut H, tag: &str, location: &str| {
        let d = device(h, tag);
        run(h, "setprop", json!({"device": d.hex(), "key": "location", "value": location}));
    };
    for (tag, location) in [("Q92", "+CP1"), ("S95", "+FIELD"), ("X92", "+YARD")] {
        put(h, tag, location);
    }
    close(&own(h, &w96)["from_supply"], 1.49823);
    put(h, "X92", "+CP1");
    let (out, back) = (own(h, &w95), own(h, &w96));
    close(&back["from_supply"], 0.74911);
    close(&out["from_supply"], 0.49941);
    close(&out["voltdrop"], 0.49941);
    close(&back["voltdrop"], 0.99882);
}
