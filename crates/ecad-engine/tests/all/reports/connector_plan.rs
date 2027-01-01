//! The connector plan (docs/user/reports.md, "Connector plan"): a row for each pin, with what lands on the socket and on the
//! plug, spare pins included, for its page, its file and a release.

use std::sync::Arc;

use ecad_electrical::connectors::drawn;
use ecad_electrical::reports::kept::Listed;
use ecad_model::objects::report::CONNECTOR_PLAN;
use ecad_model::{ConnectionPointId, DeviceId, ReportId};
use serde_json::{Value, json};

use crate::common::{H, id, place};

/// Connector `tag` of four pins, both halves drawn at `at`.
fn connector(h: &mut H, tag: &str, at: (f64, f64)) -> DeviceId {
    let v = h.run("connector", json!({"halves": "both", "family": "plain", "pins": 4, "names": "numbers", "layout": "row", "at": [at.0, at.1]}));
    let c = id(&v.unwrap(), "device");
    h.run("setprop", json!({"device": DeviceId::hex(c), "key": "tag", "value": tag})).unwrap();
    c
}

/// Pin `pin` of `c`, on its socket or its plug.
fn pin(h: &mut H, c: DeviceId, socket: bool, pin: &str) -> ConnectionPointId {
    let d = drawn(&h.doc(), c);
    let half = if socket { &d.socket } else { &d.plug };
    half[pin][0]
}

/// A line 20 mm out from a pin, onto a coil when it has a tag to land on.
fn line_out(h: &mut H, t: ConnectionPointId, up: bool, onto: Option<&str>) -> Value {
    let page = h.first_page();
    let at = h.connection_point_pos(page, t);
    let far = (at.x, at.y + if up { 20.0 } else { -20.0 });
    let Some(tag) = onto else { return h.run("wire", json!({"points": [[at.x, at.y], [far.0, far.1]]})).unwrap() };
    // The coil's near end is where the line ends.
    let v = place(h, "coil", far);
    let k: DeviceId = id(&v, "device");
    h.run("setprop", json!({"device": k.hex(), "key": "tag", "value": tag})).unwrap();
    let doc = h.doc();
    let points: Vec<ConnectionPointId> = doc.connection_points_of(k).map(|(t, _)| t).collect();
    let ends: Vec<_> = points.into_iter().map(|t| h.connection_point_pos(page, t)).collect();
    let near = ends.iter().min_by(|a, b| (a.y - at.y).abs().total_cmp(&(b.y - at.y).abs())).unwrap();
    h.run("wire", json!({"points": [[at.x, at.y], [near.x, near.y]]})).unwrap()
}

fn listed(h: &mut H, id: ReportId) -> Arc<Listed> {
    let doc = h.doc();
    h.cfg(|p| p.reports().listed(&doc, id)).unwrap()
}

/// Each row's cells under `columns`.
fn cells(l: &Listed, columns: &[&str]) -> Vec<Vec<String>> {
    let at = |n: &str| l.table.headers.iter().position(|h| *h == n).unwrap_or_else(|| panic!("{n} in {:?}", l.table.headers));
    l.table.rows.iter().map(|r| columns.iter().map(|c| r[at(c)].text.clone()).collect()).collect()
}

#[test]
fn every_pin_has_a_row_with_what_lands_on_each_half() {
    let mut h = H::new(0x10_0501);
    let x = connector(&mut h, "X10", (200.0, 150.0));
    let (s1, p1, p3) = (pin(&mut h, x, true, "1"), pin(&mut h, x, false, "1"), pin(&mut h, x, false, "3"));
    line_out(&mut h, s1, true, Some("K1"));
    line_out(&mut h, p1, false, Some("K2"));
    line_out(&mut h, p3, false, None);
    let l = listed(&mut h, CONNECTOR_PLAN);
    let rows = cells(&l, &["Socket: from", "Pin", "Plug: to"]);
    assert_eq!(rows.iter().map(|r| r[1].as_str()).collect::<Vec<_>>(), ["-X10:1", "-X10:2", "-X10:3", "-X10:4"], "a pin with nothing on it too");
    assert!(rows[0][0].starts_with("-K01:") && rows[0][2].starts_with("-K02:"), "{rows:?}");
    assert_eq!([&rows[1][0], &rows[1][2]], ["", ""]);
    assert_eq!([&rows[2][0], &rows[2][2]], ["", "loose end"], "a line that lands nowhere is no blank");
    assert_eq!(l.headings.iter().map(|(i, c)| (*i, c.text.as_str())).collect::<Vec<_>>(), [(0, "-X10")]);
    let middle = l.table.headers.iter().position(|c| *c == "Pin").unwrap();
    assert_eq!(middle * 2 + 2, l.table.headers.len(), "the pin and its description are in the middle: {:?}", l.table.headers);
}

