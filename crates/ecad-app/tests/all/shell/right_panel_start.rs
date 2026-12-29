//! How the right panel starts, on the demo project: closed to its headers, open only on what is pinned.

use crate::common::ById;
use crate::shell::on_the_demo::H;
use ecad_app::inspector::section_name;
use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_app::shell::state::{ShellState, Tab, Workspace};
use eframe::egui::vec2;
use egui_kittest::kittest::Queryable;

/// The app started on the project at `path` with what the last run `stored`, as the desktop program starts it.
fn start(path: &str, stored: Option<&str>) -> H {
    let mut t = App::with_file(None, path).unwrap();
    t.hover.delay = 0.0;
    t.shell.load(stored, None);
    crate::common::harness(crate::common::Opts::new().size(1600.0, 1000.0).app(t))
}

fn demo_path() -> (tempfile::TempDir, String) {
    let tmp = tempfile::Builder::new().prefix("ecad-right-start-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    (tmp, path)
}

/// Close the app `h` and start it again on the same project: what it stores is all that is kept.
fn restart(h: H, path: &str) -> H {
    let stored = h.state().shell_state().to_stored();
    drop(h);
    start(path, Some(&stored))
}

/// The cards the window draws a body for.
fn open(h: &H) -> Vec<Card> {
    let slots = h.state().shell.slots.expect("a frame was drawn");
    Card::ALL.into_iter().filter(|c| slots.bodies[c.index()].is_some()).collect()
}

fn pinned_state(cards: &[Card]) -> String {
    let mut s = ShellState::default();
    for c in cards {
        s.card_open.set_pinned(*c, true);
    }
    s.to_stored()
}

#[test]
fn the_right_panel_starts_closed_and_a_click_on_a_header_opens_it() {
    let (_tmp, path) = demo_path();
    let mut h = start(&path, None);
    assert_eq!(open(&h), [], "nothing is open at the start");
    // Beside a table the details column is part of the screen; on a page, in Panels too, the panel is still closed.
    h.state_mut().set_workspace(Workspace::Devices);
    h.run_steps(4);
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(4);
    assert_eq!(open(&h), [], "back from a table");
    h.state_mut().cad.run("newpage", serde_json::json!({"location": "+CP1"})).unwrap();
    h.run_steps(4);
    crate::common::to_panels(&mut h);
    assert_eq!((h.state().shell_state().workspace, h.state().shell_state().tab()), (Workspace::Panels, Tab::Layout));
    assert_eq!(open(&h), [], "a panel layout page in Panels");
    h.get_by_label("Symbol properties").click();
    h.run_steps(4);
    assert_eq!(open(&h), [Card::Symbol]);
}

/// Nothing but the person opens the panel after that: not a project opened, a device picked or the pick cleared. An
/// open Page panel still folds while a device is picked and opens again after.
#[test]
fn the_closed_right_panel_does_not_open_by_itself() {
    let (_tmp, path) = demo_path();
    let mut h = start(&path, None);
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    assert_eq!(open(&h), [], "a project opened");
    let pick_and_clear = |h: &mut H| {
        let rep = crate::inspector::tabs::coil(h);
        h.state_mut().goto_symbols(&[rep]).unwrap();
        h.run_steps(4);
        let picked = open(h);
        h.state_mut().cad.session.set_selection(Vec::new());
        h.run_steps(4);
        (picked, open(h))
    };
    assert_eq!(pick_and_clear(&mut h), (vec![], vec![]), "closed");
    h.state_mut().open_card(Card::Page);
    h.run_steps(4);
    assert_eq!(pick_and_clear(&mut h), (vec![], vec![Card::Page]), "Page opened by hand");
}

#[test]
fn a_pinned_panel_starts_open_and_the_others_closed() {
    let (_tmp, path) = demo_path();
    for card in [Card::Page, Card::Device] {
        let h = start(&path, Some(&pinned_state(&[card])));
        assert_eq!(open(&h), [card]);
        let h = restart(h, &path);
        assert_eq!(open(&h), [card], "and again after a restart");
    }
}

/// What was left open without a pin starts closed, the Text panel over the right panel too; the left panels start
/// as they were left.
#[test]
fn a_panel_left_open_without_a_pin_starts_closed() {
    let (_tmp, path) = demo_path();
    let mut h = start(&path, None);
    h.state_mut().open_card(Card::Browser);
    h.state_mut().open_card(Card::Device);
    h.state_mut().toggle_text_panel();
    h.run_steps(4);
    assert_eq!(open(&h), [Card::Browser, Card::Device]);
    let h = restart(h, &path);
    assert_eq!(open(&h), [Card::Browser]);
}

/// A section's pin is kept, and the section starts open, one that starts folded too; an unpinned one starts folded.
#[test]
fn a_pinned_section_is_pinned_and_open_after_a_restart() {
    let (_tmp, path) = demo_path();
    let show_device = |h: &mut H| {
        // Tall enough for every section.
        h.set_size(vec2(1600.0, 2400.0));
        let rep = crate::inspector::tabs::coil(h);
        h.state_mut().goto_symbols(&[rep]).unwrap();
        h.state_mut().open_card(Card::Device);
        h.run_steps(6);
    };
    let pinned = |h: &H| h.state().settings.inspector.folded.is_pinned("notes");
    let is_open = |h: &H, id: &str| !h.state().settings.inspector.folded.is_folded(id, true);
    let mut h = start(&path, None);
    h.state_mut().shell.state.card_open.auto_collapse = false;
    show_device(&mut h);
    for id in ["panel", "notes"] {
        h.get_by_id(&section_name(id)).click();
        h.run_steps(3);
    }
    h.get_by_id(&format!("{}.pin", section_name("notes"))).click();
    h.run_steps(3);
    assert!(pinned(&h) && is_open(&h, "notes") && is_open(&h, "panel"));
    let mut h = restart(h, &path);
    show_device(&mut h);
    assert!(pinned(&h) && is_open(&h, "notes"), "pinned: open");
    assert!(!is_open(&h, "panel"), "not pinned: folded");
    // Unpinned, it is not pinned at the next start.
    h.get_by_id(&format!("{}.pin", section_name("notes"))).click();
    h.run_steps(3);
    let mut h = restart(h, &path);
    show_device(&mut h);
    assert!(!pinned(&h) && !is_open(&h, "notes"));
}

/// A row picked in a list opens Device beside the list. Back in Draw every panel is as it was there, open or closed.
#[test]
fn a_row_picked_in_a_list_leaves_draws_panels_as_they_were() {
    let (_tmp, path) = demo_path();
    let mut h = start(&path, None);
    let doc = crate::pages::project_panel::doc(&mut h);
    let mut devices = doc.devices().iter().filter(|(_, d)| d.tag_key().is_some()).map(|(c, _)| *c);
    let mut pick = |h: &mut H| {
        h.state_mut().choose_workspace(Workspace::Devices);
        h.run_steps(4);
        h.state_mut().panel.devices.selected = devices.next();
        h.run_steps(4);
        assert!(h.state().card_is_open(Card::Device), "beside the list");
        h.state_mut().choose_workspace(Workspace::Draw);
        h.run_steps(4);
    };
    pick(&mut h);
    assert_eq!(open(&h), [], "closed before the pick");
    h.state_mut().open_card(Card::Checks);
    h.run_steps(4);
    pick(&mut h);
    assert_eq!(open(&h), [Card::Checks], "the one that was open");
    // The list has its own back too.
    h.state_mut().choose_workspace(Workspace::Plc);
    h.run_steps(4);
    assert!(h.state().card_is_open(Card::Device));
}
