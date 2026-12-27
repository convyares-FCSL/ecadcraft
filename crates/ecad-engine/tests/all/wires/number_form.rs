//! How one line draws its wire's number: it wins over the wire type's word and the project's, and goes with the line when it is
//! copied or split.

use ecad_electrical::wires::commands::label_form::{FormWord, Wirelabelform, WirelabelformParams};
use ecad_electrical::wires::labels::LabelShape;
use ecad_engine::commands::{call, reply_of};
use ecad_model::connectivity::wiring::LabelForm;
use ecad_model::{RouteId, WireId};
use serde_json::json;

use crate::common::{H, id};

/// A coil wired to another, its number set: the wire and its line.
fn wired(h: &mut H) -> (WireId, RouteId) {
    for x in [40.0, 160.0] {
        h.run("place", json!({"symbol": "terminal_block", "at": [x, 60]})).unwrap();
    }
    let w: WireId = id(&h.run("wire", json!({"points": [[40, 60], [160, 60]]})).unwrap(), "wire");
    h.run("wirenumber", json!({"wire": w.hex(), "value": "907"})).unwrap();
    let line = *h.doc().routes().keys().next().unwrap();
    (w, line)
}

fn inline(h: &mut H) -> Vec<bool> {
    let page = h.first_page();
    ecad_engine::wires::draw::labels_on_page(&h.doc(), page).iter().map(|l| matches!(l.shape, LabelShape::Inline(_))).collect()
}

#[test]
fn a_lines_own_word_wins_and_only_a_difference_is_kept() {
    let mut h = H::new(0x1F01);
    let (w, line) = wired(&mut h);
    let own = |h: &mut H| h.doc().routes()[&line].label_form;
    let set = |h: &mut H, form| call::<Wirelabelform>(&mut h.s, WirelabelformParams { wires: vec![w], form, page: None }).unwrap();
    let done = set(&mut h, FormWord::Inline);
    assert_eq!((done.numbers, done.changed, own(&mut h)), (1, 1, Some(LabelForm::Inline)));
    assert_eq!(inline(&mut h), [true]);
    assert_eq!(set(&mut h, FormWord::Inline).changed, 0, "already so");
    // The project now says the same: the line keeps nothing of its own once it is asked for again.
    h.run("setdefault", json!({"key": "wiring.label_form", "value": "inline"})).unwrap();
    set(&mut h, FormWord::Above);
    assert_eq!((own(&mut h), inline(&mut h)), (Some(LabelForm::Above), vec![false]));
    set(&mut h, FormWord::Setting);
    assert_eq!((own(&mut h), inline(&mut h)), (None, vec![true]));
    let v = h.run("wirelabelform", json!({"wires": [w.hex()], "form": "above"})).unwrap();
    assert_eq!(reply_of::<Wirelabelform>(v).unwrap().changed, 1);
    h.run("undo", json!({})).unwrap();
    assert_eq!(own(&mut h), None, "one step");
    h.check();
}

/// The gap of an inline number lies over the wire and over the second colour's dashes, so neither runs through the number, also
/// when the colour comes after the number.
#[test]
fn an_inline_numbers_gap_covers_both_colours_of_its_wire() {
    use ecad_canvas::doc::EntityKind;
    let mut h = H::new(0x1F04);
    let page = h.first_page();
    let (w, _) = wired(&mut h);
    h.run("wirelabelform", json!({"wires": [w.hex()], "form": "inline"})).unwrap();
    for colour in ["GNYE", "BUWH"] {
        h.run("setprop", json!({"wire": w.hex(), "key": "colours", "value": colour})).unwrap();
        let shown = h.pv(|p, pg| pg.entities_of(p, page));
        let gap = shown.iter().position(|e| matches!(e.kind, EntityKind::Wipeout(_))).expect("the number has its gap");
        let dashes = shown.iter().enumerate().filter(|(_, e)| e.common.layer == ecad_electrical::wires::DASH_LAYER);
        let last = dashes.map(|(i, _)| i).max().expect("the wire has its second colour");
        assert!(gap > last, "{colour}: the gap at {gap}, a dash at {last}");
    }
    h.check();
}

#[test]
fn a_copy_and_both_parts_of_a_split_line_keep_it() {
    let mut h = H::new(0x1F02);
    let page = h.first_page();
    let (w, line) = wired(&mut h);
    h.run("wirelabelform", json!({"wires": [w.hex()], "form": "inline"})).unwrap();
    let handles: Vec<String> = h.pv(|p, pg| pg.entities_of(p, page)).iter().map(|e| e.handle.hex()).collect();
    h.run("copy", json!({"handles": handles, "delta": [0, 80]})).unwrap();
    let forms = |h: &mut H| h.doc().routes().values().map(|r| r.label_form).collect::<Vec<_>>();
    assert_eq!(forms(&mut h), [Some(LabelForm::Inline); 2]);
    // A terminal dropped on the first line splits it.
    h.run("place", json!({"symbol": "terminal_block", "at": [100, 60]})).unwrap();
    assert!(h.doc().routes().contains_key(&line));
    assert_eq!(forms(&mut h), [Some(LabelForm::Inline); 3]);
    h.check();
}

/// What is printed and written to a DXF is in the same order: the gap after both colours.
#[test]
fn the_gap_lies_over_both_colours_in_a_dxf_too() {
    let mut h = H::new(0x1F05);
    let (w, _) = wired(&mut h);
    h.run("wirelabelform", json!({"wires": [w.hex()], "form": "inline"})).unwrap();
    h.run("setprop", json!({"wire": w.hex(), "key": "colours", "value": "GNYE"})).unwrap();
    let v = h.run("exportdxf", json!({"colour": "colour"})).unwrap();
    let raw = String::from_utf8(crate::export::dxf::b64(v["files"][0]["data"].as_str().unwrap())).unwrap();
    let entities: Vec<&str> = raw.lines().map(str::trim).skip_while(|l| *l != "ENTITIES").take_while(|l| *l != "OBJECTS").collect();
    let gap = entities.iter().position(|l| *l == "WIPEOUT").expect("the number has its gap");
    let last = entities.iter().rposition(|l| *l == ecad_electrical::wires::DASH_LAYER).expect("the wire has its second colour");
    assert!(gap > last, "the gap at line {gap}, a dash at {last}");
}
