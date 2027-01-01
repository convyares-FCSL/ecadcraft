//! Which part of the window has the keys, on the demo project: the part clicked last, and nothing behind a dialog.

use super::on_the_demo::{H, demo};
use crate::common::running;
use crate::pages::project_panel::head;
use ecad_app::shell::{Tab, Workspace};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, pos2};

const SAVE_AS: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };

/// A click at `at`; the pointer then goes to `then`.
fn click(h: &mut H, at: Pos2, then: Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.hover_at(then);
    h.run_steps(3);
}

fn press(h: &mut H, modifiers: Modifiers, key: Key) {
    h.key_press_modifiers(modifiers, key);
    h.run_steps(3);
}

fn go(h: &mut H, w: Workspace, tab: Tab) {
    h.state_mut().choose_workspace(w);
    h.state_mut().shell.state.set_tab(tab);
    h.run_steps(4);
}

/// The middle of the page, an empty place on its sheet's edge, and the head of the first panel at a side.
fn places(h: &H) -> (Pos2, Pos2, Pos2) {
    let slots = h.state().shell.slots.unwrap();
    let head = slots.card_heads.iter().find(|r| r.is_positive() && r.left() < 400.0).expect("a panel at the left");
    (slots.main.center(), pos2(slots.main.center().x, slots.main.bottom() - 60.0), pos2(head.left() + 40.0, head.center().y))
}

/// With a panel clicked last no key draws, wherever the pointer is. A click on the page gives it the keys, and they stay its own when the
/// pointer leaves it.
#[test]
fn the_part_clicked_last_has_the_keys_and_not_the_one_pointed_at() {
    let (_tmp, mut h, _) = demo("active-part");
    go(&mut h, Workspace::Draw, Tab::Page);
    let (middle, edge, panel) = places(&h);
    let selected = crate::inspector::tabs::coil(&mut h);
    h.state_mut().goto_symbols(&[selected]).unwrap();
    h.run_steps(4);
    let was = head(&mut h);
    click(&mut h, panel, middle);
    for event in [Event::Copy, Event::Cut, Event::Paste("x".into())] {
        h.event(event.clone());
        h.run_steps(3);
        assert_eq!(running(&h), None, "{event:?} with a panel clicked last");
    }
    for (m, key) in [(Modifiers::NONE, Key::W), (Modifiers::NONE, Key::R), (Modifiers::NONE, Key::Delete), (Modifiers::COMMAND, Key::D)] {
        press(&mut h, m, key);
        assert_eq!((running(&h), head(&mut h)), (None, was), "{key:?} with a panel clicked last");
    }
    click(&mut h, edge, panel);
    press(&mut h, Modifiers::NONE, Key::W);
    assert!(running(&h).is_some(), "W draws a wire once the page was clicked");
}

/// A tool started from elsewhere has the page for its answers.
#[test]
fn a_tool_that_is_started_makes_the_page_active() {
    let (_tmp, mut h, _) = demo("active-tool");
    go(&mut h, Workspace::Draw, Tab::Page);
    let (middle, _, panel) = places(&h);
    click(&mut h, panel, middle);
    h.state_mut().cad.start("line");
    h.run_steps(3);
    h.event(Event::Text("5,5".into()));
    h.run_steps(2);
    assert_eq!(h.state().cad.cmd.buffer, "5,5");
}

/// Ctrl+Shift+S asks for a name in every workspace. Behind that dialog, and behind Settings, Ctrl and a number goes nowhere and undo undoes nothing
/// of what is behind the dialog.
#[test]
fn the_keys_of_the_whole_program_work_everywhere_but_behind_a_dialog() {
    let (_tmp, mut h, _) = demo("active-everywhere");
    h.state_mut().cad.run("newpage", serde_json::json!({"title": "Spare"})).unwrap();
    h.run_steps(3);
    let is_asking = |h: &H| h.ctx.memory(|m| m.top_modal_layer().is_some());
    for w in Workspace::ALL {
        h.state_mut().choose_workspace(w);
        h.run_steps(4);
        let was = head(&mut h);
        press(&mut h, SAVE_AS, Key::S);
        assert!(is_asking(&h), "Save As in {w:?}");
        let other = if w == Workspace::ALL[0] { Key::Num2 } else { Key::Num1 };
        press(&mut h, Modifiers::COMMAND, other);
        press(&mut h, Modifiers::COMMAND, Key::Z);
        assert_eq!((h.state().shell_state().workspace, head(&mut h)), (w, was), "behind the dialog");
        press(&mut h, Modifiers::NONE, Key::Escape);
        press(&mut h, Modifiers::NONE, Key::Escape);
        assert!(!is_asking(&h), "closed in {w:?}");
    }
    let was = h.state().shell_state().workspace;
    h.state_mut().open_settings_where_left();
    h.run_steps(3);
    press(&mut h, Modifiers::COMMAND, Key::Num1);
    assert_eq!(h.state().shell_state().workspace, was, "behind Settings");
}

