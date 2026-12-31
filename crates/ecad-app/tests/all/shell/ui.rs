//! The shell. Layout sizes, the shell state and page views kept in
//! eframe storage, the shell flows at 1920 × 1080 (workspaces, left tabs, the Text panel,
//! the developer switch, keys only over the page), nothing lost from the old panels, and the
//! update maps (a dot on a page changed elsewhere, no rebuild for it).

use crate::common::{self, ById, keys};
use std::collections::BTreeSet;

use crate::pages::project_panel::{active, click, doc, head, new_app, ok};
use ecad_app::shell::cards::Card;
use ecad_app::shell::state::{Companion, PageView, ShellState, Views, Workspace};
use ecad_app::shell::{layout, layout::Slots, ribbon, title_bar, tool_strip};
use eframe::egui::{Event, Key, Modifiers, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use {ecad_app::commands::tools, ecad_app::developer, ecad_app::pages::project_panel, ecad_app::shell::app::App};

fn window(w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))
}

fn at(state: &ShellState, w: f32, h: f32) -> Slots {
    layout::layout(window(w, h), state)
}

// The region sizes and the narrow-window collapses are tested in `uiv3_frame`.

#[test]
fn the_companion_keeps_360_px_a_half_or_closes() {
    let s = ShellState { companion: Some(Companion { ratio: 0.9 }), ..ShellState::default() };
    let w = at(&s, 1920.0, 1080.0);
    let (main, comp) = (w.main, w.companion.expect("room for two"));
    assert!(main.width() >= layout::HALF_MIN && comp.width() >= layout::HALF_MIN);
    assert_eq!(main.width() + layout::SPLIT_HANDLE + comp.width(), comp.right() - main.left(), "the two halves fill the main view");
    // 1366: a 0.9 split is held at 360 px for the companion.
    let n = at(&s, 1366.0, 768.0);
    assert_eq!(n.companion.map(|r| r.width()), Some(layout::HALF_MIN));
    // In a window too narrow for two halves beside the inspector's rail, there is no split.
    let none = at(&s, 700.0, 560.0);
    assert!(none.companion.is_none() && none.handle.is_none(), "too narrow for two halves: no split");
}

#[test]
fn the_shell_state_round_trips_and_a_corrupt_value_starts_with_defaults() {
    let mut s = ShellState { workspace: Workspace::Release, ..ShellState::default() };
    s.card_open.open[ecad_app::shell::cards::Card::Devices.index()] = true;
    s.card_open.pinned[ecad_app::shell::cards::Card::History.index()] = true;
    s.card_open.auto_collapse = false;
    s.left.book_view = ecad_app::shell::state::BookView::List;
    let (back, line) = ShellState::from_stored(Some(&s.to_stored()));
    assert_eq!((back, line), (s, None));
    assert_eq!(ShellState::from_stored(None), (ShellState::default(), None), "nothing stored: no line");
    for bad in ["{not json", "[1,2]", r#"{"workspace":"Nowhere"}"#] {
        let (state, line) = ShellState::from_stored(Some(bad));
        assert_eq!(state, ShellState::default(), "{bad}");
        assert!(line.is_some_and(|l| l.contains("starting with the default")), "{bad}");
    }
    // The line reaches the command history once.
    let mut t = new_app();
    t.shell.load(Some("{oops"), None);
    let mut h = common::built(common::Opts::new().size(1920.0, 1080.0).app(t));
    h.run_steps(3);
    let lines = h.state().cad.session.log.iter().filter(|l| l.contains("The saved shell layout could not be read")).count();
    assert_eq!(lines, 1);
}

