//! Undo and Redo on the demo project: at once for a change made on the screen shown, and after a question for any other
//! (`docs/design/keys.md`, "Undo and Redo").

use super::on_the_demo::{H, demo};
use crate::common::{ById, doc, head, pointer_button, run, screen};
use ecad_app::shell::{Tab, Workspace};
use ecad_engine::agent::gate;
use eframe::egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

const UNDO: &str = "Undo (Ctrl+Z)";
const REDO: &str = "Redo (Ctrl+Y)";

fn go(h: &mut H, w: Workspace, tab: Tab) {
    h.state_mut().choose_workspace(w);
    h.state_mut().shell.state.set_tab(tab);
    h.run_steps(4);
}

fn at(h: &H) -> (Workspace, Tab) {
    (h.state().shell_state().workspace, h.state().shell_state().tab())
}

fn cable(text: &str) -> serde_json::Value {
    json!({"cable": "-W01", "set": {"description": text}})
}

/// Give -W01 the description `text`, on the screen shown.
fn describe(h: &mut H, text: &str) {
    run(h, "cableedit", cable(text));
}

fn description(h: &mut H) -> String {
    let d = doc(h);
    d.cables()[&d.cables_tagged("-W01")[0]].description().map(ToString::to_string).unwrap_or_default()
}

/// The question shown, if one is.
fn question(h: &H) -> Option<String> {
    h.query_by_id("ecad.undo.question").and_then(|n| n.accesskit_node().value().or_else(|| n.accesskit_node().label()))
}

fn press(h: &mut H, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    h.run_steps(3);
}

fn button(h: &mut H, name: &str) {
    h.get_by_label(name).click();
    h.run_steps(3);
}

fn typed(h: &mut H, line: &str) {
    let _ = h.state_mut().submit_command(line);
    h.run_steps(3);
}

/// The demo on Devices ▸ Structure, its last change made in Wiring ▸ Cables.
fn changed_elsewhere(tag: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(tag);
    go(&mut h, Workspace::Wiring, Tab::Cables);
    describe(&mut h, "one");
    go(&mut h, Workspace::Devices, Tab::Structure);
    (tmp, h)
}

#[test]
fn a_change_made_on_the_screen_shown_is_undone_at_once() {
    let (_tmp, mut h, _) = demo("undo-here");
    for (w, tab) in [(Workspace::Draw, Tab::Page), (Workspace::Wiring, Tab::Cables), (Workspace::Panels, Tab::Layout)] {
        go(&mut h, w, tab);
        let was = description(&mut h);
        describe(&mut h, "here");
        press(&mut h, Key::Z);
        assert_eq!((question(&h), description(&mut h)), (None, was), "undone in {w:?}");
        press(&mut h, Key::Y);
        assert_eq!((question(&h), description(&mut h)), (None, "here".into()), "done again in {w:?}");
        press(&mut h, Key::Z);
    }
}

/// The tabs of Draw show one page: a change made under one of them is undone at once under another.
#[test]
fn the_tabs_over_one_page_are_one_screen() {
    let (_tmp, mut h, _) = demo("undo-tabs");
    go(&mut h, Workspace::Draw, Tab::Wire);
    describe(&mut h, "here");
    go(&mut h, Workspace::Draw, Tab::View);
    press(&mut h, Key::Z);
    assert_eq!(question(&h), None);
    assert_ne!(description(&mut h), "here");
}

