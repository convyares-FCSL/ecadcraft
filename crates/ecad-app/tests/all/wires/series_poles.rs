//! A load fed through two or three poles of one device in series, on a page added to the demo (docs/user/circuits.md,
//! "Current from Power"): the usual way to break DC, or a single-phase load on a three-pole device.

use ecad_model::{PageId, WireId};
use serde_json::json;

use super::known_loads::{of, rated, source};
use super::rating::H;
use super::volt_drop::{all_supplies, demo, draws, run};
use super::ways_to_a_load::{amps, lamp, line};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;

/// A page of its own with the breaker -Q`n`2 (6 A) on 24V, feeding pole 1 of -Q`n`3, a device of three poles of symbol
/// `symbol`; the poles up to `poles` are in series.
struct Series {
    page: PageId,
    n: usize,
    /// Each pole's upper and lower point.
    pins: [[[f64; 2]; 2]; 3],
    /// From the breaker to pole 1, then from pole to pole.
    wires: Vec<WireId>,
}

fn series(h: &mut H, n: usize, symbol: &str, poles: usize) -> Series {
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Poles"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    let (above, device) = (format!("Q{n}2"), format!("Q{n}3"));
    run(h, "place", json!({"symbol": "mcb1", "at": [60.0, 250.0], "tag": above}));
    run(h, "place", json!({"symbol": symbol, "at": [100.0, 190.0], "tag": device}));
    rated(h, &above, Some("C6"));
    let top = pin(h, page, &above, "1");
    let up = [top[0], top[1] + 15.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    line(h, &[up, top], Some("24V"));
    let pins = [["1", "2"], ["3", "4"], ["5", "6"]].map(|p| p.map(|l| pin(h, page, &device, l)));
    let (out, first) = (pin(h, page, &above, "2"), pins[0][0]);
    let mut wires = vec![line(h, &[out, [out[0], first[1] + 15.0], [first[0], first[1] + 15.0], first], None).unwrap()];
    for k in 1..poles {
        let (a, b) = (pins[k - 1][1], pins[k][0]);
        let mid = (a[0] + b[0]) / 2.0;
        wires.push(line(h, &[a, [a[0], a[1] - 6.0], [mid, a[1] - 6.0], [mid, b[1] + 6.0], [b[0], b[1] + 6.0], b], None).unwrap());
    }
    Series { page, n, pins, wires }
}

/// A lamp past the point `from`, to 0V; the wire to it.
fn lamp_from(h: &mut H, page: PageId, from: [f64; 2], tag: &str, at: [f64; 2], amps: &str) -> WireId {
    let x1 = lamp(h, page, tag, at, amps);
    line(h, &[from, [from[0], x1[1] + 8.0], [x1[0], x1[1] + 8.0], x1], None).unwrap()
}

fn runs(h: &mut H, tag: &str) -> (Option<f64>, String) {
    let s = source(h, tag);
    (s["current_drawn"].as_f64(), s["check"].as_str().unwrap_or_default().to_string())
}

/// A lamp of 1 A before the device, one of 2 A between its first two poles, one of 4 A after the last.
fn loads_all_along(h: &mut H, n: usize, symbol: &str, poles: usize, rating: Option<&str>) {
    let s = series(h, n, symbol, poles);
    let out = pin(h, s.page, &format!("Q{n}2"), "2");
    let before = lamp_from(h, s.page, out, &format!("H{n}1"), [40.0, 120.0], "1");
    let between = lamp_from(h, s.page, s.pins[0][1], &format!("H{n}2"), [75.0, 110.0], "2");
    let after = lamp_from(h, s.page, s.pins[poles - 1][1], &format!("H{n}3"), [140.0, 120.0], "4");
    for (w, want) in [(before, 1.0), (between, 2.0), (after, 4.0), (s.wires[0], 6.0)] {
        assert_eq!(amps(h, w), want, "{symbol}, {poles} poles: {w:?} of {:?}", s.wires);
    }
    for w in &s.wires[1..] {
        assert_eq!(amps(h, *w), 4.0, "{symbol}: from pole to pole");
    }
    assert_eq!(runs(h, &format!("-Q{n}2")), (Some(7.0), "over".into()), "{symbol}");
    if rating.is_some() {
        rated(h, &format!("Q{n}3"), rating);
        assert_eq!(runs(h, &format!("-Q{n}3")), (Some(6.0), "above 80 %".into()), "{symbol}: each lamp once");
    }
}

#[test]
fn a_load_through_two_or_three_poles_of_a_breaker_counts_all_the_way_up() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    for (n, (symbol, poles, rating)) in [("mcb3", 2, "C6"), ("mcb3", 3, "C6"), ("mpcb3", 3, "4-6 A")].into_iter().enumerate() {
        loads_all_along(&mut h, n + 6, symbol, poles, Some(rating));
    }
}

#[test]
fn a_load_through_the_poles_of_a_contactor_an_isolator_or_an_overload_relay_counts_all_the_way_up() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    for (n, (symbol, poles)) in [("power3", 2), ("isolator3", 3), ("overload3", 2)].into_iter().enumerate() {
        loads_all_along(&mut h, n + 6, symbol, poles, None);
    }
}

/// The way out by poles 1 and 2, the way back by pole 3, whichever way round that one is wired.
#[test]
fn a_return_line_through_a_pole_of_the_same_device_changes_nothing() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    for (n, (symbol, up)) in [("mcb3", false), ("mcb3", true), ("power3", false), ("isolator3", true)].into_iter().enumerate() {
        let s = series(&mut h, n + 6, symbol, 2);
        let lamp = format!("H{}3", s.n);
        run(&mut h, "place", json!({"symbol": "lamp", "at": [120.0, 130.0], "tag": lamp}));
        draws(&mut h, &lamp, Some("4"));
        let (x1, x2) = (pin(&mut h, s.page, &lamp, "X1"), pin(&mut h, s.page, &lamp, "X2"));
        let from = s.pins[1][1];
        let after = line(&mut h, &[from, [from[0], x1[1] + 8.0], [x1[0], x1[1] + 8.0], x1], None).unwrap();
        let [top, bottom] = s.pins[2];
        let (back, away) = if up { (bottom, top) } else { (top, bottom) };
        let near = |p: [f64; 2]| p[1] + if p == top { 10.0 } else { -10.0 };
        let side = 150.0;
        line(&mut h, &[x2, [x2[0], x2[1] - 6.0], [side, x2[1] - 6.0], [side, near(back)], [back[0], near(back)], back], None);
        let end = [180.0, near(away)];
        run(&mut h, "place", json!({"symbol": "terminal_block", "at": end}));
        line(&mut h, &[away, [away[0], near(away)], end], Some("0V"));
        for w in s.wires.iter().chain([&after]) {
            assert_eq!(amps(&mut h, *w), 4.0, "{symbol}, up {up}");
        }
        assert_eq!(runs(&mut h, &format!("-Q{}2", s.n)), (Some(4.0), "ok".into()), "{symbol}, up {up}");
        assert!(of(&mut h, "power-loop", &format!("-Q{}3", s.n)).is_empty(), "{symbol}");
    }
}
