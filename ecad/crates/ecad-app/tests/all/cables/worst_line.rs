//! The volt drop of a cable with three lines and a neutral that feeds single-phase loads, on a page added to the demo
//! (docs/user/circuits.md, "Volt drop"): by its worst line, with what comes back in the neutral.
//!
//! The breaker -Q90, on L1, L2, L3, feeds the cable -W90; past it the three-pole breaker -Q91 feeds a lamp from each line
//! to N. The neutral runs in the cable.
//!
//! **Every resistance here is made up**: 12 Ω/km for 1.5 mm² at 20 °C, 14.358 Ω/km at 70 °C. The cable is 20 m, so each
//! conductor is 14.358 × 20 / 1000 = 0.28716 Ω.

use ecad_app::shell::ListsView;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::{CableId, PageId};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::doc;
use crate::wires::rating::{H, show};
use crate::wires::volt_drop::{all_supplies, close, demo, device, draws, rows, run, supplies};
use crate::wires::ways_to_a_load::lamp;

pub(crate) fn pin(h: &mut H, page: PageId, tag: &str, label: &str) -> [f64; 2] {
    let c = device(h, tag);
    let d = doc(h);
    let at = d.connection_points_of(c).filter(|(_, p)| p.label.as_deref() == Some(label)).find_map(|(t, _)| connection_point_position(&d, page, t));
    at.map(|p| [p.x, p.y]).unwrap_or_else(|| panic!("{tag}:{label}"))
}

pub(crate) fn wire(h: &mut H, points: &[[f64; 2]], potential: Option<&str>) {
    let v = run(h, "wire", json!({"points": points, "join": false}));
    if let Some(p) = potential {
        run(h, "potential", json!({"wire": v["wire"], "value": p}));
    }
}

const OUT: [&str; 3] = ["2", "4", "6"];
const IN: [&str; 3] = ["1", "3", "5"];

/// The page and its cable; the lamps -H91 to -H93 draw nothing known yet. With `named`, the wires in the cable are given
/// the potentials `L1`, `L2`, `L3` themselves; else they are only traced back to them, through -Q90.
pub(crate) fn board(h: &mut H, named: bool) -> (PageId, CableId) {
    board_on(h, named, ["L1", "L2", "L3"])
}

/// [`board`] on the lines `lines`.
pub(crate) fn board_on(h: &mut H, named: bool, lines: [&str; 3]) -> (PageId, CableId) {
    all_supplies(h);
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Lighting"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    let mut place = |symbol: &str, at: [f64; 2], tag: Option<&str>| {
        let mut p = json!({"symbol": symbol, "at": at});
        if let Some(t) = tag {
            p["tag"] = json!(t);
        }
        run(h, "place", p);
    };
    place("mcb3", [100.0, 240.0], Some("Q90"));
    place("mcb3", [100.0, 180.0], Some("Q91"));
    // The neutral's two ends.
    place("terminal_block", [140.0, 230.0], None);
    place("terminal_block", [140.0, 190.0], None);
    wire(h, &[[140.0, 230.0], [140.0, 190.0]], Some("N"));
    let mut incoming: Option<Value> = None;
    for i in 0..3 {
        let (top, line) = (pin(h, page, "Q90", IN[i]), lines[i]);
        let up = [top[0], 265.0];
        // The three on one strip.
        let mut terminal = json!({"symbol": "terminal_block", "at": up});
        if let Some(strip) = &incoming {
            terminal["device"] = strip.clone();
        }
        let placed = run(h, "place", terminal);
        incoming.get_or_insert_with(|| placed["device"].clone());
        wire(h, &[up, top], Some(line));
        let (a, b) = (pin(h, page, "Q90", OUT[i]), pin(h, page, "Q91", IN[i]));
        wire(h, &[a, b], named.then_some(line));
        // Each lamp under its own pole, lower than the one before.
        let from = pin(h, page, "Q91", OUT[i]);
        let tag = format!("H9{}", i + 1);
        run(h, "place", json!({"symbol": "lamp", "at": [from[0], 145.0 - 35.0 * i as f64], "tag": tag}));
        let (x1, x2) = (pin(h, page, &tag, "X1"), pin(h, page, &tag, "X2"));
        wire(h, &[from, x1], None);
        let down = [x2[0] - 40.0, x2[1] - 4.0];
        run(h, "place", json!({"symbol": "terminal_block", "at": down}));
        wire(h, &[x2, [x2[0], down[1]], down], Some("N"));
    }
    let x = pin(h, page, "Q90", OUT[0])[0];
    let k: CableId =
        serde_json::from_value(run(h, "cableslash", json!({"from": [x - 4.0, 210.0], "to": [144.0, 210.0], "tag": "-W90"}))["cable"].clone())
            .unwrap();
    assert_eq!(doc(h).cables()[&k].cores.iter().filter(|c| c.wire().is_some()).count(), 4, "three lines and the neutral");
    for (key, v) in [("type", "H07RN-F 5G1.5"), ("length", "20 m")] {
        run(h, "setprop", json!({"cable": k.hex(), "key": key, "value": v}));
    }
    (page, k)
}

