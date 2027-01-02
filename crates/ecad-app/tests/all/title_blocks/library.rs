//! In the app, headless (egui_kittest): Library ▸ Title
//! blocks lists the built-in read only; a frame made from it opens in the editor; a palette row
//! dropped on the block is selected on whole millimetres with Value, Style and Box on the right;
//! Sample off; Save is one transaction after the consequence line; Discard asks only when the
//! draft changed. Screenshots (the editor and a page with the house block) are written
//! when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists (never committed).

use crate::common::{ById, click_key as click, save_shot as save};
use std::path::PathBuf;
use std::sync::Arc;

use ecad_app::title_blocks::{self, fields, head, inspector};
use ecad_model::objects::title_block::BlockItem;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, harness_with, ok};

type H = Harness<'static, ecad_app::shell::app::App>;

fn fixture(deltas: Option<Deltas>) -> H {
    let mut h = harness_with(deltas);
    ok(
        &mut h,
        r#"projectprops {"title":"Pump station PS-04","drawing_number":"PS04-E-002","customer":"Northfield Water","status":"WIP","function":"PUMP","location":"CAB1"}"#,
    );
    let page = crate::canvas::mouse::doc(&mut h).page_order()[0].hex();
    ok(&mut h, &format!(r#"renamepage {{"page":"{page}","title":"Motor control"}}"#));
    h
}

#[test]
fn the_editor_drops_a_field_saves_once_and_keeps_built_ins_read_only() {
    let deltas: Deltas = Arc::default();
    let mut h = fixture(Some(deltas.clone()));
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from) {
        ok(&mut h, "zoom e");
        h.run_steps(4);
        save(&h, &deltas, "055-page-house.png");
        let pdf = dir.join("055-printed.pdf");
        let _ = h.state_mut().cad.run("printbook", serde_json::json!({"path": pdf.to_string_lossy(), "colour": "colour"}));
    }
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    assert!(h.query_by_id(title_blocks::CANVAS).is_some(), "the canvas is named");
    // The built-in is listed first and read only (I).
    let first = h.state().library.tb.rows.first().map(|r| r.id.clone());
    assert_eq!(first.as_deref(), Some("sheet"));
    assert!(h.state().library.tb.draft.as_ref().is_some_and(|d| d.builtin));
    assert!(h.query_by_id(inspector::SAVE).is_none(), "a built-in offers no Save");
    assert!(h.query_by_id(head::DELETE).is_none() && h.query_by_id(head::RENAME).is_none(), "nor Delete, nor Rename");
    // Copy: a new own frame opens.
    let n = crate::canvas::mouse::head(&mut h);
    click(&mut h, head::COPY);
    h.run_steps(3);
    assert_eq!(crate::canvas::mouse::head(&mut h), n + 1, "one transaction");
    let d = h.state().library.tb.draft.clone().expect("the copy is open");
    assert!(!d.builtin);
    let items = d.now.layout.items.len();
    // Discard is disabled while nothing changed; no consequence line.
    assert!(h.query_by_id(inspector::CONSEQUENCE).is_none());
    // Drop "Drawing number" at the next free place (double-click), on whole millimetres.
    h.state_mut().library.tb.canvas.drop_free = fields::PALETTE.iter().position(|r| r.label == "Drawing number");
    h.run_steps(4);
    let d = h.state().library.tb.draft.clone().unwrap();
    assert_eq!(d.now.layout.items.len(), items + 1);
    let i = *d.selected.iter().next().expect("the dropped field is selected");
    match d.now.layout.items.get(i) {
        Some(BlockItem::Field { at, bind, .. }) => {
            assert_eq!(bind.text(), "project:drawing_number");
            assert!([at.x, at.y, at.w, at.h].iter().all(|v| v.fract() == 0.0), "{at:?}");
        }
        other => panic!("{other:?}"),
    }
    // The right panel: Value, Style, Box.
    for name in [inspector::SOURCE, inspector::IFEMPTY, inspector::SIZE, inspector::ALIGN, inspector::COLOUR, inspector::BOX[0], inspector::BOX[3]] {
        assert!(h.query_by_id(name).is_some(), "{name}");
    }
    // For the board: the block's own Drawing no. field selected.
    if let Some(d) = h.state_mut().library.tb.draft.as_mut()
        && let Some(j) = d.now.layout.items.iter().position(|x| matches!(x, BlockItem::Field { bind, .. } if bind.text() == "project:drawing_number"))
    {
        d.selected = [j].into();
    }
    h.run_steps(3);
    save(&h, &deltas, "055-editor.png");
    // Sample off shows the binding names.
    click(&mut h, "Sample values");
    assert!(!h.state().library.tb.sample);
    save(&h, &deltas, "055-editor-sample-off.png");
    click(&mut h, "Sample values");
    // Nothing selected: the consequence line, then Save, one transaction.
    h.state_mut().library.tb.draft.as_mut().unwrap().selected.clear();
    h.run_steps(3);
    assert!(h.query_by_id(inspector::CONSEQUENCE).is_some(), "the consequence line before Save");
    let n = crate::canvas::mouse::head(&mut h);
    click(&mut h, inspector::SAVE);
    h.run_steps(3);
    assert_eq!(crate::canvas::mouse::head(&mut h), n + 1, "Save is one transaction");
    assert!(!h.state().library.tb.draft.as_ref().unwrap().changed());
    // Discard asks only when the draft changed.
    h.state_mut().library.tb.draft.as_mut().unwrap().now.name = "A3 Northfield".into();
    h.run_steps(3);
    click(&mut h, inspector::DISCARD);
    assert!(h.state().library.tb.ask_discard);
}

/// The editor has no controls for columns, rows and text styles: a copy of the built-in block has them, and keeps them through an edit.
#[test]
fn an_edit_keeps_the_columns_the_rows_and_the_text_styles() {
    use ecad_model::StyleRef;
    use ecad_model::objects::shipped_title_block::house;
    let mut h = fixture(None);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, head::COPY);
    h.run_steps(3);
    h.state_mut().library.tb.canvas.drop_free = fields::PALETTE.iter().position(|r| r.label == "Drawing number");
    h.run_steps(4);
    h.state_mut().library.tb.draft.as_mut().unwrap().selected.clear();
    h.run_steps(3);
    click(&mut h, inspector::SAVE);
    h.run_steps(3);
    let id = StyleRef::parse(&h.state().library.tb.draft.as_ref().unwrap().id).unwrap();
    let doc = crate::canvas::mouse::doc(&mut h);
    let block = ecad_model::document::sheet::own_block(&doc, &id).expect("the copy has its block");
    assert_eq!((&block.columns, &block.rows), (&house().columns, &house().rows));
    assert_eq!(block.items[..house().items.len()], house().items[..]);
    assert_eq!(block.items.len(), house().items.len() + 1);
}

