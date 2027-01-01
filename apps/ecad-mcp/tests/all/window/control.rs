//! Who has control of the project in the window: while an agent has it the person looks on and nothing they do changes the
//! project; **Take back control** gives it to them at once and the agent is told to stop.

use ecad_app::agent::{AgentState, control_bar, controls as ac};
use ecad_app::shell::Workspace;
use ecad_engine::agent::control::{QUIET, TAKEN_BACK};
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::window::bridge::{H, conductors, live_app, log_len, server, wire};

/// What the title bar says about control; `None` when it says nothing.
fn bar(h: &H) -> Option<String> {
    control_bar::words(&h.state().agent)
}

/// Take control back, or let the agent go on, with the key.
fn key(h: &mut H) {
    h.key_press(Key::F6);
    h.run_steps(2);
}

/// The names of the wire commands' refusal, as the person reads it.
const PRESS: &str = "Press Take back control at the top to change it yourself.";

#[test]
fn while_an_agent_has_control_nothing_the_person_does_changes_the_project() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    let before = log_len(&mut h);
    // A command with its values, a tool that asks, an undo, a new page and a branch: refused in one sentence.
    for line in [format!("wire {}", wire(5.0)), "wire".into(), "line".into(), "u".into(), "newpage {}".into(), "branch {\"name\": \"B\"}".into()] {
        let said = h.state_mut().submit_command(&line).unwrap_or_else(|| panic!("{line} is refused"));
        assert!(said.contains("tester is changing this project.") && said.contains(PRESS), "{line}: {said}");
        assert!(h.state().cad.session.running.is_none(), "{line} did not begin");
        h.run_steps(1);
        assert_eq!(bar(&h).as_deref(), Some("Nothing changed: tester has control"), "said beside the button: {line}");
    }
    assert!(ecad_widgets::table::locked(&h.ctx).is_some_and(|w| w.contains(PRESS)), "no cell is edited either");
    assert_eq!((log_len(&mut h), conductors(&mut h)), (before, 1));
    // They look: pages, lists, picking, zoom and reads go on.
    let page = h.state().panel.active.unwrap().hex();
    for line in [format!("openpage {{\"page\": \"{page}\"}}"), "selectall".into(), "zoom {\"mode\": \"extents\"}".into(), "devices {}".into()] {
        assert_eq!(h.state_mut().submit_command(&line), None, "{line}");
        h.run_steps(1);
    }
    h.state_mut().set_workspace(Workspace::Devices);
    h.run_steps(2);
    // The agent goes on unhindered.
    a.exec(&mut h, "wire", wire(5.0));
}

#[test]
fn control_taken_back_is_the_persons_at_once_and_the_agent_is_told_to_stop() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    let title = h.state().shell.slots.as_ref().unwrap().main;
    assert_eq!(bar(&h), None);
    a.exec(&mut h, "wire", wire(0.0));
    let said = bar(&h).unwrap();
    assert!(said.starts_with("tester is changing this project · "), "{said}");
    key(&mut h);
    assert_eq!(bar(&h).as_deref(), Some("You have control · tester waits"));
    assert!(matches!(h.state().agent.state(), AgentState::TakenBack { .. }));
    // The person starts a wire: the agent is still answered at once, with a kind it can act on.
    assert_eq!(h.state_mut().submit_command("wire"), None);
    h.run_steps(1);
    assert!(h.state().cad.session.running.is_some());
    h.state_mut().agent.hold = std::time::Duration::from_secs(3600);
    let r = a.tool(&mut h, "execute", json!({"command": "wire", "params": wire(5.0)}));
    assert_eq!((&r["isError"], &r["structuredContent"]["kind"]), (&json!(true), &json!("read_only")), "{r}");
    assert_eq!(r["structuredContent"]["error"], json!(TAKEN_BACK));
    assert_eq!(a.ok(&mut h, "ecad_connection", json!({}))["control"], json!("taken_back"));
    let project = a.ok(&mut h, "ecad_project", json!({}));
    assert_eq!((&project["writes"], &project["control"]), (&json!(false), &json!("taken_back")), "reads go on");
    h.key_press(Key::Escape);
    h.run_steps(3);
    // Let it go on: it has control again, and the person looks on.
    key(&mut h);
    assert_eq!(a.ok(&mut h, "ecad_connection", json!({}))["control"], json!("you"));
    a.exec(&mut h, "wire", wire(5.0));
    assert!(h.state_mut().submit_command(&format!("wire {}", wire(9.0))).is_some());
    assert_eq!(conductors(&mut h), 2);
    assert_eq!(h.state().shell.slots.as_ref().unwrap().main, title, "the bar moves nothing");
}

