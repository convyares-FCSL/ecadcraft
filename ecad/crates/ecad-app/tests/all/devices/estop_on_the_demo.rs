//! An emergency stop on the demo whose contact blocks are drawn on two pages: the block away from the push button
//! prints where the push button is, as a contact prints where its coil is; a block beside the push button prints
//! nothing.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use serde_json::json;

#[test]
fn a_push_button_block_on_another_page_prints_where_the_push_button_is() {
    let tmp = tempfile::Builder::new().prefix("ecad-estop-demo-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Safety"}"#);
    let safety = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(safety).unwrap();
    h.run_steps(2);
    let button = h.state_mut().cad.run("place", json!({"symbol": "pbnc", "at": [100, 200], "contacts": "1/2 NC, 1/2 NC, 13/14 NO"})).unwrap();
    // A second block beside it, as one push button: no place needed there.
    let beside = h.state_mut().cad.run("place", json!({"symbol": "pbnc", "at": [110, 200], "device": button["device"]})).unwrap();
    ok(&mut h, r#"newpage {"title":"Inputs"}"#);
    let inputs = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(inputs).unwrap();
    h.run_steps(2);
    let block = h.state_mut().cad.run("place", json!({"symbol": "pbno", "at": [100, 200], "device": button["device"]})).unwrap();
    assert_eq!(block["device"], button["device"], "one device");
    let refs = h.state_mut().cad.run("references", json!({"device": button["device"]})).unwrap();
    let rows = refs["references"].as_array().cloned().unwrap_or_default();
    let row = rows
        .iter()
        .find(|r| r["source"] == block["representation"] && r["target"] == button["representation"])
        .unwrap_or_else(|| panic!("the block on Inputs refers to the push button on Safety: {refs}"));
    assert!(!rows.iter().any(|r| r["source"] == beside["representation"]), "the block beside the push button shows no place: {refs}");
    let text = row["text"].as_str().unwrap().to_string();
    h.state_mut().show_page(inputs).unwrap();
    h.run_steps(4);
    let d = h.state().cad.session.doc().unwrap();
    let printed: Vec<String> = d
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            cadcraft_engine::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect();
    assert!(printed.iter().any(|t| t.contains(&text)), "the Inputs page prints {text}: {printed:?}");
}
