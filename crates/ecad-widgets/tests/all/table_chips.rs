//! A table's search box and chips: two chips on show the rows of all of them or of any, and the search narrows either.

use ecad_widgets::table::{Cell, Column, ColumnId, Table, TableSource, Width, Words};
use egui_kittest::{Harness, kittest::Queryable};

use crate::common::harness;

const CHIPS: [&str; 3] = ["Small", "Even", "Ignored"];

/// Rows 1 to 8: those under 5 are small, and row 8 is ignored when `aside` is set.
struct Numbers {
    cols: Vec<Column>,
    keys: Vec<u32>,
    aside: bool,
}

impl TableSource for Numbers {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[u32] {
        &self.keys
    }
    fn cell(&self, key: u32, _: ColumnId) -> Cell {
        Cell::Text(format!("row {key}"))
    }
    fn row_label(&self, key: u32, _: &Words) -> String {
        format!("Row {key}")
    }
    fn chips(&self) -> &[&'static str] {
        if self.aside { &CHIPS } else { &CHIPS[..2] }
    }
    fn chip(&self, key: u32, chip: usize) -> bool {
        match chip {
            0 => key < 5,
            1 => key.is_multiple_of(2),
            _ => key == 8,
        }
    }
    fn apart(&self) -> Option<usize> {
        self.aside.then_some(2)
    }
}

type State = (Table<u32>, Numbers);

fn shown(aside: bool) -> Harness<'static, State> {
    let src = Numbers { cols: vec![Column::read(0, "Name", Width::Remainder)], keys: (1..=8).collect(), aside };
    harness(
        |ui, s: &mut State| {
            s.0.show(ui, &s.1);
        },
        (Table::new("numbers", "Numbers"), src),
    )
}

fn click(h: &mut Harness<'_, State>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn rows(h: &Harness<'_, State>) -> Vec<u32> {
    h.state().0.view.visible_keys()
}

#[test]
fn two_chips_show_the_rows_of_all_or_of_any_and_the_search_narrows_both() {
    let mut h = shown(false);
    let switch = |h: &Harness<'_, State>| h.query_by_label("All of these").is_some() && h.query_by_label("Any of these").is_some();
    assert!(!switch(&h), "no chip on");
    click(&mut h, "Small 4");
    assert!(!switch(&h), "one chip has nothing to be joined to");
    click(&mut h, "Even 4");
    assert!(switch(&h));
    assert_eq!(rows(&h), [2, 4], "all of these, until the person says otherwise");
    click(&mut h, "Any of these");
    assert_eq!(rows(&h), [1, 2, 3, 4, 6, 8]);

    h.get_by_label("Search Numbers").focus();
    h.run();
    h.get_by_label("Search Numbers").type_text("row 4");
    h.run();
    assert_eq!(rows(&h), [4]);
    h.state_mut().0.query = "row 1".into();
    h.run();
    assert_eq!(rows(&h), [1], "small, not even");
    click(&mut h, "All of these");
    assert_eq!(rows(&h), [0u32; 0], "the search narrows what the chips leave");
    h.state_mut().0.query.clear();

    // The choice stays while fewer chips are on, as the table itself does.
    click(&mut h, "Any of these");
    click(&mut h, "Even 4");
    assert!(!switch(&h));
    assert_eq!(rows(&h), [1, 2, 3, 4], "one chip is on: its rows");
    click(&mut h, "Even 4");
    assert_eq!(rows(&h), [1, 2, 3, 4, 6, 8]);
}

/// Joining chips reads no row again.
#[test]
fn the_switch_reads_nothing_and_lays_out_only_when_it_changes() {
    let mut h = shown(false);
    click(&mut h, "Small 4");
    click(&mut h, "Even 4");
    let counts = |h: &Harness<'_, State>| (h.state().0.view.builds, h.state().0.view.patches, h.state().0.view.layouts);
    let before = counts(&h);
    h.run_steps(3);
    assert_eq!(counts(&h), before, "a frame does no work of its own");
    click(&mut h, "Any of these");
    assert_eq!(counts(&h), (before.0, before.1, before.2 + 1));
}

/// Rows kept apart are in the list only when their own chip is on, however the chips are joined.
#[test]
fn rows_kept_apart_stay_out_until_their_chip_is_on() {
    let mut h = shown(true);
    let (table, src) = h.state_mut();
    table.view.set_any_of(&*src, true);
    table.view.set_chip(&*src, 0, true);
    table.view.set_chip(&*src, 1, true);
    assert_eq!(table.view.visible_keys(), [1, 2, 3, 4, 6], "row 8 is even, and ignored");
    table.view.set_chip(&*src, 2, true);
    assert_eq!(table.view.visible_keys(), [1, 2, 3, 4, 6, 8]);
}
