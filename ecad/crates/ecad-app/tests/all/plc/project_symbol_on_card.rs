//! A project symbol placed on a PLC card device, on the demo project (the pack bench's steps): it joins the card,
//! and the card's frame stays one run around the card body, never a slanted shape spanning both.

use crate::canvas::mouse::{doc, harness_with};
use serde_json::json;

#[test]
fn a_project_symbol_on_a_card_leaves_the_cards_frame_alone() {
    let dir = std::env::temp_dir().join(format!("ecad-card-symbol-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let run = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, c: &str, v: serde_json::Value| h.state_mut().cad.run(c, v);
    run(&mut h, "newpage", json!({"title": "Card"})).unwrap();
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    run(&mut h, "place", json!({"symbol": "plccm", "at": [300, 140], "tag": "N5"})).unwrap();
    run(
        &mut h,
        "symbolnew",
        json!({"name": "Box", "key": "box2",
            "graphics": [{"kind": "polyline", "vertices": [[-20, -15], [20, -15], [20, 15], [-20, 15]], "closed": true}],
            "points": [{"key": "A", "label": "A", "at": [-10, 15]}, {"key": "B", "label": "B", "at": [0, 15]}],
            "slots": [{"text": "tag", "at": [-18, 11], "h": "left", "v": "baseline"}],
            "defaults": {"prefix": "N"}}),
    )
    .unwrap();
    run(&mut h, "place", json!({"symbol": "box2", "at": [300, 95], "tag": "N5"})).unwrap();
    let d = doc(&mut h);
    let n5 = d.components_tagged("-N05")[0];
    assert_eq!(d.representations_of(ecad_model::Subject::Device(n5)).count(), 2, "the box joined -N05");
    let runs: Vec<_> = ecad_electrical::plc::draw::runs_on_page(&d, page).into_iter().filter(|r| r.card == n5).collect();
    assert_eq!(runs.len(), 1, "one frame: {runs:?}");
    let body = d
        .representations_of(ecad_model::Subject::Device(n5))
        .find(|(_, r)| ecad_electrical::devices::tags::rep_starter(&d, r).is_some_and(|s| s.key == ecad_electrical::symbols::StarterKey::Plccm))
        .map(|(id, _)| id);
    assert_eq!(Some(runs[0].first_rep), body, "the frame is the card body's");
    let _ = std::fs::remove_dir_all(&dir);
}
