//! The labels of the same drawing stand in the same places every time it is drawn: where a thing is on the page decides
//! between two places as good as each other, never the ids it was given (docs/user/wires.md, "Wire numbers").

use ecad_electrical::devices::texts::all_texts_measured;
use ecad_engine::styles::draw::LOOK;
use ecad_engine::wires::draw::labels_on_page;
use serde_json::{Value, json};

use crate::common::H;

/// Every wire label and every text of a symbol on the page `draw` makes, with where it stands.
fn texts(seed: u64, draw: impl Fn(&mut H)) -> Vec<String> {
    let mut h = H::new(seed);
    draw(&mut h);
    let page = h.first_page();
    let doc = h.doc();
    let labels = labels_on_page(&doc, page);
    let mut out: Vec<String> = labels.iter().map(|l| format!("wire {} {:.3} {:.3} {:.3}", l.text, l.at.x, l.at.y, l.rotation)).collect();
    let texts = all_texts_measured(&doc, page, None, &LOOK);
    out.extend(texts.iter().filter(|t| t.shown).map(|t| format!("{:?} {} {:.3} {:.3}", t.text.kind, t.text.value, t.text.at.x, t.text.at.y)));
    out.sort();
    out
}

/// `draw` gives the same page with four sets of ids.
fn the_same_each_time(draw: impl Fn(&mut H)) -> Vec<String> {
    let first = texts(0x1140, &draw);
    for seed in 0x1141..0x1144 {
        let next = texts(seed, &draw);
        let other: Vec<_> = first.iter().zip(&next).filter(|(a, b)| a != b).collect();
        assert!(first.len() == next.len() && other.is_empty(), "{seed:#x}: {other:?}");
    }
    first
}

fn terminals(h: &mut H, tag: &str, at: impl IntoIterator<Item = (f64, f64)>) {
    for (x, y) in at {
        h.run("place", json!({"symbol": "terminal_block", "at": [x, y], "tag": tag})).unwrap();
    }
}

fn wire(h: &mut H, points: Value) -> Value {
    h.run("wire", json!({"points": points})).unwrap()
}

const ACROSS: [f64; 4] = [50.0, 60.0, 70.0, 80.0];

fn connector_across(h: &mut H, number: bool) -> Vec<Value> {
    let wires = ACROSS
        .iter()
        .enumerate()
        .map(|(i, x)| {
            terminals(h, "X91", [(*x, 210.0)]);
            terminals(h, "X92", [(*x, 160.0)]);
            let w = wire(h, json!([[x, 210], [x, 160]]));
            if number {
                h.run("wirenumber", json!({"wire": w["wire"], "value": format!("90{i}")})).unwrap();
            }
            w
        })
        .collect();
    let across = json!({"halves": "both", "family": "plain", "pins": 4, "names": "numbers", "layout": "pins", "line": [[45, 185], [85, 185]]});
    h.run("connector", across).unwrap();
    wires
}

/// A connector across four wires cuts each in two halves as long as each other: the numbers all stand on the upper ones.
#[test]
fn a_connector_across_wires_leaves_their_numbers_on_the_same_halves() {
    let all = the_same_each_time(|h| drop(connector_across(h, true)));
    let numbers: Vec<f64> = all.iter().filter(|t| t.starts_with("wire 90")).map(|t| t.split(' ').nth_back(1).unwrap().parse().unwrap()).collect();
    assert_eq!(numbers.len(), 4, "{all:?}");
    assert!(numbers.iter().all(|y| *y > 185.0), "{numbers:?}");
}

/// Numbers that are in each other's way, those of four wires close together.
fn crowded(form: &str) {
    the_same_each_time(|h| {
        h.run("setdefault", json!({"key": "wiring.label_form", "value": form})).unwrap();
        for i in 0..4 {
            let y = 100.0 + 2.5 * f64::from(i);
            terminals(h, "X1", [(20.0, y), (44.0, y)]);
            let w = wire(h, json!([[20, y], [44, y]]));
            h.run("wirenumber", json!({"wire": w["wire"], "value": format!("9000{i}")})).unwrap();
        }
    });
}

#[test]
fn numbers_that_make_way_for_each_other_do_so_the_same_way() {
    crowded("above");
}

#[test]
fn numbers_in_line_that_make_way_for_each_other_do_so_the_same_way() {
    crowded("inline");
}

/// Terminals close together with wires through their labels: each label goes to the corner that covers the least, which the
/// labels round it have a say in.
#[test]
fn the_labels_of_terminals_close_together_stand_the_same() {
    the_same_each_time(|h| {
        // Large, so that they reach each other's corners.
        h.run("setstyle", json!({"catalogue": "text", "id": "terminal_text", "fields": {"height": 6}})).unwrap();
        let at = |i: u32, k: u32| (20.0 + 5.0 * f64::from(i), 100.0 + 5.0 * f64::from(k));
        for i in 0..4 {
            terminals(h, "X1", (0..4).map(|k| at(i, k)));
        }
        for i in 0..4 {
            let ((x, y), (_, top)) = (at(i, 0), at(i, 3));
            wire(h, json!([[x, y], [x, y - 20.0]]));
            wire(h, json!([[x, top], [x, top + 20.0]]));
        }
    });
}

/// A number a person placed on the other half stays there.
#[test]
fn a_number_placed_by_hand_stays_on_the_half_it_was_put() {
    let all = the_same_each_time(|h| {
        connector_across(h, true);
        let page = h.first_page();
        let doc = h.doc();
        let lower = doc.routes_on(page).find(|r| {
            let points = &doc.routes()[r].points;
            points.iter().all(|p| p.x == ACROSS[0] && p.y < 185.0)
        });
        let (rep, _, _) = ecad_electrical::wires::routes::route_item(&doc, lower.unwrap()).unwrap();
        h.run("textplace", json!({"representation": rep.hex(), "kind": "wire_label", "at": [ACROSS[0], 170]})).unwrap();
    });
    assert!(all.iter().any(|t| t.starts_with("wire 900") && t.contains(" 170.000")), "{all:?}");
}
