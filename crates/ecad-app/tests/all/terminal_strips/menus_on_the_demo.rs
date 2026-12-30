//! "Terminals ▸ Strips" in `docs/user/terminal-strips.md`: the menus of a strip, a terminal and an accessory, and the ribbon's
//! group for each, on the demo.

use super::strip_tags_on_the_demo::{demo_page_with, terminals, wires};
use crate::canvas::mouse::{Deltas, shot};
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, greyed_in, press_in};
use ecad_app::shell::{ListsView, Workspace};
use ecad_app::terminal_strips::plan::{PlanRow, TerminalStripPlanView};
use ecad_electrical::terminal_strips::accessories::positions;
use ecad_model::DeviceId;
use egui::{Key, Modifiers, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

pub(super) fn view(h: &H) -> &TerminalStripPlanView {
    &h.state().dialogs.reports.as_ref().unwrap().connection_points
}

/// Terminals ▸ Strips on a strip of five feed-through terminals drawn on wires, and one spare after them.
pub(super) fn five(deltas: &Deltas) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h, _) = demo_page_with(Some(deltas.clone()));
    wires(&mut h, &[100, 120, 140, 160, 180].map(|x| [x, 110, x, 210]));
    let strip = terminals(&mut h, [90, 160], [190, 160], json!({}));
    h.state_mut().cad.run("strip", json!({"strip": strip.hex(), "offer": "6"})).unwrap();
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.run_steps(6);
    h.state_mut().show_plan(Some(strip));
    h.run_steps(6);
    (tmp, h, strip)
}

/// Pick the rows `is` says, as Ctrl+click does.
fn pick(h: &mut H, is: impl Fn(&PlanRow) -> bool) {
    let v = view(h);
    let keys: Vec<_> = v.table.view.visible_keys().into_iter().filter(|k| v.source.row(*k).is_some_and(&is)).collect();
    assert!(!keys.is_empty(), "a row to pick");
    h.state_mut().dialogs.reports.as_mut().unwrap().connection_points.table.selection.set(keys);
    h.run_steps(3);
}

pub(super) fn pick_terminals(h: &mut H, labels: &[&str]) {
    pick(h, |r| matches!(r, PlanRow::Block { row, .. } if labels.contains(&row.label.as_str())));
}

/// The row of a list whose name has `row` in it.
fn row_named<'a>(h: &'a H, row: &'a str) -> egui_kittest::Node<'a> {
    h.query_all_by_label_contains(row).rfind(|n| n.accesskit_node().role() == Role::Row).expect("the row")
}

/// Right-click the row whose name has `row` in it.
pub(super) fn open(h: &mut H, row: &str) {
    row_named(h, row).click_secondary();
    h.run_steps(4);
}

/// The open menu's item `item`: below the ribbon, which may have a button of the same name.
pub(super) fn item<'a>(h: &'a H, item: &'a str) -> egui_kittest::Node<'a> {
    let below = h.state().shell.slots.expect("laid out").ribbon.bottom();
    let found = h.query_all_by_label(item).rfind(|n| n.rect().top() > below && n.accesskit_node().role() == Role::Button);
    found.unwrap_or_else(|| panic!("{item} is on the menu"))
}

pub(super) fn choose(h: &mut H, row: &str, what: &str) {
    open(h, row);
    item(h, what).click();
    h.run_steps(8);
}

/// Whether `what` is greyed on the menu of `row`, and `why` is its reason.
pub(super) fn greyed(h: &mut H, row: &str, what: &str, why: &str) {
    open(h, row);
    assert!(item(h, what).accesskit_node().is_disabled(), "{row}: {what}");
    item(h, what).hover();
    h.run_steps(60);
    assert!(h.query_all_by_label_contains(why).next().is_some(), "{row}: {what} says \u{201c}{why}\u{201d}");
    h.key_press(Key::Escape);
    h.run_steps(4);
}

pub(super) fn labels(h: &mut H, strip: DeviceId) -> Vec<String> {
    positions(&doc(h), strip)
}

/// The accessories of the strip shown, as place and item.
fn accessories(h: &H) -> Vec<String> {
    let v = view(h);
    let rows = v.table.view.visible_keys().into_iter().filter_map(|k| v.source.row(k));
    rows.filter_map(|r| if let PlanRow::Gap { gap, acc, .. } = r { Some(format!("{gap} {acc}")) } else { None }).collect()
}

pub(super) fn undo(h: &mut H) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(6);
}