pub(crate) fn lamps(h: &mut H, amps: [&str; 3]) {
    for (tag, a) in ["H91", "H92", "H93"].into_iter().zip(amps) {
        draws(h, tag, Some(a));
    }
}

fn rating(h: &mut H, k: CableId) -> Value {
    run(h, "ratings", json!({"cable": k.hex()}))["ratings"][0].clone()
}

/// Volts, shown, line and supply; a missing figure is said.
fn drop_of(h: &mut H, k: CableId) -> (f64, String, Option<String>, String) {
    let r = rating(h, k);
    let v = &r["voltdrop"];
    let volts = v["volts"].as_f64().unwrap_or_else(|| panic!("a figure: {r}"));
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    (volts, s(&v["shown"]), v["line"].as_str().map(str::to_string), s(&v["supply"]))
}

#[test]
fn a_cable_with_single_phase_loads_goes_by_its_worst_line() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let (_, k) = board(&mut h, false);
    lamps(&mut h, ["4", "10", "1"]);
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    show(&mut h, ListsView::Cables);
    let l = h.state_mut().dialogs.reports.as_mut().unwrap();
    let at = l.cables.ids.iter().position(|c| *c == k).unwrap();
    l.cables.table.selection.set([at]);
    h.run_steps(8);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("wir48.png"));
    }
    // The lines carry 4, 10 and 1 A, each through its own pole of -Q91. The neutral: √(16 + 100 + 1 − 40 − 10 − 4) =
    // √63 = 7.93725 A. L2 is the worst: (10 + 7.93725) A × 0.28716 Ω = 5.15086 V; of 230 V, 2.239 %.
    let (volts, shown, line, supply) = drop_of(&mut h, k);
    close(volts, 5.15086);
    assert_eq!((shown.as_str(), line.as_deref(), supply.as_str()), ("2.2 %", Some("L2"), "400/230 V 3~"));
    let r = rating(&mut h, k);
    assert_eq!(r["load"]["amps"].as_f64(), Some(10.0), "the load is the most loaded line's, not all three together: {r}");
    assert!(h.query_by_label("Worst line: L2 10 A, neutral 7.94 A").is_some(), "the panel names the line");

    // One lamp alone is a single-phase circuit: out and back, 2 × 10 A × 0.28716 Ω = 5.7432 V; of 230 V, 2.497 %.
    // The others are known to draw next to nothing (1 mA each): √(100 + 2e-6 − 0.02 − 1e-6) = 9.999 A come back.
    lamps(&mut h, ["0.001", "10", "0.001"]);
    let (volts, shown, line, _) = drop_of(&mut h, k);
    assert!((volts - 5.7432).abs() < 1e-3, "{volts}");
    assert_eq!((shown.as_str(), line.as_deref()), ("2.5 %", Some("L2")));

    // The same on every line: nothing comes back in the neutral, and it is the balanced three-phase figure:
    // √3 × 10 A × 0.28716 Ω = 4.97376 V; of 400 V, 1.243 %.
    lamps(&mut h, ["10", "10", "10"]);
    let (volts, shown, line, supply) = drop_of(&mut h, k);
    close(volts, 4.97376);
    assert_eq!((shown.as_str(), line, supply.as_str()), ("1.2 %", None, "400 V 3~"));

    // At 50 m the 4, 10 and 1 A drop 2.5 times as much, 12.877 V, 5.599 %: over 5 %, and the row names the line.
    lamps(&mut h, ["4", "10", "1"]);
    run(&mut h, "setprop", json!({"cable": k.hex(), "key": "length", "value": "50 m"}));
    let over = rows(&mut h, "voltdrop-over");
    assert!(matches!(over.as_slice(), [r] if r.contains("-W90 drops 5.6 % at 10 A in L2; limit 5 %")), "{over:?}");

    // 16 A typed on the cable, on whichever line: as much counted in the neutral, 32 A × 0.7179 Ω = 22.9728 V; 9.99 %.
    run(&mut h, "rating", json!({"cable": k.hex(), "load": 16}));
    let (volts, shown, line, _) = drop_of(&mut h, k);
    close(volts, 22.9728);
    assert_eq!((shown.as_str(), line), ("10.0 %", None));
}

/// The lines' own potentials on the cable's cores: the same figure. As a balanced load it would read too low.
#[test]
fn a_cable_on_named_lines_goes_by_its_worst_line_too() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (_, k) = board(&mut h, true);
    lamps(&mut h, ["4", "10", "1"]);
    // As above: (10 + √63) A × 0.28716 Ω = 5.15086 V of 230 V.
    let (volts, _, line, supply) = drop_of(&mut h, k);
    close(volts, 5.15086);
    assert_eq!((line.as_deref(), supply.as_str()), (Some("L2"), "400/230 V 3~"));
}

