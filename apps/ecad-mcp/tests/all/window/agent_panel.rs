//! Headless in the app: the Agent panel (its sections, the Changes list, Undo to here, the
//! keyboard, `ui.agentpanel`), the top-bar icon with no banner slot, History's author chips and
//! session groups with Undo session, the agent's change outlined on the page, following the
//! change selected in the panel, and the status staying true: an agent back after idle, another
//! agent still connected, writes following the preference, announcements, and the mark's pulse
//! following the system's reduced motion.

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

/// Whether a control named `name` (its words) or with stable id `name` is shown.
fn present(h: &H, name: &str) -> bool {
    h.query_by_label(name).is_some() || h.query(crate::common::by_id(name)).is_some()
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

/// Click the Changes list's row for `c`, scrolled into view (the panel's Status and cards come
/// first).
fn click_row(h: &mut H, c: &ecad_app::agent::Change) {
    h.run_steps(30);
    let text = ap::change_text(c);
    let row = |h: &H| h.query_all_by_label_contains(&text).find(|n| n.accesskit_node().role() == Role::Row).map(|n| n.scroll_to_me()).is_some();
    assert!(row(h), "no row {text}");
    h.run_steps(3);
    let Some(n) = h.query_all_by_label_contains(&text).find(|n| n.accesskit_node().role() == Role::Row) else { panic!("no row {text}") };
    n.click();
    h.run_steps(3);
}

/// The boxes outlined for the agent now.
fn outlined(h: &H) -> Vec<ecad_canvas::geom::Bounds2> {
    last_write::outlines(&h.ctx).into_iter().filter(|o| o.kind == last_write::Kind::AgentWrite).flat_map(|o| o.boxes).collect()
}

/// No banner: the hello takes no height from the main view; the icon names the state, its words
/// follow the session through Changing, Connected and taken back, and the Agent tab is on the rail.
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
    h.state_mut().agent_run_session(ecad_app::agent::SessionDo::TakeBack, None);
    h.run_steps(2);
    assert!(h.query_by_role_and_label(Role::Button, "tester waits: you have control").is_some());
    h.state_mut().agent_run_session(ecad_app::agent::SessionDo::GoOn, None);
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
    h.state_mut().set_workspace(Workspace::Devices);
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
    assert!(present(&h, ap::DISMISS_REFUSAL), "the last refusal, under Now");
    assert!(ecad_widgets::live::last(&h.ctx).is_some_and(|s| s.contains("SAVEAS")), "announced: {:?}", ecad_widgets::live::last(&h.ctx));
    h.run_steps(30);
    h.get_by_label(ap::DISMISS_REFUSAL).click();
    h.run_steps(2);
    assert!(h.state().agent_view().unwrap().refusal.is_none());
    assert!(h.state().agent_view().unwrap().rows().iter().any(|r| matches!(r, Row::Refused { text, .. } if text.contains("SAVEAS"))), "still a row");
    // Busy: the person takes control back, begins WIRE and lets the agent go on; its write is held and refused, then the
    // person finishes.
    h.state_mut().agent_control_toggle();
    h.state_mut().cad.session.cmdline("wire").unwrap();
    h.state_mut().agent_control_toggle();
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
    let sessions: Vec<_> = h.state().panel.history.sessions().into_iter().cloned().collect();
    assert_eq!(sessions.len(), 1, "{sessions:?}");
    assert_eq!(sessions[0].seqs.len(), 14);
    assert!(
        {
            let prefix = format!("{}: tester \u{b7} 14 changes \u{b7} ", hp::SESSION_GROUP);
            h.query(egui_kittest::kittest::By::new().predicate(move |n| n.author_id().is_some_and(|a| a.starts_with(&prefix)))).is_some()
        },
        "the group's row"
    );
    let you = format!("{}: {}", hp::AUTHOR, hp::YOU);
    let agent = format!("{}: tester", hp::AUTHOR);
    assert!(h.query_all(crate::common::by_id(&you)).count() >= 5, "the person's rows say You");
    assert_eq!(h.query_all(crate::common::by_id(&agent)).count(), 1, "collapsed: the group's chip only");
    assert!(present(&h, hp::UNDO_SESSION), "live: Undo session offered");
    h.get(egui_kittest::kittest::By::new().predicate(|n| n.author_id().is_some_and(|a| a.starts_with(hp::SESSION_GROUP)))).click();
    h.run_steps(2);
    // The list shows a page at a time: every step has its row, over the pages.
    let on_page = |h: &H| {
        let steps: Vec<String> = h.query_all_by_label_contains("Step ").filter_map(|n| n.accesskit_node().label()).collect();
        (h.query_all(crate::common::by_id(&agent)).count(), steps)
    };
    let mut pages = vec![on_page(&h)];
    for page in 2..=5 {
        // The page window has pages too: the panel's are on the left.
        let name = format!("Page {page}");
        let Some(next) = h.query_all_by_label(&name).find(|n| n.rect().left() < 280.0) else { break };
        next.scroll_to_me();
        h.run_steps(3);
        h.query_all_by_label(&name).find(|n| n.rect().left() < 280.0).expect("the same button").click();
        h.run_steps(3);
        pages.push(on_page(&h));
    }
    assert_eq!(pages.iter().map(|(chips, _)| chips).sum::<usize>(), 15, "expanded: 14 rows and the group's chip: {pages:?}");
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
    // Over a table workspace the page is hidden: no outline drawn.
    h.state_mut().set_workspace(Workspace::Devices);
    h.run_steps(2);
    assert!(!present(&h, &format!("{}: tester", last_write::CHIP)));
}

