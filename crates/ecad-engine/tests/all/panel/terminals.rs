//! The terminals along the edges of a device's front: what its drawing suggests, a line typed for an edge, what is not placed, and the front a
//! rail's own page draws: a box with its tag until the device has terminals.

use ecad_canvas::doc::EntityKind;
use ecad_electrical::panel::terminals::{EDGES, From, Line, lines};
use ecad_electrical::properties::Row;
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::look::TextKind;
use ecad_model::objects::panel::Face;
use ecad_model::{DeviceId, PageId};
use serde_json::{Value, json};

use super::forms::{Panel, panel};
use crate::common::{id, place};

/// A three-pole breaker of +CP1 with a size.
fn breaker(t: &mut Panel, at: (f64, f64)) -> DeviceId {
    let v = place(&mut t.h, "mcb3", at);
    let d: DeviceId = id(&v, "device");
    for (key, value) in [("location", "+CP1"), ("size", "54x90x70"), ("mounting", "rail")] {
        t.h.run("setprop", json!({"device": d.hex(), "key": key, "value": value})).unwrap();
    }
    d
}

fn line(t: &mut Panel, d: DeviceId, key: &str) -> Line {
    let n = EDGES.iter().position(|(_, k)| *k == key).unwrap();
    lines(&t.h.doc(), d)[n].clone()
}

fn set(t: &mut Panel, d: DeviceId, key: &str, value: Value) -> Result<Value, String> {
    let v = t.h.run("setprop", json!({"device": d.hex(), "key": key, "value": value}));
    t.h.check();
    v
}

fn row(t: &mut Panel, devices: &[DeviceId], key: &str) -> Option<Row> {
    let doc = t.h.doc();
    let of = devices.iter().copied().collect();
    let s = ecad_electrical::properties::device_section(&doc, &ecad_drawing_style::REGISTRY, None, &of, None);
    s.rows.into_iter().find(|r| r.key == key)
}

/// `d` on a new rail of the plate, and that rail's own page.
fn on_a_rail(t: &mut Panel, d: DeviceId, turn: u32) -> PageId {
    let rail = t.h.run("rail", json!({"location": "+CP1", "from": [50, 300], "length": 300})).unwrap()["item"].clone();
    let page = t.page.hex();
    t.h.run("placefootprint", json!({"device": d.hex(), "page": page, "at": [200, 300], "rail": rail, "turn": turn.to_string()})).unwrap();
    id(&t.h.run("newpage", json!({"location": "+CP1", "rail": rail})).unwrap(), "page")
}

/// The labels of `d`'s front on `page` and the middle of each screw, on the plate.
fn front(t: &mut Panel, page: PageId, d: DeviceId) -> (Vec<(String, (f64, f64))>, Vec<(f64, f64)>) {
    let doc = t.h.doc();
    let rep = ecad_electrical::panel::footprint_of(&doc, d).unwrap().rep;
    let parts = parts_on_page(&doc, page, &DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER), &Default::default(), None);
    let mine: Vec<&PanelPart> = parts.iter().filter(|p| p.of == PanelObject::Footprint(rep)).collect();
    let layout = ecad_electrical::panel::layout::layout(&doc, page, doc.enclosures().values().next().unwrap()).unwrap();
    let face = |x: f64, y: f64| {
        let (o, u) = (layout.to_page(Face::Plate, at(0.0, 0.0)).unwrap(), layout.to_page(Face::Plate, at(1.0, 1.0)).unwrap());
        ((x - o.x) / (u.x - o.x), (y - o.y) / (u.y - o.y))
    };
    let labels = mine.iter().filter(|p| p.text == Some(TextKind::PointLabel)).filter_map(|p| match &p.kind {
        EntityKind::Text(x) => {
            let on = x.align_pt.unwrap_or(x.insert);
            Some((x.value.clone(), face(on.x, on.y)))
        }
        _ => None,
    });
    let screws = mine.iter().filter_map(|p| match &p.kind {
        EntityKind::Circle(c) => Some(face(c.center.x, c.center.y)),
        _ => None,
    });
    (labels.collect(), screws.collect())
}

fn at(x: f64, y: f64) -> ecad_model::objects::panel::FacePt {
    ecad_model::objects::panel::FacePt::new(x, y)
}

fn of<'a>(labels: &'a [(String, (f64, f64))], l: &str) -> &'a (f64, f64) {
    &labels.iter().find(|(x, _)| x == l).unwrap_or_else(|| panic!("{l} in {labels:?}")).1
}

