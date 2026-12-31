//! In the app at 1920 × 1080: the wheel on the page, the
//! intent line in place of the command line, every key, the tool groups and
//! Ctrl+Space over pages, tags, symbols and actions.

use ecad_app::shell::app::App;
use ecad_app::shell::{Workspace, intent};
use ecad_canvas::geom::Vec2;
use ecad_electrical::devices::kinds::ObjectKind;
use ecad_model::{DeviceId, PageId, WireId};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::common::{ById, keys, nothing_focused, pointer_button as pointer, running};
use crate::pages::project_panel::{doc, head, new_app};

type H = Harness<'static, App>;

/// The wheel's slot labelled `label` (a wheel shares labels with the ribbon's buttons:
/// the slot is the one inside the wheel's ring).
fn wheel_slot<'a>(h: &'a H, label: &'a str) -> egui_kittest::Node<'a> {
    let c = h.state().shell.tools.wheel.as_ref().map(|w| w.widget.center).expect("a wheel is open");
    let r = ecad_widgets::tokens::wheel::OUTER_RADIUS;
    h.get_all_by_label(label).find(|n| (n.rect().center() - c).length() <= r).expect("the slot")
}

fn shell() -> H {
    shell_with(None)
}

fn shell_with(deltas: Option<crate::canvas::mouse::Deltas>) -> H {
    let mut b =
        Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).with_size(vec2(1920.0, 1080.0)).with_step_dt(1.0 / 60.0);
    if let Some(d) = deltas {
        b = b.renderer(crate::canvas::mouse::Collect(d));
    }
    let mut h = b.build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        new_app(),
    );
    h.run_steps(5);
    h
}

fn cancel(h: &mut H) {
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
}

fn to_screen(h: &H, p: Vec2) -> Pos2 {
    h.state().cad.canvas.xf.expect("the page is drawn").to_screen(p)
}

struct F {
    h: H,
    k1: DeviceId,
    wire: WireId,
    /// On `-K01`'s A2 lead, away from the wire; on its A1 (the wire's start).
    coil_at: Vec2,
    a1: Vec2,
    page2: PageId,
}

/// `-K01`'s coil on page 1 with a wire from A1 to a terminal, page 2 "Field"; the page fitted at
/// 1920 × 1080.
fn fixture() -> F {
    fixture_with(None)
}

fn fixture_with(deltas: Option<crate::canvas::mouse::Deltas>) -> F {
    let mut h = shell_with(deltas);
    let t = h.state_mut();
    t.cad.session.viewport_px = (1280.0, 800.0);
    let k1 = t.cad.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap()["device"].as_str().unwrap().to_string();
    let k1 = DeviceId(u128::from_str_radix(&k1, 16).unwrap());
    let d = doc(&mut h);
    let page1 = d.page_order()[0];
    let pos = |label: &str| {
        let (t, _) = d.connection_points_of(k1).find(|(_, x)| x.label.as_deref() == Some(label)).unwrap();
        let p = ecad_model::connectivity::derive::connection_point_positions(&d, page1).into_iter().find(|(x, _, _)| *x == t).unwrap().2;
        Vec2::new(p.x, p.y)
    };
    let (a1, a2) = (pos("A1"), pos("A2"));
    // A wire runs between two connection points: a terminal at its far end.
    h.state_mut().cad.run("place", json!({"symbol": "terminal_block", "at": [a1.x + 60.0, a1.y]})).unwrap();
    let w = h.state_mut().cad.run("wire", json!({"points": [[a1.x, a1.y], [a1.x + 60.0, a1.y]]})).unwrap();
    let wire = WireId(u128::from_str_radix(w["wire"].as_str().unwrap(), 16).unwrap());
    let p2 = h.state_mut().cad.run("newpage", json!({"title": "Field"})).unwrap();
    let page2 = PageId(u128::from_str_radix(p2["page"].as_str().unwrap(), 16).unwrap());
    h.state_mut().show_page(page1).unwrap();
    h.run_steps(3);
    h.state_mut().zoom_to_drawing();
    h.run_steps(3);
    // A point on the A2 lead, toward the coil's body.
    let toward = Vec2::new(100.0, 100.0);
    let coil_at = Vec2::new(a2.x + (toward.x - a2.x) * 0.15, a2.y + (toward.y - a2.y) * 0.15);
    F { h, k1, wire, coil_at, a1, page2 }
}

fn exists(h: &mut H, k1: DeviceId) -> bool {
    doc(h).devices().contains_key(&k1)
}

