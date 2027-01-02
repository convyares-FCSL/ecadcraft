//! The part numbers of a strip's terminals on its page (docs/user/styles.md, "The texts beside a symbol"): its block names the
//! terminals that are another part than the strip's own.

use crate::common::H;
use ecad_canvas::doc::EntityKind;
use serde_json::json;

/// What is drawn on the page that names a part `T4…`, in order.
fn printed(h: &mut H) -> Vec<String> {
    let text = |k: &EntityKind| if let EntityKind::Text(t) = k { Some(t.value.clone()) } else { None };
    let mut out: Vec<String> = h.s.doc().unwrap().model.iter().filter_map(|e| text(&e.kind)).filter(|t| t.contains("T4")).collect();
    out.sort();
    out
}

fn place(h: &mut H, symbol: &str, x: u32, y: u32) {
    h.run("place", json!({"symbol": symbol, "at": [x, y], "tag": "X01"})).unwrap();
}

/// A strip of two feed-throughs and a PE terminal, one part number each way.
fn strip() -> H {
    let mut h = H::new(0x7E_0C01);
    h.first_page();
    place(&mut h, "terminal_block", 50, 200);
    place(&mut h, "terminal_block", 60, 200);
    let doc = h.doc();
    let (strip, _) = doc.devices().iter().next().unwrap();
    h.run("partset", json!({"device": strip.hex(), "manufacturer": "ECM", "manufacturer_part_no": "T4"})).unwrap();
    h
}

#[test]
fn a_terminal_of_another_part_than_its_strip_is_named_with_it() {
    let mut h = strip();
    assert_eq!(printed(&mut h), ["ECM T4"]);
    place(&mut h, "terminal_block_pe", 70, 200);
    assert_eq!(printed(&mut h), ["ECM T4"], "a type with no part of its own says nothing");
    h.run("strippart", json!({"strip": "-X01", "item": "PE", "manufacturer_part_no": "T4-PE"})).unwrap();
    assert_eq!(printed(&mut h), ["ECM T4; 3: T4-PE"]);
    place(&mut h, "terminal_block_pe", 80, 200);
    assert_eq!(printed(&mut h), ["ECM T4; 3, 4: T4-PE"]);
    // One terminal with a part of its own.
    h.run("strippart", json!({"strip": "-X01", "at": "2", "manufacturer_part_no": "T4-BU"})).unwrap();
    assert_eq!(printed(&mut h), ["ECM T4; 2: T4-BU; 3, 4: T4-PE"]);
}

/// A run of earth terminals alone is none of the strip's own part.
#[test]
fn a_run_of_one_other_part_has_that_number_alone() {
    let mut h = strip();
    h.run("strippart", json!({"strip": "-X01", "item": "PE", "manufacturer_part_no": "T4-PE"})).unwrap();
    place(&mut h, "terminal_block_pe", 70, 100);
    assert_eq!(printed(&mut h), ["ECM T4", "ECM T4-PE"]);
}
