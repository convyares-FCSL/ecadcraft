//! Merge headless in the app: on the demo project, a branch
//! changes a device's description and main changes it too; the branch bar's Merge into main…
//! opens the merge dialog with the conflict (Merge disabled until it is chosen), Keep branch
//! then Merge records one merge step on main, the graph shows the join, and a plain undo asks
//! first. Screenshots of the merge and of its undo are written when
//! `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists.
//!
//! UI checks of merge and update from main in the app, by clicks:
//! the branch bar's Merge into main… and Update from main… are visible and work (Cancel writes
//! nothing), Keep main for all, a Now row's right-click menu, F2 renames, the graph reads the next
//! 200 rows at the end of the list, and a version's details name the devices it added.

use crate::canvas::mouse::{Deltas, doc, harness_with, ok, shot};
use crate::checks::ui::demo_file;
use ecad_app::history::panel;
use ecad_file::history::NodeKind;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

type H = Harness<'static, ecad_app::shell::app::App>;

fn save_shot(h: &H, deltas: &Deltas, name: &str) {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&dir);
    if shot(h, deltas, &dir.join(name)).is_none() {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

fn click(h: &mut H, label: &str) {
    // The panels' tabs are reached through the strip and the inspector.
    crate::pages::project_panel::click(h, label);
}

fn last_label(h: &mut H) -> String {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.log().last().map(|t| t.label.to_string()).unwrap_or_default()).unwrap()
}

fn description(h: &mut H, c: ecad_model::DeviceId) -> Option<String> {
    doc(h).devices().get(&c).and_then(|x| x.get("description").map(str::to_string))
}