/// A stored tab the ribbon does not have is left out: its workspace opens on its first tab, and nothing else is lost.
#[test]
fn a_stored_tab_the_ribbon_does_not_have_opens_the_first() {
    use ecad_app::shell::Tab;
    let mut s = ShellState { workspace: Workspace::Terminals, grid: false, ..ShellState::default() };
    s.tabs.insert(Workspace::Terminals, Tab::TerminalList);
    s.tabs.insert(Workspace::Wiring, Tab::Cables);
    let stored = s.to_stored().replace("\"TerminalList\"", "\"NoSuchTab\"");
    assert!(stored.contains("NoSuchTab"));
    let (back, line) = ShellState::from_stored(Some(&stored));
    assert_eq!((back.workspace, back.tab(), back.tab_of(Workspace::Wiring), back.grid), (Workspace::Terminals, Tab::Strips, Tab::Cables, false));
    assert_eq!(line, None);
}

/// A window left on a tab that stands under another workspace opens on that tab there; one left elsewhere stays where it was.
#[test]
fn a_window_left_on_a_tab_opens_where_the_tab_stands() {
    use ecad_app::shell::Tab;
    let mut s = ShellState { workspace: Workspace::Terminals, ..ShellState::default() };
    s.tabs.insert(Workspace::Terminals, Tab::Connectors);
    s.tabs.insert(Workspace::Wiring, Tab::Cables);
    let (back, line) = ShellState::from_stored(Some(&s.to_stored()));
    assert_eq!((back.workspace, back.tab(), line), (Workspace::Wiring, Tab::Connectors, None));
    assert_eq!(back.tab_of(Workspace::Terminals), Tab::Strips);
    s.workspace = Workspace::Draw;
    let (back, _) = ShellState::from_stored(Some(&s.to_stored()));
    assert_eq!((back.workspace, back.tab_of(Workspace::Terminals), back.tab_of(Workspace::Wiring)), (Workspace::Draw, Tab::Strips, Tab::Cables));
}

#[test]
fn page_views_are_kept_for_32_projects() {
    let mut v = Views::default();
    for i in 0..40 {
        let p = v.open(&format!("p{i:02}"));
        p.pages.insert("page".into(), PageView { cx: 1.0, cy: 2.0, height: 3.0 });
    }
    assert_eq!(v.projects.len(), 32);
    assert!(!v.projects.contains_key("p00") && v.projects.contains_key("p39"), "the least recently opened go");
    v.open("p10");
    v.open("p40");
    assert!(v.projects.contains_key("p10"), "opened again: kept");
    let (back, line) = Views::from_stored(Some(&v.to_stored()));
    assert_eq!((back, line), (v, None));
    let (bad, line) = Views::from_stored(Some("{\"projects\": 5}"));
    assert!(bad.projects.is_empty() && line.is_some());
}

fn shell_harness() -> Harness<'static, App> {
    common::harness(common::Opts::new().size(1920.0, 1080.0).app(new_app()))
}

/// Ctrl and the workspace's number: its place in the switcher.
fn ctrl_workspace(h: &mut Harness<'static, App>, w: Workspace) {
    let numbers = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0];
    let i = Workspace::ALL.iter().position(|x| *x == w).unwrap_or_default();
    keys(h, Modifiers::COMMAND, numbers[i]);
    assert_eq!(h.state().shell_state().workspace, w, "Ctrl+{} is {w:?}", (i + 1) % 10);
}

/// The pointer over the middle of the main view.
fn over_page(h: &mut Harness<'static, App>) {
    let r = h.state().shell.slots.expect("laid out").main;
    h.event(Event::PointerMoved(r.center()));
    h.run_steps(2);
}

