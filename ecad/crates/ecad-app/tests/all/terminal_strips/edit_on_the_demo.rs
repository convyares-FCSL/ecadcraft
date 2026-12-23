//! Terminals ▸ Strips on the demo: the ribbon makes a strip, and inserts, moves and deletes the terminal picked in the
//! table, leaving the picked row on the terminal that was edited.

use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, demo, ribbon, ribbon_greyed};
use ecad_app::shell::ListsView;
use ecad_app::terminal_strips::plan::PlanRow;
use ecad_electrical::terminal_strips::accessories::Acc;
use ecad_electrical::terminal_strips::terminal_blocks::positions;
use ecad_model::DeviceId;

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

#[test]
fn the_ribbon_edits_the_picked_strip() {
    let (_tmp, mut h, _) = demo("strip-edit");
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
    assert!(ribbon_greyed(&h, "Move up") && !ribbon_greyed(&h, "New strip"), "nothing is picked yet");

    let before = drawn(&mut h, strip);
    pick_label(&mut h, "2");
    let at = head(&mut h);
    ribbon(&mut h, "Insert");
    h.run_steps(4);
    assert_eq!(head(&mut h), at + 1, "one transaction");
    assert_eq!(picked(&h).as_deref(), Some("3"), "the new spare is picked");
    assert!(!drawn(&mut h, strip).contains(&"3".to_string()), "3 is the spare; the terminals after it count on");

    ribbon(&mut h, "Move up");
    h.run_steps(4);
    assert_eq!(picked(&h).as_deref(), Some("2"), "the picked row stays on the terminal moved");
    ribbon(&mut h, "Delete");
    h.run_steps(4);
    assert_eq!(drawn(&mut h, strip), before, "the spare taken out again, every terminal has its number back");

    // An accessory picked in the table is deleted from its gap; no terminal goes.
    crate::pages::project_panel::ok(&mut h, &format!(r#"accessory {{"strip":"{}","at":"1","add":["partition"]}}"#, strip.hex()));
    h.run_steps(4);
    pick(&mut h, |r| matches!(r, PlanRow::Gap { gap, acc: Acc::Partition, .. } if gap == "1"));
    assert!(ribbon_greyed(&h, "Move up"), "an accessory is not moved");
    ribbon(&mut h, "Delete");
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
