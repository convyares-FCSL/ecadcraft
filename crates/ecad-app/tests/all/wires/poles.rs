//! Which points of a breaker are its poles, on a page added to the demo: one drawn with a person's own symbol, or whose points
//! say nothing, is told by its symbol or is one error in Checks (docs/user/checks/ratings.md, "Protective device with no poles
//! marked").

use ecad_model::WireId;
use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{demo, device, rows, run};
use super::ways_to_a_load::{lamp, line, page};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::{Deltas, doc};

const KIND: &str = "no-poles";

/// The tag of the device wire `w` is sized for.
fn sized_for(h: &mut H, w: WireId) -> Value {
    run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0]["device"]["tag"].clone()
}

/// A project symbol copied from the built-in breaker, its two points labelled `labels`.
fn own_breaker(h: &mut H, key: &str, labels: [&str; 2]) {
    let mcb = ecad_electrical::symbols::catalogue::by_key("mcb1").unwrap().id;
    run(
        h,
        "symbolnew",
        json!({
            "name": format!("Breaker {key}"), "key": key, "from": mcb.hex(),
            "graphics": [{"kind": "line", "a": [0, 10], "b": [0, -10]}],
            "points": [{"key": labels[0], "label": labels[0], "at": [0, 10]}, {"key": labels[1], "label": labels[1], "at": [0, -10]}],
            "slots": [{"text": "tag", "at": [-8, 0]}],
            "defaults": {"prefix": "Q"},
        }),
    );
}

#[test]
fn a_breaker_whose_points_have_no_side_takes_them_from_its_symbol() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, out) = page(h);
    let x1 = lamp(h, page, "P92", [60.0, 180.0], "1 A");
    let w = line(h, &[out, x1], None).unwrap();
    assert_eq!(sized_for(h, w), json!("-Q92"));
    for point in ["1", "2"] {
        run(h, "pointrole", json!({"device": "-Q92", "point": point}));
    }
    let q92 = device(h, "Q92");
    assert!(doc(h).connection_points_of(q92).all(|(_, x)| x.role.is_none()));
    assert_eq!(sized_for(h, w), json!("-Q92"), "as its symbol marks them");
    assert!(rows(h, KIND).is_empty());
    // One side typed is an answer of its own: nothing is taken from the symbol then, and it is not passed over in silence.
    run(h, "pointrole", json!({"device": "-Q92", "point": "1", "role": "supply"}));
    assert_eq!(sized_for(h, w), Value::Null);
    assert_eq!(rows(h, KIND).len(), 1);
}

#[test]
fn a_breaker_of_an_own_symbol_is_one_error_until_its_poles_are_marked() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, _) = page(h);
    own_breaker(h, "ownmcb", ["A", "B"]);
    run(h, "place", json!({"symbol": "ownmcb", "at": [120.0, 250.0], "tag": "Q94"}));
    let (a, b) = (pin(h, page, "Q94", "A"), pin(h, page, "Q94", "B"));
    let up = [a[0], a[1] + 15.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    line(h, &[up, a], Some("L1"));
    let x1 = lamp(h, page, "P94", [120.0, 180.0], "1 A");
    let w = line(h, &[b, x1], None).unwrap();
    assert_eq!(sized_for(h, w), Value::Null, "nothing says which side is protected");
    let found = rows(h, KIND);
    assert!(found.len() == 1 && found[0].contains("-Q94") && found[0].contains("fed at A, with B to the load"), "{found:?}");
    // The first button marks them so, the second the other way round.
    let q94 = device(h, "Q94");
    let doc_now = doc(h);
    let plc = ecad_electrical::plc::kept::Plc::default();
    let buttons = ecad_electrical::reports::accessory_fix_commands(&doc_now, &plc, ecad_electrical::checks::Fix::MarkPoles(q94));
    let [(_, id, so), (_, _, reversed)] = buttons.as_slice() else { panic!("{buttons:?}") };
    run(h, id, so.clone());
    assert!(rows(h, KIND).is_empty());
    assert_eq!(sized_for(h, w), json!("-Q94"));
    run(h, id, reversed.clone());
    assert_eq!(sized_for(h, w), Value::Null, "the lamp is on the side that feeds it");
    run(h, "u", json!({}));
    run(h, "u", json!({}));
    assert_eq!(rows(h, KIND).len(), 1, "one undo step each");

    // A symbol whose points are marked as a breaker's says it by itself.
    own_breaker(h, "ownmcb2", ["1", "2"]);
    run(h, "place", json!({"symbol": "ownmcb2", "at": [170.0, 250.0], "tag": "Q95"}));
    assert_eq!(rows(h, KIND).len(), 1);
}
