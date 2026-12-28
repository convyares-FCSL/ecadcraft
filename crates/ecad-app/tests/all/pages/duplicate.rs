//! `duplicatepage` on every page of the demo project.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_model::{PageKind, Subject};
use serde_json::json;

#[test]
fn every_demo_page_is_duplicated_or_says_why_not() {
    let tmp = tempfile::Builder::new().prefix("ecad-duplicate-page-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let before = doc(&mut h);
    let undo = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, what: &str| {
        h.state_mut().submit_command("u");
        h.run_steps(3);
        assert!(doc(h) == before, "{what}: one undo takes the copy away");
    };
    for (i, page) in before.page_order().iter().enumerate() {
        let kind = &before.pages()[page].kind;
        let r = h.state_mut().cad.run("duplicatepage", json!({"page": page}));
        h.run_steps(3);
        if matches!(kind, PageKind::PanelLayout { .. }) {
            let e = r.unwrap_err().to_string();
            assert!(e.contains(ecad_electrical::pages::page_types::LAYOUT_ONCE), "{e}");
            continue;
        }
        let v = r.unwrap();
        let copy: ecad_model::PageId = serde_json::from_value(v["page"].clone()).unwrap();
        let after = doc(&mut h);
        assert_eq!(&after.pages()[&copy].kind, kind);
        let symbols = |d: &ecad_model::Document, p| d.representations_on(p).filter(|(_, r)| matches!(r.subject, Subject::Device(_))).count();
        assert_eq!(symbols(&after, copy), symbols(&before, *page), "{v}: every symbol");
        assert_eq!(after.routes_on(copy).count(), before.routes_on(*page).count(), "{v}: every line of a wire");
        let _ = crate::pages::project_panel::take(&h, &deltas, &format!("duplicate-of-{}.png", i + 1));
        undo(&mut h, &v.to_string());
    }
}
