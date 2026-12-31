//! A table's columns: dragged into another order, kept and reset; scrolled sideways with the first in view; only what is seen
//! is read.

use std::cell::Cell as Count;

use ecad_widgets::paging::LongLists;
use ecad_widgets::table::{Band, Cell, Column, ColumnId, Table, TableEvent, TableSource, Width, Words};
use egui::{Key, Modifiers, PointerButton, Pos2, accesskit::Role, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};

use crate::common::harness;

/// `n` rows of columns `Tag`, `C1`, `C2`…, each 150 px wide; it counts the cells read.
struct Wide {
    cols: Vec<Column>,
    keys: Vec<u32>,
    read: Count<usize>,
}

impl Wide {
    fn new(columns: u16, n: u32) -> Self {
        let title = |i: u16| if i == 0 { "Tag".to_string() } else { format!("C{i}") };
        let cols = (0..columns)
            .map(|i| if i == 0 { Column::read(i, title(i), Width::Initial(150.0)) } else { Column::set(i, title(i), Width::Initial(150.0)) });
        Self { cols: cols.collect(), keys: (0..n).collect(), read: Count::new(0) }
    }
}

impl TableSource for Wide {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[u32] {
        &self.keys
    }
    fn cell(&self, key: u32, col: ColumnId) -> Cell {
        self.read.set(self.read.get() + 1);
        if col.0 == 0 { Cell::Text(format!("-K{key}")) } else { Cell::Input(format!("{key}/{}", col.0)) }
    }
    fn row_label(&self, key: u32, _: &Words) -> String {
        format!("Row {key}")
    }
}

type State = (Table<u32>, Wide, Vec<TableEvent<u32>>);

fn shown(src: Wide, mode: LongLists) -> Harness<'static, State> {
    harness(
        move |ui, s: &mut State| {
            mode.install(ui.ctx());
            let events = s.0.show(ui, &s.1);
            s.2.extend(events);
        },
        (Table::new("wide", "Things"), src, Vec::new()),
    )
}

fn heading(h: &Harness<'_, State>, title: &str) -> Option<egui::Rect> {
    h.query_by_role_and_label(Role::ColumnHeader, title).map(|n| n.rect())
}

/// The headings in view, from left to right.
fn headings(h: &Harness<'_, State>) -> Vec<String> {
    let titles = h.state().1.cols.iter().map(|c| c.title.to_string());
    let mut at: Vec<(f32, String)> = titles.filter_map(|t| Some((heading(h, &t)?.left(), t))).collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    at.into_iter().map(|(_, t)| t).collect()
}