#[test]
fn workspaces_left_tabs_and_the_text_panel() {
    let mut h = shell_harness();
    assert_eq!(h.state().shell_state().workspace, Workspace::Draw);
    assert!(h.query_by_label("Device (A)").is_some(), "a schematic page's tools in Draw");
    let numbers = [Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num0, Key::Num1];
    for (i, k) in numbers.into_iter().enumerate() {
        keys(&mut h, Modifiers::COMMAND, k);
        let w = Workspace::ALL[(i + 1) % 10];
        assert_eq!(h.state().shell_state().workspace, w);
        assert_eq!(h.query_by_label("Device (A)").is_some(), w == Workspace::Draw, "{w:?}");
    }
    // Devices hosts the Device list; Library its browser; Publish Release and Print Book.
    ctrl_workspace(&mut h, Workspace::Devices);
    assert!(h.query_by_label(ecad_app::devices::panel::SEARCH).is_some(), "Devices ▸ the Device list");
    ctrl_workspace(&mut h, Workspace::Library);
    assert!(h.query_by_id(ecad_app::library::browser::SEARCH).is_some(), "Library ▸ the browser");
    ctrl_workspace(&mut h, Workspace::Release);
    assert!(h.state().dialogs.print_book.is_some());
    ctrl_workspace(&mut h, Workspace::Draw);

    // Each left tab shows today's content.
    assert!(h.query_by_label("Page 1: 1").is_some(), "Pages");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Devices);
    assert!(h.query_by_label(ecad_app::devices::panel::SEARCH).is_some(), "Devices");
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::History);
    assert!(h.state().card_is_open(ecad_app::shell::cards::Card::History));
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);

    // Ctrl+/ opens the Commands tab; a command typed there runs.
    assert!(h.query_by_label(developer::FIELD).is_none(), "closed by default");
    keys(&mut h, Modifiers::COMMAND, Key::Slash);
    assert!(h.query_by_label(developer::FIELD).is_some());
    let before = head(&mut h);
    h.get_by_label(developer::FIELD).click();
    h.event(Event::Text(r#"wire {"points":[[0,0],[40,0]]}"#.into()));
    h.run_steps(1);
    click(&mut h, "Run");
    assert_eq!(head(&mut h), before + 1, "one transaction from the Commands tab");
    keys(&mut h, Modifiers::COMMAND, Key::Slash);
    assert!(h.query_by_label(developer::FIELD).is_none(), "Ctrl+/ closes it");
}

#[test]
fn idle_letters_over_the_page_start_nothing() {
    let mut h = shell_harness();
    // L + Enter over the page does not start LINE.
    over_page(&mut h);
    h.event(Event::Text("L".into()));
    h.run_steps(1);
    keys(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.state().cad.session.running.is_none(), "idle typing is the shell's");
}

#[test]
fn group_keys_start_tools_over_the_page_but_not_while_a_field_has_focus() {
    let mut h = shell_harness();
    over_page(&mut h);
    keys(&mut h, Modifiers::NONE, Key::W);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("wire"), "W: Wire");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    // Draw's tools step (Wire is alone in its group until Branch and Jump exist).
    keys(&mut h, Modifiers::NONE, Key::D);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("line"), "D: Line");
    // Pressed again while Line runs: the next tool of the group.
    keys(&mut h, Modifiers::NONE, Key::D);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("pline"), "D again steps");
    // Later, with nothing running: the group's last-used tool.
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    keys(&mut h, Modifiers::NONE, Key::D);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("pline"), "the last used");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    // The search field has the keyboard: the letters are typed, no tool starts.
    h.get_by_label(ribbon::SEARCH).click();
    h.run_steps(2);
    for (letter, k) in [('V', Key::V), ('D', Key::D), ('T', Key::T), ('W', Key::W), ('C', Key::C)] {
        assert!(tool_strip::GROUPS.iter().any(|g| g.letter() == Some(letter)), "{letter} is a group key");
        h.event(Event::Text(letter.to_string()));
        h.key_press(k);
        h.run_steps(1);
    }
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_none(), "no tool while typing");
    assert_eq!(h.state().search.query, "VDTWC");
}

