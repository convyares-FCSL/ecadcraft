//! On the demo: a terminal's number stands under the wire that leaves on its side, on the page, in a PDF and in a DXF.

use ecad_engine::dev::page_faults::Fault;
use serde_json::json;

use crate::pages::page_faults::{faults, run};

/// Terminals whose wires leave to the right, to the left, up, down and to every side, and a terminal in a corner.
#[test]
fn a_terminals_number_stands_off_its_wires_on_the_demo() {
    let deltas = crate::pages::project_panel::Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let page = run(&mut h, "newpage", json!({"title": "Terminal numbers", "number": "300"}))["page"].as_str().and_then(ecad_model::PageId::parse);
    let page = page.unwrap();
    run(&mut h, "openpage", json!({"page": page.hex()}));
    let terminals = [[60, 180], [110, 180], [60, 165], [110, 165], [60, 160], [110, 160], [140, 190], [140, 170], [140, 150], [160, 170], [120, 170]];
    for at in terminals {
        run(&mut h, "place", json!({"symbol": "terminal_block", "at": at}));
    }
    for points in [
        json!([[60, 180], [110, 180]]),
        json!([[60, 165], [110, 165]]),
        json!([[60, 160], [110, 160]]),
        json!([[140, 190], [140, 170]]),
        json!([[140, 170], [140, 150]]),
        json!([[140, 170], [160, 170]]),
        json!([[120, 170], [140, 170]]),
    ] {
        run(&mut h, "wire", json!({"points": points}));
    }
    let found = faults(&mut h, page);
    if let Some(to) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) {
        run(&mut h, "zoom", json!({"mode": "window", "p1": [45, 140], "p2": [175, 200]}));
        let _ = crate::pages::project_panel::take(&h, &deltas, "terminal-numbers-screen.png");
        run(&mut h, "printbook", json!({"path": to.join("terminal-numbers.pdf"), "scope": {"pages": "300"}}));
        run(&mut h, "exportdxf", json!({"scope": {"pages": "300"}, "folder": to.join("dxf")}));
    }
    // A tag keeps its fixed place in rows this close, and Checks lists what it covers; a number is on no wire, symbol or number.
    let tag = |t: &String| t.starts_with('-');
    let on: Vec<_> = found
        .iter()
        .filter(|f| matches!(f.fault, Fault::LabelOnWire | Fault::LabelOnLabel | Fault::LabelOnSymbol) && !f.texts.iter().any(tag))
        .collect();
    assert!(on.is_empty(), "{on:#?}");
    let said: Vec<String> = crate::checks::text_over::rows(&mut h).iter().filter(|r| r.page == Some(page)).map(|r| r.which()).collect();
    for f in found.iter().filter(|f| f.texts.iter().any(tag)) {
        assert!(said.iter().any(|s| f.texts.iter().any(|t| s.starts_with(t.as_str()))), "Checks leaves out {f:?} of {said:#?}");
    }
}
