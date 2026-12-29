//! Release headless in the app: on the demo, the Release dialog lists
//! the check by group, a row goes to its place with the dialog still open, Release writes the
//! folder and closes, the Revisions window's Folder cell reads Open, and writing an issued
//! revision again into its existing folder asks first (Keep both). Screenshots are written when
//! `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; they are
//! never committed.

use crate::common::ById;
use std::path::PathBuf;
use std::sync::Arc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, doc, harness_with, head, ok, shot};
use crate::checks::ui::demo_file;

type H = Harness<'static, ecad_app::shell::app::App>;

fn save(h: &H, deltas: &Deltas, name: &str) {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&dir);
    if shot(h, deltas, &dir.join(name)).is_none() {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

fn click(h: &mut H, label: &str) {
    crate::common::get_by_key(h, label).click();
    h.run_steps(4);
}

#[test]
fn the_release_dialog_checks_releases_and_asks_before_replacing() {
    let tmp = tempfile::Builder::new().prefix("ecad-027-ui-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = demo_file(&dir);
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"projectprops {"drawing_number": "D-1001"}"#);
    // The demo's unwired GNYE core is an error until ticked Not used; this
    // test is the release dialog's, so it is ticked here.
    let w01 = crate::pages::project_panel::doc(&mut h).cables_tagged("-W01")[0];
    ok(&mut h, &format!(r#"setprop {{"cable": "{}", "key": "unused.GNYE", "value": "yes"}}"#, w01.hex()));

    // Release ▸ Revisions ▸ Release on the ribbon opens the dialog: Rev 1, its fields empty, Release
    // disabled until Description is filled.
    h.state_mut().open_revisions_tab();
    h.run_steps(3);
    assert!(h.state().dialogs.release.is_none(), "entering Publish opens no dialog");
    click(&mut h, "Release");
    h.run_steps(2);
    assert!(h.state().dialogs.release.is_some(), "the dialog is open");
    let d = h.state().dialogs.release.clone().unwrap();
    assert_eq!(d.view.as_ref().unwrap().rev, "1");
    assert_eq!(d.blocked().as_deref(), Some(ecad_electrical::releases::revisions::FILL_FIRST));
    assert!(h.query_by_id("ecad.release.go").is_some());
    assert!(h.query_by_id("ecad.release.group.open-ends").is_some() || h.query_by_id("ecad.release.group.parts").is_some(), "the check is grouped");
    // The fields write `revision` (one transaction each, as in Revisions).
    let before = head(&mut h);
    ok(&mut h, r#"revision {"description": "First issue", "drawn": "CVA"}"#);
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 1);
    let d = h.state().dialogs.release.clone().unwrap();
    assert_eq!(d.fields[2], "First issue", "the dialog follows the project");
    assert_eq!(d.blocked(), None);
    save(&h, &deltas, "027-release.png");
    // One tick for each report: what was written before is ticked. Taking one off is one step, and the file is not written.
    let ticked = |h: &H| -> Vec<String> {
        let d = h.state().dialogs.release.as_ref().unwrap();
        d.view.as_ref().unwrap().ticks.iter().filter(|t| t.on).map(|t| t.name.clone()).collect()
    };
    let shipped = ["Parts list", "Device list", "Wire list", "Wire types", "Cable schedule", "Terminal list", "Connector plan", "I/O list"];
    assert_eq!(ticked(&h), shipped);
    let tick_id = |r: ecad_model::ReportId| format!("ecad.release.report.{}", r.hex());
    let before = head(&mut h);
    click(&mut h, &tick_id(ecad_model::objects::report::DEVICE_LIST));
    click(&mut h, &tick_id(ecad_model::objects::report::PURCHASE_LIST));
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 2);
    let now = ticked(&h);
    assert!(!now.contains(&"Device list".to_string()) && now.contains(&"Purchase list".to_string()), "{now:?}");
    save(&h, &deltas, "release-ticks.png");
    // A row goes to its place; the dialog stays open.
    let row = ["open-ends", "parts", "orphans", "other"].iter().map(|g| format!("ecad.release.row.{g}.0")).find(|l| h.query_by_id(l).is_some());
    if let Some(l) = row {
        click(&mut h, &l);
        assert!(h.state().dialogs.release.is_some(), "still open");
    }

    // Release: the folder is written beside the project, the dialog closes, the project is saved.
    let before = head(&mut h);
    click(&mut h, "ecad.release.go");
    assert!(h.state().dialogs.release.is_none(), "closed after releasing");
    assert_eq!(head(&mut h), before + 1, "Issue Rev 1");
    let out = dir.join("release").join("Rev 1");
    assert!(out.join("release.json").exists(), "{out:?}");
    assert!(out.join("D-1001 Rev 1.pdf").exists());
    assert!(out.join("D-1001 Rev 1 Purchase list.csv").exists() && !out.join("D-1001 Rev 1 devices.csv").exists(), "as ticked");

    // Revisions: Rev 1's Folder cell reads Open.
    h.state_mut().open_revisions();
    h.run_steps(3);
    let r = h.state().dialogs.revisions.clone().unwrap();
    assert!(r.issued[0].folder_exists, "{:?}", r.issued[0]);
    assert!(h.query_by_id("ecad.revisions.folder.1").is_some());
    assert!(h.query_by_id("ecad.revisions.release").is_some());
    save(&h, &deltas, "027-revisions.png");

    // The next release: three rows for who drew, checked and approved it. Beside a blank name the last release's is
    // offered, beside a name with no date today's; both are the revision's as soon as they are taken.
    h.state_mut().dialogs.revisions = None;
    ok(&mut h, r#"revision {"description": "Pump starter added", "checked": "JB", "fields": {"checked_date": "2026-12-01"}}"#);
    h.state_mut().open_release(None);
    h.run_steps(3);
    for f in ["drawn", "drawn_date", "checked", "checked_date", "approved", "approved_date"] {
        assert!(h.query_by_id(&format!("ecad.release.{f}")).is_some(), "{f}");
    }
    assert_eq!(h.state().dialogs.release.as_ref().unwrap().blocked(), None, "nobody named stops nothing");
    assert!(h.query_by_id("ecad.release.approved.last").is_none(), "nobody approved Rev 1");
    save(&h, &deltas, "release-people-offered.png");
    click(&mut h, "ecad.release.drawn.last");
    click(&mut h, "ecad.release.drawn.today");
    let pending = |h: &mut H| ecad_electrical::releases::revisions::pending(&doc(h)).unwrap();
    assert_eq!(pending(&mut h).get("drawn"), "CVA");
    assert_eq!(pending(&mut h).get("drawn_date"), ecad_engine::pages::commands::sheets::today().unwrap());
    assert_eq!(pending(&mut h).get("checked_date"), "2026-12-01");
    save(&h, &deltas, "release-people.png");

    // Writing Rev 1 again into its folder asks first; Keep both writes `Rev 1 (2)`.
    h.state_mut().dialogs.revisions = None;
    h.state_mut().open_release(Some("1".into()));
    h.run_steps(3);
    let before = head(&mut h);
    click(&mut h, "ecad.release.go");
    assert!(h.state().dialogs.release.as_ref().and_then(|d| d.exists.clone()).is_some_and(|q| q.contains("exists (")), "the question");
    save(&h, &deltas, "027-exists.png");
    click(&mut h, "ecad.release.exists.keep-both");
    assert!(dir.join("release").join("Rev 1 (2)").join("release.json").exists());
    assert_eq!(head(&mut h), before, "nothing recorded");

    // As the desktop runs it: an issued revision's check is worked out on the background pool,
    // the dialog saying Running… until it lands.
    h.state_mut().dialogs.release = None;
    h.state_mut().builds_inline = false;
    h.state_mut().open_release(Some("1".into()));
    assert!(h.state().dialogs.release.as_ref().is_some_and(|d| d.view.is_none() && d.error.is_none()), "Running… first");
    assert!(h.state_mut().release_build.wait(std::time::Duration::from_secs(60)), "the build ends");
    h.run_steps(3);
    let v = h.state().dialogs.release.as_ref().and_then(|d| d.view.clone()).expect("the view landed");
    assert_eq!((v.rev.as_str(), v.issued.as_deref()), ("1", Some("1")));
    // The pending revision's rows are sorted and grouped on the pool too; only the shown rows
    // are kept, each with its place in words.
    h.state_mut().dialogs.release = None;
    h.state_mut().open_release(None);
    assert!(h.state().dialogs.release.as_ref().is_some_and(|d| d.view.is_none() && d.error.is_none()), "Running… first");
    assert!(h.state_mut().release_build.wait(std::time::Duration::from_secs(60)), "the build ends");
    h.run_steps(3);
    let v = h.state().dialogs.release.as_ref().and_then(|d| d.view.clone()).expect("the view landed");
    assert!(v.issued.is_none() && v.rev != "1", "{}", v.rev);
    for (g, total, rows) in &v.groups {
        // The dialog shows 5 rows a group.
        assert!(rows.len() <= (*total).min(5), "{g:?}");
        assert!(rows.iter().all(|(c, place)| c.page.is_none() || !place.is_empty()), "the shown rows are worded");
    }
    h.state_mut().builds_inline = true;
}

/// Ticking `Release with 1 error` takes the warning away but keeps its room: Release stays where the pointer
/// is. The Revisions window's pending row says `pending` whole, on one line.
#[test]
fn ticking_release_with_errors_leaves_release_in_place_and_pending_reads_whole() {
    let dir = std::env::temp_dir().join(format!("ecad release tick {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"revision {"description": "First issue", "drawn": "CVA"}"#);
    // An error: -H02 draws 10 A from -G01, a 5 A supply.
    let h02 = doc(&mut h).components_tagged("-H02")[0];
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"rating.current","value":"10 A"}}"#, h02.hex()));
    h.state_mut().open_revisions_tab();
    h.run_steps(3);
    click(&mut h, "Release");
    h.run_steps(3);
    assert!(h.state().dialogs.release.as_ref().and_then(|d| d.view.as_ref()).is_some_and(|v| v.errors > 0), "the demo has an error");
    assert!(h.query_by_id("ecad.release.why").is_some(), "Release is greyed and says why");
    let at = h.get_by_id("ecad.release.go").rect();
    click(&mut h, "ecad.release.accept");
    h.run_steps(3);
    assert!(h.state().dialogs.release.as_ref().is_some_and(|d| d.accept && d.blocked().is_none()), "ticked, Release can be pressed");
    assert!(h.query_by_id("ecad.release.why").is_none(), "the warning is gone");
    assert_eq!(h.get_by_id("ecad.release.go").rect(), at, "Release stays where it was");

    h.state_mut().dialogs.release = None;
    h.state_mut().open_revisions();
    h.run_steps(4);
    let line = ecad_widgets::tokens::ui_type::SMALL.line;
    let shown: Vec<_> = h.query_all_by_label("pending").map(|n| n.rect()).collect();
    assert!(!shown.is_empty() && shown.iter().all(|r| r.height() < 1.5 * line), "one line, not cut into letters: {shown:?}");
    let _ = std::fs::remove_dir_all(dir);
}
