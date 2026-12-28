//! What each wire carries when there is more than one way to a load, or a fuse behind a fuse, on pages added to the demo
//! (docs/user/circuits.md, "Current from Power").

use ecad_model::{PageId, WireId};
use serde_json::{Value, json};

use super::known_loads::{of, rated, source};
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
pub(crate) fn load(h: &mut H, w: WireId) -> Value {
    run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0]["current_drawn"].clone()
}

/// The current of wire `w`, all of it its own.
pub(crate) fn amps(h: &mut H, w: WireId) -> f64 {
    let l = load(h, w);
    assert_eq!(l["all_of"], Value::Null, "{l}");
    l["amps"].as_f64().unwrap_or_default()
}

/// A page with the breaker -Q92 on L1; the point it gives out on.
pub(crate) fn page(h: &mut H) -> (PageId, [f64; 2]) {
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
pub(crate) fn lamp(h: &mut H, page: PageId, tag: &str, at: [f64; 2], amps: &str) -> [f64; 2] {
    run(h, "place", json!({"symbol": "lamp", "at": at, "tag": tag}));
    let (x1, x2) = (pin(h, page, tag, "X1"), pin(h, page, tag, "X2"));
    let down = [x2[0], x2[1] - 15.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": down}));
    line(h, &[x2, down], Some("N"));
    draws(h, tag, Some(amps));
    x1
}

/// The two clamps of the terminal of symbol `symbol` placed at `at` on strip -X92, the fed one first, and its position.
pub(super) fn clamps(h: &mut H, page: PageId, symbol: &str, at: [f64; 2]) -> ([[f64; 2]; 2], String) {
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
    assert_eq!((first["current_drawn"].as_f64(), first["check"].as_str()), (Some(5.0), Some("over")), "5 A through its 4 A: {first}");
    assert_eq!((second["current_drawn"].as_f64(), second["check"].as_str()), (Some(2.0), Some("ok")), "{second}");
}

/// A normally open contact at `at`: its upper and its lower point.
pub(super) fn contact(h: &mut H, page: PageId, tag: &str, at: [f64; 2]) -> [[f64; 2]; 2] {
    run(h, "place", json!({"symbol": "no", "at": at, "tag": tag}));
    let (d, c) = (doc(h), device(h, tag));
    let mut points: Vec<[f64; 2]> = d
        .connection_points_of(c)
        .filter_map(|(t, _)| ecad_model::connectivity::derive::connection_point_position(&d, page, t))
        .map(|p| [p.x, p.y])
        .collect();
    points.sort_by(|a, b| b[1].total_cmp(&a[1]));
    points.try_into().unwrap_or_else(|p| panic!("two points of {tag}: {p:?}"))
}

/// The lamp -H94 (4 A) is fed through the contact -K91, or through -K92 and -K93 one after the other, from two terminals of
/// one feed. The lamp -H93 (1 A) is on the second terminal.
fn parallel(h: &mut H) -> [(WireId, f64); 8] {
    let (page, out) = page(h);
    let (t1, t2) = ([100.0, 210.0], [160.0, 210.0]);
    for t in [t1, t2] {
        run(h, "place", json!({"symbol": "terminal_block", "at": t}));
    }
    let k91 = contact(h, page, "K91", [100.0, 175.0]);
    let k92 = contact(h, page, "K92", [160.0, 175.0]);
    let k93 = contact(h, page, "K93", [160.0, 145.0]);
    let h94 = lamp(h, page, "H94", [100.0, 100.0], "4");
    let h93 = lamp(h, page, "H93", [210.0, 100.0], "1");
    let mut l = |points: &[[f64; 2]]| line(h, points, None).unwrap();
    [
        (l(&[out, [out[0], t1[1]], t1]), 5.0),
        (l(&[t1, t2]), 5.0),
        (l(&[t1, k91[0]]), 4.0),
        (l(&[k91[1], h94]), 4.0),
        (l(&[t2, k92[0]]), 4.0),
        (l(&[k92[1], k93[0]]), 4.0),
        (l(&[k93[1], [k93[1][0], h94[1]], h94]), 4.0),
        (l(&[t2, [h93[0], t2[1]], h93]), 1.0),
    ]
}

/// Which way feeds the lamp depends on which contacts are closed, so each of them carries all 4 A. The breaker, and the
/// feed to both, count the lamp once.
#[test]
fn each_of_two_ways_to_a_load_carries_all_of_it() {
    let (_tmp, mut h) = demo(Deltas::default());
    for (i, (w, want)) in parallel(&mut h).into_iter().enumerate() {
        assert_eq!(amps(&mut h, w), want, "wire {i}");
    }
    assert_eq!(source(&mut h, "-Q92")["current_drawn"], json!(5.0));
}

/// As [`parallel`], in which -K91 and -K92 leave the feed at two terminals: with all three contacts closed they are a second
/// way beside the wire between the terminals, and part of -H93's 1 A comes back by them to its terminal. The part is not
/// known, so each wire on that way is told to carry up to 4 + 1 = 5 A. The leads that are off it are told nothing.
#[test]
fn a_way_beside_a_nets_own_wire_says_the_most_it_can_carry() {
    let (_tmp, mut h) = demo(Deltas::default());
    let wires = parallel(&mut h).map(|(w, _)| w);
    let beside = |h: &mut H, w: WireId| load(h, w)["beside"].clone();
    let said: Vec<Value> = wires.iter().map(|w| beside(&mut h, *w)["amps"].clone()).collect();
    let up = json!(5.0);
    assert_eq!(
        said,
        [Value::Null, Value::Null, up.clone(), up.clone(), up.clone(), up.clone(), up, Value::Null],
        "the feed, the wire itself and -H93's lead"
    );
    draws(&mut h, "H93", None);
    assert_eq!(beside(&mut h, wires[2]), json!({"amps": 4.0, "whole": false}), "-H93 has no current");
}

/// A loop from lamp to lamp, -H95 (4 A), -H96 (2 A), -H97 (1 A), drawn back to the first. The lamp -H98 (0.5 A) hangs from
/// -H96. The wires along the ring count all 7.5 A, as either way round may feed each lamp; the lead to -H98 is no part of it.
#[test]
fn a_lead_off_a_ring_reads_what_is_past_it() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    let on = [("H95", [100.0, 200.0], "4"), ("H96", [140.0, 200.0], "2"), ("H97", [180.0, 200.0], "1"), ("H98", [160.0, 130.0], "0.5")];
    let [a, b, c, d] = on.map(|(tag, at, amps)| lamp(&mut h, page, tag, at, amps));
    let over = |p: [f64; 2], up: f64| [p[0], p[1] + up];
    let feed = line(&mut h, &[out, [out[0], a[1]], a], None).unwrap();
    let round =
        [line(&mut h, &[a, over(a, 10.0), over(b, 10.0), b], None).unwrap(), line(&mut h, &[b, over(b, 14.0), over(c, 14.0), c], None).unwrap()];
    let lead = line(&mut h, &[b, [d[0], b[1]], d], None).unwrap();
    for (w, want) in [(feed, 7.5), (round[0], 3.5), (round[1], 1.0), (lead, 0.5)] {
        assert_eq!(amps(&mut h, w), want, "before the ring is closed, {w:?}");
    }
    line(&mut h, &[c, over(c, 20.0), over(a, 20.0), a], None);
    for w in round {
        let l = load(&mut h, w);
        assert!(l["amps"].as_f64() == Some(7.5) && l["all_of"].is_string(), "along the ring: {l}");
    }
    assert_eq!((amps(&mut h, lead), amps(&mut h, feed)), (0.5, 7.5), "off the ring");
}

/// An arrow named `name` at `at`; its point.
fn arrow(h: &mut H, at: [f64; 2], name: &str) -> [f64; 2] {
    let before = doc(h);
    run(h, "place", json!({"symbol": "continuation", "at": at, "name": name}));
    let d = doc(h);
    let new = d.connection_points().iter().find(|(t, p)| p.owner.aid().is_some() && !before.connection_points().contains_key(t));
    let (t, p) = new.unwrap_or_else(|| panic!("the arrow {name}"));
    let page = d.representations_of(ecad_model::Subject::Aid(p.owner.aid().unwrap())).next().unwrap().1.page;
    let at = ecad_model::connectivity::derive::connection_point_position(&d, page, *t).unwrap();
    [at.x, at.y]
}

/// The feed to -H95 (4 A) goes on to -H96 (2 A). A line that leaves -H95 by an arrow and comes back to -H96 by another of
/// its name closes a ring, so the wire between the lamps may carry either's share of all.
#[test]
fn a_ring_closed_by_two_arrows_of_one_name_is_a_ring() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    let (a, b) = (lamp(&mut h, page, "H95", [100.0, 200.0], "4"), lamp(&mut h, page, "H96", [160.0, 200.0], "2"));
    let feed = line(&mut h, &[out, [out[0], a[1]], a], None).unwrap();
    let between = line(&mut h, &[a, [a[0], a[1] + 10.0], [b[0], b[1] + 10.0], b], None).unwrap();
    let away = arrow(&mut h, [100.0, 240.0], "ROUND");
    line(&mut h, &[a, [a[0] - 6.0, a[1] + 14.0], [away[0] - 6.0, away[1]], away], None);
    assert_eq!((amps(&mut h, feed), amps(&mut h, between)), (6.0, 2.0), "one arrow is no ring");
    let back = arrow(&mut h, [160.0, 240.0], "ROUND");
    line(&mut h, &[b, [b[0] - 6.0, b[1] + 14.0], [back[0] - 6.0, back[1]], back], None);
    let l = load(&mut h, between);
    assert!(l["amps"].as_f64() == Some(6.0) && l["all_of"].is_string(), "along the ring: {l}");
    assert_eq!(amps(&mut h, feed), 6.0, "off the ring");
}

