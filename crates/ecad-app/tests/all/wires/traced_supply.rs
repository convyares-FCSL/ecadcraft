//! The supply a load gets, traced back through a fuse bank and through a fuse terminal, on a page added to the demo
//! (docs/user/circuits.md, "Volt drop").
//!
//! **Every resistance here is made up**, as in [`super::volt_drop`].

use ecad_model::{PageId, WireId};
use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{all_supplies, demo, device, draws, length, run};
use super::ways_to_a_load::{clamps, line};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;

fn page(h: &mut H) -> PageId {
    all_supplies(h);
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Fuses"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    page
}

/// A terminal at `end` and the line from it to `to`, on `potential`.
fn feed(h: &mut H, end: [f64; 2], to: [f64; 2], potential: &str) {
    run(h, "place", json!({"symbol": "terminal_block", "at": end}));
    line(h, &[end, to], Some(potential));
}

/// The lamp `tag` of 1 A under point `from`, back to `back`; its wire, of 10 m.
fn lamp_under(h: &mut H, page: PageId, tag: &str, from: [f64; 2], back: &str) -> WireId {
    run(h, "place", json!({"symbol": "lamp", "at": [from[0], from[1] - 50.0], "tag": tag}));
    let (x1, x2) = (pin(h, page, tag, "X1"), pin(h, page, tag, "X2"));
    feed(h, [x2[0], x2[1] - 15.0], x2, back);
    draws(h, tag, Some("1"));
    let w = line(h, &[from, x1], None).unwrap();
    run(h, "setprop", json!({"wire": w.hex(), "key": "size", "value": "1.5"}));
    length(h, w, Some("10"));
    w
}

fn rating(h: &mut H, w: WireId) -> Value {
    run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone()
}

/// Every way of the bank -F95 is on the 24 V at its feed. The bank's minus, on 0V, is no way in: its wire, which has no volt
/// drop, is not in the drop from the supply.
#[test]
fn every_way_of_a_fuse_bank_is_on_the_supply_of_its_feed() {
    let (_tmp, mut h) = demo(Deltas::default());
    let page = page(&mut h);
    run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100.0, 200.0], "tag": "F95"}));
    let bank = device(&mut h, "F95");
    for way in 1..=3 {
        run(&mut h, "setprop", json!({"device": bank.hex(), "key": format!("rating.{way}"), "value": "4 A"}));
    }
    let (plus, minus) = (pin(&mut h, page, "F95", "L+"), pin(&mut h, page, "F95", "M"));
    feed(&mut h, [plus[0], plus[1] + 20.0], plus, "24V");
    feed(&mut h, [minus[0], minus[1] - 20.0], minus, "0V");
    for way in ["1", "2", "3"] {
        let from = pin(&mut h, page, "F95", way);
        let w = lamp_under(&mut h, page, &format!("H95{way}"), from, "0V");
        let r = rating(&mut h, w);
        assert_eq!(r["voltdrop"]["supply"], json!("24 V DC"), "way {way}: {r}");
        let missing = r["from_supply"]["missing"].as_array().unwrap();
        assert!(!missing.contains(&json!("a wire on the way has no volt drop")), "way {way}: {r}");
    }
}

/// Fuse terminal 1 of -X92 is on L1 and fuse terminal 2 on 24V: the lamp past each is on its own fuse's supply.
#[test]
fn a_fuse_terminal_is_on_the_supply_of_its_own_other_side() {
    let (_tmp, mut h) = demo(Deltas::default());
    let page = page(&mut h);
    let mut wires = Vec::new();
    for (x, potential, back) in [(90.0, "L1", "N"), (150.0, "24V", "0V")] {
        let ([fed, out], _) = clamps(&mut h, page, "terminal_block_fuse", [x, 210.0]);
        feed(&mut h, [fed[0], fed[1] + 20.0], fed, potential);
        wires.push(lamp_under(&mut h, page, &format!("H{x}"), out, back));
    }
    let got: Vec<Value> = wires.into_iter().map(|w| rating(&mut h, w)["voltdrop"]["supply"].clone()).collect();
    assert_eq!(got, [json!("230 V 1~"), json!("24 V DC")]);
}
