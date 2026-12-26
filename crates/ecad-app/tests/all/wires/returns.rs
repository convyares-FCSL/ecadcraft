//! What the way back to a supply is sized for, and its part of a load's volt drop, on pages added to the demo, each case worked
//! by hand (docs/user/checks/ratings.md, "Wire or cable rated below its protective device").
//!
//! **Every resistance here is made up**, as in [`super::volt_drop`]: 14.358 Ω/km for 1.5 mm² and 47.86 Ω/km for 0.5 mm² at 70 °C.

use ecad_model::{PageId, WireId};
use serde_json::{Value, json};

use super::fed_by_supply::manual;
use super::rating::H;
use super::sized_upstream::{amps, of, page, same_afresh, set, sized};
use super::volt_drop::{all_supplies, demo, draws, length, rows, run};
use super::ways_to_a_load::{clamps, line};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::{Deltas, doc};

/// The points of wire `i` back, along `y`: beside the wire that ends where it starts, not over it.
fn way(from: [f64; 2], i: usize, y: f64, to: [f64; 2]) -> [[f64; 2]; 5] {
    let x = if i == 0 { from[0] } else { from[0] + 10.0 };
    [from, [x, from[1]], [x, y], [to[0], y], to]
}

/// The supply -G95 feeds `n` lamps, -H96 and on, each through a breaker of its own, -F96 and on, of `rating`. The 0 V goes from the
/// supply to the first lamp, and from each lamp to the next.
fn circuits(h: &mut H, n: usize, output: Value, rating: &str) -> (PageId, Vec<WireId>, Vec<WireId>) {
    all_supplies(h);
    let page = page(h, &[("psu", "G95", [40.0, 260.0])]);
    set(h, "G95", "rating.current", output);
    let (plus, mut from) = (pin(h, page, "G95", "+"), pin(h, page, "G95", "-"));
    let (mut out, mut back) = (Vec::new(), Vec::new());
    for i in 0..n {
        let (x, f, lamp) = (100.0 + 40.0 * i as f64, format!("F{}", 96 + i), format!("H{}", 96 + i));
        for (symbol, tag, y) in [("mcb1", &f, 200.0), ("lamp", &lamp, 140.0)] {
            run(h, "place", json!({"symbol": symbol, "at": [x, y], "tag": tag}));
        }
        set(h, &f, "rating", json!(rating));
        let (top, bottom) = (pin(h, page, &f, "1"), pin(h, page, &f, "2"));
        let (x1, x2) = (pin(h, page, &lamp, "X1"), pin(h, page, &lamp, "X2"));
        let feed = line(h, &[plus, [plus[0], 230.0], [top[0], 230.0], top], Some("24V")).unwrap();
        manual(h, feed, "40");
        out.push(line(h, &[bottom, x1], None).unwrap());
        let y = 110.0 - 5.0 * i as f64;
        back.push(line(h, &way(from, i, y, x2), Some("0V")).unwrap());
        from = x2;
    }
    (page, out, back)
}

/// A 16 A breaker with wire that carries 20 A out and 10 A back: one row, for the way back.
#[test]
fn a_return_of_one_circuit_is_sized_for_its_breaker() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (_, out, back) = circuits(h, 1, json!("40 A"), "B16");
    manual(h, out[0], "20");
    assert_eq!([out[0], back[0]].map(|w| amps(h, w)), [16.0, 16.0]);
    let under = of(h, "rating-under", "-F96");
    assert!(matches!(under.as_slice(), [r] if r.ends_with("carries 10 A; it is the return of -F96, 16 A")), "{under:?}");
    assert_eq!(sized(h, back[0])["return_of"], json!(["-F96"]));

    // Another rating of the breaker reaches it, and one that is not known says nothing.
    set(h, "F96", "rating", json!("B10"));
    assert!(of(h, "rating-under", "-F96").is_empty());
    same_afresh(h);
    set(h, "F96", "rating", Value::Null);
    assert_eq!(sized(h, back[0]), Value::Null);
    set(h, "F96", "rating", json!("B16"));
    // The row can be ignored as any other.
    let row = run(h, "checks", json!({"kinds": ["rating-under"]}))["checks"].clone();
    let row = row.as_array().unwrap().iter().find(|r| r["which"].as_str().unwrap().contains("-F96")).unwrap().clone();
    run(h, "ignorecheck", json!({"finding": row["finding"], "reason": "Short"}));
    assert!(of(h, "rating-under", "-F96").is_empty());
}

