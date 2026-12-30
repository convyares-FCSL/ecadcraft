//! "Terminals ▸ Strips" in `docs/user/terminal-strips.md`: the terminals of a strip as they are wired, on the demo.

use super::menus_on_the_demo::{choose, five, greyed, item, labels, pick_terminals, undo, view};
use super::strip_tags_on_the_demo::{demo_page_with, terminals, wires};
use crate::canvas::mouse::{Deltas, shot};
use crate::common::{get_by_key, has_key};
use crate::pages::project_panel::{doc, head};
use crate::reports::part_lines::type_into;
use crate::shell::on_the_demo::{H, from_panel};
use ecad_app::shell::ListsView;
use ecad_app::terminal_strips::plan::{LABEL, POSITION, PlanRow, RATING, TYPE};
use ecad_model::DeviceId;
use ecad_widgets::table::{ColumnId, TableSource as _, Words};
use egui::{Key, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

/// Terminals ▸ Strips on a strip of four terminals, each on a wire from a coil above to one below: a cable of 1.5 mm² on the
/// wires below 1 to 3, and the wire above 1 is 2.5 mm².
fn four(deltas: &Deltas) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h, _) = demo_page_with(Some(deltas.clone()));
    let xs = [100, 130, 160, 190];
    for x in xs {
        for y in [250, 80] {
            h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [x, y]})).unwrap();
        }
    }
    wires(&mut h, &xs.map(|x| [x, 245, x, 85]));
    let strip = terminals(&mut h, [90, 165], [200, 165], json!({}));
    let made = h.state_mut().cad.run("cableslash", json!({"from": [90, 115], "to": [170, 115], "tag": "-W92"})).unwrap();
    h.state_mut().cad.run("setprop", json!({"cable": made["cable"], "key": "cores", "value": "YSLY-JZ 7G1.5"})).unwrap();
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.run_steps(6);
    h.state_mut().show_plan(Some(strip));
    h.run_steps(6);
    let above = match view(&h).source.row((strip, 0)) {
        Some(PlanRow::Block { row, .. }) => row.side(1).iter().find_map(|c| c.conductor).expect("the wire above"),
        _ => panic!("terminal 1"),
    };
    h.state_mut().cad.run("setprop", json!({"wire": above.hex(), "key": "size", "value": "2.5"})).unwrap();
    h.run_steps(4);
    (tmp, h, strip)
}

/// What column `name` says of terminal `label`; of the columns with that heading, the one at `n`.
fn cell(h: &H, label: &str, name: &str, n: usize) -> String {
    let v = view(h);
    let is = |k: &_| matches!(v.source.row(*k), Some(PlanRow::Block { row, .. }) if row.label == label);
    let k = v.table.view.visible_keys().into_iter().find(is).expect("the terminal's row");
    let c = v.source.columns().iter().filter(|c| c.title == name).nth(n).expect("the column");
    v.source.cell(k, c.id).text(&Words::default()).into_owned()
}

/// The columns stand as a terminal is wired, with the size of the wire on each side, whichever side the cable is on.
#[test]
fn the_terminals_are_listed_as_they_are_wired_with_the_size_on_both_sides() {
    let (_tmp, mut h, strip) = four(&Deltas::default());
    let shown: Vec<String> = view(&h).source.columns().iter().filter(|c| !c.off).map(|c| c.title.to_string()).collect();
    let wired = [
        "Page",
        "From",
        "Cable",
        "Core",
        "Wire",
        "Size",
        "Terminal",
        "Terminal size",
        "Jumper bars, bridges",
        "Wire",
        "Size",
        "Core",
        "Cable",
        "To",
        "Level",
        "Terminal type",
        "Manufacturer Part No",
        "Accessory",
        "Checks",
    ];
    assert_eq!(shown[..wired.len()], wired);

    assert_eq!((cell(&h, "1", "Size", 0).as_str(), cell(&h, "1", "Size", 1).as_str()), ("2.5", "1.5"), "a wire's own size, and its cable's");
    assert_eq!(cell(&h, "2", "Size", 0), cell(&h, "4", "Size", 1), "two wires of one wire type");
    assert_eq!(cell(&h, "1", "Terminal size", 0), "", "nothing says it");
    h.state_mut().cad.run("strippart", json!({"strip": strip.hex(), "at": "2", "wire_sizes": "0.14-4"})).unwrap();
    h.run_steps(4);
    assert_eq!((cell(&h, "1", "Terminal size", 0).as_str(), cell(&h, "2", "Terminal size", 0).as_str()), ("", "0.14-4"));
}

/// Each terminal of `strip` and its type, in rail order.
fn types(h: &mut H, strip: DeviceId) -> Vec<String> {
    let at = ecad_electrical::terminal_strips::terminal_blocks::positions(&doc(h), strip);
    at.iter().map(|p| format!("{} {}", p.label, p.ty.type_word())).collect()
}

