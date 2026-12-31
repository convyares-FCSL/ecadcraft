//! A circuit of the demo project worked on its pages, step by step as "Try the demo project" in `docs/user/simulation.md` has it: what
//! a click does, what is refused meanwhile, and that nothing stays.

use std::time::Duration;

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::Workspace;
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_engine::simulation::REFUSAL;
use ecad_model::PageId;
use ecad_simulation::run::{Act, State};
use ecad_widgets::Theme;
use eframe::egui::{Key, Modifiers, PointerButton, Rect, pos2, vec2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::stage::{BREAKER, Place, START, STOP, Stage, WHOLE, WIRE};
use crate::pages::project_panel::{active, doc, head};

#[test]
fn the_pump_of_the_demo_starts_holds_and_stops_by_clicks_on_the_page() {
    let mut s = Stage::new(Theme::DARK);
    s.says_no_supply();
    s.page("Control");
    s.enter();
    assert!(!s.h.state().is_simulating(), "entering starts nothing");
    s.h.get_by_label("Run").click();
    s.wait(1);
    s.h.get_by_label("Fed with 400/230 V 3~ 50 Hz: the drawing does not say it");
    s.press_ribbon(SimulationRun::AllOn);

    s.click(START);
    s.wait(3);
    assert_eq!(s.state("-K01"), Some(State::PulledIn), "it holds itself after the button came up");
    s.wait(12);
    assert!(matches!(s.state("-M01"), Some(State::Turning { forward: true, .. })));

    // Held down, also where the mouse leaves the page.
    let stop = s.screen(STOP);
    s.hover(stop);
    s.button(stop, PointerButton::Primary, true);
    s.wait(2);
    assert_eq!((s.state("-S01"), s.state("-K01")), (Some(State::On), Some(State::Off)));
    let away = pos2(900.0, 20.0);
    s.hover(away);
    assert_eq!(s.state("-S01"), Some(State::On));
    s.button(away, PointerButton::Primary, false);
    s.wait(1);
    assert_eq!((s.state("-S01"), s.state("-K01")), (Some(State::Off), Some(State::Off)));

    s.click(START);
    s.wait(3);
    s.click(BREAKER);
    s.wait(2);
    assert_eq!((s.state("-Q03"), s.state("-K01")), (Some(State::Off), Some(State::Off)));
    s.click(BREAKER);
    assert_eq!(s.state("-Q03"), Some(State::On));

    s.press_ribbon(SimulationRun::Cut);
    s.click(WIRE);
    s.h.key_press(Key::Escape);
    s.wait(1);
    s.click(START);
    s.wait(3);
    assert_eq!(s.state("-K01"), Some(State::Off), "the wire to it is cut");
    s.press_ribbon(SimulationRun::Cut);
    s.click(WIRE);
    s.press_ribbon(SimulationRun::Cut);
    s.click(START);
    s.wait(3);
    assert_eq!(s.state("-K01"), Some(State::PulledIn), "the wire is mended");

    // What tripped on another page is said here, with the way to it.
    let power = page_named(&mut s, "Motor starter");
    s.act("-Q11", Act::Trip);
    s.wait(1);
    // In the line, and said to a screen reader.
    assert!(s.h.get_all_by_label("-Q11  tripped by hand").next().is_some());
    s.h.get_by_label("Go to").click();
    s.wait(1);
    assert_eq!(active(&mut s.h), Some(power));
    assert!(s.h.state().is_simulating(), "a go-to stays in the workspace");
    s.press_ribbon(SimulationRun::MendAll);
    assert_eq!(s.state("-Q11"), Some(State::On));
    assert!(s.h.state().cad.session.selection().is_empty(), "nothing on the page was picked");
}

fn page_named(s: &mut Stage, title: &str) -> PageId {
    let d = doc(&mut s.h);
    *d.page_order().iter().find(|p| d.pages()[*p].title == *title).unwrap()
}

#[test]
fn the_project_cannot_change_while_it_runs_and_leaving_ends_the_trial() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    let before = (head(&mut s.h), doc(&mut s.h));
    s.enter();
    s.run_fed();
    s.click(START);
    let edit = ("newpage", json!({"title": "Another"}));
    let refused = s.h.state_mut().cad.run(edit.0, edit.1.clone()).unwrap_err().to_string();
    assert!(refused.contains(REFUSAL), "{refused}");
    // A tool's key starts nothing there.
    let at = s.screen([200.0, 200.0]);
    s.hover(at);
    s.h.key_press_modifiers(Modifiers::NONE, Key::W);
    s.wait(1);
    assert!(s.h.state().cad.session.running.is_none());
    assert_eq!((head(&mut s.h), doc(&mut s.h)), before, "trying a circuit writes nothing");

    s.h.state_mut().choose_workspace(Workspace::Draw);
    s.wait(1);
    assert!(!s.h.state().is_simulating());
    assert_eq!(s.state("-K01"), None);
    s.run(edit.0, edit.1);
    s.page("Control");
    s.click(BREAKER);
    assert!(!s.h.state().cad.session.selection().is_empty(), "a click picks again");
}

/// The list of a right-click is moved in at the edges of the page, as the wheel of the drawing is: letting the button go chooses nothing.
#[test]
fn a_right_click_near_an_edge_opens_the_list_and_does_nothing() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    let clear = s.h.state().shell.slots.expect("laid out").clear().shrink(40.0);
    let [x, y] = START.at(&mut s);
    let part = Bounds2 { min: Vec2::new(x - 10.0, y - 10.0), max: Vec2::new(x + 10.0, y + 10.0) };
    for spot in [clear.center_top(), clear.center_bottom(), clear.left_center(), clear.right_center(), clear.right_bottom()] {
        assert!(s.h.state_mut().fit_bounds(part, Rect::from_center_size(spot, vec2(60.0, 60.0))));
        s.h.run_steps(3);
        s.click_with(START, PointerButton::Secondary);
        s.wait(2);
        assert!(s.h.query_all_by_label_contains("Graph: on or off").next().is_some(), "{spot:?}: the list is open");
        assert_eq!((s.state("-S02"), s.state("-K01")), (Some(State::Off), Some(State::Off)), "{spot:?}: nothing was done");
        s.h.key_press(Key::Escape);
        s.wait(1);
    }
}

#[test]
fn the_line_says_how_fast_it_really_goes_while_the_computer_cannot_keep_up() {
    let mut s = Stage::new(Theme::DARK);
    s.enter();
    s.run_fed();
    s.lag(WHOLE);
    let says = |s: &Stage, words: &str| s.h.query_all_by_label_contains(words).count() > 0;
    assert!(!says(&s, "keep up"));
    // Five milliseconds of each hundred.
    s.lag(Duration::ZERO);
    assert!(says(&s, "×0.05 of ×1: this computer can't keep up"));
    s.lag(WHOLE);
    assert!(!says(&s, "keep up"), "it is back");
    s.lag(Duration::ZERO);
    s.press_ribbon(SimulationRun::Pause);
    s.h.run_steps(2);
    assert!(!says(&s, "keep up"), "a paused one does not lag");
}
