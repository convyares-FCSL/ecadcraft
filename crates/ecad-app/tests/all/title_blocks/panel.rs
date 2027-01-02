//! What the right panel of the title block editor changes: the size and the caption of a text, the rows of a table, and the columns and the rows of the block.

use ecad_app::title_blocks::{inspector, rulers, tracks};
use ecad_model::objects::shipped_title_block::house;
use ecad_model::objects::title_block::{Axis, BlockItem, BlockText, RevRows, TextDraw, TitleBlockLayout, TrackSize};

use crate::canvas::mouse::Deltas;
use crate::common::{ById, press_id as press, save_both};
use crate::title_blocks::on_sheet::{H, block, corner, editor, show_on};

/// Select the item that `is` finds.
fn select(h: &mut H, is: impl Fn(&BlockItem) -> bool) -> usize {
    let i = block(h).items.iter().position(is).unwrap();
    h.state_mut().library.tb.draft.as_mut().unwrap().selected = [i].into();
    h.run_steps(3);
    i
}

fn bound(to: &'static str) -> impl Fn(&BlockItem) -> bool {
    move |i| matches!(i, BlockItem::Field { bind, .. } if bind.text() == to)
}

fn draw(h: &H, i: usize) -> TextDraw {
    match &block(h).items[i] {
        BlockItem::Field { draw, .. } | BlockItem::Text { draw, .. } => *draw,
        other => panic!("{other:?}"),
    }
}

/// Choose `words`, one of a few choices side by side.
fn choose(h: &mut H, words: &str) {
    use egui_kittest::kittest::Queryable;
    h.get_by_role_and_label(eframe::egui::accesskit::Role::RadioButton, words).click();
    h.run_steps(4);
}

#[test]
fn a_text_takes_a_style_or_a_height_and_a_field_its_own_caption_a_typed_one_or_none() {
    let mut h = editor(house(), None);
    let i = select(&mut h, bound("page:title"));
    let was = block(&h);
    let ed = &h.state().library.tb;
    let shown = draw_of(&ed.lay.fitted(&was).layout, i);
    assert_eq!(draw(&h, i).style, Some(BlockText::Title));
    assert!(h.query_by_id(inspector::STYLE).is_some() && h.query_by_id(inspector::HEIGHT).is_none());

    // A height: as high and as bold as its style was, and one that is offered.
    choose(&mut h, "Height");
    let now = draw(&h, i);
    assert_eq!(now, shown, "nothing changes on the sheet");
    assert!(h.query_by_id(inspector::SIZE).is_some() && h.query_by_id(inspector::BOLD).is_some());
    choose(&mut h, "3.5");
    assert_eq!((draw(&h, i).size, draw(&h, i).bold), (3.5, shown.bold));
    // And a style again: the nearest one, or any.
    choose(&mut h, "Text style");
    assert!(draw(&h, i).style.is_some());
    while h.state_mut().library.tb.draft.as_mut().unwrap().undo() {}
    h.run_steps(3);
    assert_eq!(block(&h), was);

    // The caption.
    let caption = |h: &H| match &block(h).items[i] {
        BlockItem::Field { label, own_caption, .. } => (label.clone(), *own_caption),
        other => panic!("{other:?}"),
    };
    assert_eq!(caption(&h), (None, true));
    choose(&mut h, "Typed");
    let (typed, own) = caption(&h);
    assert!(!own && typed.is_some_and(|t| !t.is_empty()), "what it said is there to be typed over");
    assert!(h.query_by_id(inspector::LABEL_TEXT).is_some());
    choose(&mut h, "None");
    assert_eq!(caption(&h), (None, false));
    choose(&mut h, "Its own");
    assert_eq!(block(&h), was);
}