/// Whether the mark is the main view's: on the ribbon for a page (`page`), else on the view itself.
fn is_main(h: &H, page: bool, marked: Option<eframe::egui::Rect>) -> bool {
    let slots = h.state().shell.slots.unwrap();
    marked.is_some_and(|r| if page { slots.ribbon.contains_rect(r) } else { slots.main.contains_rect(r) && r.contains(slots.main.center()) })
}

/// In every workspace and tab the part clicked is marked, and the page's keys work while it is the page that is marked. With one part there
/// is no mark, nor behind a dialog or Settings.
#[test]
fn the_mark_is_on_the_part_that_has_the_keys() {
    let (_tmp, mut h, _) = demo("active-mark");
    let (mut panels, mut pages) = (0, 0);
    for w in Workspace::ALL {
        for tab in w.tabs() {
            // A view that is gone to begins with its main part.
            go(&mut h, if w == Workspace::Library { Workspace::Devices } else { Workspace::Library }, Tab::Parts);
            go(&mut h, w, *tab);
            let slots = h.state().shell.slots.unwrap();
            let heads: Vec<_> = slots.card_heads.into_iter().filter(|r| r.is_positive()).collect();
            let marked = h.state().marked(&h.ctx);
            if heads.is_empty() && slots.companion.is_none() && slots.drawer.is_none() {
                assert_eq!(marked, None, "{w:?} {tab:?} has one part");
                continue;
            }
            assert!(is_main(&h, w.shows_page(*tab), marked), "{w:?} {tab:?} begins with its main view: {marked:?}");
            let in_main = pos2(slots.main.center().x, slots.main.bottom() - 60.0);
            for head in heads {
                let at = pos2(head.left() + 4.0, head.top() + 4.0);
                click(&mut h, at, in_main);
                panels += 1;
                assert!(
                    h.state().marked(&h.ctx).is_some_and(|r| r.contains(at) && !r.contains(slots.main.center())),
                    "{w:?} {tab:?}: the panel at {at:?}"
                );
                if w.shows_page(*tab) {
                    press(&mut h, Modifiers::NONE, Key::Q);
                    assert_eq!(running(&h), None, "{w:?} {tab:?}: no key of the page with a panel marked");
                }
            }
            if matches!((w, tab), (Workspace::Draw, Tab::Page) | (Workspace::Panels, Tab::Layout)) {
                click(&mut h, in_main, in_main);
                assert!(is_main(&h, true, h.state().marked(&h.ctx)), "{w:?} {tab:?}: the page");
                press(&mut h, Modifiers::NONE, Key::Q);
                assert!(running(&h).is_some(), "{w:?} {tab:?}: the keys of the page that is marked");
                pages += 1;
                press(&mut h, Modifiers::NONE, Key::Escape);
                press(&mut h, Modifiers::NONE, Key::Escape);
            }
        }
    }
    assert!(panels > 5 && pages == 2, "{panels} panels and {pages} pages were clicked");
    go(&mut h, Workspace::Draw, Tab::Page);
    assert!(h.state().marked(&h.ctx).is_some());
    press(&mut h, SAVE_AS, Key::S);
    assert_eq!(h.state().marked(&h.ctx), None, "behind a dialog");
    press(&mut h, Modifiers::NONE, Key::Escape);
    press(&mut h, Modifiers::NONE, Key::Escape);
    h.state_mut().open_settings_where_left();
    h.run_steps(3);
    assert_eq!(h.state().marked(&h.ctx), None, "behind Settings");
}

/// A panel that had the keys and is taken off the screen leaves them to the page.
#[test]
fn a_panel_that_goes_leaves_the_keys_to_the_page() {
    let (_tmp, mut h, _) = demo("active-gone");
    go(&mut h, Workspace::Draw, Tab::Page);
    let (middle, _, panel) = places(&h);
    click(&mut h, panel, middle);
    for card in ecad_app::shell::cards::Card::ALL {
        h.state_mut().set_card_on(card, false);
    }
    h.run_steps(3);
    press(&mut h, Modifiers::NONE, Key::W);
    assert!(running(&h).is_some(), "W draws a wire");
}