/// Four 6 A circuits share one 0 V: 24, 18, 12 and 6 A along it, never more than the supply gives.
#[test]
fn a_shared_return_is_sized_for_its_circuits_up_to_what_the_supply_gives() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (_, _, back) = circuits(h, 4, json!("10 A"), "C6");
    let all = |h: &mut H| back.iter().map(|w| amps(h, *w)).collect::<Vec<_>>();
    assert_eq!(all(h), [10.0, 10.0, 10.0, 6.0]);
    manual(h, back[0], "8");
    let under = of(h, "rating-under", "-F96");
    assert!(
        matches!(under.as_slice(), [r] if r.ends_with("carries 8 A; it is the return of -F96, -F97, -F98, -F99, whose supply gives 10 A at most")),
        "{under:?}"
    );
    set(h, "G95", "rating.current", json!("40 A"));
    assert_eq!(all(h), [24.0, 18.0, 12.0, 6.0]);
    let under = of(h, "rating-under", "-F97, -F98, -F99, 18 A together");
    assert_eq!(under.len(), 1, "{under:?}");
    same_afresh(h);
    // What the supply gives is not known: the sum, and the row says so.
    set(h, "G95", "rating.current", Value::Null);
    assert_eq!(all(h), [24.0, 18.0, 12.0, 6.0]);
    let under = of(h, "rating-under", "what their supply can give is not known");
    assert_eq!(under.len(), 3, "{under:?}");
    same_afresh(h);
}

/// Two wires between two terminals of the 0 V share its 30 A. The 0 V bonded to earth is a return as before, and the wire to the
/// earth is sized for nothing.
#[test]
fn returns_in_parallel_share_and_a_bond_to_earth_changes_nothing() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, _, back) = circuits(h, 4, json!("40 A"), "C10");
    // Both wires at the first lamp's X2 go with it.
    crate::wires::volt_drop::erase(h, back[0]);
    let (minus, x2) = (pin(h, page, "G95", "-"), pin(h, page, "H97", "X2"));
    let ([in1, out1], _) = clamps(h, page, "terminal_block_disconnect", [60.0, 80.0]);
    let ([in2, out2], _) = clamps(h, page, "terminal_block_disconnect", [60.0, 50.0]);
    let feed = line(h, &[minus, [minus[0], in1[1] + 5.0], [in1[0], in1[1] + 5.0], in1], Some("0V")).unwrap();
    let one = line(h, &[out1, in2], None).unwrap();
    let two = line(h, &[in1, [40.0, in1[1]], [40.0, out2[1]], out2], None).unwrap();
    let on = line(h, &[out2, [out2[0], 30.0], [x2[0] - 10.0, 30.0], [x2[0] - 10.0, x2[1]], x2], None).unwrap();
    assert_eq!([feed, one, two, on].map(|w| amps(h, w)), [30.0, 15.0, 15.0, 30.0]);
    let under = of(h, "rating-under", "its share of");
    assert!(under.iter().all(|r| r.contains("its share of the 30 A of the return of -F97, -F98, -F99 is 15 A")), "{under:?}");
    assert_eq!(under.len(), 2, "{under:?}");
    // An edit between two terminals reaches it, though no load is on the net.
    crate::wires::volt_drop::erase(h, one);
    assert_eq!(amps(h, two), 30.0);
    same_afresh(h);
    let ([to, earth], _) = clamps(h, page, "terminal_block_disconnect", [20.0, 110.0]);
    let ([bar, _], _) = clamps(h, page, "terminal_block_disconnect", [20.0, 40.0]);
    let bond = line(h, &[minus, [20.0, minus[1]], to], None).unwrap();
    let pe = line(h, &[earth, bar], Some("PE")).unwrap();
    assert_eq!([bond, pe].map(|w| sized(h, w)), [Value::Null, Value::Null]);
    assert_eq!(amps(h, on), 30.0);
    same_afresh(h);
}

