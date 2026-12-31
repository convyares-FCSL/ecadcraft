//! Headless in the app: Settings ▸ Agent (the switch, status, port, Remember, the two cards
//! and their arrow keys), the settings file, `--control` holding changes for this run, the top-bar
//! icon opening and closing the Agent panel, the panel's own controls in every state (the switch,
//! what an agent may do, Take back control, Let it go on, Stop) and Undo session with and without the
//! person's steps on top, by element name.

use ecad_app::agent::controls as ac;
use ecad_app::agent::undo_session as us;
use ecad_app::agent::{self, AgentState, SessionDo};
use ecad_app::settings::agent as sa;
use ecad_app::shell::app::App;
use ecad_engine::agent::access::{self, Mode, Preference};
use ecad_engine::cables::views::Settings;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::window::bridge::{H, conductors, live_app, person_wire, server, wire};

fn dir(what: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("ecad-agent-ui-{what}-{}", ecad_engine::session_seed()))
}

/// An app with its own settings folder, Settings ▸ Agent open.
pub(crate) fn app_with(settings: &std::path::Path) -> H {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    t.agent.use_settings(Settings::at(settings));
    t.open_settings(ecad_app::settings::Section::Agent);
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(eframe::egui::vec2(1400.0, 900.0))
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            t,
        );
    h.run_steps(3);
    h
}

/// The same app with Settings closed, so only the Agent panel holds the access controls.
fn panel_app_with(settings: &std::path::Path) -> H {
    let mut h = app_with(settings);
    h.state_mut().shell.settings_open = false;
    h.run_steps(2);
    h
}

/// The Agent panel's "An agent may" choice named `words`.
fn may_choice(words: &str) -> String {
    format!("{}.{}", ecad_app::agent::panel::MAY, words.to_lowercase())
}

/// A card's accessible label: its title and its line.
fn card(title: &str, line: &str) -> String {
    format!("{title}: {line}")
}

const READ: (&str, &str) = ("Read only", "An agent may read this project and its pages. It cannot change anything.");
const WRITE: (&str, &str) = ("Change the drawing", "An agent may also change the project. Every change is yours to undo.");

fn checked(h: &H, label: &str) -> bool {
    format!("{:?}", h.get_by_label(label).accesskit_node().toggled()) == "Some(True)"
}

/// Click the top-bar agent icon (a button named by the state's words).
fn click_icon(h: &mut H) {
    let words = h.state().agent.state().words();
    h.run_steps(30);
    h.get_by_role_and_label(Role::Button, &words).click();
    h.run_steps(3);
}

/// The control named `label` (its words) or with stable id `label`: not a switch's words after it (a Label of the
/// same name).
fn control<'h>(h: &'h H, label: &'h str) -> egui_kittest::Node<'h> {
    let Some(n) = h.query_all_by_label(label).chain(h.query_all(crate::common::by_id(label))).find(|n| n.accesskit_node().role() != Role::Label)
    else {
        panic!("no control {label}")
    };
    n
}

/// Click a control by its label, scrolled into view, past egui's double-click window (simulated
/// time).
fn click(h: &mut H, label: &str) {
    control(h, label).scroll_to_me();
    h.run_steps(30);
    control(h, label).click();
    h.run_steps(3);
}

/// Type `port` into the port field and leave it.
fn type_port(h: &mut H, port: u16) {
    h.state_mut().agent.port_text = port.to_string();
    h.state_mut().agent_run_port();
    h.run_steps(2);
}

