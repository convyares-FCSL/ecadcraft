//! Headless in the app: the Agent panel (its sections, the Changes list, Undo to here, the
//! keyboard, `ui.agentpanel`), the top-bar icon with no banner slot, History's author chips and
//! session groups with Undo session, the agent's change outlined on the page, following the
//! change selected in the panel, and the status staying true: an agent back after idle, another
//! agent still connected, writes following the preference, the popup's focus and announcements.

use ecad_app::agent::last_write;
use ecad_app::agent::panel as ap;
use ecad_app::agent::{AgentState, RefusalKind, Row};
use ecad_app::history::panel as hp;
use ecad_app::shell::Workspace;
use ecad_app::shell::app::App;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::window::bridge::{H, conductors, live_app, person_wire, server, wire};

fn main_height(h: &H) -> f32 {
    h.state().shell.slots.map_or(0.0, |s| s.main.height())
}

fn present(h: &H, name: &str) -> bool {
    h.query_by_label(name).is_some()
}

/// Open the Agent panel as `ui.agentpanel on` does.
fn open_panel(h: &mut H) {
    h.state_mut().agent_panel_command("ui.agentpanel on");
    h.run_steps(3);
    assert!(h.state().agent_panel_open(), "{:?}", h.state().developer.reply);
}

/// Whether the Changes list has the row for `c`.
fn has_row(h: &H, c: &ecad_app::agent::Change) -> bool {
    h.query_all_by_label_contains(&ap::change_text(c)).any(|n| n.accesskit_node().role() == Role::Row)
}

/// Click the Changes list's row for `c`.
fn click_row(h: &mut H, c: &ecad_app::agent::Change) {
    h.run_steps(30);
    let text = ap::change_text(c);
    let Some(n) = h.query_all_by_label_contains(&text).find(|n| n.accesskit_node().role() == Role::Row) else { panic!("no row {text}") };
    n.click();
    h.run_steps(3);
}

/// The boxes outlined for the agent now.
fn outlined(h: &H) -> Vec<ecad_engine::cad::Bounds2> {
    last_write::outlines(&h.ctx).into_iter().filter(|o| o.kind == last_write::Kind::AgentWrite).flat_map(|o| o.boxes).collect()
}

/// No banner: the hello takes no height from the main view; the icon names the state, its words
/// follow the session through Changing, Connected and Paused, and the Agent tab is on the rail.
#[test]
fn the_icon_follows_the_session_and_no_banner_takes_height() {
    let (mut h, port) = live_app();
    let before = main_height(&h);
    assert_eq!(h.state().agent.state(), AgentState::Available);
    assert!(h.query_by_role_and_label(Role::Button, "Agent access available").is_some(), "the icon names the state");
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.run_steps(2);
    assert_eq!(main_height(&h), before, "no banner slot");
    assert!(matches!(h.state().agent.state(), AgentState::Changing { .. }));
    assert!(h.query_by_role_and_label(Role::Button, "tester changing").is_some());
    assert!(!h.state().agent_panel_open(), "the panel never opens by itself");
    assert!(!h.state().developer.open, "the hello does not open the Developer section");
    h.state_mut().agent_run_session(ecad_app::agent::SessionDo::Pause, None);
    h.run_steps(2);
    assert!(h.query_by_role_and_label(Role::Button, "tester paused").is_some());
    h.state_mut().agent_run_session(ecad_app::agent::SessionDo::Resume, None);
    a.bye(&mut h);
    h.run_steps(2);
    assert_eq!(h.state().agent.state(), AgentState::Available, "finished: the record is kept, the icon is available again");
    assert!(h.state().agent.tab_shown());
}

