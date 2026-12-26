//! What feeds something that is not counted never passes as reading all of it, on pages added to the demo
//! (docs/user/power.md, "Current").

use ecad_model::PageId;
use serde_json::{Value, json};

use super::known_loads::{of, rated, source};
use super::rating::H;
use super::volt_drop::{demo, draws, erase, run};
use super::ways_to_a_load::{amps, lamp, line, load, page};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;

/// The loads of source `tag` draw `amps` or more, and it is not checked against its capacity.
fn at_least(h: &mut H, tag: &str, amps: f64) {
    let q = source(h, tag);
    assert_eq!((q["current_drawn"].as_f64(), q["at_least"].as_bool(), q["check"].as_str()), (Some(amps), Some(true), Some("no load data")), "{q}");
}

/// The lamps -H93 of 4 A and -H92 of 1 A are on the two ways out of a change-over that -Q92 feeds: 5 A with the lamp of 1 A
/// fed beside it, as which way is closed is not known. Fed at one way out it feeds the common, and not the other way out.
#[test]
fn both_ways_out_of_a_change_over_count() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    rated(&mut h, "Q92", Some("C13"));
    run(&mut h, "place", json!({"symbol": "swco", "at": [110.0, 200.0], "tag": "S92"}));
    let [common, first, second] = ["11", "12", "14"].map(|l| pin(&mut h, page, "S92", l));
    let round = |x: [f64; 2], y: f64| [[out[0], y], [x[0], y], x];
    let feed = line(&mut h, &[&[out][..], &round(common, common[1] + 10.0)].concat(), None).unwrap();
    let a = lamp(&mut h, page, "H93", [second[0], 150.0], "4");
    let on = line(&mut h, &[second, a], None).unwrap();
    let b = lamp(&mut h, page, "H92", [first[0] + 20.0, 150.0], "1");
    line(&mut h, &[first, [first[0], b[1] + 5.0], [b[0], b[1] + 5.0], b], None);
    let q = source(&mut h, "-Q92");
    assert_eq!((q["current_drawn"].as_f64(), q["check"].as_str()), (Some(5.0), Some("ok")), "{q}");
    assert_eq!((amps(&mut h, feed), amps(&mut h, on)), (5.0, 4.0));

    // Fed at 14: the common is nowhere on, and -H92 on 12 is not fed.
    erase(&mut h, feed);
    line(&mut h, &[&[out][..], &round(a, a[1] + 8.0)].concat(), None);
    let q = source(&mut h, "-Q92");
    assert_eq!((q["current_drawn"].as_f64(), q["check"].as_str()), (Some(4.0), Some("ok")), "{q}");
    assert_eq!(unreached(&mut h), [("-H92".to_string(), None)]);
}

/// The lamp of 4 A on the output of a sensor that draws 0.1 A: 4.1 A comes by the sensor's supply.
#[test]
fn what_a_sensor_gives_out_counts_in_what_feeds_it() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    rated(&mut h, "Q92", Some("C13"));
    run(&mut h, "place", json!({"symbol": "prox3", "at": [110.0, 200.0], "tag": "B92"}));
    draws(&mut h, "B92", Some("0.1"));
    let [plus, gives] = ["1", "4"].map(|l| pin(&mut h, page, "B92", l));
    let feed = line(&mut h, &[out, [out[0], plus[1] + 10.0], [plus[0], plus[1] + 10.0], plus], None).unwrap();
    let a = lamp(&mut h, page, "H93", [gives[0], 150.0], "4");
    line(&mut h, &[gives, a], None);
    let q = source(&mut h, "-Q92");
    assert_eq!((q["current_drawn"].as_f64(), q["check"].as_str()), (Some(4.1), Some("ok")), "{q}");
    assert_eq!(amps(&mut h, feed), 4.1);
}

/// The lamp of 4 A on a digital output of slot -A92 counts in what feeds the slot's L+; on a relay output it is not known to.
#[test]
fn what_a_plc_output_gives_counts_in_what_feeds_the_slot() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    rated(&mut h, "Q92", Some("C13"));
    run(&mut h, "place", json!({"symbol": "plcdq", "at": [150.0, 200.0], "tag": "A92"}));
    let a = lamp(&mut h, page, "H93", [100.0, 100.0], "4");
    run(&mut h, "wire", json!({"points": [a, [a[0], a[1] + 30.0]]}));
    run(&mut h, "plcchannels", json!({"slot": "-A92", "from": [a[0] - 10.0, a[1] + 20.0], "to": [a[0] + 10.0, a[1] + 20.0]}));
    let plus = pin(&mut h, page, "A92", "L+");
    let feed = line(&mut h, &[out, [out[0], plus[1] + 10.0], [plus[0], plus[1] + 10.0], plus], None).unwrap();
    let q = source(&mut h, "-Q92");
    assert_eq!((q["current_drawn"].as_f64(), q["check"].as_str()), (Some(4.0), Some("ok")), "{q}");
    assert_eq!(amps(&mut h, feed), 4.0);
}