#[test]
fn right_click_on_the_coil_opens_its_wheel_and_both_gestures_delete_it_in_one_transaction() {
    let F { mut h, k1, coil_at, .. } = fixture();
    let at = to_screen(&h, coil_at);
    // Click, click: right press and release in the centre, then a click on Delete device.
    pointer(&mut h, at, PointerButton::Secondary, true);
    let t = h.state().wheel_target().cloned().expect("the wheel opened");
    assert_eq!((t.kind, t.name.as_str()), (ObjectKind::Device, "-K01"));
    h.get_by_label("-K01");
    pointer(&mut h, at, PointerButton::Secondary, false);
    assert!(h.state().wheel_target().is_some(), "released in the centre: still open");
    let before = head(&mut h);
    wheel_slot(&h, "Delete device").click();
    h.run_steps(3);
    assert!(h.state().wheel_target().is_none() && !exists(&mut h, k1));
    assert_eq!(head(&mut h), before + 1, "one transaction");
    // Ctrl+Z brings it back; press, move, release over the same slot deletes it again.
    keys(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(exists(&mut h, k1), "Ctrl+Z undid it");
    pointer(&mut h, at, PointerButton::Secondary, true);
    let slot = ecad_widgets::wheel::slot_center(h.state().shell.tools.wheel.as_ref().unwrap().widget.center, 5);
    pointer(&mut h, slot, PointerButton::Secondary, false);
    assert!(!exists(&mut h, k1), "press-move-release ran the same slot");
    // Ctrl+Y: redo after an undo.
    keys(&mut h, Modifiers::COMMAND, Key::Z);
    keys(&mut h, Modifiers::COMMAND, Key::Y);
    assert!(!exists(&mut h, k1), "Ctrl+Y redid the delete");
}

#[test]
fn a_greyed_slot_says_why_releasing_outside_cancels_and_no_wheel_over_hosted_views() {
    let F { mut h, coil_at, .. } = fixture();
    let at = to_screen(&h, coil_at);
    pointer(&mut h, at, PointerButton::Secondary, true);
    pointer(&mut h, at, PointerButton::Secondary, false);
    // -K01 has no symbol on another page: Go to contacts is greyed and says so.
    wheel_slot(&h, "Go to contacts").hover();
    h.run_steps(2);
    assert!(h.query_by_label("-K01 has no symbol on another page.").is_some());
    wheel_slot(&h, "Go to contacts").click();
    h.run_steps(2);
    assert!(h.state().wheel_target().is_some(), "a greyed slot runs nothing");
    // A click far outside cancels.
    pointer(&mut h, at + vec2(500.0, 0.0), PointerButton::Primary, true);
    pointer(&mut h, at + vec2(500.0, 0.0), PointerButton::Primary, false);
    assert!(h.state().wheel_target().is_none());
    // Releasing outside after a press cancels too.
    pointer(&mut h, at, PointerButton::Secondary, true);
    pointer(&mut h, at + vec2(400.0, 0.0), PointerButton::Secondary, false);
    assert!(h.state().wheel_target().is_none());
    // Lists, Library and Publish hide the page: it does not answer.
    for w in [Workspace::Devices, Workspace::Library, Workspace::Release] {
        h.state_mut().set_workspace(w);
        h.run_steps(4);
        pointer(&mut h, at, PointerButton::Secondary, true);
        pointer(&mut h, at, PointerButton::Secondary, false);
        assert!(h.state().wheel_target().is_none(), "{w:?}");
    }
}

#[test]
fn while_wire_runs_right_click_finishes_the_segment_and_the_intent_line_replaces_the_command_line() {
    let F { mut h, a1, .. } = fixture();
    let main = h.state().shell.slots.unwrap().main.center();
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    assert_eq!(h.state().intent_text(), "", "UI rev 3: nothing over the sheet at rest");
    keys(&mut h, Modifiers::NONE, Key::W);
    assert_eq!(running(&h).as_deref(), Some("wire"));
    assert!(h.state().intent_text().starts_with("WIRE:"), "{}", h.state().intent_text());
    // Hovering A1 of -K01 says what the click will join.
    let a1s = to_screen(&h, a1);
    h.event(Event::PointerMoved(a1s));
    h.run_steps(2);
    assert!(h.state().intent_text().contains("joins A1 of -K01"), "{}", h.state().intent_text());
    let reads = h.state().shell.tools.intent.reads;
    h.run_steps(5);
    assert_eq!(h.state().shell.tools.intent.reads, reads, "no reads while nothing moves");
    // First point, then a typed @10,0 shows in the line and Enter applies it.
    let page = h.state().shell.page_rect.unwrap();
    let start = crate::common::off_cards(&h, page.left_top() + vec2(200.0, 200.0));
    pointer(&mut h, start, PointerButton::Primary, true);
    pointer(&mut h, start, PointerButton::Primary, false);
    h.event(Event::Text("@10,0".into()));
    h.run_steps(2);
    assert!(h.state().intent_text().contains("› @10,0"), "{}", h.state().intent_text());
    let before = head(&mut h);
    keys(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.state().cad.cmd.buffer.is_empty());
    // Right-click while Wire runs is Enter: the wire is written, and no wheel opens.
    assert_eq!(running(&h).as_deref(), Some("wire"), "the typed point kept Wire running");
    let rc = start + vec2(40.0, 0.0);
    pointer(&mut h, rc, PointerButton::Secondary, true);
    pointer(&mut h, rc, PointerButton::Secondary, false);
    assert!(h.state().wheel_target().is_none(), "no wheel while a tool runs");
    let said = h.state().cad.session.log.iter().rev().take(4).cloned().collect::<Vec<_>>();
    assert!(said.first().is_some_and(|l| l.starts_with("Wire ")), "right-click finished the wire: {said:?}");
    assert_eq!(running(&h).as_deref(), Some("wire"), "the Wire tool waits for the next wire");
    assert_eq!(head(&mut h), before + 1, "the wire with its typed segment, one transaction");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    // At rest again: nothing reads the project for the line.
    let reads = h.state().shell.tools.intent.reads;
    h.run_steps(5);
    assert_eq!(h.state().shell.tools.intent.reads, reads);
}

#[test]
fn a_refused_click_shows_what_why_and_show_it() {
    let F { mut h, .. } = fixture();
    let main = h.state().shell.slots.unwrap().clear();
    h.event(Event::PointerMoved(main.center()));
    h.run_steps(2);
    // Connect asks for a wire near its end: a click on empty paper is refused.
    h.state_mut().cad.session.start("connect").unwrap();
    h.run_steps(2);
    let empty = crate::common::off_cards(&h, main.left_top() + vec2(60.0, 60.0));
    pointer(&mut h, empty, PointerButton::Primary, true);
    pointer(&mut h, empty, PointerButton::Primary, false);
    let line = h.state().intent_text();
    assert!(line.starts_with("Connect: "), "what and why, the tool by its name: {line}");
    h.get_by_label(intent::SHOW_IT).click();
    h.run_steps(2);
    cancel(&mut h);
}

#[test]
fn every_tool_key_starts_its_groups_first_tool() {
    let F { mut h, k1, coil_at, .. } = fixture();
    let main = h.state().shell.slots.unwrap().main.center();
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    // V D T W C: each group's first tool; Select ends the running one.
    for (k, want) in [(Key::W, "wire"), (Key::C, "cableslash"), (Key::D, "line"), (Key::T, "text")] {
        cancel(&mut h);
        keys(&mut h, Modifiers::NONE, k);
        assert_eq!(running(&h).as_deref(), Some(want), "{k:?}");
    }
    cancel(&mut h);
    keys(&mut h, Modifiers::NONE, Key::P);
    assert!(running(&h).is_none(), "P starts nothing now");
    // Esc ends the tool (back to selecting); V is Select.
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(running(&h).is_none(), "Esc");
    keys(&mut h, Modifiers::NONE, Key::V);
    assert!(running(&h).is_none(), "V: Select");
    // The coil selected: R, F2, Ctrl+D, Ctrl+C act on it; Ctrl+V pastes; Del deletes.
    let select = |h: &mut H| {
        let at = to_screen(h, coil_at);
        pointer(h, at, PointerButton::Primary, true);
        pointer(h, at, PointerButton::Primary, false);
        h.event(Event::PointerMoved(main));
        h.run_steps(2);
        assert!(!h.state().cad.session.selection().is_empty(), "the coil is selected");
    };
    for (m, k, want) in [(Modifiers::NONE, Key::R, "rotate"), (Modifiers::NONE, Key::F2, "deviceprops"), (Modifiers::COMMAND, Key::D, "copy")] {
        cancel(&mut h);
        select(&mut h);
        keys(&mut h, m, k);
        assert_eq!(running(&h).as_deref(), Some(want), "{m:?} {k:?}");
    }
    cancel(&mut h);
    select(&mut h);
    keys(&mut h, Modifiers::COMMAND, Key::C);
    assert!(running(&h).is_none_or(|r| r == "copyclip"), "Ctrl+C copied");
    cancel(&mut h);
    keys(&mut h, Modifiers::COMMAND, Key::V);
    assert_eq!(running(&h).as_deref(), Some("pasteclip"), "Ctrl+V");
    cancel(&mut h);
    select(&mut h);
    keys(&mut h, Modifiers::NONE, Key::Delete);
    assert!(!exists(&mut h, k1), "Del deleted -K01");
    keys(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(exists(&mut h, k1), "Ctrl+Z");
    keys(&mut h, Modifiers::COMMAND, Key::Y);
    assert!(!exists(&mut h, k1), "Ctrl+Y");
}

/// F2 over the page: with a device selected it asks for the new tag at once (not which property
/// to change), and a typed tag renames the device; with nothing selected it says what it needs.
#[test]
fn the_tag_key_over_the_page_asks_for_the_selected_devices_new_tag() {
    let F { mut h, k1, coil_at, a1, .. } = fixture();
    let main = h.state().shell.slots.unwrap().main.center();
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    keys(&mut h, Modifiers::NONE, Key::F2);
    assert!(running(&h).is_none());
    let said = h.state().shell.tools.intent.refusal.as_ref().map(|r| r.why.clone()).unwrap_or_default();
    assert!(said.contains("Select a device"), "nothing selected: F2 says what it needs: {said:?}");
    let at = to_screen(&h, coil_at);
    pointer(&mut h, at, PointerButton::Primary, true);
    pointer(&mut h, at, PointerButton::Primary, false);
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    keys(&mut h, Modifiers::NONE, Key::F2);
    let prompt = h.state().cad.session.current_prompt().map(|p| p.display()).unwrap_or_default();
    assert!(prompt.starts_with("New tag"), "{prompt}");
    // Titled by the command's name, never its id, and no coordinates at the cursor for a tag.
    assert!(h.query_by_label("Device Properties").is_some() && h.query_by_label("Deviceprops").is_none());
    assert!(!h.state().cad.session.settings.dynprompt, "no cursor tooltip while a tag is typed");
    h.event(Event::Text("-K07".into()));
    h.run_steps(1);
    keys(&mut h, Modifiers::NONE, Key::Enter);
    let tag = doc(&mut h).devices().get(&k1).and_then(|d| d.value("tag")).unwrap_or_default();
    assert_eq!(tag, "-K07");
    cancel(&mut h);
    assert!(h.state().cad.session.settings.dynprompt, "the cursor tooltip is back after the tag");
    // A wire selected: F2 says what it needs and starts no device picking.
    cancel(&mut h);
    let on_wire = to_screen(&h, Vec2::new(a1.x + 30.0, a1.y));
    pointer(&mut h, on_wire, PointerButton::Primary, true);
    pointer(&mut h, on_wire, PointerButton::Primary, false);
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    assert!(!h.state().cad.session.selection().is_empty(), "the wire is selected");
    h.state_mut().shell.tools.intent.refusal = None;
    keys(&mut h, Modifiers::NONE, Key::F2);
    assert!(running(&h).is_none(), "no picking: {:?}", running(&h));
    assert!(h.state().shell.tools.intent.refusal.as_ref().is_some_and(|r| r.why.contains("Select a device")));
}

/// A click anywhere inside a symbol's body picks it, not only on its lines; a second plain click
/// there (on its grip once selected) keeps it picked and starts no stretch.
#[test]
fn a_click_inside_a_symbols_body_picks_it_and_starts_no_stretch() {
    let F { mut h, .. } = fixture();
    let centre = to_screen(&h, Vec2::new(100.0, 100.0));
    for _ in 0..2 {
        pointer(&mut h, centre, PointerButton::Primary, true);
        pointer(&mut h, centre, PointerButton::Primary, false);
        h.run_steps(2);
        assert_eq!(h.state().cad.session.selection().len(), 1, "the coil is picked");
        assert!(running(&h).is_none(), "no stretch: {:?}", running(&h));
        assert!(h.state().cad.session.pending_window.is_none(), "no window");
    }
}

/// A tool key over the page starts its tool and types nothing: W starts Wire with an empty
/// command line, so the next Enter is not read as a stray "w" (the window sends the key and its
/// text in the same frame).
#[test]
fn a_tool_key_starts_its_tool_and_types_nothing() {
    let mut h = shell();
    let main = h.state().shell.slots.unwrap().main.center();
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    for (key, text, tool) in [(Key::W, "w", "wire"), (Key::D, "d", "line")] {
        cancel(&mut h);
        let ev = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        h.input_mut().events.extend([ev(true), Event::Text(text.into()), ev(false)]);
        h.run_steps(3);
        assert_eq!(running(&h).as_deref(), Some(tool));
        assert_eq!(h.state().cad.cmd.buffer.trim(), "", "{tool}: the key typed nothing");
    }
}

#[test]
fn the_draw_tools_list_only_tools_that_exist_and_step_with_their_key() {
    let mut h = shell();
    // Draw's tools are on the Annotate tab of the ribbon.
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Annotate);
    h.run_steps(3);
    for name in ["Line", "Polyline", "Rectangle", "Circle", "Arc"] {
        assert!(h.query_all_by_label(name).count() >= 1, "Draw lists {name}");
    }
    h.get_by_label("Polyline").click();
    h.run_steps(2);
    assert_eq!(running(&h).as_deref(), Some("pline"));
    // The key starts the last used, and steps.
    cancel(&mut h);
    let main = h.state().shell.slots.unwrap().main.center();
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    keys(&mut h, Modifiers::NONE, Key::D);
    assert_eq!(running(&h).as_deref(), Some("pline"), "the last used");
    keys(&mut h, Modifiers::NONE, Key::D);
    assert_eq!(running(&h).as_deref(), Some("rectang"), "stepped");
}

#[test]
fn ctrl_k_finds_a_page_a_tag_a_symbol_and_an_action_and_runs_the_action() {
    let F { mut h, wire, page2, .. } = fixture();
    let main = h.state().shell.slots.unwrap().main.center();
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    keys(&mut h, Modifiers::COMMAND, Key::Space);
    assert!(h.state().search.open);
    let find = |h: &mut H, q: &str, want: &str| {
        h.state_mut().search.query = q.into();
        h.run_steps(3);
        assert!(h.query_all_by_label_contains(want).next().is_some(), "{q}: {want}");
    };
    find(&mut h, "Field", "(page)");
    find(&mut h, "-K01", "(device)");
    find(&mut h, "coil", "(symbol)");
    find(&mut h, "edit number", "(action)");
    // A page row shows the page.
    find(&mut h, "Field", "(page)");
    h.query_all_by_label_contains("(page)").next().unwrap().click();
    h.run_steps(3);
    assert_eq!(h.state().panel.active, Some(page2));
    // An action runs on the selection: Edit number on the selected wire.
    let page1 = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page1).unwrap();
    h.run_steps(2);
    let handles = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| ecad_engine::checks::handles_of(p, page1, ecad_electrical::checks::Object::Wire(wire))).unwrap()
    };
    h.state_mut().cad.session.set_selection(handles);
    keys(&mut h, Modifiers::COMMAND, Key::Space);
    h.state_mut().search.open = true;
    h.state_mut().search.query = "edit number".into();
    h.run_steps(3);
    h.query_all_by_label_contains("Edit number").next().unwrap().click();
    h.run_steps(3);
    assert_eq!(running(&h).as_deref(), Some("wirenumber"), "Edit number started on the wire");
    let prompt = h.state().cad.session.current_prompt().map(|p| p.message).unwrap_or_default();
    assert!(!prompt.to_lowercase().contains("click a wire"), "the wire was given: {prompt}");
}