/// Screenshots to look at (written only when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter
/// exists; nothing is asserted about the pictures): the Agent panel opened from the icon with the
/// change outlined, History's session group open, the panel after control was taken back, the finished record, and the
/// panel with access off.
#[test]
fn screenshots_of_the_panel_history_and_outline() {
    let Some(out) = crate::window::common::shots() else { return };
    let deltas: crate::window::common::Deltas = std::sync::Arc::default();
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    let port = crate::common::free_port();
    t.agent.control_flag(port);
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(eframe::egui::vec2(1920.0, 1080.0))
        .renderer(crate::window::common::Collect(deltas.clone()))
        .build_ui_state(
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
    assert!(h.state().agent_panel_open(), "the icon opens the panel");
    let _ = crate::window::common::shot(&h, &deltas, &out.join("agent-panel.png"));
    let head = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
    };
    h.state_mut().open_history_at(head);
    h.run_steps(4);
    h.get(egui_kittest::kittest::By::new().predicate(|n| n.author_id().is_some_and(|a| a.starts_with(hp::SESSION_GROUP)))).click();
    h.run_steps(4);
    let _ = crate::window::common::shot(&h, &deltas, &out.join("agent-history.png"));
    h.state_mut().agent_run_session(ecad_app::agent::SessionDo::TakeBack, None);
    open_panel(&mut h);
    let _ = crate::window::common::shot(&h, &deltas, &out.join("agent-taken-back.png"));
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
    let sessions: Vec<(usize, bool)> = panel.sessions().into_iter().map(|g| (g.seqs.len(), panel.group_is_live(g))).collect();
    assert_eq!(sessions, [(3, true), (2, false)], "{:?}", panel.sessions());
    assert_eq!(h.query_all(crate::common::by_id(hp::UNDO_SESSION)).count(), 1, "Undo session on the live session only");
}

/// Long enough that a bridge session counts as idle (the app's limit is 600 s).
const IDLE: std::time::Duration = std::time::Duration::from_secs(601);

/// A live app on a simulated clock, so idle time passes when the test says.
fn live_app_on_sim_clock() -> (H, u16, ecad_app::agent::Clock) {
    let (mut h, port) = live_app();
    let clock = ecad_app::agent::Clock::simulated();
    h.state_mut().agent.use_clock(clock.clone());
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
    assert!(run(&mut h, serde_json::json!({"do": "take_back"})).contains(ecad_engine::agent::session::NO_AGENT));
    assert!(run(&mut h, serde_json::json!({"do": "undo"})).contains(ecad_engine::agent::session::NO_SESSION));
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.run_steps(1);
    assert!(run(&mut h, serde_json::json!({"do": "dismiss"})).contains(ecad_engine::agent::session::STILL_CONNECTED));
    assert!(run(&mut h, serde_json::json!({"do": "undo", "from": 999_999})).contains("is not a change of this agent session"));
    assert!(!h.state().agent.control.taken_back());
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
    assert!(!h.state().agent.tab_shown(), "the tab no longer stays by itself");
    assert!(h.state().agent_panel_open(), "the open panel stays, showing Off with its switch");
    assert!(present(&h, ap::NO_AGENT_OFF));
    h.state_mut().set_agent_panel(false);
    h.run_steps(2);
    assert!(!h.state().agent_panel_open(), "closed, the tab goes");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The status mark pulses while the agent changes the project, and stands still when the system
/// asks for reduced motion (and once the agent stops changing).
#[test]
fn the_mark_pulses_while_changing_unless_the_system_asks_for_reduced_motion() {
    let (mut h, port, clock) = live_app_on_sim_clock();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.run_steps(1);
    assert!(matches!(h.state().agent.state(), AgentState::Changing { .. }));
    h.state_mut().cad.system_animations = Some(true);
    let phases: Vec<Option<f32>> = [0.0, 0.3, 0.6].iter().map(|t| h.state().agent_mark_pulse(*t)).collect();
    assert!(phases.iter().all(Option::is_some), "it pulses: {phases:?}");
    assert_ne!(phases[0], phases[1], "the phase moves with time");
    h.state_mut().cad.system_animations = Some(false);
    assert_eq!(h.state().agent_mark_pulse(0.3), None, "reduced motion: a steady mark");
    h.state_mut().cad.system_animations = Some(true);
    clock.advance(ecad_app::agent::status::ACTIVE_FOR);
    h.run_steps(1);
    assert_eq!(h.state().agent_mark_pulse(0.3), None, "connected, not changing: steady");
}
