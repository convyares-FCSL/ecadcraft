//! One terminal drawn in two places, as a printed pack draws a three-level terminal: on the demo, level 1 of position
//! 2 is placed on one page and level 3 of the same position on another. They are one position labelled `2.1` and
//! `2.3`, the plan lists its three levels (level 2 undrawn), and the BOM counts the terminal once. A bridged
//! three-level terminal (`x3B`) joins its levels inside the block: one net across them, and no jumper bar pieces.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use ecad_electrical::terminal_strips::terminal_blocks::positions;
use ecad_model::DeviceId;
use serde_json::json;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The demo with a terminal of type `ty` at position 2: level 1 on a new page, level 3 on another; the labels placed.
fn levels_apart(ty: &str) -> (tempfile::TempDir, H, DeviceId, Vec<String>) {
    placed(ty, [("1", "2"), ("3", "2")])
}

/// The demo with two terminal levels of type `ty`, each `(level, position)` on a new page of its own, on one strip.
fn placed(ty: &str, ends: [(&str, &str); 2]) -> (tempfile::TempDir, H, DeviceId, Vec<String>) {
    let tmp = tempfile::Builder::new().prefix("ecad-levels-apart-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let mut strip: Option<serde_json::Value> = None;
    let mut labels = Vec::new();
    for (title, (level, position)) in ["Supply", "Signals"].into_iter().zip(ends) {
        ok(&mut h, &format!(r#"newpage {{"title":"{title}"}}"#));
        let page = *doc(&mut h).page_order().last().unwrap();
        h.state_mut().show_page(page).unwrap();
        h.run_steps(2);
        ok(&mut h, r#"wire {"points":[[100,100],[100,300]]}"#);
        let mut p = json!({"type": ty, "level": level, "position": position, "from": [90, 200], "to": [110, 200]});
        if let Some(s) = &strip {
            p["strip"] = s.clone();
        }
        let r = h.state_mut().cad.run("terminalblocks", p).unwrap_or_else(|e| panic!("{ty} level {level} on {title}: {e}"));
        labels.push(r["connection_points"][0]["label"].as_str().unwrap_or_default().to_string());
        strip.get_or_insert(r["strip"].clone());
        h.run_steps(2);
    }
    let s: DeviceId = serde_json::from_value(strip.unwrap()).unwrap();
    (tmp, h, s, labels)
}

/// The strip's kept model.
fn strip_data(h: &mut H, s: DeviceId) -> ecad_electrical::terminal_strips::strip_model::StripData {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| p.reports().strips.get(s).cloned()).unwrap().expect("the strip")
}

/// Whether the drawn points of level 1 and level 3 of position 2 are one net.
fn levels_joined(h: &mut H, s: DeviceId) -> bool {
    let d = doc(h);
    let ps = positions(&d, s);
    let at = |n: u32| ps[0].levels.get(&n).and_then(|v| v.first()).copied().unwrap();
    let c = d.connectivity();
    let (a, b) = (c.net_of_connection_point(at(1)), c.net_of_connection_point(at(3)));
    a.is_some() && a == b
}

#[test]
fn a_terminals_levels_drawn_on_two_pages_are_one_position() {
    let (_tmp, mut h, s, labels) = levels_apart("x3");
    assert_eq!(labels, ["2.1", "2.3"], "each drawing is labelled with its position and level");
    let d = doc(&mut h);
    let ps = positions(&d, s);
    assert_eq!(ps.len(), 1, "one position");
    assert_eq!(ps[0].levels.keys().copied().collect::<Vec<_>>(), [1, 3], "its levels 1 and 3 are drawn");
    let plan = h.state_mut().cad.run("stripplan", json!({"strip": s, "limit": 50})).unwrap();
    let rows: Vec<String> = plan["strips"][0]["rows"].as_array().unwrap().iter().filter_map(|r| r["label"].as_str().map(String::from)).collect();
    assert_eq!(rows, ["2.1", "2.2", "2.3"], "the plan lists every level of the position");
    // The BOM: one three-level terminal.
    let qty: Vec<usize> = strip_data(&mut h, s).types.iter().map(|t| t.qty()).collect();
    assert_eq!(qty, [1], "one terminal of one type");
    assert!(!levels_joined(&mut h, s), "a plain three-level terminal keeps its levels apart");
}

#[test]
fn a_bridged_three_level_terminal_is_one_net_with_no_jumper_pieces() {
    let (_tmp, mut h, s, labels) = levels_apart("x3B");
    assert_eq!(labels, ["2.1", "2.3"]);
    assert!(levels_joined(&mut h, s), "the levels are joined inside the block, on two pages");
    let data = strip_data(&mut h, s);
    assert_eq!(data.acc.bar_count, 0, "no jumper bar pieces");
    assert!(data.acc.bom.iter().all(|a| a.accessory != ecad_model::objects::devices::StripPart::JumperBar), "no jumper bar on the BOM");
    // The plan marks every level of the position as bridged inside, the drawn ones and the one not drawn.
    let bridged: Vec<(String, Option<usize>)> = data.rows.iter().map(|r| (r.shown.clone(), r.internal_bridge)).collect();
    assert_eq!(bridged.len(), 3, "{bridged:?}");
    assert!(bridged.iter().all(|(_, b)| *b == Some(1)), "{bridged:?}");
}

#[test]
fn a_jumper_bar_ending_on_an_undrawn_level_joins_that_levels_bridged_position() {
    // Position 2 is drawn on level 1 only, position 3 on level 3 only; a bar 2-3 on level 1 ends on 3.1, which no
    // page draws. On x3B that level is part of the terminal and shares position 3's net; on plain x3 it joins nothing.
    for (ty, joined) in [("x3B", true), ("x3", false)] {
        let (_tmp, mut h, s, labels) = placed(ty, [("1", "2"), ("3", "3")]);
        assert_eq!(labels, ["2.1", "3.3"]);
        let strip = serde_json::to_value(s).unwrap();
        h.state_mut().cad.run("jumperbar", json!({"strip": strip, "positions": "2-3"})).unwrap();
        h.run_steps(2);
        let d = doc(&mut h);
        let ps = positions(&d, s);
        let point =
            |label: &str, n: u32| ps.iter().find(|p| p.label == label).and_then(|p| p.levels.get(&n)).and_then(|v| v.first()).copied().unwrap();
        let c = d.connectivity();
        let (a, b) = (c.net_of_connection_point(point("2", 1)), c.net_of_connection_point(point("3", 3)));
        assert_eq!(a.is_some() && a == b, joined, "{ty}: whether 2.1 and 3.3 are one net");
    }
}
