//! A right-click opens a row's menu wherever on the row it is made: over each kind of cell, whatever the cell itself does with
//! a click, and with the table scrolled sideways.

use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Column, ColumnId, LaneCell, MenuItem, Picture, Swatch, Table, TableEvent, TableSource, TerminalCell, Width, Words};
use egui::{Modifiers, PointerButton, Pos2, accesskit::Role, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};

use crate::common::harness;

/// One cell of each kind, the way its column has it.
fn cells() -> Vec<(&'static str, bool, Cell)> {
    let ink = ecad_widgets::SHELL.accent;
    vec![
        ("Tag", false, Cell::Text("-K1".into())),
        ("Number", false, Cell::Number(4.0, "A")),
        ("Quantity", false, Cell::Quantity { value: 1.0, text: "1 A".into() }),
        ("Input", true, Cell::Input("typed".into())),
        ("Read", false, Cell::Read { text: "read".into(), go: false }),
        ("Go", false, Cell::Read { text: "1/B3 and more of it".into(), go: true }),
        ("Provisional", false, Cell::Provisional("-K?".into())),
        ("Swatch", false, Cell::Swatch(vec![ink])),
        ("Swatches", false, Cell::Swatches(vec![Swatch { colours: vec![ink], name: "Blue".into(), code: "BU".into(), on: true }])),
        ("Toggle", false, Cell::Toggle(true)),
        ("Check", false, Cell::Check(true)),
        ("Colour", true, Cell::Colour(vec![ink], "BU".into())),
        ("Badge", false, Cell::Badge("spare".into(), Tone::Neutral)),
        ("Mark", false, Cell::Mark { text: "Error".into(), tone: Tone::Error, tip: "1 error".into() }),
        ("Lanes", false, Cell::Lanes(LaneCell::default())),
        ("Tree", false, Cell::Tree { depth: 0, open: Some(true), text: "branch".into(), set: false }),
        ("Meter", false, Cell::Meter { value: 0.5, mark: 0.8 }),
        ("Buttons", false, Cell::Buttons(vec!["Do one thing".into(), "Do another".into()])),
        ("Help", false, Cell::Help("Help on this".into())),
        ("Terminal", false, Cell::Terminal(TerminalCell { label: "1".into(), ..Default::default() })),
        ("Picture", false, Cell::Picture(Picture { texture: egui::TextureId::default(), size: [8, 8] })),
        ("Dashes", false, Cell::NotApplicable),
        ("Empty", false, Cell::Empty),
    ]
}

struct Kinds {
    cols: Vec<Column>,
    cells: Vec<Cell>,
}

impl TableSource for Kinds {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[u32] {
        &[0, 1]
    }
    fn cell(&self, _: u32, col: ColumnId) -> Cell {
        self.cells[usize::from(col.0)].clone()
    }
    fn row_label(&self, key: u32, _: &Words) -> String {
        format!("Row {key}")
    }
    fn has_row_menu(&self) -> bool {
        true
    }
    fn row_menu(&self, key: u32) -> Vec<MenuItem> {
        vec![MenuItem { label: format!("Of row {key}"), greyed: None, key: None }]
    }
}

type State = (Table<u32>, Kinds, Vec<TableEvent<u32>>);

fn table() -> Harness<'static, State> {
    let all = cells();
    let column = |(i, (title, set, _)): (usize, &(&'static str, bool, Cell))| {
        let (i, w) = (u16::try_from(i).unwrap(), Width::Initial(160.0));
        if *set { Column::set(i, *title, w) } else { Column::read(i, *title, w) }
    };
    let src = Kinds { cols: all.iter().enumerate().map(column).collect(), cells: all.into_iter().map(|(_, _, c)| c).collect() };
    harness(
        |ui, s: &mut State| {
            let events = s.0.show(ui, &s.1);
            s.2.extend(events);
        },
        (Table::new("kinds", "Things"), src, Vec::new()),
    )
}

fn click(h: &mut Harness<'_, State>, pos: Pos2, button: PointerButton) {
    h.event(egui::Event::PointerMoved(pos));
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run();
}

fn heading(h: &Harness<'_, State>, title: &str) -> egui::Rect {
    h.get_by_role_and_label(Role::ColumnHeader, title).rect()
}

/// Scroll one column to the right.
fn scroll(h: &mut Harness<'_, State>) {
    h.event(egui::Event::PointerMoved(pos2(400.0, 300.0)));
    h.step();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(-160.0, 0.0),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run();
}

#[test]
fn a_right_click_over_any_kind_of_cell_opens_the_rows_menu_and_picks_the_row() {
    let mut h = table();
    h.run();
    let row_at = |h: &Harness<'_, State>, key: u32| h.get_by_role_and_label(Role::Row, &format!("Row {key}")).rect().center().y;
    let rows = [row_at(&h, 0), row_at(&h, 1)];
    let mut missed = Vec::new();
    for (i, (title, ..)) in cells().iter().enumerate() {
        // The columns after the third come into view by scrolling, until the table is at its end.
        if i > 2 {
            scroll(&mut h);
        }
        let col = heading(&h, title);
        // At the left, where a link, a tick box, a button or a chevron is; and in the middle.
        for (key, x) in [(0u32, col.left() + 20.0), (1, col.center().x), (0, col.right() - 16.0)] {
            h.state_mut().2.clear();
            click(&mut h, pos2(x, rows[key as usize]), PointerButton::Secondary);
            let opened = h.query_by_label(&format!("Of row {key}")).is_some();
            let picked = h.state().0.selection.contains(key) && !h.state().0.selection.contains(1 - key);
            let did = h.state().2.iter().any(|e| !matches!(e, TableEvent::Selected(_)));
            if !opened || !picked || did {
                missed.push(format!("{title} at {x}: menu {opened}, picked {picked}, did something else {did}"));
            }
            h.key_press(egui::Key::Escape);
            h.run();
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

#[test]
fn a_field_being_typed_in_keeps_its_own_right_click() {
    let mut h = table();
    h.run();
    let y = h.get_by_role_and_label(Role::Row, "Row 0").rect().center().y;
    let at = pos2(heading(&h, "Input").center().x, y);
    click(&mut h, at, PointerButton::Primary);
    h.key_press(egui::Key::F2);
    h.run();
    assert!(h.query_by_role_and_label(Role::TextInput, "Edit Input").is_some(), "the cell is a field");
    click(&mut h, at, PointerButton::Secondary);
    assert!(h.query_by_label("Of row 0").is_none(), "no menu of the row");
    assert!(h.query_by_role_and_label(Role::TextInput, "Edit Input").is_some(), "still a field");
}
