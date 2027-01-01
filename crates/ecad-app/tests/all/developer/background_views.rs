//! The Checks list and the report models are built on the background pool: the Checks tab, the parts list and the
//! pre-release check say "Running…" until they first are, and an edit is taken in by a later frame, never by its own.

use crate::common::submit as ok;
use std::time::Duration;

use ecad_app::shell::app::App;
use eframe::egui;

const WAIT: Duration = Duration::from_secs(30);

fn new_app() -> App {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    t.builds_inline = false;
    t
}

fn frame(t: &mut App, ctx: &egui::Context) {
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        t.logic(ui.ctx());
        t.ui(ui);
    });
    out.textures_delta.clear();
}

fn project<R>(t: &mut App, f: impl FnOnce(&mut ecad_engine::Project) -> R) -> R {
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, f).unwrap()
}

/// The builds that run are done; the next frame puts them in.
fn wait(t: &mut App) {
    assert!(project(t, |p| p.warm.wait(WAIT)));
}

/// How many rows the Checks tab has, and how many there are.
fn checks(t: &mut App) -> (usize, usize) {
    (t.panel.checks.source.open_rows().len(), project(t, |p| p.checks().rows().count()))
}

#[test]
fn the_checks_tab_waits_for_its_first_build_and_then_has_the_edits_made_meanwhile() {
    let mut t = new_app();
    ok(&mut t, r#"place {"at":[50,0],"rotation":0}"#);
    t.follow_lists();
    assert!(t.panel.checks.building, "the first build is running, not done");
    ok(&mut t, r#"place {"at":[100,0],"rotation":90}"#);
    wait(&mut t);
    t.follow_lists();
    assert!(!t.panel.checks.building);
    let (shown, there) = checks(&mut t);
    assert!(shown == there && shown > 0, "{shown} of {there} rows shown");
}

#[test]
fn an_edits_own_frame_takes_no_list_in_and_a_later_one_does() {
    let mut t = new_app();
    let ctx = egui::Context::default();
    frame(&mut t, &ctx);
    frame(&mut t, &ctx);
    wait(&mut t);
    frame(&mut t, &ctx);
    let before = t.panel.checks.source.open_rows().len();
    ok(&mut t, r#"place {"at":[50,0],"rotation":0}"#);
    frame(&mut t, &ctx);
    assert_eq!(t.panel.checks.source.open_rows().len(), before, "the edit's own frame draws its page and no more");
    frame(&mut t, &ctx);
    let (shown, there) = checks(&mut t);
    assert!(shown == there && shown > before, "{before}, then {shown} of {there} rows shown");
}

#[test]
fn the_parts_list_says_running_once_and_then_keeps_its_rows_until_the_next_are_there() {
    let mut t = new_app();
    let ctx = egui::Context::default();
    ok(&mut t, r#"place {"at":[50,0],"rotation":0}"#);
    t.show_list(ecad_app::shell::ListsView::Reports);
    t.dialogs.reports.as_mut().expect("the lists").parts_shown = true;
    t.refresh_reports();
    let building = |t: &App| t.dialogs.reports.as_ref().unwrap().building;
    assert!(building(&t), "the first build is running");
    let settle = |t: &mut App| {
        for _ in 0..4 {
            wait(t);
            frame(t, &ctx);
        }
    };
    settle(&mut t);
    assert!(!building(&t));
    let shown = |t: &mut App| t.dialogs.reports.as_ref().unwrap().models_shown();
    let first = shown(&mut t);
    assert_eq!(first, project(&mut t, |p| p.last_reports().map(|o| o.rows.build_id)), "the rows of the models as they are");
    ok(&mut t, r#"place {"at":[100,0],"rotation":90}"#);
    t.refresh_reports();
    assert!(!building(&t), "the last rows stay while the next are worked out");
    settle(&mut t);
    assert!(project(&mut t, |p| p.derived().reports_current()), "brought up to date because it is on screen");
    assert_ne!(shown(&mut t), first, "the rows of the models with the edit");
}

#[test]
fn the_pre_release_check_waits_for_the_lists_and_has_the_edits_made_meanwhile() {
    let mut t = new_app();
    ok(&mut t, r#"place {"at":[50,0],"rotation":0}"#);
    t.open_release(None);
    assert!(t.dialogs.release.as_ref().is_some_and(|d| d.view.is_none()), "Running… first");
    ok(&mut t, r#"place {"at":[100,0],"rotation":90}"#);
    // The lists, then the dialog's own view (its rows sorted and grouped), are each built on the pool.
    for _ in 0..6 {
        wait(&mut t);
        assert!(t.release_build.wait(WAIT));
        t.refresh_release();
    }
    assert!(t.dialogs.release.as_ref().is_some_and(|d| d.view.is_some()), "the check is there");
}

/// A parts list page, drawn once, then an edit that adds a part to it with page 1 in front.
fn a_list_behind_the_project(t: &mut App, ctx: &egui::Context) -> (ecad_model::PageId, ecad_model::PageId, Option<u64>) {
    ok(t, r#"place {"at":[50,0],"rotation":0}"#);
    let drawn = project(t, |p| p.active_page().unwrap());
    ok(t, r#"newpage {"report":"Parts list"}"#);
    let list = project(t, |p| p.active_page().unwrap());
    t.show_page(drawn).unwrap();
    project(t, |p| p.reports().build_id);
    frame(t, ctx);
    (drawn, list, project(t, |p| p.last_reports().map(|o| o.rows.build_id)))
}

fn built(t: &mut App) -> Option<u64> {
    project(t, |p| p.last_reports().map(|o| o.rows.build_id))
}

#[test]
fn a_list_in_the_preview_keeps_its_rows_at_an_edit_and_is_drawn_again_when_the_next_are_there() {
    let mut t = new_app();
    let ctx = egui::Context::default();
    let (_, list, first) = a_list_behind_the_project(&mut t, &ctx);
    t.preview_page(list);
    frame(&mut t, &ctx);
    let drawn = |t: &App| t.dialogs.preview.as_ref().unwrap().projections;
    let before = drawn(&t);
    ok(&mut t, r#"place {"at":[100,0],"rotation":90}"#);
    frame(&mut t, &ctx);
    assert_eq!((built(&mut t), drawn(&t)), (first, before), "the edit's frame works no reports out");
    frame(&mut t, &ctx);
    assert_eq!(built(&mut t), first, "they are being built off the thread");
    wait(&mut t);
    frame(&mut t, &ctx);
    assert!(project(&mut t, |p| p.derived().reports_current()));
    assert!(built(&mut t) != first && drawn(&t) > before, "the preview followed");
}

#[test]
fn a_page_drawn_again_in_the_preview_keeps_its_picture_until_the_next_is_made() {
    let mut t = new_app();
    let ctx = egui::Context::default();
    let (_, list, _) = a_list_behind_the_project(&mut t, &ctx);
    t.preview_page(list);
    frame(&mut t, &ctx);
    let counts = |t: &App| t.dialogs.preview.as_ref().map(|v| (v.projections, v.draws)).unwrap();
    let edit_and_follow = |t: &mut App, line: &str| {
        ok(t, line);
        frame(t, &ctx);
        frame(t, &ctx);
        wait(t);
    };
    let first = counts(&t);
    edit_and_follow(&mut t, r#"place {"at":[100,0],"rotation":90}"#);
    frame(&mut t, &ctx);
    let followed = counts(&t);
    assert!(followed.0 > first.0 && followed.1 == first.1, "projected again, the picture not made in that frame: {first:?}, {followed:?}");
    assert!(t.dialogs.preview.as_mut().unwrap().pictures.wait(WAIT));
    frame(&mut t, &ctx);
    assert!(counts(&t).1 > first.1, "and shown when it is made");
    // A screenshot has no later frame to see it in.
    let before = counts(&t);
    edit_and_follow(&mut t, r#"place {"at":[150,0],"rotation":90}"#);
    t.dialogs.preview.as_mut().unwrap().at_once = true;
    frame(&mut t, &ctx);
    let now = counts(&t);
    assert!(now.0 > before.0 && now.1 > before.1, "made at once: {before:?}, {now:?}");
}

#[test]
fn a_list_opened_after_an_edit_shows_its_last_rows_and_follows() {
    let mut t = new_app();
    let ctx = egui::Context::default();
    let (_, list, first) = a_list_behind_the_project(&mut t, &ctx);
    ok(&mut t, r#"place {"at":[100,0],"rotation":90}"#);
    let shown = |t: &mut App| project(t, |p| p.front_build());
    t.show_page(list).unwrap();
    assert_eq!((built(&mut t), shown(&mut t)), (first, first), "opening it works no reports out");
    for _ in 0..3 {
        frame(&mut t, &ctx);
        wait(&mut t);
    }
    assert!(project(&mut t, |p| p.derived().reports_current()));
    assert!(shown(&mut t) != first && shown(&mut t) == built(&mut t), "the page followed");
}

#[test]
fn a_reader_of_a_list_opened_after_an_edit_has_the_rows_with_it() {
    let mut t = new_app();
    let ctx = egui::Context::default();
    let (_, list, first) = a_list_behind_the_project(&mut t, &ctx);
    ok(&mut t, r#"place {"at":[100,0],"rotation":90}"#);
    t.show_page(list).unwrap();
    ecad_engine::agent::drawing::read(&mut t.cad.session, "drawing.inspect", &serde_json::json!({})).unwrap();
    assert!(project(&mut t, |p| p.derived().reports_current()));
    assert_ne!(project(&mut t, |p| p.front_build()), first);
}
