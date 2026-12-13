//! Deleting a drawn page of the demo project: `deletepage` takes the page with everything drawn on it in one step,
//! as erasing all of it would (a device drawn only there goes, a device drawn on other pages too stays), and undo
//! brings back exactly what was there. A panel layout page is refused: it goes with its enclosure.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_model::Subject;
use serde_json::json;

#[test]
fn deletepage_takes_a_drawn_demo_page_with_its_content_and_undo_restores_it() {
    let dir = std::env::temp_dir().join(format!("ecad-delete-drawn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let before = doc(&mut h);
    // The drawn page with the most symbols on it.
    let page = before
        .page_order()
        .iter()
        .copied()
        .filter(|p| !matches!(before.pages()[p].kind, ecad_model::PageKind::PanelLayout { .. }))
        .max_by_key(|p| before.representations_on(*p).count())
        .unwrap();
    let shown: Vec<ecad_model::DeviceId> =
        before.representations_on(page).filter_map(|(_, r)| if let Subject::Device(c) = r.subject { Some(c) } else { None }).collect();
    assert!(!shown.is_empty(), "the page shows devices");
    let elsewhere = |c: ecad_model::DeviceId| before.representations_of(Subject::Device(c)).any(|(_, r)| r.page != page);
    let count = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.ledger.log().len()).unwrap()
    };
    let n = count(&mut h);
    h.state_mut().cad.run("deletepage", json!({"page": page})).unwrap();
    h.run_steps(3);
    assert_eq!(count(&mut h), n + 1, "one step");
    let after = doc(&mut h);
    assert!(!after.pages().contains_key(&page));
    assert_eq!(after.representations_on(page).count() + after.items_on(page).count() + after.routes_on(page).count(), 0, "nothing left on it");
    for c in &shown {
        assert_eq!(after.devices().contains_key(c), elsewhere(*c), "a device stays only when drawn on another page too");
    }
    h.state_mut().submit_command("u");
    h.run_steps(3);
    assert!(doc(&mut h) == before, "undo brings back exactly what was there");
    // A panel layout page goes with its enclosure.
    if let Some(layout) = before.pages().iter().find(|(_, p)| matches!(p.kind, ecad_model::PageKind::PanelLayout { .. })).map(|(id, _)| *id) {
        let e = h.state_mut().cad.run("deletepage", json!({"page": layout})).unwrap_err();
        assert!(e.to_string().contains("goes with its enclosure"), "{e}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
