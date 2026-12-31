//! The frames at the top of Settings ▸ Sheets (docs/user/pages.md, "Frames"): what a pick shows, what it reaches, and what the
//! settings beside the picture write. On the demo project.

use crate::common::{ById, H, click_key, doc, has_key, head, key, ok, run, shots, try_run};
use crate::settings::leaving::{demo, shown, type_over};
use ecad_app::settings::{Section, frames, sheet_edit, style_catalogues as sc};
use ecad_model::document::sheet::{frame_margins, frame_spec, frame_style};
use ecad_model::{Document, StyleRef};
use egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

const BUILTIN: &str = "sheet";

/// How many pages are drawn in frame `id`.
fn pages_in(d: &Document, id: &StyleRef) -> usize {
    d.page_order().iter().filter(|p| frame_style(d, **p) == *id).count()
}

fn own_frames(d: &Document) -> Vec<StyleRef> {
    let rows = ecad_model::registry::styles::rows(d, &ecad_drawing_style::catalogues::frame::CATALOGUE);
    rows.into_iter().map(|r| r.id).filter(|id| !id.is_builtin()).collect()
}

/// Make a frame of one's own from the built-in one, which is then shown.
fn new_frame(h: &mut H) -> StyleRef {
    let was = own_frames(&doc(h));
    click_key(h, &format!("{}.{BUILTIN}", frames::TILE));
    click_key(h, frames::NEW);
    h.run_steps(4);
    let now = own_frames(&doc(h));
    let made: Vec<_> = now.into_iter().filter(|id| !was.contains(id)).collect();
    assert_eq!(made.len(), 1);
    made[0].clone()
}

#[test]
fn a_frame_picked_says_what_it_reaches_and_is_used_in_one_step() {
    let (_tmp, mut h) = demo(Section::Sheets);
    let before = head(&mut h);
    let id = new_frame(&mut h);
    let d = doc(&mut h);
    assert_eq!((head(&mut h), pages_in(&d, &id)), (before + 1, 0), "a new frame reaches no page");
    let follow = ecad_electrical::styles::page::pages_following(&d);
    assert!(follow.frame > 0);
    assert!(shown(&h, frames::REACH).contains(&follow.frame.to_string()), "{}", shown(&h, frames::REACH));

    // A click on a picture shows it and writes nothing.
    click_key(&mut h, &format!("{}.{BUILTIN}", frames::TILE));
    click_key(&mut h, &format!("{}.{}", frames::TILE, id.text()));
    assert_eq!(head(&mut h), before + 1);

    let was = pages_in(&d, &StyleRef::Builtin(BUILTIN.into()));
    click_key(&mut h, frames::USE);
    h.run_steps(3);
    let d = doc(&mut h);
    assert_eq!((head(&mut h), pages_in(&d, &id)), (before + 2, follow.frame));
    assert!(!has_key(&h, frames::USE), "it is the project's now");
    ok(&mut h, "u");
    let d = doc(&mut h);
    assert_eq!((pages_in(&d, &id), pages_in(&d, &StyleRef::Builtin(BUILTIN.into()))), (0, was));
}

#[test]
fn a_setting_of_a_frame_is_written_when_it_is_left() {
    let (_tmp, mut h) = demo(Section::Sheets);
    let id = new_frame(&mut h);
    let left = frames::MARGINS[0];
    let before = head(&mut h);
    let was = frame_margins(&doc(&mut h), &id).unwrap_or_default();
    type_over(&mut h, left, "20");
    assert_eq!(head(&mut h), before, "nothing is written while it is typed");
    key(&mut h, Key::Tab);
    h.run_steps(3);
    let now = frame_margins(&doc(&mut h), &id).unwrap();
    assert_eq!((head(&mut h), now.left, now.right), (before + 1, 20.0, was.right));

    // Esc puts back what the project holds.
    type_over(&mut h, left, "30");
    key(&mut h, Key::Escape);
    h.run_steps(3);
    assert_eq!((head(&mut h), shown(&h, left).as_str()), (before + 1, "20 mm"));

    // What cannot be is not written, and stays as typed.
    type_over(&mut h, left, "900");
    key(&mut h, Key::Tab);
    h.run_steps(3);
    assert_eq!((head(&mut h), shown(&h, left).as_str()), (before + 1, "900"));
    type_over(&mut h, left, "25");
    // Going to another page of Settings leaves the box.
    h.state_mut().open_settings(Section::Look);
    h.run_steps(3);
    assert_eq!((head(&mut h), frame_margins(&doc(&mut h), &id).unwrap().left), (before + 2, 25.0));
}

