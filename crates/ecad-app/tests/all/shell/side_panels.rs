//! View ▸ Panels' list turns each side panel on and off, and `[` and `]` fold the panels that stand on their side, on
//! the demo project.

use crate::shell::on_the_demo::{H, demo, ribbon};
use ecad_app::shell::cards::{Card, Column, Drop};
use ecad_app::shell::state::{LeftTab, ShellState, Workspace};
use eframe::egui::accesskit::{Role, Toggled};
use eframe::egui::{Key, Modifiers, pos2};
use egui_kittest::kittest::{NodeT, Queryable};

/// The cards the window draws a body for, by [`Card::ALL`]'s order.
fn open(h: &H) -> Vec<Card> {
    let slots = h.state().shell.slots.expect("a frame was drawn");
    Card::ALL.into_iter().filter(|c| slots.bodies[c.index()].is_some()).collect()
}

/// The cards the window draws a header for.
fn shown(h: &H) -> Vec<Card> {
    let slots = h.state().shell.slots.expect("a frame was drawn");
    Card::ALL.into_iter().filter(|c| slots.card_heads[c.index()].is_positive()).collect()
}

/// The list's rows from the top: each panel's name and whether it is ticked.
fn rows(h: &H) -> Vec<(String, bool)> {
    let names = Card::ALL.map(|c| c.name().to_string());
    let mut rows: Vec<(f32, String, bool)> = h
        .query_all_by_role(Role::CheckBox)
        .filter_map(|n| {
            let name = n.accesskit_node().label().filter(|l| names.contains(l))?;
            Some((n.rect().top(), name, n.accesskit_node().toggled() == Some(Toggled::True)))
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, name, on)| (name, on)).collect()
}

pub(crate) fn tick(h: &mut H, card: Card) {
    h.query_all_by_role(Role::CheckBox)
        .find(|n| n.accesskit_node().label().as_deref() == Some(card.name()))
        .unwrap_or_else(|| panic!("{card:?} in the list"))
        .click();
    h.run_steps(4);
}

fn open_list(h: &mut H) {
    h.get_by_label("View").click();
    h.run_steps(4);
    ribbon(h, "Panels");
}

fn key(h: &mut H, key: Key) {
    let page = h.state().shell.slots.expect("a frame was drawn").clear().center();
    h.event(eframe::egui::Event::PointerMoved(page));
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::NONE, key);
    h.run_steps(4);
}

fn move_to(h: &mut H, card: Card, drop: Drop) {
    h.state_mut().shell.state.cards.place(card, drop, pos2(0.0, 0.0));
    h.run_steps(3);
}

fn open_only(h: &mut H, cards: &[Card]) {
    for c in Card::ALL {
        h.state_mut().shell.state.card_open.open[c.index()] = cards.contains(&c);
    }
    h.run_steps(3);
}

#[test]
fn the_list_turns_each_panel_off_and_on_as_it_was_and_stays_open() {
    let (_tmp, mut h, _) = demo("side-panels");
    open_only(&mut h, &[Card::Browser, Card::Device]);
    move_to(&mut h, Card::History, Drop::Column(Column::Right, 0));
    open_list(&mut h);
    let all: Vec<Card> = Card::ALL.into_iter().filter(|c| c.is_in(Workspace::Draw)).collect();
    let on: Vec<(String, bool)> = all.iter().map(|c| (c.name().to_string(), true)).collect();
    assert_eq!(rows(&h), on, "all on, in the one order, wherever they stand");
    let places = h.state().shell_state().cards.clone();
    let devices_top = |h: &H| h.state().shell.slots.unwrap().card_heads[Card::Devices.index()].top();
    let was = devices_top(&h);
    tick(&mut h, Card::Browser);
    tick(&mut h, Card::Device);
    assert!(!shown(&h).contains(&Card::Browser) && !shown(&h).contains(&Card::Device), "gone, header too");
    assert!(devices_top(&h) < was, "and its room with it");
    assert_eq!(rows(&h).iter().filter(|(_, on)| !on).count(), 2, "the list is still open and says so");
    tick(&mut h, Card::Browser);
    assert_eq!((open(&h), devices_top(&h)), (vec![Card::Browser], was), "back as it was: open, in its place");
    h.get_by_label("Show all").click();
    h.run_steps(4);
    assert_eq!((open(&h), shown(&h).len()), (vec![Card::Browser, Card::Device], all.len()));
    assert_eq!(h.state().shell_state().cards, places);
    ribbon(&mut h, "Panels");
    assert_eq!(rows(&h), [], "the button closes it");
}

#[test]
fn a_panel_s_own_menu_turns_it_off_and_a_restart_keeps_it_off() {
    let (_tmp, mut h, _) = demo("panel-off");
    h.get_by_label("History card menu").click();
    h.run_steps(3);
    h.get_by_label("Turn off").click();
    h.run_steps(4);
    assert!(!shown(&h).contains(&Card::History));
    let (back, notes) = ShellState::from_stored(Some(&h.state().shell_state().to_stored()));
    assert_eq!(notes, None);
    assert!(Card::ALL.into_iter().all(|c| back.card_open.is_on(c) == (c != Card::History)));
}

