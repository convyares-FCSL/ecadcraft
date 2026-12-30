//! Release ▸ Revisions on the demo: a person's own columns are shown, added, named and taken out in the table, and the
//! revision page is added from there (docs/user/releases.md, "Columns of your own").

use ecad_app::publish::revisions::NEW_COLUMN;
use ecad_app::shell::{Tab, Workspace};
use ecad_electrical::releases::revisions::{COLUMNS_KEY, columns};
use ecad_model::GenKind;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{Deltas, harness_with};
use crate::common::{doc, get_by_key, has_key, keys, run_undrawn, save_both};
use crate::shell::on_the_demo::{H, ribbon};

/// Type `name` in the name box and press OK.
fn name(h: &mut H, name: &str) {
    h.state_mut().dialogs.name_box.as_mut().unwrap().text = name.into();
    h.run_steps(2);
    get_by_key(h, "OK").click();
    h.run_steps(5);
}

fn headers(h: &mut H) -> Vec<String> {
    columns(&doc(h)).into_iter().map(|c| c.header).collect()
}

/// Right-click the title `title` and pick `item`.
fn on_title(h: &mut H, title: &str, item: &str) {
    h.get_by_role_and_label(Role::ColumnHeader, title).click_secondary();
    h.run_steps(3);
    h.get_by_label(item).click();
    h.run_steps(5);
}

#[test]
fn own_columns_are_shown_added_named_and_taken_out() {
    let tmp = tempfile::Builder::new().prefix("ecad-revision-columns-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.state_mut().open_revisions_tab();
    h.run_steps(6);
    let before = doc(&mut h);

    get_by_key(&h, NEW_COLUMN).click();
    h.run_steps(4);
    save_both(&mut h, &deltas, "revisions-new-column");
    name(&mut h, "Description");
    assert!(h.state().dialogs.name_box.as_ref().unwrap().error.is_some(), "there is one of that name");
    name(&mut h, "Order No");
    assert!(h.state().dialogs.name_box.is_none());
    assert_eq!(headers(&mut h).last().unwrap(), "Order No");
    let d = doc(&mut h);
    assert_eq!(d.standard().is_some(), before.standard().is_some());
    match d.standard() {
        Some(s) => assert!(s.values.get(COLUMNS_KEY).is_some_and(|v| v.contains("Order No")), "it is the standard's"),
        None => assert!(d.display().get(COLUMNS_KEY).is_some_and(|v| v.contains("Order No")), "it is the project's"),
    }

    // What the pending revision says in it shows in the table and in Properties, and an issued one keeps it.
    let field = columns(&d).into_iter().find(|c| c.header == "Order No").unwrap().field;
    run_undrawn(&mut h, "revision", json!({"description": "For approval", "fields": {(field.clone()): "PO-7731"}}));
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Order No").next().is_some());
    save_both(&mut h, &deltas, "revisions-own-column");

    on_title(&mut h, "Order No", "Rename column");
    assert_eq!(h.state().dialogs.name_box.as_ref().unwrap().text, "Order No");
    name(&mut h, "Customer order");
    assert_eq!(headers(&mut h).last().unwrap(), "Customer order");
    assert_eq!(columns(&doc(&mut h)).last().unwrap().field, field, "what was typed in it stays its own");

    on_title(&mut h, "Customer order", "Take it out");
    assert!(!headers(&mut h).contains(&"Customer order".to_string()));
    let said = json!(doc(&mut h).project().revisions.last().unwrap().custom);
    assert_eq!(said[&field], "PO-7731", "and shows again with it");
    keys(&mut h, eframe::egui::Modifiers::NONE, eframe::egui::Key::Escape);

    // The six columns every project has open the column chooser.
    h.get_by_role_and_label(Role::ColumnHeader, "Checked").click_secondary();
    h.run_steps(3);
    assert!(h.query_by_label("Take it out").is_none());
    keys(&mut h, eframe::egui::Modifiers::NONE, eframe::egui::Key::Escape);

    // Add to project offers the page of the revisions.
    assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Release, Tab::Revisions));
    ribbon(&mut h, "Add to project");
    let page = h.state().dialogs.add_page.as_ref().expect("Add to project is open");
    assert_eq!(page.offers[page.offer].kind, GenKind::Revisions);
    save_both(&mut h, &deltas, "revisions-add-to-project");
    assert!(!has_key(&h, "OK"));
}
