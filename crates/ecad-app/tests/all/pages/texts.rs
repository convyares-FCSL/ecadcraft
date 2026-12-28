//! Notes and texts by hand on the demo: several lines typed where the text stands, its card, and find and replace.

use ecad_canvas::geom::Vec2;
use ecad_model::{ItemKind, PageId, Primitive, TextHAlign};
use eframe::egui::{Event, Key, Modifiers, Pos2};
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::Deltas;
use crate::common::{ById, by_id};
use crate::pages::project_panel::{doc, head, key, ok, pointer, take};
use crate::shell::on_the_demo::H;

pub(crate) fn demo(deltas: Deltas, page: usize) -> (tempfile::TempDir, H, PageId) {
    let (tmp, mut h) = crate::plc::counts_on_the_demo::demo(deltas);
    let page = doc(&mut h).page_order()[page];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    h.state_mut().submit_command("zoom {\"mode\":\"extents\"}");
    h.run_steps(4);
    (tmp, h, page)
}

fn typed(h: &mut H, words: &str) {
    h.event(Event::Text(words.into()));
    h.run_steps(2);
}

pub(crate) fn at(h: &H, x: f64, y: f64) -> Pos2 {
    h.state().cad.canvas.xf.unwrap().to_screen(Vec2::new(x, y))
}

pub(crate) fn click(h: &mut H, p: Pos2) {
    for pressed in [None, Some(true), Some(false)] {
        pointer(h, p, pressed);
    }
    h.run_steps(3);
}

/// The texts drawn on `page` with `words` in them.
fn texts(h: &mut H, page: PageId, words: &str) -> Vec<Primitive> {
    let d = doc(h);
    let of = |i: &ecad_model::Item| match &i.kind {
        ItemKind::Primitive(p @ Primitive::Text { value, .. }) if value.contains(words) => Some(p.clone()),
        _ => None,
    };
    d.items_on(page).filter_map(|(_, i)| of(i)).collect()
}

fn value(p: &Primitive) -> &str {
    let Primitive::Text { value, .. } = p else { panic!("{p:?}") };
    value
}

/// TEXT, a click, its height and rotation: then the words are typed on the page, Enter starting a new line. A click beside
/// them finishes, a double click opens them again, Ctrl+Enter finishes, and Esc leaves the text as it was.
#[test]
fn a_note_of_several_lines_is_typed_on_the_page() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h, page) = demo(deltas.clone(), 2);
    // A test's frames are a quarter of a second apart.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    let n = head(&mut h);
    h.state_mut().submit_command("text");
    h.run_steps(2);
    let place = at(&h, 40.0, 60.0);
    click(&mut h, place);
    for answer in ["2.5", "0"] {
        h.state_mut().submit_command(answer);
        h.run_steps(3);
    }
    assert!(h.state().cad.canvas.words.is_some(), "the words are typed on the page");
    typed(&mut h, "NOTE: all wires not marked");
    key(&mut h, Key::Enter, Modifiers::NONE);
    typed(&mut h, "are 0.5 mm2.");
    key(&mut h, Key::Enter, Modifiers::NONE);
    typed(&mut h, "See page 4.");
    assert_eq!(head(&mut h), n, "nothing is written while typing");
    let _ = take(&h, &deltas, "note-1-typing.png");
    let beside = at(&h, 200.0, 30.0);
    click(&mut h, beside);
    let made = texts(&mut h, page, "NOTE");
    assert_eq!(made.iter().map(value).collect::<Vec<_>>(), ["NOTE: all wires not marked\nare 0.5 mm2.\nSee page 4."]);
    assert_eq!(head(&mut h), n + 1, "one step");
    assert!(h.state().cad.canvas.words.is_none() && h.state().cad.session.running.is_none(), "the click beside it ends it");

    let on_it = at(&h, 45.0, 61.0);
    let open = |h: &mut H| {
        // Long after any click before it.
        h.run_steps(40);
        crate::common::click(h, on_it);
        crate::common::click(h, on_it);
        h.run_steps(4);
        assert!(h.state().cad.canvas.words.is_some(), "a double click opens the words");
    };
    open(&mut h);
    key(&mut h, Key::End, Modifiers::COMMAND);
    typed(&mut h, " and 5.");
    key(&mut h, Key::Enter, Modifiers::COMMAND);
    h.run_steps(3);
    assert_eq!(value(&texts(&mut h, page, "NOTE")[0]).lines().last(), Some("See page 4. and 5."));
    assert!(h.state().cad.session.running.is_none());
    open(&mut h);
    typed(&mut h, "nothing of this");
    key(&mut h, Key::Escape, Modifiers::NONE);
    h.run_steps(3);
    assert!(h.state().cad.canvas.words.is_none() && h.state().cad.session.running.is_none());
    assert_eq!(head(&mut h), n + 2, "Esc leaves it as it was");
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(3);
    let _ = take(&h, &deltas, "note-2-done.png");
}

