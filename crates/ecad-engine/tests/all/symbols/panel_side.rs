//! How a symbol's device stands on a panel, through the commands: what a layout takes of it, what the device says first, and that a symbol made for
//! another drawing goes on no page.

use ecad_electrical::panel::terminals::{From, lines};
use ecad_electrical::panel::{footprint_size, hole_on};
use ecad_electrical::symbols;
use ecad_model::objects::panel::{Face, Mounting};
use ecad_model::{DeviceId, DrawnFor, PointKey};
use serde_json::{Value, json};

use super::builder::float;
use crate::common::{H, id, reopen};
use crate::history::branches_and_versions::{TempDir, saved};

fn with(extra: Value) -> Value {
    let points: Vec<Value> = [("1", -5, 5), ("2", -5, -5), ("3", 5, 5), ("4", 5, -5)]
        .into_iter()
        .map(|(key, x, y)| json!({"key": key, "label": key, "at": [x, y]}))
        .collect();
    let mut p = float(json!({"points": points}));
    p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    p
}

/// A button in a door, its terminals on two edges.
fn side() -> Value {
    let seat = |edge: &str, place: u16| json!({"edge": edge, "row": 1, "place": place});
    json!({
        "size": {"width": 28, "height": 35, "depth": 12}, "mounting": "door", "cut_out": {"round": {"diameter": 22.5}}, "behind": 48,
        "seats": {"3": seat("left", 1), "1": seat("left", 2), "2": seat("bottom", 1)},
    })
}

fn placed(h: &mut H) -> DeviceId {
    id(&h.run("place", json!({"symbol": "float1", "at": [100, 100]})).unwrap(), "device")
}

fn set(h: &mut H, d: DeviceId, key: &str, value: Value) {
    h.run("setprop", json!({"device": d.hex(), "key": key, "value": value})).unwrap();
    h.check();
}

fn edges(h: &mut H, d: DeviceId) -> Vec<(From, String)> {
    lines(&h.doc(), d).iter().map(|l| (l.from, l.typed())).collect()
}

#[test]
fn a_device_takes_what_it_leaves_blank_from_its_symbol() {
    let mut h = H::new(4951);
    h.run("symbolnew", with(json!({"panel": side()}))).unwrap();
    let d = placed(&mut h);
    let doc = h.doc();
    assert!(doc.devices()[&d].datasheet.is_empty(), "nothing is copied onto the device");
    let sheet = doc.sheet_of(d).unwrap();
    assert_eq!((sheet.mounting, sheet.behind.map(|b| b.0)), (Some(Mounting::Door), Some(48.0)));
    assert!(hole_on(&sheet, Face::DoorOutside).is_some());
    let front = |h: &mut H| {
        let f = footprint_size(&h.doc(), d);
        (f.size.width.0, f.size.height.0, f.placeholder)
    };
    assert_eq!(front(&mut h), (28.0, 35.0, false));
    set(&mut h, d, "size", json!("30x40"));
    assert_eq!(front(&mut h), (30.0, 40.0, false), "its own comes first");
    assert_eq!(h.doc().sheet_of(d).unwrap().mounting, Some(Mounting::Door), "and the rest is still the symbol's");
    set(&mut h, d, "size", Value::Null);
    assert_eq!(front(&mut h), (28.0, 35.0, false));
    // A new version of the symbol reaches the devices of it.
    let id = symbols::project::project_by_key(&h.doc(), "float1").unwrap().id;
    let mut wider = side();
    wider["size"]["width"] = json!(44);
    h.run("symboledit", with(json!({"definition": id, "panel": wider}))).unwrap();
    assert_eq!(front(&mut h), (44.0, 35.0, false));
}

#[test]
fn the_rows_of_a_device_show_its_symbols_values_faint() {
    let mut h = H::new(4952);
    h.run("symbolnew", with(json!({"panel": side()}))).unwrap();
    let d = placed(&mut h);
    let row = |h: &mut H, key: &str| {
        let s = ecad_electrical::properties::device_section(&h.doc(), &ecad_drawing_style::REGISTRY, None, &[d].into(), None);
        let r = s.rows.into_iter().find(|r| r.key == key).unwrap_or_else(|| panic!("{key}"));
        (r.value, r.inherited)
    };
    for (key, value) in [("size", "28x35x12"), ("mounting", "door"), ("cut_out", "22.5"), ("behind", "48"), ("terminals_left", "3 1")] {
        assert_eq!(row(&mut h, key), (value.to_string(), true), "{key}");
    }
    set(&mut h, d, "mounting", json!("plate"));
    assert_eq!(row(&mut h, "mounting"), ("plate".to_string(), false));
}

