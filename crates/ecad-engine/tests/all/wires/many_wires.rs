//! Several wires changed by one command, and what a wire's number and potential do to the rest of its net
//! (docs/user/wires.md, "Change wires in the table").

use ecad_electrical::styles::wire::wire_draw;
use ecad_model::WireId;
use serde_json::{Value, json};

use crate::common::{H, id};

/// `n` terminals on one line at height `y`, wired one to the next: `n - 1` wires of one net.
fn chain(h: &mut H, y: f64, n: u32, tag: &str) -> Vec<WireId> {
    let at = |i: u32| json!([f64::from(i) * 60.0, y]);
    for i in 0..n {
        h.run("place", json!({"symbol": "terminal_block", "at": at(i), "tag": format!("-{tag}{}", i + 1)})).unwrap();
    }
    (1..n).map(|i| id(&h.run("wire", json!({"points": [at(i - 1), at(i)]})).unwrap(), "wire")).collect()
}

fn numbers(h: &mut H, wires: &[WireId]) -> Vec<Option<String>> {
    let doc = h.doc();
    wires.iter().map(|w| ecad_model::connectivity::wiring::wire_number(&doc, *w)).collect()
}

fn hex(wires: &[WireId]) -> Vec<String> {
    wires.iter().map(|w| w.hex()).collect()
}

/// Where every wire has a number of its own, one typed is that wire's alone, and one that another wire of the net has is
/// refused. Where a net has one number, it is on all its wires.
#[test]
fn a_typed_number_follows_the_projects_numbering_rule() {
    let mut h = H::new(0x33_0110);
    let [a, b] = chain(&mut h, 0.0, 3, "X")[..] else { panic!() };
    let set = |h: &mut H, w: WireId, v: Value| h.run("wirenumber", json!({"wire": w, "value": v}));
    assert_eq!(set(&mut h, a, json!("N-1")).unwrap()["wires"], 2);
    assert_eq!(numbers(&mut h, &[a, b]), [Some("N-1".into()), Some("N-1".into())], "one number a net");

    h.run("wiresettings", json!({"number_by": "conductor"})).unwrap();
    assert_eq!(set(&mut h, a, json!("W-5")).unwrap()["wires"], 1);
    let other = numbers(&mut h, &[b]).remove(0);
    assert_ne!(other.as_deref(), Some("W-5"));
    assert_eq!(numbers(&mut h, &[a]), [Some("W-5".into())]);
    let head = h.head();
    let why = set(&mut h, b, json!("W-5")).unwrap_err();
    assert!(why.contains("is used by"), "{why}");
    assert_eq!(h.head(), head);
    set(&mut h, a, Value::Null).unwrap();
    assert!(!h.doc().wires()[&a].number_fixed());
    assert_eq!(numbers(&mut h, &[a, b]), [Some("W-5".into()), other.clone()], "given back, it stays until the next run");
    h.run("wirenumber", json!({"wire": b, "value": "W-5", "conflict": "swap"})).unwrap();
    assert_eq!(numbers(&mut h, &[a, b]), [other, Some("W-5".into())]);
    h.check();
}

/// A size, a colour and a length for several wires are one step; a value one of them cannot have changes none.
#[test]
fn one_value_on_several_wires_is_one_step() {
    let mut h = H::new(0x33_0111);
    let wires = chain(&mut h, 0.0, 5, "X");
    let head = h.head();
    let v = h.run("setprop", json!({"wires": hex(&wires[..3]), "key": "colours", "value": "OG"})).unwrap();
    assert_eq!((h.head(), &v["wires"]), (head + 1, &json!(3)));
    let colours = |h: &mut H| wires.iter().map(|w| wire_draw(&h.doc(), *w).colour_text()).collect::<Vec<_>>();
    let og = Some("OG".to_string());
    assert_eq!(colours(&mut h), [og.clone(), og.clone(), og, None]);
    assert!(h.run("setprop", json!({"wires": hex(&wires), "key": "size", "value": "thick"})).is_err());
    assert!(h.run("setprop", json!({"wires": hex(&wires), "key": "wire_number", "value": "1"})).unwrap_err().contains("wirenumber"));
    assert!(h.run("setprop", json!({"wires": [], "key": "size", "value": "1"})).is_err(), "no wire");
    assert_eq!(h.head(), head + 1);
    // The ones that have it already are not counted.
    assert_eq!(h.run("setprop", json!({"wires": hex(&wires), "key": "colours", "value": "OG"})).unwrap()["wires"], 1);
    h.run("undo", json!({})).unwrap();
    h.check();
}

/// A potential for wires of several nets is one step, a new one is added once, and the answer names the wires that follow
/// since they are of the same nets, with how many keep what is set by hand.
#[test]
fn a_potential_says_which_wires_follow() {
    let mut h = H::new(0x33_0112);
    let (x, y) = (chain(&mut h, 0.0, 4, "X"), chain(&mut h, 40.0, 2, "Y"));
    h.run("setprop", json!({"wire": x[2], "key": "size", "value": "1"})).unwrap();
    let head = h.head();
    let v = h.run("potential", json!({"wires": [x[0], y[0]], "value": "S7"})).unwrap();
    assert_eq!((h.head(), &v["wires"]), (head + 1, &json!(4)));
    let f = &v["follow"];
    assert_eq!((&f["wires"], &f["pages"], &f["by_hand"]), (&json!(2), &json!(1), &json!(1)), "{v}");
    assert_eq!(f["named"].as_array().unwrap().len(), 2);
    assert!(f["named"][0].as_str().unwrap().contains("-X02"), "{v}");
    assert_eq!(h.doc().settings().wiring.potentials.iter().filter(|p| p.name.as_str() == "S7").count(), 1);
    let of = |h: &mut H, w: WireId| h.run("net", json!({"wire": w})).unwrap()["potential"].clone();
    assert!(x.iter().chain(&y).all(|w| of(&mut h, *w) == "S7"));
    assert_eq!(wire_draw(&h.doc(), x[2]).cross_section.map(|(s, _)| s.to_string()).as_deref(), Some("1"), "by hand stays");
    // All of the net named, or nothing changed: none follows.
    assert!(h.run("potential", json!({"wires": hex(&x), "value": "L1"})).unwrap().get("follow").is_none());
    assert!(h.run("potential", json!({"wire": x[0], "value": "L1"})).unwrap().get("follow").is_none());
    h.check();
}
