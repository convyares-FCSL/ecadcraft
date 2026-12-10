//! A panel layout page from the Book on the demo project: the ▾ menu's Panel layout… opens the new page list on
//! Panel layout's locations, and the page type alone is refused in words that say how.

use crate::canvas::mouse::harness_with;
use crate::checks::ui::demo_file;
use ecad_app::pages::project_panel::Action;
use serde_json::json;

#[test]
fn the_books_menu_offers_panel_layout_and_the_refusal_says_how() {
    let dir = std::env::temp_dir().join(format!("ecad-panel-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().panel_action(Action::NewPanelLayout);
    h.run_steps(3);
    let pk = h.state().shell.new_page.as_ref().expect("the new page list is open");
    let row = &pk.rows[pk.hi];
    assert_eq!(row.id.text(), "panel", "Panel layout is the row shown");
    assert_eq!(pk.sub, Some(0), "its locations are open");
    let e = h.state_mut().cad.run("newpage", json!({"type": "panel"})).unwrap_err().to_string();
    assert!(e.contains("Panel layout…") && e.contains("+ Page"), "{e}");
    let _ = std::fs::remove_dir_all(&dir);
}
