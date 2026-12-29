//! A circuit of the demo project worked on its pages, step by step as "Try the demo project" in `docs/user/simulation.md` has it: what
//! a click does, what is refused meanwhile, that nothing stays, and that a person's own lists do.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::Workspace;
use ecad_app::simulation::lists::View;
use ecad_electrical::circuits::simulation::run::{Act, State};
use ecad_engine::simulation::REFUSAL;
use ecad_model::PageId;
use ecad_widgets::Theme;
use eframe::egui::{Key, Modifiers, PointerButton, pos2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::stage::{BREAKER, START, Stage, WIRE};
use crate::pages::project_panel::{active, doc, head};

/// The middle of the overload relay's contact and of the stop button.
const STOP: [f64; 2] = [45.0, 225.0];

#[test]
fn the_pump_of_the_demo_starts_holds_and_stops_by_clicks_on_the_page() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    assert!(!s.h.state().is_simulating(), "entering starts nothing");
    s.h.get_by_label("Run").click();
    s.wait(1);
    s.h.get_by_label("Nothing feeds L1, L2, L3.");
    s.click(START);
    assert_eq!(s.state("-K01"), Some(State::Off), "nothing feeds it yet");
    s.h.get_by_label("Use").click();
    s.wait(1);
    assert!(s.h.query_by_label("Nothing feeds L1, L2, L3.").is_none());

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

/// The lists follow the page until one is changed. That one stays as it is on every page, and is there after a restart; the project's
/// file knows nothing of it.
#[test]
fn a_persons_own_list_and_supply_are_there_after_a_restart() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.h.get_by_label("-K01, Pump contactor");
    s.click_with(BREAKER, PointerButton::Secondary);
    s.wait(1);
    s.h.get_by_label("Add to Watch").click();
    s.wait(1);
    s.h.get_by_label("Take -H01 off the list").click();
    s.wait(1);
    s.page("Motor starter");
    s.wait(1);
    let own = |s: &Stage| {
        let rows = ["-K01, Pump contactor", "-Q03, Control circuit breaker", "-H01, Pump running"];
        rows.map(|r| s.h.query_by_label(r).is_some())
    };
    assert_eq!(own(&s), [true, true, false], "Watch is a person's own; Operate follows the page");
    s.h.get_by_label("-Q11, Pump motor breaker");

    let (shell, views) = s.h.state_mut().shell.to_save();
    let views = views.or_else(|| Some(s.h.state().shell.views.to_stored()));
    s.h.state_mut().shell.views = Default::default();
    s.h.state_mut().shell.load(shell.as_deref(), views.as_deref());
    s.h.run_steps(3);
    let kept: Vec<View> = s.h.state().shell.views.projects.values().map(|p| p.simulation.clone()).filter(|v| !v.is_empty()).collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].setup.supply.map(|s| s.to_string()).as_deref(), Some("400/230 V 3~ 50 Hz"));
    s.enter();
    s.press_ribbon(SimulationRun::Run);
    s.wait(1);
    assert_eq!(own(&s), [true, true, false]);
    assert!(s.h.query_by_label("Use").is_none(), "the supply given before feeds it again");
}
