//! The revision scheme card in Settings ▸ Project info and the Release dialog's stage switch and re-issue, on the
//! demo project: the card shows how revisions run, + Stage adds a stage and Save writes the scheme; once a revision
//! is issued the scheme is shown fixed; the dialog offers to start the next stage, and after a change to re-issue.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use crate::common::ById;
use ecad_app::settings::Section;
use ecad_app::settings::rev_scheme::{ADD, RUN};
use egui_kittest::kittest::{NodeT, Queryable};

fn ok(h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, line: &str) {
    let (cmd, params) = line.split_once(' ').unwrap_or((line, "{}"));
    let p: serde_json::Value = serde_json::from_str(params).unwrap();
    h.state_mut().cad.run(cmd, p).unwrap_or_else(|e| panic!("{line}: {e}"));
    h.run_steps(3);
}

#[test]
fn the_scheme_card_builds_stages_and_the_release_dialog_starts_the_next_or_reissues() {
    let dir = std::env::temp_dir().join(format!("ecad-rev-scheme-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().open_settings(Section::Revisions);
    h.run_steps(4);
    let run = |h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>| h.get_by_id(RUN).accesskit_node().label().unwrap_or_default();
    assert!(run(&h).starts_with("1, 2, 3"), "the default: {}", run(&h));
    // + Stage: letters after the numbers; Save writes the scheme.
    h.get_by_id(ADD).click();
    h.run_steps(3);
    assert!(run(&h).contains("A, B, C"), "two stages: {}", run(&h));
    h.get_by_id("ecad.projectprops.ok").click();
    h.run_steps(4);
    assert_eq!(doc(&mut h).project().rev_scheme.stages.len(), 2, "saved");

    // The Release dialog: the switch starts the next stage at this issue.
    h.state_mut().shell.settings_open = false;
    open_release(&mut h);
    let v = h.state().dialogs.release.as_ref().and_then(|d| d.view.clone()).expect("the dialog's view");
    assert_eq!(v.next_stage, Some(("A".to_string(), "1".to_string())));
    let ids: Vec<String> = h
        .query_all(egui_kittest::kittest::By::new().predicate(|n| n.author_id().is_some_and(|a| a.starts_with("ecad.release"))))
        .filter_map(|n| n.accesskit_node().author_id().map(str::to_string))
        .collect();
    assert!(h.query_by_id("ecad.release.next_stage").is_some(), "the switch: {ids:?}");
    assert!(h.query_by_id("ecad.release.reissue").is_none(), "nothing issued: no re-issue");
    h.state_mut().dialogs.release = None;
    h.run_steps(2);

    // Issued: the card shows the scheme fixed; after a change the dialog offers the re-issue.
    ok(&mut h, r#"issuerevision {"description": "First issue", "drawn": "CV", "provisional": "issue"}"#);
    h.state_mut().open_settings(Section::Revisions);
    h.run_steps(4);
    assert!(h.query_by_id(ADD).is_none(), "no + Stage once issued");
    assert!(h.query_by_label("Fixed: Rev 1 is issued.").is_some(), "the scheme is fixed");
    h.state_mut().shell.settings_open = false;
    ok(&mut h, r#"wire {"points": [[10, 10], [60, 10]]}"#);
    open_release(&mut h);
    assert!(h.query_by_id("ecad.release.reissue").is_some(), "a change since Rev 1: Re-issue Rev 1");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Release ▸ Revisions ▸ Release, as the person opens it.
fn open_release(h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>) {
    h.state_mut().open_revisions_tab();
    h.run_steps(3);
    crate::common::get_by_key(h, "Release").click();
    h.run_steps(4);
}