/// A rail with an arrow of its own name at both ends, as it goes on to the next page: the lamps tapped from it are in no
/// ring, and each lead reads its own.
#[test]
fn a_rail_between_two_arrows_of_its_name_is_no_ring() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    let (from, to) = (arrow(&mut h, [40.0, 215.0], "RAIL"), arrow(&mut h, [200.0, 235.0], "RAIL"));
    line(&mut h, &[from, [to[0], from[1]], to], None);
    let lamps = [("H95", 80.0, "4"), ("H96", 120.0, "2"), ("H97", 160.0, "1")].map(|(tag, x, a)| lamp(&mut h, page, tag, [x, 170.0], a));
    for p in [out].into_iter().chain(lamps) {
        run(&mut h, "wire", json!({"points": [p, [p[0], from[1]]], "join": true}));
    }
    let (d, q) = (doc(&mut h), device(&mut h, "Q92"));
    let point = d.connection_points_of(q).find(|(_, p)| p.label.as_deref() == Some("2")).unwrap().0;
    let conn = d.connectivity();
    let wires = conn.net(conn.net_of(&ecad_model::Node::ConnectionPoint(point)).unwrap()).unwrap().wires.clone();
    assert_eq!(wires.len(), 3, "a wire for each lamp");
    let mut from_the_breaker = 0.0;
    for w in wires {
        run(&mut h, "rating", json!({"wire": w.hex(), "basis": "manual", "manual": 10}));
        let own = amps(&mut h, w);
        if d.wires()[&w].ends.contains(&point) {
            from_the_breaker += own;
        }
    }
    assert_eq!(from_the_breaker, 7.0, "what leaves the breaker is what the lamps draw");
}

