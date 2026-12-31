//! The list of title blocks (`docs/user/pages.md`, "Title blocks"): the project's own apart from the built-in ones, each
//! with its picture, and copy, rename and delete, also with a right click.

use std::sync::Arc;

use ecad_app::shell::sure;
use ecad_app::title_blocks::{self, head, list, new};
use ecad_model::StyleRef;
use ecad_model::objects::title_block::BlockItem;
use eframe::egui::{Event, Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::canvas::mouse::{Deltas, doc, harness_with, ok, shot};
use crate::common::{ById, press_id as click};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The editor, open on the built-in block, in a project with a block of its own called House.
fn editor(deltas: Option<Deltas>) -> H {
    let mut h = harness_with(deltas);
    ok(&mut h, r#"titleblock {"new":{"from":"sheet","sheet":"A3","name":"House"}}"#);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    h
}

fn names(h: &H) -> Vec<String> {
    h.state().library.tb.rows.iter().map(|r| r.name.clone()).collect()
}

fn id_of(h: &H, name: &str) -> String {
    h.state().library.tb.rows.iter().find(|r| r.name == name).unwrap().id.clone()
}

/// Right-click the card of the block called `name` and pick `what`.
fn menu(h: &mut H, name: &str, what: &str) {
    let card = list::card_id(&id_of(h, name));
    h.get_by_id(&card).click_secondary();
    h.run_steps(3);
    click(h, what);
}

fn type_name(h: &mut H, name: &str) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(name.into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

#[test]
fn the_projects_own_stand_over_the_built_in_ones_and_the_search_narrows_them() {
    let mut h = editor(None);
    let top = |h: &H, name: &str| h.get_by_id(&list::card_id(&id_of(h, name))).rect().top();
    assert!(top(&h, "House") < h.get_by_id(&list::card_id("sheet")).rect().top());
    h.state_mut().library.tb.query = "hou".into();
    h.run_steps(3);
    assert!(h.query_by_id(&list::card_id(&id_of(&h, "House"))).is_some());
    assert!(h.query_by_id(&list::card_id("sheet")).is_none());
}

#[test]
fn copy_and_rename_from_the_buttons_and_from_a_right_click() {
    let mut h = editor(None);
    menu(&mut h, "House", list::MENU_COPY);
    assert!(names(&h).contains(&"House 2".to_string()), "{:?}", names(&h));
    assert_eq!(h.state().library.tb.draft.as_ref().unwrap().now.name, "House 2", "the copy opens");
    click(&mut h, head::COPY);
    assert!(names(&h).contains(&"House 3".to_string()));

    // Renaming keeps what is not saved yet.
    h.state_mut().library.tb.draft.as_mut().unwrap().now.layout.items.pop();
    h.run_steps(2);
    let left = h.state().library.tb.draft.as_ref().unwrap().now.layout.clone();
    click(&mut h, head::RENAME);
    type_name(&mut h, "Workshop");
    assert!(names(&h).contains(&"Workshop".to_string()) && !names(&h).contains(&"House 3".to_string()), "{:?}", names(&h));
    let d = h.state().library.tb.draft.clone().unwrap();
    assert_eq!((d.now.name.as_str(), &d.now.layout), ("Workshop", &left));
    assert!(d.changed(), "the change waits for Save");

    menu(&mut h, "House", list::MENU_RENAME);
    h.get_by_id(head::NAME_BOX);
    type_name(&mut h, "Office");
    assert!(names(&h).contains(&"Office".to_string()));
    // Esc leaves the name.
    click(&mut h, head::RENAME);
    h.event(Event::Text("Nope".into()));
    h.run_steps(1);
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(h.query_by_id(head::NAME_BOX).is_none() && names(&h).contains(&"Office".to_string()), "{:?}", names(&h));
}

/// Deleting a block nothing uses is done at once. One that a page type or a page uses asks: it says which, and what they
/// get instead. Yes is one step, and one Undo brings it back.
#[test]
fn deleting_one_in_use_says_what_uses_it_and_what_they_get() {
    let deltas: Deltas = Arc::default();
    let shots = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from);
    let mut h = editor(shots.is_some().then(|| deltas.clone()));
    menu(&mut h, "House", list::MENU_COPY);
    click(&mut h, head::DELETE);
    assert!(h.query_by_id(sure::DIALOG).is_none());
    assert!(!names(&h).contains(&"House 2".to_string()));

    let house = id_of(&h, "House");
    ok(&mut h, &format!("setstyle {}", json!({"catalogue": "page", "id": "schematic", "fields": {"title_block": house}})));
    h.run_steps(3);
    let house = StyleRef::parse(&house).unwrap();
    menu(&mut h, "House", list::MENU_DELETE);
    if let Some(dir) = shots {
        let _ = shot(&h, &deltas, &dir.join("title-block-delete.png"));
    }
    for said in [
        "The title block House is deleted.",
        "1 page type uses it: Schematic.",
        "1 page uses it:",
        "Instead they get the built-in one, A3, 8 \u{d7} 6.",
    ] {
        assert!(h.query_all_by_label_contains(said).next().is_some(), "{said}");
    }
    click(&mut h, sure::NO);
    assert!(names(&h).contains(&"House".to_string()));

    menu(&mut h, "House", list::MENU_DELETE);
    let before = crate::canvas::mouse::head(&mut h);
    click(&mut h, sure::YES);
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 1, "one step");
    assert!(!names(&h).contains(&"House".to_string()));
    let named = |h: &mut H| ecad_electrical::styles::page::types_with_frame(&doc(h), &house).len();
    assert_eq!(named(&mut h), 0);
    ok(&mut h, "u");
    h.run_steps(3);
    assert_eq!(named(&mut h), 1);
    assert!(title_blocks::read_rows(&doc(&mut h)).iter().any(|r| r.name == "House"));
}

/// New asks for a name, what the block starts from, picked by its picture, and the paper; a name that is taken is said in the
/// dialog, which stays.
#[test]
fn a_new_one_starts_from_the_picture_picked_on_the_paper_chosen() {
    let mut h = editor(None);
    let made = |h: &H, name: &str| h.state().library.tb.rows.iter().find(|r| r.name == name).cloned().unwrap();
    let new = |h: &mut H, from: &str, name: &str| {
        click(h, list::NEW);
        click(h, &new::from_id(from));
        click(h, new::NAME);
        h.event(Event::Text(name.into()));
        h.run_steps(2);
    };
    let paper = |h: &mut H, size: &str| {
        click(h, new::PAPER);
        h.query_all_by_label(size).last().unwrap().click();
        h.run_steps(3);
    };
    new(&mut h, new::EMPTY, "Strip");
    click(&mut h, new::CREATE);
    assert!(h.query_by_id(new::DIALOG).is_none(), "it closes");
    let d = h.state().library.tb.draft.clone().unwrap();
    assert_eq!((d.now.name.as_str(), d.now.layout.items.len()), ("Strip", 0), "it opens");
    assert!(made(&h, "Strip").line.starts_with("A3"), "the project's paper: {}", made(&h, "Strip").line);

    let house = id_of(&h, "House");
    new(&mut h, &house, "strip");
    paper(&mut h, "A4 portrait");
    let rows = names(&h).len();
    click(&mut h, new::CREATE);
    assert_eq!(names(&h).len(), rows);
    assert!(h.query_all_by_label_contains("already called").next().is_some(), "the reason, in the dialog");
    click(&mut h, new::NAME);
    h.key_press(Key::End);
    h.event(Event::Text(" 4".into()));
    h.run_steps(2);
    click(&mut h, new::CREATE);
    let r = made(&h, "strip 4");
    assert!(r.line.starts_with("A4 portrait") && !r.layout.items.is_empty(), "{}", r.line);
}

/// A built-in one stays as it is: in place of the tools is one button, which makes a copy, opens it and brings the tools.
#[test]
fn a_built_in_one_offers_a_copy_to_edit_in_place_of_the_tools() {
    let mut h = editor(None);
    assert!(h.state().library.tb.draft.as_ref().unwrap().builtin);
    assert!(h.query_by_label("Polyline").is_none() && h.query_by_label("Trim").is_none(), "no tools");
    assert!(h.query_by_id("library.tb.palette.logo").is_none(), "no fields to drag");
    assert_eq!(h.query_all_by_label("Copy to edit").count(), 2, "in the ribbon and over the block");
    h.query_all_by_label("Copy to edit").next().unwrap().click();
    h.run_steps(4);
    let d = h.state().library.tb.draft.clone().unwrap();
    assert_eq!((d.builtin, d.now.name.as_str()), (false, "A3 frame"));
    assert!(h.query_by_label("Polyline").is_some());
    assert!(h.query_by_label("Copy to edit").is_none());
}

/// The list, a block of the project's own open and zoomed, and a built-in one, in windows of two sizes, for a person to look
/// at (written only when `ECAD_TESTER_SHOTS` names a folder and there is a graphics card).
#[test]
fn title_block_pictures() {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas: Deltas = Arc::default();
        let mut h = crate::common::harness(crate::common::Opts::new().size(w, tall).panels().deltas(Some(deltas.clone())));
        let shot = |h: &H, name: &str| {
            let _ = shot(h, &deltas, &dir.join(format!("{name}-{w}.png")));
        };
        ok(&mut h, r#"projectprops {"title":"Pump station PS-04","drawing_number":"PS04-E-002","customer":"Northfield Water"}"#);
        for (name, from, sheet) in [("House", "sheet", "A3"), ("Low strip", "blank", "A4"), ("Letter house", "sheet", "Letter")] {
            ok(&mut h, &format!("titleblock {}", json!({"new": {"from": from, "sheet": sheet, "name": name}})));
        }
        h.state_mut().open_title_blocks(None);
        h.run_steps(6);
        shot(&h, "built-in");
        click(&mut h, list::NEW);
        shot(&h, "new");
        click(&mut h, "library.tb.new.cancel");
        let id = id_of(&h, "House");
        h.state_mut().tb_open(&id);
        h.run_steps(6);
        shot(&h, "own");
        let at = h.state().library.tb.draft.as_ref().unwrap().now.layout.items.iter().position(|i| matches!(i, BlockItem::Field { .. }));
        h.state_mut().library.tb.draft.as_mut().unwrap().selected = [at.unwrap()].into();
        h.key_press_modifiers(Modifiers::SHIFT, Key::F);
        h.run_steps(6);
        shot(&h, "own-zoomed");
    }
}

/// The frame every page has until another is picked has one name: in the list of title blocks, in Settings ▸ Sheets, in the page's
/// properties and where it is listed to pick.
#[test]
fn the_first_frame_has_one_name_everywhere() {
    use ecad_app::settings::frames;
    let mut h = editor(None);
    let name = "A3, 8 \u{d7} 6";
    assert_eq!(h.state().library.tb.rows.iter().find(|r| r.id == "sheet").unwrap().name, name);
    assert_eq!(names(&h).iter().filter(|n| *n == name).count(), 1, "{:?}", names(&h));
    let row = |h: &mut H| {
        h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
        h.state_mut().open_inspector();
        h.run_steps(6);
        h.state().settings.inspector.rows.iter().find(|r| r.key == "print.frame.style").map(|r| r.value.clone())
    };
    assert_eq!(row(&mut h).as_deref(), Some(name));
    h.state_mut().open_settings(ecad_app::settings::Section::Sheets);
    h.run_steps(6);
    assert!(h.get_by_id(&format!("{}.sheet", frames::TILE)).accesskit_node().label().is_some_and(|l| l.contains(name)));
}

/// The sheet of a block is set with the boxes of Settings ▸ Sheets: a size of the list, or a width and height.
#[test]
fn a_block_gets_a_sheet_of_the_list() {
    use ecad_app::settings::sheet_edit;
    let mut h = editor(None);
    let house = id_of(&h, "House");
    h.state_mut().tb_open(&house);
    h.run_steps(3);
    h.query_all_by_label("Frame").next().expect("Frame on the ribbon").click();
    h.run_steps(4);
    crate::pages::new_page_on_the_demo::pick(&mut h, sheet_edit::SIZE, "A2");
    assert!(h.query_by_id(sheet_edit::WIDTH).is_none(), "a size of the list has no boxes for its sides");
    h.get_by_id("library.tb.frame.apply").click();
    h.run_steps(3);
    let sheet = h.state().library.tb.draft.as_ref().unwrap().now.fields["sheet"].clone();
    assert!(sheet.starts_with("A2"), "{sheet}");
}
