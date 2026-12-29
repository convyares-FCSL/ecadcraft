//! The Browser on the demo: the pages picked as in any list, moved together in one step, and the menus of a page and of the
//! empty space under the pages.

use ecad_app::pages::project_panel;
use ecad_app::shell::state::LeftTab;
use ecad_model::{FolderId, PageId};
use ecad_widgets::tokens::Icon;
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::{NodeT, Queryable};

use super::project_panel::{click, doc, head, ok, shots};
use crate::shell::on_the_demo::{H, demo};

/// Press and release `button` at `at` with `modifiers`, a frame between each, as a hand does.
fn press(h: &mut H, at: Pos2, button: PointerButton, modifiers: Modifiers) {
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button, pressed, modifiers });
        h.run_steps(1);
    }
    h.run_steps(3);
}

/// Every page's row, by its place in the list.
fn rows(h: &H) -> Vec<Rect> {
    let labels: Vec<String> = h.state().panel.rows().iter().map(|r| project_panel::row_label(&r.number, &r.title)).collect();
    labels.iter().filter_map(|l| h.query_by_label(l).map(|n| n.rect())).collect()
}

/// The empty space under the pages.
fn under_the_pages(h: &H) -> Pos2 {
    let last = rows(h).into_iter().max_by(|a, b| a.bottom().total_cmp(&b.bottom())).expect("the pages");
    last.center_bottom() + eframe::egui::vec2(0.0, 20.0)
}

