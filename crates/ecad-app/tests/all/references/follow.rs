//! A double-click on a reference goes where it shows, and hovering it pictures that page; a double-click on any other text
//! still edits it.

use ecad_model::PageId;
use serde_json::{Value, json};

use crate::canvas::mouse::{doc, harness_with, head};
use crate::common::{click, drawn_text, pointer_to};

/// A double-click at `at`, long after any click before it.
fn twice(h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, at: eframe::egui::Pos2) {
    h.run_steps(40);
    click(h, at);
    click(h, at);
}

#[test]
fn a_reference_is_followed_by_a_double_click_and_pictured_on_hover() {
    let mut h = harness_with(None);
    h.state_mut().hover.delay = 0.0;
    // A test's frames are a quarter of a second apart.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    let mut run = |cmd: &str, params: Value| -> Value {
        let v = h.state_mut().cad.run(cmd, params.clone()).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
        h.run_steps(2);
        v
    };
    let coil = run("place", json!({"symbol": "coil", "at": [100, 200]}))["device"].clone();
    let there = run("newpage", json!({"title": "Contacts"}))["page"].as_str().unwrap().to_string();
    run("place", json!({"symbol": "no", "at": [100, 200], "device": coil}));
    run("place", json!({"symbol": "nc", "at": [200, 100], "device": coil}));
    run("zoom", json!({"mode": "extents"}));
    h.run_steps(3);
    let (first, second): (PageId, PageId) = {
        let d = doc(&mut h);
        (d.page_order()[0], d.page_order()[1])
    };
    assert_eq!(second.hex(), there);
    let before = head(&mut h);
    let page = |h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>| h.state().panel.active;
    assert_eq!(page(&h), Some(second));
    // The place printed under the contact: the coil's page.
    let place = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, start: &str| {
        let all: Vec<String> = h
            .state()
            .cad
            .session
            .doc()
            .unwrap()
            .model
            .iter()
            .filter_map(|e| match &e.kind {
                ecad_canvas::doc::EntityKind::Text(t) if t.value.starts_with(start) && t.value.contains('/') => Some(t.value.clone()),
                _ => None,
            })
            .collect();
        all.last().cloned().unwrap_or_else(|| panic!("a place on {start}"))
    };
    let text = place(&mut h, "1/");
    let (at, _) = drawn_text(&mut h, &text);
    pointer_to(&mut h, at);
    h.run_steps(4);
    assert_eq!(h.state().hover_page(), Some(first), "the coil's page is pictured");
    twice(&mut h, at);
    h.run_steps(3);
    assert_eq!(page(&h), Some(first), "followed to the coil: {:?}", h.state().cad.session.log.last());
    assert!(h.state().cad.session.running.is_none(), "no text editor opened");
    // A row of the coil's table: that row's contact.
    h.state_mut().cad.run("zoom", json!({"mode": "extents"})).unwrap();
    h.run_steps(3);
    let text = place(&mut h, "2/");
    let (at, _) = drawn_text(&mut h, &text);
    twice(&mut h, at);
    h.run_steps(3);
    assert_eq!(page(&h), Some(second));
    assert_eq!(head(&mut h), before, "following records nothing");
    // A text of one's own is edited, as ever.
    h.state_mut().cad.run("text", json!({"at": [40, 40], "text": "Own words", "height": 5})).unwrap();
    h.state_mut().cad.run("zoom", json!({"mode": "extents"})).unwrap();
    h.run_steps(3);
    let (at, _) = drawn_text(&mut h, "Own words");
    twice(&mut h, at);
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_some(), "the text opens to edit");
}