/// Three writes: three rows newest first with their pages; the newest is outlined; selecting an
/// older row moves the outline to it; Undo to here takes back that change and the ones after it,
/// as the person's undos, and the rows say undone.
#[test]
fn the_changes_list_selects_outlines_and_undoes_to_here() {
    let (mut h, port) = live_app();
    let base = conductors(&mut h);
    let mut a = server(port, true, "tester");
    for i in 0..3 {
        a.exec(&mut h, "wire", wire(f64::from(i) * 20.0));
    }
    open_panel(&mut h);
    let v = h.state().agent_view().unwrap().clone();
    let seqs: Vec<u64> = v.changes.iter().map(|c| c.seq).collect();
    assert_eq!(seqs.len(), 3);
    assert!(seqs.windows(2).all(|w| w[0] > w[1]), "newest first: {seqs:?}");
    assert!(v.changes.iter().all(|c| c.page.is_some()), "each row names its page");
    for c in &v.changes {
        assert!(has_row(&h, c), "{}", ap::change_text(c));
    }
    let line = ap::now_line(&h.state().agent.state(), h.state().agent_view().unwrap());
    assert!(present(&h, &line), "the Now line, named by its words: {line}");
    let newest = outlined(&h);
    assert!(!newest.is_empty(), "the newest change is outlined");
    // Select the oldest by its row: the outline follows it.
    click_row(&mut h, &v.changes[2]);
    assert_eq!(h.state().agent_view().unwrap().selected, Some(seqs[2]));
    let oldest = outlined(&h);
    assert!(!oldest.is_empty() && oldest != newest, "the outline follows the selection");
    // Undo to here on the selected row: all three go back.
    h.run_steps(30);
    h.get_by_label(ap::UNDO_TO_HERE).click();
    h.run_steps(3);
    assert_eq!(conductors(&mut h), base);
    let v = h.state().agent_view().unwrap().clone();
    assert!(v.changes.iter().all(|c| c.undone), "{:?}", v.changes);
    assert!(ap::change_text(&v.changes[0]).ends_with(" · undone") && has_row(&h, &v.changes[0]));
    let log = crate::window::bridge::authors(&mut h);
    assert_eq!(log[log.len() - 3..], [ecad_model::Author::User, ecad_model::Author::User, ecad_model::Author::User], "the person's undos");
}

/// Undo to here on a middle change takes back that change and the newer ones only.
#[test]
fn undo_to_here_keeps_the_older_changes() {
    let (mut h, port) = live_app();
    let base = conductors(&mut h);
    let mut a = server(port, true, "tester");
    for i in 0..3 {
        a.exec(&mut h, "wire", wire(f64::from(i) * 20.0));
    }
    let middle = h.state().agent_view().unwrap().changes[1].seq;
    h.state_mut().agent_run_session(ecad_app::agent::SessionDo::Undo, Some(middle));
    h.run_steps(3);
    assert_eq!(conductors(&mut h), base + 1, "the oldest stays");
    let v = h.state().agent_view().unwrap().clone();
    assert_eq!(v.changes.iter().map(|c| c.undone).collect::<Vec<_>>(), [true, true, false]);
}

/// The keyboard on the Changes list: Down and Up move the selection, End goes to the oldest, Enter
/// shows the change (`ui.agentpanel {"show": seq}`).
#[test]
fn the_changes_list_answers_the_keyboard() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    for i in 0..3 {
        a.exec(&mut h, "wire", wire(f64::from(i) * 20.0));
    }
    open_panel(&mut h);
    let seqs: Vec<u64> = h.state().agent_view().unwrap().changes.iter().map(|c| c.seq).collect();
    let first = h.state().agent_view().unwrap().changes[0].clone();
    click_row(&mut h, &first);
    h.key_press(eframe::egui::Key::ArrowDown);
    h.run_steps(3);
    assert_eq!(h.state().agent_view().unwrap().selected, Some(seqs[1]));
    h.key_press(eframe::egui::Key::End);
    h.run_steps(3);
    assert_eq!(h.state().agent_view().unwrap().selected, Some(seqs[2]));
    h.key_press(eframe::egui::Key::ArrowUp);
    h.run_steps(3);
    assert_eq!(h.state().agent_view().unwrap().selected, Some(seqs[1]));
    h.state_mut().set_workspace(Workspace::Lists);
    h.run_steps(2);
    h.state_mut().agent_panel_command(&format!("ui.agentpanel {{\"show\":{}}}", seqs[1]));
    h.run_steps(3);
    assert_eq!(h.state().shell.state.workspace, Workspace::Draw, "shown on its page");
    assert_eq!(h.state().developer.reply, [format!("Showing change #{}.", seqs[1])]);
    h.state_mut().agent_panel_command("ui.agentpanel {\"show\":99999}");
    assert!(h.state().developer.reply[0].contains("is not a change of the agent session shown"), "{:?}", h.state().developer.reply);
    h.state_mut().agent_panel_command("ui.agentpanel off");
    h.run_steps(2);
    assert!(!h.state().agent_panel_open());
}