/// W always starts Wire: with Bridge the Wire group's last-used tool, and pressed again while Wire runs (it stays
/// Wire, never steps to Bridge).
#[test]
fn the_wire_key_always_starts_wire() {
    let mut h = shell_harness();
    over_page(&mut h);
    let gi = tool_strip::GROUPS.iter().position(|g| g.letter() == Some('W')).unwrap();
    let bridge = tool_strip::GROUPS[gi].tools().iter().position(|a| a.command == "bridge").unwrap();
    h.state_mut().shell.tools.last[gi] = bridge;
    keys(&mut h, Modifiers::NONE, Key::W);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("wire"), "W: Wire");
    keys(&mut h, Modifiers::NONE, Key::W);
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.clone()).as_deref(), Some("wire"), "W again: still Wire");
}

#[test]
fn nothing_from_the_old_panels_is_lost() {
    // Every tool's command is reachable from an action (`wheel_ui`); the developer
    // ones are in the Text panel.
    for t in tools::TOOLS.iter().filter(|t| t.group != tools::DEV_GROUP) {
        assert!(tools::covered(t), "{} ({})", t.label, t.id);
    }
    let mut h = shell_harness();
    // The Project panel header: file actions and popouts in the project menu.
    // (Settings is also the title bar's gear: the menu brings one more of it.)
    let publish = ecad_app::shell::Workspace::Release.label();
    let entries = [title_bar::NEW, title_bar::OPEN, title_bar::SAVE_AS, "Use as template", title_bar::CLOSE, publish, ecad_app::shell::SETTINGS];
    let before: Vec<usize> = entries.iter().map(|l| h.query_all_by_label(l).count()).collect();
    click(&mut h, title_bar::FILE_MENU);
    for (label, n) in entries.iter().zip(before) {
        assert_eq!(h.query_all_by_label(label).count(), n + 1, "project menu: {label}");
    }
    // One entry each: Settings holds Project info, the project's settings and Standards; a list is imported on the lists.
    for gone in ["Project info", "Project settings", "Revisions", "Standards", "Import a list…"] {
        assert!(h.query_by_label(gone).is_none(), "project menu: no {gone}");
    }
    // Print leads to Publish and Release to the revisions.
    use ecad_app::shell::{Tab, Workspace};
    for (label, tab) in [("Print…", Tab::Publish), (publish, Tab::Revisions)] {
        h.state_mut().set_workspace(Workspace::Devices);
        h.run_steps(3);
        if h.query_by_label("Print…").is_none() {
            click(&mut h, title_bar::FILE_MENU);
        }
        // The workspace tile has the name Release too: the menu's entry is the one under the title bar's File.
        let entry = h.query_all_by_label(label).min_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap();
        entry.click();
        h.run_steps(4);
        assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Release, tab), "File ▸ {label}");
        assert!(h.state().dialogs.print.is_none(), "no window opens");
    }
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(2);
    // The page tools, the panels and the inspector's tabs (the strip opens the panels; Checks is
    // the inspector's tab).
    // Reports and Print Book are the Project and Release workspaces.
    for label in [project_panel::NEW_PAGE, project_panel::NEW_FOLDER] {
        assert!(crate::common::has_key(&h, label), "Pages: {label}");
    }
    // The project's checks: F8, and Check ▸ Project. (Check is also a side panel's name.)
    h.key_press(Key::F8);
    h.run_steps(4);
    assert!(h.state().checks_shown(), "F8");
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.run_steps(4);
    let tab = h.query_all_by_role(egui::accesskit::Role::Tab).find(|n| n.accesskit_node().label().as_deref() == Some("Check"));
    tab.expect("Draw's Check tab").click();
    h.run_steps(4);
    assert!(h.query_by_label("Project (F8)").is_some(), "Check ▸ Project (F8)");
    // The panels: View ▸ Panels has every side panel of the workspace.
    click(&mut h, "View");
    let all: Vec<Card> = Card::ALL.into_iter().filter(|c| c.is_in(Workspace::Draw)).collect();
    let before: Vec<usize> = all.iter().map(|c| h.query_all_by_label(c.name()).count()).collect();
    click(&mut h, "Panels");
    for (card, n) in all.into_iter().zip(before) {
        assert!(h.query_all_by_label(card.name()).count() > n, "View ▸ Panels ▸ Panels: {card:?}");
    }
    click(&mut h, "Panels");
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Page);
    h.run_steps(3);
    assert!(h.query_by_label_contains(title_bar::CHECKS_PILL).is_some() && h.query_by_label_contains("Agent access").is_some());
    // The Developer fold: the Text panel's Commands tab.
    keys(&mut h, Modifiers::COMMAND, Key::Slash);
    // Agent access is in Settings, not on the Commands tab.
    assert!(h.query_by_label(ecad_app::agent::controls::AGENT_MODE).is_none(), "Agent access is in Settings");
    for label in [developer::FIELD, developer::DEBUGGER, developer::INSPECT, developer::PRIMITIVES] {
        assert!(h.query_by_label(label).is_some(), "Commands: {label}");
    }
    keys(&mut h, Modifiers::COMMAND, Key::Slash);
    // The Properties section: drawn in the right panel.
    let frames = h.state().props.lock().map(|p| p.frames).unwrap_or(0);
    assert!(frames > 0, "the ECAD properties are drawn");
    // Every tool of the strip's groups is a button on one of Draw's tabs.
    for g in tool_strip::GROUPS.iter().filter(|g| g.group.on_strip(false) && g.group != ecad_app::commands::actions::ToolGroup::Select) {
        for a in g.tools() {
            let run = ecad_app::commands::ribbon::Run::Action(a.id);
            let on = |t: &ecad_app::shell::Tab| {
                let groups = ecad_app::commands::ribbon::groups(Workspace::Draw, *t, Default::default());
                groups.iter().flat_map(|g| g.buttons).find(|b| b.run == run).map(|b| (*t, b.label))
            };
            let (tab, label) = Workspace::Draw.tabs().iter().find_map(on).unwrap_or_else(|| panic!("{} is on the ribbon", a.id));
            h.state_mut().shell.state.set_tab(tab);
            h.run_steps(3);
            assert!(h.query_all_by_label_contains(label).count() >= 1, "{tab:?} shows {label}");
        }
    }
}

