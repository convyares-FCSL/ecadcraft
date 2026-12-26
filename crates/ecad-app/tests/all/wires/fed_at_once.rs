//! What several protective devices or supplies feed at once is sized for all of them together, on pages added to the demo, each
//! case worked by hand (docs/user/checks/ratings.md, "Fed by two protective devices").

use ecad_model::{PageId, WireId};
use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{demo, device, rows, run};
use super::ways_to_a_load::{clamps, lamp, line, page};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::{Deltas, doc};

fn set(h: &mut H, tag: &str, key: &str, value: Value) {
    let c = device(h, tag);
    run(h, "setprop", json!({"device": c.hex(), "key": key, "value": value}));
}

/// What `ratings` says feeds wire `w`, and the current it is sized for.
fn sized(h: &mut H, w: WireId) -> (String, Option<f64>) {
    let r = run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone();
    (r["device"]["tag"].as_str().unwrap_or_default().to_string(), r["sized_for"]["amps"].as_f64())
}

/// The results kept through the edits are those worked out afresh.
fn same_afresh(h: &mut H) {
    let d = doc(h);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let kept = p.configure(&mut t.cad.session, |p| p.rating().results.clone()).unwrap();
    assert!(kept == ecad_electrical::circuits::kept::Kept::build(&d).results);
}

/// The breaker `tag` at `x` on `potential`; the point it gives out on.
fn breaker(h: &mut H, page: PageId, tag: &str, x: f64, rating: &str, potential: &str) -> [f64; 2] {
    run(h, "place", json!({"symbol": "mcb1", "at": [x, 250.0], "tag": tag}));
    set(h, tag, "rating", json!(rating));
    let top = pin(h, page, tag, "1");
    let up = [top[0], top[1] + 15.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    line(h, &[up, top], Some(potential));
    pin(h, page, tag, "2")
}

/// The 10 A -Q92 and the 6 A -Q93, both on L1, feed one lamp: the wire to it is sized for 16 A, the one between the two
/// breakers for -Q92 alone, as nothing of -Q93's is past it.
#[test]
fn what_follows_two_breakers_in_parallel_is_sized_for_both() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, one) = page(h);
    set(h, "Q92", "rating", json!("C10"));
    let two = breaker(h, page, "Q93", 100.0, "C6", "L1");
    let x1 = lamp(h, page, "H92", [100.0, 150.0], "12 A");
    let between = line(h, &[one, [one[0], one[1] - 10.0], [two[0], one[1] - 10.0], two], None).unwrap();
    let to_lamp = line(h, &[two, x1], None).unwrap();

    assert_eq!(sized(h, between), ("-Q92".into(), Some(10.0)));
    assert_eq!(sized(h, to_lamp), ("-Q92, -Q93".into(), Some(16.0)));
    let said = rows(h, "rating-two-devices");
    assert!(said.iter().any(|r| r.ends_with("is fed by -Q92, -Q93 at once; sized for 16 A, all of them together")), "{said:?}");
    assert_eq!(said.iter().filter(|r| r.contains("-Q93")).count(), 1, "{said:?}");
    // It carries 10 A by hand: under the 16 A, though it is enough for either.
    let under = rows(h, "rating-under");
    assert!(under.iter().any(|r| r.ends_with("carries 10 A; -Q92, -Q93 feed it at once, 16 A together")), "{under:?}");
    // 12 A is within both together, not within either.
    assert!(!rows(h, "rating-load-over").iter().any(|r| r.contains("-Q93")));

    // A new rating of either reaches it.
    set(h, "Q93", "rating", json!("C16"));
    assert_eq!(sized(h, to_lamp).1, Some(26.0));
    same_afresh(h);
    set(h, "Q93", "rating", Value::Null);
    assert_eq!(sized(h, to_lamp).1, Some(10.0), "what is known of it");
    assert!(rows(h, "rating-two-devices").iter().any(|r| r.ends_with("sized for 10 A, the ratings that are known together")));
    same_afresh(h);
}