/// Auto stores nothing; a typed line stands on its own edge only, and what has no place is then named with the edge that Auto had it on; emptied,
/// all is Auto again; each is one step to undo.
#[test]
fn a_line_is_typed_for_an_edge_and_emptied_for_auto() {
    let mut t = panel();
    let d = breaker(&mut t, (100.0, 200.0));
    let auto = lines(&t.h.doc(), d);
    assert!(auto.iter().all(|l| l.from == From::Auto && l.not_placed.is_empty()));
    let (top, bottom) = (auto[0].typed(), auto[1].typed());
    assert_eq!((auto[0].places(), auto[1].places()), (3, 3), "{top} / {bottom}");
    let shown = row(&mut t, &[d], "terminals_top").unwrap();
    assert!(shown.inherited && shown.value == top, "what Auto chose is shown, faint: {shown:?}");

    let before = t.h.doc();
    let words: Vec<&str> = top.split(' ').collect();
    let typed = format!("{} - {} | {}", words[2], words[0], words[1]);
    let v = set(&mut t, d, "terminals_top", json!(typed)).unwrap();
    assert_eq!((v["changed"].as_bool(), v["value"].as_str()), (Some(true), Some(typed.as_str())), "{v}");
    assert_eq!(line(&mut t, d, "terminals_top").typed(), typed);
    let other = line(&mut t, d, "terminals_bottom");
    assert!(other.from == From::Auto && other.rows.is_empty(), "nothing is guessed of the other edge: {other:?}");
    assert_eq!(other.missing(), bottom);
    let named = row(&mut t, &[d], "terminals_bottom").unwrap();
    assert!(!named.inherited && named.value.is_empty() && named.below.unwrap().english().contains(&bottom));
    let shown = row(&mut t, &[d], "terminals_top").unwrap();
    assert!(!shown.inherited && shown.below.is_none(), "{shown:?}");
    assert_eq!(set(&mut t, d, "terminals_top", json!(typed)).unwrap()["changed"], json!(false));

    assert!(set(&mut t, d, "terminals_top", Value::Null).unwrap()["value"].is_null());
    assert_eq!(lines(&t.h.doc(), d), auto);
    t.h.run("undo", json!({})).unwrap();
    t.h.run("undo", json!({})).unwrap();
    assert_eq!(t.h.doc().connection_points(), before.connection_points());
}

/// A point left out of its edge's line is named under it; a label the device does not have is named and not stored; a line that names none
/// of its points is refused.
#[test]
fn what_is_not_placed_and_what_is_not_there_is_said() {
    let mut t = panel();
    let d = breaker(&mut t, (100.0, 200.0));
    let top = line(&mut t, d, "terminals_top").typed();
    let words: Vec<&str> = top.split(' ').collect();
    let v = set(&mut t, d, "terminals_top", json!(format!("{} XX {}", words[0], words[1]))).unwrap();
    assert!(v["message"].as_str().is_some_and(|m| m.contains("XX")), "{v}");
    let now = line(&mut t, d, "terminals_top");
    assert_eq!(now.typed(), format!("{} - {}", words[0], words[1]));
    assert_eq!(now.not_placed, [words[2]]);
    let said = row(&mut t, &[d], "terminals_top").unwrap().below.unwrap().english();
    assert!(said.contains("Not placed") && said.contains(words[2]), "{said}");
    // Placed on another edge, it is no longer missing.
    set(&mut t, d, "terminals_right", json!(words[2])).unwrap();
    assert!(line(&mut t, d, "terminals_top").not_placed.is_empty());

    let before = t.h.doc();
    let e = set(&mut t, d, "terminals_top", json!("X1 X2")).unwrap_err();
    assert!(e.contains(words[0]), "it says which the device has: {e}");
    assert_eq!(t.h.doc().connection_points(), before.connection_points());
}

/// Several equal devices take one typing, in one step.
#[test]
fn several_devices_take_one_line() {
    let mut t = panel();
    let both = [breaker(&mut t, (100.0, 200.0)), breaker(&mut t, (160.0, 200.0))];
    let auto = row(&mut t, &both, "terminals_top").unwrap();
    assert!(auto.inherited && !auto.varies, "{auto:?}");
    let first = auto.value.split(' ').next().unwrap().to_string();
    let typed = format!("- {first}");
    t.h.run("setprop", json!({"devices": both.map(|d| d.hex()), "key": "terminals_top", "value": typed})).unwrap();
    t.h.check();
    for d in both {
        assert_eq!(line(&mut t, d, "terminals_top").typed(), typed);
    }
    t.h.run("undo", json!({})).unwrap();
    assert!(both.iter().all(|d| lines(&t.h.doc(), *d)[0].from == From::Auto), "one step");
    set(&mut t, both[0], "terminals_top", json!(typed)).unwrap();
    assert!(row(&mut t, &both, "terminals_top").unwrap().varies);
}