/// A terminal in the 0 V, and past it a lamp straight on the supply: with no breaker of its own it counts what the supply gives.
#[test]
fn a_return_goes_on_through_a_terminal_and_a_load_with_no_breaker_counts_the_supply() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, _, back) = circuits(h, 2, json!("20 A"), "C6");
    let last = pin(h, page, "H97", "X2");
    run(h, "place", json!({"symbol": "lamp", "at": [220.0, 140.0], "tag": "H99"}));
    let ([a, b], _) = clamps(h, page, "terminal_block_disconnect", [190.0, 90.0]);
    let (plus, x1, x2) = (pin(h, page, "G95", "+"), pin(h, page, "H99", "X1"), pin(h, page, "H99", "X2"));
    line(h, &[plus, [plus[0], 235.0], [x1[0], 235.0], x1], Some("24V"));
    let near = line(h, &[last, [last[0] + 10.0, last[1]], [last[0] + 10.0, a[1]], a], None).unwrap();
    let far = line(h, &[b, [x2[0], b[1]], x2], None).unwrap();
    assert_eq!([back[0], back[1], near, far].map(|w| amps(h, w)), [20.0; 4]);
    set(h, "G95", "rating.current", json!("60 A"));
    assert_eq!([back[0], far].map(|w| amps(h, w)), [60.0; 2]);
    same_afresh(h);
}

/// On three phases the neutral of a 6 A circuit on each line is sized for the most on one line: 6 A, and 12 A once two are on
/// L1. No supply is drawn: it comes in at the terminal.
#[test]
fn a_neutral_is_sized_for_its_largest_line() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    all_supplies(h);
    let page = page(h, &[]);
    let ([n, _], _) = clamps(h, page, "terminal_block_disconnect", [40.0, 90.0]);
    let (mut from, mut back) = (n, Vec::new());
    for (i, on) in ["L1", "L2", "L3", "L1"].into_iter().enumerate() {
        let (x, f, lamp) = (80.0 + 40.0 * i as f64, format!("F{}", 96 + i), format!("H{}", 96 + i));
        for (symbol, tag, y) in [("mcb1", &f, 200.0), ("lamp", &lamp, 140.0)] {
            run(h, "place", json!({"symbol": symbol, "at": [x, y], "tag": tag}));
        }
        set(h, &f, "rating", json!("C6"));
        let top = pin(h, page, &f, "1");
        let up = [top[0], top[1] + 15.0];
        run(h, "place", json!({"symbol": "terminal_block", "at": up}));
        line(h, &[up, top], Some(on));
        let (bottom, x1, x2) = (pin(h, page, &f, "2"), pin(h, page, &lamp, "X1"), pin(h, page, &lamp, "X2"));
        line(h, &[bottom, x1], None);
        back.push(line(h, &way(from, i, 85.0 - 5.0 * i as f64, x2), Some("N")).unwrap());
        from = x2;
    }
    assert_eq!(back.iter().map(|w| amps(h, *w)).collect::<Vec<_>>(), [12.0, 6.0, 6.0, 6.0]);
    let under = of(h, "rating-under", "-F96, -F99");
    assert!(matches!(under.as_slice(), [r] if r.contains("carries 10 A; it is the return of -F96, -F99, 12 A together")), "{under:?}");
    run(h, "setdefault", json!({"key": "wiring.incoming_protected_at", "value": "10 A"}));
    assert_eq!(amps(h, back[0]), 10.0, "never more than what the supply is protected at");
    same_afresh(h);
}

/// 2 A over 20 m of 1.5 mm² out drops 14.358 × 2 × 20 / 1000 = 0.57432 V, and as much back: 4.786 % of 24 V. Back by 0.5 mm² it
/// drops 1.9144 V: 2.48872 V, 10.37 %. The 0.1 m from the supply to the breaker adds 0.0057 V, there and back.
#[test]
fn a_loads_volt_drop_counts_the_way_back_by_its_own_size() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, out, back) = circuits(h, 1, json!("40 A"), "C6");
    let feed = {
        let (d, at) = (doc(h), crate::wires::volt_drop::wire(h, "G95:+", "F96:1"));
        assert!(d.wires().contains_key(&at) && d.pages().contains_key(&page));
        at
    };
    draws(h, "H96", Some("2"));
    for (w, metres) in [(feed, "0.1"), (out[0], "20"), (back[0], "20")] {
        run(h, "setprop", json!({"wire": w.hex(), "key": "size", "value": "1.5"}));
        length(h, w, Some(metres));
    }
    let said = |h: &mut H| rows(h, "voltdrop-load").into_iter().filter(|r| r.contains("-H96")).collect::<Vec<_>>();
    assert!(said(h).is_empty(), "{:?}", said(h));
    run(h, "setprop", json!({"wire": back[0].hex(), "key": "size", "value": "0.5"}));
    let row = said(h);
    assert!(matches!(row.as_slice(), [r] if r.contains("-H96 is 10.4 % down") && r.ends_with("drops the most, 8.0 %")), "{row:?}");
    // With no length of its own it counts as the way out does.
    length(h, back[0], None);
    assert!(said(h).is_empty(), "{:?}", said(h));
}
