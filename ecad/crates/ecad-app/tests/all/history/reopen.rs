//! Publish ▸ Revisions' Reopen opens an issued revision read-only where it can be seen: the bottom bar names
//! it in every workspace with Back to current, which ends it and gives the project back for editing.

use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{harness_with, ok};

#[test]
fn reopen_says_the_revision_is_open_and_back_to_current_ends_it() {
    let mut h = harness_with(None);
    ok(&mut h, r#"issuerevision {"rev": "1", "description": "First issue", "drawn": "CV"}"#);
    h.state_mut().open_revisions_tab();
    h.run_steps(4);
    // The issued row (row 0 is the pending revision), then the ribbon's Reopen.
    h.state_mut().shell.revisions.pick(1);
    h.run_steps(2);
    h.get_by_label("Reopen").click();
    h.run_steps(4);
    let words = h.state().panel.revision.clone().expect("Rev 1 is open read-only");
    assert!(words.starts_with("Rev 1"), "{words}");
    assert!(!h.state_mut().writable(), "an issued revision is not edited");
    // Said where it can be seen, with the way back, whatever the workspace.
    for w in [ecad_app::shell::Workspace::Draw, ecad_app::shell::Workspace::Devices, ecad_app::shell::Workspace::Publish] {
        h.state_mut().set_workspace(w);
        h.run_steps(3);
        assert!(h.query_by_label(&words).is_some(), "{w:?}: the bar names the revision");
        assert!(h.query_by_label(ecad_app::pages::project_panel::BACK_TO_CURRENT).is_some(), "{w:?}: Back to current");
    }
    h.get_by_label(ecad_app::pages::project_panel::BACK_TO_CURRENT).click();
    h.run_steps(4);
    assert!(h.state().panel.revision.is_none(), "back to the current project");
    assert!(h.state_mut().writable(), "editable again");
}