#[test]
fn a_page_changed_elsewhere_gets_a_dot_without_a_rebuild_and_views_are_kept_per_page() {
    let mut h = shell_harness();
    ok(&mut h, r#"newpage {"title":"Two"}"#);
    ok(&mut h, r#"newpage {"title":"Three"}"#);
    let d = doc(&mut h);
    let (p1, p3) = (d.page_order()[0], d.page_order()[2]);
    // A device drawn on page 3 only.
    h.state_mut().show_page(p3).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"place {"symbol":"coil","at":[100,100]}"#);
    let coil = doc(&mut h).devices().keys().next().copied().expect("the coil");
    h.state_mut().show_page(p1).unwrap();
    h.run_steps(3);
    assert_eq!(active(&mut h), Some(p1));
    h.state_mut().panel.changed.clear();
    let (rebuilds, dots) = (h.state().panel.rebuilds, h.state().shell.counters.dots);
    // Its description changed by command while page 1 is shown: page 3's tag text changes.
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"description","value":"Pump"}}"#, coil.hex()));
    h.run_steps(2);
    assert_eq!(active(&mut h), Some(p1), "page 1 stays shown");
    assert_eq!(h.state().panel.changed, BTreeSet::from([p3]), "a dot on page 3");
    assert_eq!(h.state().panel.rebuilds, rebuilds, "the Pages rows are not rebuilt");
    assert!(h.state().shell.counters.dots > dots);
    // Nothing changes: the dots are not worked out again.
    let dots = h.state().shell.counters.dots;
    h.run_steps(5);
    assert_eq!(h.state().shell.counters.dots, dots, "no work while nothing changes");
    // Showing page 3 clears its dot.
    h.state_mut().show_page(p3).unwrap();
    h.run_steps(3);
    assert!(h.state().panel.changed.is_empty());

    // Per-page zoom: page 1's view comes back when it is shown again, and is in the stored views.
    h.state_mut().show_page(p1).unwrap();
    h.run_steps(3);
    let mut v = h.state().cad.session.state().unwrap().view();
    v.height *= 0.25;
    h.state_mut().cad.session.state_mut().unwrap().set_view(v);
    h.run_steps(2);
    h.state_mut().show_page(p3).unwrap();
    h.run_steps(3);
    h.state_mut().show_page(p1).unwrap();
    h.run_steps(3);
    let back = h.state().cad.session.state().unwrap().view();
    assert!((back.height - v.height).abs() < 1e-9 && back.center == v.center, "{back:?} vs {v:?}");
    let (_, views) = h.state_mut().shell.to_save();
    let (restored, line) = Views::from_stored(views.as_deref());
    assert!(line.is_none());
    assert!(restored.projects.values().any(|p| p.pages.get(&p1.hex()).is_some_and(|pv| (pv.height - v.height).abs() < 1e-9)));
}