/// By the key, the button and a typed command: the first press says what was changed and where, and changes nothing; the
/// second does it and the screen stays. Redo does the same, after something else was done.
#[test]
fn a_change_made_on_another_screen_is_asked_about_first() {
    let (_tmp, mut h) = changed_elsewhere("undo-there");
    let shown = at(&h);
    type Way = (&'static str, fn(&mut H), fn(&mut H));
    let ways: [Way; 3] = [
        ("keys", |h| press(h, Key::Z), |h| press(h, Key::Y)),
        ("buttons", |h| button(h, UNDO), |h| button(h, REDO)),
        ("typed", |h| typed(h, "u"), |h| typed(h, "redo")),
    ];
    for (way, undo, redo) in ways {
        for (step, before, after) in [(undo, "one", ""), (redo, "", "one")] {
            h.key_press(Key::Escape);
            h.run_steps(3);
            let (project, was) = (doc(&mut h), head(&mut h));
            step(&mut h);
            let said = question(&h).unwrap_or_else(|| panic!("{way}: nothing was asked"));
            assert!(said.contains("-W01") && said.contains("Wiring ▸ Cables"), "{way}: {said}");
            assert!(doc(&mut h) == project && head(&mut h) == was, "{way}: the first press changed the project");
            assert_eq!(description(&mut h), before, "{way}");
            step(&mut h);
            assert_eq!((question(&h), description(&mut h).as_str(), at(&h)), (None, after, shown), "{way}");
        }
    }
}

/// What takes the question back, and what leaves it.
#[test]
fn another_action_takes_the_question_back() {
    let (_tmp, mut h) = changed_elsewhere("undo-between");
    let empty = h.state().shell.slots.unwrap().main.right_bottom() - vec2(30.0, 30.0);
    let leaves: [(&str, fn(&mut H, Pos2)); 3] = [
        ("the pointer", |h, at| h.hover_at(at)),
        ("the wheel", |h, _| {
            h.event(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, -40.0),
                phase: eframe::egui::TouchPhase::Move,
                source: eframe::egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            });
        }),
        ("the middle button", |h, at| {
            pointer_button(h, at, PointerButton::Middle, true);
            pointer_button(h, at, PointerButton::Middle, false);
        }),
    ];
    press(&mut h, Key::Z);
    for (what, act) in leaves {
        act(&mut h, empty);
        h.run_steps(3);
        assert!(question(&h).is_some(), "{what} took it back");
        assert_eq!(description(&mut h), "one", "{what}");
    }
    let takes: [(&str, fn(&mut H, Pos2)); 5] = [
        ("a click on nothing", |h, at| {
            pointer_button(h, at, PointerButton::Primary, true);
            pointer_button(h, at, PointerButton::Primary, false);
        }),
        ("a key", |h, _| h.key_press(Key::ArrowDown)),
        ("Escape", |h, _| h.key_press(Key::Escape)),
        ("another screen", |h, _| {
            go(h, Workspace::Terminals, Tab::Strips);
            go(h, Workspace::Devices, Tab::Structure);
        }),
        ("Redo", |h, _| press(h, Key::Y)),
    ];
    for (what, act) in takes {
        if question(&h).is_none() {
            press(&mut h, Key::Z);
        }
        assert!(question(&h).is_some(), "asked before {what}");
        act(&mut h, empty);
        h.run_steps(3);
        assert_eq!(question(&h), None, "after {what}");
        press(&mut h, Key::Z);
        assert!(question(&h).is_some(), "asked again after {what}");
        assert_eq!(description(&mut h), "one", "after {what}");
    }
}

/// A key held down is one press: it asks, and answers nothing.
#[test]
fn a_key_held_down_does_not_answer_the_question() {
    let (_tmp, mut h) = changed_elsewhere("undo-held");
    for _ in 0..5 {
        h.event(Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
        h.run_steps(2);
        assert!(question(&h).is_some());
        assert_eq!(description(&mut h), "one");
    }
    h.event(Event::Key { key: Key::Z, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::COMMAND });
    h.run_steps(2);
    press(&mut h, Key::Z);
    assert_eq!((question(&h), description(&mut h)), (None, String::new()));
}

/// On the page the view is zoomed by keys and by the bar's buttons, which change nothing.
#[test]
fn zooming_keeps_the_question() {
    let (_tmp, mut h, _) = demo("undo-zoom");
    go(&mut h, Workspace::Wiring, Tab::Cables);
    describe(&mut h, "one");
    go(&mut h, Workspace::Draw, Tab::Page);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some_and(|q| q.contains("Wiring ▸ Cables")), "{:?}", question(&h));
    h.key_press(Key::F);
    h.run_steps(3);
    button(&mut h, "Zoom in");
    assert!(question(&h).is_some(), "zooming took it back");
    press(&mut h, Key::Z);
    assert_eq!((question(&h), description(&mut h)), (None, String::new()));
}

/// Several from one other screen: one question, then each press undoes one, until something is done in between or one comes
/// from a third screen.
#[test]
fn several_from_one_screen_are_asked_about_once() {
    let (_tmp, mut h, _) = demo("undo-several");
    go(&mut h, Workspace::Terminals, Tab::Strips);
    describe(&mut h, "zero");
    go(&mut h, Workspace::Wiring, Tab::Cables);
    for text in ["one", "two", "three", "four"] {
        describe(&mut h, text);
    }
    go(&mut h, Workspace::Devices, Tab::Structure);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some());
    for left in ["three", "two"] {
        press(&mut h, Key::Z);
        assert_eq!((question(&h), description(&mut h).as_str()), (None, left));
    }
    h.key_press(Key::Escape);
    h.run_steps(3);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some(), "asked again after something else was done");
    for left in ["one", "zero"] {
        press(&mut h, Key::Z);
        assert_eq!((question(&h), description(&mut h).as_str()), (None, left));
    }
    press(&mut h, Key::Z);
    assert!(question(&h).is_some_and(|q| q.contains("Terminals")), "the third screen is asked about: {:?}", question(&h));
    assert_eq!(description(&mut h), "zero");
}

