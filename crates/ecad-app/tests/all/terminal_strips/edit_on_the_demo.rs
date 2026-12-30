//! Terminals ▸ Strips on the demo: the ribbon makes a strip, and inserts, moves and deletes the terminal picked in the
//! table, leaving the picked row on the terminal that was edited.

use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, demo, from_panel, greyed_in_panel, press_in, ribbon, ribbon_greyed};
use ecad_app::shell::ListsView;
use ecad_app::terminal_strips::plan::PlanRow;
use ecad_electrical::terminal_strips::accessories::Acc;
use ecad_electrical::terminal_strips::terminal_blocks::positions;
use ecad_model::DeviceId;
use ecad_model::objects::devices::GapItem;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn view(h: &H) -> &ecad_app::terminal_strips::plan::TerminalStripPlanView {
    &h.state().dialogs.reports.as_ref().unwrap().connection_points
}

/// The label of the picked terminal.
fn picked(h: &H) -> Option<String> {
    match view(h).source.row(view(h).table.selection.cursor()?)? {
        PlanRow::Block { row, .. } => Some(row.label.clone()),
        PlanRow::Gap { .. } => None,
    }
}

fn pick(h: &mut H, is: impl Fn(&PlanRow) -> bool) {
    let key = view(h).table.view.visible_keys().into_iter().find(|k| view(h).source.row(*k).is_some_and(&is)).expect("a row");
    h.state_mut().dialogs.reports.as_mut().unwrap().connection_points.table.selection.set([key]);
    h.run_steps(3);
}

fn pick_label(h: &mut H, label: &str) {
    pick(h, |r| matches!(r, PlanRow::Block { row, .. } if row.label == label));
}

fn drawn(h: &mut H, c: DeviceId) -> Vec<String> {
    positions(&doc(h), c).into_iter().map(|p| p.label).collect()
}

/// The demo with a strip that has terminals 1 to 3 drawn, shown in Terminals ▸ Strips.
fn on_a_strip(tag: &str) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h, _) = demo(tag);
    let d = doc(&mut h);
    let strip = *d
        .devices()
        .iter()
        .filter(|(_, x)| x.device_type.as_strip().is_some())
        .map(|(c, _)| c)
        .find(|c| {
            let labels: Vec<String> = positions(&d, **c).into_iter().map(|p| p.label).collect();
            labels.len() > 3 && ["1", "2", "3"].iter().all(|l| labels.iter().any(|x| x == l))
        })
        .expect("a strip with terminals 1 to 3 drawn");
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.state_mut().show_plan(Some(strip));
    h.run_steps(6);
    (tmp, h, strip)
}