/// The Logo tool places by a dragged box: a plain click on the block says so instead of doing nothing.
#[test]
fn a_click_with_the_logo_tool_says_to_drag_a_box() {
    let mut h = fixture(None);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, head::COPY);
    h.run_steps(3);
    h.state_mut().library.tb.tool = title_blocks::Tool::Logo;
    h.run_steps(2);
    let centre = h.get_by_id(title_blocks::CANVAS).rect().center();
    crate::common::click(&mut h, centre);
    h.run_steps(3);
    let said = h.state().library.tb.notice.clone().expect("a notice");
    assert!(said.contains(title_blocks::Tool::Logo.label()), "{said}");
    assert!(h.state().library.tb.dxf.is_none(), "a click opens no prompt");
    assert!(h.query_all_by_label(&said).next().is_some(), "the notice is shown");
}

/// The Logo tool's DXF prompt closes on Cancel, with a path typed and a refusal shown: no prompt is left (not
/// the Import DXF one either) and nothing is placed.
#[test]
fn the_logo_prompt_closes_on_cancel() {
    let mut h = fixture(None);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, head::COPY);
    h.run_steps(3);
    let items = h.state().library.tb.draft.as_ref().unwrap().now.layout.items.len();
    h.state_mut().library.tb.dxf = Some(title_blocks::DxfAsk {
        path: "C:\\nowhere\\logo.dxf".into(),
        logo_at: Some(ecad_model::objects::title_block::Rect { x: 10.0, y: 10.0, w: 30.0, h: 15.0 }),
        error: Some("not found".into()),
        ..title_blocks::DxfAsk::default()
    });
    h.run_steps(3);
    click(&mut h, title_blocks::LOGO_CANCEL);
    h.run_steps(3);
    assert!(h.state().library.tb.dxf.is_none(), "the prompt is closed");
    assert!(h.query_by_id(title_blocks::LOGO_CANCEL).is_none());
    assert_eq!(h.state().library.tb.draft.as_ref().unwrap().now.layout.items.len(), items, "nothing placed");
}

