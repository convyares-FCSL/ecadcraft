//! Each list has all there is of it in its workspace, on the demo (docs/user/reports.md, "Where the lists are"; docs/user/cables.md,
//! "The cable manager"; docs/user/wires.md, "The Wires table" and "The Wire types table"; docs/user/terminal-strips.md).

use ecad_app::shell::{ListsView, Workspace};
use ecad_model::objects::report::{CableColumn, WireColumn};
use ecad_widgets::table::{Cell, Column, ColumnId, TableSource};
use eframe::egui::accesskit::Role;
use eframe::egui::pos2;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

use crate::common::{get_by_key, run};
use crate::shell::on_the_demo::{H, button, demo};

fn lists(h: &mut H) -> &mut ecad_app::reports::panel::Reports {
    h.state_mut().dialogs.reports.as_mut().expect("the lists")
}

fn show(h: &mut H, list: ListsView) {
    h.state_mut().show_list(list);
    h.run_steps(8);
}

fn tick(h: &mut H, id: &str) {
    get_by_key(h, id).click();
    h.run_steps(4);
}

/// The column headed `title`.
fn column(cols: &[Column], title: &str) -> ColumnId {
    cols.iter().find(|c| c.title == title).unwrap_or_else(|| panic!("no column {title}")).id
}

#[test]
fn cables_not_drawn_are_left_out_of_the_list_and_its_file() {
    let (_tmp, mut h, _) = demo("one-home-cables");
    run(&mut h, "cablenew", json!({"tag": "-W77"}));
    show(&mut h, ListsView::Cables);
    let tags = |h: &mut H| -> Vec<String> {
        let v = &lists(h).cables;
        v.table.view.visible_keys().iter().map(|k| v.source.rows.text(*k, CableColumn::Tag.header())).collect()
    };
    assert!(tags(&mut h).contains(&"-W77".to_string()));
    tick(&mut h, ecad_app::cables::list::NOT_DRAWN);
    let left = tags(&mut h);
    assert!(!left.contains(&"-W77".to_string()) && left.contains(&"-W01".to_string()), "{left:?}");
    assert!(!lists(&mut h).cables.csv().contains("-W77"));
    tick(&mut h, ecad_app::cables::list::NOT_DRAWN);
    assert!(tags(&mut h).contains(&"-W77".to_string()));
    assert!(lists(&mut h).cables.csv().contains("-W77"));
}

#[test]
fn every_column_of_the_wire_and_the_cable_report_can_be_ticked_on_in_its_list() {
    let (_tmp, mut h, _) = demo("one-home-columns");
    show(&mut h, ListsView::Wires);
    let v = &lists(&mut h).wires;
    for c in [WireColumn::FromDevice, WireColumn::FromLocation, WireColumn::ToDevice, WireColumn::ToLocation, WireColumn::Cable, WireColumn::Core] {
        let col = column(v.source.columns(), c.header());
        let words = ecad_widgets::table::Words::default();
        let same = |k: &usize| match v.source.cell(*k, col) {
            Cell::NotApplicable => v.source.rows.get(*k, c.header()).is_some_and(|c| c.not_applicable),
            cell => cell.text(&words) == v.source.rows.text(*k, c.header()),
        };
        assert!(v.source.keys().iter().all(same), "{c:?} as the report has it");
        assert!(v.source.keys().iter().any(|k| !v.source.rows.text(*k, c.header()).is_empty()), "{c:?} is filled in");
        assert!(!v.table.columns_shown(&v.source).contains(&col), "{c:?} waits for its tick");
    }
    assert!(v.differs().is_none(), "the list as it opens is the page's");
    show(&mut h, ListsView::Cables);
    let v = &lists(&mut h).cables;
    let more = [
        CableColumn::FromLocation,
        CableColumn::ToLocation,
        CableColumn::PlannedFrom,
        CableColumn::PlannedTo,
        CableColumn::Spare,
        CableColumn::Shield,
        CableColumn::Manufacturer,
        CableColumn::Drawn,
    ];
    for c in more {
        let col = column(v.source.columns(), c.header());
        assert!(!v.table.columns_shown(&v.source).contains(&col), "{c:?} waits for its tick");
    }
    assert!(!v.csv().contains("Planned from"), "the file has the columns shown");
    assert!(v.differs().is_none(), "the list as it opens is the page's");
}