fn draw_of(b: &TitleBlockLayout, i: usize) -> TextDraw {
    match &b.items[i] {
        BlockItem::Field { draw, .. } | BlockItem::Text { draw, .. } => *draw,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_table_of_revisions_has_its_rows_from_settings_or_its_own() {
    let mut h = editor(house(), None);
    let i = select(&mut h, |i| matches!(i, BlockItem::RevTable { .. }));
    let rows = |h: &H| match &block(h).items[i] {
        BlockItem::RevTable { rows, .. } => *rows,
        other => panic!("{other:?}"),
    };
    assert_eq!(rows(&h), RevRows::Settings);
    press(&mut h, inspector::ROWS_FROM);
    assert!(matches!(rows(&h), RevRows::Count(n) if n > 1), "as many as there were");
    press(&mut h, inspector::ROWS_FROM);
    assert_eq!(&block(&h), house());
}

/// A click on a part of a ruler picks it, and the panel says where its size comes from and changes it.
#[test]
fn a_column_is_picked_on_the_ruler_and_changed_in_the_panel() {
    let mut h = editor(house(), None);
    let was = block(&h);
    let drawn = was.columns.iter().position(|t| t.size == TrackSize::ProjectColumn).unwrap();
    select(&mut h, bound("project:title"));
    press(&mut h, &rulers::part_id(Axis::Columns, drawn + 1));
    assert_eq!(h.state().library.tb.canvas.track, Some((Axis::Columns, drawn)));
    assert!(h.state().library.tb.draft.as_ref().unwrap().selected.is_empty(), "one thing at a time");
    assert!(h.query_by_id(tracks::VALUE).is_some());

    // As drawn: as wide as it is on the sheet, which stays as it is.
    let shown = |h: &H| h.state().library.tb.lay.fitted(&block(h)).columns.iter().map(|s| s.size()).collect::<Vec<_>>();
    let before = shown(&h);
    press(&mut h, tracks::AS_DRAWN);
    assert_eq!(block(&h).columns[drawn].size, TrackSize::Drawn);
    assert_eq!(shown(&h), before);
    assert!(h.query_by_id(tracks::SIZE).is_some() && h.query_by_id(tracks::VALUE).is_none());

    // It takes what is left, and no other does.
    press(&mut h, tracks::WHAT_IS_LEFT);
    let rest = |h: &H| block(h).columns.iter().enumerate().filter(|(_, t)| t.size == TrackSize::Rest).map(|(i, _)| i).collect::<Vec<_>>();
    assert_eq!(rest(&h), [drawn]);
    press(&mut h, tracks::LEAST);
    assert!(block(&h).columns[drawn].least.is_some());

    // From Settings again, with the way there.
    press(&mut h, tracks::FROM_SETTINGS);
    assert_eq!(block(&h).columns[drawn].size, TrackSize::ProjectColumn, "the value that no other column has");
    assert!(h.query_by_id(tracks::CHANGE).is_some());

    // Two of it, and one again: nothing that is drawn moves in the block.
    let (count, items) = (block(&h).columns.len(), block(&h).items);
    press(&mut h, tracks::SPLIT);
    assert_eq!(block(&h).columns.len(), count + 1);
    press(&mut h, tracks::JOIN);
    assert_eq!((block(&h).columns.len(), block(&h).items), (count, items));

    // Every step is taken back, and a click on the block lets the column go.
    while h.state_mut().library.tb.draft.as_mut().unwrap().undo() {}
    h.run_steps(3);
    assert_eq!(block(&h), was);
    let at = h.state().library.tb.canvas.view.unwrap().at(-10.0, -5.0);
    crate::common::click(&mut h, at);
    h.run_steps(3);
    assert_eq!(h.state().library.tb.canvas.track, None);
}

/// A block that says nothing of its columns is one of them, which is made two; the edge goes to a line of the block.
#[test]
fn a_plain_block_gets_columns_and_an_edge_goes_to_a_line() {
    let mut plain = TitleBlockLayout::blank(180.0, 40.0);
    plain.items.push(BlockItem::Line { a: (63.0, 0.0), b: (63.0, 40.0), weight: Default::default() });
    let mut h = editor(&plain, None);
    press(&mut h, &rulers::part_id(Axis::Columns, 1));
    assert!(block(&h).columns.is_empty());
    press(&mut h, tracks::SPLIT);
    assert_eq!(block(&h).columns.iter().map(|t| t.from).collect::<Vec<_>>(), [0.0, 90.0]);
    let edge = h.get_by_id(&rulers::edge_id(Axis::Columns, 1)).rect().center();
    let v = h.state().library.tb.canvas.view.unwrap();
    let to = eframe::egui::pos2(v.at(63.4, 0.0).x, edge.y);
    crate::title_blocks::view::drag(&mut h, eframe::egui::PointerButton::Primary, edge, to);
    let now = block(&h);
    assert_eq!((now.columns[1].from, &now.items), (63.0, &plain.items));

    // Rows: a height from Settings needs one that takes what is left, and that is said.
    press(&mut h, &rulers::part_id(Axis::Rows, 1));
    press(&mut h, tracks::SPLIT);
    press(&mut h, tracks::FROM_SETTINGS);
    assert!(h.state().library.tb.notice.is_some());
    assert!(block(&h).rows.iter().all(|t| t.size == TrackSize::Drawn), "nothing was changed");
    press(&mut h, tracks::WHAT_IS_LEFT);
    assert_eq!(block(&h).rows.iter().filter(|t| t.size == TrackSize::Rest).count(), 1);
    assert!(h.state().library.tb.notice.is_none());
}

/// A column that a sheet has no room for is there to be picked.
#[test]
fn a_column_that_is_left_out_is_still_picked() {
    let mut h = editor(house(), None);
    show_on(&mut h, "Letter");
    let out = h.state().library.tb.lay.fitted(&block(&h)).columns.iter().position(|s| s.is_out()).expect("Letter has no room for the revisions");
    press(&mut h, &rulers::part_id(Axis::Columns, out + 1));
    assert_eq!(h.state().library.tb.canvas.track, Some((Axis::Columns, out)));
    press(&mut h, tracks::LEAST);
    assert_eq!(block(&h).columns[out].least, None);
    press(&mut h, tracks::LEAST);
    press(&mut h, tracks::AS_DRAWN);
    assert!(!h.state().library.tb.lay.fitted(&block(&h)).columns[out].is_out(), "it is as wide as it is drawn, and the others share");
}

/// Pictures of the panel and the rulers, when a folder is given for them.
#[test]
fn the_rulers_and_the_panel_are_pictured() {
    let deltas = Deltas::default();
    if crate::common::shots().is_none() {
        return;
    }
    let mut h = editor(house(), Some(deltas.clone()));
    let part = |t: TrackSize| house().columns.iter().position(|c| c.size == t).unwrap() + 1;
    for (name, sheet, pick) in [
        ("column-from-settings", "A3", Some((Axis::Columns, part(TrackSize::ProjectColumn)))),
        ("column-what-is-left", "Tabloid", Some((Axis::Columns, part(TrackSize::Rest)))),
        ("column-left-out", "Letter", Some((Axis::Columns, part(TrackSize::Rest)))),
        ("row", "A3", Some((Axis::Rows, 1))),
        ("portrait", "A4 portrait", None),
    ] {
        show_on(&mut h, sheet);
        if let Some((axis, n)) = pick {
            press(&mut h, &rulers::part_id(axis, n));
        }
        save_both(&mut h, &deltas, name);
    }
    show_on(&mut h, "A3");
    select(&mut h, bound("page:title"));
    save_both(&mut h, &deltas, "text-style-own-caption");
    choose(&mut h, "Height");
    choose(&mut h, "Typed");
    save_both(&mut h, &deltas, "height-typed-caption");
    select(&mut h, |i| matches!(i, BlockItem::RevTable { .. }));
    save_both(&mut h, &deltas, "revision-table");
    let mut h = editor(&corner(), Some(deltas.clone()));
    save_both(&mut h, &deltas, "corner-rulers");
}