#[test]
fn the_buttons_in_the_title_bar_take_control_and_give_it_again() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.run_steps(30);
    h.get_by_label(ac::TAKE_BACK).click();
    h.run_steps(3);
    assert!(h.state().agent.control.taken_back());
    h.run_steps(30);
    h.get_by_label(ac::GO_ON).click();
    h.run_steps(3);
    assert_eq!(h.state().agent.control.holder().map(|a| a.name).as_deref(), Some("tester"));
    assert!(h.query_by_label(ac::GO_ON).is_none());
}

#[test]
fn an_agent_that_is_done_or_gone_leaves_control_with_the_person() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    assert_eq!(a.ok(&mut h, "hand_back", json!({})), json!({"control": "person"}));
    h.run_steps(1);
    assert_eq!(bar(&h), None);
    assert_eq!(h.state_mut().submit_command(&format!("wire {}", wire(5.0))), None);
    a.exec(&mut h, "wire", wire(10.0));
    a.bye(&mut h);
    h.run_steps(1);
    assert_eq!((bar(&h), h.state_mut().submit_command(&format!("wire {}", wire(15.0)))), (None, None));
    // What the person took back ends with the last agent, not by itself.
    let mut b = server(port, true, "tester");
    b.exec(&mut h, "wire", wire(20.0));
    key(&mut h);
    b.bye(&mut h);
    h.run_steps(1);
    assert_eq!(bar(&h), None);
}

/// What the person took back stays theirs when the agent's link died without a word; they can still give it up.
#[test]
fn control_taken_back_does_not_run_out() {
    let (mut h, port) = live_app();
    let clock = ecad_app::agent::Clock::simulated();
    h.state_mut().agent.use_clock(clock.clone());
    h.run_steps(1);
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    key(&mut h);
    clock.advance(QUIET * 60);
    h.run_steps(2);
    assert_eq!(h.state().agent.state(), AgentState::Available, "the session went idle");
    assert_eq!(bar(&h).as_deref(), Some("You have control"));
    assert_eq!(a.exec_refused(&mut h, "wire", wire(5.0)), TAKEN_BACK);
    key(&mut h);
    a.exec(&mut h, "wire", wire(5.0));
}

/// Another project is open: the agent had control of the one before.
#[test]
fn control_of_one_project_is_not_control_of_the_next() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.state_mut().close_project();
    if h.state().pending_close().is_some() {
        h.state_mut().answer(ecad_app::shell::app::Answer::Close);
    }
    h.state_mut().new_project().unwrap();
    h.run_steps(3);
    assert_eq!(bar(&h), None);
    assert_eq!(h.state_mut().submit_command(&format!("wire {}", wire(5.0))), None);
    a.exec(&mut h, "wire", wire(10.0));
    assert!(h.state_mut().submit_command("u").is_some(), "and the new project asks the same control");
}

/// Open a potential's description for typing, as a double-click does.
fn edit_a_cell(h: &mut H) {
    h.state_mut().open_potentials();
    h.run_steps(6);
    let p = &mut h.state_mut().settings.potentials;
    assert!(p.table.start_edit(&p.source, 0, ecad_app::settings::potentials::DESCRIPTION));
    h.run_steps(3);
}

/// A cell the person is typing in is theirs to finish: the agent's write waits, then is refused as for any other thing they
/// are in the middle of.
#[test]
fn a_cell_being_typed_holds_the_agents_write() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.ok(&mut h, "ecad_project", Value::Null);
    let ctx = h.ctx.clone();
    assert!(!ecad_widgets::table::cell_being_edited(&ctx));
    edit_a_cell(&mut h);
    assert!(ecad_widgets::table::cell_being_edited(&ctx));
    let said = a.exec_refused(&mut h, "wire", wire(0.0));
    assert!(said.contains("the designer is editing a cell; nothing was changed. Try again when they finish."), "{said}");
    h.key_press(Key::Escape);
    h.run_steps(3);
    a.exec(&mut h, "wire", wire(0.0));
}

