//! One terminal drawn in two places, as a printed pack draws a three-level terminal: on the demo, level 1 of position
//! 2 is placed on one page and level 3 of the same position on another. They are one position labelled `2.1` and
//! `2.3`, the plan lists its three levels (level 2 undrawn), and the BOM counts the terminal once.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use ecad_electrical::terminal_strips::terminal_blocks::positions;
use serde_json::json;

#[test]
fn a_terminals_levels_drawn_on_two_pages_are_one_position() {
    let tmp = tempfile::Builder::new().prefix("ecad-levels-apart-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let mut strip: Option<serde_json::Value> = None;
    let mut labels = Vec::new();
    for (title, level) in [("Supply", "1"), ("Signals", "3")] {
        ok(&mut h, &format!(r#"newpage {{"title":"{title}"}}"#));
        let page = *doc(&mut h).page_order().last().unwrap();
        h.state_mut().show_page(page).unwrap();
        h.run_steps(2);
        ok(&mut h, r#"wire {"points":[[100,100],[100,300]]}"#);
        let mut p = json!({"type": "x3", "level": level, "position": "2", "from": [90, 200], "to": [110, 200]});
        if let Some(s) = &strip {
            p["strip"] = s.clone();
        }
        let r = h.state_mut().cad.run("terminalblocks", p).unwrap_or_else(|e| panic!("level {level} on {title}: {e}"));
        labels.push(r["connection_points"][0]["label"].as_str().unwrap_or_default().to_string());
        strip.get_or_insert(r["strip"].clone());
        h.run_steps(2);
    }
    assert_eq!(labels, ["2.1", "2.3"], "each drawing is labelled with its position and level");
    let s: ecad_model::DeviceId = serde_json::from_value(strip.unwrap()).unwrap();
    let d = doc(&mut h);
    let ps = positions(&d, s);
    assert_eq!(ps.len(), 1, "one position");
    assert_eq!(ps[0].levels.keys().copied().collect::<Vec<_>>(), [1, 3], "its levels 1 and 3 are drawn");
    let plan = h.state_mut().cad.run("stripplan", json!({"strip": s, "limit": 50})).unwrap();
    let rows: Vec<String> = plan["strips"][0]["rows"].as_array().unwrap().iter().filter_map(|r| r["label"].as_str().map(String::from)).collect();
    assert_eq!(rows, ["2.1", "2.2", "2.3"], "the plan lists every level of the position");
    // The BOM: one three-level terminal.
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let qty: Vec<usize> = p
        .configure(&mut t.cad.session, |p| p.reports().strips.get(s).map(|x| x.types.iter().map(|t| t.qty()).collect()).unwrap_or_default())
        .unwrap();
    assert_eq!(qty, [1], "one terminal of one type");
}
