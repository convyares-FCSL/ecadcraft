//! One connector pin drawn on two pages of the demo, as two branches that each drew it make it when they are merged:
//! with a wire of its own on each page it has a row at each drawing, naming both, and Go to opens that page; with one
//! wire or net it has none.

use ecad_app::checks::panel;
use ecad_electrical::checks::{Kind, Object};
use serde_json::json;

use super::miswired::Drawn;
use crate::pages::project_panel::doc;

/// The demo with pin 1 of -X90's socket drawn on one page by a branch and on another by main, each with a wire to a
/// relay's coil, the branch merged into main, then its mate, the plug's pin 1.
fn merged(tag: &str) -> (Drawn, [ecad_model::PageId; 2]) {
    let mut d = Drawn::new(tag);
    d.run("place", json!({"symbol": "pins", "tag": "X90", "pin": "2", "at": [100.0, 200.0]}));
    let x = doc(&mut d.h).components_tagged("-X90")[0];
    let pages = ["Option", "Main"].map(|title| {
        let before = doc(&mut d.h).page_order().to_vec();
        d.run("newpage", json!({"type": "schematic", "title": title}));
        doc(&mut d.h).page_order().iter().find(|p| !before.contains(p)).copied().unwrap()
    });
    let draw = |d: &mut Drawn, relay: &str, page: ecad_model::PageId| {
        d.h.state_mut().show_page(page).unwrap();
        d.h.run_steps(2);
        d.run("place", json!({"symbol": "pins", "device": x.hex(), "pin": "1", "at": [100.0, 200.0]}));
        d.place("coil", relay, [100.0, 180.0]);
        let m = doc(&mut d.h);
        let on = ecad_model::connectivity::derive::connection_point_positions(&m, page);
        let at = |label: &str| on.iter().find(|(t, _, _)| m.connection_points()[t].label.as_deref() == Some(label)).unwrap().2;
        let (pin, a1) = (at("1"), at("A1"));
        d.wire(&[[pin.x, pin.y], [a1.x, a1.y]]);
    };
    d.run("branch", json!({"name": "Option"}));
    draw(&mut d, "K91", pages[0]);
    d.run("switchbranch", json!({"branch": "main", "save": true}));
    draw(&mut d, "K92", pages[1]);
    let r = d.run("merge", json!({"from": "Option"}));
    assert_eq!(r["merged"], true, "{r}");
    d.h.run_steps(3);
    assert_eq!(d.rows(Kind::ConnectorPinTwoWires).len(), 2, "with no mate drawn, two nets");
    d.run("place", json!({"symbol": "pinp", "device": x.hex(), "pin": "1", "at": [200.0, 200.0]}));
    (d, pages)
}

#[test]
fn a_pin_on_two_pages_with_different_wires_is_a_row_at_each_that_go_to_opens() {
    let (mut d, pages) = merged("pin-two-wires");
    let rows = d.rows(Kind::ConnectorPinTwoWires);
    assert_eq!(rows.len(), 2, "one for each drawing: {rows:?}");
    let m = doc(&mut d.h);
    for p in pages {
        let number = ecad_electrical::references::cables::page_number(&m, p);
        assert!(rows.iter().all(|r| r.contains(":1 ") && r.contains(&number)), "both rows name page {number}: {rows:?}");
    }
    assert!(d.rows(Kind::ConnectorPinTwice).is_empty(), "said once");
    // Go to, from each row of the Checks list.
    d.h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    d.h.run_steps(3);
    let list: Vec<_> = d.h.state().panel.checks.rows().iter().filter(|r| r.check.kind == Kind::ConnectorPinTwoWires).cloned().collect();
    assert_eq!(list.len(), 2, "{list:?}");
    let mut opened = std::collections::BTreeSet::new();
    for r in &list {
        assert!(matches!(r.check.object, Object::ConnectionPoint(_)));
        crate::pages::project_panel::click(&mut d.h, &panel::row_label(r));
        d.h.run_steps(3);
        assert_eq!(d.h.state().panel.active, r.check.page);
        opened.extend(r.check.page);
    }
    assert_eq!(opened, pages.into_iter().collect());
}