#[test]
fn the_first_right_click_on_the_empty_space_opens_its_menu() {
    let (_tmp, mut h, _) = demo("browser-empty");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    let at = under_the_pages(&h);
    let before = h.query_all_by_label(project_panel::NEW_FOLDER).count();
    press(&mut h, at, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(h.query_all_by_label(project_panel::NEW_FOLDER).count(), before + 1, "the menu is open after one right-click");
}

/// The row of `page`.
fn row(h: &H, page: PageId) -> Rect {
    let r = h.state().panel.rows().iter().find(|r| r.id == page).expect("a row");
    h.get_by_label(&project_panel::row_label(&r.number, &r.title)).rect()
}

/// The pages picked, in book order.
fn picked(h: &H) -> Vec<PageId> {
    let panel = &h.state().panel;
    panel.rows().iter().map(|r| r.id).filter(|p| panel.picked.contains(*p)).collect()
}

/// A click on `page`'s row with `keys` held.
fn pick(h: &mut H, page: PageId, keys: Modifiers) {
    let label = h.state().panel.rows().iter().find(|r| r.id == page).map(|r| project_panel::row_label(&r.number, &r.title)).unwrap();
    h.get_by_label(&label).click_modifiers(keys);
    h.run_steps(3);
}

/// Drag from `from` to `to` by hand.
fn drag(h: &mut H, from: Pos2, to: Pos2) {
    crate::common::drag(h, from, to);
    h.run_steps(3);
}

fn new_folder(h: &mut H, name: &str) -> FolderId {
    let v = h.state_mut().cad.run("newfolder", serde_json::json!({"name": name})).unwrap();
    h.run_steps(3);
    FolderId::from(u128::from_str_radix(v["folder"].as_str().unwrap(), 16).unwrap())
}

#[test]
fn pages_are_picked_as_in_any_list_and_go_into_a_folder_together() {
    let (_tmp, mut h, _) = demo("browser-pick");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    let folder = new_folder(&mut h, "Power");
    let order: Vec<PageId> = h.state().panel.rows().iter().map(|r| r.id).collect();
    pick(&mut h, order[1], Modifiers::NONE);
    assert_eq!((picked(&h), h.state().panel.active), (vec![order[1]], Some(order[1])), "a click opens the page and picks it alone");
    pick(&mut h, order[4], Modifiers::SHIFT);
    assert_eq!(picked(&h), order[1..=4], "Shift picks the range");
    pick(&mut h, order[2], Modifiers::COMMAND);
    let three = vec![order[1], order[3], order[4]];
    assert_eq!((picked(&h), h.state().panel.active), (three.clone(), Some(order[1])), "Ctrl takes one off, and opens nothing");
    assert!(h.query_by_label_contains("3 pages selected").is_some());

    let (before, was) = (head(&mut h), doc(&mut h));
    let onto = h.get_by_label_contains("Folder Power").rect().center();
    let from = row(&h, order[3]).center();
    drag(&mut h, from, onto);
    let now = doc(&mut h);
    let inside = |d: &ecad_model::Document| d.page_order().iter().copied().filter(|p| d.pages()[p].folder == Some(folder)).collect::<Vec<_>>();
    assert_eq!((inside(&now), head(&mut h)), (three.clone(), before + 1), "all three, in their order, in one step");
    assert_eq!(picked(&h), three, "they stay picked");
    ok(&mut h, "u");
    let back = doc(&mut h);
    assert_eq!((back.page_order(), inside(&back)), (was.page_order(), Vec::new()), "one undo takes all three back");

    // Esc gives the drag up, and the pages stay picked.
    let (before, from) = (head(&mut h), row(&h, order[3]).center());
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(2);
    h.event(Event::PointerMoved(onto));
    h.run_steps(3);
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(2);
    h.event(Event::PointerButton { pos: onto, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
    assert_eq!((head(&mut h), picked(&h)), (before, three));

    // A page that is not picked is dragged alone.
    let from = row(&h, order[5]).center();
    drag(&mut h, from, onto);
    assert_eq!(inside(&doc(&mut h)), [order[5]]);
}

#[test]
fn several_pages_land_together_between_two_others() {
    let (_tmp, mut h, _) = demo("browser-between");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    let order: Vec<PageId> = h.state().panel.rows().iter().map(|r| r.id).collect();
    pick(&mut h, order[0], Modifiers::NONE);
    pick(&mut h, order[2], Modifiers::COMMAND);
    let before = head(&mut h);
    let from = row(&h, order[2]).center();
    let to = row(&h, order[4]).center_bottom() - eframe::egui::vec2(0.0, 2.0);
    drag(&mut h, from, to);
    let now: Vec<PageId> = h.state().panel.rows().iter().map(|r| r.id).collect();
    assert_eq!(now[..5], [order[1], order[3], order[4], order[0], order[2]]);
    assert_eq!(head(&mut h), before + 1, "one step");
}

#[test]
fn a_pages_menu_has_new_folder_and_acts_on_the_pages_picked() {
    let (_tmp, mut h, _) = demo("browser-menu");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    let order: Vec<PageId> = h.state().panel.rows().iter().map(|r| r.id).collect();
    pick(&mut h, order[1], Modifiers::NONE);
    pick(&mut h, order[2], Modifiers::COMMAND);
    let at = row(&h, order[2]).center();
    press(&mut h, at, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(picked(&h), order[1..=2], "a right-click on a page picked keeps the others");
    assert!(h.get_by_label(project_panel::DUPLICATE).accesskit_node().is_disabled(), "one page at a time is duplicated");
    assert!(!h.get_by_label(project_panel::DELETE_PAGES).accesskit_node().is_disabled());
    let folders = doc(&mut h).folders().len();
    click(&mut h, "New folder…");
    assert_eq!(doc(&mut h).folders().len(), folders + 1);
    assert!(h.state().panel.folder_rename.is_some(), "its name is ready to type");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    let at = row(&h, order[4]).center();
    press(&mut h, at, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(picked(&h), [order[4]], "a right-click on another page picks it alone");
}

/// The search has the view switch beside it, and nothing there renumbers.
#[test]
fn the_search_and_the_view_switch_are_on_one_line() {
    let (_tmp, mut h, _) = demo("browser-head");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    let find = h.get_by_label(project_panel::FIND).rect();
    for view in [project_panel::VIEW_LIST, project_panel::VIEW_THUMBS] {
        let button = h.get_by_label(view).rect();
        assert!((button.center().y - find.center().y).abs() < 2.0 && button.left() >= find.right(), "{view}: {button:?} beside {find:?}");
    }
    assert!(!crate::common::has_key(&h, "ecad.book.renumber"));
    h.get_by_label(project_panel::VIEW_LIST).click();
    h.run_steps(3);
    assert_eq!(h.state().shell.state.left.book_view, ecad_app::shell::state::BookView::List);
}

#[test]
fn a_page_has_the_icon_of_its_type() {
    let (_tmp, mut h, _) = demo("browser-icons");
    let d = doc(&mut h);
    let mut seen = std::collections::BTreeSet::new();
    for r in h.state().panel.rows() {
        let icon = project_panel::icon_of(r);
        let want = match d.pages()[&r.id].kind {
            ecad_model::PageKind::Drawn => Icon::Wire,
            ecad_model::PageKind::PanelLayout { .. } => Icon::Cube,
            ecad_model::PageKind::TerminalStrip { .. } => Icon::TerminalBlock,
            ecad_model::PageKind::Report { .. } => Icon::Table,
            _ => continue,
        };
        assert_eq!(icon, want, "{}", r.title);
        seen.insert(format!("{icon:?}"));
    }
    assert!(seen.len() > 2, "{seen:?}");
    // A page given another type takes its icon.
    let drawn = *d.page_order().iter().find(|p| d.pages()[p].kind == ecad_model::PageKind::Drawn).unwrap();
    h.state_mut()
        .cad
        .run(
            "setdefault",
            serde_json::json!({"key": ecad_model::document::sheet::PAGE_TYPE_KEY, "level": "page", "page": drawn.hex(), "value": "plain"}),
        )
        .unwrap();
    h.run_steps(3);
    let r = h.state().panel.rows().iter().find(|r| r.id == drawn).unwrap().clone();
    assert_eq!(project_panel::icon_of(&r), Icon::Text);
}

#[test]
fn a_dash_typed_as_the_start_number_takes_it_away() {
    let (_tmp, mut h, _) = demo("browser-dash");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    let folder = new_folder(&mut h, "Lists");
    ok(&mut h, &format!(r#"folderprops {{"folder": "{}", "start": "200"}}"#, folder.hex()));
    let at = h.get_by_label_contains("Folder Lists").rect().center();
    press(&mut h, at, PointerButton::Secondary, Modifiers::NONE);
    click(&mut h, "Start number…");
    for typed in ["200", "-"] {
        h.event(Event::Key { key: eframe::egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
        h.event(Event::Text(typed.into()));
        h.run_steps(1);
    }
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(3);
    assert!(doc(&mut h).folders()[&folder].start.is_none());
}

/// Every right-click opens the menu, where the click is: on the line of a folder with no page too, and with the menu open
/// already.
#[test]
fn a_right_click_opens_the_menu_of_the_empty_space_each_time() {
    let (_tmp, mut h, _) = demo("browser-empty");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    let menu = |h: &H| h.query_all_by_label("New page…").map(|n| n.rect().top()).next();
    let at = under_the_pages(&h) + eframe::egui::vec2(0.0, 60.0);
    for up in [0.0, 24.0, 48.0] {
        let at = at - eframe::egui::vec2(0.0, up);
        press(&mut h, at, PointerButton::Secondary, Modifiers::NONE);
        let top = menu(&h).unwrap_or_else(|| panic!("no menu, {up} up"));
        assert!((0.0..30.0).contains(&(top - at.y)), "the menu at {top}, the click at {}", at.y);
    }
    // A left click elsewhere closes it, and picks nothing.
    press(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    assert_eq!((menu(&h), picked(&h)), (None, Vec::new()));

    let folder = new_folder(&mut h, "Power");
    let line = h.get_by_label_contains("Folder Power").rect().center_bottom() + eframe::egui::vec2(0.0, 15.0);
    press(&mut h, line, PointerButton::Secondary, Modifiers::NONE);
    assert!(menu(&h).is_some(), "the line of a folder with no page");
    let item = h.query_all_by_label(project_panel::NEW_FOLDER).min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect("New folder");
    item.click();
    h.run_steps(4);
    assert!(doc(&mut h).folders().values().any(|f| f.parent == Some(folder)), "a folder in that folder");
}

/// The Browser at 1920 × 1080, dark, as a picture.
#[test]
fn look_check_browser() {
    let Some(out) = shots() else { return };
    let tmp = tempfile::Builder::new().prefix("ecad-look-browser-").tempdir().unwrap();
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = crate::shell::look::window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    let order = doc(&mut h).page_order().to_vec();
    let mut run = |name: &str, v: serde_json::Value| h.state_mut().cad.run(name, v).unwrap();
    let mut at = 0;
    for (name, start, count) in [("Power", Some("100"), 3), ("Panels", Some("200"), 2), ("Lists", None, order.len())] {
        let f = run("newfolder", serde_json::json!({"name": name}))["folder"].as_str().unwrap().to_string();
        if let Some(start) = start {
            run("folderprops", serde_json::json!({"folder": f, "start": start}));
        }
        for p in order.iter().skip(at).take(count) {
            run("movepage", serde_json::json!({"page": p.hex(), "folder": f}));
        }
        at += count;
    }
    run("renumberpages", serde_json::json!({}));
    h.state_mut().show_page(order[0]).unwrap();
    h.state_mut().set_left_tab(LeftTab::Pages);
    h.state_mut().fit_sheet();
    h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("browser-thumbnails.png"));
    pick(&mut h, order[1], Modifiers::NONE);
    pick(&mut h, order[2], Modifiers::COMMAND);
    pick(&mut h, order[3], Modifiers::COMMAND);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("browser-picked.png"));
    let (from, onto) = (row(&h, order[2]).center(), h.get_by_label_contains("Folder Lists").rect().center());
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(2);
    for k in 1..=8 {
        h.event(Event::PointerMoved(from + (onto - from) * (k as f32 / 8.0)));
        h.run_steps(1);
    }
    h.run_steps(2);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("browser-drag.png"));
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(2);
    h.event(Event::PointerButton { pos: onto, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
    let at = row(&h, order[2]).center();
    press(&mut h, at, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("browser-menu.png"));
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    h.get_by_label(project_panel::VIEW_LIST).click();
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("browser-list.png"));
}