/// The item `label` of the page row's menu, which stands above New page here.
fn menu_item<'a>(h: &'a H, label: &'a str) -> egui_kittest::Node<'a> {
    let menu = h.get_by_label("New page here").rect();
    h.get_all_by_label(label).find(|n| n.rect().left() == menu.left()).expect("in the menu")
}

#[test]
fn a_page_row_opens_its_menu() {
    let F { mut h, .. } = fixture();
    h.get_by_label_contains("Page 1:").click_secondary();
    h.run_steps(3);
    assert!(h.state().wheel_target().is_none(), "a menu, not a wheel");
    menu_item(&h, "Rename").click();
    h.run_steps(3);
    assert!(h.state().dialogs.name_box.is_some(), "Rename opens the name box");
}

/// The ribbon's Mirror Y swaps top and bottom of what is selected, in one click and one step.
#[test]
fn mirror_y_mirrors_the_selection_in_one_click() {
    let deltas = crate::canvas::mouse::Deltas::default();
    let F { mut h, k1, .. } = fixture_with(Some(deltas.clone()));
    let page = doc(&mut h).page_order()[0];
    let points = |h: &mut H| -> Vec<f64> {
        let d = doc(h);
        let at = ecad_model::connectivity::derive::connection_point_positions(&d, page);
        d.connection_points_of(k1).filter_map(|(t, _)| at.iter().find(|(x, _, _)| *x == t).map(|(_, _, p)| p.y)).collect()
    };
    let (was, before) = (points(&mut h), doc(&mut h));
    let _ = crate::pages::project_panel::take(&h, &deltas, "mirror-y-before.png");
    h.state_mut().submit_command("selectall");
    h.run_steps(2);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Modify);
    h.run_steps(3);
    h.get_by_label("Mirror Y").click();
    h.run_steps(4);
    assert!(running(&h).is_none(), "{:?}", running(&h));
    let now = points(&mut h);
    assert_eq!(was[0] < was[1], now[0] > now[1], "A1 and A2 changed places: {was:?} {now:?}");
    let _ = crate::pages::project_panel::take(&h, &deltas, "mirror-y-after.png");
    h.state_mut().submit_command("u");
    h.run_steps(3);
    assert!(doc(&mut h) == before, "one undo takes it back");
}

