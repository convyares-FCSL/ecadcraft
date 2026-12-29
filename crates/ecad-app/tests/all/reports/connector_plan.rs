//! Terminals ▸ Connectors on the demo (docs/user/reports.md, "Connector plan"): every pin with what lands on its socket and its
//! plug, and the list put on its page. Also what Properties says beside the parts list. Pictures are written when
//! `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::reports::to_page::{Aspect, GO, NOTE, PUSH};
use ecad_app::shell::{ListsView, Tab, Workspace};
use ecad_electrical::connectors::drawn;
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::objects::report::{CONNECTOR_PLAN, ConnectorColumn};
use ecad_model::{ConnectionPointId, DeviceId, PageId, Pt};
use ecad_widgets::table::{ColumnId, Dir, TableSource as _};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

use super::orders::{click, demo_drawn, picture, run};
use crate::canvas::mouse::Deltas;
use crate::common::ById as _;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, ribbon};

/// The demo with -X20, a connector of six pins: a cable -W60 of three cores onto its socket, two wires and a line that lands on
/// nothing from its plug, and spare pins.
fn wired(deltas: &Deltas) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h) = demo_drawn(deltas);
    let page = run(&mut h, "newpage", json!({"title": "Pump plug"}))["page"].clone();
    run(&mut h, "openpage", json!({"page": page}));
    let at: PageId = PageId::parse(page.as_str().unwrap()).unwrap();
    let made =
        run(&mut h, "connector", json!({"halves": "both", "family": "plain", "pins": 6, "names": "numbers", "layout": "row", "at": [100, 150]}));
    let x = DeviceId::parse(made["device"].as_str().unwrap()).unwrap();
    run(&mut h, "setprop", json!({"device": x.hex(), "key": "tag", "value": "X20"}));
    run(&mut h, "setprop", json!({"device": x.hex(), "key": "location", "value": "+CP1"}));
    let place = |h: &mut H, t: ConnectionPointId| -> Pt {
        let d = doc(h);
        connection_point_positions(&d, at).into_iter().find(|(p, ..)| *p == t).map(|(_, _, p)| p).unwrap()
    };
    let half = |h: &mut H, socket: bool, pin: &str| {
        let d = drawn(&doc(h), x);
        if socket { d.socket[pin][0] } else { d.plug[pin][0] }
    };
    let mut ends = Vec::new();
    for (socket, pin, tag) in [(true, "1", "K21"), (true, "2", "K22"), (true, "3", "K23"), (false, "1", "K31"), (false, "2", "K32"), (false, "4", "")]
    {
        let t = half(&mut h, socket, pin);
        let from = place(&mut h, t);
        let away = if socket { 30.0 } else { -30.0 };
        let mut to = Pt { x: from.x, y: from.y + away };
        if !tag.is_empty() {
            let coil = run(&mut h, "place", json!({"symbol": "coil", "at": [to.x, to.y], "tag": tag}))["device"].clone();
            run(&mut h, "setprop", json!({"device": coil, "key": "location", "value": "+CP1"}));
            let coil = DeviceId::parse(coil.as_str().unwrap()).unwrap();
            let points: Vec<_> = doc(&mut h).connection_points_of(coil).map(|(t, _)| t).collect();
            let near = |p: &Pt| (p.y - from.y).abs();
            to = points.into_iter().map(|t| place(&mut h, t)).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap();
        }
        run(&mut h, "wire", json!({"points": [[from.x, from.y], [to.x, to.y]]}));
        ends.push((from, to));
    }
    let (first, last) = (ends[0].0, ends[2].0);
    let y = first.y + 10.0;
    run(&mut h, "cableslash", json!({"from": [first.x - 3.0, y], "to": [last.x + 3.0, y], "tag": "W60"}));
    run(&mut h, "cableedit", json!({"cable": "-W60", "set": {"cable_type": "H07RN-F 3G1.5"}}));
    h.state_mut().show_project_tab(ListsView::Connectors);
    h.run_steps(8);
    (tmp, h, x)
}

/// The text of each row shown, under column `c`.
fn shown(h: &H, c: ConnectorColumn) -> Vec<String> {
    use ecad_widgets::table::Words;
    let l = &h.state().dialogs.reports.as_ref().unwrap().connectors;
    let words = Words::default();
    l.table.view.visible_keys().into_iter().map(|k| l.source.cell(k, id(c)).text(&words).to_string()).collect()
}

fn id(c: ConnectorColumn) -> ColumnId {
    use ecad_model::Word as _;
    ColumnId(ConnectorColumn::ALL.iter().position(|x| *x == c).unwrap() as u16)
}

