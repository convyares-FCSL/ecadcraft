//! What the right panel of the title block editor changes: the size and the caption of a text, and the rows of a table.

use ecad_app::title_blocks::inspector;
use ecad_model::objects::shipped_title_block::house;
use ecad_model::objects::title_block::{BlockItem, BlockText, RevRows, TextDraw, TitleBlockLayout};

use crate::common::{ById, press_id as press};
use crate::title_blocks::on_sheet::{H, block, editor};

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