/// The ribbon's Mirror X and its key swap left and right of what is selected at once, and each is one step. A right-click
/// on the button lists the way that asks for a line to mirror in.
#[test]
fn mirror_x_mirrors_at_once_and_its_button_lists_the_other_way() {
    let F { mut h, k1, .. } = fixture();
    let page = doc(&mut h).page_order()[0];
    let points = |h: &mut H| -> Vec<f64> {
        let d = doc(h);
        let at = ecad_model::connectivity::derive::connection_point_positions(&d, page);
        d.connection_points_of(k1).filter_map(|(t, _)| at.iter().find(|(x, _, _)| *x == t).map(|(_, _, p)| p.x)).collect()
    };
    let (was, before) = (points(&mut h), doc(&mut h));
    for by_key in [false, true] {
        h.state_mut().submit_command("selectall");
        h.run_steps(2);
        if by_key {
            let main = h.state().shell.slots.unwrap().main.center();
            h.event(Event::PointerMoved(main));
            h.run_steps(2);
            keys(&mut h, Modifiers::NONE, Key::X);
        } else {
            h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Modify);
            h.run_steps(3);
            h.get_by_label("Mirror X (X)").click();
            h.run_steps(4);
        }
        assert!(running(&h).is_none(), "{:?}", running(&h));
        let now = points(&mut h);
        assert_eq!(was[0] < was[1], now[0] > now[1], "A1 and A2 changed places: {was:?} {now:?}");
        h.state_mut().submit_command("u");
        h.run_steps(3);
        assert!(doc(&mut h) == before, "one undo takes it back");
    }
    h.state_mut().submit_command("selectall");
    h.run_steps(2);
    h.get_by_label("Mirror X (X)").click_secondary();
    h.run_steps(3);
    h.get_by_label("Mirror in a line").click();
    h.run_steps(4);
    assert_eq!(running(&h).as_deref(), Some("mirror"), "it asks for the line");
}