/// A terminal's menu adds before and after it, joins it to the next, and deletes, each in one undo step, and on every terminal
/// picked when it is opened on one of them.
#[test]
fn a_terminals_menu_edits_the_terminals_picked() {
    let (_tmp, mut h, strip) = five(&Deltas::default());
    let was = labels(&mut h, strip);
    let drawn = |h: &H, l: &str| {
        let v = view(h);
        v.table
            .view
            .visible_keys()
            .iter()
            .any(|k| matches!(v.source.row(*k), Some(PlanRow::Block { row, .. }) if row.label == l && row.connection_point.is_some()))
    };
    for (words, spare) in [("Add a terminal before", "2"), ("Add a terminal after", "3")] {
        let at = head(&mut h);
        choose(&mut h, ":2", words);
        assert_eq!((labels(&mut h, strip).len(), head(&mut h)), (was.len() + 1, at + 1), "{words}");
        assert!(!drawn(&h, spare), "{words}: {spare} is the new spare");
        undo(&mut h);
    }

    // On two of three picked, then on one that is not picked.
    pick_terminals(&mut h, &["1", "3"]);
    let at = head(&mut h);
    choose(&mut h, ":3", "Add a terminal before");
    assert_eq!((labels(&mut h, strip).len(), head(&mut h)), (was.len() + 2, at + 1));
    undo(&mut h);
    pick_terminals(&mut h, &["1", "3"]);
    choose(&mut h, ":3", "Jumper bar on the terminals picked");
    let bars = |h: &mut H| {
        let d = doc(h);
        let s = d.devices()[&strip].device_type.as_strip().unwrap();
        s.jumper_bars.values().map(|b| s.positions_of(b).text()).collect::<Vec<_>>()
    };
    assert_eq!(bars(&mut h), ["1, 3"]);
    pick_terminals(&mut h, &["1", "3"]);
    choose(&mut h, ":1", "Remove jumper bar");
    assert!(bars(&mut h).is_empty());
    choose(&mut h, ":4", "Jumper bar to the next terminal");
    assert_eq!(bars(&mut h), ["4-5"]);
    greyed(&mut h, ":4", "Jumper bar to the next terminal", "joins the two already");
    undo(&mut h);

    pick_terminals(&mut h, &["1", "2"]);
    let at = head(&mut h);
    choose(&mut h, ":2", "Delete");
    assert_eq!((labels(&mut h, strip).len(), head(&mut h)), (was.len() - 2, at + 1));
    undo(&mut h);
    pick_terminals(&mut h, &["1", "2"]);
    choose(&mut h, ":4", "Delete");
    assert_eq!(labels(&mut h, strip).len(), was.len() - 1, "a row that is not picked is worked on alone");
    undo(&mut h);

    choose(&mut h, ":3", "Go to its page");
    assert_eq!(h.state().shell.state.workspace, Workspace::Draw);
}

/// What does not apply to a terminal stays on its menu, greyed with the reason.
#[test]
fn a_terminals_menu_says_why_an_item_is_greyed() {
    let (_tmp, mut h, _) = five(&Deltas::default());
    greyed(&mut h, ":1", "Make it a level of the terminal before it", "No terminal comes before it");
    greyed(&mut h, ":2", "Remove jumper bar", "No jumper bar joins");
    greyed(&mut h, ":6", "Jumper bar to the next terminal", "No terminal comes after it");
    greyed(&mut h, ":6", "Swap top and bottom", "not on a page yet");
    greyed(&mut h, ":6", "Go to its page", "not on a page yet");
    pick_terminals(&mut h, &["2", "3"]);
    greyed(&mut h, ":3", "Go to its page", "Pick one");
}

/// Add an accessory opens the accessory menu where the row's menu stood, for every terminal picked; accessories of one kind
/// are deleted together, and those of several kinds are not.
#[test]
fn accessories_go_on_several_terminals_and_are_deleted_together() {
    let (_tmp, mut h, _) = five(&Deltas::default());
    pick_terminals(&mut h, &["2", "4"]);
    open(&mut h, ":4");
    let from = item(&h, "Add an accessory…").rect();
    item(&h, "Add an accessory…").click();
    h.run_steps(6);
    let at = head(&mut h);
    let partition = h.get_by_label("After 2, 4: partition");
    assert!(partition.rect().distance_to_pos(from.center()) < 300.0, "it opens at the row, not at the ribbon");
    partition.click();
    h.run_steps(6);
    assert_eq!((accessories(&h), head(&mut h)), (vec!["2 partition".to_string(), "4 partition".into()], at + 1));

    press_in(&mut h, "Accessory", "Add");
    h.get_by_label("At end: end stop").click();
    h.run_steps(6);
    pick(&mut h, |r| matches!(r, PlanRow::Gap { .. }));
    assert!(greyed_in(&h, "Accessory", "Delete"), "a partition and an end stop");
    pick(&mut h, |r| matches!(r, PlanRow::Gap { gap, .. } if gap != "end"));
    assert!(greyed_in(&h, "Terminal", "Delete"), "no terminal is picked");
    let at = head(&mut h);
    press_in(&mut h, "Accessory", "Delete");
    assert_eq!((accessories(&h), head(&mut h)), (vec!["end end_stop".to_string()], at + 1));
    choose(&mut h, "Accessory", "Delete");
    assert!(accessories(&h).is_empty());
}

