//! The sheet numbers and pagination of generated pages.

use ecad_electrical::pages::generated::{Breaks, paginate, paginate_with, sheet_number};

#[test]
fn continuation_sheets_are_numbered_in_sequence() {
    for (n, i, want) in [
        ("400", 0, "400"),
        ("400", 1, "401"),
        ("400", 2, "402"),
        ("0090", 1, "0091"),
        ("B10", 1, "B11"),
        ("099", 1, "100"),
        ("BOM", 1, "BOM2"),
        ("BOM", 2, "BOM3"),
        ("18446744073709551615", 1, "184467440737095516152"),
    ] {
        assert_eq!(sheet_number(n, i), want, "{n} sheet {i}");
    }
}

#[test]
fn a_continued_heading_takes_a_row_of_its_sheet() {
    let mut heads = vec![Some("+CP1".to_string())];
    heads.extend(std::iter::repeat_n(None, 88));
    let sheets = paginate(&heads, 44);
    assert_eq!(sheets.len(), 3);
    for (start, end, cont) in &sheets {
        assert!(end - start + usize::from(cont.is_some()) <= 44);
    }
    assert_eq!(sheets[1].2.as_deref(), Some("+CP1"));
    assert_eq!(paginate(&[], 44).len(), 1);
}

#[test]
fn a_group_that_fits_on_a_sheet_is_never_split() {
    let group = |name: &str, rows: usize| std::iter::once(Some(name.to_string())).chain(std::iter::repeat_n(None, rows)).collect::<Vec<_>>();
    let heads: Vec<Option<String>> = [group("+A", 6), group("+B", 6), group("+C", 25), group("+D", 2)].concat();
    let per = 10;
    let sheets = paginate_with(&heads, Breaks::BetweenGroups { lead: 2 }, per);
    // Every row once, in order, no sheet over full.
    assert_eq!(sheets.iter().flat_map(|(a, b, _)| *a..*b).collect::<Vec<_>>(), (0..heads.len()).collect::<Vec<_>>());
    assert!(sheets.iter().all(|(a, b, cont)| b - a + usize::from(cont.is_some()) <= per), "{sheets:?}");
    let carried: Vec<&str> = sheets.iter().filter_map(|(_, _, cont)| cont.as_deref()).collect();
    assert!(!carried.is_empty() && carried.iter().all(|c| *c == "+C"), "only the group longer than a sheet is carried on: {sheets:?}");
    // No sheet ends in a heading with nothing under it.
    assert!(sheets.iter().all(|(_, b, _)| heads[*b - 1].is_none()), "{sheets:?}");
}
