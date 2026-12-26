//! The volt drop from the supply to the load against a limit of its own (docs/user/checks/ratings.md).
//!
//! **Every resistance here is made up**, as in [`super::volt_drop`]: 14.358 Ω/km for 1.5 mm² at 70 °C.

use ecad_electrical::checks::{Check, Kind, Object};
use ecad_model::{CableId, PageId, WireId};
use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{all_supplies, demo, device, draws, rows, run};
use super::ways_to_a_load::lamp;
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::{doc, shots, take};

const KIND: &str = "voltdrop-load";

/// From a terminal the cable `W<n>1` to -Q<n>0, `W<n>2` on to -Q<n>1 and `W<n>3` to the lamp -H<n>1 of 2 A at 230 V, 1.5 mm²
/// each; the first feeds a breaker nothing is above, so its load is typed.
fn feeder(h: &mut H, page: PageId, n: usize, x: f64) -> [CableId; 3] {
    let [q0, q1, load] = [format!("Q{n}0"), format!("Q{n}1"), format!("H{n}1")];
    run(h, "place", json!({"symbol": "terminal_block", "at": [x, 270.0]}));
    for (tag, y) in [(&q0, 240.0), (&q1, 180.0)] {
        run(h, "place", json!({"symbol": "mcb1", "at": [x, y], "tag": tag}));
    }
    let x1 = lamp(h, page, &load, [x, 110.0], "2");
    let at = [&q0, &q1].map(|q| [pin(h, page, q, "1"), pin(h, page, q, "2")]);
    let mut line = |from: [f64; 2], to: [f64; 2]| -> WireId {
        serde_json::from_value(run(h, "wire", json!({"points": [from, to], "join": false}))["wire"].clone()).unwrap()
    };
    let feed = line([at[0][0][0], 270.0], at[0][0]);
    line(at[0][1], at[1][0]);
    line(at[1][1], x1);
    run(h, "potential", json!({"wire": feed.hex(), "value": "L1"}));
    let cables = [(1, 255.0), (2, 210.0), (3, 145.0)].map(|(i, y)| {
        let k = run(h, "cableslash", json!({"from": [x1[0] - 5.0, y], "to": [x1[0] + 5.0, y], "tag": format!("-W{n}{i}")}));
        let k: CableId = serde_json::from_value(k["cable"].clone()).unwrap();
        run(h, "setprop", json!({"cable": k.hex(), "key": "cable_type", "value": "H07RN-F 3G1.5"}));
        k
    });
    run(h, "rating", json!({"cable": cables[0].hex(), "current_drawn": "2", "voltage": "230", "system": "ac1"}));
    cables
}

fn long(h: &mut H, k: CableId, metres: Option<&str>) {
    run(h, "setprop", json!({"cable": k.hex(), "key": "length", "value": metres}));
}

fn yard(h: &mut H) -> PageId {
    all_supplies(h);
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Yard light"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    page
}

/// The rows as the project keeps them from edit to edit: the same as worked out from scratch.
fn kept(h: &mut H) -> Vec<Check> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let of = |v: Vec<Check>| {
        let mut v: Vec<Check> = v.into_iter().filter(|c| c.kind == Kind::VoltdropLoad).collect();
        v.sort_by_key(|c| c.object);
        v
    };
    let kept = of(p.configure(&mut t.cad.session, |p| p.checks().rows().cloned().collect()).unwrap());
    assert_eq!(kept, of(ecad_engine::checks::all(&doc(h), 0.01)), "the kept rows are the document's");
    kept
}

