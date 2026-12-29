//! docs/user/references.md, "The arrow's symbol": an arrow is drawn with a symbol of the library, built in or of the project, whose
//! three text slots say where its texts stand.

use ecad_electrical::continuations::{self, TextPlaceOf};
use ecad_model::{AidId, Form, ItemKind, Pt, RepresentationId, Subject};
use serde_json::json;

use crate::common::{H, id};

fn symbol_of(h: &mut H, rep: RepresentationId) -> (String, ecad_model::Placement) {
    let doc = h.doc();
    let ItemKind::Symbol(i) = &doc.items()[&doc.representations()[&rep].items[0]].kind else { panic!("a symbol") };
    (doc.definitions()[&i.definition].name.to_string(), i.placement)
}

fn at(h: &mut H, rep: RepresentationId, of: TextPlaceOf) -> Pt {
    continuations::text_set(&continuations::arrow(&h.doc(), rep).unwrap(), of).at
}

/// A copy of the built-in arrow with its number and description moved and the text for its place taken out, as the symbol builder
/// saves it.
fn own_arrow(h: &mut H, number: f64, description: f64) -> serde_json::Value {
    let quarter = 90.0;
    let params = json!({
        "name": "Our arrow", "key": "ourarrow",
        "graphics": [{"kind": "line", "a": [0, 0], "b": [0, -5]}],
        "points": [{"key": "1", "at": [0, 0]}, {"key": "2", "at": [0, -5]}],
        "slots": [
            {"text": "wire_number", "at": [-number, 0], "h": "left", "v": "bottom", "rotation": quarter},
            {"text": "description", "at": [0, -description], "h": "right", "v": "middle", "rotation": quarter},
        ],
        "defaults": {"family": "references"},
    });
    h.run("symbolnew", params).unwrap()
}

/// Whichever way the arrow points, a text stands as far along it and as far off its line as its symbol says, above staying above.
#[test]
fn the_texts_of_an_arrow_stand_where_its_own_symbol_has_them() {
    let mut h = H::new(57_001);
    own_arrow(&mut h, 3.0, 9.0);
    for (i, turn) in [0, 90, 180, 270].into_iter().enumerate() {
        let v = h.run("addreference", json!({"direction": "to", "at": [i * 60, 0], "rotation": turn, "description": "TO PSU"})).unwrap();
        let rep: RepresentationId = id(&v, "reference");
        let place = at(&mut h, rep, TextPlaceOf::Place);
        h.run("setprop", json!({"aids": [v["arrow"]], "key": "symbol", "value": "ourarrow"})).unwrap();
        assert_eq!(symbol_of(&mut h, rep).0, "Our arrow");
        let a = continuations::arrow(&h.doc(), rep).unwrap();
        let (number, words) = (at(&mut h, rep, TextPlaceOf::Number), at(&mut h, rep, TextPlaceOf::Description));
        assert!((number.dist(a.foot) - 3.0).abs() < 1e-6 && (words.dist(a.foot) - 9.0).abs() < 1e-6, "{turn}: {number:?} {words:?}");
        let level = (a.tip.y - a.foot.y).abs() < 1e-6;
        assert!(if level { number.y > a.foot.y } else { number.x < a.foot.x }, "above as it reads: {turn}");
        assert!(at(&mut h, rep, TextPlaceOf::Place).near(place, 1e-9), "a text with no slot stands where the built-in arrow has it");
    }
}

/// Saved again with a text moved, every arrow drawn with it follows, and one undo takes it back.
#[test]
fn an_edited_arrow_symbol_moves_the_texts_of_the_arrows_on_the_pages() {
    let mut h = H::new(57_002);
    let made = own_arrow(&mut h, 3.0, 9.0);
    h.run("setdefault", json!({"key": "continuation.symbol", "value": "ourarrow"})).unwrap();
    let v = h.run("addreference", json!({"direction": "to", "at": [0, 0], "description": "TO PSU"})).unwrap();
    let rep: RepresentationId = id(&v, "reference");
    assert_eq!(symbol_of(&mut h, rep).0, "Our arrow", "the project's setting");
    let before = at(&mut h, rep, TextPlaceOf::Description);
    let mut edit = json!({
        "definition": made["definition"], "name": "Our arrow", "key": "ourarrow",
        "graphics": [{"kind": "line", "a": [0, 0], "b": [0, -5]}],
        "points": [{"key": "1", "at": [0, 0]}, {"key": "2", "at": [0, -5]}],
        "slots": [{"text": "description", "at": [0, -12], "h": "right", "v": "middle", "rotation": 90}],
        "defaults": {"family": "references"},
    });
    let head = h.head();
    h.run("symboledit", edit.clone()).unwrap();
    assert_eq!(h.head(), head + 1);
    let after = at(&mut h, rep, TextPlaceOf::Description);
    assert!((before.dist(after) - 3.0).abs() < 1e-6, "{before:?} {after:?}");
    h.check();
    h.cmdline("u");
    assert!(at(&mut h, rep, TextPlaceOf::Description).near(before, 1e-9));
    // An arrow's two points stay its two points.
    edit["points"] = json!([{"key": "1", "at": [0, 0]}]);
    let e = h.run("symboledit", edit).unwrap_err().to_string();
    assert!(e.contains("two connection points"), "{e}");
}

