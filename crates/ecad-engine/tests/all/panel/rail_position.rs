//! Where the rail is on a device: a front that is not clipped at its middle, on a rail across and upright, turned, moved with its rail, closed up, and
//! as the depth view and the 3D export have it.

use ecad_electrical::panel::geometry::Rect;
use ecad_electrical::panel::{footprint_area, footprint_of};
use ecad_model::objects::panel::FacePt;
use ecad_model::{DeviceId, PanelItemId};
use serde_json::{Value, json};

use super::forms::{Panel, panel};
use crate::common::id;

fn set(t: &mut Panel, d: DeviceId, key: &str, value: Value) {
    t.h.run("setprop", json!({"device": d.hex(), "key": key, "value": value})).unwrap();
    t.h.check();
}

fn area(t: &mut Panel, d: DeviceId) -> Rect {
    let doc = t.h.doc();
    footprint_area(&doc, &footprint_of(&doc, d).unwrap())
}

/// The bottom and the top of its front.
fn up(t: &mut Panel, d: DeviceId) -> (f64, f64) {
    let r = area(t, d);
    (r.y0, r.y1)
}

/// The left and the right of its front.
fn across(t: &mut Panel, d: DeviceId) -> (f64, f64) {
    let r = area(t, d);
    (r.x0, r.x1)
}

fn stored(t: &mut Panel, d: DeviceId) -> FacePt {
    footprint_of(&t.h.doc(), d).unwrap().place.at
}

fn rail(t: &mut Panel, axis: &str) -> PanelItemId {
    id(&t.h.run("rail", json!({"location": "+CP1", "from": [100, 300], "length": 300, "axis": axis})).unwrap(), "item")
}

fn put(t: &mut Panel, d: DeviceId, at: [f64; 2], rail: PanelItemId, turn: u32) {
    let page = t.page.hex();
    t.h.run("placefootprint", json!({"device": d.hex(), "page": page, "at": at, "rail": rail, "turn": turn.to_string()})).unwrap();
    t.h.check();
}

/// 45 x 90 in the fixture, its rail 30 above its lower edge.
const AT: f64 = 30.0;

#[test]
fn a_front_stands_on_its_rail_where_it_says_and_nothing_is_stored_anew() {
    let mut t = panel();
    let d = t.k[0];
    let r = rail(&mut t, "horizontal");
    put(&mut t, d, [200.0, 300.0], r, 0);
    assert_eq!(up(&mut t, d), (255.0, 345.0), "blank: its middle");
    let before = stored(&mut t, d);
    set(&mut t, d, "rail_at", json!("30"));
    assert_eq!(up(&mut t, d), (300.0 - AT, 300.0 + 90.0 - AT));
    assert_eq!((stored(&mut t, d), across(&mut t, d)), (before, (177.5, 222.5)));
    // Half a turn, and its lower edge is at the top.
    t.h.run("panelrotate", json!({"device": d.hex()})).unwrap();
    t.h.run("panelrotate", json!({"device": d.hex()})).unwrap();
    assert_eq!(up(&mut t, d), (300.0 - 90.0 + AT, 300.0 + AT));
    set(&mut t, d, "rail_at", Value::Null);
    assert_eq!(up(&mut t, d), (255.0, 345.0));
}

#[test]
fn it_stands_on_an_upright_rail_and_turns_with_it() {
    let mut t = panel();
    let (d, other) = (t.k[0], t.k[1]);
    for d in [d, other] {
        set(&mut t, d, "rail_at", json!("30"));
    }
    let r = rail(&mut t, "vertical");
    put(&mut t, d, [100.0, 400.0], r, 90);
    put(&mut t, other, [100.0, 500.0], r, 270);
    // Anticlockwise once its top is at the left and its lower edge at the right; the other way round it is at the left.
    assert_eq!(across(&mut t, d), (100.0 - 90.0 + AT, 100.0 + AT));
    assert_eq!(across(&mut t, other), (100.0 - AT, 100.0 + 90.0 - AT));
    let r2 = rail(&mut t, "horizontal");
    let k = t.k[2];
    set(&mut t, k, "rail_at", json!("30"));
    put(&mut t, k, [200.0, 300.0], r2, 0);
    t.h.run("panelrotate", json!({"item": r2})).unwrap();
    t.h.check();
    let place = footprint_of(&t.h.doc(), k).unwrap().place;
    assert_eq!(place.rail, Some(r2), "it is still on the rail that turned");
    let (x0, x1) = across(&mut t, k);
    assert!((x0 - (100.0 - 90.0 + AT)).abs() < 1e-6 && (x1 - (100.0 + AT)).abs() < 1e-6, "{x0} {x1}");
}