/// Duplicate copies the page of the row from its wheel, and the open page from the ribbon.
#[test]
fn a_page_is_duplicated_from_its_row_and_from_the_ribbon() {
    let F { mut h, .. } = fixture();
    let pages = |h: &mut H| crate::canvas::mouse::doc(h).pages().len();
    let n = pages(&mut h);
    h.get_by_label_contains("Page 1:").click_secondary();
    h.run_steps(3);
    menu_item(&h, "Duplicate").click();
    h.run_steps(4);
    assert_eq!(pages(&mut h), n + 1, "{:?}", h.state().cad.session.log.last());
    let tab = h.get_all_by_label("Pages").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect("the ribbon's tab");
    tab.click();
    h.run_steps(3);
    h.get_by_label("Duplicate").click();
    h.run_steps(4);
    assert_eq!(pages(&mut h), n + 2, "{:?}", h.state().cad.session.log.last());
}

/// The wheel, the intent line, a ribbon group's tools and Ctrl+Space at 1920 × 1080, for a person to look at (written
/// only when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; nothing is asserted
/// about the pictures).
#[test]
fn screenshots_for_the_owner() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let F { mut h, coil_at, a1, wire, .. } = fixture_with(Some(deltas.clone()));
    let shot = |h: &H, name: &str| {
        let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
    };
    // The device wheel, hovering the greyed Go to contacts.
    let at = to_screen(&h, coil_at);
    pointer(&mut h, at, PointerButton::Secondary, true);
    pointer(&mut h, at, PointerButton::Secondary, false);
    wheel_slot(&h, "Go to contacts").hover();
    h.run_steps(3);
    shot(&h, "041-wheel-device.png");
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().wheel_target().is_none(), "Esc closes the device wheel");
    // The wire's wheel with Set potential's list.
    let (a, b) = {
        let d = doc(&mut h);
        let page = d.page_order()[0];
        let (_, prim) = ecad_model::connectivity::derive::route_on_page(&d, wire, page).unwrap();
        prim.path_ends().unwrap()
    };
    let mid = to_screen(&h, Vec2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0));
    pointer(&mut h, mid, PointerButton::Secondary, true);
    pointer(&mut h, mid, PointerButton::Secondary, false);
    if h.state().wheel_target().is_some_and(|t| t.kind == ObjectKind::Wire) {
        wheel_slot(&h, "Set potential").click();
        h.run_steps(3);
    }
    shot(&h, "041-wheel-wire.png");
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().wheel_target().is_none(), "Esc closes the wire wheel");
    // Wire running, hovering A1: the intent line.
    h.event(Event::PointerMoved(h.state().shell.slots.unwrap().main.center()));
    h.run_steps(2);
    keys(&mut h, Modifiers::NONE, Key::W);
    h.event(Event::PointerMoved(to_screen(&h, a1)));
    h.run_steps(3);
    shot(&h, "041-intent-wire.png");
    cancel(&mut h);
    // The drawing tools, on their tab.
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Annotate);
    h.run_steps(3);
    shot(&h, "041-annotate.png");
    // Ctrl+Space over actions.
    h.event(Event::PointerMoved(h.state().shell.slots.unwrap().main.center()));
    h.run_steps(2);
    keys(&mut h, Modifiers::COMMAND, Key::Space);
    h.state_mut().search.query = "wire".into();
    h.run_steps(4);
    shot(&h, "041-search.png");
}