#[test]
fn the_settings_page_shows_off_listening_and_saves_the_choice() {
    let d = dir("page");
    let mut h = app_with(&d);
    assert!(h.query_by_role_and_label(Role::RadioGroup, ac::AGENT_MODE).is_some(), "the radio group");
    assert!(h.query_by_role_and_label(Role::TextInput, ac::AGENT_PORT).is_none(), "the port is under More");
    click(&mut h, sa::MORE);
    assert!(h.query_by_role_and_label(Role::TextInput, ac::AGENT_PORT).is_some());
    assert!(h.query_by_role_and_label(Role::CheckBox, sa::AGENT_REMEMBER).is_some());
    assert!(h.query_by_role_and_label(Role::CheckBox, ac::AGENT_SWITCH).is_some(), "the switch");
    assert!(!h.state().agent.remember, "Remember this choice is off on a fresh profile");
    assert_eq!(h.state().agent.status_text(), "Off: nothing listens");
    assert!(checked(&h, &card(READ.0, READ.1)), "Read only is what the switch turns on at first");
    // Change the drawing while off: chosen for the switch, nothing turns on.
    let port = crate::common::free_port();
    type_port(&mut h, port);
    click(&mut h, &card(WRITE.0, WRITE.1));
    assert_eq!(h.state().agent.pref.mode, Mode::Off, "a card does not turn access on");
    assert_eq!(h.state().agent.last_on, Mode::Write);
    // The switch turns it on with Change the drawing: saved, and the listener starts.
    click_switch(&mut h);
    assert_eq!(h.state().agent.pref.mode, Mode::Write);
    assert_eq!(h.state().agent.status_text(), format!("Listening on port {port}"), "the port only, no address");
    assert!(h.query_by_label(&h.state().agent.status_text()).is_some(), "the status, named by its words");
    assert_eq!(access::load(&Settings::at(&d)).preference, Preference { mode: Mode::Off, port }, "not remembered: Off next start");
    // Remember on: the mode is saved for the next start.
    click(&mut h, sa::AGENT_REMEMBER);
    assert!(h.state().agent.remember);
    assert_eq!(access::load(&Settings::at(&d)).preference, Preference { mode: Mode::Write, port });
    // Off again: the mode holds for this run, Off is saved.
    click(&mut h, sa::AGENT_REMEMBER);
    assert!(!h.state().agent.remember);
    assert_eq!(h.state().agent.pref.mode, Mode::Write, "held for this run");
    assert_eq!(access::load(&Settings::at(&d)).preference, Preference { mode: Mode::Off, port });
    h.state_mut().agent_set_remember(true);
    assert_eq!(access::load(&Settings::at(&d)).preference.mode, Mode::Write, "remembered again");
    // A bad port keeps the old one and warns.
    h.state_mut().agent.port_text = "80".into();
    h.state_mut().agent_run_port();
    h.run_steps(2);
    assert!(h.state().agent.port_warning);
    assert_eq!(h.state().agent.pref.port, port);
    assert!(h.query_by_label(ac::AGENT_PORT_RANGE).is_some());
    // Off again, by the switch in one click: saved.
    click_switch(&mut h);
    assert_eq!(access::load(&Settings::at(&d)).preference.mode, Mode::Off);
    assert_eq!(h.state().agent.status_text(), "Off: nothing listens");
    assert!(checked(&h, &card(WRITE.0, WRITE.1)), "the switch keeps what it turns on next");
    let _ = std::fs::remove_dir_all(&d);
}

/// Under `--control` every control still works: a mode holds for this run (never written), the
/// switch turns access off and on again, and a new port is saved for the next start.
#[test]
fn control_flag_holds_changes_for_this_run() {
    let d = dir("flag");
    let mut h = app_with(&d);
    let port = crate::common::free_port();
    h.state_mut().agent.control_flag(port);
    h.run_steps(3);
    assert_eq!(h.state().agent.status_text(), format!("On for this run (--control {port})"));
    let read = card(READ.0, READ.1);
    assert!(!h.get_by_label(&read).accesskit_node().is_disabled(), "the cards work under --control");
    click(&mut h, &read);
    assert_eq!(h.state().agent.pref.mode, Mode::Read, "held for this run");
    click_switch(&mut h);
    assert_eq!(h.state().agent.pref.mode, Mode::Off, "off in one click");
    assert!(!Settings::at(&d).dir().unwrap().join(access::FILE_NAME).exists(), "the mode is never written under --control");
    click_switch(&mut h);
    assert_eq!(h.state().agent.pref.mode, Mode::Read, "on again with Read only");
    let next = crate::common::free_port();
    type_port(&mut h, next);
    assert!(h.state().agent.restart_note, "used at the next start");
    assert_eq!(access::load(&Settings::at(&d)).preference, Preference { mode: Mode::Off, port: next }, "only the port is written");
    click(&mut h, sa::MORE);
    assert!(h.get_by_role_and_label(Role::CheckBox, sa::AGENT_REMEMBER).accesskit_node().is_disabled(), "Remember stays with the file");
    let _ = std::fs::remove_dir_all(&d);
}

