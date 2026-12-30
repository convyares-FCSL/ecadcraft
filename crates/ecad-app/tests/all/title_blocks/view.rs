//! The view of the title block editor: the mouse and the keys move and zoom the block as they do a page, and what is
//! clicked, dragged and snapped is right at any zoom.

use ecad_app::title_blocks::{self, Tool};
use ecad_model::objects::title_block::{BlockItem, Rect, TitleBlockLayout};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{harness_with, ok};
use crate::common::ById;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The editor on a block of the project's own that holds one text.
fn editor() -> H {
    let mut h = harness_with(None);
    ok(&mut h, r#"titleblock {"new":{"from":"blank","sheet":"A3","name":"Mine"}}"#);
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    let id = h.state().library.tb.rows.iter().find(|r| r.name == "Mine").unwrap().id.clone();
    h.state_mut().tb_open(&id);
    h.state_mut().library.tb.draft.as_mut().unwrap().now.layout =
        TitleBlockLayout { items: vec![text(100.0, 20.0)], ..TitleBlockLayout::blank(180.0, 40.0) };
    h.run_steps(3);
    h
}

fn text(x: f64, y: f64) -> BlockItem {
    BlockItem::Text { at: Rect::new(x, y, 30.0, 8.0), text: "Aa".into(), draw: Default::default() }
}

fn view(h: &H) -> title_blocks::View {
    h.state().library.tb.canvas.view.unwrap()
}

fn items(h: &H) -> Vec<BlockItem> {
    h.state().library.tb.draft.as_ref().unwrap().now.layout.items.clone()
}

fn wheel(h: &mut H, at: Pos2, lines: f32) {
    h.event(Event::PointerMoved(at));
    h.run_steps(1);
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: vec2(0.0, lines),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(2);
}

pub(crate) fn drag(h: &mut H, button: PointerButton, a: Pos2, b: Pos2) {
    let press = |pos, pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
    for e in [Event::PointerMoved(a), press(a, true), Event::PointerMoved(a + (b - a) * 0.5), Event::PointerMoved(b), press(b, false)] {
        h.event(e);
        h.run_steps(1);
    }
    h.run_steps(2);
}

#[test]
fn the_wheel_zooms_at_the_pointer_and_what_is_picked_and_dragged_follows() {
    let mut h = editor();
    let fitted = view(&h);
    let at = fitted.at(110.0, 24.0);
    wheel(&mut h, at, 6.0);
    let near = view(&h);
    assert!(near.k > fitted.k * 1.5, "{} to {}", fitted.k, near.k);
    let (x, y) = near.mm(at);
    assert!((x - 110.0).abs() < 0.01 && (y - 24.0).abs() < 0.01, "what was under the pointer stays there: {x} {y}");

    // A drag goes by whole millimetres of the block, near and far.
    drag(&mut h, PointerButton::Primary, near.at(110.0, 24.0), near.at(113.2, 25.9));
    assert_eq!(items(&h), [text(103.0, 22.0)]);
    let at = view(&h).at(110.0, 24.0);
    wheel(&mut h, at, -12.0);
    let far = view(&h);
    assert!(far.k < fitted.k);
    drag(&mut h, PointerButton::Primary, far.at(110.0, 24.0), far.at(100.0, 14.0));
    assert_eq!(items(&h), [text(93.0, 12.0)]);

    // Beyond every step there is an end, both ways.
    for lines in [400.0, -800.0] {
        wheel(&mut h, at, lines);
        assert!((0.3..70.0).contains(&view(&h).k), "{}", view(&h).k);
    }
}

#[test]
fn the_middle_button_moves_the_view_and_nothing_else() {
    let mut h = editor();
    let was = view(&h);
    let (a, by) = (was.at(110.0, 24.0), vec2(40.0, -25.0));
    for tool in [Tool::Select, Tool::Field, Tool::Line] {
        h.state_mut().library.tb.tool = tool;
        h.run_steps(2);
        let was = view(&h);
        drag(&mut h, PointerButton::Middle, a, a + by);
        assert!((view(&h).o - (was.o + by)).length() < 0.1, "{tool:?}");
        assert_eq!(view(&h).k, was.k);
        assert_eq!(items(&h), [text(100.0, 20.0)], "{tool:?}");
        assert!(h.state().library.tb.canvas.box_from.is_none() && h.state().library.tb.canvas.field_menu.is_none(), "{tool:?}");
    }
}

#[test]
fn fit_shows_the_whole_block_again() {
    let mut h = editor();
    let fitted = view(&h);
    let at = fitted.at(110.0, 24.0);
    let away = |h: &mut H| {
        wheel(h, at, 5.0);
        assert_ne!(view(h), fitted);
    };
    // The page's key, also with the pointer elsewhere; F is no longer the Field tool's.
    away(&mut h);
    h.event(Event::PointerMoved(egui::pos2(5.0, 400.0)));
    h.run_steps(1);
    h.key_press(Key::F);
    h.run_steps(3);
    assert_eq!(view(&h), fitted);
    assert_eq!(h.state().library.tb.tool, Tool::Select);
    // The middle button pressed twice.
    away(&mut h);
    // Each event has a frame of its own here, a quarter of a second long.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 5.0);
    for pressed in [true, false, true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Middle, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
    assert_eq!(view(&h), fitted);
    // The buttons, as in the bar under a page.
    away(&mut h);
    h.get_by_label("Fit the title block").click();
    h.run_steps(3);
    assert_eq!(view(&h), fitted);
    h.get_by_label("Zoom in").click();
    h.run_steps(3);
    assert!(view(&h).k > fitted.k);
    // Shift+F shows what is selected.
    h.state_mut().library.tb.draft.as_mut().unwrap().selected = [0].into();
    h.key_press_modifiers(Modifiers::SHIFT, Key::F);
    h.run_steps(3);
    let middle = h.get_by_id(title_blocks::CANVAS).rect().center();
    let (x, y) = view(&h).mm(middle);
    assert!((x - 115.0).abs() < 0.1 && (y - 24.0).abs() < 0.1, "{x} {y}");
    // Another block opens fitted.
    ok(&mut h, r#"titleblock {"new":{"from":"blank","sheet":"A3","name":"Other"}}"#);
    h.run_steps(3);
    let other = h.state().library.tb.rows.iter().find(|r| r.name == "Other").unwrap().id.clone();
    h.state_mut().tb_open(&other);
    h.run_steps(3);
    h.state_mut().library.tb.draft.as_mut().unwrap().now.layout = TitleBlockLayout::blank(180.0, 40.0);
    h.run_steps(3);
    assert_eq!(view(&h), fitted);
}