/// Ctrl+Shift+Z is redo, not undo; Ctrl+Z undoes and Ctrl+Y redoes. A chord with
/// an extra Shift is not taken by the plain key's action (Ctrl+Shift+C, Shift+R).
#[test]
fn ctrl_z_undoes_and_ctrl_shift_z_and_ctrl_y_redo() {
    let F { mut h, k1, coil_at, .. } = fixture();
    let main = h.state().shell.slots.unwrap().main.center();
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    let delete = |h: &mut H| {
        h.state_mut().cad.run("devicedelete", json!({"device": k1.hex()})).unwrap();
        h.run_steps(2);
    };
    delete(&mut h);
    let shift = Modifiers::COMMAND | Modifiers::SHIFT;
    for (redo, name) in [(shift, "Ctrl+Shift+Z"), (Modifiers::COMMAND, "Ctrl+Y")] {
        keys(&mut h, Modifiers::COMMAND, Key::Z);
        assert!(exists(&mut h, k1), "Ctrl+Z undid the delete");
        keys(&mut h, redo, if name == "Ctrl+Y" { Key::Y } else { Key::Z });
        assert!(!exists(&mut h, k1), "{name} redid it");
    }
    keys(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(exists(&mut h, k1));
    // With the coil selected, Shift+R and Ctrl+Shift+C start neither Rotate nor Copy.
    let at = to_screen(&h, coil_at);
    pointer(&mut h, at, PointerButton::Primary, true);
    pointer(&mut h, at, PointerButton::Primary, false);
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
    assert!(!h.state().cad.session.selection().is_empty());
    keys(&mut h, Modifiers::SHIFT, Key::R);
    assert_ne!(running(&h).as_deref(), Some("rotate"), "Shift+R is not R");
    cancel(&mut h);
    keys(&mut h, shift, Key::C);
    assert_ne!(running(&h).as_deref(), Some("copyclip"), "Ctrl+Shift+C is not Ctrl+C");
    cancel(&mut h);
}

#[test]
fn esc_with_nothing_focused_closes_the_wheel_and_the_name_box_and_the_command_line_hears_nothing() {
    let F { mut h, coil_at, .. } = fixture();
    let mark = h.state().cad.session.log_mark();
    let at = to_screen(&h, coil_at);
    pointer(&mut h, at, PointerButton::Secondary, true);
    pointer(&mut h, at, PointerButton::Secondary, false);
    assert!(h.state().wheel_target().is_some(), "the coil's wheel");
    nothing_focused(&mut h);
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().wheel_target().is_none(), "Esc closes the wheel on the page");
    h.get_by_label_contains("Page 1:").click_secondary();
    h.run_steps(3);
    assert!(h.query_by_label("New page here").is_some(), "the page row's menu");
    nothing_focused(&mut h);
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.query_by_label("New page here").is_none(), "Esc closes the page row's menu");
    h.get_by_label_contains("Page 1:").click_secondary();
    h.run_steps(3);
    menu_item(&h, "Rename").click();
    h.run_steps(3);
    assert!(h.state().dialogs.name_box.is_some(), "Rename opens the name box");
    nothing_focused(&mut h);
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().dialogs.name_box.is_none(), "Esc closes the name box");
    let echoed = h.state().cad.session.log_since(mark).to_vec();
    assert!(!echoed.iter().any(|l| l.contains("*Cancel*")), "the command line heard no Escape: {echoed:?}");
}

/// Every slot of the wheel says its name beside it without a hover: the names are drawn as soon as it opens.
#[test]
fn the_wheel_shows_every_slots_name() {
    let F { mut h, coil_at, .. } = fixture();
    let at = to_screen(&h, coil_at);
    pointer(&mut h, at, PointerButton::Secondary, true);
    pointer(&mut h, at, PointerButton::Secondary, false);
    h.run_steps(3);
    let c = h.state().shell.tools.wheel.as_ref().map(|w| w.widget.center).expect("a wheel is open");
    // Away from the ring, so no slot is hovered.
    h.event(Event::PointerMoved(c + vec2(0.0, 400.0)));
    h.run_steps(2);
    let r = ecad_widgets::tokens::wheel::OUTER_RADIUS;
    let names: Vec<String> = h
        .query_all_by_role(eframe::egui::accesskit::Role::Button)
        .filter(|n| (n.rect().center() - c).length() <= r)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert!(names.len() >= 6, "the slots: {names:?}");
    let painted: Vec<String> = h
        .output()
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            eframe::egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    for n in &names {
        assert!(painted.contains(n), "{n} is shown: {painted:?}");
    }
}

/// The wire wheel's Properties opens the wire's own settings: it selects the wire and Properties shows its
/// section (number, potential, size, colour), with the right panel open; project settings stay closed.
#[test]
fn the_wire_wheels_properties_opens_the_wires_own() {
    let F { mut h, wire, .. } = fixture();
    let mid = {
        let d = doc(&mut h);
        let page = d.page_order()[0];
        let (_, drawn) = ecad_model::connectivity::derive::route_on_page(&d, wire, page).expect("the wire is drawn");
        let v = ecad_electrical::wires::labels::path_vertices(&drawn).expect("a path");
        let (a, b) = (v[0], v[1]);
        Vec2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
    };
    h.state_mut().close_card(ecad_app::shell::cards::Card::Device);
    let at = to_screen(&h, mid);
    pointer(&mut h, at, PointerButton::Secondary, true);
    pointer(&mut h, at, PointerButton::Secondary, false);
    assert_eq!(h.state().wheel_target().map(|t| t.kind), Some(ObjectKind::Wire), "the wire's wheel");
    wheel_slot(&h, "Properties").click();
    h.run_steps(4);
    assert!(h.state().card_is_open(ecad_app::shell::cards::Card::Device), "the right panel opens");
    let view = h.state().props.lock().unwrap().view.clone();
    assert_eq!(view.sections.first().map(|s| s.title.as_str()), Some("ECAD · WIRE"), "{:?}", view.sections.first().map(|s| &s.title));
    let labels: Vec<&str> = view.sections[0].rows.iter().map(|r| r.label.as_str()).collect();
    for want in ["Wire number", "Potential", "Size", "Colour"] {
        assert!(labels.contains(&want), "{want} in {labels:?}");
    }
    assert!(h.state().dialogs.project_props.is_none(), "project settings stay closed");
}