/// The top-bar icon opens and closes the Agent panel, with access off too: the panel then shows
/// the switch and what an agent may do, both editable, and a link to the port in Settings.
#[test]
fn the_icon_opens_and_closes_the_panel_with_its_controls_editable_while_off() {
    let d = dir("icon");
    let mut h = panel_app_with(&d);
    assert!(!h.state().agent_panel_open());
    click_icon(&mut h);
    assert!(h.state().agent_panel_open(), "one click opens the panel");
    assert!(h.query_by_role_and_label(Role::CheckBox, ac::AGENT_SWITCH).is_some_and(|n| !n.accesskit_node().is_disabled()));
    for may in [READ.0, WRITE.0] {
        assert!(h.query(crate::common::by_id(&may_choice(may))).is_some_and(|n| !n.accesskit_node().is_disabled()), "{may}");
    }
    assert!(h.query_by_role_and_label(Role::Link, ac::SETTINGS).is_some(), "the port is in Settings, a link away");
    assert!(h.query_by_label(ecad_app::agent::panel::NO_AGENT_OFF).is_some(), "how to start, not empty space");
    assert!(ecad_app::agent::panel::NO_AGENT_OFF.contains("ecad-mcp --connect"), "it names the server to start");
    assert!(h.query_by_role_and_label(Role::Link, ecad_app::agent::panel::HOW_TO).is_some(), "and the guide's link");
    let port = crate::common::free_port();
    type_port(&mut h, port);
    assert_eq!(access::load(&Settings::at(&d)).preference.port, port, "the port is saved while off");
    click(&mut h, &may_choice(WRITE.0));
    click_switch(&mut h);
    assert_eq!(h.state().agent.pref, Preference { mode: Mode::Write, port });
    assert!(h.state().agent_panel_open(), "the panel stays open as access turns on");
    click_icon(&mut h);
    assert!(!h.state().agent_panel_open(), "a second click closes it");
    h.state_mut().agent_switch(false);
    let _ = std::fs::remove_dir_all(&d);
}

/// With an agent connected, the panel's switch turns access off in one click: the session ends,
/// its record is kept, and the panel stays open saying Off.
#[test]
fn the_switch_turns_access_off_with_an_agent_connected() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.state_mut().set_agent_panel(true);
    h.run_steps(2);
    // What an agent may do stays editable while connected; the port is in Settings, a link away.
    assert!(!control(&h, &may_choice(READ.0)).accesskit_node().is_disabled());
    assert!(h.query_by_role_and_label(Role::Link, ac::SETTINGS).is_some());
    click_switch(&mut h);
    assert_eq!(h.state().agent.state(), AgentState::Off);
    assert!(h.state().agent_view().is_some_and(|v| !v.live()), "the session ended, its record kept");
    assert!(h.state().agent_panel_open());
    assert_eq!(h.state().agent.status_text(), "Off: nothing listens");
}