#[test]
fn a_frame_has_the_projects_sheet_or_its_own() {
    let (_tmp, mut h) = demo(Section::Sheets);
    let project = doc(&mut h).settings().sheet();
    let id = new_frame(&mut h);
    let sheet = |h: &mut H| frame_spec(&doc(h), &id);
    assert_eq!(sheet(&mut h), Some(project), "a frame of one's own has the sheet it was made for");
    let before = head(&mut h);
    type_over(&mut h, sheet_edit::COLUMNS, "10");
    key(&mut h, Key::Tab);
    h.run_steps(3);
    assert_eq!((head(&mut h), sheet(&mut h).map(|s| s.columns)), (before + 1, Some(10)));
    assert_eq!(doc(&mut h).settings().sheet(), project, "the project's sheet is as it was");

    // The built-in frame has the project's sheet, which is what is typed then.
    click_key(&mut h, &format!("{}.{BUILTIN}", frames::TILE));
    type_over(&mut h, sheet_edit::ROWS, "5");
    key(&mut h, Key::Tab);
    h.run_steps(3);
    assert_eq!((head(&mut h), doc(&mut h).settings().sheet().rows), (before + 2, 5));
    assert_eq!(sheet(&mut h).map(|s| s.rows), Some(project.rows));
}

#[test]
fn a_frame_in_use_is_deleted_only_with_another_in_its_place() {
    let (_tmp, mut h) = demo(Section::Sheets);
    let id = new_frame(&mut h);
    click_key(&mut h, frames::USE);
    h.run_steps(3);
    let why = try_run(&mut h, "deletestyle", json!({"catalogue": "frame", "id": id.text()})).unwrap_err();
    assert!(why.contains("the project") && why.contains("replace_with"), "{why}");
    let words = shown(&h, frames::REACH);
    assert!(words.contains("The project gives it to its pages."), "{words}");

    let before = head(&mut h);
    h.get_by_id(sc::DELETE).scroll_to_me();
    h.run_steps(3);
    click_key(&mut h, sc::DELETE);
    assert_eq!(head(&mut h), before, "it says where it is used first");
    assert!(h.query_all_by_label_contains("In place of").next().is_some());
    h.get_all_by_label("Delete").last().unwrap().click();
    h.run_steps(4);
    let d = doc(&mut h);
    assert_eq!((head(&mut h), own_frames(&d).contains(&id), pages_in(&d, &id)), (before + 1, false, 0));
    ok(&mut h, "u");
    let d = doc(&mut h);
    assert!(own_frames(&d).contains(&id) && pages_in(&d, &id) > 0, "one undo brings it and its pages back");
}

#[test]
fn the_title_block_of_the_frame_shown_opens_in_the_library() {
    let (_tmp, mut h) = demo(Section::Sheets);
    let id = new_frame(&mut h);
    h.get_by_id(frames::EDIT_BLOCK).scroll_to_me();
    h.run_steps(3);
    click_key(&mut h, frames::EDIT_BLOCK);
    h.run_steps(4);
    assert!(h.state().library.tb.draft.as_ref().is_some_and(|d| d.id == id.text()));
}

/// Pictures of the page for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_frames() {
    if shots().is_none() {
        return;
    }
    let deltas = crate::canvas::mouse::Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    for (sheet, name) in [("A4 portrait", "Reports upright"), ("A2", "Large plans")] {
        run(&mut h, "titleblock", json!({"new": {"from": "sheet", "sheet": sheet, "name": name}}));
    }
    for width in [1920.0, 1366.0] {
        h.set_size(egui::vec2(width, if width > 1400.0 { 1080.0 } else { 768.0 }));
        h.state_mut().open_settings(Section::Sheets);
        h.run_steps(12);
        h.get_by_id(&format!("{}.{BUILTIN}", frames::TILE)).scroll_to_me();
        h.run_steps(6);
        crate::common::save_both(&mut h, &deltas, &format!("sheets-{width}"));
        let tile = own_frames(&doc(&mut h))[0].text();
        click_key(&mut h, &format!("{}.{tile}", frames::TILE));
        h.run_steps(8);
        crate::common::save_both(&mut h, &deltas, &format!("sheets-{width}-picked"));
        click_key(&mut h, &format!("{}.{BUILTIN}", frames::TILE));
        h.state_mut().open_setting("print.reference_style");
        h.run_steps(6);
        crate::common::save_both(&mut h, &deltas, &format!("sheets-{width}-below"));
        h.state_mut().close_settings();
        h.run_steps(2);
    }
}
