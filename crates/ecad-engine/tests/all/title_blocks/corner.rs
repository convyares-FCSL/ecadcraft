//! A title block 190 mm wide in the corner of the sheet, as drawings in the US have it: the record says all of it, and it stands in the right
//! corner with its own lines on every paper.

use ecad_canvas::doc::EntityKind;
use ecad_engine::pages::frame::{self, FrameInput};
use ecad_model::document::book::Book;
use serde_json::{Value, json};

use crate::common::H;

/// The corner block, for a project and a company that are made up.
pub(crate) const CORNER: &str = include_str!("corner_block.json");

pub(crate) fn filled(seed: u64) -> H {
    let mut h = H::new(seed);
    let notice = "Property of Northfield Panels. Not to be copied or shown to others without written consent.";
    h.run(
        "projectprops",
        json!({
            "title": "Pump station", "drawing_number": "PS-E-002", "project_number": "P-1043", "customer": "Example Ltd", "status": "ISSUED",
            "company": "Northfield Panels", "notice": notice,
        }),
    )
    .unwrap();
    h.run("pageprops", json!({"title": "Motor feeders and their overload relays, the pumps of the second stage and the spare way"})).unwrap();
    h
}

/// The lines and texts of the first page's title block: each as its box, its weight and its words.
fn block_of(h: &mut H) -> (FrameInput, Vec<([f64; 4], Option<u16>, String)>) {
    let (doc, page) = (h.doc(), h.first_page());
    let input = FrameInput::of(&doc, page, Book::of(&doc));
    let (parts, drawn) = frame::drawn(&input);
    assert_eq!((drawn.skipped, drawn.cut), (0, vec![]), "every item is drawn, and no value is cut");
    let mut bare = input.clone();
    bare.block.layout = std::sync::Arc::new(Default::default());
    let border = frame::drawn(&bare).0.len();
    let shown = parts.iter().skip(border).filter_map(|p| match &p.kind {
        EntityKind::Line(l) => Some(([l.a.x.min(l.b.x), l.a.y.min(l.b.y), l.a.x.max(l.b.x), l.a.y.max(l.b.y)], p.weight, String::new())),
        EntityKind::Text(t) => {
            let at = t.align_pt.unwrap_or(t.insert);
            Some(([at.x, at.y, at.x, at.y], None, t.value.clone()))
        }
        _ => None,
    });
    let shown = shown.collect();
    (input, shown)
}

#[test]
fn a_corner_block_stands_in_the_right_corner_on_every_paper() {
    let mut h = filled(0x0571);
    let fields = json!({"block": "bottom_right", "border_weight": "0.5", "inner_weight": "0.25"});
    h.run("setstyle", json!({"catalogue": "frame", "id": "sheet", "fields": fields})).unwrap();
    let body: Value = serde_json::from_str(CORNER).unwrap();
    h.run("titleblock", json!({"id": "sheet", "layer": "project", "body": body})).unwrap();
    for (sheet, width) in [("A3", 420.0), ("A4 portrait", 210.0), ("Letter", 279.0), ("Letter portrait", 216.0), ("Tabloid", 432.0)] {
        h.run("projectprops", json!({"sheet": sheet})).unwrap();
        let (input, shown) = block_of(&mut h);
        assert_eq!(f64::from(input.sheet.width), width, "{sheet}");
        let m = input.draw.margins;
        let (right, left) = (width - m.right, width - m.right - 190.0);
        assert!(left >= m.left - 1e-9, "{sheet}: it is inside the frame");
        for (b, _, words) in &shown {
            let inside = b[0] >= left - 1e-9 && b[2] <= right + 1e-9 && b[1] >= m.bottom - 1e-9 && b[3] <= m.bottom + 60.0 + 1e-9;
            assert!(inside, "{sheet}: {words} {b:?}");
        }
        let has = |line: [f64; 4], weight| shown.iter().any(|(b, w, _)| b.iter().zip(line).all(|(a, b)| (a - b).abs() < 1e-9) && *w == Some(weight));
        assert!(has([right, m.bottom, right, m.bottom + 60.0], 50), "{sheet}: its right edge, in the frame's thick line");
        assert!(has([left + 58.0, m.bottom + 23.5, right, m.bottom + 23.5], 25), "{sheet}: a line inside it, in the thin one");
        let texts: Vec<&str> = shown.iter().map(|(_, _, t)| t.as_str()).filter(|t| !t.is_empty()).collect();
        for want in ["Pump station", "PS-E-002", "P-1043", "Example Ltd", "ISSUED", "Northfield Panels", "1 of 1", "Sheet", "Title", "Drawn"] {
            assert!(texts.contains(&want), "{sheet}: {want} in {texts:?}");
        }
        // The notice is on three lines and the title on two.
        assert!(texts.iter().any(|t| t.starts_with("Property of")) && texts.iter().any(|t| t.ends_with("consent.")), "{texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("Motor")) && texts.iter().any(|t| t.ends_with("spare way")), "{texts:?}");
        assert_eq!(ecad_model::document::sheet::keep_out(&h.doc(), h.first_page()), 60.0, "{sheet}");
        h.check();
    }
}

/// A page type may have another frame's title block: it stands where that frame has it, and in that frame's lines.
#[test]
fn a_page_type_s_title_block_keeps_its_own_place_and_lines() {
    let mut h = filled(0x0572);
    let own = h.run("titleblock", json!({"new": {"from": "blank", "sheet": "A3", "name": "Corner"}})).unwrap()["id"].as_str().unwrap().to_string();
    let body: Value = serde_json::from_str(CORNER).unwrap();
    h.run("titleblock", json!({"id": own, "body": body, "fields": {"border_weight": "0.7", "inner_weight": "0.18"}})).unwrap();
    h.run("setstyle", json!({"catalogue": "page", "id": "schematic", "fields": {"title_block": own}})).unwrap();
    let (input, shown) = block_of(&mut h);
    assert_eq!(ecad_model::document::sheet::frame_style(&h.doc(), h.first_page()).text(), "sheet", "the page keeps its frame");
    let right = f64::from(input.sheet.width) - input.draw.margins.right;
    let lines: Vec<_> = shown.iter().filter(|(_, w, _)| w.is_some()).collect();
    assert!(lines.iter().all(|(b, _, _)| b[0] >= right - 190.0 - 1e-9), "it stands in the right corner: {lines:?}");
    let weights: std::collections::BTreeSet<_> = lines.iter().filter_map(|(_, w, _)| *w).collect();
    assert_eq!(weights, [18, 70].into(), "in the lines of its own frame");
}