fn button(h: &mut Harness<'_, State>, pos: Pos2, pressed: bool) {
    h.event(egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.step();
}

/// Press at `from` and take the pointer to `to`, without letting go.
fn hold(h: &mut Harness<'_, State>, from: Pos2, to: Pos2) {
    h.event(egui::Event::PointerMoved(from));
    h.step();
    button(h, from, true);
    for at in [from + (to - from) * 0.5, to] {
        h.event(egui::Event::PointerMoved(at));
        h.step();
    }
}

fn drag(h: &mut Harness<'_, State>, from: Pos2, to: Pos2) {
    hold(h, from, to);
    button(h, to, false);
    h.run();
}

fn columns_of(csv: &str) -> String {
    csv.lines().next().unwrap_or_default().to_string()
}

#[test]
fn a_heading_dragged_elsewhere_moves_its_column_and_reset_puts_it_back() {
    let mut h = shown(Wide::new(5, 3), LongLists::Pages);
    assert_eq!(headings(&h), ["Tag", "C1", "C2", "C3", "C4"]);
    let (from, to) = (heading(&h, "C3").unwrap(), heading(&h, "C1").unwrap());
    let work = |h: &Harness<'_, State>| (h.state().0.view.builds, h.state().0.view.layouts, h.state().0.view.patches);
    let before = work(&h);
    hold(&mut h, from.center(), pos2(to.left() + 20.0, to.center().y));
    let accent = ecad_widgets::color(ecad_widgets::SHELL.accent_text);
    assert!(crate::common::strokes_in(&h, accent).contains(&2.0), "a mark says where it lands");
    button(&mut h, pos2(to.left() + 20.0, to.center().y), false);
    h.run();
    assert_eq!(headings(&h), ["Tag", "C3", "C1", "C2", "C4"]);
    assert_eq!(h.state().0.view.sort(), None, "a drag is no click on the heading");
    assert_eq!(work(&h), before, "moving a column reads and builds nothing again");
    assert_eq!(columns_of(&h.state().0.csv(&h.state().1)), "Tag,C3,C1,C2,C4", "an export has what the table shows");
    assert_eq!(h.state().0.columns_shown(&h.state().1).iter().map(|c| c.0).collect::<Vec<_>>(), [0, 1, 2, 3, 4], "a page keeps its own order");

    // Nothing goes before the column that names the row, and it stays where it is.
    let (from, tag) = (heading(&h, "C4").unwrap(), heading(&h, "Tag").unwrap());
    drag(&mut h, from.center(), pos2(tag.left() + 5.0, tag.center().y));
    assert_eq!(headings(&h), ["Tag", "C4", "C3", "C1", "C2"]);
    drag(&mut h, tag.center(), from.center());
    assert_eq!(headings(&h), ["Tag", "C4", "C3", "C1", "C2"]);

    // A width dragged and a column hidden go back with the order.
    let edge = heading(&h, "C4").unwrap();
    drag(&mut h, edge.right_center(), edge.right_center() + vec2(60.0, 0.0));
    assert!((heading(&h, "C4").unwrap().width() - 210.0).abs() < 2.0, "{:?}", heading(&h, "C4"));
    h.state_mut().0.columns_open = true;
    h.run();
    h.get_by_role_and_label(Role::CheckBox, "C2").click();
    h.run();
    assert_eq!(headings(&h), ["Tag", "C4", "C3", "C1"]);
    h.get_by_label("Reset columns").click();
    h.run();
    assert_eq!(headings(&h), ["Tag", "C1", "C2", "C3", "C4"]);
    assert_eq!(heading(&h, "C4").unwrap().width(), 150.0);
}

#[test]
fn esc_leaves_a_dragged_column_where_it_was() {
    let mut h = shown(Wide::new(5, 3), LongLists::Pages);
    let (from, to) = (heading(&h, "C3").unwrap().center(), heading(&h, "C1").unwrap().left_center() + vec2(20.0, 0.0));
    hold(&mut h, from, to);
    h.key_press(Key::Escape);
    h.step();
    button(&mut h, to, false);
    h.run();
    assert_eq!(headings(&h), ["Tag", "C1", "C2", "C3", "C4"]);
}

/// The order is the person's: another table of the same list has it, with a column it did not know beside its neighbour.
#[test]
fn a_new_column_finds_its_place_in_a_kept_order() {
    let mut h = shown(Wide::new(4, 3), LongLists::Pages);
    let (from, to) = (heading(&h, "C3").unwrap().center(), heading(&h, "C1").unwrap().left_center() + vec2(20.0, 0.0));
    drag(&mut h, from, to);
    h.state_mut().0 = Table::new("wide", "Things");
    h.state_mut().1 = Wide::new(5, 3);
    h.run();
    assert_eq!(headings(&h), ["Tag", "C3", "C4", "C1", "C2"], "C4 follows C3");
}

#[test]
fn a_wide_list_scrolls_sideways_and_reads_only_what_is_seen() {
    for mode in [LongLists::Pages, LongLists::Scroll] {
        let mut h = shown(Wide::new(30, 5000), mode);
        let tag = heading(&h, "Tag").unwrap();
        assert_eq!(headings(&h), ["Tag", "C1", "C2", "C3", "C4", "C5"], "{mode:?}");
        h.event(egui::Event::PointerMoved(pos2(400.0, 300.0)));
        h.step();
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(-900.0, 0.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run();
        let now = headings(&h);
        assert_eq!((now[0].as_str(), heading(&h, "Tag").unwrap()), ("Tag", tag), "{mode:?}: the tag stays in view");
        assert!(!now.contains(&"C1".to_string()) && now.contains(&"C8".to_string()), "{mode:?}: {now:?}");
        h.state().1.read.set(0);
        h.step();
        let (read, rows) = (h.state().1.read.get(), h.state().0.rows_drawn);
        assert!(rows < 40 && read <= rows * now.len(), "{mode:?}: {read} cells read for {rows} rows of {} columns", now.len());
    }
}

/// A short list has the bar in the page bar's room: it stays on one page.
#[test]
fn a_wide_list_shows_as_many_rows_as_fit() {
    let mut h = shown(Wide::new(3, 18), LongLists::Pages);
    let narrow = h.state().0.rows_drawn;
    h.state_mut().1 = Wide::new(30, 18);
    h.run();
    assert_eq!((narrow, h.state().0.rows_drawn), (18, 18));
}

#[test]
fn the_keyboard_brings_the_cell_into_view() {
    let mut h = shown(Wide::new(12, 3), LongLists::Pages);
    h.get_by_label("Row 1").click();
    h.run();
    h.state_mut().0.cursor_col = Some(ColumnId(4));
    for _ in 0..3 {
        h.key_press(Key::ArrowRight);
        h.run();
    }
    assert_eq!(h.state().0.cursor_col, Some(ColumnId(7)));
    let at = heading(&h, "C7").unwrap();
    assert!((at.width() - 150.0).abs() < 0.5 && at.right() <= 900.0, "whole in view: {at:?}");
    // Tab goes to the next cell that is set, along the row and on to the next one.
    for _ in 0..5 {
        h.key_press(Key::Tab);
        h.run();
    }
    assert_eq!((h.state().0.cursor_col, h.state().0.selection.cursor()), (Some(ColumnId(1)), Some(2)));
    let (at, tag) = (heading(&h, "C1").unwrap(), heading(&h, "Tag").unwrap());
    assert!((at.width() - 150.0).abs() < 0.5 && at.left() >= tag.right() - 0.5, "beside the tag, not under it: {at:?}");
    for _ in 0..9 {
        h.key_press(Key::ArrowRight);
        h.run();
    }
    h.key_press(Key::Enter);
    h.run();
    let field = h.get_by_label("Edit C10").rect();
    assert!(field.left() > tag.right() && field.right() <= 900.0, "{field:?}");
}

/// A click in a scrolled list is on the column under the pointer.
#[test]
fn a_click_is_on_the_column_that_is_seen_there() {
    let mut h = shown(Wide::new(12, 3), LongLists::Pages);
    h.get_by_label("Row 0").click();
    h.run();
    h.state_mut().0.cursor_col = Some(ColumnId(10));
    h.key_press(Key::ArrowRight);
    h.run();
    let (row, col) = (h.get_by_label("Row 2").rect(), heading(&h, "C9").unwrap());
    let at = pos2(col.center().x, row.center().y);
    h.event(egui::Event::PointerMoved(at));
    button(&mut h, at, true);
    button(&mut h, at, false);
    assert_eq!((h.state().0.cursor_col, h.state().0.selection.cursor()), (Some(ColumnId(9)), Some(2)));
}

/// A caption stands over its own columns alone, also when one of them is moved away.
#[test]
fn a_caption_follows_its_columns() {
    let mut h = shown(Wide::new(5, 3), LongLists::Pages);
    h.state_mut().0.bands = vec![Band { caption: "Inside", first: ColumnId(1), last: ColumnId(2) }];
    h.run();
    let captions = |h: &Harness<'_, State>| {
        let text = |s: &egui::Shape| if let egui::Shape::Text(t) = s { Some((t.galley.text().to_string(), t.pos.x)) } else { None };
        h.output().shapes.iter().filter_map(|c| text(&c.shape)).filter(|(t, _)| t == "Inside").map(|(_, x)| x).collect::<Vec<_>>()
    };
    assert_eq!(captions(&h).len(), 1);
    let (from, to) = (heading(&h, "C1").unwrap().center(), heading(&h, "C4").unwrap().right_center() - vec2(40.0, 0.0));
    drag(&mut h, from, to);
    assert_eq!(headings(&h), ["Tag", "C2", "C3", "C4", "C1"]);
    let at = captions(&h);
    assert_eq!(at.len(), 2, "one over each run of its columns");
    assert!(at[0] < heading(&h, "C3").unwrap().left() && at[1] > heading(&h, "C1").unwrap().left());
}

#[test]
fn columns_stand_by_what_they_hold_until_a_person_moves_one() {
    use ecad_widgets::table::Holds;
    let col = |i: u16, t: &'static str, holds| Column::read(i, t, Width::Initial(90.0)).holds(holds);
    let src = Wide {
        cols: vec![
            col(0, "Page", Holds::Page),
            col(1, "Checks", Holds::Checks),
            col(2, "Rating", Holds::Own),
            col(3, "Qty", Holds::Quantity),
            col(4, "Location", Holds::Location),
            col(5, "Tag", Holds::Item),
            col(6, "Heat", Holds::Own),
            col(7, "Description", Holds::Description),
        ],
        keys: vec![0],
        read: Count::new(0),
    };
    let mut h = shown(src, LongLists::Pages);
    let first = ["Tag", "Description", "Location", "Qty", "Rating", "Heat", "Checks", "Page"];
    assert_eq!(headings(&h), first, "one order, and two of a kind as the source gives them");
    assert_eq!(columns_of(&h.state().0.csv(&h.state().1)), first.join(","), "an export has what the table shows");
    // The column that names the row is the first, whichever the source gives first.
    let (tag, page) = (heading(&h, "Tag").unwrap(), heading(&h, "Page").unwrap());
    drag(&mut h, page.center(), pos2(tag.left() + 5.0, tag.center().y));
    assert_eq!(headings(&h), ["Tag", "Page", "Description", "Location", "Qty", "Rating", "Heat", "Checks"], "a person's own order is theirs");
    h.state_mut().0.columns_open = true;
    h.run();
    h.get_by_role_and_label(Role::Button, "Reset columns").click();
    h.run();
    assert_eq!(headings(&h), first);
}

/// One row with a mark.
struct Marked(Vec<Column>);

impl TableSource for Marked {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.0
    }
    fn keys(&self) -> &[u32] {
        &[7]
    }
    fn cell(&self, _: u32, _: ColumnId) -> Cell {
        Cell::Mark { text: "Error".into(), tone: ecad_widgets::prim::Tone::Error, tip: "1 error, 2 warnings".into() }
    }
    fn row_label(&self, _: u32, _: &Words) -> String {
        "Row".into()
    }
}