#[test]
fn a_port_in_use_says_so_and_an_unreadable_file_reads_as_off() {
    let d = dir("busy");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join(access::FILE_NAME), "{ not json").unwrap();
    let mut h = app_with(&d);
    assert_eq!(h.state().agent.pref.mode, Mode::Off);
    assert!(h.state().cad.session.log.iter().any(|l| l == access::UNREADABLE), "said once in the history");
    let taken = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = taken.local_addr().unwrap().port();
    h.state_mut().agent.control_flag(port);
    h.run_steps(4);
    assert_eq!(h.state().agent.listen(), agent::Listen::InUse(port));
    assert_eq!(h.state().agent.status_text(), format!("Port {port} is in use"));
    assert_eq!(h.state().agent.state(), AgentState::Stopped { port });
    drop(taken);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_panel_takes_control_back_lets_the_agent_go_on_and_disconnects() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    // The icon is a button named by the state; it opens the Agent panel.
    click_icon(&mut h);
    assert!(h.state().agent_panel_open(), "the panel is open");
    click(&mut h, ac::TAKE_BACK);
    assert!(matches!(h.state().agent.state(), AgentState::TakenBack { .. }));
    assert_eq!(a.exec_refused(&mut h, "wire", wire(5.0)), ecad_engine::agent::control::TAKEN_BACK);
    assert!(a.ok(&mut h, "ecad_project", json!({}))["head"].is_number(), "reads continue");
    click(&mut h, ac::GO_ON);
    assert!(!h.state().agent.control.taken_back(), "the agent goes on");
    a.exec(&mut h, "wire", wire(5.0));
    click(&mut h, ac::STOP);
    assert!(h.state().agent_view().is_some_and(|v| !v.live()), "finished, kept");
    assert_eq!(a.exec_refused(&mut h, "wire", wire(10.0)), agent::DISCONNECTED);
    h.state_mut().agent_run_session(SessionDo::Dismiss, None);
    h.run_steps(2);
    assert!(h.state().agent_view().is_none());
}

#[test]
fn undo_session_takes_back_the_agents_steps_as_the_persons_undos() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    let base = conductors(&mut h);
    a.exec(&mut h, "wire", wire(0.0));
    a.exec(&mut h, "wire", wire(5.0));
    assert_eq!(h.state().agent_view().unwrap().steps, 2);
    click_icon(&mut h);
    click(&mut h, "Undo session (2)");
    assert_eq!(conductors(&mut h), base);
    assert_eq!(h.state().agent_view().unwrap().steps, 0);
    assert!(h.state().cad.session.log.iter().any(|l| l.starts_with("Undid 2 agent steps")), "{:?}", h.state().cad.session.log);
    let log = crate::window::bridge::authors(&mut h);
    let n = log.len();
    assert_eq!(log[n - 2..], [ecad_model::Author::User, ecad_model::Author::User], "the person's undos");
}

#[test]
fn undo_session_asks_first_when_the_persons_steps_are_on_top() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    let base = conductors(&mut h);
    a.exec(&mut h, "wire", wire(0.0));
    person_wire(&mut h, 2.0);
    a.exec(&mut h, "wire", wire(5.0));
    // Cancel changes nothing.
    h.state_mut().agent_run_session(SessionDo::Undo, None);
    h.run_steps(2);
    let c = h.state().agent.undo_confirm.clone().unwrap();
    assert_eq!(c.plan.steps.len(), 3);
    assert_eq!(c.plan.after, 1);
    assert!(c.text().starts_with("1 of your own steps comes after the agent's: #"), "{}", c.text());
    assert!(h.query(crate::common::by_id(us::CONFIRM)).is_some());
    h.get(crate::common::by_id(us::CANCEL)).click();
    h.run_steps(2);
    assert!(h.state().agent.undo_confirm.is_none());
    assert_eq!(conductors(&mut h), base + 3);
    // Only the agent's steps after my last one.
    h.state_mut().agent_run_session(SessionDo::Undo, None);
    h.run_steps(2);
    h.get(crate::common::by_id(us::AFTER)).click();
    h.run_steps(2);
    assert_eq!(conductors(&mut h), base + 2);
    // Then all of it.
    h.state_mut().agent_run_session(SessionDo::Undo, None);
    h.run_steps(2);
    h.get(crate::common::by_id(us::ALL)).click();
    h.run_steps(2);
    assert_eq!(conductors(&mut h), base);
}

