//! The Checks rows of a panel from 3D: each says what it is about, goes when it is put right, stays away while it is ignored or turned
//! off, and an enclosure that took a drawing has none of the old way's rows.

use serde_json::{Value, json};

use super::{Panel, move_to, of};
use crate::common::H;

/// The row of `kind` can be ignored and put back, and the check turned off and on.
fn can_be_put_aside(p: &mut Panel, kind: &str) {
    let rows = p.rows(kind);
    assert_eq!(rows.len(), 1, "{kind}: {rows:?}");
    let finding = rows[0]["finding"].clone();
    let run = |h: &mut H, command: &str, params: Value| h.run(command, params).unwrap_or_else(|e| panic!("{kind}: {e}"));
    run(&mut p.h, "ignorecheck", json!({"finding": finding, "reason": "As built"}));
    assert!(p.rows(kind).is_empty(), "{kind} ignored");
    run(&mut p.h, "ignorecheck", json!({"finding": finding, "back": true}));
    assert_eq!(p.rows(kind).len(), 1);
    run(&mut p.h, "checkrule", json!({"check": kind, "on": "no"}));
    assert!(p.rows(kind).is_empty(), "{kind} off");
    run(&mut p.h, "checkrule", json!({"check": kind, "on": "inherit"}));
    assert_eq!(p.rows(kind).len(), 1);
}

fn move_in_ecad(p: &mut Panel, n: usize, x: f64) {
    let d = p.k[n];
    let by = x - p.x(d);
    p.h.run("panelmove", json!({"device": d, "by": [by, 0]})).unwrap();
}

#[test]
fn what_stands_elsewhere_than_in_3d_is_one_row_that_an_ignore_holds_for_those_things_only() {
    let (mut p, _) = Panel::linked("from3d-differs", 7301);
    let kind = "differs-from-3d";
    assert!(p.rows(kind).is_empty());
    move_in_ecad(&mut p, 0, 330.0);
    let said = p.which(kind);
    assert!(said[0].contains("(place)") && !said[0].contains("size"), "{said:?}");
    can_be_put_aside(&mut p, kind);

    // Ignored for the one device: another moved is another finding.
    let finding = p.rows(kind)[0]["finding"].clone();
    p.h.run("ignorecheck", json!({"finding": finding})).unwrap();
    move_in_ecad(&mut p, 0, 340.0);
    assert!(p.rows(kind).is_empty(), "the same device, still elsewhere");
    move_in_ecad(&mut p, 1, 260.0);
    assert_eq!(p.rows(kind).len(), 1);

    p.h.run("paneldetach", json!({"location": "+CP1"})).unwrap();
    assert!(p.rows(kind).is_empty(), "a detached panel is meant to differ");
    p.h.run("panelfollow", json!({"location": "+CP1"})).unwrap();
    assert_eq!(p.rows(kind).len(), 1);
    move_in_ecad(&mut p, 0, 100.0);
    move_in_ecad(&mut p, 1, 200.0);
    assert!(p.rows(kind).is_empty());
}

#[test]
fn a_device_resized_in_ecad_is_drawn_as_a_rectangle_and_both_rows_say_so() {
    let (mut p, _) = Panel::linked("from3d-picture", 7302);
    assert!(p.rows("picture-out-of-date").is_empty());
    let k1 = p.k[0];
    p.h.run("setprop", json!({"device": k1, "key": "size", "value": "54x90x75"})).unwrap();
    can_be_put_aside(&mut p, "picture-out-of-date");
    assert!(p.which("differs-from-3d")[0].contains("(size)"));
    // Only the depth: the picture is of the front.
    p.h.run("setprop", json!({"device": k1, "key": "size", "value": "45x90x95"})).unwrap();
    assert!(p.rows("picture-out-of-date").is_empty());
    assert!(p.which("differs-from-3d")[0].contains("(size)"));
    p.h.run("setprop", json!({"device": k1, "key": "size", "value": "45x90x75"})).unwrap();
    assert!(p.rows("differs-from-3d").is_empty());
}