#[test]
fn a_mark_says_how_many_and_a_click_goes_from_it() {
    let src = Marked(vec![Column::read(3, "Checks", Width::Initial(120.0))]);
    let mut h = harness(
        |ui, s: &mut (Table<u32>, Marked, Vec<TableEvent<u32>>)| {
            let events = s.0.show(ui, &s.1);
            s.2.extend(events);
        },
        (Table::new("marked", "Things"), src, Vec::new()),
    );
    let mark = h.get_by_role_and_label(Role::Button, "Error: 1 error, 2 warnings");
    mark.hover();
    mark.click();
    h.run();
    assert!(h.state().2.contains(&TableEvent::GoTo { key: 7, col: ColumnId(3) }), "{:?}", h.state().2);
}

/// A column that says which words its cells show is wider in a language where they are longer, and as set in English.
#[test]
fn a_column_starts_wider_for_the_longer_words_of_a_language() {
    let width = |german: bool| {
        let mut src = Wide::new(3, 2);
        if let Some(c) = src.cols.get_mut(1) {
            *c = c.clone().words(&["Warning"]);
        }
        let mut h = harness(
            move |ui, s: &mut State| {
                if german {
                    ecad_widgets::i18n::install(
                        ui.ctx(),
                        |w| if w == "Warning" { "Warnung mit langem Wort" } else { w },
                        |_, one, _| one.to_string(),
                    );
                }
                s.0.show(ui, &s.1);
            },
            (Table::new("wide", "Things"), src, Vec::new()),
        );
        h.run();
        (heading(&h, "C1").unwrap().width(), heading(&h, "Tag").unwrap().width())
    };
    let (english, german) = (width(false), width(true));
    assert_eq!(english.0, 150.0);
    assert!(german.0 > english.0 + 40.0, "{german:?} beside {english:?}");
    assert_eq!(german.1, english.1, "the others stay");
}
