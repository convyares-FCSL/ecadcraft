//! A slot made on wires by `plcchannels` then gets its body placed, as a pack draws a slot: the cells first, on the
//! wires they land on, the body after.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use serde_json::json;

#[test]
fn a_slot_made_on_wires_takes_its_body_after() {
    let tmp = tempfile::Builder::new().prefix("ecad-slot-on-wires-").tempdir().unwrap();
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&demo_file(tmp.path())).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Slot on wires"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 120, 140, 160] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},220],[{x},80]]}}"#));
    }
    let r = h.state_mut().cad.run("plcchannels", json!({"plc_type": "DI", "from": [90, 150], "to": [170, 150]})).unwrap();
    let slot = r["slot"].as_str().unwrap().to_string();
    h.run_steps(2);
    let r = h.state_mut().cad.run("place", json!({"symbol": "plcdi", "device": slot, "at": [250, 250]}));
    let r = r.unwrap_or_else(|e| panic!("the body of {slot}, made on wires: {e}"));
    assert!(r["joined"].as_bool().unwrap_or(false), "the body joins the slot the cells made: {r}");
}
