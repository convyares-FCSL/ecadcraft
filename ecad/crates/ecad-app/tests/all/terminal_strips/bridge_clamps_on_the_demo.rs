//! Which side of a fuse a wire bridge is on, on the demo: the strip page draws a bridge at the clamp its wire lands on, and
//! the terminal plan, the strip report and its CSV name that clamp.

use super::bar_clamps_on_the_demo::{clamps_said, drawn, lists, strip};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::H;
use ecad_model::{ConnectionPointId, DeviceId};
use serde_json::json;
use std::collections::BTreeSet;

/// A bridge for each of `ends`: the terminal and clamp each of its two ends lands on.
pub(super) fn bridge(h: &mut H, s: DeviceId, ends: &[[(usize, u8); 2]]) {
    for pair in ends {
        let d = doc(h);
        let ps = ecad_electrical::terminal_strips::terminal_blocks::positions(&d, s);
        let at = |(n, clamp): (usize, u8)| -> ConnectionPointId {
            let p = ps.iter().find(|p| p.label == n.to_string()).expect("the terminal");
            let on = |t: &&ConnectionPointId| ecad_electrical::terminal_strips::terminal_blocks::level_of(&d, **t).1 == clamp;
            *p.levels[&1].iter().find(on).expect("the clamp")
        };
        let v = json!({"from": at(pair[0]).hex(), "to": at(pair[1]).hex()});
        let page = d.representations().values().find(|r| r.connection_points.contains_key(&at(pair[0]))).unwrap().page;
        h.state_mut().show_page(page).unwrap();
        h.run_steps(2);
        h.state_mut().cad.run("bridge", v.clone()).unwrap_or_else(|e| panic!("bridge {v}: {e}"));
    }
    h.run_steps(2);
}

fn set(clamps: &[u8]) -> BTreeSet<u8> {
    clamps.iter().copied().collect()
}

#[test]
fn a_bridge_is_drawn_on_the_side_of_the_fuse_its_wire_lands() {
    let (_tmp, mut h, s) = strip("bridge-sides", &["FUSE"; 6], &[]);
    bridge(&mut h, s, &[[(1, 1), (2, 1)], [(3, 2), (4, 2)], [(5, 1), (6, 2)]]);
    let d = drawn(&mut h, s, 6);
    let sides: Vec<_> = (1..=6).map(|i| d.clamps(i)).collect();
    assert_eq!(sides, [set(&[1]), set(&[1]), set(&[2]), set(&[2]), set(&[1]), set(&[2])]);
    for (a, b) in [(1, 2), (3, 4), (5, 6)] {
        assert!(d.runs((d.mid(a), d.dots_on(a)[0]), (d.mid(b), d.dots_on(b)[0])), "one line from terminal {a} to {b}");
    }
    d.numbers_clear();
}

#[test]
fn bridges_on_both_clamps_of_a_fuse_are_two_lines() {
    let (_tmp, mut h, s) = strip("bridge-both", &["FUSE"; 3], &[]);
    bridge(&mut h, s, &[[(1, 1), (2, 1)], [(2, 2), (3, 2)]]);
    let d = drawn(&mut h, s, 3);
    assert_eq!([d.clamps(1), d.clamps(2), d.clamps(3)], [set(&[1]), set(&[1, 2]), set(&[2])]);
    assert!(!d.runs((d.mid(1), d.dots_on(1)[0]), (d.mid(3), d.dots_on(3)[0])), "nothing drawn joins the two sides of the fuse");
}

#[test]
fn a_bridge_and_a_jumper_bar_on_one_clamp_are_apart() {
    for clamp in [1, 2] {
        let (_tmp, mut h, s) = strip("bridge-bar", &["FUSE"; 3], &[&format!("1.1/{clamp}-3.1/{clamp}")]);
        bridge(&mut h, s, &[[(1, clamp), (2, clamp)]]);
        let d = drawn(&mut h, s, 3);
        for i in 1..=2 {
            assert_eq!(d.clamps(i), set(&[clamp]), "clamp {clamp}, terminal {i}");
            let y = d.dots_on(i);
            assert_eq!(y.len(), 2, "clamp {clamp}, terminal {i}: a dot for the bar and one for the bridge: {y:?}");
            assert!(!d.runs((d.mid(i), y[0]), (d.mid(i), y[1])), "clamp {clamp}: the bar and the bridge are two lines");
        }
        d.numbers_clear();
    }
}

#[test]
fn a_bridge_through_a_feed_through_terminal_is_one_line_to_the_clamps_of_the_fuses() {
    let (_tmp, mut h, s) = strip("bridge-feed", &["FUSE", "", "DIS"], &[]);
    bridge(&mut h, s, &[[(1, 2), (2, 2)], [(2, 1), (3, 2)]]);
    let d = drawn(&mut h, s, 3);
    assert_eq!(d.clamps(1), set(&[2]));
    let dots: Vec<_> = (1..=3).map(|i| d.dots_on(i)).collect();
    assert!(dots.iter().all(|y| y.len() == 1 && *y == dots[0]), "one level line, below the breaks: {dots:?}");
}

#[test]
fn the_plan_the_report_and_the_csv_name_the_clamp_a_bridge_is_on() {
    let (_tmp, mut h, s) = strip("bridge-words", &["", "FUSE", "FUSE", "FUSE"], &[]);
    bridge(&mut h, s, &[[(1, 1), (2, 1)], [(2, 2), (3, 2)]]);
    for (what, cells) in lists(&mut h, s, "bridge_group") {
        assert_eq!(clamps_said(&cells), [(false, false), (true, true), (false, true), (false, false)], "{what}: {cells:?}");
    }
    let plan = h.state_mut().cad.run("stripplan", json!({"strip": s.hex()})).unwrap();
    let rows = plan["strips"][0]["rows"].as_array().unwrap();
    let on = |i: usize| rows[i]["bridges"].as_array().map_or(0, Vec::len);
    assert_eq!([on(0), on(1), on(2), on(3)], [1, 2, 1, 0], "{plan}");
    assert_eq!(rows[2]["bridges"][0]["clamps"], json!([2]));
    assert_eq!(rows[2]["bridges"][0]["group"], rows[1]["bridges"][1]["group"], "terminals 2 and 3 are on one bridge");
}
