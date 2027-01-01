//! Enter in a symbol search, on the demo project: typed over the page or in the Symbol library itself, it takes the
//! first match shown; with no match nothing is on the cursor until a symbol is chosen.

use ecad_app::shell::placing::Step;
use ecad_app::shell::state::LeftTab;
use ecad_canvas::geom::Vec2;
use ecad_electrical::symbols::StarterKey;
use eframe::egui::{Event, Key};
use serde_json::json;

use crate::canvas::mouse::screen;
use crate::common::{ById, click, pointer_to};
use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// A free place on page 1, clear of the panels.
const FREE: (f64, f64) = (180.0, 140.0);

/// Page 1 with a coil placed last, so the coil is what Place Symbol offers.
fn coil_placed_last(tag: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(tag);
    ok(&mut h, r#"place {"symbol":"coil","at":[150,140],"tag":"K09"}"#);
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [100, 110], "p2": [200, 190]})).unwrap();
    h.run_steps(3);
    (tmp, h)
}

fn place_tool(h: &mut H) {
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(3);
    assert_eq!(h.state().placing_step(), Step::Symbol);
}

fn search(h: &mut H, text: &str) {
    h.event(Event::Text(text.into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

/// Whether a symbol follows the cursor over [`FREE`], and how many devices a click there makes.
fn on_the_cursor(h: &mut H) -> (bool, usize) {
    let at = screen(h, FREE.0, FREE.1);
    pointer_to(h, at);
    let shown = !h.state().cad.session.preview(Vec2::new(FREE.0, FREE.1)).is_empty();
    let before = doc(h).devices().len();
    click(h, at);
    (shown, doc(h).devices().len() - before)
}

fn placed_symbol(h: &H) -> Option<StarterKey> {
    h.state().shell.tools.placing.symbol
}

#[test]
fn enter_on_the_page_takes_the_match_shown() {
    let (_tmp, mut h) = coil_placed_last("search-enter");
    place_tool(&mut h);
    search(&mut h, "fuse");
    let first = ecad_electrical::symbols::project::search(&ecad_model::Document::default(), "fuse")[0].key;
    assert_eq!(placed_symbol(&h), Some(first), "the match, not the coil placed last");
    assert_eq!(h.state().placing_step(), Step::Point, "placing goes on to the point");
    assert_eq!(on_the_cursor(&mut h), (true, 1));
    // The key itself comes before the names that only contain it.
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
    place_tool(&mut h);
    search(&mut h, "no");
    assert_eq!(placed_symbol(&h), Some(StarterKey::No));
}

#[test]
fn enter_with_no_match_leaves_nothing_on_the_cursor() {
    let (_tmp, mut h) = coil_placed_last("search-none");
    // As the tool starts, offering the coil placed last; and asked for another over a chosen symbol.
    for chosen in [false, true] {
        place_tool(&mut h);
        if chosen {
            search(&mut h, "coil");
            assert_eq!(h.state().placing_step(), Step::Point);
            h.state_mut().change_symbol();
            h.run_steps(3);
        }
        h.state_mut().shell.tools.symbol_library.query.clear();
        search(&mut h, "zzz");
        assert_eq!(h.state().placing_step(), Step::Symbol, "it asks on");
        assert_eq!(placed_symbol(&h), None);
        assert_eq!(on_the_cursor(&mut h), (false, 0), "chosen before: {chosen}");
        // A symbol chosen after it is placed as ever.
        h.state_mut().change_symbol();
        h.state_mut().shell.tools.symbol_library.query.clear();
        h.run_steps(3);
        search(&mut h, "fuse");
        assert!(on_the_cursor(&mut h).0);
        h.state_mut().cad.session.cancel();
        h.run_steps(3);
        ok(&mut h, r#"place {"symbol":"coil","at":[120,140]}"#);
    }
}

#[test]
fn enter_in_the_symbol_library_card_takes_the_match_shown() {
    let (_tmp, mut h) = coil_placed_last("search-card");
    h.state_mut().set_left_tab(LeftTab::SymbolLibrary);
    h.run_steps(6);
    h.get_by_id(ecad_app::shell::symbol_library::SEARCH).focus();
    h.run_steps(2);
    search(&mut h, "fuse");
    let first = ecad_electrical::symbols::project::search(&ecad_model::Document::default(), "fuse")[0].key;
    assert_eq!(placed_symbol(&h), Some(first));
    assert_eq!(on_the_cursor(&mut h), (true, 1));
    // No match while a symbol is on the cursor: it is dropped.
    h.state_mut().shell.tools.symbol_library.query.clear();
    h.get_by_id(ecad_app::shell::symbol_library::SEARCH).focus();
    h.run_steps(2);
    search(&mut h, "zzz");
    assert_eq!(on_the_cursor(&mut h), (false, 0));
}