#[test]
fn the_ribbon_edits_the_picked_strip() {
    let (_tmp, mut h, strip) = on_a_strip("strip-edit");
    assert!(ribbon_greyed(&h, "Move up") && !ribbon_greyed(&h, "New strip"), "nothing is picked yet");

    let before = drawn(&mut h, strip);
    pick_label(&mut h, "2");
    let at = head(&mut h);
    press_in(&mut h, "Terminal", "Add");
    h.run_steps(4);
    assert_eq!(head(&mut h), at + 1, "one transaction");
    assert_eq!(picked(&h).as_deref(), Some("3"), "the new spare is picked");
    assert!(!drawn(&mut h, strip).contains(&"3".to_string()), "3 is the spare; the terminals after it count on");

    ribbon(&mut h, "Move up");
    h.run_steps(4);
    assert_eq!(picked(&h).as_deref(), Some("2"), "the picked row stays on the terminal moved");
    press_in(&mut h, "Terminal", "Delete");
    h.run_steps(4);
    assert_eq!(drawn(&mut h, strip), before, "the spare taken out again, every terminal has its number back");

    // An accessory picked in the table is deleted from its gap; no terminal goes.
    crate::pages::project_panel::ok(&mut h, &format!(r#"accessory {{"strip":"{}","at":"1","add":["partition"]}}"#, strip.hex()));
    h.run_steps(4);
    pick(&mut h, |r| matches!(r, PlanRow::Gap { gap, acc: Acc::Gap(GapItem::Partition), .. } if gap == "1"));
    assert!(ribbon_greyed(&h, "Move up"), "an accessory is not moved");
    press_in(&mut h, "Accessory", "Delete");
    h.run_steps(4);
    assert_eq!(drawn(&mut h, strip), before);
    assert!(!view(&h).table.view.visible_keys().iter().any(|k| matches!(view(&h).source.row(*k), Some(PlanRow::Gap { gap, .. }) if gap == "1")));

    // Renumber opens on this strip's terminals.
    ribbon(&mut h, "Renumber");
    h.run_steps(2);
    let dialog = h.state_mut().dialogs.renumber.take().expect("the Renumber dialog");
    assert_eq!(dialog.selection, vec![strip.hex()]);
    h.run_steps(2);

    ribbon(&mut h, "New strip");
    h.run_steps(4);
    let made = h.state().dialogs.reports.as_ref().unwrap().strip_list.selected().unwrap();
    assert!(made != strip && drawn(&mut h, made).is_empty(), "the new strip is picked");
    assert_eq!(view(&h).table.view.visible_keys().len(), 1, "it has one spare to start from");
}

/// Pick the first level of each terminal in `labels`, as Ctrl+click does.
fn pick_labels(h: &mut H, labels: &[&str]) {
    let keys: Vec<_> = view(h)
        .table
        .view
        .visible_keys()
        .into_iter()
        .filter(|k| matches!(view(h).source.row(*k), Some(PlanRow::Block { row, .. }) if row.level == 1 && labels.contains(&row.label.as_str())))
        .collect();
    assert_eq!(keys.len(), labels.len());
    h.state_mut().dialogs.reports.as_mut().unwrap().connection_points.table.selection.set(keys);
    h.run_steps(3);
}

/// The strip's jumper bars: number and positions.
fn bars(h: &mut H, c: DeviceId) -> Vec<(u32, String)> {
    let d = doc(h);
    let s = d.devices()[&c].device_type.as_strip().unwrap();
    s.jumper_bars.iter().map(|(n, j)| (*n, s.positions_of(j).text())).collect()
}

/// Jumper bar joins exactly the terminals picked, never one between them, and Remove jumper bar takes that jumper bar off again; each is
/// one transaction, and neither runs without the terminals it needs.
#[test]
fn jumper_bar_joins_the_picked_terminals_and_remove_takes_it_off() {
    let (_tmp, mut h, strip) = on_a_strip("strip-link");
    assert!(ribbon_greyed(&h, "Jumper bar") && greyed_in_panel(&mut h, "Terminal", "Remove jumper bar"), "nothing is picked yet");
    pick_labels(&mut h, &["1"]);
    assert!(ribbon_greyed(&h, "Jumper bar"), "one terminal joins nothing");

    let before = bars(&mut h, strip);
    pick_labels(&mut h, &["1", "3"]);
    let at = head(&mut h);
    ribbon(&mut h, "Jumper bar");
    assert_eq!(head(&mut h), at + 1, "one transaction");
    let made: Vec<String> = bars(&mut h, strip).into_iter().filter(|b| !before.contains(b)).map(|b| b.1).collect();
    assert_eq!(made, ["1, 3"], "2 was not picked");

    from_panel(&mut h, "Terminal", "Remove jumper bar");
    assert_eq!(head(&mut h), at + 2, "one transaction");
    assert_eq!(bars(&mut h, strip), before, "only the jumper bar on the terminals picked goes");
}

/// Accessory offers what goes after the picked terminal, then the strip's own menu, and places it in one transaction.
#[test]
fn accessory_goes_after_the_picked_terminal() {
    let (_tmp, mut h, strip) = on_a_strip("strip-accessory");
    pick_labels(&mut h, &["2"]);
    let at = head(&mut h);
    press_in(&mut h, "Accessory", "Add");
    h.get_by_label("At end: end plate");
    h.get_by_label("After 2: partition").click();
    h.run_steps(4);
    assert_eq!(head(&mut h), at + 1, "one transaction");
    assert!(h.query_by_label("After 2: partition").is_none(), "the menu closes");
    assert_eq!(picked(&h).as_deref(), Some("2"), "the terminal stays picked");
    pick(&mut h, |r| matches!(r, PlanRow::Gap { gap, acc: Acc::Gap(GapItem::Partition), .. } if gap == "2"));

    // A marker sits on the terminal and has no row to delete, so the menu takes it off again.
    let marked = |h: &mut H| doc(h).devices()[&strip].device_type.as_strip().unwrap().block("2").unwrap().marker;
    pick_labels(&mut h, &["2"]);
    let was = marked(&mut h);
    for now in [!was, was] {
        press_in(&mut h, "Accessory", "Add");
        h.get_by_label(if now { "Marker on 2" } else { "Remove the marker on 2" }).click();
        h.run_steps(4);
        assert_eq!(marked(&mut h), now);
    }
}

#[test]
fn a_jumper_bar_typed_on_a_level_goes_to_it_or_says_why_not() {
    let (_tmp, mut h, _) = super::strip_tags_on_the_demo::demo_page();
    super::strip_tags_on_the_demo::wires(&mut h, &[100, 130, 160].map(|x| [x, 110, x, 210]));
    let s = super::strip_tags_on_the_demo::terminals(&mut h, [90, 160], [170, 160], json!({"type": "LNPE", "level": "All"}));
    // A new bar on a level its terminals lack names nothing: refused with the reason, and none is made.
    for (typed, why) in [("1.4-3.4", "no level 4"), ("1, 2.4", "position 2 has no level 4"), ("1.1-1.4", "position 1 has no level 4")] {
        let said = h.state_mut().cad.run("jumperbar", json!({"strip": s, "positions": typed})).map_err(|e| e.to_string());
        assert!(said.as_ref().is_err_and(|e| e.contains(why)), "{typed}: {said:?}");
        assert!(bars(&mut h, s).is_empty(), "{typed}");
    }
    h.state_mut().cad.run("jumperbar", json!({"strip": s, "positions": "1-3"})).unwrap();
    let edit = |h: &mut H, what: &str, text: &str| {
        let said = h.state_mut().cad.run("jumperbar", json!({"jumper_bar": {"strip": s, "n": 1}, what: text})).map_err(|e| e.to_string());
        (said, bars(h, s)[0].1.clone())
    };
    // To a level by number or by name, and back to level 1 written out; with no level the bar keeps its own.
    for (typed, now) in [("1.2-3.2", "1.2-3.2"), ("1-2", "1.2-2.2"), ("1.PE-3.PE", "1.3-3.3"), ("1.1-3.1", "1-3"), ("1.2, 3.2", "1.2, 3.2")] {
        let (said, after) = edit(&mut h, "positions", typed);
        assert!(said.is_ok(), "{typed}: {said:?}");
        assert_eq!(after, now, "{typed}");
    }
    // What it can't do it says, and the bar is as it was.
    for (what, text, why) in
        [("positions", "1.4-3.4", "no level 4"), ("positions", "1, 2.4", "no level 4"), ("add", "2.1", "level 1"), ("remove", "3.1", "level 1")]
    {
        let (said, after) = edit(&mut h, what, text);
        assert!(said.as_ref().is_err_and(|e| e.contains(why)), "{what} {text}: {said:?}");
        assert_eq!(after, "1.2, 3.2", "{what} {text}");
    }
    let (said, after) = edit(&mut h, "add", "2.2");
    assert!(said.is_ok() && after == "1.2-3.2", "{said:?} {after}");
}

/// Show plan with Terminals not opened yet: the list shows the strip asked for, not its first.
#[test]
fn show_plan_opens_terminals_at_its_strip_the_first_time() {
    let (_tmp, mut h, _) = demo("strip-show-plan");
    let first = *doc(&mut h).devices().iter().find(|(_, x)| x.device_type.as_strip().is_some()).unwrap().0;
    // Another strip, after it in the list.
    h.state_mut().cad.run("ecadduplicate", serde_json::json!({"device": first.hex()})).unwrap();
    let tag = |d: &ecad_model::Document, c: DeviceId| ecad_electrical::devices::tags::tag_words(d, c);
    let d = doc(&mut h);
    let last = d.devices().iter().filter(|(_, x)| x.device_type.as_strip().is_some()).map(|(c, _)| *c).max_by_key(|c| tag(&d, *c)).unwrap();
    h.state_mut().show_plan(Some(last));
    h.run_steps(8);
    let r = h.state().dialogs.reports.as_ref().unwrap();
    assert_ne!(first, last);
    assert_eq!((r.strip_list.selected(), r.strip), (Some(last), Some(last)));
    assert!(r.strip_list.table.selection.keys().contains(&last), "its row is picked");
}