/// The Line tool takes two clicks, as the symbol builder's does: the first click starts the line, the
/// second ends it, one line added.
#[test]
fn the_line_tool_takes_two_clicks() {
    let mut h = fixture(None);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, head::COPY);
    h.run_steps(3);
    h.state_mut().library.tb.tool = title_blocks::Tool::Line;
    h.run_steps(2);
    let items = h.state().library.tb.draft.as_ref().unwrap().now.layout.items.len();
    let c = h.get_by_id(title_blocks::CANVAS).rect().center();
    crate::common::click(&mut h, c);
    h.run_steps(2);
    assert!(h.state().library.tb.canvas.board.is_busy(), "the first click starts the line");
    crate::common::click(&mut h, c + eframe::egui::vec2(120.0, 0.0));
    h.run_steps(3);
    let d = h.state().library.tb.draft.clone().unwrap();
    assert_eq!(d.now.layout.items.len(), items + 1, "the second click adds one line");
    assert!(matches!(d.now.layout.items.last(), Some(BlockItem::Line { .. })));
    assert!(!h.state().library.tb.canvas.board.is_busy());
}

/// The title block editor has the page's tools: shapes are drawn, trimmed, turned and copied there as on a page, and
/// what they make is saved with the block.
#[test]
fn the_pages_tools_draw_and_change_a_title_block() {
    use ecad_model::objects::title_block::TitleBlockLayout;
    use ecad_model::{Primitive, Pt};
    use eframe::egui::{Event, Key, Modifiers};
    use title_blocks::Tool;

    let deltas: Deltas = std::sync::Arc::default();
    let mut h = fixture(crate::pages::project_panel::shots().map(|_| deltas.clone()));
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, head::COPY);
    h.run_steps(3);
    h.state_mut().library.tb.draft.as_mut().unwrap().now.layout = TitleBlockLayout::blank(180.0, 40.0);
    h.run_steps(3);
    let tool = |h: &mut H, t: Tool| {
        h.state_mut().library.tb.tool = t;
        h.run_steps(2);
    };
    let at = |h: &mut H, x: f64, y: f64| {
        let p = h.state().library.tb.canvas.view.unwrap().at(x, y);
        crate::common::click(h, p);
        h.run_steps(2);
    };
    let key = |h: &mut H, m: Modifiers, k: Key| {
        h.key_press_modifiers(m, k);
        h.run_steps(3);
    };
    let items = |h: &H| h.state().library.tb.draft.as_ref().unwrap().now.layout.items.clone();
    let line = |a, b| BlockItem::Line { a, b, weight: Default::default() };

    tool(&mut h, Tool::Rectangle);
    at(&mut h, 10.0, 10.0);
    at(&mut h, 30.0, 20.0);
    assert!(matches!(&items(&h)[..], [BlockItem::Shape { shape: Primitive::Polyline { closed: true, .. }, .. }]), "one rectangle, not four lines");
    tool(&mut h, Tool::Line);
    at(&mut h, 2.0, 15.0);
    at(&mut h, 40.0, 15.0);
    tool(&mut h, Tool::Trim);
    at(&mut h, 35.0, 15.0);
    assert_eq!(items(&h)[1], line((2.0, 15.0), (30.0, 15.0)), "up to the rectangle");
    tool(&mut h, Tool::Circle);
    at(&mut h, 60.0, 20.0);
    at(&mut h, 65.0, 20.0);
    assert!(matches!(items(&h)[2], BlockItem::Shape { shape: Primitive::Circle { radius, .. }, .. } if (radius - 5.0).abs() < 1e-9));

    // R turns what is selected, as on a page, and Select stays on.
    tool(&mut h, Tool::Select);
    at(&mut h, 5.0, 15.0);
    key(&mut h, Modifiers::NONE, Key::R);
    assert_eq!(items(&h)[1], line((16.0, 1.0), (16.0, 29.0)));
    assert_eq!(h.state().library.tb.tool, Tool::Select);
    key(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(items(&h)[1], line((2.0, 15.0), (30.0, 15.0)));

    // A copy goes where it is clicked, until Enter. A click on a circle means its centre.
    tool(&mut h, Tool::Copy);
    at(&mut h, 60.0, 25.0);
    at(&mut h, 80.0, 25.0);
    at(&mut h, 100.0, 25.0);
    key(&mut h, Modifiers::NONE, Key::Enter);
    let now = items(&h);
    assert_eq!(now.len(), 5);
    assert!(matches!(now[4], BlockItem::Shape { shape: Primitive::Circle { center, .. }, .. } if center.dist(Pt::new(100.0, 25.0)) < 1e-9));

    // A letter that is an option of the tool answers it: C closes the polyline.
    tool(&mut h, Tool::Polyline);
    for (x, y) in [(120.0, 10.0), (140.0, 10.0), (140.0, 30.0)] {
        at(&mut h, x, y);
    }
    h.event(Event::PointerMoved(h.state().library.tb.canvas.view.unwrap().at(125.0, 28.0)));
    h.run_steps(4);
    save(&h, &deltas, "title-block-polyline.png");
    key(&mut h, Modifiers::NONE, Key::C);
    let shut = |i: &BlockItem| matches!(i, BlockItem::Shape { shape: Primitive::Polyline { closed: true, vertices, .. }, .. } if vertices.len() == 3);
    assert!(items(&h).last().is_some_and(shut));
    tool(&mut h, Tool::Select);
    at(&mut h, 130.0, 10.0);
    h.run_steps(4);
    save(&h, &deltas, "title-block-shapes.png");

    let d = h.state().library.tb.draft.as_ref().unwrap();
    d.now.layout.check().unwrap();
    let kept: TitleBlockLayout = serde_json::from_value(serde_json::to_value(&d.now.layout).unwrap()).unwrap();
    assert_eq!(kept, d.now.layout);
}

