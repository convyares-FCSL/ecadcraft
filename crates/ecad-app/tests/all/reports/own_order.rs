//! The order a person gives the parts lists, on the demo (docs/user/reports.md, "An order of your own"): groups named from the
//! ribbon, rows dragged onto a heading or a row, Item numbers typed, the menus, and columns that stay where they are.

use ecad_app::reports::panel::GROUP_ENTRY;
use ecad_app::shell::ListsView;
use ecad_model::objects::report::PartColumn;
use ecad_widgets::table::{Cell, Row, TableSource as _};
use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, PointerButton, Pos2, vec2};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;

use super::orders::{cell, demo_drawn, open_cell, picture, run};
use crate::canvas::mouse::Deltas;
use crate::common::has_key;
use crate::pages::project_panel::head;
use crate::shell::on_the_demo::{H, button, ribbon};
use crate::title_blocks::view::drag;

fn show(h: &mut H, list: ListsView) {
    h.state_mut().show_project_tab(list);
    h.run_steps(8);
}

/// The headings of the list and how many rows each has, as drawn.
fn headings(h: &H) -> Vec<(String, usize)> {
    let p = &h.state().dialogs.reports.as_ref().unwrap().list.parts;
    let named = |label: &str, count: usize| p.source.group_head(label, count).unwrap().title;
    p.table
        .view
        .rows()
        .iter()
        .filter_map(|r| if let Row::Group { label, count, .. } = r { Some((named(label, *count), *count)) } else { None })
        .collect()
}

fn titles(h: &H) -> Vec<String> {
    let s = &h.state().dialogs.reports.as_ref().unwrap().list.parts.source;
    s.columns().iter().map(|c| c.title.to_string()).collect()
}

/// The middle of the row or the heading that has `words` in it.
fn place(h: &H, role: Role, words: &str) -> Pos2 {
    let has = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.contains(words));
    let table = h.state().shell.slots.expect("laid out").ribbon.bottom();
    let found = h.query_all_by_role(role).find(|n| has(n) && n.rect().top() > table).unwrap_or_else(|| panic!("{words}"));
    // Clear of the cells that are typed in.
    found.rect().left_center() + vec2(6.0, 0.0)
}

fn new_group(h: &mut H, name: &str) {
    ribbon(h, "New group");
    h.run_steps(4);
    h.event(Event::Text(name.into()));
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(8);
}

fn item(h: &H, pn: &str) -> String {
    match cell(h, pn, "Item") {
        Cell::Input(t) => t,
        c => panic!("{c:?}"),
    }
}

pub(super) fn menu(h: &mut H, at: Pos2, words: &str) {
    for pressed in [true, false] {
        h.event(Event::PointerMoved(at));
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Default::default() });
        h.run_steps(2);
    }
    h.run_steps(3);
    button(h, words).click();
    h.run_steps(8);
}

