//! What a wire's label and a cable's tag show, chosen for the project (docs/user/wires.md, "What a label shows").

use ecad_canvas::doc::EntityKind;
use ecad_model::PageId;
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run_ok(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// The texts drawn on `page`.
fn texts(h: &mut H, page: PageId) -> Vec<String> {
    let p = h.state_mut().project().unwrap().clone();
    let ents = p.read(&mut h.state_mut().cad.session, |p, pg| pg.entities_of(p, page)).unwrap();
    let text = |e: &ecad_canvas::doc::Entity| if let EntityKind::Text(t) = &e.kind { Some(t.value.clone()) } else { None };
    ents.iter().filter_map(|e| text(e)).collect()
}

#[test]
fn the_project_chooses_what_a_wire_label_and_a_cable_tag_show() {
    let (_tmp, mut h, _) = demo("label-shows");
    let set = |h: &mut H, key: &str, value: &str| run_ok(h, "setdefault", json!({"key": key, "value": value}));
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    crate::common::points_at(h.state_mut(), &[(150.0, 150.0), (150.0, 175.0)]);
    let w = run_ok(&mut h, "wire", json!({"points": [[150, 150], [150, 175]]}))["wire"].clone();
    for (key, value) in [("size", "1.5"), ("colours", "BU")] {
        run_ok(&mut h, "setprop", json!({"wire": w, "key": key, "value": value}));
    }
    run_ok(&mut h, "potential", json!({"wire": w, "value": "24V"}));
    run_ok(&mut h, "wirenumber", json!({"wire": w, "value": "71"}));
    let has = |h: &mut H, text: &str| texts(h, page).iter().any(|t| t == text);
    assert!(has(&mut h, "71 24V 1.5 BU"), "{:?}", texts(&mut h, page));
    set(&mut h, "wiring.label_potential", "no");
    set(&mut h, "wiring.label_colour", "no");
    assert!(has(&mut h, "71 1.5"), "{:?}", texts(&mut h, page));
    set(&mut h, "wiring.label_size", "no");
    assert!(has(&mut h, "71"), "{:?}", texts(&mut h, page));

    // A core of a cable drawn as text, without its size; with a slash, the type under the tag goes.
    run_ok(&mut h, "cableadd", json!({"wires": [w], "tag": "W73"}));
    run_ok(&mut h, "cableedit", json!({"cable": "-W73", "set": {"cable_type": "YSLY 2X1.5"}}));
    let k = doc(&mut h).cables_of(serde_json::from_value(w).unwrap())[0];
    run_ok(&mut h, "cableview", json!({"cable": k.hex(), "view": "text"}));
    let line = |h: &mut H| texts(h, page).into_iter().find(|t| t.starts_with("-W73")).unwrap_or_default();
    assert!(line(&mut h).ends_with("/ 1.5"), "{}", line(&mut h));
    set(&mut h, "wiring.cable_core_size", "no");
    assert!(!line(&mut h).contains("1.5"), "{}", line(&mut h));
}
