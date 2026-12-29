//! docs/user/library.md, "The Library workspace" and "The Symbol library panel": Library ▸ Symbols on the demo project. Its
//! groups fold and stay folded, its right-click is the panel's, and a symbol in use is not deleted. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::library::browser::{Category, GROUP, REFUSED, TILE, Tile};
use ecad_app::shell::Workspace;
use ecad_app::shell::state::ShellState;
use ecad_app::shell::symbol_library::{Heading, MENU};
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::symbols::project::project_by_key;
use ecad_model::{SymbolFamily, Word as _};
use eframe::egui::epaint::{ClippedShape, Shape};
use eframe::egui::{self, Rect, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::canvas::mouse::{Deltas, shot};
use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn library(h: &mut H) {
    h.state_mut().set_workspace(Workspace::Library);
    h.run_steps(6);
}

fn click(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

fn right_click(h: &mut H, id: &str, item: &str) {
    h.get_by_id(id).click_secondary();
    h.run_steps(4);
    click(h, &format!("{MENU}.{item}"));
}

fn heading(g: SymbolFamily) -> String {
    format!("{GROUP}.{}", g.word())
}

/// Fold the groups above Sensors, so its tiles are in sight.
fn fold_down_to_sensors(h: &mut H) {
    for g in [SymbolFamily::Contacts, SymbolFamily::Actuators, SymbolFamily::Protection, SymbolFamily::Supplies] {
        click(h, &heading(g));
    }
}

fn tile(k: StarterKey) -> String {
    Tile::Builtin(k).name()
}

fn says(h: &H, id: &str) -> String {
    let node = h.get_by_id(id);
    let node = node.accesskit_node();
    node.label().or(node.value()).unwrap_or_default()
}

/// A symbol of the project's own; its tile's id.
fn own(h: &mut H, name: &str, key: &str) -> String {
    let symbol = json!({
        "name": name, "key": key, "graphics": [{"kind": "line", "a": [-5, 0], "b": [5, 0]}],
        "points": [{"key": "1", "at": [-5, 0]}, {"key": "2", "at": [5, 0]}],
        "slots": [{"text": "tag", "at": [0, 4]}], "defaults": {"prefix": "B", "family": "sensors"},
    });
    h.state_mut().cad.run("symbolnew", symbol).unwrap();
    h.run_steps(4);
    let d = doc(h);
    Tile::Project(project_by_key(&d, key).unwrap().lineage).name()
}

/// Every shape painted in the last frame, with its clip.
fn painted(h: &H) -> Vec<(Rect, Shape)> {
    fn flat(clip: Rect, s: &Shape, out: &mut Vec<(Rect, Shape)>) {
        match s {
            Shape::Vec(v) => v.iter().for_each(|s| flat(clip, s, out)),
            s => out.push((clip, s.clone())),
        }
    }
    let mut out = Vec::new();
    for ClippedShape { clip_rect, shape, .. } in &h.output().shapes {
        flat(*clip_rect, shape, &mut out);
    }
    out
}

/// How many symbols are painted on a tile's paper.
fn papers(h: &H) -> usize {
    let paper = ecad_widgets::color(ecad_widgets::SHELL.page.sheet);
    let is = |s: &Shape| matches!(s, Shape::Rect(r) if r.fill == paper && (r.rect.height() - 84.0).abs() < 0.1);
    painted(h).iter().filter(|(_, s)| is(s)).count()
}

#[test]
fn groups_fold_and_stay_folded_for_the_person() {
    let (_t, mut h, _) = demo("library-fold");
    library(&mut h);
    let contacts = heading(SymbolFamily::Contacts);
    assert!(h.query_by_id(&tile(StarterKey::No)).is_some(), "open at first");
    click(&mut h, &contacts);
    assert!(h.query_by_id(&tile(StarterKey::No)).is_none(), "folded");
    assert!(h.query_by_id(&tile(StarterKey::Coil)).is_some(), "the others stay open");

    let kept: ShellState = serde_json::from_str(&serde_json::to_string(&h.state().shell.state).unwrap()).unwrap();
    assert_eq!(kept.library_folded, [Heading::Group(SymbolFamily::Contacts)].into(), "kept for the next session");

    // What a search finds, and a group picked at the left, is shown all the same.
    h.state_mut().library.browser.query = "contact".into();
    h.run_steps(4);
    assert!(h.query_by_id(&tile(StarterKey::No)).is_some(), "found");
    h.state_mut().library.browser.query.clear();
    h.state_mut().library.browser.category = Category::Group(SymbolFamily::Contacts);
    h.run_steps(4);
    assert!(h.query_by_id(&tile(StarterKey::No)).is_some(), "picked at the left");
    h.state_mut().library.browser.category = Category::All;
    h.run_steps(4);
    assert!(h.query_by_id(&tile(StarterKey::No)).is_none(), "still folded");

    right_click(&mut h, &contacts, "open_all");
    assert!(h.query_by_id(&tile(StarterKey::No)).is_some());
    right_click(&mut h, &contacts, "fold_all");
    let ids = h.query_all(egui_kittest::kittest::By::new().predicate(|n| n.author_id().is_some_and(|a| a.starts_with(TILE))));
    assert_eq!(ids.count(), 0, "all folded");
}

/// A tile out of sight, and one in a folded group, is not drawn.
#[test]
fn only_the_tiles_in_sight_are_drawn() {
    let (_t, mut h, _) = demo("library-drawn");
    library(&mut h);
    let all = h.state().library.listing.entries.len();
    let in_sight = papers(&h);
    assert!(in_sight > 0 && in_sight < all / 2, "{in_sight} of {all}");
    let contacts = heading(SymbolFamily::Contacts);
    right_click(&mut h, &contacts, "fold_all");
    assert_eq!(papers(&h), 0);
}

#[test]
fn a_heading_starts_a_new_symbol_of_its_kind() {
    let (_t, mut h, _) = demo("library-new-in");
    library(&mut h);
    right_click(&mut h, &heading(SymbolFamily::Protection), "new");
    let draft = &h.state().library.builder.as_ref().expect("the symbol builder").draft;
    assert_eq!(draft.family, SymbolFamily::Protection.word());
}

#[test]
fn the_right_click_is_the_panels() {
    let (_t, mut h, _) = demo("library-menu");
    library(&mut h);
    let no = tile(StarterKey::No);
    h.get_by_id(&no).click_secondary();
    h.run_steps(4);
    assert!(h.query_by_id(&format!("{MENU}.delete")).is_none(), "a built-in symbol is not deleted");
    assert!(h.query_by_id(&format!("{MENU}.show")).is_none(), "it is in Library already");
    click(&mut h, &format!("{MENU}.favourite"));
    assert_eq!(h.state().shell.state.favourites.len(), 1);
    right_click(&mut h, &no, "copy");
    assert!(project_by_key(&doc(&mut h), "no-2").is_some(), "a project's own to edit");
    right_click(&mut h, &no, "place");
    assert_eq!(h.state().shell.state.workspace, Workspace::Draw);
    assert_eq!(h.state().shell.tools.placing.symbol, Some(StarterKey::No));
}

#[test]
fn a_symbol_in_use_says_where_and_one_that_is_not_is_deleted() {
    let (_t, mut h, _) = demo("library-delete");
    let id = own(&mut h, "Float switch", "float1");
    let page = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let placed = h.state_mut().cad.run("place", json!({"symbol": "float1", "at": [100, 100]})).unwrap();
    library(&mut h);
    fold_down_to_sensors(&mut h);
    right_click(&mut h, &id, "delete");
    assert!(project_by_key(&doc(&mut h), "float1").is_some(), "it stays");
    let d = doc(&mut h);
    let (why, tag) = (says(&h, REFUSED), placed["tag"].as_str().unwrap());
    let on = ecad_electrical::references::cables::page_number_words(&d, page);
    assert!(why.contains(tag) && why.contains(&on), "{why}");

    // The placing undone, nothing uses it.
    h.state_mut().cad.run("undo", json!({})).unwrap();
    h.run_steps(4);
    right_click(&mut h, &id, "delete");
    assert!(project_by_key(&doc(&mut h), "float1").is_none(), "gone");
    assert!(h.query_by_id(REFUSED).is_none() && h.query_by_id(&id).is_none());
    h.state_mut().cad.run("undo", json!({})).unwrap();
    h.run_steps(4);
    assert!(h.query_by_id(&id).is_some(), "one Undo brings it back");
}

/// The page with some groups folded and each menu open (written only when `ECAD_TESTER_SHOTS` names
/// a folder).
#[test]
fn pictures_of_the_library() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas: Deltas = std::sync::Arc::default();
        let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
        h.set_size(vec2(w, tall));
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        let picture = |h: &H, name: &str| drop(shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}.png"))));
        let id = own(&mut h, "Float switch", "float1");
        h.state_mut().cad.run("place", json!({"symbol": "float1", "at": [100, 100]})).unwrap();
        library(&mut h);
        fold_down_to_sensors(&mut h);
        h.get_by_id(&id).click_secondary();
        h.run_steps(6);
        picture(&h, "1-folded-and-menu");
        click(&mut h, &format!("{MENU}.delete"));
        picture(&h, "2-in-use");
        h.get_by_id(&heading(SymbolFamily::Protection)).click_secondary();
        h.run_steps(6);
        picture(&h, "3-heading-menu");
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
    }
}