/// The four workspaces at 1920 × 1080 on the demo project, for a person to compare with the
/// mock-up's screens (written only when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter
/// exists; nothing is asserted about the pictures).
#[test]
fn screenshots_of_the_four_workspaces() {
    let tmp = tempfile::Builder::new().prefix("ecad-038-shots-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut h = common::built(common::Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())).app(new_app()));
    h.run_steps(3);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let first = doc(&mut h).page_order()[0];
    h.state_mut().show_page(first).unwrap();
    h.run_steps(3);
    h.state_mut().zoom_to_drawing();
    h.run_steps(5);
    for (w, name) in [(Workspace::Draw, "draw"), (Workspace::Devices, "devices"), (Workspace::Library, "library"), (Workspace::Release, "publish")] {
        h.state_mut().set_workspace(w);
        h.run_steps(6);
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join(format!("038-{name}.png")));
    }
    // Draw's Place tab, the Text panel.
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Place);
    h.run_steps(3);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("038-place.png"));
    let centre = h.state().shell.slots.map(|s| s.main.center()).unwrap_or_default();
    h.event(Event::PointerMoved(centre));
    h.run_steps(3);
    h.state_mut().toggle_text_panel();
    h.run_steps(3);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("038-text-panel.png"));
    h.state_mut().toggle_text_panel();
}

// ---------------------------------------------------------------- keys, views and hover over hosted views

/// Del erases the selection while no command runs.
#[test]
fn delete_erases_the_selection() {
    let mut h = shell_harness();
    ok(&mut h, "line 0,0 40,0");
    // LINE asks for a next point: end it.
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    let drawn = |h: &Harness<'static, App>| {
        h.state()
            .cad
            .session
            .doc()
            .unwrap()
            .model
            .iter()
            .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
            .map(|e| e.handle)
            .collect::<Vec<_>>()
    };
    let lines = drawn(&h);
    assert_eq!(lines.len(), 1);
    h.state_mut().cad.session.set_selection(lines);
    h.run_steps(2);
    over_page(&mut h);
    keys(&mut h, Modifiers::NONE, Key::Delete);
    assert!(drawn(&h).is_empty(), "Del erased the selected line");
}