/// A breaker that says its shape and where its rail is, both off the plain middle.
fn breaker() -> Value {
    json!({"size": {"width": 18, "height": 90, "depth": 70}, "mounting": "rail", "rail_at": 50, "shape": {"stepped": {"nose": 45, "shoulder": 44}}})
}

#[test]
fn a_shape_and_a_rail_position_are_the_symbols_until_the_device_says_its_own() {
    use ecad_model::DeviceShape;
    let mut h = H::new(4961);
    h.run("symbolnew", with(json!({"panel": breaker()}))).unwrap();
    let d = placed(&mut h);
    let row = |h: &mut H, key: &str| {
        let s = ecad_electrical::properties::device_section(&h.doc(), &ecad_drawing_style::REGISTRY, None, &[d].into(), None);
        s.rows.into_iter().find(|r| r.key == key).map(|r| (r.value, r.inherited))
    };
    let faint = |v: &str| Some((v.to_string(), true));
    for (key, value) in [("shape", "Stepped"), ("nose", "45"), ("shoulder", "44"), ("rail_at", "50")] {
        assert_eq!(row(&mut h, key), faint(value), "{key}");
    }
    // A length typed on the device makes the shape its own, from what the symbol says.
    set(&mut h, d, "nose", json!("50"));
    assert_eq!(row(&mut h, "shoulder"), Some(("44".into(), false)));
    assert_eq!(h.doc().sheet_of(d).unwrap().shape.as_ref().map(DeviceShape::kind), Some(ecad_model::ShapeKind::Stepped));
    set(&mut h, d, "shape", Value::Null);
    assert_eq!(row(&mut h, "nose"), faint("45"));
    let hex = d.hex();
    let refused = |h: &mut H, key: &str, value: &str| h.run("setprop", json!({"device": hex, "key": key, "value": value})).unwrap_err();
    assert!(refused(&mut h, "shape", "box").contains("Custom"), "blank is as the symbol says");
    set(&mut h, d, "shape", json!("custom"));
    set(&mut h, d, "blocks", json!("18x90 at 0,0 depth 70"));
    assert_eq!(
        ecad_electrical::panel::shape::steps(&h.doc().sheet_of(d).unwrap().size.unwrap(), h.doc().sheet_of(d).unwrap().shape.as_ref()).len(),
        1
    );
    set(&mut h, d, "shape", Value::Null);
    set(&mut h, d, "rail_at", json!("35"));
    assert_eq!(row(&mut h, "rail_at"), Some(("35".into(), false)));
    for (key, value, words) in
        [("rail_at", "90", "height"), ("rail_at", "0", "one length"), ("rail_at", "low", "one length"), ("size", "18x30", "rail")]
    {
        assert!(refused(&mut h, key, value).contains(words), "{key} {value}");
    }
    set(&mut h, d, "rail_at", Value::Null);
    assert_eq!(row(&mut h, "rail_at"), faint("50"));
    // On a plate it says nothing, and is not asked for.
    set(&mut h, d, "mounting", json!("plate"));
    assert!(refused(&mut h, "rail_at", "35").contains("rail first"));
}

#[test]
fn terminals_stand_where_the_symbol_says_until_a_line_is_typed() {
    let mut h = H::new(4953);
    h.run("symbolnew", with(json!({"panel": side()}))).unwrap();
    let d = placed(&mut h);
    let said = |from, words: &str| (from, words.to_string());
    // The fourth has no place: it is not guessed, and is named with the edge the drawing has it at.
    let all = [said(From::Auto, ""), said(From::Symbol, "2"), said(From::Symbol, "3 1"), said(From::Auto, "")];
    assert_eq!(edges(&mut h, d), all);
    assert_eq!(lines(&h.doc(), d)[1].not_placed, ["4"]);
    set(&mut h, d, "terminals_left", json!("1"));
    let now = edges(&mut h, d);
    assert_eq!(now[2], said(From::Typed, "1"));
    assert_eq!(lines(&h.doc(), d)[2].not_placed, ["3"], "what the symbol has there is not placed, and said so");
    set(&mut h, d, "terminals_left", Value::Null);
    assert_eq!(edges(&mut h, d), all);
}