/// A policy refusal is shown until the next accepted call or ×; it stays a row of the list either
/// way. A busy refusal is worded in the past and leaves when the person finishes.
#[test]
fn a_refusal_stays_until_the_next_accepted_call_or_dismissed() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    open_panel(&mut h);
    a.exec_refused(&mut h, "saveas", json_empty());
    h.run_steps(2);
    let r = h.state().agent_view().unwrap().refusal.clone().unwrap();
    assert_eq!(r.kind, RefusalKind::Other);
    assert!(present(&h, ap::DISMISS_REFUSAL), "the Last refusal section");
    assert!(ecad_widgets::live::last(&h.ctx).is_some_and(|s| s.contains("SAVEAS")), "announced: {:?}", ecad_widgets::live::last(&h.ctx));
    h.run_steps(30);
    h.get_by_label(ap::DISMISS_REFUSAL).click();
    h.run_steps(2);
    assert!(h.state().agent_view().unwrap().refusal.is_none());
    assert!(h.state().agent_view().unwrap().rows().iter().any(|r| matches!(r, Row::Refused { text, .. } if text.contains("SAVEAS"))), "still a row");
    // Busy: the person is in WIRE; the held write is refused, then the person finishes.
    h.state_mut().cad.session.cmdline("wire").unwrap();
    h.run_steps(1);
    a.exec_refused(&mut h, "wire", wire(5.0));
    h.run_steps(2);
    let r = h.state().agent_view().unwrap().refusal.clone().unwrap();
    assert!(matches!(r.kind, RefusalKind::Busy(_)));
    assert!(r.shown().starts_with("Refused while you were in WIRE"), "{}", r.shown());
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    assert!(h.state().agent_view().unwrap().refusal.is_none(), "gone when the person finished");
}

fn json_empty() -> serde_json::Value {
    serde_json::json!({})
}

/// 3 person edits, 14 agent writes, 2 person edits: one group with its count and span, expanding
/// shows 14 rows with the agent's chip, the person's rows say "You", and Undo session is offered on
/// the group only while the session is live.
#[test]
fn history_groups_an_agent_session_and_names_every_author() {
    let (mut h, port) = live_app();
    for i in 0..3 {
        person_wire(&mut h, 100.0 + f64::from(i) * 5.0);
    }
    let mut a = server(port, true, "tester");
    for i in 0..14 {
        a.exec(&mut h, "wire", wire(f64::from(i) * 5.0));
    }
    for i in 0..2 {
        person_wire(&mut h, 200.0 + f64::from(i) * 5.0);
    }
    let head = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
    };
    h.state_mut().open_history_at(head);
    h.run_steps(4);
    let groups = h.state().panel.history.groups().to_vec();
    let sessions: Vec<_> = groups.iter().filter(|g| g.is_session()).collect();
    assert_eq!(sessions.len(), 1, "{groups:?}");
    assert_eq!(sessions[0].seqs.len(), 14);
    assert!(h.query_by_label_contains(&format!("{}: tester \u{b7} 14 changes \u{b7} ", hp::SESSION_GROUP)).is_some(), "the group's row");
    let you = format!("{}: {}", hp::AUTHOR, hp::YOU);
    let agent = format!("{}: tester", hp::AUTHOR);
    assert!(h.query_all_by_label(&you).count() >= 5, "the person's rows say You");
    assert_eq!(h.query_all_by_label(&agent).count(), 1, "collapsed: the group's chip only");
    assert!(present(&h, hp::UNDO_SESSION), "live: Undo session offered");
    h.get_by_label_contains(hp::SESSION_GROUP).click();
    h.run_steps(2);
    assert_eq!(h.query_all_by_label(&agent).count(), 15, "expanded: 14 rows and the group's chip");
    a.bye(&mut h);
    h.run_steps(3);
    assert!(!present(&h, hp::UNDO_SESSION), "the session ended: its steps undo one by one");
}