/// The front: a gap holds its place, so labels across from each other are in line; a second row is further in; a side edge has its own.
#[test]
fn the_front_prints_the_lines_where_they_are_typed() {
    let mut t = panel();
    let d = breaker(&mut t, (100.0, 200.0));
    let page = on_a_rail(&mut t, d, 0);
    let (labels, screws) = front(&mut t, page, d);
    assert!(labels.is_empty() && screws.is_empty(), "a box with its tag: {labels:?}");
    let [top, bottom] = ["terminals_top", "terminals_bottom"].map(|k| line(&mut t, d, k).typed());
    let (a, b): (Vec<&str>, Vec<&str>) = (top.split(' ').collect(), bottom.split(' ').collect());
    set(&mut t, d, "terminals_top", json!(format!("{} - {} | {}", a[0], a[1], a[2]))).unwrap();
    set(&mut t, d, "terminals_bottom", json!(format!("- - {}", b[0]))).unwrap();
    set(&mut t, d, "terminals_left", json!(b[1])).unwrap();
    let (labels, screws) = front(&mut t, page, d);
    assert_eq!((labels.len(), screws.len()), (5, 5), "one is on no edge: {labels:?}");
    let near = |x: f64, y: f64| (x - y).abs() < 0.5;
    let at = |l: &str| *of(&labels, l);
    assert!(near(at(a[1]).0, at(b[0]).0), "the third place above and below: {labels:?}");
    assert!(near(at(a[0]).0, at(a[2]).0) && at(a[2]).1 < at(a[0]).1, "a second row is further from the top: {labels:?}");
    assert!(at(b[1]).0 < at(a[1]).0 && at(b[1]).1 < at(a[0]).1 && at(b[1]).1 > at(b[0]).1, "at the left: {labels:?}");
}

/// A turned device's edges turn with it: anticlockwise once, its top is at the left.
#[test]
fn the_front_turns_with_its_device() {
    let mut t = panel();
    let d = breaker(&mut t, (100.0, 200.0));
    let page = on_a_rail(&mut t, d, 90);
    let doc = t.h.doc();
    let f = ecad_electrical::panel::footprint_of(&doc, d).unwrap();
    let mid = f.place.at;
    let [top, bottom] = ["terminals_top", "terminals_bottom"].map(|k| line(&mut t, d, k).typed());
    for (key, all) in [("terminals_top", &top), ("terminals_bottom", &bottom)] {
        set(&mut t, d, key, json!(all)).unwrap();
    }
    let (labels, screws) = front(&mut t, page, d);
    assert_eq!(screws.len(), 6);
    let at = |l: &str| *of(&labels, l);
    let first = top.split(' ').next().unwrap();
    let last = top.split(' ').next_back().unwrap();
    assert!(top.split(' ').all(|l| at(l).0 < mid.x.0) && bottom.split(' ').all(|l| at(l).0 > mid.x.0), "{labels:?}");
    assert!(at(first).1 < at(last).1, "its left is at the bottom: {labels:?}");
}

/// The page that is open shows a line as it is typed and as it is undone.
#[test]
fn the_open_page_follows_a_typed_line() {
    let mut t = panel();
    let d = breaker(&mut t, (100.0, 200.0));
    let page = on_a_rail(&mut t, d, 0);
    t.h.activate(page);
    let top = line(&mut t, d, "terminals_top").typed();
    set(&mut t, d, "terminals_top", json!(top)).unwrap();
    let first = top.split(' ').next().unwrap().to_string();
    let label = first.clone();
    let shown = move |t: &mut Panel| {
        let texts = t.h.pv(|p, pg| pg.entities_of(p, page));
        let on = texts.iter().filter_map(|e| match &e.kind {
            EntityKind::Text(x) if x.value == label => Some(x.align_pt.unwrap_or(x.insert).x),
            _ => None,
        });
        on.collect::<Vec<f64>>()
    };
    let before = shown(&mut t);
    assert_eq!(before.len(), 1);
    set(&mut t, d, "terminals_top", json!(format!("- - {first}"))).unwrap();
    let typed = shown(&mut t);
    assert!(typed.len() == 1 && typed[0] > before[0], "{before:?} {typed:?}");
    t.h.run("undo", json!({})).unwrap();
    assert_eq!(shown(&mut t), before);
}
