//! `drawtable` through MCP: one transaction by the agent holding plain lines and free texts on the page (no
//! representation ties them together, so nothing later reads them as a table), each text inside its cell, the
//! reply saying it is plain drawing; a text that does not fit its cell is refused and nothing is recorded.

use ecad_model::{ItemKind, Op, Primitive};
use serde_json::json;

use crate::common::{assert_one_labelled, writer};

#[test]
fn a_drawn_table_is_plain_lines_and_texts_by_the_agent() {
    let mut c = writer(0x7ab1e);
    let before = c.log().len();
    let v = c.exec(
        "drawtable",
        json!({"at": [20, 200], "columns": [30, 60], "rows": [8, 8, 8], "cells": [["Rev", "Change"], ["A", "First issue"], ["B"]]}),
    );
    assert!(v["note"].as_str().is_some_and(|n| n.contains("not an editable table")), "{v}");
    assert_one_labelled(&mut c, before, "Draw table");
    let t = c.log().last().cloned().unwrap();
    assert!(t.ops.iter().all(|op| matches!(op, Op::AddItem { .. })), "only plain items, no representation: {:?}", t.ops);
    let d = c.doc();
    let items: Vec<&Primitive> = t
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::AddItem { id, .. } => match &d.items()[id].kind {
                ItemKind::Primitive(p) => Some(p),
                ItemKind::Symbol(_) => None,
            },
            _ => None,
        })
        .collect();
    let lines = items.iter().filter(|p| matches!(p, Primitive::Line { .. })).count();
    let texts: Vec<(&str, f64, f64)> = items
        .iter()
        .filter_map(|p| match p {
            Primitive::Text { value, at, .. } => Some((value.as_str(), at.x, at.y)),
            _ => None,
        })
        .collect();
    assert_eq!(lines, 4 + 3, "a line along every row edge and every column edge");
    assert_eq!(texts.len(), 5, "one text per filled cell: {texts:?}");
    // Each text inside its cell: "First issue" in the second column, second row.
    let (_, x, y) = texts.iter().find(|(v, ..)| *v == "First issue").copied().unwrap();
    assert!((50.0..110.0).contains(&x) && (184.0..192.0).contains(&y), "inside its cell: {x}, {y}");
    assert_eq!(v["lines"].as_array().map(Vec::len), Some(lines));
    assert_eq!(v["texts"].as_array().map(Vec::len), Some(texts.len()));
}

#[test]
fn a_text_wider_than_its_cell_is_refused_and_nothing_is_drawn() {
    let mut c = writer(0x7ab1f);
    let before = c.log().len();
    let m = c.refused(
        "execute",
        json!({"command": "drawtable", "params": {"at": [0, 100], "columns": [10], "rows": [8], "cells": [["A much longer text than ten"]]}}),
    );
    assert!(m.contains("does not fit its cell"), "{m}");
    assert_eq!(c.log().len(), before, "nothing recorded");
}
