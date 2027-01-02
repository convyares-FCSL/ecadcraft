//! The picture of a frame in Settings is the frame a page is drawn in (docs/user/pages.md, "Frames").

use crate::common::H;
use ecad_canvas::doc::Drawing;
use ecad_drawing_style::catalogues::frame::draw_of;
use ecad_engine::pages::preview::{block_drawing, frame_drawing, preview_drawing};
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

/// The picture of the title block in Settings (docs/user/projects.md, "The pages of Settings").
#[test]
fn the_picture_of_a_title_block_is_the_one_the_page_prints() {
    use ecad_canvas::doc::EntityKind;
    use std::collections::BTreeMap;
    let mut h = H::new(0x5e9);
    let page = h.p(|p| p.active_page()).unwrap();
    h.run("projectprops", serde_json::json!({"title": "Transfer pumps", "customer": "A customer with a name that takes two lines"})).unwrap();
    let doc = h.doc();
    // Each text with its style, which has its weight, and the font of that style.
    let texts = |d: &Drawing| -> Vec<String> {
        let font = |style: &str| d.text_styles.iter().find(|s| s.name.eq_ignore_ascii_case(style)).map(|s| s.font.clone());
        let text = |e: &ecad_canvas::doc::Entity| match &e.kind {
            EntityKind::Text(t) => {
                Some(format!("{} {} {} {:?} {:?} {:?}", t.value, t.height, t.width_factor, font(&t.style), e.common.lineweight, e.common.color))
            }
            _ => None,
        };
        d.model.iter().filter_map(|e| text(e)).collect()
    };
    let printed = texts(&h.p(|p| preview_drawing(p, page)).unwrap());
    let pictured = texts(&h.p(|p| block_drawing(p, page, &BTreeMap::new())));
    assert!(pictured.iter().any(|t| t.starts_with("Transfer pumps ")) && pictured.iter().any(|t| t.starts_with("Project title ")), "{pictured:?}");
    for text in &pictured {
        assert!(printed.contains(text), "{text} is not as on the page: {printed:?}");
    }
    // What is typed and not written yet is drawn too, and the project stays as it is.
    let typed = BTreeMap::from([("title".to_string(), " Dosing pumps ".to_string())]);
    let now = texts(&h.p(|p| block_drawing(p, page, &typed)));
    assert!(now.iter().any(|t| t.starts_with("Dosing pumps ")) && !now.iter().any(|t| t.starts_with("Transfer pumps ")), "{now:?}");
    assert_eq!(h.doc(), doc);
}

/// The ready-made frames with a paper of their own change no page that was there: a project that picked none has the frame it had
/// on the sheet it had, and the A3 one draws the same page.
#[test]
fn the_ready_made_frames_leave_the_pages_as_they_print() {
    use ecad_drawing_style::catalogues::frame::CATALOGUE;
    use ecad_model::document::sheet::{SIZED_FRAMES, frame_spec, own_sheet};
    use ecad_model::{SheetSpec, StyleRef};
    // What the frames are drawn for is what their fields say.
    let fields: Vec<_> = CATALOGUE.builtins.iter().filter_map(|b| b.value("sheet").map(|v| (b.id, v))).collect();
    assert_eq!(fields, SIZED_FRAMES.map(|(id, sheet)| (id, ecad_model::registry::Value::Text(sheet))));
    assert_eq!(CATALOGUE.builtins[0].id, "sheet", "what a project has until it picks another");

    let mut h = H::new(0x5e8);
    let page = h.p(|p| p.active_page()).unwrap();
    for sheet in ["A3", "A4", "A2 portrait"] {
        h.run("projectprops", serde_json::json!({"sheet": sheet})).unwrap();
        let doc = h.doc();
        assert_eq!(frame_style(&doc, page), StyleRef::Builtin("sheet".into()), "{sheet}");
        assert_eq!((sheet_of(&doc, page), frame_spec(&doc, &frame_style(&doc, page))), (own_sheet(&doc, page), None), "{sheet}");
    }
    h.run("projectprops", serde_json::json!({"sheet": "A3"})).unwrap();
    let was = drawn(&h.p(|p| preview_drawing(p, page)).unwrap());
    let pick = |h: &mut H, id: &str| {
        h.run("setdefault", serde_json::json!({"key": "print.frame.style", "level": "project", "value": id})).unwrap();
        (sheet_of(&h.doc(), page), drawn(&h.p(|p| preview_drawing(p, page)).unwrap()))
    };
    assert_eq!(pick(&mut h, "sheet_a3"), (SheetSpec::default(), was.clone()));
    for (id, paper) in [("sheet_a4", "A4"), ("sheet_a2", "A2")] {
        let (sheet, now) = pick(&mut h, id);
        assert_eq!(Ok(sheet), SheetSpec::parse(paper).map_err(|_| ()));
        assert_ne!(now, was);
    }
}
