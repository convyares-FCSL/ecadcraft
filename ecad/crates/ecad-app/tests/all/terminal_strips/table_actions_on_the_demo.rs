//! What a row of the Terminals table offers on the demo: joining a line that ends on nothing, and where a sheet starts.

use super::strip_tags_on_the_demo::{demo_page, terminals, wires};
use crate::canvas::mouse::doc;
use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use ecad_app::terminal_strips::plan::PlanRow;
use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::terminal_strips::strip_model::BlockRow;
use ecad_model::DeviceId;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

type H = Harness<'static, App>;

/// Terminals ▸ Strips showing `strip`.
fn show(h: &mut H, strip: DeviceId) {
    h.state_mut().show_project_tab(ListsView::TerminalBlocks);
    h.run_steps(6);
    h.state_mut().show_plan(Some(strip));
    h.run_steps(6);
}

/// The table's row of terminal `label` of the strip shown.
fn row(h: &H, strip: DeviceId, label: &str) -> BlockRow {
    let v = &h.state().dialogs.reports.as_ref().unwrap().connection_points;
    assert_eq!(h.state().dialogs.reports.as_ref().unwrap().strip, Some(strip));
    let row = v.table.view.visible_keys().into_iter().find_map(|k| match v.source.row(k) {
        Some(PlanRow::Block { row, .. }) if row.label == label => Some(BlockRow::clone(row)),
        _ => None,
    });
    row.expect("a row")
}

/// Join it joins a line that ends on another line at once; one that ends on nothing is shown, and the next click lands it.
#[test]
fn join_it_joins_an_open_line_or_waits_for_where_it_goes() {
    let (_tmp, mut h, page) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210], [200, 110, 200, 210]]);
    let strip = terminals(&mut h, [90, 160], [110, 160], json!({}));
    let far = terminals(&mut h, [190, 160], [210, 160], json!({}));
    // A line across the first one's top end that is not joined to it.
    h.state_mut().cad.run("wire", json!({"points": [[60, 210], [140, 210]], "join": false})).unwrap();
    show(&mut h, strip);
    assert_eq!(row(&h, strip, "1").open.len(), 2, "above and below the terminal");

    h.query_all_by_label("Join it").next().expect("the button of clamp 1").click();
    h.run_steps(6);
    let d = doc(&mut h);
    let on_a_line = |r: &ecad_model::Route| r.ends.iter().any(|e| matches!(e, ecad_model::RouteEnd::On { .. }));
    assert!(d.routes().values().any(on_a_line), "the line lands on the one it lay on");

    // The line below ends on nothing: its page shows and Connect waits for the point.
    show(&mut h, strip);
    assert_eq!(row(&h, strip, "1").open.len(), 1);
    h.query_all_by_label("Join it").next().expect("the button of clamp 2").click();
    h.run_steps(6);
    assert!(h.state().cad.session.running.is_some(), "waiting for the connection point");
    let side = d.connection_points_of(far).find(|(t, _)| d.routes_at(*t).next().is_none()).expect("a side with no line").0;
    let to = ecad_model::connectivity::derive::connection_point_position(&d, page, side).unwrap();
    h.state_mut().cad.session.input(Input::Point(Vec2::new(to.x, to.y))).unwrap();
    h.state_mut().cad.session.cancel();
    h.run_steps(4);
    show(&mut h, strip);
    assert_eq!(row(&h, strip, "1").open.len(), 0);
}

/// A right-click on a terminal starts a new sheet of its plan there, and takes it back.
#[test]
fn a_terminals_menu_starts_a_new_sheet_of_the_plan() {
    let (_tmp, mut h, _) = demo_page();
    wires(&mut h, &[[100, 110, 100, 210]]);
    let strip = terminals(&mut h, [90, 160], [110, 160], json!({}));
    h.state_mut().cad.run("strip", json!({"strip": strip.hex(), "offer": "4"})).unwrap();
    show(&mut h, strip);
    let pick = |h: &mut H, item: &str| {
        h.query_all_by_label_contains(":3").next().expect("the terminal's row").click_secondary();
        h.run_steps(4);
        h.get_by_label(item).click();
        h.run_steps(8);
    };
    pick(&mut h, "Start a new sheet of the plan here");
    assert!(row(&h, strip, "3").new_sheet);
    pick(&mut h, "No new sheet of the plan here");
    assert!(!row(&h, strip, "3").new_sheet);
}