/// **Show reports** of the release check leads to the rows it counts.
#[test]
fn the_values_marked_lead_to_the_parts_list_with_those_rows_alone() {
    let (_tmp, mut h, _) = demo("one-home-marked");
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::ShowReports);
    h.run_steps(8);
    assert_eq!((h.state().shell.state.workspace, h.state().shell.lists), (Workspace::Devices, ListsView::Reports));
    let table = lists(&mut h).table().clone();
    let marked = table.rows.iter().filter(|r| r.iter().any(|c| c.flag.is_some())).count();
    let shown = lists(&mut h).list.parts.table.view.visible_keys().len();
    assert!(marked < table.rows.len(), "the demo has rows with nothing missing");
    assert_eq!(shown, marked);
}

#[test]
fn the_accessories_between_terminals_can_be_left_out() {
    let (_tmp, mut h, _) = demo("one-home-accessories");
    let x01 = crate::pages::project_panel::doc(&mut h).components_tagged("-X01")[0];
    run(&mut h, "accessory", json!({"strip": x01.hex(), "at": "start", "add": ["end_stop"]}));
    h.state_mut().show_plan(Some(x01));
    h.run_steps(8);
    let rows = |h: &mut H| lists(h).connection_points.table.view.visible_keys().len();
    let all = rows(&mut h);
    tick(&mut h, ecad_app::workspace::frame::ACCESSORIES);
    assert!(rows(&mut h) < all);
    tick(&mut h, ecad_app::workspace::frame::ACCESSORIES);
    assert_eq!(rows(&mut h), all);
}

#[test]
fn a_size_of_a_wire_type_says_how_many_metres_its_wires_take() {
    use ecad_app::settings::wire_types::{RUN_LENGTH, SIZE};
    let (_tmp, mut h, _) = demo("one-home-metres");
    run(&mut h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Trial wire", "fields": {"insulation": "pvc"}}));
    run(&mut h, "wiresize", json!({"wire_type": "Trial wire", "size": "4", "amps": 30}));
    let d = crate::pages::project_panel::doc(&mut h);
    let trial = ecad_electrical::styles::find(&d, &ecad_electrical::styles::wire::CATALOGUE, "Trial wire").unwrap().text();
    let mut wires = d.wires().keys().filter(|w| !ecad_model::connectivity::wiring::is_core(&d, **w) && d.cables_of(**w).is_empty());
    for length in [Some("3 m"), None] {
        let w = wires.next().expect("a wire in no cable").hex();
        for (key, value) in [("wire.type", Some(trial.as_str())), ("size", Some("4")), ("length", length)] {
            run(&mut h, "setprop", json!({"wire": w, "key": key, "value": value}));
        }
    }
    h.state_mut().open_wire_types();
    h.run_steps(4);
    h.state_mut().settings.wire_types.pick(ecad_model::StyleRef::parse(&trial));
    h.run_steps(8);
    let words = ecad_widgets::table::Words::default();
    let v = &h.state().settings.wire_types;
    let cell = |k: usize, col| v.sizes.cell(k, col).text(&words).to_string();
    let k = v.sizes.keys().iter().find(|k| cell(**k, SIZE).starts_with('4')).expect("the size of the two wires");
    assert_eq!(cell(*k, RUN_LENGTH), "3 + 1 without length");
}

#[test]
fn the_command_reports_shows_the_parts_list() {
    let (_tmp, mut h, _) = demo("one-home-command");
    h.state_mut().set_workspace(Workspace::Draw);
    run(&mut h, "reports", json!({}));
    h.run_steps(6);
    assert_eq!((h.state().shell.state.workspace, h.state().shell.lists), (Workspace::Devices, ListsView::Reports));
    assert!(button(&h, "BOM setup\u{2026}").rect().is_positive());
    assert!(h.query_by_label("REPORTS").is_none());
}

#[test]
fn an_item_is_deleted_from_its_rows_menu() {
    let (_tmp, mut h, _) = demo("one-home-delete");
    run(&mut h, "bomitem", json!({"description": "Touch-up paint"}));
    show(&mut h, ListsView::Reports);
    let row =
        |h: &H| h.query_all_by_role(Role::Row).find(|n| n.accesskit_node().label().is_some_and(|l| l.contains("Touch-up paint"))).map(|n| n.rect());
    let at = row(&h).expect("the item's row");
    super::own_order::menu(&mut h, pos2(at.left() + 120.0, at.center().y), "Delete item");
    assert!(row(&h).is_none());
}
