//! The width of the panels at each side: one drag of an edge sets every panel there, in every workspace.

use ecad_app::shell::app::App;
use ecad_app::shell::cards::{Card, Column};
use ecad_app::shell::layout::{LEFT_FLOAT_W, RIGHT_W_PUBLISH, RIGHT_W_WIDE, SIDE_LEAST};
use ecad_app::shell::left::{RESET_LAYOUT, edge_id};
use ecad_app::shell::{ShellState, Tab, Workspace};
use eframe::egui::{CursorIcon, Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::harness_with;

type H = Harness<'static, App>;

/// The middle of the edge of `side`, as drawn.
fn edge(h: &H, side: Column) -> Pos2 {
    let pieces = Card::ALL.into_iter().map(Some).chain([None]);
    pieces.filter_map(|c| h.ctx.read_response(edge_id(side, c))).next().expect("the edge is there").rect.center()
}

fn button(h: &mut H, at: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

/// Drag the edge of `side` by `by` px.
fn drag(h: &mut H, side: Column, by: f32) {
    let from = edge(h, side);
    h.event(Event::PointerMoved(from));
    h.run_steps(2);
    button(h, from, true);
    h.run_steps(1);
    for i in 1..=4 {
        h.event(Event::PointerMoved(from + vec2(by * i as f32 / 4.0, 0.0)));
        h.run_steps(1);
    }
    button(h, from + vec2(by, 0.0), false);
    h.run_steps(3);
}

fn width(h: &H, card: Card) -> f32 {
    h.state().shell.slots.unwrap().card_heads[card.index()].width()
}

fn window() -> H {
    let mut h = harness_with(None);
    h.set_size(vec2(1920.0, 1080.0));
    h.run_steps(3);
    h
}

/// Every panel at a side takes the width dragged, the page's clear middle follows, and the other side stays.
#[test]
fn a_drag_of_the_edge_sets_every_panel_of_that_side() {
    let mut h = window();
    h.state_mut().open_card(Card::Devices);
    h.run_steps(3);
    let before = h.state().shell.slots.unwrap();
    let right = width(&h, Card::Device);
    let at = edge(&h, Column::Left);
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    assert_eq!(h.output().platform_output.cursor_icon, CursorIcon::ResizeHorizontal);
    drag(&mut h, Column::Left, 100.0);
    for c in [Card::Browser, Card::Devices, Card::SymbolLibrary, Card::History] {
        assert!((width(&h, c) - LEFT_FLOAT_W - 100.0).abs() <= 1.0, "{c:?}: {}", width(&h, c));
    }
    assert_eq!(width(&h, Card::Device), right, "the right side stays");
    let after = h.state().shell.slots.unwrap();
    assert!((after.clear().left() - before.clear().left() - 100.0).abs() <= 1.0, "the page's clear middle follows");
}

/// Both sides go down to the same least width, and stay there when the drag goes on past the window's own edge.
#[test]
fn a_drag_past_the_windows_edge_leaves_the_least_width() {
    let mut h = window();
    drag(&mut h, Column::Left, -900.0);
    drag(&mut h, Column::Right, 900.0);
    assert_eq!((width(&h, Card::Browser), width(&h, Card::Device)), (SIDE_LEAST, SIDE_LEAST));
}

/// The width is every workspace's; a view whose content needs more keeps its own; a double-click gives the defaults back.
#[test]
fn the_width_is_every_workspaces_and_a_double_click_gives_the_default() {
    let mut h = window();
    drag(&mut h, Column::Right, -140.0);
    let w = width(&h, Card::Device);
    let slots = |h: &mut H, ws: Workspace| {
        h.state_mut().choose_workspace(ws);
        h.run_steps(3);
        h.state().shell.slots.unwrap()
    };
    assert_eq!(slots(&mut h, Workspace::Terminals).right.width(), w);
    assert_eq!(slots(&mut h, Workspace::Release).right.width(), w);
    drag(&mut h, Column::Right, 600.0);
    let narrow = h.state().shell.slots.unwrap().right.width();
    assert_eq!(narrow, RIGHT_W_PUBLISH, "Publish keeps what its settings need");
    // Elsewhere the panels go on to their least, whatever is cut off there.
    assert_eq!(slots(&mut h, Workspace::Terminals).right.width(), narrow);
    drag(&mut h, Column::Right, 600.0);
    let least = h.state().shell.slots.unwrap().right.width();
    assert_eq!(least, SIDE_LEAST);
    let at = edge(&h, Column::Right);
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
    // A frame of the harness takes longer than the time between the clicks of a double-click.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 5.0);
    for _ in 0..2 {
        for pressed in [true, false] {
            button(&mut h, at, pressed);
            h.run_steps(1);
        }
    }
    h.run_steps(2);
    assert_eq!(h.state().shell.slots.unwrap().right.width(), RIGHT_W_WIDE);
}

/// No wider than a third of the window; kept with the window's other settings; Reset layout puts the default back.
#[test]
fn the_width_has_an_end_is_kept_and_reset_layout_puts_it_back() {
    let mut h = window();
    drag(&mut h, Column::Left, 1200.0);
    let window = h.state().shell.slots.unwrap().title_bar.width();
    assert_eq!(width(&h, Card::Browser), window / 3.0, "a third of the window");
    let (again, line) = ShellState::from_stored(Some(&h.state().shell.state.to_stored()));
    assert_eq!((again.side_width, line), (h.state().shell.state.side_width, None));
    h.state_mut().shell.state.set_tab(Tab::View);
    h.state_mut().ribbon.panels = true;
    h.run_steps(3);
    h.get_by_label(RESET_LAYOUT).click();
    h.run_steps(3);
    assert_eq!(width(&h, Card::Browser), LEFT_FLOAT_W);
}

/// A drag leaves the drawing where it is; Fit then puts the sheet between the panels as they stand.
#[test]
fn fit_puts_the_sheet_between_the_panels() {
    let mut h = window();
    let sheet = |h: &H| {
        let d = h.state().cad.session.doc().unwrap();
        let frame = d.model.iter().filter(|e| e.common.layer == ecad_electrical::pages::frames::LAYER);
        let b = frame.fold(ecad_canvas::geom::Bounds2::default(), |b, e| b.union(&ecad_canvas::doc::entity_bounds(d, e, 0)));
        let xf = h.state().cad.canvas.xf.unwrap();
        eframe::egui::Rect::from_two_pos(xf.to_screen(b.min), xf.to_screen(b.max))
    };
    let before = sheet(&h);
    drag(&mut h, Column::Left, 300.0);
    drag(&mut h, Column::Right, -200.0);
    assert_eq!(sheet(&h), before, "a drag moves no drawing");
    assert!(h.state_mut().fit_sheet());
    h.run_steps(3);
    let (page, slots) = (sheet(&h), h.state().shell.slots.unwrap());
    let (left, right) = (slots.card_heads[Card::Browser.index()], slots.card_heads[Card::Device.index()]);
    assert!(left.right() < page.left() && page.right() < right.left(), "{page:?} between {left:?} and {right:?}");
}
