//! A cell whose column does not apply to its row says `- - -`; a blank one is still to be filled.

use ecad_widgets::table::{Cell, Column, ColumnId, Dir, Row, Table, TableSource, ViewModel, Width, Words};

use crate::common::harness;

const RATING: ColumnId = ColumnId(1);

/// Row 1 has no rating to give, row 2 has one still to fill in, rows 3 and 4 are rated.
struct Rated(Vec<Column>);

impl Rated {
    fn new() -> Self {
        Self(vec![Column::read(0, "Tag", Width::Remainder), Column::read(1, "Rating", Width::Initial(100.0)).groupable()])
    }
}

impl TableSource for Rated {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.0
    }
    fn keys(&self) -> &[u32] {
        &[1, 2, 3, 4]
    }
    fn cell(&self, key: u32, col: ColumnId) -> Cell {
        match (col, key) {
            (RATING, 1) => Cell::NotApplicable,
            (RATING, 2) => Cell::Empty,
            (RATING, _) => Cell::read(format!("{key} A")),
            _ => Cell::Text(format!("-F{key}")),
        }
    }
    fn row_label(&self, key: u32, _: &Words) -> String {
        format!("Device -F{key}")
    }
}

#[test]
fn it_is_written_as_shown_and_is_no_value() {
    let src = Rated::new();
    let mut v = ViewModel::default();
    v.rebuild(&src);
    v.set_query(&src, "- -");
    assert_eq!(v.visible_keys(), [0u32; 0], "a search finds values");
    v.set_query(&src, "");
    for dir in [Dir::Asc, Dir::Desc] {
        v.set_sort(&src, Some((RATING, dir)));
        assert_eq!(v.visible_keys()[2..], [1, 2], "after every value, as a blank is: {dir:?}");
    }
    v.set_sort(&src, None);
    v.set_group(&src, Some(RATING));
    let last = v.rows().iter().rposition(|r| matches!(r, Row::Group { .. })).unwrap();
    assert_eq!(v.rows()[last + 1..], [Row::Item(1), Row::Item(2)], "with the blanks, last");

    let mut h = harness(
        |ui, s: &mut (Table<u32>, Rated)| {
            s.0.show(ui, &s.1);
        },
        (Table::new("rated", "Rated"), src),
    );
    h.run();
    let (table, src) = h.state();
    let csv = table.csv(src);
    assert!(csv.contains("-F1,- - -\r\n") && csv.contains("-F2,\r\n"), "{csv}");
}