/// Right-click an arrow: Arrow head changes that one arrow. Right-click the dashed line of linked symbols: Unlink symbols.
#[test]
fn an_arrows_head_and_a_symbol_link_are_changed_from_their_wheels() {
    let mut h = shell();
    let run = |h: &mut H, cmd: &str, p: serde_json::Value| h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    run(&mut h, "place", json!({"symbol": "continuation", "at": [100, 200], "name": "24V"}));
    run(&mut h, "place", json!({"symbol": "continuation", "at": [160, 200], "name": "24V"}));
    let a = run(&mut h, "place", json!({"symbol": "no", "at": [100, 100]}));
    run(&mut h, "place", json!({"symbol": "no", "at": [140, 100], "device": a["device"]}));
    let device: ecad_model::DeviceId = ecad_model::hex_id(a["device"].as_str().unwrap()).unwrap().into();
    let reps: Vec<String> = doc(&mut h).representations_of(ecad_model::Subject::Device(device)).map(|(r, _)| r.hex()).collect();
    run(&mut h, "linksymbols", json!({"symbols": reps}));
    run(&mut h, "zoom", json!({"mode": "extents"}));
    h.run_steps(3);
    let filled = |h: &mut H| doc(h).definitions().values().filter(|d| d.name.as_str().to_lowercase().contains("filled")).count();
    assert_eq!(filled(&mut h), 0);
    let act = |h: &mut H, kind: ObjectKind, at: [f64; 2], id: &str, choice: Option<serde_json::Value>| {
        let at = to_screen(h, Vec2::new(at[0], at[1]));
        pointer(h, at, PointerButton::Secondary, true);
        let t = h.state().wheel_target().cloned().expect("the wheel opened");
        assert_eq!(t.kind, kind, "{}", t.name);
        pointer(h, at, PointerButton::Secondary, false);
        let action = ecad_app::commands::actions::find(id).unwrap();
        h.state_mut().run_action(action, Some(&t), choice).unwrap();
        h.state_mut().shell.tools.wheel = None;
        h.run_steps(3);
    };
    act(&mut h, ObjectKind::Aid, [100.0, 198.0], "arrow.head", Some(json!("continuation_filled")));
    assert_eq!(filled(&mut h), 1, "one arrow has the solid head");
    assert_eq!(doc(&mut h).devices()[&device].symbol_links.len(), 1);
    let ends = ecad_model::connectivity::derive::connection_point_positions(&doc(&mut h), doc(&mut h).page_order()[0]);
    let y = ends.iter().filter(|(t, _, _)| doc(&mut h).connection_points()[t].device() == Some(device)).map(|(_, _, p)| p.y).sum::<f64>() / 4.0;
    act(&mut h, ObjectKind::SymbolLink, [120.0, y], "device.unlinksymbols", None);
    assert!(doc(&mut h).devices()[&device].symbol_links.is_empty());
}

/// Draw ▸ Check ▸ Show ▸ Open ends rings them on the page shown, and the button again stops.
#[test]
fn show_open_ends_is_switched_on_and_off_from_the_ribbon() {
    use ecad_app::commands::ribbon::{Run, ShellRun};
    use ecad_engine::pointer::shown::What;
    let mut h = shell();
    h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [100, 200]})).unwrap();
    h.run_steps(3);
    let rings = |h: &H| ecad_app::canvas::with_state(&h.ctx, |s| s.page.shown.ends.len());
    let press = |h: &mut H| {
        h.state_mut().ribbon_run(Run::Shell(ShellRun::Show(What::OpenEnds)));
        h.run_steps(3);
    };
    assert_eq!(rings(&h), 0);
    press(&mut h);
    assert_eq!(rings(&h), 2);
    h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [150, 200]})).unwrap();
    h.run_steps(3);
    assert_eq!(rings(&h), 4, "it follows the edit");
    press(&mut h);
    assert_eq!(rings(&h), 0);
}

/// The wheel locks a symbol in place and unlocks it, its card says so, and a move of it is refused meanwhile.
#[test]
fn a_symbol_is_locked_in_place_from_its_wheel_and_its_card() {
    let F { mut h, k1, coil_at, .. } = fixture();
    let locked = |h: &mut H| doc(h).representations_of(ecad_model::Subject::Device(k1)).next().unwrap().1.locked;
    let choose = |h: &mut H, word: &str| {
        let at = to_screen(h, coil_at);
        pointer(h, at, PointerButton::Secondary, true);
        pointer(h, at, PointerButton::Secondary, false);
        wheel_slot(h, "Rotate").hover();
        h.run_steps(3);
        h.get_by_label(word).click();
        h.run_steps(4);
    };
    choose(&mut h, "Lock in place");
    assert!(locked(&mut h));
    let before = doc(&mut h);
    let at = to_screen(&h, coil_at);
    pointer(&mut h, at, PointerButton::Primary, true);
    pointer(&mut h, at, PointerButton::Primary, false);
    h.run_steps(4);
    let handle = h.state().cad.session.selection().to_vec();
    let moved = h.state_mut().cad.run("move", json!({"handles": handle.iter().map(|x| x.hex()).collect::<Vec<_>>(), "delta": [10, 0]}));
    assert!(moved.unwrap_err().to_string().contains("locked in place"));
    assert!(doc(&mut h) == before);
    // Its card unlocks it.
    let rep = doc(&mut h).representations_of(ecad_model::Subject::Device(k1)).next().unwrap().0;
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    crate::inspector::tabs::only(&mut h, ecad_app::shell::cards::Card::Symbol);
    h.run_steps(6);
    h.get_by_id("ecad.inspector.layout.lock").click();
    h.run_steps(4);
    assert!(!locked(&mut h));
    choose(&mut h, "Lock in place");
    choose(&mut h, "Unlock");
    assert!(!locked(&mut h));
}

