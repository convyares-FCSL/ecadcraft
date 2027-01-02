//! The weight of the lines of symbols is a value of its own: it reaches the shapes of every symbol, and nothing else.

use std::collections::BTreeSet;

use ecad_canvas::doc::{EntityKind, Lineweight};
use serde_json::json;

use crate::common::H;

#[test]
fn the_lines_of_symbols_have_a_weight_of_their_own() {
    let mut h = H::new(5301);
    h.run("place", json!({"symbol": "coil", "at": [50, 100], "tag": "K01"})).unwrap();
    h.run("wire", json!({"points": [[100, 100], [150, 100]]})).unwrap();
    h.run("line", json!({"points": [[10, 10], [60, 10]]})).unwrap();
    // The weights in the symbols' blocks, and those of everything else on the page.
    let weights = |h: &H| {
        let d = h.s.doc().unwrap();
        let used: BTreeSet<_> =
            d.model.iter().filter_map(|e| if let EntityKind::Insert(i) = &e.kind { Some(i.block.to_string()) } else { None }).collect();
        let shapes = d.blocks.iter().filter(|(n, _)| used.contains(n.as_str())).flat_map(|(_, b)| b.entities.iter());
        let of: BTreeSet<_> = shapes.filter(|e| !matches!(e.kind, EntityKind::Point(_))).map(|e| format!("{:?}", e.common.lineweight)).collect();
        let others: Vec<_> =
            d.model.iter().filter(|e| !matches!(e.kind, EntityKind::Insert(_))).map(|e| (e.handle, format!("{:?}", e.common.lineweight))).collect();
        (of, others)
    };
    let is = |mm100| BTreeSet::from([format!("{:?}", Lineweight::Mm100(mm100))]);
    let (of, others) = weights(&h);
    assert_eq!(of, is(25));
    h.run("setdefault", json!({"key": "page.line.symbol", "value": 0.5})).unwrap();
    assert_eq!(weights(&h), (is(50), others.clone()), "the symbol on the page is drawn anew, and nothing else changes");
    h.run("u", json!(null)).unwrap();
    assert_eq!(weights(&h), (of, others));
    h.check();
}