/// Pictures of the bar in both states, and of a refused edit (`ECAD_TESTER_SHOTS`).
#[test]
fn pictures_of_the_control_bar() {
    let Some(out) = crate::window::common::shots() else { return };
    let deltas: crate::window::common::Deltas = std::sync::Arc::default();
    ecad_engine::install();
    let mut t = ecad_app::shell::app::App::new(None).unwrap();
    let port = crate::common::free_port();
    t.agent.control_flag(port);
    t.shell.window_buttons = true;
    let mut h = crate::window::common::harness(crate::window::common::Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())).app(t));
    let mut a = server(port, true, "claude-code");
    for y in [150.0, 160.0, 170.0] {
        a.exec(&mut h, "wire", wire(y));
    }
    h.run_steps(5);
    let shot = |h: &H, name: &str| drop(crate::window::common::shot(h, &deltas, &out.join(name)));
    shot(&h, "1-agent-has-control.png");
    let _ = h.state_mut().submit_command("wire");
    h.run_steps(2);
    shot(&h, "2-edit-refused.png");
    key(&mut h);
    h.state_mut().set_agent_panel(true);
    h.run_steps(5);
    shot(&h, "3-taken-back-with-panel.png");
    key(&mut h);
    h.set_size(eframe::egui::vec2(1100.0, 760.0));
    h.run_steps(5);
    shot(&h, "4-narrow-window.png");
}

/// A script in the window's project goes by the same rule: its change is refused once control is taken back, and it stops there.
#[test]
fn a_script_stops_when_control_is_taken_back() {
    let (mut h, port) = live_app();
    let (tx, answers) = std::sync::mpsc::channel::<Vec<u8>>();
    let (to, lines) = std::sync::mpsc::channel::<Vec<u8>>();
    let script = std::thread::spawn(move || {
        let opts = ecad_mcp::Options { write: true, agent: Some("script".into()), ..ecad_mcp::Options::default() };
        let mut s = ecad_mcp::EcadMcp::connect(port, false, ecad_mcp::opener(None, false, true, Default::default()), opts).unwrap();
        s.run_script(std::io::BufReader::new(Lines(lines, Vec::new())), Answers(tx), false).unwrap()
    });
    let ask = |h: &mut H, y: f64| {
        to.send(format!("wire {}\n", wire(y)).into_bytes()).unwrap();
        let (mut said, start) = (Vec::new(), std::time::Instant::now());
        while !said.ends_with(b"\n") {
            assert!(start.elapsed() < crate::window::bridge::GUARD);
            h.run_steps(1);
            said.extend(answers.try_iter().flatten());
        }
        serde_json::from_slice::<serde_json::Value>(&said).unwrap()
    };
    assert_eq!(ask(&mut h, 0.0)["ok"], json!(true));
    assert!(bar(&h).unwrap().starts_with("script is changing this project"));
    key(&mut h);
    let refused = ask(&mut h, 5.0);
    assert_eq!((&refused["ok"], &refused["kind"], &refused["error"]), (&json!(false), &json!("read_only"), &json!(TAKEN_BACK)));
    // It says goodbye to the window as it ends.
    while !script.is_finished() {
        h.run_steps(1);
    }
    let done = script.join().unwrap();
    assert_eq!((done.ran, done.refused, done.stopped_at), (1, 1, Some(2)));
    assert_eq!(conductors(&mut h), 1);
}

/// What a script reads: each message sent, until the sender goes.
struct Lines(std::sync::mpsc::Receiver<Vec<u8>>, Vec<u8>);

impl std::io::Read for Lines {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.1.is_empty() {
            self.1 = self.0.recv().unwrap_or_default();
        }
        let n = buf.len().min(self.1.len());
        buf[..n].copy_from_slice(&self.1[..n]);
        self.1.drain(..n);
        Ok(n)
    }
}

/// Where a script writes its answers.
struct Answers(std::sync::mpsc::Sender<Vec<u8>>);

impl std::io::Write for Answers {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.send(buf.to_vec()).map_err(std::io::Error::other)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A page an agent opens is shown in the workspace the person is in, a panel layout page too.
#[test]
fn a_panels_page_an_agent_opens_is_shown_in_draw_where_the_person_is() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "designationadd", json!({"aspect": "location", "tag": "+CP1"}));
    let page = a.exec(&mut h, "newpage", json!({"location": "+CP1"}))["page"].as_str().map(str::to_string);
    let here = |h: &H| (h.state().shell.state.workspace, h.state().shell.no_page, h.state().panel.active.map(|p| p.hex()));
    assert!(page.is_some());
    assert_eq!(here(&h), (Workspace::Draw, false, page.clone()), "added");
    let first = h.state().panel.rows()[0].id.hex();
    a.exec(&mut h, "openpage", json!({"page": first}));
    assert_eq!(here(&h), (Workspace::Draw, false, Some(first)), "a page of Draw's");
    a.exec(&mut h, "openpage", json!({"page": page}));
    h.run_steps(5);
    assert_eq!(here(&h), (Workspace::Draw, false, page), "opened, some frames on");
}
