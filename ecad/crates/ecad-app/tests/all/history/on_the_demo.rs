//! History on the demo project, as the hand test saw it: the bottom bar's revision pill names the newest issued
//! revision, a branch with a change of its own counts its steps ahead, checkpoints are called checkpoints, and an
//! undo reads as an undo in Changes.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

type H = Harness<'static, ecad_app::shell::app::App>;

/// The demo, saved to a folder of its own and opened.
fn demo(tag: &str) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-history-demo-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(&mut h).page_order().to_vec();
    h.state_mut().show_page(order[0]).unwrap();
    h.run_steps(3);
    (tmp, h)
}

/// The revision pill's accessible label: `Revision pill: Rev B C*`.
fn pill(h: &mut H) -> String {
    h.run_steps(3);
    h.query_all_by_label_contains("Revision pill").next().and_then(|n| n.accesskit_node().label()).unwrap_or_default()
}

fn branch<'a>(rows: &'a Value, name: &str) -> &'a Value {
    rows["branches"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap_or_else(|| panic!("{name}: {rows}"))
}

#[test]
fn the_revision_pill_names_the_newest_issued_revision() {
    let (_tmp, mut h) = demo("pill");
    ok(&mut h, r#"revision {"description":"First issue","drawn":"CVA"}"#);
    ok(&mut h, "issuerevision {}");
    ok(&mut h, r#"revision {"description":"Sent for approval","drawn":"CVA"}"#);
    ok(&mut h, "issuerevision {}");
    ok(&mut h, r#"wire {"points":[[0,190],[30,190]]}"#);
    let label = pill(&mut h);
    let issued: Vec<String> = {
        let d = doc(&mut h);
        ecad_electrical::releases::revisions::issued(&d).iter().map(|r| r.rev().to_string()).collect()
    };
    let newest = issued.first().cloned().unwrap();
    assert_eq!(issued.len(), 2, "{issued:?}");
    assert!(label.contains(&format!("Rev {newest} ")), "the newest issued revision, {newest}, in {label:?}");
    assert!(!label.contains(&format!("Rev {} ", issued[1])), "not the oldest in {label:?}");
}

#[test]
fn a_branch_with_a_change_counts_its_steps_ahead() {
    let (_tmp, mut h) = demo("ahead");
    ok(&mut h, r#"revision {"description":"First issue","drawn":"CVA"}"#);
    ok(&mut h, "issuerevision {}");
    ok(&mut h, r#"branch {"name":"Option C"}"#);
    ok(&mut h, r#"wire {"points":[[0,180],[30,180]]}"#);
    let on_branch = h.state_mut().cad.run("branches", json!({})).unwrap();
    let c = branch(&on_branch, "Option C");
    assert_eq!(c["current"], true, "the new branch is shown: {on_branch}");
    ok(&mut h, r#"switchbranch {"branch":"main"}"#);
    ok(&mut h, r#"wire {"points":[[0,190],[30,190]]}"#);
    // A branch numbers its own steps from 1: its head is one, the wire.
    let rows = h.state_mut().cad.run("branches", json!({})).unwrap();
    assert_eq!(branch(&rows, "Option C")["head"], 1, "{rows}");
    // The History panel says so.
    h.state_mut().set_left_tab(ecad_app::shell::state::LeftTab::History);
    h.run_steps(6);
    let painted: Vec<String> = h
        .output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    assert!(painted.iter().any(|t| t == "1 ahead"), "one wire drawn on Option C: {painted:?}");
}

#[test]
fn a_checkpoint_is_called_a_checkpoint() {
    let (_tmp, mut h) = demo("checkpoint");
    ok(&mut h, r#"checkpoint {"name":"Before change"}"#);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let label = p.read(&mut t.cad.session, |p, _| p.ledger.log().last().map(|t| t.label.to_string()).unwrap_or_default()).unwrap();
    assert_eq!(label, "Mark checkpoint \"Before change\"");
    let spec = ecad_engine::history::specs().into_iter().find(|s| s.id == "checkpoint").map(|s| s.label.to_string());
    assert_eq!(spec.as_deref(), Some("New Checkpoint"));
}

#[test]
fn an_undo_reads_as_an_undo_in_changes() {
    let (_tmp, mut h) = demo("undo");
    ok(&mut h, r#"wire {"points":[[0,190],[30,190]]}"#);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let label = p.read(&mut t.cad.session, |p, _| p.ledger.log().last().map(|t| t.label.to_string()).unwrap_or_default()).unwrap();
    ok(&mut h, "u");
    h.state_mut().set_left_tab(ecad_app::shell::state::LeftTab::History);
    h.run_steps(6);
    let painted: Vec<String> = h
        .output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    let want = format!("Undo: {label}");
    assert!(painted.iter().any(|t| t.contains(&want)), "{want} in Changes: {painted:?}");
}

/// Every page the window could not draw, with why, from the project's own events.
fn not_drawn(h: &mut H) -> Vec<String> {
    use ecad_engine::history::event_log::EventKind;
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let failed = [EventKind::ProjectionFailed, EventKind::PageUnavailable, EventKind::RecoveryVerificationFailed];
        p.events.events().filter(|e| failed.contains(&e.kind)).map(|e| format!("{:?}: {}", e.page, e.message)).collect()
    })
    .unwrap()
}

#[test]
fn every_page_is_drawn_when_another_branch_is_shown() {
    let (_tmp, mut h) = demo("branch-pages");
    ok(&mut h, r#"wire {"points":[[0,190],[30,190]]}"#);
    ok(&mut h, r#"branch {"name":"Side","switch":false}"#);
    for (i, page) in doc(&mut h).page_order().to_vec().into_iter().enumerate() {
        h.state_mut().show_page(page).unwrap();
        h.run_steps(2);
        ok(&mut h, if i % 2 == 0 { r#"switchbranch {"branch":"Side"}"# } else { r#"switchbranch {"branch":"main"}"# });
        assert_eq!(not_drawn(&mut h), Vec::<String>::new(), "page {} of the book", i + 1);
    }
}

#[test]
fn a_page_is_drawn_on_after_a_branch_a_merge_a_restore_and_their_undo() {
    let (_tmp, mut h) = demo("draw-on");
    let second = doc(&mut h).page_order()[1];
    h.state_mut().show_page(second).unwrap();
    h.run_steps(2);
    let mut y = 150;
    // A step, then a wire drawn on the page as it is now.
    let mut then_wire = |h: &mut H, step: &str| {
        ok(h, step);
        y += 5;
        ok(h, &format!(r#"wire {{"points":[[0,{y}],[30,{y}]]}}"#));
        assert_eq!(not_drawn(h), Vec::<String>::new(), "after {step}");
    };
    then_wire(&mut h, r#"checkpoint {"name":"Before"}"#);
    then_wire(&mut h, r#"branch {"name":"Side"}"#);
    ok(&mut h, "u");
    then_wire(&mut h, "u");
    then_wire(&mut h, r#"switchbranch {"branch":"main"}"#);
    then_wire(&mut h, r#"merge {"from":"Side"}"#);
    ok(&mut h, "u");
    then_wire(&mut h, "undomerge {}");
    then_wire(&mut h, r#"restore {"checkpoint":"Before"}"#);
    ok(&mut h, "u");
    then_wire(&mut h, "u");
}