/// The card of a picked text: a width makes its lines wrap, and it is aligned.
#[test]
fn the_card_of_a_picked_text_sets_its_width_and_alignment() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h, page) = demo(deltas.clone(), 2);
    let says = "NOTE: all wires not marked are 0.5 mm2 and blue. Control voltage 24 V DC, see page 4.";
    ok(&mut h, &format!(r#"text {{"at":[40,70],"text":"{says}","height":2.5}}"#));
    let on_it = at(&h, 45.0, 71.0);
    click(&mut h, on_it);
    h.state_mut().open_card(ecad_app::shell::cards::Card::Device);
    h.run_steps(5);
    h.get_by_id(ecad_app::inspector::texts::WIDTH).click();
    h.run_steps(2);
    typed(&mut h, "45");
    key(&mut h, Key::Enter, Modifiers::NONE);
    h.run_steps(4);
    let set = |h: &mut H| match &texts(h, page, "NOTE")[0] {
        Primitive::Text { width, halign, at, .. } => (*width, *halign, at.x),
        _ => unreachable!(),
    };
    assert_eq!(set(&mut h), (Some(45.0), TextHAlign::Left, 40.0));
    h.get_by_id(&format!("{}.right", ecad_app::inspector::texts::ALIGN)).click();
    h.run_steps(4);
    assert_eq!(set(&mut h), (Some(45.0), TextHAlign::Right, 85.0), "it stays in its place");
    let _ = take(&h, &deltas, "note-3-card.png");
}

/// Ctrl+F: the list shows what a replacement would change, a click on a row goes to its page, a row's tick leaves it out,
/// and one undo takes the replacement back.
#[test]
fn find_and_replace_lists_goes_there_and_replaces_in_one_step() {
    use ecad_app::pages::find_text as ids;
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h, page) = demo(deltas.clone(), 2);
    let other = doc(&mut h).page_order()[3];
    ok(&mut h, r#"text {"at":[40,60],"text":"Old pump room, first\nsee the old plan","height":2.5}"#);
    h.state_mut().show_page(other).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"text {"at":[40,60],"text":"Old pump room, second","height":2.5}"#);
    let (before, n) = (doc(&mut h), head(&mut h));
    key(&mut h, Key::F, Modifiers::COMMAND);
    h.run_steps(3);
    typed(&mut h, "old p");
    h.get_by_id(ids::WITH).click();
    h.run_steps(2);
    typed(&mut h, "New p");
    h.run_steps(3);
    let rows = |h: &H| (0..9).filter(|i| h.query_by_id(&format!("{}.{i}", ids::ROW)).is_some()).count();
    assert_eq!(rows(&h), 2);
    let _ = take(&h, &deltas, "find-and-replace.png");
    h.get_by_id(&format!("{}.0", ids::ROW)).click();
    h.run_steps(4);
    assert_eq!(h.state().panel.active, Some(page), "a click goes to the text's page");
    assert_eq!(head(&mut h), n, "nothing is changed yet");
    h.get(by_id(&format!("{}.1", ids::TICK))).click();
    h.run_steps(3);
    h.get_by_id(ids::REPLACE).click();
    h.run_steps(4);
    assert_eq!(texts(&mut h, page, "New pump room").len(), 1);
    assert_eq!(value(&texts(&mut h, page, "New pump room")[0]), "New pump room, first\nsee the New plan");
    assert_eq!(texts(&mut h, other, "Old pump room").len(), 1, "its tick is off");
    assert_eq!(head(&mut h), n + 1, "one step");
    ok(&mut h, "u");
    assert!(doc(&mut h) == before, "one undo");
}
