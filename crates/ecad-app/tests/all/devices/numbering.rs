//! Numbering headless in the app: on the demo project, the Renumber
//! dialog by element name (preview, Apply, one step), the Devices tab's clash buttons (Swap first),
//! Project settings' provisional tags, the Checks rows, the Issue Revision prompt with Finalise
//! numbering now, and the merge dialog's Make them one device. Screenshots of each
//! are written when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists.

use crate::common::ById;
use std::path::PathBuf;
use std::sync::Arc;

use ecad_model::DeviceId;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use {ecad_app::checks::panel, ecad_app::pages::project_panel};

use crate::canvas::mouse::{Deltas, doc, harness_with, ok, shot};
use crate::checks::ui::demo_file;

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

fn head(h: &mut H) -> u64 {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
}

fn tagged(h: &mut H, t: &str) -> DeviceId {
    doc(h).devices().iter().find(|(_, c)| c.tag().is_some_and(|x| x == t)).map(|(k, _)| *k).unwrap()
}

fn open(dir_name: &str) -> (tempfile::TempDir, H, Deltas) {
    let tmp = tempfile::Builder::new().prefix(&format!("{dir_name}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h, deltas)
}

#[test]
fn renumber_dialog_swap_provisional_checks_and_issue_by_element_name() {
    let (_tmp, mut h, deltas) = open("ecad-026-ui");
    // Renumber… from the Numbering group: the dialog with its preview.
    h.state_mut().tool("ecad.renumber").unwrap();
    h.run_steps(3);
    let d = h.state().dialogs.renumber.clone().expect("the dialog is open");
    assert!(d.preview.summary.contains("to change"), "{:?}", d.preview);
    for name in [
        "ecad.renumber.kind.devices",
        "ecad.renumber.scope.all",
        "ecad.renumber.start",
        "ecad.renumber.digits",
        "ecad.renumber.apply",
        "ecad.renumber.cancel",
    ] {
        assert!(h.query_by_id(name).is_some(), "{name}");
    }
    // A start that shifts every tag, so there is something to apply.
    h.state_mut().dialogs.renumber.as_mut().unwrap().start = "2".into();
    let ask = h.state().dialogs.renumber.as_ref().unwrap().params(true).unwrap();
    let pv = h.state_mut().renumber_call(ask).unwrap();
    h.state_mut().dialogs.renumber.as_mut().unwrap().preview = pv.preview().unwrap_or_default();
    h.run_steps(3);
    save_shot(&h, &deltas, "026-renumber.png");
    let before = head(&mut h);
    click(&mut h, "ecad.renumber.apply");
    assert!(h.state().dialogs.renumber.is_none(), "Apply closes the dialog");
    assert_eq!(head(&mut h), before + 1, "one step");
    ok(&mut h, "u");
    assert_eq!(head(&mut h), before + 2);

    // The Devices tab: a taken tag offers Swap first; Swap is one step.
    ok(&mut h, r#"place {"symbol":"coil","at":[400,60],"tag":"-K02"}"#);
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Devices);
    let (k1, k2) = (tagged(&mut h, "-K01"), tagged(&mut h, "-K02"));
    h.state_mut().panel.devices.selected = Some(k2);
    h.state_mut().panel_action(project_panel::Action::SetDeviceProperty { component: k2, key: "tag", value: "-K01".into(), conflict: None });
    h.run_steps(3);
    assert!(h.query_by_id("ecad.tagclash.swap").is_some(), "Swap is offered");
    assert!(h.query_by_id("ecad.tagclash.merge").is_some() && h.query_by_id("ecad.tagclash.next").is_some());
    save_shot(&h, &deltas, "026-swap.png");
    let before = head(&mut h);
    click(&mut h, "ecad.tagclash.swap");
    assert_eq!(head(&mut h), before + 1, "{:?}", h.state().panel.devices.error);
    let d = doc(&mut h);
    assert_eq!((d.devices()[&k1].tag().unwrap(), d.devices()[&k2].tag().unwrap()), ("-K02", "-K01"));

    // Provisional tags (Project settings → Numbering, typed here), a new coil and a new net.
    ok(&mut h, r#"numbering {"provisional":true}"#);
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    ok(&mut h, r#"place {"symbol":"coil","at":[150,60]}"#);
    crate::common::points_at(h.state_mut(), &[(150.0, 20.0), (190.0, 20.0)]);
    ok(&mut h, r#"wire {"points":[[150,20],[190,20]],"potential":"24V"}"#);
    ok(&mut h, "zoom e");
    h.run_steps(3);
    assert!(doc(&mut h).devices().values().any(|c| c.tag_shown().as_deref() == Some("-K?1")));
    save_shot(&h, &deltas, "026-provisional.png");
    click(&mut h, panel::CHECKS_TAB);
    h.run_steps(3);
    assert!(h.query_all_by_label(panel::FINALISE).count() >= 2, "Finalise on the provisional rows");
    save_shot(&h, &deltas, "026-checks.png");

    // Issue Revision with provisional items: the prompt, then Finalise numbering now.
    for (f, v) in [("rev", "1"), ("description", "First issue"), ("drawn", "CV")] {
        ok(&mut h, &format!("revision {}", json!({f: v})));
    }
    h.state_mut().open_revisions();
    h.run_steps(3);
    click(&mut h, "ecad.revisions.issue");
    click(&mut h, "Issue");
    assert!(h.state().dialogs.issue_prompt.is_some(), "the provisional question");
    for name in ["ecad.issue.finalise", "ecad.issue.anyway", "ecad.issue.cancel"] {
        assert!(h.query_by_id(name).is_some(), "{name}");
    }
    save_shot(&h, &deltas, "026-issue.png");
    let before = head(&mut h);
    click(&mut h, "ecad.issue.finalise");
    assert!(h.state().dialogs.renumber.as_ref().is_some_and(|d| d.finalise), "Finalise numbering opens");
    click(&mut h, "ecad.renumber.apply");
    assert_eq!(head(&mut h), before + 2, "Finalise, then the issue");
    assert!(!doc(&mut h).devices().values().any(|c| c.tag().is_some_and(|t| t.contains('?'))));
    drop(h);
}

#[test]
fn the_merge_dialog_offers_make_them_one_device() {
    let (_tmp, mut h, deltas) = open("ecad-026-merge");
    ok(&mut h, r#"branch {"name":"Option E"}"#);
    ok(&mut h, r#"place {"symbol":"no","at":[300,300],"tag":"-K40"}"#);
    ok(&mut h, r#"switchbranch {"branch":"main"}"#);
    ok(&mut h, r#"place {"symbol":"coil","at":[300,340],"tag":"-K40"}"#);
    h.run_steps(2);
    h.state_mut().ask_merge(ecad_app::history::merge_dialog::MergeTarget::new("Option E", None));
    h.run_steps(3);
    let d = h.state().dialogs.merge.clone().expect("the merge dialog is open");
    let k = d.preview.conflicts.iter().find(|k| k.kind == ecad_model::merge::state::ConflictKind::Tag).cloned().expect("a tag conflict");
    let id = k.id;
    assert!(h.query_by_id(&format!("ecad.merge.conflict.{id}.one")).is_some(), "Make them one device");
    save_shot(&h, &deltas, "026-merge-one.png");
    click(&mut h, &format!("ecad.merge.conflict.{id}.one"));
    let before = head(&mut h);
    click(&mut h, "ecad.merge.ok");
    assert_eq!(head(&mut h), before + 1, "one merge step: {:?}", h.state().dialogs.merge.as_ref().map(|d| d.error.clone()));
    let n = doc(&mut h).devices().values().filter(|c| c.tag().is_some_and(|t| t == "-K40")).count();
    assert_eq!(n, 1, "one device");
    drop(h);
}

/// Renumber wires with Clear ticked: the preview lists a typed (fixed) number as one that changes, and Apply takes it
/// off and numbers the wire anew in one step. Clear is offered for wires and takes every wire (Which: All).
#[test]
fn renumber_wires_clear_takes_a_fixed_number_off_in_one_step() {
    use ecad_electrical::numbering::commands::RowChange;
    use ecad_model::connectivity::wiring;
    let (_tmp, mut h, deltas) = open("ecad-wirenum-clear");
    let d = doc(&mut h);
    let w = d.wires().keys().copied().find(|w| !wiring::is_core(&d, *w) && wiring::wire_number(&d, *w).is_some()).expect("a numbered wire");
    ok(&mut h, &format!(r#"wirenumber {{"wire":"{}","value":"500"}}"#, w.hex()));
    assert!(doc(&mut h).wires()[&w].number_fixed(), "typed: fixed");
    h.state_mut().tool("ecad.renumberwires").unwrap();
    h.run_steps(3);
    assert!(h.query_by_id("ecad.renumber.clearfixed").is_some(), "Clear is offered for wires");
    let preview = |h: &mut H| {
        let ask = h.state().dialogs.renumber.as_ref().unwrap().params(true).unwrap();
        let pv = h.state_mut().renumber_call(ask).unwrap().preview().unwrap_or_default();
        h.state_mut().dialogs.renumber.as_mut().unwrap().preview = pv.clone();
        h.run_steps(3);
        pv.rows.into_iter().find(|r| r.old == "500").map(|r| r.change)
    };
    assert_eq!(preview(&mut h), Some(RowChange::Fixed), "kept without Clear");
    h.state_mut().dialogs.renumber.as_mut().unwrap().clear_fixed = true;
    assert_eq!(preview(&mut h), Some(RowChange::Change), "Clear renumbers it");
    save_shot(&h, &deltas, "wirenum-renumber-clear.png");
    // Clear takes every wire: refused with another scope.
    let other = h.state_mut().cad.run("renumber", json!({"kind": "wires", "scope": "provisional", "clear_fixed": true, "preview": true}));
    assert!(other.is_err(), "{other:?}");
    let before = head(&mut h);
    click(&mut h, "ecad.renumber.apply");
    assert!(h.state().dialogs.renumber.is_none(), "Apply closes the dialog");
    assert_eq!(head(&mut h), before + 1, "one step");
    let d = doc(&mut h);
    assert!(!d.wires()[&w].number_fixed(), "no longer fixed");
    assert_ne!(wiring::wire_number(&d, w).as_deref(), Some("500"), "numbered anew");
}

/// The Renumber dialog says the order a wire run takes: potential first, then the page, then down each column or
/// along each row as the project's `wiring.number_order` says; devices keep page, column, row.
#[test]
fn renumber_dialog_order_names_the_wire_runs_order() {
    let (_tmp, mut h, _) = open("ecad-wirenum-order");
    h.state_mut().tool("ecad.renumberwires").unwrap();
    h.run_steps(3);
    let order = |h: &H| h.state().dialogs.renumber.as_ref().unwrap().order_words();
    let columns = order(&h);
    assert!(columns.starts_with("potential"), "{columns}");
    assert!(columns.contains("column"), "{columns}");
    h.state_mut().dialogs.renumber = None;
    ok(&mut h, r#"setdefault {"key":"wiring.number_order","value":"rows"}"#);
    h.state_mut().tool("ecad.renumberwires").unwrap();
    h.run_steps(3);
    let rows = order(&h);
    assert!(rows.starts_with("potential") && rows.contains("row") && !rows.contains("column"), "{rows}");
    h.state_mut().dialogs.renumber = None;
    h.state_mut().tool("ecad.renumber").unwrap();
    h.run_steps(3);
    assert!(!order(&h).contains("potential"), "devices: {}", order(&h));
}