#[test]
fn the_branch_bar_merges_into_main_through_the_dialog_and_undo_asks_first() {
    let dir = std::env::temp_dir().join(format!("ecad-020b-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    click(&mut h, panel::HISTORY_TAB);
    let (k1, _) = doc(&mut h).devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t == "-K01")).map(|(k, c)| (*k, c.clone())).unwrap();
    // A branch changes -K01's description; main changes it too (a conflict).
    ok(&mut h, r#"branch {"name":"Option B"}"#);
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"description","value":"Branch pump"}}"#, k1.hex()));
    ok(&mut h, r#"wire {"points":[[0,150],[30,150]]}"#);
    ok(&mut h, r#"switchbranch {"branch":"main","save":true}"#);
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"description","value":"Main pump"}}"#, k1.hex()));
    ok(&mut h, r#"switchbranch {"branch":"Option B","save":true}"#);
    h.run_steps(3);
    // The branch bar's Merge into main… opens the dialog, which says it switches first.
    click(&mut h, "ecad.project.branch.merge");
    let d = h.state().dialogs.merge.clone().expect("the merge dialog is open");
    assert!(d.switch_note.as_deref().is_some_and(|n| n.contains("switches to main")), "{:?}", d.switch_note);
    let conflicts = d.preview.conflicts.clone();
    assert_eq!(conflicts.len(), 1, "{:?}", d.preview);
    let id = conflicts[0].id.clone();
    assert_eq!(h.state_mut().branch_info().unwrap().name, "Option B", "nothing switched yet");
    // Merge is disabled until the conflict has a choice.
    click(&mut h, "ecad.merge.ok");
    assert!(h.state().dialogs.merge.is_some(), "a disabled Merge does nothing");
    click(&mut h, &format!("ecad.merge.conflict.{id}.branch"));
    assert!(h.state().dialogs.merge.as_ref().unwrap().preview.unanswered.is_empty());
    save_shot(&h, &deltas, "020-merge.png");
    click(&mut h, "ecad.merge.ok");
    assert!(h.state().dialogs.merge.is_none(), "{:?}", h.state().dialogs.merge.as_ref().and_then(|d| d.error.clone()));
    assert_eq!(h.state_mut().branch_info().unwrap().name, "main");
    assert!(last_label(&mut h).starts_with("Merge \"Option B\" (based on "));
    assert_eq!(description(&mut h, k1).as_deref(), Some("Branch pump"));
    // The graph shows the merge row with its join.
    h.run_steps(2);
    let g = h.state().panel.history.graph().clone();
    assert!(g.nodes.iter().any(|n| n.kind == NodeKind::Merge && n.label == "Merged \"Option B\""), "{:?}", g.nodes);
    // A plain undo asks first; Undo merge takes it back.
    let e = h.state_mut().submit_command("u");
    assert!(e.as_deref().is_some_and(|m| m.contains("undomerge")), "{e:?}");
    h.run_steps(3);
    save_shot(&h, &deltas, "020-undomerge.png");
    click(&mut h, "ecad.undomerge.ok");
    assert_eq!(description(&mut h, k1).as_deref(), Some("Main pump"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn exists(h: &H, label: &str) -> bool {
    crate::common::has_key(h, label)
}

fn log_len(h: &mut H) -> usize {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.log().len()).unwrap()
}

fn branch(h: &mut H) -> String {
    h.state_mut().branch_info().unwrap().name
}

fn echoed(h: &H, part: &str) -> bool {
    h.state().cad.session.log.iter().rev().take(10).any(|l| l.contains(part))
}

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let t = h.state_mut();
    let r = t.cad.session.execute(cmd, &params).unwrap();
    h.run_steps(2);
    r
}

fn status(h: &mut H, name: &str) -> String {
    let b = run(h, "branches", json!({}));
    b["branches"].as_array().unwrap().iter().find(|x| x["name"] == json!(name)).map(|x| x["status"].as_str().unwrap().to_string()).unwrap_or_default()
}

fn opened(tag: &str) -> (H, PathBuf, ecad_model::DeviceId) {
    let dir = std::env::temp_dir().join(format!("ecad-020b-tui-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    click(&mut h, panel::HISTORY_TAB);
    let k1 = doc(&mut h).devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t == "-K01")).map(|(k, _)| *k).unwrap();
    (h, dir, k1)
}

fn setdesc(h: &mut H, k1: ecad_model::DeviceId, v: &str) {
    ok(h, &format!(r#"setprop {{"device":"{}","key":"description","value":"{v}"}}"#, k1.hex()));
}

#[test]
fn quick_start_5j_merge_cancel_merge_and_update_by_clicks() {
    let (mut h, dir, k1) = opened("merge");
    // On main the branch bar's merge buttons are not there (main merges into nothing).
    assert!(!exists(&h, "ecad.project.branch.merge"), "no Merge into on main");
    // user/history.md "Merge a branch into main": a branch, a change and a wire; Merge into main… in the branch bar.
    ok(&mut h, r#"branch {"name":"Option B"}"#);
    h.run_steps(3);
    assert!(exists(&h, "ecad.project.branch.merge") && exists(&h, "ecad.project.branch.update"), "both buttons visible on a branch");
    setdesc(&mut h, k1, "Pump 1");
    ok(&mut h, r#"wire {"points":[[0,150],[30,150]]}"#);
    let n = log_len(&mut h);
    click(&mut h, "ecad.project.branch.merge");
    let d = h.state().dialogs.merge.clone().expect("the merge dialog is open");
    eprintln!(
        "Merge a branch into main, preview: title={} header={} counts={} note={:?}",
        d.preview.title, d.preview.header, d.preview.counts, d.switch_note
    );
    assert_eq!(d.preview.title, "MERGE \"Option B\" INTO main");
    assert!(
        d.switch_note.as_deref().is_some_and(|s| s.contains("switches to main") && s.contains("saving \"Option B\" first")),
        "{:?}",
        d.switch_note
    );
    assert!(d.preview.counts.starts_with("2 changes from the branch") && d.preview.counts.ends_with("0 conflicts"), "{}", d.preview.counts);
    let changes: Vec<String> = d.preview.changes.iter().map(|c| format!("{} {}", c.sign, c.text)).collect();
    eprintln!("Merge a branch into main, changes: {changes:?}");
    assert!(changes.iter().any(|c| c.contains("-K01 · Description") && c.contains("Pump 1")), "{changes:?}");
    assert!(d.close_branch, "Close branch ticked by default");
    // Cancel writes nothing and stays on the branch.
    click(&mut h, "ecad.merge.cancel");
    assert!(h.state().dialogs.merge.is_none());
    assert_eq!((branch(&mut h), log_len(&mut h)), ("Option B".to_string(), n), "Cancel: nothing written, still on the branch");
    // Merge.
    click(&mut h, "ecad.project.branch.merge");
    click(&mut h, "ecad.merge.ok");
    assert!(h.state().dialogs.merge.is_none(), "{:?}", h.state().dialogs.merge.as_ref().and_then(|d| d.error.clone()));
    assert_eq!(branch(&mut h), "main");
    assert!(
        echoed(&h, "Merged \"Option B\" into main (2 changes). Save to keep it."),
        "{:?}",
        h.state().cad.session.log.iter().rev().take(4).collect::<Vec<_>>()
    );
    assert!(echoed(&h, "\"Option B\" was saved; now on main."), "{:?}", h.state().cad.session.log.iter().rev().take(4).collect::<Vec<_>>());
    let g = h.state().panel.history.graph().clone();
    assert!(g.nodes.iter().any(|n| n.kind == NodeKind::Merge && n.label == "Merged \"Option B\""));
    h.state_mut().save().unwrap();
    h.run_steps(2);
    assert_eq!(status(&mut h, "Option B"), "merged");
    // user/history.md "Update a branch from main": Update from main… on a branch after main changed.
    ok(&mut h, r#"branch {"name":"Option D"}"#);
    ok(&mut h, r#"wire {"points":[[0,170],[30,170]]}"#);
    ok(&mut h, r#"switchbranch {"branch":"main","save":true}"#);
    setdesc(&mut h, k1, "Main pump");
    ok(&mut h, r#"switchbranch {"branch":"Option D","save":true}"#);
    h.run_steps(3);
    click(&mut h, "ecad.project.branch.update");
    let d = h.state().dialogs.merge.clone().expect("the update dialog is open");
    eprintln!("Update a branch from main, preview: title={} header={} counts={}", d.preview.title, d.preview.header, d.preview.counts);
    assert!(d.preview.title.starts_with("UPDATE \"Option D\" FROM main"), "{}", d.preview.title);
    assert!(d.preview.header.starts_with("Brings main's changes since"), "{}", d.preview.header);
    assert!(!exists(&h, "ecad.merge.close"), "no Close box on an update");
    click(&mut h, "ecad.merge.ok");
    assert!(h.state().dialogs.merge.is_none(), "{:?}", h.state().dialogs.merge.as_ref().and_then(|d| d.error.clone()));
    assert_eq!(branch(&mut h), "Option D");
    assert!(last_label(&mut h).starts_with("Update from main"), "{}", last_label(&mut h));
    assert!(echoed(&h, "Updated \"Option D\" from main"), "{:?}", h.state().cad.session.log.last());
    let desc = doc(&mut h).devices().get(&k1).and_then(|c| c.get("description").map(str::to_string));
    assert_eq!(desc.as_deref(), Some("Main pump"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn quick_start_5j_keep_main_for_all_then_merge() {
    let (mut h, dir, k1) = opened("allmain");
    ok(&mut h, r#"branch {"name":"Option C"}"#);
    setdesc(&mut h, k1, "Branch pump");
    ok(&mut h, r#"switchbranch {"branch":"main","save":true}"#);
    setdesc(&mut h, k1, "Main pump");
    ok(&mut h, r#"switchbranch {"branch":"Option C","save":true}"#);
    h.run_steps(3);
    click(&mut h, "ecad.project.branch.merge");
    click(&mut h, "ecad.merge.allmain");
    assert!(h.state().dialogs.merge.as_ref().unwrap().preview.unanswered.is_empty());
    let n = log_len(&mut h);
    click(&mut h, "ecad.merge.ok");
    let still_open = h.state().dialogs.merge.as_ref().map(|d| (d.error.clone(), d.preview.counts.clone()));
    eprintln!(
        "Keep main for all + Merge: dialog {:?}; branch {}; steps {} -> {}; echo {:?}",
        still_open,
        branch(&mut h),
        n,
        log_len(&mut h),
        h.state().cad.session.log.iter().rev().take(3).collect::<Vec<_>>()
    );
    h.state_mut().save().unwrap();
    h.run_steps(2);
    assert_eq!(status(&mut h, "Option C"), "merged", "Keep main for all with Close branch ticked closes the branch");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn now_row_right_click_f2_rename_and_graph_paging() {
    let (mut h, dir, _) = opened("menu");
    ok(&mut h, r#"branch {"name":"Option B"}"#);
    h.run_steps(3);
    // F2 on a branch with the History tab shown: the Rename dialog.
    h.key_press(egui::Key::F2);
    h.run_steps(3);
    let dlg = format!("{:?}", h.state().panel.history.dialog);
    assert!(dlg.starts_with("Some(Rename"), "{dlg}");
    h.state_mut().panel.history.dialog = None;
    h.run_steps(2);
    // Right-click on main's row in Branches: Switch to "main"; on the branch's own
    // row: Merge into main…, Update from main…, Rename, Archive.
    h.get_by_label("Branch main").click_secondary();
    h.run_steps(3);
    assert!(exists(&h, "Switch to \"main\""), "main's Now row menu");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    h.get_by_label("Branch Option B").click_secondary();
    h.run_steps(3);
    for item in ["Merge into main…", "Update from main…", "Rename branch…", "Archive branch…"] {
        assert!(menu_item(&h, item).is_some(), "{item} in the Now row menu");
    }
    menu_item(&h, "Merge into main…").expect("the menu's Merge into main…").click();
    h.run_steps(3);
    assert!(h.state().dialogs.merge.is_some(), "the menu's Merge into main… opens the dialog");
    click(&mut h, "ecad.merge.cancel");
    // Paging: more than 200 rows on main.
    ok(&mut h, r#"switchbranch {"branch":"main","save":true}"#);
    for i in 0..230 {
        let y = 200 + i;
        ok(&mut h, &format!(r#"wire {{"points":[[0,{y}],[10,{y}]]}}"#));
        ok(&mut h, &format!(r#"checkpoint {{"name":"v{i}"}}"#));
    }
    h.run_steps(3);
    let g = h.state().panel.history.graph().clone();
    eprintln!("paging: {} rows, more = {}", g.nodes.len(), g.more);
    assert!(g.more && g.nodes.len() <= 210, "the first page: {} rows, more {}", g.nodes.len(), g.more);
    let first = g.nodes.len();
    // Scroll History to its end, where Versions' "Show older versions" reads the next
    // page.
    h.state_mut().panel.history.folded.insert("changes");
    h.run_steps(2);
    let row = h.get_by_label("Section Branches").rect().center();
    for _ in 0..80 {
        h.event(egui::Event::PointerMoved(row));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Page,
            delta: egui::vec2(0.0, -5.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(1);
    }
    h.get_by_label(ecad_app::history::panel::OLDER).click();
    h.run_steps(4);
    let g = h.state().panel.history.graph().clone();
    eprintln!("paging after scroll: {} rows, more = {}", g.nodes.len(), g.more);
    assert!(g.nodes.len() > first, "scrolled to the end, the next 200 rows are read");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_versions_details_name_the_devices_it_added() {
    let (mut h, dir, _) = opened("names");
    ok(&mut h, r#"checkpoint {"name":"Before"}"#);
    h.state_mut().save().unwrap();
    let placed = run(&mut h, "place", json!({"symbol": "coil", "at": [60, 150]}));
    let c = ecad_model::DeviceId::parse(placed["device"].as_str().unwrap()).unwrap();
    let tag = doc(&mut h).devices().get(&c).and_then(|x| x.tag_shown()).unwrap();
    ok(&mut h, r#"checkpoint {"name":"After"}"#);
    h.state_mut().save().unwrap();
    let info = run(&mut h, "pointinfo", json!({"checkpoint": "After"}));
    eprintln!("pointinfo After: {info}");
    let s = info.to_string();
    assert!(s.contains(&format!("{tag} added")), "the summary names {tag}: {s}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The open menu's entry `label`: the branch bar's buttons say the same words.
fn menu_item<'h>(h: &'h H, label: &'h str) -> Option<egui_kittest::Node<'h>> {
    use egui_kittest::kittest::NodeT;
    h.query_all_by_label(label).find(|n| !n.accesskit_node().author_id().is_some_and(|a| a.starts_with("ecad.project.branch")))
}