/// A number of steps typed stops at the first that has to be asked about.
#[test]
fn a_count_stops_where_it_has_to_ask() {
    let (_tmp, mut h) = changed_elsewhere("undo-count");
    describe(&mut h, "two");
    describe(&mut h, "three");
    typed(&mut h, "u {\"count\": 3}");
    assert_eq!(description(&mut h), "one");
    assert!(question(&h).is_some_and(|q| q.contains("Wiring ▸ Cables")));
}

/// A change made before the project was opened has no place to name, and one by an agent names the agent.
#[test]
fn a_change_from_before_or_by_an_agent_is_asked_about() {
    let (_tmp, mut h, path) = demo("undo-unknown");
    go(&mut h, Workspace::Wiring, Tab::Cables);
    describe(&mut h, "one");
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    go(&mut h, Workspace::Wiring, Tab::Cables);
    press(&mut h, Key::Z);
    let said = question(&h).expect("asked about a change from before");
    assert!(said.contains("-W01") && !said.contains("Wiring"), "{said}");
    press(&mut h, Key::Z);
    assert_eq!((question(&h), description(&mut h)), (None, String::new()));

    by_agent(&mut h, "cableedit", cable("agent"));
    press(&mut h, Key::Z);
    assert!(question(&h).is_some_and(|q| q.contains("Helper")), "{:?}", question(&h));
    assert_eq!(description(&mut h), "agent");
    press(&mut h, Key::Z);
    assert_eq!(description(&mut h), "");
}

fn by_agent(h: &mut H, id: &str, params: serde_json::Value) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let done = gate::as_agent(&mut t.cad.session, &p, "Helper", |s| s.execute(id, &params).map_err(|e| e.to_string())).unwrap();
    done.result.unwrap().unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(3);
}

/// An agent is never asked, whichever screen the person looks at.
#[test]
fn an_agent_is_not_asked() {
    let (_tmp, mut h) = changed_elsewhere("undo-agent");
    by_agent(&mut h, "undo", json!({}));
    assert_eq!((question(&h), description(&mut h)), (None, String::new()));
    by_agent(&mut h, "redo", json!({}));
    assert_eq!((question(&h), description(&mut h)), (None, "one".into()));
}

/// A tool that runs goes on at the first press: nothing was undone.
#[test]
fn the_question_leaves_a_running_tool_alone() {
    let (_tmp, mut h, _) = demo("undo-tool");
    go(&mut h, Workspace::Wiring, Tab::Cables);
    describe(&mut h, "one");
    go(&mut h, Workspace::Draw, Tab::Page);
    h.state_mut().cad.start("rectang");
    h.run_steps(3);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some());
    assert_eq!(crate::common::running(&h).as_deref(), Some("rectang"));
    let _ = screen(&h, 0.0, 0.0);
}

/// The buttons say what they would take back or bring back, and where when that is another screen.
#[test]
fn the_buttons_name_the_step() {
    let (_tmp, mut h) = changed_elsewhere("undo-names");
    let says = |h: &H, name: &str| h.get_by_label(name).accesskit_node().description();
    let undo = says(&h, UNDO).expect("Undo names the change");
    assert!(undo.contains("-W01") && undo.contains("Wiring ▸ Cables"), "{undo}");
    go(&mut h, Workspace::Wiring, Tab::Cables);
    let undo = says(&h, UNDO).expect("Undo names the change");
    assert!(undo.contains("-W01") && !undo.contains("Wiring"), "{undo}");
    press(&mut h, Key::Z);
    assert!(says(&h, REDO).is_some_and(|r| r.contains("-W01")), "Redo names it");
}

/// Settings change the project too: Undo asks there, over Settings, about a change made elsewhere, and elsewhere about one made there.
#[test]
fn settings_are_a_screen_of_their_own() {
    let (_tmp, mut h) = changed_elsewhere("undo-settings");
    h.state_mut().open_settings_where_left();
    h.run_steps(5);
    crate::common::nothing_focused(&mut h);
    h.run_steps(2);
    press(&mut h, Key::Z);
    assert!(
        question(&h).is_some_and(|q| q.contains("Wiring ▸ Cables")),
        "{:?} focus {:?} {:?}",
        question(&h),
        crate::common::focused(&h),
        h.state().cad.session.log.last()
    );
    press(&mut h, Key::Z);
    assert_eq!((question(&h), description(&mut h)), (None, String::new()));
    describe(&mut h, "here");
    h.state_mut().close_settings();
    h.run_steps(3);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some_and(|q| q.contains(", in Settings")), "{:?}", question(&h));
}

