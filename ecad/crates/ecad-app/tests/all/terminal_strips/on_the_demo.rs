//! Terminal strips on the demo project, as the review saw them: a strip placed across wires on a page with a function
//! and a location takes both, as every other device placed there does, and a PE terminal block placed into a
//! feed-through strip stays a PE terminal block.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use ecad_electrical::locations::designations::{self, Aspect};
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::terminal_strips::terminal_blocks::positions;
use serde_json::json;

#[test]
fn a_strip_takes_its_pages_function_and_location_and_keeps_a_pe_block() {
    let dir = std::env::temp_dir().join(format!("ecad-strip-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Terminals"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    ok(&mut h, r#"pageprops {"function":"=CONV","location":"+CP1"}"#);
    for x in [100, 120, 140] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},100],[{x},200]]}}"#));
    }
    let placed = h.state_mut().cad.run("terminalblocks", json!({"from": [90, 150], "to": [130, 150]})).unwrap();
    let strip: ecad_model::DeviceId = serde_json::from_value(placed["strip"].clone()).unwrap();
    let d = doc(&mut h);
    let x = &d.devices()[&strip];
    for a in [Aspect::Function, Aspect::Location] {
        let want = designations::page_key(&d.pages()[&page], a);
        assert!(want.is_some(), "the page has its {a:?}");
        assert_eq!(designations::device_key(x, a), want, "the strip takes the page's {a:?}");
    }
    // A PE terminal block into that feed-through strip.
    h.state_mut().cad.run("terminalblocks", json!({"from": [135, 150], "to": [145, 150], "strip": strip, "pe": true})).unwrap();
    let d = doc(&mut h);
    let types: Vec<(String, StarterKey)> = positions(&d, strip).into_iter().map(|p| (p.label, p.ty.key)).collect();
    assert_eq!(types.len(), 3, "{types:?}");
    assert_eq!(types.iter().filter(|(_, k)| *k == StarterKey::TerminalBlockPe).count(), 1, "one PE position: {types:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