/// A strip's menu adds a terminal at its end, goes to its page, opens Properties, copies it and deletes it; where it has no plan
/// page and no place on a panel, it says so.
#[test]
fn a_strips_menu_works_the_strip() {
    let (_tmp, mut h, strip) = five(&Deltas::default());
    let tag = format!("strip {}", ecad_electrical::devices::tags::tag_words(&doc(&mut h), strip));
    let row = h.query_all_by_role(Role::Row).filter_map(|n| n.accesskit_node().label()).find(|l| l.to_lowercase().contains(&tag.to_lowercase()));
    let row = row.expect("the strip's row");
    let was = labels(&mut h, strip);
    // The terminal picked before does not say where it goes.
    pick_terminals(&mut h, &["2"]);
    choose(&mut h, &row, "Add a terminal");
    let now = labels(&mut h, strip);
    assert_eq!((now.len(), now.last().map(String::as_str)), (was.len() + 1, Some("7")));
    greyed(&mut h, &row, "Go to its place on the panel", "not placed on a panel");

    choose(&mut h, &row, "Properties");
    assert!(h.state().card_is_open(ecad_app::shell::cards::Card::Device));

    let strips = |h: &mut H| doc(h).devices().values().filter(|d| d.device_type.as_strip().is_some()).count();
    let n = strips(&mut h);
    choose(&mut h, &row, "Duplicate");
    assert_eq!(strips(&mut h), n + 1);
    choose(&mut h, &row, "Delete");
    assert!(!doc(&mut h).devices().contains_key(&strip) && strips(&mut h) == n, "the strip clicked goes, not its copy");
}

/// Each group works its own list, whichever was clicked last; Del works the list clicked last.
#[test]
fn each_group_of_the_ribbon_works_its_own_list() {
    let (_tmp, mut h, strip) = five(&Deltas::default());
    assert!(greyed_in(&h, "Terminal", "Delete") && greyed_in(&h, "Accessory", "Delete"), "nothing is picked");
    let was = labels(&mut h, strip);
    pick_terminals(&mut h, &["2"]);
    h.state_mut().dialogs.reports.as_mut().unwrap().strips_focus = true;
    h.run_steps(3);
    press_in(&mut h, "Terminal", "Delete");
    assert_eq!(labels(&mut h, strip).len(), was.len() - 1, "the terminal, though the strips were clicked last");
    undo(&mut h);

    row_named(&h, ":2").click();
    h.run_steps(4);
    h.key_press(Key::Delete);
    h.run_steps(6);
    assert_eq!(labels(&mut h, strip).len(), was.len() - 1, "Del takes the terminal clicked");
    pick_terminals(&mut h, &["2"]);
    press_in(&mut h, "Strip", "Delete");
    assert!(!doc(&mut h).devices().contains_key(&strip), "the strip, though a terminal was clicked last");
}

/// The three menus and the ribbon, for a person to look at: written to `$ECAD_TESTER_SHOTS` only.
#[test]
fn the_pictures() {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let deltas = Deltas::default();
    let (_tmp, mut h, strip) = five(&deltas);
    h.state_mut().cad.run("accessory", json!({"strip": strip.hex(), "at": "3", "add": ["partition"]})).unwrap();
    h.state_mut().cad.run("jumperbar", json!({"strip": strip.hex(), "positions": "1-2"})).unwrap();
    h.run_steps(6);
    let tag = ecad_electrical::devices::tags::tag_words(&doc(&mut h), strip);
    let picture = |h: &H, name: &str| {
        shot(h, &deltas, &dir.join(name));
    };
    picture(&h, "ribbon.png");
    for (row, name) in [(":2", "terminal-menu.png"), (":6", "spare-menu.png"), ("Accessory", "accessory-menu.png")] {
        open(&mut h, row);
        picture(&h, name);
        h.key_press(Key::Escape);
        h.run_steps(4);
    }
    pick_terminals(&mut h, &["1", "2", "3"]);
    open(&mut h, ":2");
    picture(&h, "several-menu.png");
    item(&h, "Add an accessory…").click();
    h.run_steps(6);
    picture(&h, "add-an-accessory.png");
    h.key_press(Key::Escape);
    h.run_steps(4);
    let row = h.query_all_by_role(Role::Row).filter_map(|n| n.accesskit_node().label()).find(|l| l.contains(&tag)).unwrap();
    open(&mut h, &row);
    picture(&h, "strip-menu.png");
    h.key_press(Key::Escape);
    h.run_steps(4);
    h.state_mut().ribbon.open = Some("Terminal");
    h.run_steps(4);
    picture(&h, "terminal-panel.png");
    h.state_mut().ribbon.open = Some("Strip");
    h.run_steps(4);
    picture(&h, "strip-panel.png");
}
