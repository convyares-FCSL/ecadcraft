//! A company's title block comes in its library file and is used on every paper, as the built-in one is: for each frame that has none of its
//! own, in the width of its sheet, without the built-in's arrangement for narrow paper.

use ecad_canvas::doc::EntityKind;
use ecad_engine::dev::test_library::{MadeUp, ON_ISO};
use ecad_engine::pages::frame::{self, FrameInput};
use ecad_library::file::LibraryFile;
use ecad_model::document::book::Book;
use ecad_model::objects::styles::{StyleBody, StyleRecord};
use ecad_model::{LayerCopy, Library, Op, StyleCatalogue, StyleRef};
use serde_json::json;

use crate::common::H;

/// A strip 20 mm high: the company's name takes what the drawing number leaves.
const WORKS: &str = r#"
format = 1
key = "works"
name = "Example Works"
frame = "sheet"
size = [400, 20]
columns = [{ from = 0, size = "rest" }, { from = 340 }]
items = [
  { kind = "line", a = [0, 20], b = [400, 20], weight = "thick" },
  { kind = "line", a = [340, 0], b = [340, 20] },
  { kind = "text", at = { x = 0, y = 0, w = 340, h = 20 }, text = "Example Works", draw = { style = "title" } },
  { kind = "field", at = { x = 340, y = 0, w = 60, h = 20 }, bind = "project:drawing_number", own_caption = true, draw = { style = "value" } },
]
"#;

/// The project `h` with the made-up library as its company's, standing on the standard it has.
fn with_company(h: &mut H) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("works.ecadlib");
    MadeUp { files: vec![("title_blocks/works.toml", WORKS.to_string())], stands_on: ON_ISO, ..MadeUp::default() }.write(&path).unwrap();
    let file = LibraryFile::open(&path).unwrap();
    let mut copy = LayerCopy::default();
    for (frame, block) in file.title_blocks().unwrap() {
        let mut record = StyleRecord::empty(StyleCatalogue::Frame);
        if let StyleBody::Frame(f) = &mut record.body {
            f.title_block = Some(block);
        }
        copy.styles.entry(StyleCatalogue::Frame).or_default().insert(StyleRef::Builtin(frame), record);
    }
    let (id, before) = (file.header().id, h.doc().standard());
    let library =
        Library { name: "Example Works".parse().unwrap(), short: None, version: None, stands_on: before, off: Default::default(), copy: Some(copy) };
    h.project
        .apply_ops(
            &mut h.s,
            "Library",
            vec![Op::SetLibrary { id, before: None, after: Some(Box::new(library)) }, Op::SetStandard { before, after: Some(id) }],
        )
        .unwrap();
}

#[test]
fn a_company_s_title_block_from_its_library_is_on_every_paper() {
    let mut h = H::new(0x0c10);
    h.run("projectprops", json!({"drawing_number": "PS-E-002"})).unwrap();
    with_company(&mut h);
    let page = h.first_page();
    let frames = ["sheet", "sheet_a4", "sheet_a3", "sheet_a2"];
    let papers = ["A0", "A1", "A2", "A3", "A4", "A4 portrait", "A3 portrait", "Letter", "Letter portrait", "Legal", "Tabloid"];
    let cases = papers.iter().map(|p| ("sheet", Some(*p))).chain(frames.iter().map(|f| (*f, None)));
    for (style, paper) in cases {
        if let Some(paper) = paper {
            h.run("projectprops", json!({"sheet": paper})).unwrap();
        }
        h.run("setdefault", json!({"key": "print.frame.style", "value": style})).unwrap();
        let (doc, of) = (h.doc(), format!("{style} on {paper:?}"));
        let input = FrameInput::of(&doc, page, Book::of(&doc));
        let (parts, drawn) = frame::drawn(&input);
        assert_eq!((drawn.skipped, drawn.cut), (0, vec![]), "{of}");
        let m = input.draw.margins;
        let (left, right) = (m.left, f64::from(input.sheet.width) - m.right);
        let texts: Vec<(f64, String)> = parts
            .iter()
            .filter_map(|p| match &p.kind {
                EntityKind::Text(t) => Some((t.align_pt.unwrap_or(t.insert).x, t.value.clone())),
                _ => None,
            })
            .collect();
        let at = |words: &str| texts.iter().find(|(_, t)| t == words).unwrap_or_else(|| panic!("{of}: {words} in {texts:?}")).0;
        assert!(at("Example Works") < left + 10.0, "{of}");
        assert!((right - 60.0..right).contains(&at("PS-E-002")), "{of}: in its column at the right");
        let whole = |x: f64, y: f64| (x - y).abs() < 1e-9;
        let top = parts.iter().any(|p| {
            matches!(&p.kind, EntityKind::Line(l) if whole(l.a.y, m.bottom + 20.0) && whole(l.b.y, l.a.y) && whole(l.a.x.min(l.b.x), left) && whole(l.a.x.max(l.b.x), right))
        });
        assert!(top, "{of}: from edge to edge");
        assert_eq!(ecad_model::document::sheet::keep_out(&doc, page), 20.0, "{of}");
        h.check();
    }
    // Without its library the built-in one is back.
    let (id, before) = h.doc().standard().map(|id| (id, h.doc().libraries()[&id].clone())).unwrap();
    let iso = before.stands_on;
    let gone = vec![Op::SetStandard { before: Some(id), after: iso }, Op::SetLibrary { id, before: Some(Box::new(before)), after: None }];
    h.project.apply_ops(&mut h.s, "Standard", gone).unwrap();
    assert_ne!(ecad_model::document::sheet::keep_out(&h.doc(), page), 20.0);
}
