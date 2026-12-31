//! The picture of a frame in Settings is the frame a page is drawn in (docs/user/pages.md, "Frames").

use crate::common::H;
use ecad_canvas::doc::Drawing;
use ecad_drawing_style::catalogues::frame::draw_of;
use ecad_engine::pages::preview::{frame_drawing, preview_drawing};
use ecad_model::document::sheet::{frame_style, sheet_of};

fn drawn(d: &Drawing) -> Vec<String> {
    let mut all: Vec<String> = d.model.iter().map(|e| format!("{:?}", e.kind)).collect();
    all.sort();
    all
}

#[test]
fn the_picture_of_a_frame_is_what_a_page_with_nothing_on_it_shows() {
    let mut h = H::new(0x5e7);
    let page = h.p(|p| p.active_page()).unwrap();
    let doc = h.doc();
    let (id, sheet) = (frame_style(&doc, page), sheet_of(&doc, page));
    let look = draw_of(&doc, &id);
    let picture = h.p(|p| frame_drawing(p, page, &id, look.clone(), sheet));
    assert!(!picture.model.is_empty());
    assert_eq!(drawn(&picture), drawn(&h.p(|p| preview_drawing(p, page)).unwrap()));

    // A look that is typed and not written yet is drawn too, and the project stays as it is.
    let mut wider = look;
    wider.margins.left += 15.0;
    assert_ne!(drawn(&h.p(|p| frame_drawing(p, page, &id, wider, sheet))), drawn(&picture));
    assert_eq!(h.doc(), doc);
}
