//! What the title block editor shows is what a page prints: one drawing, for the strip of the base and for a block in the corner.

use ecad_canvas::doc::{Entity, EntityKind};
use ecad_drawing_style::title_blocks::Sizes;
use ecad_engine::pages::frame::FrameText;
use ecad_engine::pages::preview::{BlockOn, block_picture, preview_drawing};
use ecad_model::document::sheet::{self, SheetSpec};
use ecad_model::objects::shipped_title_block::house;
use ecad_model::objects::title_block::TitleBlockLayout;
use ecad_model::{Pt, StyleRef};
use serde_json::json;

use crate::title_blocks::corner::{CORNER, filled};

/// Each line, text and picture, moved by `by`: its points to a thousandth of a millimetre, its words, and its look.
fn said<'a>(entities: impl Iterator<Item = &'a Entity>, by: Pt) -> Vec<String> {
    let p = |x: f64, y: f64| format!("{:.3},{:.3}", x + by.x + 0.0, y + by.y + 0.0);
    let one = |e: &Entity| {
        let shape = match &e.kind {
            EntityKind::Line(l) => format!("line {} {}", p(l.a.x, l.a.y), p(l.b.x, l.b.y)),
            EntityKind::Text(t) => {
                let at = t.align_pt.unwrap_or(t.insert);
                format!("text {} {:.3} {:.3} {:?} {} {}", p(at.x, at.y), t.height, t.width_factor, (t.halign, t.valign), t.style, t.value)
            }
            EntityKind::LwPolyline(l) => l.vertices.iter().map(|v| p(v.p.x, v.p.y)).collect::<Vec<_>>().join(" "),
            other => panic!("{other:?}"),
        };
        format!("{shape} {:?} {:?}", e.common.lineweight, e.common.color)
    };
    entities.map(one).collect()
}

#[test]
fn the_editor_s_picture_is_what_the_page_prints() {
    let corner: TitleBlockLayout = serde_json::from_str(CORNER).unwrap();
    let mut h = filled(0x0573);
    h.run("setstyle", json!({"catalogue": "frame", "id": "sheet", "fields": {"block": "bottom_right"}})).unwrap();
    for (name, block) in [("house", house()), ("corner", &corner)] {
        h.run("titleblock", json!({"id": "sheet", "layer": "project", "body": block})).unwrap();
        for paper in ["A3", "Tabloid", "A4 portrait"] {
            h.run("projectprops", json!({"sheet": paper})).unwrap();
            let page = h.first_page();
            let spec = SheetSpec::preset(paper).unwrap();
            let (mut printed, shown, cut) = h.p(|p| {
                let doc = p.ledger.document();
                let margins = sheet::margins_of(doc, page);
                let fitted = Sizes::of(doc, *FrameText::of(doc)).fitted(block, sheet::frame_width(&spec, &margins));
                let on = BlockOn { frame: &StyleRef::Builtin("sheet".into()), sheet: spec, colours: p.display.sheet, names: false };
                let picture = block_picture(p, page, &fitted.layout, &on);
                let right = f64::from(spec.width) - margins.right;
                let to = Pt::new(fitted.layout.size.0 - right, -margins.bottom);
                let page = preview_drawing(p, page).unwrap();
                let frame: Vec<Entity> =
                    page.model.iter().filter(|e| e.common.layer == ecad_electrical::pages::frames::LAYER).map(|e| (**e).clone()).collect();
                (said(frame.iter(), to), said(picture.drawing.model.iter().map(|e| &**e), Pt::new(0.0, 0.0)), picture.cut.len())
            });
            assert_eq!(cut, 0, "{name} on {paper}: nothing is cut");
            assert!(shown.len() > block.items.len() / 2, "{name} on {paper}: {} parts", shown.len());
            // The page has its border first, then the block, and nothing else on that layer.
            let block_of_page = printed.split_off(printed.len() - shown.len());
            assert_eq!(block_of_page, shown, "{name} on {paper}");
        }
    }
}
