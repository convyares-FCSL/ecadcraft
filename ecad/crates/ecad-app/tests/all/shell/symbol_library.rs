//! The Symbol library card on the demo project: a family unfolds, a tile starts placing its symbol, the arrows move
//! between tiles and Enter places, a source chip hides its symbols, and the project's own symbols show under their
//! type (Other when given none).

use crate::common::ById;
use crate::pages::project_panel::{doc, rev3_app as new_app};
use ecad_app::shell::app::App;
use ecad_app::shell::state::LeftTab;
use ecad_app::shell::symbol_library::{FAMILY, SOURCE, TILE};
use ecad_electrical::symbols::StarterKey;
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

fn demo() -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix("ecad-symbol-library-").tempdir().unwrap();
    let app = |ui: &mut egui::Ui, t: &mut App| {
        let r = ui.ctx().content_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        });
    };
    let mut h = Harness::builder()
        .with_context_setup(ecad_canvas::view::framework::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .build_ui_state(app, new_app());
    h.run_steps(5);
    let path = crate::checks::ui::demo_file(tmp.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(&mut h).page_order().to_vec();
    if let Some(&p) = order.get(1).or(order.first()) {
        h.state_mut().show_page(p).unwrap();
    }
    h.state_mut().set_left_tab(LeftTab::SymbolLibrary);
    h.run_steps(6);
    (tmp, h)
}

fn focused(h: &H) -> Option<String> {
    use egui_kittest::kittest::NodeT;
    h.query_all(egui_kittest::kittest::By::new().predicate(|n| n.is_focused())).find_map(|n| n.accesskit_node().author_id().map(str::to_string))
}

fn key(h: &mut H, k: Key) {
    h.key_press(k);
    h.run_steps(2);
}

fn tile(k: StarterKey) -> String {
    format!("{TILE}.{k}")
}

#[test]
fn a_tile_starts_placing_its_symbol_by_click_or_by_keyboard() {
    let (_tmp, mut h) = demo();
    let basic = format!("{FAMILY}.basic");
    // Folded: no tiles until a family is opened.
    assert!(h.query_by_id(&tile(StarterKey::Coil)).is_none(), "folded at first");
    h.get_by_id(&basic).click();
    h.run_steps(3);
    // A click on a tile starts placing that symbol.
    h.get_by_id(&tile(StarterKey::No)).click();
    h.run_steps(4);
    assert_eq!(h.state().shell.tools.placing.symbol, Some(StarterKey::No));
    assert!(h.state().cad.session.running.is_some(), "Place runs");
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
    // The keyboard: the first tile, Right to the next, Down to the one below it, Enter places that one.
    let first = tile(StarterKey::Coil);
    h.get_by_id(&first).focus();
    h.run_steps(2);
    key(&mut h, Key::ArrowRight);
    let second = focused(&h).expect("a tile has the keyboard");
    assert_ne!(second, first, "Right moves on");
    key(&mut h, Key::ArrowDown);
    let below = focused(&h).expect("a tile has the keyboard");
    assert!(below != second && below.starts_with(TILE), "Down goes to the tile below: {below}");
    key(&mut h, Key::ArrowUp);
    assert_eq!(focused(&h).as_deref(), Some(second.as_str()), "Up comes back");
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::Enter);
    h.run_steps(3);
    let placed = h.state().shell.tools.placing.symbol.map(tile);
    assert_eq!(placed.as_deref(), Some(below.as_str()), "Enter places the tile with the keyboard");
}

#[test]
fn a_source_chip_hides_its_symbols() {
    let (_tmp, mut h) = demo();
    let chip = format!("{SOURCE}.built_in");
    let basic = format!("{FAMILY}.basic");
    assert!(h.query_by_id(&basic).is_some());
    h.get_by_id(&chip).click();
    h.run_steps(3);
    assert!(h.query_by_id(&basic).is_none(), "Built-in off: no built-in family");
    assert!(!h.state().shell.tools.symbol_library.shows(ecad_app::shell::symbol_library::Source::BuiltIn));
    h.get_by_id(&chip).click();
    h.run_steps(3);
    assert!(h.query_by_id(&basic).is_some(), "back on");
}

#[test]
fn the_projects_symbols_show_under_their_type_and_place() {
    let (_tmp, mut h) = demo();
    let symbol = |name: &str, key: &str, family: Option<&str>| {
        let mut d = serde_json::json!({"prefix": "B"});
        if let Some(f) = family {
            d["family"] = serde_json::json!(f);
        }
        serde_json::json!({
            "name": name, "key": key,
            "graphics": [{"kind": "line", "a": [-5, 0], "b": [5, 0]}],
            "points": [{"key": "1", "label": null, "at": [-5, 0]}, {"key": "2", "label": null, "at": [5, 0]}],
            "slots": [{"text": "tag", "at": [0, 4]}],
            "defaults": d,
        })
    };
    for (name, key, family) in [("Float switch", "float1", Some("sensors")), ("Odd thing", "odd1", None)] {
        h.state_mut().cad.run("symbolnew", symbol(name, key, family)).unwrap_or_else(|e| panic!("{key}: {e}"));
    }
    h.run_steps(4);
    // A symbol given a type is under it; one given none is under Other.
    h.get_by_id(&format!("{FAMILY}.sensors")).click();
    h.run_steps(3);
    assert!(h.query_by_id(&format!("{TILE}.float1")).is_some(), "under Sensors");
    h.get_by_id(&format!("{FAMILY}.sensors")).click();
    h.run_steps(3);
    h.get_by_id(&format!("{FAMILY}.other")).click();
    h.run_steps(3);
    let odd = format!("{TILE}.odd1");
    assert!(h.query_by_id(&odd).is_some(), "under Other");
    // The Project chip hides them, and the built-ins stay.
    let chip = format!("{SOURCE}.project");
    h.get_by_id(&chip).click();
    h.run_steps(3);
    assert!(h.query_by_id(&format!("{FAMILY}.other")).is_none(), "Project off: no project symbol");
    assert!(h.query_by_id(&format!("{FAMILY}.basic")).is_some(), "the built-ins stay");
    h.get_by_id(&chip).click();
    h.run_steps(3);
    // Other is still the open type; a click on a project symbol's tile starts placing it.
    h.get_by_id(&odd).click();
    h.run_steps(4);
    assert!(h.state().cad.session.running.is_some(), "Place runs");
}
