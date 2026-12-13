//! In the app, headless (egui_kittest): Library ▸ Title
//! blocks lists the built-in read only; a frame made from it opens in the editor; a palette row
//! dropped on the block is selected on whole millimetres with Value, Style and Box on the right;
//! Sample off; Save is one transaction after the consequence line; Discard asks only when the
//! draft changed. Screenshots (the editor and a page with the house block) are written
//! when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists (never committed).

use crate::common::ById;
use std::path::PathBuf;
use std::sync::Arc;

use ecad_app::title_blocks::{self, inspector, list};
use ecad_model::objects::title_block::BlockItem;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, harness_with, head, ok, shot};

type H = Harness<'static, ecad_app::shell::app::App>;

fn save(h: &H, deltas: &Deltas, name: &str) {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from) else { return };
    if std::fs::create_dir_all(&dir).is_ok() && shot(h, deltas, &dir.join(name)).is_none() {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

fn click(h: &mut H, label: &str) {
    crate::common::get_by_key(h, label).click();
    h.run_steps(3);
}

fn fixture(deltas: Option<Deltas>) -> H {
    let mut h = harness_with(deltas);
    h.state_mut().set_cad_chrome(false);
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
    assert!(h.query_by_id(&format!("{}.a3", inspector::DUPLICATE)).is_some(), "but Duplicate for…");
    // Duplicate for A3: a new own frame opens.
    let n = head(&mut h);
    click(&mut h, &format!("{}.a3", inspector::DUPLICATE));
    h.run_steps(3);
    assert_eq!(head(&mut h), n + 1, "one transaction");
    let d = h.state().library.tb.draft.clone().expect("the copy is open");
    assert!(!d.builtin);
    let items = d.now.layout.items.len();
    // Discard is disabled while nothing changed; no consequence line.
    assert!(h.query_by_id(inspector::CONSEQUENCE).is_none());
    // Drop "Drawing number" at the next free place (double-click), on whole millimetres.
    h.state_mut().library.tb.canvas.drop_free = list::PALETTE.iter().position(|r| r.label == "Drawing number");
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
    let n = head(&mut h);
    click(&mut h, inspector::SAVE);
    h.run_steps(3);
    assert_eq!(head(&mut h), n + 1, "Save is one transaction");
    assert!(!h.state().library.tb.draft.as_ref().unwrap().changed());
    // Discard asks only when the draft changed.
    h.state_mut().library.tb.draft.as_mut().unwrap().now.name = "A3 Northfield".into();
    h.run_steps(3);
    click(&mut h, inspector::DISCARD);
    assert!(h.state().library.tb.ask_discard);
}

/// The Logo tool places by a dragged box: a plain click on the block says so instead of doing nothing.
#[test]
fn a_click_with_the_logo_tool_says_to_drag_a_box() {
    let mut h = fixture(None);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, &format!("{}.a3", inspector::DUPLICATE));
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
    click(&mut h, &format!("{}.a3", inspector::DUPLICATE));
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
    click(&mut h, &format!("{}.a3", inspector::DUPLICATE));
    h.run_steps(3);
    h.state_mut().library.tb.tool = title_blocks::Tool::Line;
    h.run_steps(2);
    let items = h.state().library.tb.draft.as_ref().unwrap().now.layout.items.len();
    let c = h.get_by_id(title_blocks::CANVAS).rect().center();
    crate::common::click(&mut h, c);
    h.run_steps(2);
    assert!(h.state().library.tb.canvas.line_from.is_some(), "the first click starts the line");
    crate::common::click(&mut h, c + eframe::egui::vec2(120.0, 0.0));
    h.run_steps(3);
    let d = h.state().library.tb.draft.clone().unwrap();
    assert_eq!(d.now.layout.items.len(), items + 1, "the second click adds one line");
    assert!(matches!(d.now.layout.items.last(), Some(BlockItem::Line { .. })));
    assert!(h.state().library.tb.canvas.line_from.is_none());
}
