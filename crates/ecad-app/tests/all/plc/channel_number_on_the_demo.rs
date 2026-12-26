//! A PLC cell's channel number (the index low on its left) is its own kind of text: hidden on its own, as a pack prints
//! only the pin numbers, at the cell, the slot, the page or the project; the pin numbers stay.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The texts the page draws.
fn drawn(h: &mut H, page: ecad_model::PageId) -> Vec<String> {
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let Ok(d) = h.state().cad.session.doc() else { return Vec::new() };
    d.model
        .iter()
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

fn run(h: &mut H, cmd: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    h.run_steps(2);
    r
}

#[test]
fn a_cells_channel_number_hides_on_its_own_at_each_level() {
    let tmp = tempfile::Builder::new().prefix("ecad-channel-number-").tempdir().unwrap();
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&demo_file(tmp.path())).unwrap();
    h.run_steps(3);
    run(&mut h, "newpage", json!({"title": "Inputs"}));
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    run(&mut h, "wire", json!({"points": [[100, 220], [100, 80]]}));
    let slot = run(&mut h, "plcchannels", json!({"plc_type": "DI", "from": [90, 150], "to": [110, 150]}))["slot"].clone();
    let d = doc(&mut h);
    let cell = d
        .representations()
        .iter()
        .find(|(_, r)| r.page == page && matches!(r.subject, ecad_model::Subject::Device(c) if c.hex() == slot.as_str().unwrap()))
        .map(|(id, _)| id.hex())
        .unwrap();
    let ones = |t: &[String]| t.iter().filter(|x| *x == "1").count();
    let before = drawn(&mut h, page);
    assert!(before.iter().any(|x| x == "0"), "the cell draws its channel number 0: {before:?}");
    for (level, target) in
        [("cell", json!({"representation": cell})), ("slot", json!({"device": slot})), ("page", json!({"page": page.hex()})), ("project", json!({}))]
    {
        let mut p = json!({"kind": "channel_number", "show": "no"});
        p.as_object_mut().unwrap().extend(target.as_object().unwrap().clone());
        run(&mut h, "showtext", p.clone());
        let t = drawn(&mut h, page);
        assert!(!t.iter().any(|x| x == "0"), "hidden at the {level}: {t:?}");
        assert_eq!(ones(&t), ones(&before), "the pin number stays at the {level}: {t:?}");
        p["show"] = Value::Null;
        run(&mut h, "showtext", p);
        assert!(drawn(&mut h, page).iter().any(|x| x == "0"), "back after the {level} inherits");
    }
}
