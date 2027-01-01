//! From and To of a cable name the devices there, with or without a location (docs/user/reports.md, "Cable schedule"): on the page and
//! in the list on screen.

use ecad_electrical::pages::generated::Laid;
use ecad_electrical::reports::Table;
use ecad_model::{GenKind, PageId};
use serde_json::json;

use crate::common::{H, id};

/// The From and To cells of the first row of `t`.
fn ends(t: &Table) -> [String; 2] {
    ["From", "To"].map(|c| t.rows[0][t.headers.iter().position(|h| *h == c).unwrap_or_else(|| panic!("{c}: {:?}", t.headers))].text.clone())
}

/// The ends of -W1 between -X1 and -X2, as `page` and the list on screen have them.
fn shown(h: &mut H, page: PageId) -> [[String; 2]; 2] {
    let doc = h.doc();
    let laid = h.cfg(|p| Laid::of(&doc, page, GenKind::Report, Some(p.reports_with_pages())));
    let at = |name: &str| laid.cols.iter().position(|c| c.0 == name).unwrap();
    let printed = [at("From"), at("To")].map(|i| laid.rows.last().unwrap().cells[i].clone());
    [printed, ends(&h.cfg(|p| p.reports().cable_table()))]
}

#[test]
fn a_device_with_no_location_is_named_at_its_end() {
    let mut h = H::new(0x32_70);
    let tops = h.points_at(&[(0.0, 100.0), (10.0, 100.0)]);
    let feet = h.points_at(&[(0.0, 0.0), (10.0, 0.0)]);
    let device = |h: &mut H, t| h.doc().connection_points()[&t].device().unwrap().hex();
    let (top, foot) = (device(&mut h, tops[0]), device(&mut h, feet[0]));
    for (d, tag) in [(&top, "-X1"), (&foot, "-X2")] {
        h.run("setprop", json!({"device": d, "key": "tag", "value": tag})).unwrap();
    }
    for x in [0, 10] {
        h.run("wire", json!({"points": [[x, 100], [x, 0]]})).unwrap();
    }
    h.run("cableslash", json!({"from": [-5, 50], "to": [15, 50], "tag": "-W1"})).unwrap();
    let page: PageId = id(&h.run("newpage", json!({"report": "Cable schedule"})).unwrap(), "page");
    let both = |from: &str, to: &str| [[from.to_string(), to.to_string()], [from.to_string(), to.to_string()]];
    assert_eq!(shown(&mut h, page), both("-X01", "-X02"), "neither has a location");
    // One of them known: the other end stays named.
    h.run("setprop", json!({"device": top, "key": "location", "value": "+CP1"})).unwrap();
    assert_eq!(shown(&mut h, page), both("+CP1 -X01", "-X02"));
    h.run("setprop", json!({"device": foot, "key": "location", "value": "+JB1"})).unwrap();
    assert_eq!(shown(&mut h, page), both("+CP1 -X01", "+JB1 -X02"));
}