/// A notice comes from the same list as the fields: it is a text in a box, selected, and its words are typed next.
#[test]
fn a_notice_is_placed_from_the_list() {
    let mut h = fixture(None);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, head::COPY);
    h.run_steps(3);
    let (i, row) = fields::PALETTE.iter().enumerate().find(|(_, r)| r.drops == fields::Drops::Notice).unwrap();
    h.state_mut().library.tb.canvas.drop_free = Some(i);
    h.run_steps(4);
    let d = h.state().library.tb.draft.as_ref().unwrap();
    let at = *d.selected.iter().next().expect("it is selected");
    let Some(BlockItem::Text { at, text, .. }) = d.now.layout.items.get(at) else { panic!("a text") };
    assert_eq!((at.w, at.h), row.size());
    assert!(!text.is_empty());
}

/// With Select, a drag moves what it starts on, a grip stretches it, and a drag over nothing selects by a window; each
/// change is one step.
#[test]
fn a_drag_moves_stretches_and_selects_in_a_title_block() {
    use ecad_model::objects::title_block::{Rect, TitleBlockLayout};
    use eframe::egui::{Event, Modifiers, PointerButton};

    let mut h = fixture(None);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, head::COPY);
    h.run_steps(3);
    let line = BlockItem::Line { a: (60.0, 10.0), b: (90.0, 10.0), weight: Default::default() };
    let text = |x, y, w, h| BlockItem::Text { at: Rect::new(x, y, w, h), text: "Aa".into(), draw: Default::default() };
    h.state_mut().library.tb.draft.as_mut().unwrap().now.layout =
        TitleBlockLayout { items: vec![text(10.0, 10.0, 30.0, 8.0), line.clone()], ..TitleBlockLayout::blank(180.0, 40.0) };
    h.run_steps(3);
    let drag = |h: &mut H, from: (f64, f64), to: (f64, f64)| {
        let v = h.state().library.tb.canvas.view.unwrap();
        let (a, b) = (v.at(from.0, from.1), v.at(to.0, to.1));
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for e in [Event::PointerMoved(a), button(a, true), Event::PointerMoved(a + (b - a) * 0.5), Event::PointerMoved(b), button(b, false)] {
            h.event(e);
            h.run_steps(1);
        }
        h.run_steps(2);
    };
    let items = |h: &H| h.state().library.tb.draft.as_ref().unwrap().now.layout.items.clone();
    drag(&mut h, (25.0, 14.0), (45.0, 24.0));
    assert_eq!(items(&h)[0], text(30.0, 20.0, 30.0, 8.0), "picked anywhere inside");
    drag(&mut h, (60.0, 20.0), (70.0, 15.0));
    assert_eq!(items(&h)[0], text(30.0, 15.0, 40.0, 13.0), "by its corner");
    assert_eq!(items(&h)[1], line);
    drag(&mut h, (5.0, 5.0), (120.0, 35.0));
    assert_eq!(h.state().library.tb.draft.as_ref().unwrap().selected, [0, 1].into());
    let d = h.state_mut().library.tb.draft.as_mut().unwrap();
    assert!(d.undo() && d.undo());
    assert_eq!(d.now.layout.items[0], text(10.0, 10.0, 30.0, 8.0));
    // The Field tool's box asks for its field where it was drawn.
    h.state_mut().library.tb.tool = title_blocks::Tool::Field;
    h.run_steps(2);
    drag(&mut h, (100.0, 20.0), (140.0, 30.0));
    assert_eq!(h.state().library.tb.canvas.field_menu.map(|(r, _)| r), Some(Rect::new(100.0, 20.0, 40.0, 10.0)));
}
