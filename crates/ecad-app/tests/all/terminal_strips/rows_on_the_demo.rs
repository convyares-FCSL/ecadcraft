//! "Terminals ▸ Strips" in `docs/user/terminal-strips.md`: the terminals of a strip as they are wired, on the demo.

use super::strip_tags_on_the_demo::{demo_page_with, terminals, wires};
use crate::canvas::mouse::Deltas;
use crate::shell::on_the_demo::H;
use ecad_app::shell::ListsView;
use ecad_app::terminal_strips::plan::{PlanRow, TerminalStripPlanView};
use ecad_model::DeviceId;
use ecad_widgets::table::{TableSource as _, Words};
use serde_json::json;

fn view(h: &H) -> &TerminalStripPlanView {
    &h.state().dialogs.reports.as_ref().unwrap().connection_points
}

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