/// Each cable drops 2 × 14.358 Ω/km × 2 A × 160 m / 1000 = 9.18912 V; of 230 V, 3.99527 %: under 5 %. At the lamp 11.98581 %.
#[test]
fn three_lengths_that_each_pass_leave_the_load_twelve_percent_down() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let page = yard(&mut h);
    let cables = feeder(&mut h, page, 9, 100.0);
    long(&mut h, cables[0], Some("60 m"));
    long(&mut h, cables[1], Some("60 m"));
    long(&mut h, cables[2], Some("60 m"));
    assert!(kept(&mut h).is_empty(), "3 × 1.49823 % = 4.49468 %");
    for k in cables {
        long(&mut h, k, Some("160 m"));
    }
    let row = kept(&mut h);
    assert_eq!(row.len(), 1, "one row for the load, none for the wires on the way: {row:?}");
    let lamp = device(&mut h, "H91");
    assert_eq!(row[0].object, Object::Device(lamp));
    let said = row[0].which();
    assert!(said.starts_with("-H91 is 12 % down from the supply; limit 5 %; -W9") && said.ends_with(" drops the most, 4.0 %"), "{said}");
    assert!(rows(&mut h, "voltdrop-over").iter().all(|r| !r.contains("-W9")), "each cable is within its own limit");
    // The figure is the one shown as From the supply.
    let shown = run(&mut h, "ratings", json!({"cable": cables[2].hex()}))["ratings"][0]["from_supply"]["percent"].as_f64().unwrap();
    assert!((shown - 11.98581).abs() < 1e-4, "{shown}");
    if shots().is_some() {
        h.state_mut().show_checks();
        h.state_mut().panel.checks.table.query = "H91".into();
        h.run_steps(8);
        take(&h, &deltas, "load-drop.png");
    }

    // The longest is the one named.
    long(&mut h, cables[1], Some("200 m"));
    let said = kept(&mut h)[0].which();
    assert!(said.ends_with("-W92 drops the most, 5.0 %"), "{said}");
    // The limit is its own.
    run(&mut h, "setdefault", json!({"key": "rating.load_vd_limit", "level": "project", "value": 13}));
    assert!(kept(&mut h).is_empty());
    run(&mut h, "setdefault", json!({"key": "rating.load_vd_limit", "level": "project", "value": 5}));
    // With a length missing what is left is over the limit alone.
    long(&mut h, cables[1], None);
    let said = kept(&mut h)[0].which();
    assert!(said.starts_with("-H91 is at least 8 % down from the supply; limit 5 %; "), "{said}");
    long(&mut h, cables[0], None);
    assert!(kept(&mut h).is_empty(), "4.0 % known is no proof of more than 5 %");
}

/// Two feeders of their own: what changes on one reads its load again and no other. The row can be ignored.
#[test]
fn a_change_reads_only_the_loads_after_it_again() {
    let (_tmp, mut h) = demo(Deltas::default());
    let page = yard(&mut h);
    let (left, right) = (feeder(&mut h, page, 8, 100.0), feeder(&mut h, page, 9, 200.0));
    for k in left.into_iter().chain(right) {
        long(&mut h, k, Some("160 m"));
    }
    assert_eq!(kept(&mut h).len(), 2);
    let read = |h: &mut H| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| {
            p.checks();
            p.views_mut().work().loads
        })
        .unwrap()
    };
    let before = read(&mut h);
    long(&mut h, left[2], Some("150 m"));
    assert_eq!(read(&mut h) - before, 1, "-H81 alone");
    let before = read(&mut h);
    run(&mut h, "newpage", json!({"title": "Notes"}));
    assert_eq!(read(&mut h) - before, 0, "a page is on no way to a load");

    let row = run(&mut h, "checks", json!({"kinds": [KIND]}))["checks"].clone();
    let mine = row.as_array().unwrap().iter().find(|r| r["which"].as_str().unwrap().starts_with("-H81")).unwrap().clone();
    run(&mut h, "ignorecheck", json!({"finding": mine["finding"], "reason": "A lamp for the fitters"}));
    let open: Value = run(&mut h, "checks", json!({"kinds": [KIND]}));
    assert_eq!((open["checks"].as_array().unwrap().len(), open["ignored"].as_array().unwrap().len()), (1, 1), "{open}");
    // 3.99527 % for the typed 2 A of the first cable, and a tenth of 7.99054 % for the two past it: 4.79432 %.
    draws(&mut h, "H91", Some("0.2"));
    assert!(rows(&mut h, KIND).is_empty(), "within the limit");
}