/// -Q93 comes to the joint through a terminal, one step further than -Q92: they still count together, and its own wire is
/// still its own.
#[test]
fn one_of_them_through_a_terminal_counts_the_same() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, one) = page(h);
    set(h, "Q92", "rating", json!("C10"));
    let two = breaker(h, page, "Q93", 140.0, "C6", "L1");
    let ([a, b], _) = clamps(h, page, "terminal_block_disconnect", [140.0, 200.0]);
    let x1 = lamp(h, page, "H92", [60.0, 150.0], "12 A");
    let own = line(h, &[two, a], None).unwrap();
    let to_lamp = line(h, &[one, x1], None).unwrap();
    let joint = line(h, &[b, [b[0], x1[1] + 5.0], [x1[0] + 10.0, x1[1] + 5.0], [x1[0] + 10.0, x1[1]], x1], None).unwrap();
    assert_eq!(sized(h, own), ("-Q93".into(), Some(6.0)));
    // Each comes to the lamp by its own wire.
    assert_eq!(sized(h, to_lamp), ("-Q92".into(), Some(10.0)));
    assert_eq!(sized(h, joint), ("-Q93".into(), Some(6.0)));
    let next = lamp(h, page, "H93", [30.0, 150.0], "1 A");
    let on = line(h, &[x1, next], None).unwrap();
    assert_eq!(sized(h, on), ("-Q92, -Q93".into(), Some(16.0)));
    same_afresh(h);
}

/// A breaker on L1 and one on L2 can't both be closed on to one wire: the larger counts, and the row says which.
#[test]
fn breakers_on_two_potentials_are_never_added() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, one) = page(h);
    set(h, "Q92", "rating", json!("C10"));
    let two = breaker(h, page, "Q93", 100.0, "C6", "L2");
    let x1 = lamp(h, page, "H92", [100.0, 150.0], "1 A");
    line(h, &[one, [one[0], one[1] - 10.0], [two[0], one[1] - 10.0], two], None);
    let to_lamp = line(h, &[two, x1], None).unwrap();
    assert_eq!(sized(h, to_lamp), ("-Q92".into(), Some(10.0)));
    let said = rows(h, "rating-two-devices");
    assert!(said.iter().any(|r| r.ends_with("is fed by -Q92 and -Q93; 10 A (-Q92) used")), "{said:?}");
}

/// A contact round -Q93 joins what it feeds to what feeds it: that is all behind -Q92, so its 10 A count and not 16 A.
#[test]
fn a_breaker_with_a_contact_round_it_adds_nothing() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, one) = page(h);
    set(h, "Q92", "rating", json!("C10"));
    run(h, "place", json!({"symbol": "mcb1", "at": [60.0, 200.0], "tag": "Q93"}));
    set(h, "Q93", "rating", json!("C6"));
    run(h, "place", json!({"symbol": "no", "at": [90.0, 200.0], "tag": "K93"}));
    let (top, out) = (pin(h, page, "Q93", "1"), pin(h, page, "Q93", "2"));
    let (a, b) = (pin(h, page, "K93", "13"), pin(h, page, "K93", "14"));
    line(h, &[one, top], None);
    line(h, &[top, [top[0], top[1] + 5.0], [a[0], top[1] + 5.0], a], None);
    line(h, &[b, [b[0], out[1] - 5.0], [out[0], out[1] - 5.0], out], None);
    let x1 = lamp(h, page, "H92", [60.0, 150.0], "1 A");
    let to_lamp = line(h, &[out, x1], None).unwrap();
    assert_eq!(sized(h, to_lamp), ("-Q92".into(), Some(10.0)));
}

/// Two 24 V supplies of 5 A and 10 A joined at a terminal: what follows is sized for 15 A, each supply's own wire for its own.
#[test]
fn two_supplies_joined_count_together() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, _) = page(h);
    for (tag, x, amps) in [("G92", 140.0, "5 A"), ("G93", 200.0, "10 A")] {
        run(h, "place", json!({"symbol": "psu", "at": [x, 240.0], "tag": tag}));
        set(h, tag, "rating.current", json!(amps));
    }
    let ([a, b], _) = clamps(h, page, "terminal_block_disconnect", [170.0, 200.0]);
    let (one, two) = (pin(h, page, "G92", "+"), pin(h, page, "G93", "+"));
    let own = line(h, &[one, [one[0], a[1] + 5.0], [a[0], a[1] + 5.0], a], None).unwrap();
    let other = line(h, &[two, [two[0], a[1] + 10.0], [a[0] + 2.5, a[1] + 10.0], [a[0] + 2.5, a[1]], a], None).unwrap();
    let x1 = lamp(h, page, "H92", [170.0, 150.0], "12 A");
    let on = line(h, &[b, x1], None).unwrap();
    assert_eq!(sized(h, own), ("-G92".into(), Some(5.0)));
    assert_eq!(sized(h, other), ("-G93".into(), Some(10.0)));
    assert_eq!(sized(h, on), ("-G92, -G93".into(), Some(15.0)));
}