/// The labels of the terminals picked in the table.
fn picked(h: &H) -> Vec<String> {
    let v = view(h);
    let rows = v.table.view.visible_keys().into_iter().filter(|k| v.table.selection.contains(*k)).filter_map(|k| v.source.row(k));
    rows.filter_map(|r| if let PlanRow::Block { row, .. } = r { Some(row.label.clone()) } else { None }).collect()
}

/// Type `text` in the open cell.
fn type_in_cell(h: &mut H, name: &str, text: &str) {
    let cell = h.get_by_role_and_label(Role::TextInput, name);
    cell.focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    h.get_by_role_and_label(Role::TextInput, name).type_text(text);
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
}

/// Open the cell of terminal `label` in `col`, as a double click does.
fn edit_cell(h: &mut H, label: &str, col: ColumnId) -> bool {
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().connection_points;
    let is = |k: &_| matches!(v.source.row(*k), Some(PlanRow::Block { row, .. }) if row.label == label);
    let k = v.table.view.visible_keys().into_iter().find(is).expect("the terminal's row");
    v.table.selection.click(k);
    let started = v.table.start_edit(&v.source, k, col);
    h.run_steps(3);
    started
}

/// The number, the type and the level of the terminals picked change on their rows, each in one undo step, from the menu, the
/// ribbon and the cells alike; the terminals stay picked.
#[test]
fn the_terminals_picked_change_number_type_and_level_together() {
    let (_tmp, mut h, strip) = five(&Deltas::default());
    let was = types(&mut h, strip);
    pick_terminals(&mut h, &["2", "3", "6"]);
    let at = head(&mut h);
    choose(&mut h, ":3", "Change its type…");
    assert_eq!(picked(&h), ["2", "3", "6"], "the list is for all of them");
    h.query_all_by_label("Fuse terminal").last().expect("in the list").click();
    h.run_steps(8);
    assert_eq!(types(&mut h, strip), ["1 feed-through", "2 fuse", "3 fuse", "4 feed-through", "5 feed-through"]);
    assert_eq!((cell(&h, "6", "Terminal type", 0).as_str(), head(&mut h)), ("Fuse terminal", at + 1), "the spare too, in one step");
    assert_eq!(picked(&h), ["2", "3", "6"]);
    undo(&mut h);
    assert_eq!(types(&mut h, strip), was);

    // From the ribbon's panel: the number typed is the first one's, and the others count on.
    pick_terminals(&mut h, &["2", "3"]);
    from_panel(&mut h, "Terminal", "Change number");
    type_in_cell(&mut h, "Edit Terminal", "20");
    assert_eq!(labels(&mut h, strip), ["1", "4", "5", "6", "20", "21"]);
    assert_eq!(picked(&h), ["20", "21"], "the same terminals, where they are now");
    undo(&mut h);
    // A number another terminal has is refused in words, under the cell.
    pick_terminals(&mut h, &["2", "3"]);
    from_panel(&mut h, "Terminal", "Change number");
    type_in_cell(&mut h, "Edit Terminal", "4");
    assert!(view(&h).table.refusal.as_ref().is_some_and(|r| r.message.contains("already has a position 4")));

    // Two after the first are its levels, and are taken off again.
    pick_terminals(&mut h, &["2", "4"]);
    let at = head(&mut h);
    choose(&mut h, ":2", "Make it a level of the terminal before it");
    assert_eq!(types(&mut h, strip), ["1 x2", "2 x2", "3 feed-through"]);
    assert_eq!((cell(&h, "1", "Level", 0), head(&mut h)), ("1".to_string(), at + 1));
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().connection_points;
    let second = |k: &(DeviceId, u32)| matches!(v.source.row(*k), Some(PlanRow::Block { row, .. }) if row.level == 2);
    let keys: Vec<_> = v.table.view.visible_keys().into_iter().filter(second).collect();
    v.table.selection.set(keys);
    h.run_steps(3);
    from_panel(&mut h, "Terminal", "Promote");
    assert_eq!(types(&mut h, strip), was);
    pick_terminals(&mut h, &["1"]);
    greyed(&mut h, ":1", "Make it a level of the terminal before it", "No terminal comes before it");
}