/// The mate joins every drawing of the pin, so the two wires are one net through it: that is the fault, not the same wire.
/// Continued from page to page by arrows, they are one wire.
#[test]
fn a_pin_on_two_pages_with_one_net_has_no_row_until_the_net_is_cut() {
    let (mut d, pages) = merged("pin-one-net");
    for p in pages {
        d.h.state_mut().show_page(p).unwrap();
        d.h.run_steps(2);
        let m = doc(&mut d.h);
        // The socket's pin, on the left: on the second page its mate has the same label.
        let pin = ecad_model::connectivity::derive::connection_point_positions(&m, p)
            .iter()
            .filter(|(t, _, _)| m.connection_points()[t].label.as_deref() == Some("1"))
            .map(|(_, _, at)| *at)
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        d.run("place", json!({"symbol": "continuation", "at": [140.0, 200.0], "name": "PIN1"}));
        d.wire(&[[pin.x, pin.y], [140.0, pin.y], [140.0, 200.0]]);
    }
    assert!(d.rows(Kind::ConnectorPinTwoWires).is_empty(), "one net on both pages");
    assert!(d.rows(Kind::ConnectorPinTwice).is_empty(), "the same pin with the same net is fine");
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::ConnectorPinTwoWires).len(), 2, "cut, they are two wires again");
}

/// Two branches that each drew the pin on the same page: joined there by one wire, it is still one pin drawn twice.
#[test]
fn a_pin_twice_on_one_page_is_drawn_twice_whatever_its_wires() {
    let mut d = Drawn::new("pin-one-page");
    d.run("place", json!({"symbol": "pins", "tag": "X90", "pin": "2", "at": [40.0, 200.0]}));
    let x = doc(&mut d.h).components_tagged("-X90")[0];
    let page = d.h.state().panel.active.unwrap();
    // Where the drawings of pin 1 are, from left to right.
    let pins = |d: &mut Drawn| {
        let m = doc(&mut d.h);
        let on = ecad_model::connectivity::derive::connection_point_positions(&m, page);
        let mut v: Vec<_> =
            on.iter().filter(|(t, _, _)| m.connection_points()[t].label.as_deref() == Some("1")).map(|(t, _, at)| (*t, *at)).collect();
        v.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        v
    };
    let draw = |d: &mut Drawn, relay: &str, at: f64| {
        d.run("place", json!({"symbol": "pins", "device": x.hex(), "pin": "1", "at": [at, 200.0]}));
        d.place("coil", relay, [at, 180.0]);
        let pin = pins(d)[0].1;
        d.wire(&[[pin.x, pin.y], [at, pin.y], [at, 185.0]]);
    };
    d.run("branch", json!({"name": "Option"}));
    draw(&mut d, "K91", 100.0);
    d.run("switchbranch", json!({"branch": "main", "save": true}));
    draw(&mut d, "K92", 200.0);
    let r = d.run("merge", json!({"from": "Option"}));
    assert_eq!(r["merged"], true, "{r}");
    d.h.run_steps(3);
    assert_eq!(d.rows(Kind::ConnectorPinTwice).len(), 1, "a wire each");
    d.wire(&[[100.0, 185.0], [110.0, 185.0], [110.0, 190.0], [190.0, 190.0], [190.0, 185.0], [200.0, 185.0]]);
    let (m, drawn) = (doc(&mut d.h), pins(&mut d));
    let net = |i: usize| m.connectivity().net_of_connection_point(drawn[i].0);
    assert!(drawn.len() == 2 && net(0) == net(1), "one net: {drawn:?}");
    assert_eq!(d.rows(Kind::ConnectorPinTwice).len(), 1, "one wire between them");
    assert!(d.rows(Kind::ConnectorPinTwoWires).is_empty());
}