#[test]
fn a_place_has_the_connectors_with_either_half_there() {
    let mut h = H::new(0x10_0502);
    let (x, y) = (connector(&mut h, "X10", (100.0, 150.0)), connector(&mut h, "X11", (250.0, 150.0)));
    for (c, l) in [(x, "+CP1"), (y, "+CP2")] {
        h.run("setprop", json!({"device": c.hex(), "key": "location", "value": l})).unwrap();
    }
    h.run("setprop", json!({"device": y.hex(), "key": "location.socket", "value": "+CP1"})).unwrap();
    let made = h.run("newpage", json!({"new_report": {"copy": "Connector plan", "where": {"location": "+CP2"}}})).unwrap();
    let doc = h.doc();
    let of = doc.pages()[&id(&made, "page")].kind.report().unwrap();
    let pins = |l: &Listed| cells(l, &["Pin"]).concat();
    assert_eq!(pins(&listed(&mut h, of)), ["-X11:1", "-X11:2", "-X11:3", "-X11:4"]);
    h.run("report", json!({"report": of.hex(), "where": {"location": "+CP1"}})).unwrap();
    assert_eq!(pins(&listed(&mut h, of)).len(), 8, "-X11's socket is there");
}

#[test]
fn its_page_and_its_file_have_the_same_rows() {
    let mut h = H::new(0x10_0503);
    let x = connector(&mut h, "X10", (200.0, 150.0));
    let s1 = pin(&mut h, x, true, "1");
    line_out(&mut h, s1, true, Some("K1"));
    let made = h.run("newpage", json!({"report": "Connector plan"})).unwrap();
    let doc = h.doc();
    let page = id(&made, "page");
    let l = listed(&mut h, CONNECTOR_PLAN);
    let (name, file) = h.cfg(|p| ecad_electrical::releases::release::page_table(&doc, page, p.reports_with_pages())).unwrap();
    assert_eq!((name.as_ref(), file.rows.len()), ("Connector plan", 4));
    assert_eq!(file.headers[0], "Connector", "a file has no headings, so the connector is a column");
    let laid = h.cfg(|p| ecad_electrical::pages::generated::Laid::of(&doc, page, ecad_model::GenKind::Report, Some(p.reports_with_pages())));
    let from = cells(&l, &["Socket: from"])[0][0].clone();
    assert!(!from.is_empty() && laid.rows.iter().any(|r| r.cells.contains(&from)), "{from}");
}

/// A cable type's part is what its cables agree on; where they name different ones the row says so and names them.
#[test]
fn a_cable_type_says_when_its_cables_name_different_parts() {
    let mut h = H::new(0x10_0504);
    h.run("setstyle", json!({"catalogue": "cable", "new": true, "name": "Flex 4G1.5", "fields": {"size": "1.5", "core_colours": "BN,BK,GY,GNYE"}}))
        .unwrap();
    for (tag, manufacturer, supplier) in
        [("-W1", None, Some("Shop A")), ("-W2", Some("Copperline"), Some("shop a")), ("-W3", Some("Fieldbus Co"), None)]
    {
        h.run("cablenew", json!({"tag": tag, "manufacturer": manufacturer})).unwrap();
        h.run("cableedit", json!({"cable": tag, "set": {"cable_type": "Flex 4G1.5", "supplier": supplier}})).unwrap();
    }
    h.run("report", json!({"report": "Cable types", "columns": [{"field": "type"}, {"field": "manufacturer"}, {"field": "supplier"}]})).unwrap();
    let l = listed(&mut h, ecad_model::objects::report::CABLE_TYPES);
    let row = |l: &Listed| l.table.rows[0].iter().map(|c| c.text.clone()).collect::<Vec<_>>();
    assert_eq!(row(&l), ["Flex 4G1.5", "differ: Copperline, Fieldbus Co", "Shop A"]);
    h.run("cableedit", json!({"cable": "-W3", "set": {"manufacturer": "Copperline"}})).unwrap();
    assert_eq!(row(&listed(&mut h, ecad_model::objects::report::CABLE_TYPES))[1], "Copperline");
}