/// Only -H92's 10 A known: another lamp can take the neutral's current away, so `at least` counts the line alone.
/// 50 m: √3 × 10 A × 0.7179 Ω = 12.4344 V of 400 V, 3.109 %: within 5 %, so no figure. At 100 m, 6.217 %: over.
#[test]
fn the_known_loads_alone_count_no_neutral() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (_, k) = board(&mut h, false);
    draws(&mut h, "H92", Some("10"));
    run(&mut h, "setprop", json!({"cable": k.hex(), "key": "length", "value": "50 m"}));
    assert_eq!(rating(&mut h, k)["voltdrop"], Value::Null);
    run(&mut h, "setprop", json!({"cable": k.hex(), "key": "length", "value": "100 m"}));
    let (volts, shown, ..) = drop_of(&mut h, k);
    close(volts, 24.8688);
    assert_eq!(shown, "at least 6.2 %");
}

/// A supply with no line-to-neutral voltage typed gives no figure for loads to the neutral, and says what to type.
#[test]
fn the_line_to_neutral_voltage_is_asked_for() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (_, k) = board(&mut h, false);
    lamps(&mut h, ["4", "10", "1"]);
    let mut table = run(&mut h, "wiresettings", json!({}))["potentials"].clone();
    for r in table.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["name"].as_str().is_some_and(|n| ["L1", "L2", "L3"].contains(&n)) {
            r.insert("supply".into(), json!("400 V 3~"));
        }
    }
    run(&mut h, "wiresettings", json!({"potentials": table}));
    let r = rating(&mut h, k);
    assert_eq!(r["no_voltdrop"], json!(["neutral_voltage"]), "{r}");
}

/// Split phase, 120/240 V: the cable feeds 10 A from L1 and 4 A from L2 to N, and 6 A between the two lines. L1 carries 16 A
/// and L2 10 A; the neutral 10 − 4 = 6 A. L1 is the worst: (16 + 6) A × 0.28716 Ω = 6.31752 V of 120 V, 5.265 %. (Between the
/// lines: (16 + 10) A × 0.28716 Ω = 7.46616 V of 240 V, 3.111 %.)
#[test]
fn a_split_phase_cable_goes_by_its_worst_line() {
    let (_tmp, mut h) = demo(Deltas::default());
    supplies(&mut h, &[("L1", "120/240 V 1~"), ("L2", "120/240 V 1~")]);
    let page: PageId = serde_json::from_value(run(&mut h, "newpage", json!({"title": "Split phase"}))["page"].clone()).unwrap();
    run(&mut h, "openpage", json!({"page": page.hex()}));
    let mut lines = Vec::new();
    for (tag, x, line, load, amps) in [("Q90", 100.0, "L1", "H91", "10"), ("Q91", 130.0, "L2", "H92", "4")] {
        run(&mut h, "place", json!({"symbol": "mcb1", "at": [x, 240.0], "tag": tag}));
        let (top, foot) = (pin(&mut h, page, tag, "1"), pin(&mut h, page, tag, "2"));
        let up = [top[0], 265.0];
        run(&mut h, "place", json!({"symbol": "terminal_block", "at": up}));
        wire(&mut h, &[up, top], Some(line));
        let live = lamp(&mut h, page, load, [foot[0], 150.0], amps);
        wire(&mut h, &[foot, live], None);
        lines.push(live);
    }
    for y in [215.0, 185.0] {
        run(&mut h, "place", json!({"symbol": "terminal_block", "at": [160.0, y]}));
    }
    wire(&mut h, &[[160.0, 215.0], [160.0, 185.0]], Some("N"));
    let k = run(&mut h, "cableslash", json!({"from": [95.0, 200.0], "to": [165.0, 200.0], "tag": "-W90"}))["cable"].clone();
    let k: CableId = serde_json::from_value(k).unwrap();
    for (key, v) in [("type", "H07RN-F 5G1.5"), ("length", "20 m")] {
        run(&mut h, "setprop", json!({"cable": k.hex(), "key": key, "value": v}));
    }
    run(&mut h, "place", json!({"symbol": "lamp", "at": [200.0, 150.0], "tag": "H93"}));
    draws(&mut h, "H93", Some("6"));
    for (from, to, y) in [(lines[0], "X1", 172.0), (lines[1], "X2", 130.0)] {
        let to = pin(&mut h, page, "H93", to);
        // Round the lamps, each side by its own way.
        let side = if y > 150.0 { from[0] } else { from[0] + 12.0 };
        wire(&mut h, &[from, [side, from[1]], [side, y], [to[0], y], to], None);
    }
    let (volts, shown, line, supply) = drop_of(&mut h, k);
    close(volts, 6.31752);
    assert_eq!((shown.as_str(), line.as_deref(), supply.as_str()), ("5.3 %", Some("L1"), "120/240 V 1~"));
    assert_eq!(rating(&mut h, k)["voltdrop"]["neutral"].as_f64(), Some(6.0));
}