#[test]
fn what_an_update_left_out_is_named_with_why_until_one_leaves_nothing_out() {
    let (mut p, d) = Panel::linked("from3d-leftout", 7303);
    let mut more = d.clone();
    more["left_out"] = json!([{"name": "Earth bar", "why": "no_device", "device": null}]);
    p.send(&more);
    assert!(p.rows("left-out-of-3d-update").is_empty(), "sent, and not taken yet");
    p.update().unwrap();
    let said = p.which("left-out-of-3d-update");
    assert!(said[0].contains("Earth bar (no device assigned)"), "{said:?}");
    can_be_put_aside(&mut p, "left-out-of-3d-update");
    p.send(&d);
    p.update().unwrap();
    assert!(p.rows("left-out-of-3d-update").is_empty());
}

#[test]
fn a_lost_view_can_be_put_aside_as_any_row() {
    let (mut p, _) = Panel::linked("from3d-lostrow", 7304);
    let doc = p.h.doc();
    let view = ecad_electrical::panel::footprint_of(&doc, p.k[0]).unwrap().place.in_3d.unwrap().shape.unwrap().picture.view;
    let path = p.path.clone();
    let Panel { h, dir, enclosure, k, .. } = p;
    crate::images::commands::close(h);
    crate::images::commands::break_asset(&path, &view, false);
    let mut p = Panel { h: crate::common::reopen(&path, 7404), dir, path, enclosure, k };
    can_be_put_aside(&mut p, "view-lost");
    for d in p.k {
        p.h.run("removefootprint", json!({"device": d})).unwrap();
    }
    assert!(p.rows("view-lost").is_empty(), "nothing shows it any more");
}

#[test]
fn two_devices_from_3d_one_clear_before_the_other_do_not_overlap() {
    let (mut p, mut d) = Panel::linked("from3d-depth", 7305);
    let k2 = p.k[1];
    // It hangs before -K1's lower edge, clear of the rail: seen from the front it covers it.
    let on = &mut of(&mut d, k2)["placement"];
    on["rail"] = Value::Null;
    on["at"] = json!([110.0, 530.0]);
    for (front, rows) in [(160.0, 0), (120.0, 1)] {
        of(&mut d, k2)["front"] = json!(front);
        p.send(&d);
        p.update().unwrap();
        let found = p.rows("footprint-overlap");
        assert_eq!(found.len(), rows, "its front {front} mm from the plate: {found:?}");
    }
}

#[test]
fn an_enclosure_that_took_a_drawing_has_none_of_the_old_ways_rows() {
    let mut p = Panel::new("from3d-oldway", 7306);
    let x = p.h.run("panelexport", json!({"location": "+CP1"})).unwrap()["exchange"].clone();
    let outline = json!([[20, 20], [60, 20], [60, 80], [20, 80]]);
    let map = json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": {"bytes": DXF.len()}, "built_from": x["fingerprint"], "enclosure": x["enclosure"]["id"],
        "sheet": {"name": "Panel", "size": [420, 297]},
        "views": [{"name": "Plate", "looks_at": "plate", "devices": [{"id": format!("cmp-{}", "0".repeat(31) + "7"),
            "enclosure": x["enclosure"]["id"], "location": x["enclosure"]["location"], "tag": "-K9", "outline": outline}]}]
    });
    p.h.run("underlay", json!({"location": "+CP1", "dxf": DXF, "map": map.to_string()})).unwrap();
    move_in_ecad(&mut p, 0, 330.0);
    let old = ["underlay-out-of-date", "underlay-unknown-device"];
    assert!(old.iter().all(|k| p.rows(k).len() == 1), "{:?}", old.map(|k| p.which(k)));

    let mut d = p.design();
    let k1 = p.k[0];
    move_to(&mut d, k1, 335.0);
    p.send(&d);
    p.update().unwrap();
    move_in_ecad(&mut p, 0, 350.0);
    assert!(old.iter().all(|k| p.rows(k).is_empty()), "{:?}", old.map(|k| p.which(k)));
    assert_eq!(p.rows("differs-from-3d").len(), 1);
}

const DXF: &str = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nVISIBLE\n10\n10\n20\n10\n11\n200\n21\n10\n0\nENDSEC\n0\nEOF\n";