#[test]
fn it_goes_with_its_rail_slides_along_it_and_closes_up() {
    let mut t = panel();
    let (a, b) = (t.k[0], t.k[1]);
    set(&mut t, a, "rail_at", json!("30"));
    let r = rail(&mut t, "horizontal");
    put(&mut t, a, [150.0, 300.0], r, 0);
    put(&mut t, b, [260.0, 300.0], r, 0);
    t.h.run("closeup", json!({"item": r})).unwrap();
    t.h.check();
    assert_eq!(across(&mut t, a).1, across(&mut t, b).0, "side by side, each at its own height");
    assert_eq!((up(&mut t, a).0, up(&mut t, b).0), (270.0, 255.0));
    t.h.run("panelmove", json!({"item": r, "by": [0, 50]})).unwrap();
    assert_eq!((up(&mut t, a).0, up(&mut t, b).0), (320.0, 305.0));
    t.h.run("panelmove", json!({"device": a.hex(), "by": [-10, 0]})).unwrap();
    assert_eq!(up(&mut t, a).0, 320.0);
    // Off the rail it lands where it is let go, and stays there when the value goes.
    t.h.run("panelmove", json!({"device": a.hex(), "by": [0, 200]})).unwrap();
    assert_eq!(footprint_of(&t.h.doc(), a).unwrap().place.rail, None);
    assert_eq!(up(&mut t, a).0, 520.0);
    set(&mut t, a, "rail_at", Value::Null);
    assert_eq!(up(&mut t, a).0, 520.0);
    // With its rail deleted it stays where it was seen.
    set(&mut t, b, "rail_at", json!("30"));
    let seen = up(&mut t, b);
    t.h.run("deletepanelitem", json!({"item": r})).unwrap();
    t.h.check();
    assert_eq!(up(&mut t, b), seen);
}

#[test]
fn the_symbols_value_moves_every_device_of_it_that_says_nothing() {
    let mut t = panel();
    let point = |k: &str, y: i32| json!({"key": k, "label": k, "at": [0, y]});
    let symbol = |panel: Value| {
        json!({"name": "Breaker", "key": "clip1", "graphics": [{"kind": "line", "a": [0, 5], "b": [0, -5]}], "points": [point("1", 5), point("2", -5)],
            "slots": [{"text": "tag", "at": [-5, 0]}], "defaults": {"prefix": "F", "join": "device"}, "panel": panel})
    };
    let side = |rail_at: Value| json!({"size": {"width": 18, "height": 90, "depth": 70}, "mounting": "rail", "rail_at": rail_at});
    t.h.run("symbolnew", symbol(json!({"size": {"width": 18, "height": 90, "depth": 70}, "mounting": "rail"}))).unwrap();
    let schematic = t.h.doc().page_order()[0];
    t.h.activate(schematic);
    let two = [60, 90].map(|x| id::<DeviceId>(&t.h.run("place", json!({"symbol": "clip1", "at": [x, 60]})).unwrap(), "device"));
    let r = rail(&mut t, "horizontal");
    for (d, x) in two.into_iter().zip([200.0, 250.0]) {
        set(&mut t, d, "location", json!("+CP1"));
        put(&mut t, d, [x, 300.0], r, 0);
    }
    assert_eq!(up(&mut t, two[0]), (255.0, 345.0));
    set(&mut t, two[1], "rail_at", json!("40"));
    let definition = ecad_electrical::symbols::project::project_by_key(&t.h.doc(), "clip1").unwrap().id;
    let mut edit = symbol(side(json!(50)));
    edit["definition"] = json!(definition);
    t.h.run("symboledit", edit).unwrap();
    t.h.check();
    assert_eq!((up(&mut t, two[0]).0, up(&mut t, two[1]).0), (250.0, 260.0), "the device's own comes first");
    // The 3D export has the middle of the front as it stands.
    let doc = t.h.doc();
    let e = *doc.enclosures().keys().next().unwrap();
    let file = ecad_electrical::panel::exchange::export(&doc, ecad_model::ProjectId(1), e).unwrap();
    let placed = file.devices.iter().find(|x| x.id.ends_with(&two[0].hex())).unwrap().placement.clone().unwrap();
    assert_eq!(placed.at, [200.0, 295.0]);
    // And the side view too: what of it is above the rail and below.
    let solids = ecad_electrical::panel::depth::solids(&doc, e);
    let of = footprint_of(&doc, two[0]).unwrap();
    let seen = solids.iter().filter(|s| (s.area.y0, s.area.y1) == (250.0, 340.0)).count();
    assert!(seen > 0, "{:?}", footprint_area(&doc, &of));
}
