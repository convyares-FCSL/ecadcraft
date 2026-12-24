//! What each wire carries when there is more than one way to a load, or a fuse behind a fuse, on pages added to the demo
//! (docs/user/circuits.md, "Current from Power").

use ecad_model::{PageId, WireId};
use serde_json::{Value, json};

use super::known_loads::source;
use super::rating::H;
use super::volt_drop::{all_supplies, demo, device, draws, run};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::{Deltas, doc};

/// A line from point to point; its wire can carry 10 A, by hand, so it is rated.
pub(crate) fn line(h: &mut H, points: &[[f64; 2]], potential: Option<&str>) -> Option<WireId> {
    let v = run(h, "wire", json!({"points": points, "join": false}));
    let w: WireId = serde_json::from_value(v["wire"].clone()).ok()?;
    if let Some(p) = potential {
        run(h, "potential", json!({"wire": w.hex(), "value": p}));
    }
    run(h, "rating", json!({"wire": w.hex(), "basis": "manual", "manual": 10}));
    Some(w)
}

/// The load of wire `w` as `ratings` answers it.
fn load(h: &mut H, w: WireId) -> Value {
    run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0]["load"].clone()
}

/// The current of wire `w`, all of it its own.
fn amps(h: &mut H, w: WireId) -> f64 {
    let l = load(h, w);
    assert_eq!(l["all_of"], Value::Null, "{l}");
    l["amps"].as_f64().unwrap_or_default()
}

/// A page with the breaker -Q92 on L1; the point it gives out on.
fn page(h: &mut H) -> (PageId, [f64; 2]) {
    all_supplies(h);
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Ways"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    run(h, "place", json!({"symbol": "mcb1", "at": [60.0, 250.0], "tag": "Q92"}));
    let top = pin(h, page, "Q92", "1");
    let up = [top[0], top[1] + 15.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    line(h, &[up, top], Some("L1"));
    (page, pin(h, page, "Q92", "2"))
}

/// A lamp that draws `amps`, to N; its live point.
fn lamp(h: &mut H, page: PageId, tag: &str, at: [f64; 2], amps: &str) -> [f64; 2] {
    run(h, "place", json!({"symbol": "lamp", "at": at, "tag": tag}));
    let (x1, x2) = (pin(h, page, tag, "X1"), pin(h, page, tag, "X2"));
    let down = [x2[0], x2[1] - 15.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": down}));
    line(h, &[x2, down], Some("N"));
    draws(h, tag, Some(amps));
    x1
}

/// The two clamps of the terminal of symbol `symbol` placed at `at` on strip -X92, the fed one first, and its position.
fn clamps(h: &mut H, page: PageId, symbol: &str, at: [f64; 2]) -> ([[f64; 2]; 2], String) {
    let before = doc(h);
    run(h, "place", json!({"symbol": symbol, "at": at, "tag": "X92"}));
    let d = doc(h);
    let strip = device(h, "X92");
    let mut new: Vec<(u8, [f64; 2], String)> = d
        .connection_points_of(strip)
        .filter(|(t, _)| !before.connection_points().contains_key(t))
        .map(|(t, p)| {
            let at = ecad_model::connectivity::derive::connection_point_position(&d, page, t).unwrap();
            let clamp = ecad_electrical::terminal_strips::terminal_blocks::level_of(&d, t).1;
            (clamp, [at.x, at.y], p.label.as_deref().unwrap_or_default().to_string())
        })
        .collect();
    new.sort_by_key(|x| x.0);
    let [a, b] = new.as_slice() else { panic!("two clamps: {new:?}") };
    ([a.1, b.1], a.2.clone())
}

/// -Q92 feeds the fuse terminal 1 of strip -X92, that the fuse terminal 2 of the same strip and through the disconnect
/// terminal 3 the lamp -H92 (3 A). Fuse 2 feeds -H91 (2 A). Fuse 1 carries both.
fn fuses(h: &mut H) -> ([(WireId, f64); 5], [String; 2]) {
    let (page, out) = page(h);
    let ([in1, out1], one) = clamps(h, page, "terminal_block_fuse", [90.0, 210.0]);
    let ([in2, out2], two) = clamps(h, page, "terminal_block_fuse", [130.0, 170.0]);
    let ([in3, out3], _) = clamps(h, page, "terminal_block_disconnect", [170.0, 170.0]);
    for p in [&one, &two] {
        let strip = device(h, "X92");
        run(h, "setprop", json!({"device": strip.hex(), "key": format!("rating.{p}"), "value": "4 A"}));
    }
    let (h91, h92) = (lamp(h, page, "H91", [130.0, 110.0], "2"), lamp(h, page, "H92", [170.0, 110.0], "3"));
    let feed = line(h, &[out, in1], None).unwrap();
    let between = line(h, &[out1, in2], None).unwrap();
    let past = line(h, &[in2, in3], None).unwrap();
    let own = [line(h, &[out2, h91], None).unwrap(), line(h, &[out3, h92], None).unwrap()];
    ([(feed, 5.0), (between, 5.0), (past, 3.0), (own[0], 2.0), (own[1], 3.0)], [one, two])
}

#[test]
fn a_fuse_terminal_counts_what_is_past_the_other_terminals_of_its_strip() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (wires, [one, two]) = fuses(&mut h);
    for (w, want) in wires {
        assert_eq!(amps(&mut h, w), want, "{w:?}");
    }
    let row = |h: &mut H, p: &str| source(h, &format!("-X92:{p}"));
    let (first, second) = (row(&mut h, &one), row(&mut h, &two));
    assert_eq!((first["running"].as_f64(), first["check"].as_str()), (Some(5.0), Some("over")), "5 A through its 4 A: {first}");
    assert_eq!((second["running"].as_f64(), second["check"].as_str()), (Some(2.0), Some("ok")), "{second}");
}