/// A go-to onto a page seen before keeps the go-to's view; a plain page switch
/// gets the page's stored view back.
#[test]
fn a_go_to_keeps_its_view_on_a_page_seen_before() {
    let mut h = shell_harness();
    ok(&mut h, r#"newpage {"title":"Two"}"#);
    let d = doc(&mut h);
    let (p1, p2) = (d.page_order()[0], d.page_order()[1]);
    h.state_mut().show_page(p2).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"place {"symbol":"coil","at":[100,100]}"#);
    let coil = doc(&mut h).devices().keys().next().copied().unwrap();
    let rep = doc(&mut h).representations_of(ecad_model::Subject::Device(coil)).next().unwrap().0;
    // Page 2 seen far from the coil, then page 1.
    let mut far = h.state().cad.session.state().unwrap().view();
    far.center = ecad_canvas::geom::Vec2::new(5000.0, 5000.0);
    h.state_mut().cad.session.state_mut().unwrap().set_view(far);
    h.run_steps(2);
    h.state_mut().panel_action(project_panel::Action::Open(p1));
    h.run_steps(3);
    assert_eq!(active(&mut h), Some(p1));
    // Go to the coil: page 2, centred on the coil, not where page 2 was left.
    h.state_mut().goto_symbol(rep).unwrap();
    h.run_steps(4);
    assert_eq!(active(&mut h), Some(p2));
    let v = h.state().cad.session.state().unwrap().view();
    assert!((v.center.x - 100.0).abs() < 50.0 && (v.center.y - 100.0).abs() < 50.0, "centred on the coil: {v:?}");
    // A plain switch away and back restores page 2's stored view (now the go-to's).
    h.state_mut().panel_action(project_panel::Action::Open(p1));
    h.run_steps(3);
    h.state_mut().panel_action(project_panel::Action::Open(p2));
    h.run_steps(3);
    let back = h.state().cad.session.state().unwrap().view();
    assert!((back.center.x - v.center.x).abs() < 1e-6 && (back.center.y - v.center.y).abs() < 1e-6, "{back:?} vs {v:?}");
}

/// ECAD's hover (and the zone) react only over the page shown, not over a
/// hosted view laid over the hidden page.
#[test]
fn hover_tooltips_stay_off_hosted_views() {
    let mut h = shell_harness();
    crate::pages::project_panel::fixture_p(&mut h);
    let supply = doc(&mut h).page_order()[0];
    h.state_mut().show_page(supply).unwrap();
    h.run_steps(3);
    let reference_end = |h: &mut Harness<'static, App>| {
        let at = crate::canvas::mouse::screen(h, 65.0, 5.0);
        crate::common::pointer_to(h, at);
        h.run_steps(3);
        h.state().hover_lines().map(|l| l.iter().map(|x| x.text.clone()).collect::<Vec<String>>())
    };
    assert!(reference_end(&mut h).is_some(), "Draw: the reference end is described");
    ctrl_workspace(&mut h, Workspace::Devices);
    h.state_mut().shell.lists = ecad_app::shell::ListsView::Reports;
    h.run_steps(3);
    assert!(reference_end(&mut h).is_none(), "Lists: no tooltip from the hidden page");
    let at = h.ctx.pointer_hover_pos().unwrap_or_default();
    let ctx = h.ctx.clone();
    assert!(h.state_mut().zone_under_cursor(&ctx).is_none(), "no zone from the hidden page at {at:?}");
}

/// Lists shows the Device list through `lists::show`, at the main view's
/// width; the left panel's Devices tab defers to it meanwhile.
#[test]
fn lists_shows_the_device_list_at_the_main_views_width() {
    let mut h = shell_harness();
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Devices);
    ctrl_workspace(&mut h, Workspace::Devices);
    assert_eq!(h.state().shell.lists, ecad_app::shell::ListsView::Devices);
    let main = h.state().shell.slots.unwrap().main;
    let filters: Vec<Rect> = h.query_all_by_label(ecad_app::devices::panel::SEARCH).map(|n| n.rect()).collect();
    assert_eq!(filters.len(), 1, "one Devices view");
    assert!(filters.iter().all(|r| main.contains(r.center())), "in the main view");
    assert!(
        h.state().shell.slots.unwrap().bodies[ecad_app::shell::cards::Card::Browser.index()].is_none(),
        "a table workspace has no navigation card"
    );
    assert!(h.state().dialogs.reports.as_ref().is_some_and(|r| r.hidden), "Reports is not drawn over it");
    ctrl_workspace(&mut h, Workspace::Terminals);
    assert_eq!(h.state().dialogs.reports.as_ref().map(|r| r.tab), Some(ecad_app::reports::panel::Tab::TerminalBlocks));
}
