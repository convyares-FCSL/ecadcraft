//! The title block editor shows a block on a sheet as it prints there, and what is changed on that sheet goes back to the block.

use ecad_app::title_blocks::{self, Tool, fields, head};
use ecad_model::document::sheet::SheetSpec;
use ecad_model::objects::shipped_title_block::house;
use ecad_model::objects::title_block::{BlockItem, TitleBlockLayout};
use eframe::egui::{Event, Key, PointerButton};

use crate::canvas::mouse::{Deltas, harness_with, ok};
use crate::common::{ById, click_key, save_both};
use crate::title_blocks::view::drag;

pub(crate) type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The block in the corner of the sheet that the engine's tests have.
pub(crate) const CORNER: &str = include_str!("../../../../ecad-engine/tests/all/title_blocks/corner_block.json");

/// The editor with a block of the project's own open.
pub(crate) fn editor(block: &TitleBlockLayout, deltas: Option<Deltas>) -> H {
    let mut h = harness_with(deltas);
    ok(
        &mut h,
        r#"projectprops {"title":"Pump station","drawing_number":"PS-E-002","project_number":"P-1043","customer":"Example Ltd","status":"ISSUED","company":"Northfield Panels","site":"Hall 3"}"#,
    );
    ok(&mut h, r#"titleblock {"new":{"from":"blank","sheet":"A3","name":"Mine"}}"#);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    let id = h.state().library.tb.rows.iter().find(|r| r.name == "Mine").unwrap().id.clone();
    ok(&mut h, &format!(r#"titleblock {{"id":"{id}","body":{}}}"#, serde_json::to_string(block).unwrap()));
    h.run_steps(3);
    h.state_mut().tb_open(&id);
    h.run_steps(4);
    h
}

pub(crate) fn corner() -> TitleBlockLayout {
    serde_json::from_str(CORNER).unwrap()
}

pub(crate) fn show_on(h: &mut H, paper: &str) {
    h.state_mut().library.tb.lay.show_on = Some(SheetSpec::preset(paper).unwrap());
    h.run_steps(4);
}

pub(crate) fn block(h: &H) -> TitleBlockLayout {
    h.state().library.tb.draft.as_ref().unwrap().now.layout.clone()
}

/// The box on the sheet of the field filled from `bind`, and its place in the block.
fn field(h: &H, bind: &str) -> (title_blocks::BlockRect, usize) {
    let ed = &h.state().library.tb;
    let d = ed.draft.as_ref().unwrap();
    let fitted = ed.lay.fitted(&d.now.layout);
    let is = |i: &BlockItem| matches!(i, BlockItem::Field { bind: b, .. } if b.text() == bind);
    let at = fitted.layout.items.iter().position(is).unwrap();
    (fitted.layout.items[at].bounds().unwrap(), fitted.from[at])
}

#[test]
fn a_block_that_was_only_looked_at_is_saved_as_it_was() {
    for of in [house().clone(), corner()] {
        let mut h = editor(&of, None);
        for paper in ["A3", "Tabloid", "A4 portrait", "Letter"] {
            show_on(&mut h, paper);
            assert!(h.state().library.tb.picture.as_ref().is_some_and(|p| !p.drawing().model.is_empty()), "{paper}: it is drawn");
            // A click on a field picks it.
            let (r, _) = field(&h, "project:title");
            let at = h.state().library.tb.canvas.view.unwrap().at(r.x + r.w / 2.0, r.y + r.h / 2.0);
            crate::common::click(&mut h, at);
            h.run_steps(3);
            assert_eq!(h.state().library.tb.draft.as_ref().unwrap().selected.len(), 1, "{paper}");
            assert_eq!(block(&h), of, "{paper}");
        }
        assert!(!h.state().library.tb.draft.as_ref().unwrap().changed());
    }
}

/// On Tabloid, which is ANSI B, the strip is wider than it is drawn, and on Letter it has no room for the revisions: a field moved there is where it was put, and
/// the rest of the block is as it was, what the sheet leaves out too.
#[test]
fn what_is_moved_on_a_sheet_stands_there_and_nothing_else_moves() {
    for paper in ["Tabloid", "Letter"] {
        let mut h = editor(house(), None);
        show_on(&mut h, paper);
        let (was, i) = field(&h, "revision:rev");
        let v = h.state().library.tb.canvas.view.unwrap();
        let middle = (was.x + was.w / 2.0, was.y + was.h / 2.0);
        drag(&mut h, PointerButton::Primary, v.at(middle.0, middle.1), v.at(middle.0 - 20.0, middle.1 + 4.0));
        let (now, same) = field(&h, "revision:rev");
        assert_eq!(same, i, "{paper}: in its place in the list");
        let by = (now.x - was.x, now.y - was.y);
        assert!((by.0 + 20.0).abs() <= 1.0 && (by.1 - 4.0).abs() <= 1.0, "{paper}: moved by {by:?}");
        let b = block(&h);
        assert_eq!((b.size, &b.columns, &b.rows, &b.narrow), (house().size, &house().columns, &house().rows, &house().narrow));
        for (k, (now, was)) in b.items.iter().zip(&house().items).enumerate() {
            assert_eq!(now == was, k != i, "{paper}: item {k}");
        }
        assert!(h.state_mut().library.tb.draft.as_mut().unwrap().undo());
        assert_eq!(&block(&h), house());
    }
}

/// On portrait A4 the strip has an arrangement of its own: that one is shown, and changed.
#[test]
fn a_narrow_sheet_shows_and_changes_its_own_arrangement() {
    let mut h = editor(house(), None);
    show_on(&mut h, "A4 portrait");
    let (r, i) = field(&h, "project:title");
    let v = h.state().library.tb.canvas.view.unwrap();
    drag(&mut h, PointerButton::Primary, v.at(r.x + 10.0, r.y + 6.0), v.at(r.x + 10.0, r.y + 9.0));
    let b = block(&h);
    assert_eq!(b.items, house().items);
    let (now, was) = (&b.narrow.as_ref().unwrap().block.items, &house().narrow.as_ref().unwrap().block.items);
    assert_eq!(now.iter().zip(was).enumerate().filter(|(_, (a, b))| a != b).map(|(k, _)| k).collect::<Vec<_>>(), [i]);
    // Back on A3 nothing is selected of the other arrangement.
    show_on(&mut h, "A3");
    assert!(h.state().library.tb.draft.as_ref().unwrap().selected.is_empty());
}

/// What is added stands where it was put on the sheet, also in a column that is wider there than it is drawn; Delete takes that away alone.
#[test]
fn what_is_added_on_a_sheet_stands_there_and_is_taken_away_alone() {
    let mut h = editor(house(), None);
    show_on(&mut h, "Tabloid");
    let last = |h: &H| {
        let ed = &h.state().library.tb;
        let fitted = ed.lay.fitted(&block(h));
        (block(h).items.len() - house().items.len(), fitted.layout.items.last().unwrap().clone())
    };
    let v = h.state().library.tb.canvas.view.unwrap();
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    for (row, size) in [("Customer", (40.0, 8.0)), ("Notice", (80.0, 7.5)), ("Revision table, 4 rows", (120.0, 25.0))] {
        h.state_mut().library.tb.canvas.drop_free = fields::PALETTE.iter().position(|r| r.label == row);
        h.run_steps(4);
        let (more, item) = last(&h);
        let r = item.bounds().unwrap();
        assert_eq!(more, 1, "{row}");
        assert!(near(r.w, size.0) && near(r.h, size.1), "{row}: {r:?}");
        // A field says its own caption.
        assert!(!matches!(block(&h).items.last(), Some(BlockItem::Field { own_caption: false, .. })));
        // The words of a notice are typed next: the keys are the block's again once that is left.
        crate::common::nothing_focused(&mut h);
        h.event(Event::PointerMoved(v.at(-5.0, 5.0)));
        h.run_steps(1);
        h.key_press(Key::Delete);
        h.run_steps(3);
        assert_eq!(&block(&h), house(), "{row}");
    }
    h.state_mut().library.tb.tool = Tool::Line;
    for at in [(31.0, 11.0), (61.0, 11.0)] {
        crate::common::click(&mut h, v.at(at.0, at.1));
        h.run_steps(2);
    }
    let (more, line) = last(&h);
    let r = line.bounds().unwrap();
    assert_eq!(more, 1);
    assert!(near(r.x, 31.0) && near(r.w, 30.0) && near(r.y, 11.0), "{r:?}");
}

/// Pictures of both blocks, when a folder is given for them.
#[test]
fn both_blocks_are_pictured_on_three_sheets() {
    let deltas = Deltas::default();
    if crate::common::shots().is_none() {
        return;
    }
    for (name, of) in [("house", house().clone()), ("corner", corner())] {
        let mut h = editor(&of, Some(deltas.clone()));
        for paper in ["A3", "Tabloid", "A4 portrait"] {
            show_on(&mut h, paper);
            save_both(&mut h, &deltas, &format!("{name}-{}", paper.replace(' ', "-")));
        }
        h.state_mut().library.tb.sample = false;
        show_on(&mut h, "A3");
        save_both(&mut h, &deltas, &format!("{name}-names"));
        assert!(h.query_by_id(head::SHOW_ON).is_some());
        click_key(&mut h, head::SHOW_ON);
    }
}