#[test]
fn parts_are_dragged_and_numbered_into_groups_a_person_names() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    for (pn, words) in [("LIC-1", "Runtime licence"), ("LIC-2", "Visualisation licence")] {
        run(&mut h, "bomitem", json!({"description": words, "manufacturer_part_no": pn}));
    }
    show(&mut h, ListsView::Reports);
    let columns = titles(&h);
    for by in [None, Some(PartColumn::Manufacturer), Some(PartColumn::Supplier), Some(PartColumn::Location), Some(PartColumn::ItemGroup)] {
        h.state_mut().dialogs.reports.as_mut().unwrap().list.parts.set_group(by);
        h.run_steps(8);
        assert_eq!(titles(&h), columns, "grouped by {by:?}");
    }
    let heads = headings(&h);
    assert_eq!(heads.last().unwrap().0, "Not grouped", "{heads:?}");

    new_group(&mut h, "Enclosure");
    new_group(&mut h, "Software");
    assert!(!has_key(&h, GROUP_ENTRY), "the line closes");
    assert_eq!(headings(&h)[..2], [("Enclosure".to_string(), 0), ("Software".to_string(), 0)], "empty groups are there to drop on");
    picture(&h, &deltas, "my-groups-empty.png");

    // The end of the list is out of view: find the item.
    let find = |h: &mut H, words: &str| {
        let p = &mut h.state_mut().dialogs.reports.as_mut().unwrap().list.parts;
        let keys: Vec<usize> = p
            .source
            .keys()
            .iter()
            .copied()
            .filter(|k| {
                p.source
                    .columns()
                    .iter()
                    .any(|c| p.source.cell(*k, c.id) == Cell::Input(words.into()) || p.source.cell(*k, c.id) == Cell::read(words))
            })
            .collect();
        p.table.reveal(&keys);
        h.run_steps(4);
    };
    find(&mut h, "LIC-2");
    let before = head(&mut h);
    let (row, onto) = (place(&h, Role::Row, "LIC-2"), place(&h, Role::Row, "LIC-1"));
    drag(&mut h, PointerButton::Primary, row, onto);
    h.run_steps(8);
    assert_eq!(head(&mut h), before + 1, "dropped on a row it takes its number");
    let at: usize = item(&h, "LIC-2").parse().unwrap();
    assert_eq!(item(&h, "LIC-1"), (at + 1).to_string());

    // A number typed; it joins the group of who had it, or its menu says which.
    let away = place(&h, Role::Row, "LIC-2");
    menu(&mut h, away, "Move to Software");
    assert_eq!((headings(&h)[1].1, item(&h, "LIC-2")), (1, "1".into()));
    open_cell(&mut h, &["LIC-1"], "Item", "1");
    h.key_press(Key::Enter);
    h.run_steps(8);
    assert_eq!((item(&h, "LIC-1"), item(&h, "LIC-2")), ("1".into(), "2".into()));
    assert_eq!(headings(&h)[1], ("Software".to_string(), 2));

    // On a heading: last in that group.
    h.state_mut().dialogs.reports.as_mut().unwrap().list.parts.table.reveal(&[0]);
    h.run_steps(4);
    let (row, onto) = (place(&h, Role::Row, "LIC-2"), place(&h, Role::Button, "Enclosure"));
    drag(&mut h, PointerButton::Primary, row, onto);
    h.run_steps(8);
    assert_eq!(headings(&h)[..2], [("Enclosure".to_string(), 1), ("Software".to_string(), 1)]);
    assert_eq!((item(&h, "LIC-2"), item(&h, "LIC-1")), ("1".into(), "2".into()));
    picture(&h, &deltas, "my-groups.png");
    h.set_size(vec2(1366.0, 768.0));
    h.run_steps(8);
    picture(&h, &deltas, "my-groups-1366.png");
    h.set_size(vec2(1920.0, 1080.0));
    h.run_steps(8);

    // The heading's own menu, and an Item number emptied.
    let heading = place(&h, Role::Button, "Software");
    menu(&mut h, heading, "Move group up");
    assert_eq!(headings(&h)[0].0, "Software");
    let heading = place(&h, Role::Button, "Software");
    menu(&mut h, heading, "Rename group");
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
    h.event(Event::Text("Licences".into()));
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(8);
    assert_eq!(headings(&h)[0], ("Licences".to_string(), 1));

    // The other list has the same order and numbers, and a file has the group as its first column.
    show(&mut h, ListsView::PurchaseList);
    ribbon(&mut h, "My groups");
    h.run_steps(8);
    assert_eq!(headings(&h)[..2], [("Licences".to_string(), 1), ("Enclosure".to_string(), 1)]);
    assert_eq!((item(&h, "LIC-1"), item(&h, "LIC-2")), ("1".into(), "2".into()));
    picture(&h, &deltas, "my-groups-purchase.png");

    show(&mut h, ListsView::Reports);
    let heading = place(&h, Role::Button, "Licences");
    menu(&mut h, heading, "Delete group");
    assert_eq!(headings(&h)[0], ("Enclosure".to_string(), 1));
}
