//! Headless in the app: Settings ▸ Agent access (status, port, Remember, the three cards and their
//! arrow keys), the
//! settings file, the top-bar icon's popup (Pause writes, Resume, Disconnect) and Undo session with
//! and without the person's steps on top, by element name.

use ecad_app::agent::popup as pp;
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

/// An app with its own settings folder, Settings ▸ Agent access open.
fn app_with(settings: &std::path::Path) -> H {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    t.agent.use_settings(Settings::at(settings));
    t.open_settings(ecad_app::settings::Section::AgentAccess);
    let mut h = Harness::builder().with_size(eframe::egui::vec2(1400.0, 900.0)).build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        t,
    );
    h.run_steps(3);
    h
}

/// A card's accessible label: its title and its line.
fn card(title: &str, line: &str) -> String {
    format!("{title}: {line}")
}

const OFF: (&str, &str) = ("Off", "Nothing listens; no agent can connect.");
const WRITE: (&str, &str) = ("Read and change", "An agent may also change the project. Every change is yours to undo.");

/// Click the top-bar agent icon (a menu button named by the state's words).
fn click_icon(h: &mut H) {
    let words = h.state().agent.state().words();
    h.run_steps(30);
    h.get_by_role_and_label(Role::Button, &words).click();
    h.run_steps(3);
}

#[test]
fn the_settings_page_shows_off_listening_and_this_run_and_saves_the_choice() {
    let d = dir("page");
    let mut h = app_with(&d);
    assert!(h.query_by_role_and_label(eframe::egui::accesskit::Role::RadioGroup, sa::AGENT_MODE).is_some(), "the radio group");
    assert!(h.query_by_role_and_label(Role::TextInput, sa::AGENT_PORT).is_some());
    assert!(h.query_by_label(sa::AGENT_REMEMBER).is_some());
    assert_eq!(h.state().agent.status_text(), "Off: nothing listens");
    assert_eq!(format!("{:?}", h.get_by_label(&card(OFF.0, OFF.1)).accesskit_node().toggled()), "Some(True)", "Off is chosen");
    // Read and change, by its card: saved, and the listener starts.
    h.state_mut().agent.port_text = crate::common::free_port().to_string();
    h.state_mut().agent_run_port();
    h.get_by_label(&card(WRITE.0, WRITE.1)).click();
    h.run_steps(3);
    assert_eq!(h.state().agent.pref.mode, Mode::Write);
    let port = h.state().agent.pref.port;
    assert_eq!(h.state().agent.status_text(), format!("Listening on 127.0.0.1:{port}"));
    assert!(h.query_by_label(&h.state().agent.status_text()).is_some(), "the status, named by its words");
    assert_eq!(access::load(&Settings::at(&d)).preference, Preference { mode: Mode::Write, port });
    // Remember off: the mode holds for this run, Off is saved for the next start.
    h.run_steps(30);
    h.get_by_label(sa::AGENT_REMEMBER).click();
    h.run_steps(2);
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
    assert!(h.query_by_label(sa::AGENT_PORT_RANGE).is_some());
    // Off again, by its card: saved.
    h.run_steps(30);
    h.get_by_label(&card(OFF.0, OFF.1)).click();
    h.run_steps(2);
    assert_eq!(access::load(&Settings::at(&d)).preference.mode, Mode::Off);
    assert_eq!(h.state().agent.status_text(), "Off: nothing listens");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn control_flag_shows_this_run_only_and_disables_the_cards() {
    let d = dir("flag");
    let mut h = app_with(&d);
    let port = crate::common::free_port();
    h.state_mut().agent.control_flag(port);
    h.run_steps(3);
    assert_eq!(h.state().agent.status_text(), format!("On for this run (--control {port})"));
    let off = card(OFF.0, OFF.1);
    assert!(h.get_by_label(&off).accesskit_node().is_disabled(), "the cards are disabled under --control");
    h.state_mut().agent_set_mode(Mode::Off);
    assert_eq!(h.state().agent.pref.mode, Mode::Write, "--control is not changed from the page");
    assert!(!Settings::at(&d).dir().unwrap().join(access::FILE_NAME).exists(), "--control writes nothing");
    let _ = std::fs::remove_dir_all(&d);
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
fn the_popup_pauses_resumes_and_disconnects() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    // The icon is a menu button; the popup opens on click and says the state.
    click_icon(&mut h);
    assert!(ecad_widgets::popover::is_open(&h.ctx, pp::id()), "the popup is open");
    h.get_by_label(pp::PAUSE).click();
    h.run_steps(2);
    assert!(matches!(h.state().agent.state(), AgentState::Paused { .. }));
    assert_eq!(a.exec_refused(&mut h, "wire", wire(5.0)), agent::PAUSED);
    assert!(a.ok(&mut h, "ecad_project", json!({}))["head"].is_number(), "reads continue");
    // Past egui's double-click window (simulated time), so the second click is a click.
    h.run_steps(60);
    if !ecad_widgets::popover::is_open(&h.ctx, pp::id()) {
        click_icon(&mut h);
    }
    h.get_by_label(pp::RESUME).click();
    h.run_steps(2);
    assert!(!h.state().agent.paused, "resumed");
    a.exec(&mut h, "wire", wire(5.0));
    h.run_steps(60);
    if !ecad_widgets::popover::is_open(&h.ctx, pp::id()) {
        click_icon(&mut h);
    }
    h.get_by_label(pp::DISCONNECT).click();
    h.run_steps(2);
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
    h.get_by_label("Undo session (2)").click();
    h.run_steps(3);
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
    assert!(h.query_by_label(us::CONFIRM).is_some());
    h.get_by_label(us::CANCEL).click();
    h.run_steps(2);
    assert!(h.state().agent.undo_confirm.is_none());
    assert_eq!(conductors(&mut h), base + 3);
    // Only the agent's steps after my last one.
    h.state_mut().agent_run_session(SessionDo::Undo, None);
    h.run_steps(2);
    h.get_by_label(us::AFTER).click();
    h.run_steps(2);
    assert_eq!(conductors(&mut h), base + 2);
    // Then all of it.
    h.state_mut().agent_run_session(SessionDo::Undo, None);
    h.run_steps(2);
    h.get_by_label(us::ALL).click();
    h.run_steps(2);
    assert_eq!(conductors(&mut h), base);
}

/// The cards are a radio group: the arrow keys move to the next card and choose it.
#[test]
fn the_cards_arrow_keys_choose() {
    use eframe::egui::Key;
    let d = dir("arrows");
    let mut h = app_with(&d);
    h.state_mut().agent.port_text = crate::common::free_port().to_string();
    h.state_mut().agent_run_port();
    h.run_steps(30);
    h.get_by_label(&card(OFF.0, OFF.1)).focus();
    h.run_steps(2);
    h.key_press(Key::ArrowRight);
    h.run_steps(3);
    assert_eq!(h.state().agent.pref.mode, Mode::Read, "Right chose Read only");
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    assert_eq!(h.state().agent.pref.mode, Mode::Write, "Down chose Read and change");
    assert_eq!(format!("{:?}", h.get_by_label(&card(WRITE.0, WRITE.1)).accesskit_node().toggled()), "Some(True)");
    h.key_press(Key::ArrowLeft);
    h.run_steps(3);
    assert_eq!(h.state().agent.pref.mode, Mode::Read, "Left went back");
    assert_eq!(access::load(&Settings::at(&d)).preference.mode, Mode::Read, "saved as clicking saves");
    let _ = std::fs::remove_dir_all(&d);
}