/// Where the slot's terminals say which supply feeds which output, the lamp counts in its own supply only.
#[test]
fn an_output_counts_in_the_supply_of_its_own_group() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    rated(&mut h, "Q92", Some("C13"));
    run(&mut h, "place", json!({"symbol": "plcdq", "at": [150.0, 200.0], "tag": "A92"}));
    let a = lamp(&mut h, page, "H93", [100.0, 100.0], "4");
    run(&mut h, "wire", json!({"points": [a, [a[0], a[1] + 30.0]]}));
    run(&mut h, "plcchannels", json!({"slot": "-A92", "from": [a[0] - 10.0, a[1] + 20.0], "to": [a[0] + 10.0, a[1] + 20.0]}));
    let plus = pin(&mut h, page, "A92", "L+");
    let feed = line(&mut h, &[out, [out[0], plus[1] + 10.0], [plus[0], plus[1] + 10.0], plus], None).unwrap();
    let mut groups = |of_l: &str, of_b: &str| {
        let rows = format!("1;signal;0\n2;signal;1\nL+;supply in;{of_l};A\nB1;supply in;{of_b};B");
        run(&mut h, "plcterminals", json!({"slot": "-A92", "rows": rows}));
        source(&mut h, "-Q92")["current_drawn"].as_f64()
    };
    assert_eq!(groups("0", "1"), Some(4.0), "the lamp's channel is fed by L+");
    assert_ne!(groups("1", "0"), Some(4.0), "it is fed by B1");
    assert_ne!(amps(&mut h, feed), 4.0);
}

/// The lamp of 4 A on a relay output comes by the common of that output, which the slot's terminals name, and not by the slot's
/// L+. A lamp on an output of the other common is not fed.
#[test]
fn a_relay_output_is_fed_through_its_common() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    rated(&mut h, "Q92", Some("C13"));
    run(&mut h, "place", json!({"symbol": "plcdq", "at": [150.0, 200.0], "tag": "A92"}));
    run(&mut h, "setprop", json!({"device": "-A92", "key": "plc.signal", "value": "relay"}));
    for (tag, x) in [("H93", 100.0), ("H92", 120.0)] {
        let a = lamp(&mut h, page, tag, [x, 100.0], "4");
        run(&mut h, "wire", json!({"points": [a, [a[0], a[1] + 30.0]]}));
        run(&mut h, "plcchannels", json!({"slot": "-A92", "from": [a[0] - 5.0, a[1] + 20.0], "to": [a[0] + 5.0, a[1] + 20.0]}));
    }
    run(&mut h, "plcterminals", json!({"slot": "-A92", "rows": "1;signal;0\n2;signal;1\nC1;common;0\nC2;common;1"}));
    let left: Vec<String> = serde_json::from_value(run(&mut h, "plcterminals", json!({"slot": "-A92"}))["not_drawn"].clone()).unwrap_or_default();
    if left.iter().any(|x| x == "C1") {
        run(&mut h, "plcterminals", json!({"slot": "-A92", "draw": ["C1"], "at": [200.0, 160.0]}));
    }
    let common = pin(&mut h, page, "A92", "C1");
    let feed = line(&mut h, &[out, [out[0], common[1] + 10.0], [common[0], common[1] + 10.0], common], None).unwrap();
    let q = source(&mut h, "-Q92");
    assert_eq!((q["current_drawn"].as_f64(), q["check"].as_str()), (Some(4.0), Some("ok")), "{q}");
    assert_eq!(amps(&mut h, feed), 4.0);
    assert_eq!(unreached(&mut h), [("-H92".to_string(), None)]);
}

/// The lamp -H93 is fed through a breaker that is fed from its load side.
#[test]
fn a_way_that_is_not_followed_is_said() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    rated(&mut h, "Q92", Some("C13"));
    let own = lamp(&mut h, page, "H92", [60.0, 150.0], "1");
    let lead = line(&mut h, &[out, own], None).unwrap();
    let q = source(&mut h, "-Q92");
    assert_eq!((q["at_least"].as_bool(), q["check"].as_str()), (Some(false), Some("ok")), "{q}");

    run(&mut h, "place", json!({"symbol": "mcb1", "at": [160.0, 200.0], "tag": "Q94"}));
    let [top, foot] = ["1", "2"].map(|l| pin(&mut h, page, "Q94", l));
    line(&mut h, &[own, [own[0] + 20.0, own[1]], [own[0] + 20.0, foot[1] - 5.0], [foot[0], foot[1] - 5.0], foot], None);
    assert_eq!(source(&mut h, "-Q92")["at_least"], json!(false), "a way on with nothing on it");
    let b = lamp(&mut h, page, "H93", [190.0, 150.0], "4");
    line(&mut h, &[top, [top[0], top[1] + 10.0], [b[0], top[1] + 10.0], b], None);
    at_least(&mut h, "-Q92", 1.0);
    assert_eq!(of(&mut h, "power-load-missing", "-Q94").len(), 1, "the breaker is named");
    let l = load(&mut h, lead);
    assert_eq!((l["amps"].as_f64(), l["why"].as_str()), (Some(1.0), Some("known loads only")), "{l}");
}