/// The agent's newest change is outlined with its chip, stays after the person's edit, is not an
/// entity of the page, is gone over Lists; idle frames read nothing for it.
#[test]
fn the_last_write_is_outlined_on_the_page_and_costs_nothing_idle() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.run_steps(3);
    let ctx = h.ctx.clone();
    let outlined = last_write::outlines(&ctx);
    assert!(outlined.iter().any(|o| o.kind == last_write::Kind::AgentWrite && o.chip == "tester" && !o.boxes.is_empty()), "{outlined:?}");
    assert!(present(&h, &format!("{}: tester", last_write::CHIP)));
    // Never an entity: the page's drawing has the wire's entities only.
    let entities = |h: &mut H| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let page = t.panel.active.unwrap();
        p.read(&mut t.cad.session, |p, pages| pages.entities_of(p, page).len()).unwrap()
    };
    let n = entities(&mut h);
    // 300 idle frames: no project read for the outline.
    let reads = last_write::reads(&ctx);
    h.run_steps(300);
    assert_eq!(last_write::reads(&ctx), reads, "idle frames read nothing");
    assert_eq!(entities(&mut h), n);
    // The person's next edit: the outline stays (read again for the changed drawing).
    person_wire(&mut h, 50.0);
    h.run_steps(2);
    assert!(last_write::outlines(&ctx).iter().any(|o| o.kind == last_write::Kind::AgentWrite));
    // Over Lists the page is hidden: no outline drawn.
    h.state_mut().set_workspace(Workspace::Lists);
    h.run_steps(2);
    assert!(!present(&h, &format!("{}: tester", last_write::CHIP)));
}

/// Screenshots to look at (written only when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter
/// exists; nothing is asserted about the pictures): the popup, the Agent panel with the change
/// outlined, History's session group open, the paused panel and the finished record.
#[test]
fn screenshots_of_the_popup_panel_history_and_outline() {
    let Some(out) = crate::window::common::shots() else { return };
    let deltas: crate::window::common::Deltas = std::sync::Arc::default();
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    let port = crate::common::free_port();
    t.agent.control_flag(port);
    let mut h =
        Harness::builder().with_size(eframe::egui::vec2(1920.0, 1080.0)).renderer(crate::window::common::Collect(deltas.clone())).build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            t,
        );
    h.run_steps(3);
    person_wire(&mut h, 40.0);
    let mut a = server(port, true, "claude-code");
    for i in 0..3 {
        a.exec(&mut h, "wire", wire(f64::from(i) * 10.0));
    }
    h.state_mut().zoom_to_drawing();
    h.run_steps(5);
    let words = h.state().agent.state().words();
    h.get_by_role_and_label(Role::Button, &words).click();
    h.run_steps(4);
    let _ = crate::window::common::shot(&h, &deltas, &out.join("agent-popup.png"));
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(2);
    assert!(!ecad_widgets::popover::is_open(&h.ctx, ecad_app::agent::popup::id()), "Esc closes the popup");
    open_panel(&mut h);
    h.run_steps(2);
    let _ = crate::window::common::shot(&h, &deltas, &out.join("agent-panel.png"));
    let head = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
    };
    h.state_mut().open_history_at(head);
    h.run_steps(4);
    h.get_by_label_contains(hp::SESSION_GROUP).click();
    h.run_steps(4);
    let _ = crate::window::common::shot(&h, &deltas, &out.join("agent-history.png"));
    h.state_mut().agent_run_session(ecad_app::agent::SessionDo::Pause, None);
    open_panel(&mut h);
    let _ = crate::window::common::shot(&h, &deltas, &out.join("agent-paused.png"));
    a.bye(&mut h);
    h.run_steps(3);
    let _ = crate::window::common::shot(&h, &deltas, &out.join("agent-finished.png"));
}

