//! Headless in the app: the Agent panel (its sections, the Changes list, Undo to here, the
//! keyboard, `ui.agentpanel`), the top-bar icon with no banner slot, History's author chips and
//! session groups with Undo session, and the agent's change outlined on the page, following the
//! change selected in the panel.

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
    assert!(present(&h, ap::NOW_LINE));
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
