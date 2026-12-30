//! A panel shows what Checks has on what it shows (docs/user/checks.md, "Where to see them"): on a page drawn with two
//! shorted terminals, a loose line and a lamp left open, no panel says there are no checks on something Checks has a row on.

use ecad_app::checks::column::CHECKS;
use ecad_app::shell::ListsView;
use ecad_app::shell::cards::Card;
use ecad_electrical::checks::{Kind, Object};
use ecad_model::{DeviceId, WireId};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, TableSource};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::joined::strip;
use super::miswired::Drawn;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::H;

/// The tone of a mark in a list's Checks column.
fn tone(cell: &Cell) -> Option<Tone> {
    if let Cell::Mark { tone, .. } = cell { Some(*tone) } else { None }
}

/// Every text on the screen that holds `words`.
fn reads(h: &H, words: &str) -> Vec<String> {
    let nodes = h.query_all_by(|n| n.label().is_some_and(|l| l.contains(words)) || n.value().is_some_and(|l| l.contains(words)));
    nodes.filter_map(|n| n.accesskit_node().label().or(n.accesskit_node().value())).collect()
}

/// Two terminals of strip -X… on L1 and L3, joined by a bar: an error in Checks.
fn shorted(tag: &str) -> (Drawn, DeviceId) {
    let mut d = Drawn::new(tag);
    let x = strip(&mut d, &[Some("L1"), Some("L3")]);
    d.run("jumperbar", json!({"strip": x, "positions": "1, 2"}));
    assert!(d.rows(Kind::JoinsPotentials).iter().any(|r| r.contains("jumper bar")));
    d.h.run_steps(4);
    (d, serde_json::from_value(x).unwrap())
}

/// The wires on terminals of strip `x`.
fn wires_on(d: &mut Drawn, x: DeviceId) -> Vec<WireId> {
    let m = doc(&mut d.h);
    m.connection_points_of(x).flat_map(|(t, _)| m.ends_at(t).iter().map(|(w, _)| *w).collect::<Vec<_>>()).collect()
}

/// The short is said, and nothing on the screen says there are no checks.
fn says_the_short(d: &Drawn, on: &str) {
    assert_eq!(reads(&d.h, "No checks on"), Vec::<String>::new(), "{on}");
    assert!(!reads(&d.h, "a short circuit").is_empty() || !reads(&d.h, "jumper bar joins").is_empty(), "{on} says the short");
}

#[test]
fn the_page_and_the_wire_drawn_on_it_say_the_short() {
    let (mut d, x) = shorted("every-page");
    crate::inspector::tabs::only(&mut d.h, Card::Checks);
    d.h.state_mut().cad.session.set_selection(Vec::new());
    d.h.run_steps(4);
    says_the_short(&d, "the page with nothing selected");
    for w in wires_on(&mut d, x) {
        let t = d.h.state_mut();
        let p = t.project().unwrap().clone();
        let handle = p
            .read(&mut t.cad.session, |p, _| {
                let page = p.active_page().unwrap();
                let (item, _) = ecad_model::connectivity::derive::route_on_page(p.ledger.document(), w, page).unwrap();
                p.pages[&page].map.item(item).unwrap()
            })
            .unwrap();
        t.cad.session.set_selection(vec![handle]);
        d.h.run_steps(4);
        says_the_short(&d, "a wire on a shorted terminal");
    }
}

#[test]
fn the_rows_of_the_lists_say_the_short() {
    let (mut d, x) = shorted("every-list");
    let wires = wires_on(&mut d, x);
    assert_eq!(wires.len(), 4);
    d.h.state_mut().open_reports();
    // The wire's panel, and its mark in the list.
    d.h.state_mut().show_list(ListsView::Wires);
    d.h.run_steps(6);
    for w in wires {
        let list = &mut d.h.state_mut().dialogs.reports.as_mut().unwrap().wires;
        let k = list.source.ids.iter().position(|i| *i == w).unwrap();
        list.table.selection.set([k]);
        assert_eq!(tone(&list.source.cell(k, CHECKS)), Some(Tone::Error), "the wire");
        d.h.run_steps(4);
        says_the_short(&d, "a wire's row");
    }
    // The strip, then each of its terminals.
    d.h.state_mut().show_list(ListsView::TerminalBlocks);
    d.h.run_steps(6);
    let r = d.h.state_mut().dialogs.reports.as_mut().unwrap();
    r.strip_list.table.selection.set([x]);
    r.strips_focus = true;
    d.h.run_steps(4);
    says_the_short(&d, "the strip's row");
    let r = d.h.state().dialogs.reports.as_ref().unwrap();
    assert_eq!(tone(&r.strip_list.source.cell(x, CHECKS)), Some(Tone::Error), "the strip");
    for i in 0..2 {
        let r = d.h.state_mut().dialogs.reports.as_mut().unwrap();
        assert_eq!(tone(&r.connection_points.source.cell((x, i), CHECKS)), Some(Tone::Error), "terminal {}", i + 1);
        r.strips_focus = false;
        r.connection_points.table.selection.set([(x, i)]);
        d.h.run_steps(4);
        says_the_short(&d, "a terminal's row");
    }
}