/// Two bridge sessions under one name, back to back, are two groups; Undo session is offered on the
/// live one only.
#[test]
fn back_to_back_sessions_of_one_agent_are_two_groups() {
    let (mut h, port) = live_app();
    let mut first = server(port, true, "tester");
    first.exec(&mut h, "wire", wire(0.0));
    first.exec(&mut h, "wire", wire(5.0));
    first.bye(&mut h);
    h.run_steps(2);
    let mut second = server(port, true, "tester");
    for i in 0..3 {
        second.exec(&mut h, "wire", wire(20.0 + f64::from(i) * 5.0));
    }
    let head = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
    };
    h.state_mut().open_history_at(head);
    h.run_steps(4);
    let panel = &h.state().panel.history;
    let sessions: Vec<(usize, bool)> = panel.groups().iter().filter(|g| g.is_session()).map(|g| (g.seqs.len(), panel.group_is_live(g))).collect();
    assert_eq!(sessions, [(3, true), (2, false)], "{:?}", panel.groups());
    assert_eq!(h.query_all_by_label(hp::UNDO_SESSION).count(), 1, "Undo session on the live session only");
}

/// Long enough that a bridge session counts as idle (the app's limit is 600 s).
const IDLE: std::time::Duration = std::time::Duration::from_secs(601);

/// A live app on a simulated clock, so idle time passes when the test says.
fn live_app_on_sim_clock() -> (H, u16, ecad_app::agent::Clock) {
    let (mut h, port) = live_app();
    let clock = ecad_app::agent::Clock::simulated();
    h.state_mut().agent.clock = clock.clone();
    (h, port, clock)
}

/// The same app with its own settings folder and `--control` lifted, so the mode can be changed as
/// the person does it on the settings page.
fn with_own_settings(h: &mut H, what: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ecad-agent-panel-{what}-{}", ecad_engine::session_seed()));
    h.state_mut().agent.use_settings(ecad_engine::cables::views::Settings::at(&dir));
    h.state_mut().agent.this_run = false;
    dir
}

/// An agent that comes back after the idle limit is shown connected again before its write is
/// recorded: the state never reads Available while it writes, and Dismiss is refused.
#[test]
fn an_agent_back_after_idle_shows_connected_while_it_writes() {
    let (mut h, port, clock) = live_app_on_sim_clock();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    clock.advance(IDLE);
    h.run_steps(2);
    assert_eq!(h.state().agent.state(), AgentState::Available, "idle: the session finished");
    assert!(h.state().agent_view().is_some_and(|v| !v.live()), "its record is kept");
    // It writes again: the window asks it to say hello again first.
    a.exec(&mut h, "wire", wire(5.0));
    let state = h.state().agent.state();
    assert!(state.connected(), "connected again while it writes, not {state:?}");
    let v = h.state().agent_view().unwrap().clone();
    assert!(v.live(), "the record is live again");
    assert_eq!(v.changes.len(), 2, "both changes are the one session's: {:?}", v.changes);
    assert!(h.state_mut().cad.run("agentsession", serde_json::json!({"do": "dismiss"})).is_err(), "no Dismiss while it writes");
}