/// In French and German the side panels and the cabinets have a word each: the button in View is not the workspace's name,
/// and **Turn off** says where that button is.
#[test]
fn the_side_panels_are_not_called_what_the_cabinets_are() {
    use ecad_app::languages::Language;
    let (_tmp, mut h, _) = demo("side-panels-words");
    h.get_by_label("View").click();
    h.run_steps(4);
    for (language, button, cabinets) in [(Language::German, "Bereiche", "Schaltschränke"), (Language::French, "Panneaux", "Armoires")] {
        h.state_mut().shell.state.language = language;
        h.run_steps(4);
        assert!(h.query_all_by_label(button).next().is_some(), "{button} on the View tab");
        assert!(h.query_all_by_label(cabinets).next().is_none(), "{cabinets} are not there");
        let how = ecad_app::text::scope(language.code(), ecad_app::shell::left::turn_off_how);
        assert!(how.contains(button) && !how.contains(cabinets), "{how}");
    }
}

/// Asked for by name a panel that is off comes back; a pick, on a page or in a list, leaves it off.
#[test]
fn only_what_asks_for_a_panel_by_name_turns_it_on() {
    let (_tmp, mut h, _) = demo("panel-asked");
    for c in [Card::Device, Card::History] {
        h.state_mut().set_card_on(c, false);
    }
    let coil = crate::inspector::tabs::coil(&mut h);
    h.state_mut().goto_symbols(&[coil]).unwrap();
    h.run_steps(4);
    assert!(!shown(&h).contains(&Card::Device), "a symbol selected on its page");
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(4);
    let wide = h.state().shell.slots.unwrap().main.width();
    let row = *crate::pages::project_panel::doc(&mut h).devices().keys().last().expect("a device");
    h.state_mut().panel.devices.table.selection.set([row]);
    h.run_steps(4);
    assert!(!shown(&h).contains(&Card::Device), "a row picked in a list");
    h.state_mut().open_card(Card::Device);
    h.run_steps(4);
    assert!(shown(&h).contains(&Card::Device) && h.state().shell.slots.unwrap().main.width() < wide, "the list had its room");
    h.state_mut().set_card_on(Card::Device, false);
    h.state_mut().set_workspace(Workspace::Draw);
    h.run_steps(4);
    crate::shell::on_the_demo::on_tab(&mut h, ecad_app::shell::Tab::Modify, "Edit");
    assert!(open(&h).contains(&Card::Device), "the ribbon's Edit");
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(4);
    assert!(open(&h).contains(&Card::History), "a go-to that opens History");
}

/// Each key takes the panels that stand on its side, whichever they are: Browser moved to the right and Page to the
/// left, Symbol and Device swapped. A floating panel and one that is off are left alone, and the second press opens
/// what was open, no more.
#[test]
fn each_side_s_key_folds_what_stands_there_and_opens_it_again() {
    let (_tmp, mut h, _) = demo("side-keys");
    move_to(&mut h, Card::Browser, Drop::Column(Column::Right, 0));
    move_to(&mut h, Card::Page, Drop::Column(Column::Left, 0));
    move_to(&mut h, Card::Symbol, Drop::Column(Column::Right, 1));
    move_to(&mut h, Card::Checks, Drop::Free(pos2(800.0, 300.0)));
    h.state_mut().set_card_on(Card::Devices, false);
    let start = [Card::Browser, Card::Devices, Card::Page, Card::Symbol, Card::Checks];
    open_only(&mut h, &start);
    let drawn = [Card::Browser, Card::Page, Card::Symbol, Card::Checks];
    assert_eq!(open(&h), drawn);
    key(&mut h, Key::CloseBracket);
    assert_eq!(open(&h), [Card::Page, Card::Checks], "the right side folded");
    key(&mut h, Key::OpenBracket);
    assert_eq!(open(&h), [Card::Checks], "the left side folded, the floating one left alone");
    key(&mut h, Key::CloseBracket);
    assert_eq!(open(&h), [Card::Browser, Card::Symbol, Card::Checks], "Device was folded before, and still is");
    key(&mut h, Key::OpenBracket);
    assert_eq!(open(&h), drawn, "Devices is off, and stays off");
    h.state_mut().set_card_on(Card::Devices, true);
    h.run_steps(4);
    assert!(open(&h).contains(&Card::Devices), "turned on: open, as it was left");
}

/// The selected device's panel opens on the left side too, with nothing open on the right.
#[test]
fn a_panel_about_the_selection_opens_on_the_left_side() {
    let (_tmp, mut h, _) = demo("device-left");
    move_to(&mut h, Card::Device, Drop::Column(Column::Left, 0));
    open_only(&mut h, &[Card::Device]);
    assert_eq!(open(&h), [Card::Device]);
}

/// A panel dropped above the last one drawn lands there, with one that is off standing before it.
#[test]
fn a_drop_counts_the_panels_that_are_off() {
    let mut s = ShellState::default();
    s.card_open.set_on(Card::Browser, false);
    let win = eframe::egui::Rect::from_min_size(pos2(0.0, 0.0), eframe::egui::vec2(1920.0, 1080.0));
    let history = ecad_app::shell::layout::layout(win, &s).card_heads[Card::History.index()];
    let at = history.center_top();
    s.card_drag = Some(ecad_app::shell::cards::CardDrag { card: Card::Page, pointer: at, grab: Default::default() });
    let (drop, _) = ecad_app::shell::layout::layout(win, &s).drop.expect("over the left column");
    s.cards.place(Card::Page, drop, win.min);
    assert_eq!(s.cards.left, [Card::Browser, Card::Devices, Card::SymbolLibrary, Card::Page, Card::History]);
}