/// The cards are a radio group: the arrow keys move to the next card and choose it.
#[test]
fn the_cards_arrow_keys_choose() {
    use eframe::egui::Key;
    let d = dir("arrows");
    let mut h = app_with(&d);
    type_port(&mut h, crate::common::free_port());
    h.state_mut().agent_set_remember(true);
    h.state_mut().agent_switch(true);
    h.run_steps(30);
    assert_eq!(h.state().agent.pref.mode, Mode::Read, "on with Read only");
    h.get_by_label(&card(READ.0, READ.1)).focus();
    h.run_steps(2);
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    assert_eq!(h.state().agent.pref.mode, Mode::Write, "Down chose Change the drawing");
    assert_eq!(format!("{:?}", h.get_by_label(&card(WRITE.0, WRITE.1)).accesskit_node().toggled()), "Some(True)");
    h.key_press(Key::ArrowLeft);
    h.run_steps(3);
    assert_eq!(h.state().agent.pref.mode, Mode::Read, "Left went back");
    assert_eq!(access::load(&Settings::at(&d)).preference.mode, Mode::Read, "saved as clicking saves");
    let _ = std::fs::remove_dir_all(&d);
}

/// Remember this choice follows the file: off on a fresh profile, on when the file holds a mode
/// that is on, off again when it holds Off.
#[test]
fn remember_this_choice_is_off_unless_the_file_holds_a_mode() {
    let d = dir("remember");
    let mut h = app_with(&d);
    assert!(!h.state().agent.remember, "fresh: off");
    access::store(&Settings::at(&d), &Preference { mode: Mode::Read, port: access::DEFAULT_PORT }).unwrap();
    h.state_mut().agent.use_settings(Settings::at(&d));
    assert!(h.state().agent.remember, "a remembered mode: on");
    access::store(&Settings::at(&d), &Preference { mode: Mode::Off, port: access::DEFAULT_PORT }).unwrap();
    h.state_mut().agent.use_settings(Settings::at(&d));
    assert!(!h.state().agent.remember, "Off in the file: off");
    let _ = std::fs::remove_dir_all(&d);
}

/// The switches' words are drawn whole after the switch, never cut to a label column: each words
/// node is as wide as its text (or wraps), inside the window, in English and with a long label.
#[test]
fn the_switches_words_are_never_cut() {
    let d = dir("words");
    let mut h = app_with(&d);
    click(&mut h, sa::MORE);
    let h = h;
    let width = |text: &str| {
        let font = ecad_widgets::fonts::font(&h.ctx, ecad_widgets::tokens::ui_type::BODY);
        h.ctx.fonts_mut(|f| f.layout_no_wrap(text.to_string(), font, eframe::egui::Color32::WHITE).size().x)
    };
    // Every such words node (Settings' section list names Agent access too).
    for words in [sa::AGENT_REMEMBER, ac::AGENT_SWITCH] {
        let nodes: Vec<_> = h.query_all_by_role_and_label(Role::Label, words).map(|n| n.rect()).collect();
        assert!(!nodes.is_empty(), "{words}");
        for r in nodes {
            assert!(r.width() + 0.5 >= width(words), "{words}: {} for {}", r.width(), width(words));
            assert!(r.right() <= 1400.0, "{words} inside the window");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
    // A long label in a narrow column wraps instead of being cut.
    let long = "Diese Auswahl für den nächsten Start von ECAD merken und wieder verwenden";
    let mut h = Harness::builder().with_size(eframe::egui::vec2(260.0, 200.0)).build_ui(|ui| {
        let mut on = false;
        ecad_widgets::control::switch_row(ui, &mut on, long, true);
    });
    h.run();
    let r = h.get_by_role_and_label(Role::Label, long).rect();
    assert!(r.right() <= 260.0 && r.height() > ecad_widgets::tokens::size::CONTROL, "wrapped: {r:?}");
}

/// Click the Agent access switch (a check box; the Settings section of the same name is a button).
fn click_switch(h: &mut H) {
    h.get_by_role_and_label(Role::CheckBox, ac::AGENT_SWITCH).scroll_to_me();
    h.run_steps(30);
    h.get_by_role_and_label(Role::CheckBox, ac::AGENT_SWITCH).click();
    h.run_steps(3);
}
