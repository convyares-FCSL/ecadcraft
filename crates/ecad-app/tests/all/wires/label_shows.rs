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
    assert!(has(&mut h, "71 24V  1.5  BU"), "{:?}", texts(&mut h, page));
    set(&mut h, "wiring.label_potential", "no");
    set(&mut h, "wiring.label_colour", "no");
    assert!(has(&mut h, "71  1.5"), "{:?}", texts(&mut h, page));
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

/// docs/user/wires.md, "What a label shows": between a wire's number and its size, and its size and its colour, there is
/// nearly a figure's width, so that `24V-01` and `0.5` are never read as one, in a level label and an upright one.
#[test]
fn a_labels_number_size_and_colour_stand_apart_on_every_page_of_the_demo() {
    use ecad_model::look::{Look as _, TextKind};
    let (_tmp, mut h, _) = demo("label-gaps");
    let d = doc(&mut h);
    let look = ecad_engine::styles::draw::LOOK;
    let wide = |t: &str| look.text_width(&d, TextKind::WireLabel, t);
    let (mut level, mut upright) = (0, 0);
    for page in d.page_order() {
        h.state_mut().show_page(*page).unwrap();
        let drawn = texts(&mut h, *page);
        for l in ecad_engine::wires::draw::labels_on_page(&d, *page) {
            let parts: Vec<&str> = l.text.split_whitespace().collect();
            let Some((last, before)) = parts.split_last() else { continue };
            if before.is_empty() {
                continue;
            }
            let room = wide(&l.text) - parts.iter().map(|p| wide(p)).sum::<f64>();
            assert!(room > before.len() as f64 * 0.7 * wide("0"), "{:?} up to {last}: {room} mm in all, a figure {}", l.text, wide("0"));
            assert!(drawn.contains(&l.text), "drawn as it is measured: {:?}", l.text);
            *(if l.rotation.abs() < 1e-9 { &mut level } else { &mut upright }) += 1;
        }
    }
    assert!(level > 0 && upright > 0, "{level} level, {upright} upright");
}