/// The end on the wire stays there when the arrow is drawn with a longer symbol: the tail of one that leaves, the tip of one that arrives.
#[test]
fn an_arrow_drawn_with_a_longer_symbol_stays_on_its_wire() {
    let mut h = H::new(57_003);
    h.points_at(&[(0.0, 0.0), (0.0, 40.0)]);
    for (y, way) in [(0, "to"), (40, "from")] {
        h.run("wire", json!({"points": [[0, y], [60, y]]})).unwrap();
        let v = h.run("addreference", json!({"direction": way, "at": [60, y]})).unwrap();
        let rep: RepresentationId = id(&v, "reference");
        h.run("setprop", json!({"aids": [v["arrow"]], "key": "symbol", "value": "continuation_hexagon"})).unwrap();
        let a = continuations::arrow(&h.doc(), rep).unwrap();
        assert!(a.foot.near(Pt::new(60.0, f64::from(y)), 1e-6), "{way}: {a:?}");
        assert!((a.tip.dist(a.foot) - 25.0).abs() < 1e-6 && a.tip.x > 60.0, "{way}: {a:?}");
    }
    h.check();
}

/// The place beside an arrow is in the colour of the place beside a contact; the `?` of an end that waits is no place.
#[test]
fn a_place_beside_an_arrow_is_coloured_as_every_place_and_a_waiting_end_is_not() {
    let mut h = H::new(57_004);
    let v = h.run("addreference", json!({"direction": "to", "at": [0, 0], "other": {"at": [90, 40]}})).unwrap();
    let waits = h.run("addreference", json!({"direction": "to", "at": [0, 80]})).unwrap();
    let (joined, waits): (AidId, AidId) = (id(&v, "arrow"), id(&waits, "arrow"));
    let doc = h.doc();
    let parts = ecad_engine::references::draw::devices::parts_on_page(&doc, h.first_page());
    let of = |aid: AidId| {
        let rep = doc.representations_of(Subject::Aid(aid)).find(|(_, r)| r.form == Form::Symbol).unwrap().0;
        parts.iter().find(|p| p.rep == rep && p.index == continuations::REF_INDEX).unwrap()
    };
    assert!(of(joined).place && of(joined).aci.is_none());
    assert!(!of(waits).place && of(waits).aci == Some(ecad_electrical::references::cables::ORPHAN_ACI));
}

/// Asked for, the symbol is that of the arrow and of its other end; left out it is the project's. A cable's end has none.
#[test]
fn a_reference_is_made_with_the_symbol_asked_for() {
    let mut h = H::new(57_005);
    h.run("setdefault", json!({"key": "continuation.symbol", "value": "continuation_filled"})).unwrap();
    let both = json!({"direction": "to", "at": [0, 0], "symbol": "continuation_hexagon", "other": {"at": [90, 40]}});
    let v = h.run("addreference", both).unwrap();
    let (one, plain): (AidId, _) = (id(&v, "arrow"), h.run("addreference", json!({"direction": "to", "at": [0, 80]})).unwrap());
    let doc = h.doc();
    for aid in [one, doc.linked_arrow(one).unwrap()] {
        assert_eq!(continuations::symbol_of(&doc, aid).as_deref(), Some("continuation_hexagon"));
    }
    assert_eq!(continuations::symbol_of(&doc, id(&plain, "arrow")).as_deref(), Some("continuation_filled"));
    let e = h.run("addreference", json!({"direction": "to", "at": [0, 120], "symbol": "coil"})).unwrap_err().to_string();
    assert!(e.contains("no reference arrow's symbol"), "{e}");
    let e = h.run("addreference", json!({"cable": one.hex(), "direction": "to", "at": [0, 120], "symbol": "continuation_open"}));
    assert!(e.unwrap_err().to_string().contains("of a wire's reference"));
}