/// When the session shown ends while another agent is still connected, the panel shows that one:
/// the state never reads Available while an agent is connected.
#[test]
fn the_state_shows_another_agent_still_connected() {
    let (mut h, port) = live_app();
    let mut writer = server(port, true, "writer");
    writer.exec(&mut h, "wire", wire(0.0));
    let mut reader = server(port, false, "reader");
    reader.ok(&mut h, "ecad_project", serde_json::json!({}));
    assert_eq!(h.state().agent_view().unwrap().agent, "writer", "the writer is shown");
    assert_eq!(h.state().agent_view().unwrap().others, 1);
    writer.bye(&mut h);
    h.run_steps(2);
    assert_eq!(h.state().agent.state().words(), "reader connected, reading only");
    assert_eq!(h.state().agent_view().unwrap().others, 0);
}

/// Writes follow the preference while connected: Read only says reading only at once, and Read and
/// change again says it may write.
#[test]
fn reading_only_follows_the_preference_while_connected() {
    let (mut h, port) = live_app();
    let dir = with_own_settings(&mut h, "writes");
    let mut a = server(port, true, "tester");
    a.ok(&mut h, "ecad_project", serde_json::json!({}));
    assert_eq!(h.state().agent.state().words(), "tester connected, waiting");
    h.state_mut().agent_run_access(ecad_engine::agent::access::Mode::Read);
    h.run_steps(2);
    assert_eq!(h.state().agent.state().words(), "tester connected, reading only");
    assert_eq!(h.state().agent_view().unwrap().writes_off.as_deref(), Some(ecad_app::agent::READ_ONLY));
    h.state_mut().agent_run_access(ecad_engine::agent::access::Mode::Write);
    h.run_steps(2);
    assert_eq!(h.state().agent.state().words(), "tester connected, waiting");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A reader that goes idle leaves the Also reading count.
#[test]
fn also_reading_drops_a_reader_that_went_idle() {
    let (mut h, port, clock) = live_app_on_sim_clock();
    let mut writer = server(port, true, "writer");
    writer.exec(&mut h, "wire", wire(0.0));
    let mut reader = server(port, false, "reader");
    reader.ok(&mut h, "ecad_project", serde_json::json!({}));
    assert_eq!(h.state().agent_view().unwrap().others, 1);
    clock.advance(IDLE / 2);
    writer.ok(&mut h, "ecad_project", serde_json::json!({}));
    clock.advance(IDLE / 2 + std::time::Duration::from_secs(1));
    h.run_steps(2);
    assert!(h.state().agent_view().unwrap().live(), "the writer called within the limit");
    assert_eq!(h.state().agent_view().unwrap().others, 0, "the reader went idle");
}

/// `agentsession` refuses in words what the window would refuse, and changes nothing.
#[test]
fn agentsession_refuses_what_the_window_would_refuse() {
    let (mut h, port) = live_app();
    let run = |h: &mut H, p: serde_json::Value| h.state_mut().cad.run("agentsession", p).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(run(&mut h, serde_json::json!({"do": "pause"})).contains(ecad_engine::agent::session::NO_AGENT));
    assert!(run(&mut h, serde_json::json!({"do": "undo"})).contains(ecad_engine::agent::session::NO_SESSION));
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.run_steps(1);
    assert!(run(&mut h, serde_json::json!({"do": "dismiss"})).contains(ecad_engine::agent::session::STILL_CONNECTED));
    assert!(run(&mut h, serde_json::json!({"do": "undo", "from": 999_999})).contains("is not a change of this agent session"));
    assert!(!h.state().agent.paused);
}

/// While Changing, a run of writes is announced once, not once per write.
#[test]
fn a_run_of_writes_is_announced_once() {
    let (mut h, port, _clock) = live_app_on_sim_clock();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.run_steps(2);
    let first = ecad_widgets::live::last(&h.ctx);
    assert!(first.as_deref().is_some_and(|s| s.starts_with("Changing")), "{first:?}");
    a.exec(&mut h, "wire", wire(5.0));
    a.exec(&mut h, "wire", wire(10.0));
    h.run_steps(2);
    assert!(matches!(h.state().agent.state(), AgentState::Changing { .. }));
    assert_eq!(ecad_widgets::live::last(&h.ctx), first, "no announcement per write");
}

/// `ecad.bye` takes the outline off; Dismiss clears the record, and with access Off the Agent tab
/// goes.
#[test]
fn bye_clears_the_outline_and_dismiss_takes_the_tab_off_with_access_off() {
    let (mut h, port) = live_app();
    let dir = with_own_settings(&mut h, "dismiss");
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.run_steps(2);
    assert!(!outlined(&h).is_empty());
    a.bye(&mut h);
    h.run_steps(2);
    assert!(outlined(&h).is_empty(), "the outline goes when the session ends");
    open_panel(&mut h);
    h.state_mut().agent_run_access(ecad_engine::agent::access::Mode::Off);
    h.run_steps(2);
    assert!(h.state().agent.tab_shown(), "the finished record keeps the tab");
    h.state_mut().agent_run_session(ecad_app::agent::SessionDo::Dismiss, None);
    h.run_steps(2);
    assert!(h.state().agent_view().is_none());
    assert!(!h.state().agent.tab_shown() && !h.state().agent_panel_open(), "the tab and the panel go");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The popup: its first control has focus, Tab and Shift+Tab stay among its controls, Esc closes
/// it and focus goes back to the icon.
#[test]
fn the_popup_keeps_focus_inside_and_esc_returns_it_to_the_icon() {
    use ecad_app::agent::popup as pp;
    use eframe::egui::{Key, Modifiers};
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.ok(&mut h, "ecad_project", serde_json::json!({}));
    let words = h.state().agent.state().words();
    h.run_steps(30);
    h.get_by_role_and_label(Role::Button, &words).click();
    h.run_steps(3);
    assert!(ecad_widgets::popover::is_open(&h.ctx, pp::id()));
    assert!(h.get_by_label(pp::PAUSE).is_focused(), "the first control has focus");
    let inside = [pp::PAUSE, pp::DISCONNECT, pp::OPEN_PANEL, pp::SETTINGS];
    let focused = |h: &H| inside.iter().copied().find(|l| h.query_by_label(l).is_some_and(|n| n.is_focused()));
    let mut seen = Vec::new();
    for _ in 0..inside.len() {
        h.key_press(Key::Tab);
        h.run_steps(2);
        let f = focused(&h);
        assert!(f.is_some(), "Tab stays in the popup ({seen:?})");
        seen.extend(f);
    }
    assert_eq!(seen.last().copied(), Some(pp::PAUSE), "Tab wraps round: {seen:?}");
    h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    h.run_steps(2);
    assert_eq!(focused(&h), Some(pp::SETTINGS), "Shift+Tab wraps to the last control");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!ecad_widgets::popover::is_open(&h.ctx, pp::id()), "Esc closes it");
    assert!(h.get_by_role_and_label(Role::Button, &words).is_focused(), "focus is back on the icon");
}

/// While the person has the Recover unsaved work? dialog open, an agent's write, `recoverjournal`
/// included, waits as for any dialog and is then refused unrun: the dialog is the person's to answer.
#[test]
fn the_recovery_dialog_holds_an_agents_write_and_its_recover() {
    use crate::mcp_contracts::{Client, TempDir};
    let d = TempDir::new("agent-recovery");
    let path = d.file("r.ecad");
    {
        let mut c = Client::new(ecad_mcp::EcadMcp::create(&path, ecad_mcp::Options { write: true, agent: None }).unwrap());
        c.ok("save", serde_json::json!({}));
        c.exec("wire", serde_json::json!({"points": [[0, 0], [60, 0]]}));
    }
    let (mut h, port) = live_app();
    h.state_mut().close_project();
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(2);
    assert!(h.state().recovery().is_some(), "the dialog asks");
    let mut a = server(port, true, "tester");
    for command in ["wire", "recoverjournal"] {
        let params = if command == "wire" { wire(5.0) } else { serde_json::json!({}) };
        let why = a.exec_refused(&mut h, command, params);
        assert!(why.contains("Recover unsaved work"), "{command}: {why}");
    }
    assert!(h.state().recovery().is_some(), "the offer is still the person's");
}
