//! A panel layout page on the demo project: New page offers Panel layout and asks the location, and the page type alone is refused
//! in words that say how.

use crate::canvas::mouse::harness_with;
use crate::checks::ui::demo_file;
use ecad_app::pages::new_page::{self, At};
use serde_json::json;

#[test]
fn new_page_offers_panel_layout_and_the_refusal_says_how() {
    let tmp = tempfile::Builder::new().prefix("ecad-panel-menu-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().open_new_page(At::Folder(None));
    h.run_steps(3);
    super::new_page_on_the_demo::pick(&mut h, new_page::TYPE, "Panel layout");
    assert!(crate::common::has_key(&h, new_page::LOCATION), "it asks the location");
    let e = h.state_mut().cad.run("newpage", json!({"type": "panel"})).unwrap_err().to_string();
    assert!(e.contains("New page") && e.contains("Panel layout"), "{e}");
}