/// Ctrl+Z pressed for the key that Settings ▸ Keys waits for is that key, not Undo.
#[test]
fn a_key_that_is_waited_for_undoes_nothing() {
    use ecad_app::settings::{Section, search};
    let (_tmp, mut h) = changed_elsewhere("undo-waited-for");
    let key = ecad_app::shell::keymap::TABLE.iter().find(|e| e.rebindable).unwrap();
    let found = search::find(&key.name()).into_iter().find(|f| f.row == Some(search::Row::Key(key.id))).unwrap();
    h.state_mut().open_found(found);
    h.run_steps(5);
    assert_eq!(h.state().settings.section, Section::Keys);
    h.get_by_id(&format!("ecad.settings.keys.change.{}", key.id)).click();
    h.run_steps(3);
    press(&mut h, Key::Z);
    assert_eq!((question(&h), description(&mut h)), (None, "one".into()));
}

/// Back and forth over the steps just taken nothing is asked; a step beyond them from another screen is, and so is one of them after
/// something else was done.
#[test]
fn back_and_forth_over_the_same_steps_asks_nothing() {
    let (_tmp, mut h, _) = demo("undo-back-and-forth");
    go(&mut h, Workspace::Wiring, Tab::Cables);
    for text in ["one", "two", "three"] {
        describe(&mut h, text);
    }
    go(&mut h, Workspace::Devices, Tab::Structure);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some());
    for (key, left) in [(Key::Z, "two"), (Key::Z, "one"), (Key::Y, "two"), (Key::Y, "three"), (Key::Z, "two"), (Key::Z, "one")] {
        press(&mut h, key);
        assert_eq!((question(&h), description(&mut h).as_str()), (None, left), "{key:?}");
    }
    press(&mut h, Key::Y);
    press(&mut h, Key::Z);
    assert_eq!(description(&mut h), "one");
    press(&mut h, Key::Z);
    assert!(question(&h).is_some(), "the step beyond them");
    press(&mut h, Key::Z);
    assert_eq!(description(&mut h), "");
    h.key_press(Key::Escape);
    h.run_steps(3);
    press(&mut h, Key::Y);
    assert_eq!((question(&h).is_some(), description(&mut h).as_str()), (true, ""), "something else was done");
}

/// A page added in PLC is shown in Draw: it is undone at once there, and asked about in PLC.
#[test]
fn a_command_that_leads_to_another_screen_counts_there() {
    let (_tmp, mut h, _) = demo("undo-led");
    let pages = doc(&mut h).page_order().len();
    let added = |h: &mut H| {
        h.state_mut().show_list(ecad_app::shell::ListsView::Plc);
        h.run_steps(4);
        super::on_the_demo::in_plc(h, "Node", ecad_app::workspace::frame::ADD_TO_PROJECT);
        h.get_by_id(ecad_app::pages::add_page::ADD).click();
        h.run_steps(4);
        assert_eq!(at(h).0, Workspace::Draw, "the page is shown");
        assert_eq!(doc(h).page_order().len(), pages + 1);
    };
    added(&mut h);
    press(&mut h, Key::Z);
    assert_eq!((question(&h), doc(&mut h).page_order().len()), (None, pages));
    added(&mut h);
    h.state_mut().choose_workspace(Workspace::Plc);
    h.run_steps(4);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some_and(|q| q.contains(", in Draw")), "{:?}", question(&h));
    assert_eq!(doc(&mut h).page_order().len(), pages + 1);
}

/// A screen the person chose takes no change along, nor one
/// written by leaving Settings.
#[test]
fn a_change_stays_where_it_was_made_when_the_person_goes() {
    let (_tmp, mut h, _) = demo("undo-walked");
    go(&mut h, Workspace::Wiring, Tab::Cables);
    // In one frame, as when a key both writes a cell and leads away.
    h.state_mut().cad.run("cableedit", cable("one")).unwrap();
    h.state_mut().choose_workspace(Workspace::Devices);
    h.run_steps(4);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some_and(|q| q.contains("Wiring ▸ Cables")), "{:?}", question(&h));
    h.state_mut().open_settings_where_left();
    h.run_steps(4);
    h.state_mut().cad.run("cableedit", cable("two")).unwrap();
    h.state_mut().close_settings();
    h.run_steps(4);
    press(&mut h, Key::Z);
    assert!(question(&h).is_some_and(|q| q.contains(", in Settings")), "{:?}", question(&h));
    // And a command that leads to a page in the same frame takes its change along.
    go(&mut h, Workspace::Wiring, Tab::Cables);
    h.state_mut().cad.run("cableedit", cable("three")).unwrap();
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(4);
    press(&mut h, Key::Z);
    assert_eq!((question(&h), description(&mut h).as_str()), (None, "two"));
}
