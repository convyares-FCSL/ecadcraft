//! A solid state relay on the demo: its input and output are one device with two symbols, as a coil and its contacts
//! are, so the output on another page prints the reference to its input, and the input lists its output.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use serde_json::json;

#[test]
fn an_ssr_output_prints_the_reference_to_its_input() {
    let tmp = tempfile::Builder::new().prefix("ecad-ssr-demo-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Inputs"}"#);
    let inputs = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(inputs).unwrap();
    h.run_steps(2);
    let input = h.state_mut().cad.run("place", json!({"symbol": "ssrin", "at": [100, 200]})).unwrap();
    ok(&mut h, r#"newpage {"title":"Loads"}"#);
    let loads = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(loads).unwrap();
    h.run_steps(2);
    let output = h.state_mut().cad.run("place", json!({"symbol": "ssrout", "at": [100, 200], "device": input["device"]})).unwrap();
    assert_eq!(output["device"], input["device"], "one device");
    let refs = h.state_mut().cad.run("references", json!({"device": input["device"]})).unwrap();
    let rows = refs["references"].as_array().unwrap();
    let contact = rows
        .iter()
        .find(|r| r["kind"] == "contact" && r["source"] == output["representation"] && r["target"] == input["representation"])
        .unwrap_or_else(|| panic!("the output refers to its input: {refs}"));
    assert_eq!(contact["labels"], "1/2");
    assert!(rows.iter().any(|r| r["kind"] == "mirror" && r["source"] == input["representation"]), "the input lists its output: {refs}");
    // Printed beside the output, on its page.
    let text = contact["text"].as_str().unwrap().to_string();
    h.state_mut().show_page(loads).unwrap();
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
    assert!(printed.iter().any(|t| t.contains(&text)), "the loads page prints {text}: {printed:?}");
}