#[test]
fn every_pin_is_listed_with_both_its_halves_and_opens_where_it_is_drawn() {
    let (_tmp, mut h, x) = wired(&Deltas::default());
    assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Terminals, Tab::Connectors));
    let pins = shown(&h, ConnectorColumn::Pin);
    let at = |pin: &str| pins.iter().position(|p| p == pin).unwrap_or_else(|| panic!("{pin} in {pins:?}"));
    let (from, cable, to) = (shown(&h, ConnectorColumn::SocketFrom), shown(&h, ConnectorColumn::SocketCable), shown(&h, ConnectorColumn::PlugTo));
    assert!(from[at("-X20:1")].contains("-K21:") && to[at("-X20:1")].contains("-K31:"), "{from:?} {to:?}");
    assert_eq!(cable[at("-X20:1")], "-W60");
    assert_eq!((from[at("-X20:4")].as_str(), to[at("-X20:4")].as_str()), ("", "loose end"));
    assert_eq!((from[at("-X20:6")].as_str(), to[at("-X20:6")].as_str()), ("", ""), "a spare pin is listed");
    // The row picked is its connector in Properties, and goes to its drawing.
    let key = h.state().dialogs.reports.as_ref().unwrap().connectors.at.iter().position(|r| r.device == x).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().connectors.table.selection.set([key]);
    h.run_steps(4);
    assert_eq!(h.state().panel.devices.selected, Some(x));
    assert_eq!(h.get_by_id("ecad.props.device.tag").accesskit_node().value().as_deref(), Some("-X20"), "Properties has it");
    assert!(h.query_by_label("Select a row to see it here.").is_none());
    ribbon(&mut h, "Its page");
    let page = h.state().panel.active.unwrap();
    assert_eq!(doc(&mut h).pages()[&page].title.to_string(), "Pump plug");
}

#[test]
fn the_list_goes_to_its_page_and_update_page_changes_it() {
    let (_tmp, mut h, _) = wired(&Deltas::default());
    click(&mut h, PUSH);
    assert!(h.state().dialogs.to_page.is_none(), "nothing is chosen, so there is no box");
    let d = doc(&mut h);
    let page = *d.page_order().last().unwrap();
    assert_eq!(d.pages()[&page].kind.report(), Some(CONNECTOR_PLAN));
    h.state_mut().show_project_tab(ListsView::Connectors);
    h.run_steps(4);
    assert!(h.query_by_id(NOTE).is_none(), "the page shows the list as it is");
    let l = &mut h.state_mut().dialogs.reports.as_mut().unwrap().connectors;
    l.table.query = "w60".into();
    l.table.view.set_sort(&l.source, Some((id(ConnectorColumn::SocketFrom), Dir::Desc)));
    l.table.view.set_group(&l.source, None);
    h.run_steps(4);
    let pins = shown(&h, ConnectorColumn::Pin);
    assert_eq!(pins, ["-X20:3", "-X20:2", "-X20:1"]);
    let words = h.get_by_id(NOTE).accesskit_node().label().unwrap_or_default();
    assert!(words.ends_with("shows a different search, sort, group"), "{words}");
    click(&mut h, PUSH);
    let lines = h.state().dialogs.to_page.as_ref().unwrap().lines();
    assert_eq!(lines.iter().map(|l| l.0).collect::<Vec<_>>(), [Aspect::Search, Aspect::Sort, Aspect::Group]);
    click(&mut h, GO);
    let d = doc(&mut h);
    let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let listed = o.listed(&d, d.pages()[&page].kind.report().unwrap()).unwrap();
    let col = listed.table.headers.iter().position(|c| *c == "Pin").unwrap();
    assert_eq!(listed.table.rows.iter().map(|r| r[col].text.clone()).collect::<Vec<_>>(), pins);
    h.state_mut().show_project_tab(ListsView::Connectors);
    h.run_steps(4);
    assert!(h.query_by_id(NOTE).is_none(), "they agree");
}

/// Properties beside the parts list says how it is grouped and sorted now, not in general.
#[test]
fn the_card_beside_the_parts_list_says_its_grouping_and_sorting() {
    let (_tmp, mut h) = demo_drawn(&Deltas::default());
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    let says = |h: &H, words: [&str; 2]| words.iter().all(|w| h.query_all_by_label_contains(w).next().is_some());
    assert!(says(&h, ["Group by: Location", "Sort: Tags"]), "as it opens");
    let l = &mut h.state_mut().dialogs.reports.as_mut().unwrap().list.parts;
    l.set_group(Some(ecad_model::objects::report::PartColumn::Manufacturer));
    h.run_steps(8);
    let l = &mut h.state_mut().dialogs.reports.as_mut().unwrap().list.parts;
    let description = l.source.columns().iter().find(|c| c.title == "Description").unwrap().id;
    l.table.view.set_sort(&l.source, Some((description, Dir::Desc)));
    h.run_steps(4);
    assert!(says(&h, ["Group by: Manufacturer", "Sort: Description, reversed"]));
}

/// The pictures of the list, of its page and of its Properties.
#[test]
fn pictures_of_the_connector_plan() {
    let deltas = Deltas::default();
    let (_tmp, mut h, x) = wired(&deltas);
    let key = h.state().dialogs.reports.as_ref().unwrap().connectors.at.iter().position(|r| r.device == x).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().connectors.table.selection.set([key]);
    h.run_steps(6);
    picture(&h, &deltas, "connectors-list.png");
    click(&mut h, PUSH);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(20);
    picture(&h, &deltas, "connector-plan-page.png");
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    picture(&h, &deltas, "parts-list-card.png");
}