#[test]
fn a_version_that_says_nothing_of_it_keeps_it_and_a_terminal_that_goes_takes_its_place_along() {
    let mut h = H::new(4954);
    h.run("symbolnew", with(json!({"panel": side(), "drawn_for": "panel"}))).unwrap();
    let id = symbols::project::project_by_key(&h.doc(), "float1").unwrap().id;
    let points = json!([{"key": "1", "label": "1", "at": [-5, 5]}, {"key": "2", "label": "2", "at": [-5, -5]}]);
    h.run("symboledit", with(json!({"definition": id, "points": points}))).unwrap();
    let doc = h.doc();
    let v = symbols::project::project_by_key(&doc, "float1").unwrap();
    assert_eq!(v.def.drawn_for, DrawnFor::Panel);
    assert_eq!(v.def.panel.mounting, Some(Mounting::Door));
    assert_eq!(v.def.panel.seats.keys().cloned().collect::<Vec<_>>(), [PointKey::Def("1".into()), PointKey::Def("2".into())]);
    let id = v.id;
    drop(doc);
    h.run("symboledit", with(json!({"definition": id, "panel": {}, "drawn_for": "schematic"}))).unwrap();
    let doc = h.doc();
    let d = symbols::project::project_by_key(&doc, "float1").unwrap().def;
    assert!(d.panel.is_empty() && d.drawn_for.is_schematic());
}

#[test]
fn what_is_wrong_with_it_is_said() {
    let mut h = H::new(4955);
    let seat = json!({"edge": "top", "row": 1, "place": 1});
    for (panel, words) in [
        (json!({"seats": {"9": seat}}), "terminal 9"),
        (json!({"seats": {"1": seat, "2": seat}}), "one place"),
        (json!({"size": {"width": 0, "height": 10}}), "size"),
        (json!({"size": {"width": 18, "height": 90}, "rail_at": 90}), "rail"),
        (json!({"rail_at": 0}), "rail"),
        (json!({"shape": {"stepped": {"nose": 0}}}), "shape"),
        (json!({"colour": "red"}), "colour"),
    ] {
        let why = h.run("symbolnew", with(json!({"panel": panel}))).unwrap_err();
        assert!(why.contains(words), "{words}: {why}");
    }
}

#[test]
fn a_symbol_for_another_drawing_goes_on_no_page() {
    let mut h = H::new(4956);
    for (drawing, words) in [("single_line", "single-line drawing"), ("panel", "panel layout")] {
        let key = format!("for_{drawing}");
        h.run("symbolnew", with(json!({"key": key, "name": key, "drawn_for": drawing}))).unwrap();
        let before = h.head();
        let why = h.run("place", json!({"symbol": key, "at": [100, 100]})).unwrap_err();
        assert!(why.contains(words), "{why}");
        assert_eq!(h.head(), before);
    }
    // One that is placed can't become one.
    h.run("symbolnew", with(json!({}))).unwrap();
    placed(&mut h);
    let id = symbols::project::project_by_key(&h.doc(), "float1").unwrap().id;
    let why = h.run("symboledit", with(json!({"definition": id, "drawn_for": "single_line"}))).unwrap_err();
    assert!(why.contains("1 copy is placed"), "{why}");
}

#[test]
fn it_is_there_when_the_project_is_opened_again() {
    let dir = TempDir::new("panel-side");
    let (mut h, path) = saved(&dir, 4957);
    h.run("symbolnew", with(json!({"panel": side()}))).unwrap();
    h.run("symbolnew", with(json!({"key": "one", "name": "One line", "drawn_for": "single_line"}))).unwrap();
    let d = placed(&mut h);
    let mut on_rail = with(json!({"panel": breaker()}));
    on_rail["key"] = json!("rail1");
    h.run("symbolnew", on_rail).unwrap();
    let on_rail = id(&h.run("place", json!({"symbol": "rail1", "at": [140, 100]})).unwrap(), "device");
    set(&mut h, on_rail, "rail_at", json!("35.5"));
    let of = |h: &mut H| (h.doc().sheet_of(d).unwrap().into_owned(), h.doc().sheet_of(on_rail).unwrap().into_owned(), lines(&h.doc(), d));
    let before = of(&mut h);
    h.close_all();
    let mut again = reopen(&path, 4958);
    assert_eq!(of(&mut again), before);
    let doc = again.doc();
    assert_eq!(symbols::project::project_by_key(&doc, "one").unwrap().def.drawn_for, DrawnFor::SingleLine);
}