/// A power supply whose points have no side is not known to draw from the breaker that feeds it.
#[test]
fn a_supply_with_no_side_told_is_not_left_out_unsaid() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    rated(&mut h, "Q92", Some("C13"));
    run(&mut h, "place", json!({"symbol": "psu", "at": [110.0, 190.0], "tag": "G92"}));
    let live = pin(&mut h, page, "G92", "L");
    line(&mut h, &[out, [out[0], live[1] + 10.0], [live[0], live[1] + 10.0], live], None);
    for l in ["L", "N", "PE", "+", "-"] {
        run(&mut h, "pointrole", json!({"device": "-G92", "point": l}));
    }
    at_least(&mut h, "-Q92", 0.0);
}

/// A power supply `tag` with a lamp of 1 A on its +, on the potential P24; the lead to the lamp.
fn supply(h: &mut H, page: PageId, tag: &str, lamp_tag: &str, x: f64) -> ecad_model::WireId {
    run(h, "place", json!({"symbol": "psu", "at": [x, 200.0], "tag": tag}));
    rated(h, tag, Some("230 V AC / 24 V DC, 10 A"));
    let plus = pin(h, page, tag, "+");
    let own = lamp(h, page, lamp_tag, [plus[0], 150.0], "1");
    line(h, &[plus, own], Some("P24")).unwrap()
}

/// -G93 gives P24, and a breaker elsewhere on P24 feeds a lamp of 4 A.
#[test]
fn what_a_potential_feeds_through_a_breaker_elsewhere_counts() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, _) = page(&mut h);
    let lead = supply(&mut h, page, "G93", "H93", 100.0);
    assert_eq!((source(&mut h, "-G93")["current_drawn"].as_f64(), amps(&mut h, lead)), (Some(1.0), 1.0));
    run(&mut h, "place", json!({"symbol": "mcb1", "at": [150.0, 200.0], "tag": "Q95"}));
    rated(&mut h, "Q95", Some("C13"));
    let [top, foot] = ["1", "2"].map(|l| pin(&mut h, page, "Q95", l));
    let up = [top[0], top[1] + 15.0];
    run(&mut h, "place", json!({"symbol": "terminal_block", "at": up}));
    line(&mut h, &[up, top], Some("P24"));
    let b = lamp(&mut h, page, "H95", [foot[0], 150.0], "4");
    // Named P24 past the breaker too, as is often done.
    line(&mut h, &[foot, b], Some("P24"));
    let g = source(&mut h, "-G93");
    assert_eq!((g["current_drawn"].as_f64(), g["check"].as_str()), (Some(5.0), Some("ok")), "{g}");
    let l = load(&mut h, lead);
    assert_eq!(l["why"].as_str(), Some("known loads only"), "the rest may come by it: {l}");

    // Two supplies on it: which feeds the breaker is not known.
    supply(&mut h, page, "G94", "H94", 220.0);
    at_least(&mut h, "-G93", 1.0);
    at_least(&mut h, "-G94", 1.0);
}

/// The loads `power` says no source reaches, of those on the page added, each with why.
fn unreached(h: &mut H) -> Vec<(String, Option<String>)> {
    let all: Vec<Value> = serde_json::from_value(run(h, "power", json!({}))["unreached"].clone()).unwrap();
    let own = |v: &Value| Some((v["device"].as_str().filter(|t| t.contains("H9"))?.to_string(), v["why"].as_str().map(str::to_string)));
    all.iter().filter_map(own).collect()
}

/// The lamp -H92 has only its lead to N, so it counts nowhere until a wire from the breaker leads to it.
#[test]
fn a_load_that_no_source_reaches_is_named() {
    let (_tmp, mut h) = demo(Deltas::default());
    let (page, out) = page(&mut h);
    rated(&mut h, "Q92", Some("C13"));
    let own = lamp(&mut h, page, "H92", [60.0, 150.0], "1");
    run(&mut h, "place", json!({"symbol": "lamp", "at": [120.0, 150.0], "tag": "H93"}));
    assert_eq!(unreached(&mut h), [("-H92".to_string(), None)], "one with no wire on it is only placed");
    assert_eq!(of(&mut h, "power-load-unreached", "-H92").len(), 1);
    line(&mut h, &[out, own], None);
    assert_eq!((unreached(&mut h), of(&mut h, "power-load-unreached", "-H92")), (vec![], vec![]));
}