/// The ribbon's Modify tab has the edit tools; each starts its command on what is selected.
#[test]
fn the_modify_tab_starts_the_edit_tools() {
    let F { mut h, .. } = fixture();
    for (label, id, command) in [
        ("Trim", "edit.trim", "trim"),
        ("Extend", "edit.extend", "extend"),
        ("Array", "edit.array", "array"),
        ("Match", "edit.match", "matchproperties"),
    ] {
        assert!(ecad_app::commands::actions::find(id).is_some());
        h.state_mut().submit_command("selectall");
        h.run_steps(2);
        h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Modify);
        h.run_steps(3);
        h.get_by_label(label).click();
        h.run_steps(3);
        assert_eq!(running(&h).as_deref(), Some(command), "{label}");
        cancel(&mut h);
    }
}

/// The ribbon's Modify tab at 1920 and 1366 wide, for a person to look at (written only when
/// `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; nothing is asserted about the pictures).
#[test]
fn screenshots_of_the_modify_tab() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let F { mut h, .. } = fixture_with(Some(deltas.clone()));
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Modify);
    for (w, height) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        h.set_size(eframe::egui::vec2(w, height));
        h.run_steps(6);
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join(format!("modify-{w}.png")));
    }
}

/// A right-click at each side of the window and in its corners, where the wheel is moved in to be seen whole, opens it and no
/// more; a press, a move and a release there still choose in one stroke, and so does a click once it is open.
#[test]
fn a_right_click_near_an_edge_opens_the_wheel_and_chooses_nothing() {
    use ecad_app::shell::cards::{Card, Column};
    let (_tmp, mut h, _) = crate::shell::on_the_demo::demo("wheel-edges");
    // Folded, the first panel of each side leaves its title in the corner under the ribbon: a right-click there is the title's.
    h.state_mut().toggle_side(Column::Left);
    h.state_mut().toggle_side(Column::Right);
    h.run_steps(4);
    let ribbon = h.state().shell.slots.unwrap().ribbon;
    for at in [ribbon.left_bottom() + vec2(12.0, 12.0), ribbon.right_bottom() + vec2(-12.0, 12.0)] {
        pointer(&mut h, at, PointerButton::Secondary, true);
        assert!(h.state().wheel_target().is_none(), "{at:?}: a panel's title");
        pointer(&mut h, at, PointerButton::Secondary, false);
    }
    // With the panels turned off the page reaches both sides, corners and all.
    for card in Card::ALL {
        h.state_mut().set_card_on(card, false);
    }
    let d = doc(&mut h);
    let enclosure = *d.enclosures().keys().next().unwrap();
    let layout = ecad_electrical::panel::page_of(&d, enclosure).unwrap();
    for page in [d.page_order()[0], layout] {
        h.state_mut().show_page(page).unwrap();
        h.run_steps(4);
        let before = head(&mut h);
        let slots = h.state().shell.slots.unwrap();
        let open = Rect::from_min_max(pos2(slots.ribbon.left(), slots.ribbon.bottom()), pos2(slots.ribbon.right(), slots.status.top()));
        let near = open.shrink(12.0);
        let sides = [near.center_top(), near.center_bottom(), near.left_center(), near.right_center()];
        let corners = [near.left_top(), near.right_top(), near.left_bottom(), near.right_bottom()];
        for at in sides.into_iter().chain(corners) {
            pointer(&mut h, at, PointerButton::Secondary, true);
            let center = h.state().shell.tools.wheel.as_ref().unwrap_or_else(|| panic!("{at:?}: no wheel")).widget.center;
            assert!((center - at).length() > ecad_widgets::tokens::wheel::INNER_RADIUS, "{at:?}: the wheel was moved in");
            // A hand is never quite still.
            pointer(&mut h, at + vec2(2.0, 1.0), PointerButton::Secondary, false);
            assert!(h.state().wheel_target().is_some(), "{at:?}: let go, the wheel is still open");
            assert!(h.state().dialogs.name_box.is_none() && running(&h).is_none(), "{at:?}: nothing started");
            keys(&mut h, Modifiers::NONE, Key::Escape);
            assert!(h.state().wheel_target().is_none());
        }
        assert_eq!(head(&mut h), before, "nothing was written");
    }

    // On a coil brought to the right edge: one stroke deletes it, and so does a click on the wheel that stayed open.
    crate::common::run_undrawn(&mut h, "newpage", json!({"title": "Spare"}));
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    let placed = crate::common::run_undrawn(&mut h, "place", json!({"symbol": "coil", "at": [100, 100], "tag": "K90"}));
    let coil = DeviceId(u128::from_str_radix(placed["device"].as_str().unwrap(), 16).unwrap());
    h.run_steps(3);
    let edge = h.state().shell.slots.unwrap().ribbon.right();
    let part = ecad_canvas::geom::Bounds2 { min: Vec2::new(90.0, 90.0), max: Vec2::new(110.0, 110.0) };
    assert!(h.state_mut().fit_bounds(part, Rect::from_center_size(pos2(edge - 60.0, 600.0), vec2(100.0, 100.0))));
    h.run_steps(3);
    let at = to_screen(&h, Vec2::new(100.0, 100.0));
    for in_one_stroke in [true, false] {
        pointer(&mut h, at, PointerButton::Secondary, true);
        assert_eq!(h.state().wheel_target().map(|t| t.name.as_str()), Some("-K90"));
        let delete = wheel_slot(&h, "Delete device").rect().center();
        if in_one_stroke {
            pointer(&mut h, delete, PointerButton::Secondary, false);
        } else {
            pointer(&mut h, at, PointerButton::Secondary, false);
            assert!(exists(&mut h, coil));
            pointer(&mut h, delete, PointerButton::Primary, true);
            pointer(&mut h, delete, PointerButton::Primary, false);
        }
        assert!(!exists(&mut h, coil), "in one stroke: {in_one_stroke}");
        keys(&mut h, Modifiers::COMMAND, Key::Z);
        assert!(exists(&mut h, coil));
    }
}