/// Two breakers -Q94 and -Q95 past -Q92, with room for wires between them: each one's upper and lower point, and what -Q92
/// gives out on.
fn two_breakers(h: &mut H) -> (PageId, [f64; 2], [[[f64; 2]; 2]; 2]) {
    let (page, out) = page(h);
    let two = [("Q94", 110.0), ("Q95", 150.0)].map(|(tag, x)| {
        run(h, "place", json!({"symbol": "mcb1", "at": [x, 190.0], "tag": tag}));
        ["1", "2"].map(|l| pin(h, page, tag, l))
    });
    for tag in ["Q92", "Q94", "Q95"] {
        rated(h, tag, Some("C13"));
    }
    (page, out, two)
}

/// -Q94 feeds -Q95, and that feeds -Q94 back. One draw is left out of the sums, so neither they nor the breaker above, nor
/// the wires between, pass what they read as all of it.
#[test]
fn breakers_that_feed_each_other_read_at_least() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out, [[in4, out4], [in5, out5]]) = two_breakers(&mut h);
    let (a, b) = (lamp(&mut h, page, "H93", [110.0, 110.0], "4"), lamp(&mut h, page, "H94", [190.0, 110.0], "1"));
    let feed = line(&mut h, &[out, [out[0], in4[1] + 20.0], [in4[0], in4[1] + 20.0], in4], None).unwrap();
    let on = line(&mut h, &[out4, [130.0, out4[1]], [130.0, in5[1]], in5], None).unwrap();
    let own = [line(&mut h, &[out4, a], None).unwrap(), line(&mut h, &[out5, [b[0], out5[1]], b], None).unwrap()];
    for (w, want) in [(feed, 5.0), (on, 1.0)] {
        let l = load(&mut h, w);
        assert_eq!((l["amps"].as_f64(), l["why"].as_str()), (Some(want), Some("from Power")), "no loop yet: {l}");
    }
    let back = line(&mut h, &[out5, [170.0, out5[1]], [170.0, in5[1] + 10.0], [in4[0] + 10.0, in5[1] + 10.0], in4], None).unwrap();
    assert_eq!(of(&mut h, "power-loop", "-Q94").len(), 1);
    // One of the two between them brings the draw left out, and that alone has no current given.
    let why = [feed, on, back].map(|w| load(&mut h, w)["why"].as_str().map(str::to_string));
    let known = Some("known loads only".to_string());
    assert!(why[0] == known && why[1..].iter().all(|w| w.is_none() || *w == known), "{why:?}");
    for tag in ["-Q92", "-Q94", "-Q95"] {
        let q = source(&mut h, tag);
        assert_eq!((q["at_least"].as_bool(), q["check"].as_str()), (Some(true), Some("no load data")), "{q}");
    }
    assert_eq!(amps(&mut h, own[0]), 4.0, "a lamp's own lead reads the lamp");
}

/// The lamp -H93 (4 A) is fed by -Q94 and -Q95 side by side. Either may carry it all; the breaker above and its feed carry
/// it once.
#[test]
fn a_load_of_two_breakers_side_by_side_counts_once_above_them() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out, [[in4, out4], [in5, out5]]) = two_breakers(&mut h);
    let a = lamp(&mut h, page, "H93", [110.0, 110.0], "4");
    let feed = line(&mut h, &[out, [out[0], in4[1] + 20.0], [in4[0], in4[1] + 20.0], in4], None).unwrap();
    let on = line(&mut h, &[in4, [in4[0] + 5.0, in4[1] + 10.0], [in5[0], in4[1] + 10.0], in5], None).unwrap();
    line(&mut h, &[out4, a], None);
    line(&mut h, &[out5, [out5[0], a[1] + 10.0], a], None);
    assert_eq!((amps(&mut h, feed), amps(&mut h, on)), (4.0, 4.0));
    for tag in ["-Q92", "-Q94", "-Q95"] {
        let q = source(&mut h, tag);
        assert_eq!((q["current_drawn"].as_f64(), q["check"].as_str()), (Some(4.0), Some("ok")), "{q}");
    }
}