/// Properties sets the same for the terminals picked, and has no box for what cannot be set.
#[test]
fn properties_sets_the_terminals_picked() {
    let (_tmp, mut h, strip) = five(&Deltas::default());
    let field = |k: &str| format!("ecad.project.detail.field.{k}");
    pick_terminals(&mut h, &["2", "3"]);
    assert!(h.query_by_label_contains("2 terminals").is_some(), "it says how many");
    assert!(!has_key(&h, &field("label")) && !has_key(&h, &field("rating")), "those are one terminal's");
    type_into(&mut h, &field("position"), "PE1");
    assert_eq!(labels(&mut h, strip), ["1", "4", "5", "6", "PE1", "PE2"]);
    undo(&mut h);

    let at = head(&mut h);
    pick_terminals(&mut h, &["2", "3"]);
    h.get_by_role_and_label(Role::Button, "Terminal type").click();
    h.run_steps(3);
    h.query_all_by_label("Fuse terminal").last().expect("in the list").click();
    h.run_steps(6);
    assert_eq!((types(&mut h, strip)[1..3].to_vec(), head(&mut h)), (vec!["2 fuse".to_string(), "3 fuse".to_string()], at + 1));
    pick_terminals(&mut h, &["2"]);
    type_into(&mut h, &field("rating"), "4 A");
    type_into(&mut h, &field("label"), "24V");
    let row = |h: &H| (cell(h, "2", "Rating", 0), cell(h, "2", "Label", 0));
    assert_eq!(row(&h), ("4 A".to_string(), "24V".to_string()));
    assert_eq!(get_by_key(&h, &field("position")).accesskit_node().value().as_deref(), Some("2"));

    // A fuse has no level to change, so there is no box; a feed-through has.
    let level = |h: &H| h.query_all_by_label("Level").any(|n| n.accesskit_node().role() == Role::Button);
    assert!(!level(&h));
    pick_terminals(&mut h, &["5"]);
    assert!(level(&h) && !has_key(&h, &field("rating")));
    h.query_all_by_label("Level").find(|n| n.accesskit_node().role() == Role::Button).unwrap().click();
    h.run_steps(3);
    item(&h, "Make it a level of the terminal before it").click();
    h.run_steps(6);
    assert_eq!(types(&mut h, strip).last().unwrap(), "4 x2");
}

/// Its own label and a fuse's rating are typed in the table once their columns are ticked; a terminal that is no fuse has no
/// box for a rating.
#[test]
fn label_and_rating_are_typed_in_the_table() {
    let (_tmp, mut h, strip) = five(&Deltas::default());
    h.state_mut().cad.run("stripposition", json!({"strip": strip.hex(), "edit": "type", "at": "2", "type": "FUSE"})).unwrap();
    h.run_steps(4);
    for name in ["Label", "Rating"] {
        h.query_all_by_label("Columns").last().expect("at the end of the headings").click();
        h.run_steps(4);
        h.query_all_by_label(name).last().expect("in the list of columns").click();
        h.run_steps(4);
        h.key_press(Key::Escape);
        h.run_steps(4);
    }
    assert!(edit_cell(&mut h, "2", RATING));
    type_in_cell(&mut h, "Edit Rating", "6,3A T");
    assert_eq!(cell(&h, "2", "Rating", 0), "6.3 A, T");
    assert!(edit_cell(&mut h, "2", LABEL));
    type_in_cell(&mut h, "Edit Label", "24V");
    assert_eq!(cell(&h, "2", "Label", 0), "24V");
    assert!(edit_cell(&mut h, "6", LABEL), "a spare's too");
    type_in_cell(&mut h, "Edit Label", "0V");
    assert_eq!(cell(&h, "6", "Label", 0), "0V");
    assert!(!edit_cell(&mut h, "3", RATING), "no fuse, no rating");
    assert_eq!(cell(&h, "3", "Label", 0), "", "one that has none of its own");

    // Typing in the terminal's own cell starts from its number, not from the label shown there.
    assert!(edit_cell(&mut h, "2", POSITION));
    assert_eq!(h.get_by_role_and_label(Role::TextInput, "Edit Terminal").accesskit_node().value().as_deref(), Some("2"));
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(edit_cell(&mut h, "6", TYPE));
}

/// Terminals \u{25b8} Strips for a person to look at: written to `$ECAD_TESTER_SHOTS` only.
#[test]
fn the_pictures() {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas = Deltas::default();
        let (_tmp, mut h, strip) = four(&deltas);
        h.set_size(egui::vec2(w, tall));
        h.state_mut().cad.run("stripposition", json!({"strip": strip.hex(), "edit": "type", "at": "4", "type": "FUSE"})).unwrap();
        h.state_mut().cad.run("strippart", json!({"strip": strip.hex(), "item": "feedthrough", "wire_sizes": "0.14-4"})).unwrap();
        h.run_steps(8);
        shot(&h, &deltas, &dir.join(format!("strips-{w}.png")));
        pick_terminals(&mut h, &["1", "2", "3"]);
        h.state_mut().open_card(ecad_app::shell::cards::Card::Device);
        h.run_steps(8);
        shot(&h, &deltas, &dir.join(format!("several-{w}.png")));
        from_panel(&mut h, "Terminal", "Change type");
        shot(&h, &deltas, &dir.join(format!("type-{w}.png")));
        h.key_press(Key::Escape);
        h.run_steps(4);
        pick_terminals(&mut h, &["4"]);
        shot(&h, &deltas, &dir.join(format!("one-{w}.png")));
    }
}