/// A lamp with a side open: its row in the device list says so.
#[test]
fn a_devices_row_says_what_checks_has_on_its_points() {
    let mut d = Drawn::new("every-device");
    let c: DeviceId = serde_json::from_value(d.place("lamp", "H77", [100.0, 200.0])["device"].clone()).unwrap();
    d.h.state_mut().show_list(ListsView::Devices);
    d.h.run_steps(4);
    d.h.state_mut().panel.devices.table.selection.set([c]);
    d.h.state_mut().panel.devices.selected = Some(c);
    d.h.run_steps(4);
    assert_eq!(reads(&d.h, "No checks on"), Vec::<String>::new());
    let kind = ecad_app::checks::kind_words(Kind::Unconnected);
    assert!(!reads(&d.h, &kind).is_empty(), "its open points");
}

/// Choosing which kinds the Checks screen lists changes nothing in the panels.
#[test]
fn a_kind_left_out_of_the_checks_screen_is_still_said_by_the_panels() {
    let (mut d, _) = shorted("every-hidden");
    crate::inspector::tabs::only(&mut d.h, Card::Checks);
    d.h.state_mut().panel.checks.hidden.insert(Kind::JoinsPotentials);
    d.h.state_mut().cad.session.set_selection(Vec::new());
    d.h.run_steps(4);
    says_the_short(&d, "the page");
}

/// A line free at both ends, or at one, is one row.
#[test]
fn a_loose_line_is_one_row() {
    let mut d = Drawn::new("every-loose");
    d.place("lamp", "H78", [100.0, 200.0]);
    for points in [[[150.0, 200.0], [180.0, 200.0]], [[100.0, 205.0], [100.0, 230.0]]] {
        let r: ecad_model::RouteId = serde_json::from_value(d.wire(&points)["route"].clone()).unwrap();
        let rows: Vec<_> = ecad_engine::checks::all(&doc(&mut d.h), 0.01).into_iter().filter(|c| c.object == Object::Route(r)).collect();
        assert_eq!(rows.len(), 1, "{rows:?}");
    }
}

/// The pictures of the panels, when `ECAD_TESTER_SHOTS` names a folder.
#[test]
fn every_panel_pictures() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let mut d = Drawn::pictured("every-pictures", deltas.clone());
    let x = strip(&mut d, &[Some("L1"), Some("L3")]);
    d.run("jumperbar", json!({"strip": x, "positions": "1, 2"}));
    d.place("lamp", "H77", [100.0, 200.0]);
    d.run("zoom", json!({"mode": "extents"}));
    crate::inspector::tabs::only(&mut d.h, Card::Checks);
    d.h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join("page.png"));
    let x: DeviceId = serde_json::from_value(x).unwrap();
    let w = wires_on(&mut d, x)[0];
    d.h.state_mut().open_reports();
    d.h.state_mut().show_list(ListsView::Wires);
    d.h.run_steps(8);
    let list = &mut d.h.state_mut().dialogs.reports.as_mut().unwrap().wires;
    let k = list.source.ids.iter().position(|i| *i == w).unwrap();
    list.table.selection.set([k]);
    d.h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join("wires.png"));
    d.h.state_mut().show_list(ListsView::Devices);
    d.h.run_steps(4);
    let c = doc(&mut d.h).components_tagged("-H77")[0];
    d.h.state_mut().panel.devices.table.selection.set([c]);
    d.h.state_mut().panel.devices.selected = Some(c);
    d.h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join("devices.png"));
}
