//! The one table. Model tests (plain Rust) and widget tests (kittest, no wgpu); the
//! timing of 10,000 rows is the ignored `measure_10k_rows`, run in release by hand.

use std::collections::HashMap;
use std::time::Instant;

use ecad_widgets::table::{
    Cell, Changed, Column, ColumnId, Dir, Row, Selection, TINT_SECONDS, Table, TableEvent, TableSource, TintMap, ViewModel, Width, Words, export,
    natural_cmp,
};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::common::harness;

const TAG: ColumnId = ColumnId(0);
const DESC: ColumnId = ColumnId(1);
const PAGE: ColumnId = ColumnId(2);
const KIND: ColumnId = ColumnId(3);

/// A small device-like source: tag and description set here, page read (a go-to), kind read.
#[derive(Clone, Debug)]
struct Demo {
    cols: Vec<Column>,
    keys: Vec<u32>,
    rows: HashMap<u32, [String; 4]>,
    /// The source groups its switches itself.
    own: bool,
}

impl Demo {
    fn new(rows: &[(u32, &str, &str, &str, &str)]) -> Self {
        Demo {
            own: false,
            cols: vec![
                Column::set(0, "Tag", Width::Initial(120.0)),
                Column::set(1, "Description", Width::Remainder),
                Column::read(2, "Page", Width::Initial(80.0)),
                Column::read(3, "Kind", Width::Initial(100.0)).groupable(),
            ],
            keys: rows.iter().map(|r| r.0).collect(),
            rows: rows.iter().map(|(k, a, b, c, d)| (*k, [a.to_string(), b.to_string(), c.to_string(), d.to_string()])).collect(),
        }
    }

    fn set(&mut self, k: u32, col: usize, v: &str) {
        if let Some(slot) = self.rows.get_mut(&k).and_then(|r| r.get_mut(col)) {
            *slot = v.to_string();
        }
    }
}

impl TableSource for Demo {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[u32] {
        &self.keys
    }
    fn cell(&self, key: u32, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(&key) else { return Cell::Empty };
        match col {
            TAG => Cell::Input(r[0].clone()),
            DESC => Cell::Input(r[1].clone()),
            PAGE => Cell::go(r[2].clone()),
            KIND => Cell::read(r[3].clone()),
            _ => Cell::Empty,
        }
    }
    fn row_label(&self, key: u32, _: &Words) -> String {
        self.rows.get(&key).map_or_else(String::new, |r| format!("Device {}", r[0]))
    }
    /// `hall/room` is in `hall`.
    fn group_levels(&self, _: ColumnId, group: &str) -> Vec<String> {
        let ends = group.match_indices('/').map(|(at, _)| at).chain([group.len()]);
        ends.map(|end| group[..end].to_string()).collect()
    }
    /// Switches stand together, as one row that opens.
    fn own_group(&self, key: u32) -> Option<&'static str> {
        self.rows.get(&key).filter(|r| self.own && r[3] == "switch").map(|_| "switches")
    }
    fn chips(&self) -> &[&'static str] {
        &["Coils"]
    }
    fn chip(&self, key: u32, _chip: usize) -> bool {
        self.rows.get(&key).is_some_and(|r| r[3] == "coil")
    }
}

fn demo() -> Demo {
    Demo::new(&[
        (1, "-K10", "Pump contactor", "3", "coil"),
        (2, "-K2", "Fan contactor", "1", "coil"),
        (3, "-Q1", "Main switch", "1", "switch"),
        (4, "-K1", "Heater contactor", "2", "coil"),
        (5, "-S3", "Stop button", "4", "switch"),
    ])
}

fn tags(v: &ViewModel<u32>, src: &Demo) -> Vec<String> {
    v.rows()
        .iter()
        .map(|r| match r {
            Row::Group { label, count, open, depth } => format!("{}[{label} {count}{}]", ">".repeat(*depth), if *open { "" } else { " closed" }),
            Row::Item(k) => src.rows.get(k).map(|r| r[0].clone()).unwrap_or_default(),
        })
        .collect()
}

/// Rows the source groups itself are one closed row that opens, a single one is itself; a search shows them, and a column's
/// sort or groups take their place.
#[test]
fn a_sources_own_group_is_closed_until_it_is_opened() {
    let mut src = demo();
    src.own = true;
    src.keys = vec![1, 2, 4, 3, 5];
    let mut v = ViewModel::default();
    v.rebuild(&src);
    let closed = ["-K10", "-K2", "-K1", "[switches 2 closed]"];
    assert_eq!(tags(&v, &src), closed);
    assert_eq!((v.item_count(), v.listed_keys()), (5, vec![1, 2, 4, 3, 5]), "closed, not gone");
    v.toggle_group(&src, "switches");
    let open = ["-K10", "-K2", "-K1", "[switches 2]", "-Q1", "-S3"];
    assert_eq!(tags(&v, &src), open);
    v.rebuild(&src);
    assert_eq!(tags(&v, &src), open, "read again, still open");
    v.set_group(&src, Some(KIND));
    assert_eq!(tags(&v, &src)[0], "[coil 3]");
    v.set_group(&src, None);
    assert_eq!(tags(&v, &src), open);
    v.toggle_group(&src, "switches");
    v.set_query(&src, "s");
    assert!(tags(&v, &src).contains(&"-S3".to_string()), "a search shows what it finds: {:?}", tags(&v, &src));
    v.set_query(&src, "");
    assert_eq!(tags(&v, &src), closed);
    v.open_own(&src, &[5]);
    assert_eq!(tags(&v, &src), open);
    v.close_own();
    src.keys.pop();
    v.patch(&src, &[5]);
    assert_eq!(tags(&v, &src), ["-K10", "-K2", "-K1", "-Q1"], "one alone is itself");
    v.set_sort(&src, Some((TAG, Dir::Asc)));
    assert_eq!(tags(&v, &src), ["-K1", "-K2", "-K10", "-Q1"]);
}

/// Criterion 1: natural tag order.
#[test]
fn natural_order_puts_k2_before_k10() {
    use std::cmp::Ordering::*;
    for (a, b, o) in
        [("-K2", "-K10", Less), ("-K10", "-K2", Greater), ("-k1", "-K2", Less), ("1.10", "1.9", Greater), ("X", "X", Equal), ("", "a", Less)]
    {
        assert_eq!(natural_cmp(a, b), o, "{a} vs {b}");
    }
}

/// Criterion 1: filter, group and sort give the expected order (a table of cases).
#[test]
fn filter_group_and_sort_give_the_expected_order() {
    let src = demo();
    type Case = (Option<(ColumnId, Dir)>, Option<ColumnId>, &'static str, bool, &'static [&'static str]);
    let cases: &[Case] = &[
        (None, None, "", false, &["-K10", "-K2", "-Q1", "-K1", "-S3"]),
        (Some((TAG, Dir::Asc)), None, "", false, &["-K1", "-K2", "-K10", "-Q1", "-S3"]),
        (Some((TAG, Dir::Desc)), None, "", false, &["-S3", "-Q1", "-K10", "-K2", "-K1"]),
        (Some((TAG, Dir::Asc)), None, "contactor", false, &["-K1", "-K2", "-K10"]),
        (Some((TAG, Dir::Asc)), None, "", true, &["-K1", "-K2", "-K10"]),
        (Some((TAG, Dir::Asc)), Some(KIND), "", false, &["[coil 3]", "-K1", "-K2", "-K10", "[switch 2]", "-Q1", "-S3"]),
        (Some((PAGE, Dir::Asc)), Some(KIND), "main", false, &["[switch 1]", "-Q1"]),
    ];
    for (sort, group, query, chip, want) in cases {
        let mut v = ViewModel::default();
        v.rebuild(&src);
        v.set_sort(&src, *sort);
        v.set_group(&src, *group);
        v.set_query(&src, query);
        v.set_chip(&src, 0, *chip);
        assert_eq!(tags(&v, &src), *want, "sort {sort:?} group {group:?} query {query:?} chip {chip}");
    }
    // A closed group keeps its heading and count, without its rows.
    let mut v = ViewModel::default();
    v.rebuild(&src);
    v.set_group(&src, Some(KIND));
    v.toggle_group(&src, "coil");
    assert_eq!(tags(&v, &src), ["[coil 3 closed]", "[switch 2]", "-Q1", "-S3"]);
}

/// A group is listed in the groups it is in, each counting every row in it; folded, it folds the groups in it.
#[test]
fn a_group_in_a_group_is_counted_and_folded_with_it() {
    let at = |key, tag, kind| (key, tag, "", "1", kind);
    let src = Demo::new(&[
        at(1, "-K1", "hall/room 10"),
        at(2, "-K2", "hall"),
        at(3, "-K3", "yard/shed"),
        at(4, "-K4", "hall/room 2/desk"),
        at(5, "-K5", "hall/room 2"),
    ]);
    let mut v = ViewModel::default();
    v.rebuild(&src);
    v.set_group(&src, Some(KIND));
    let yard = ["[yard 1]", ">[yard/shed 1]", "-K3"];
    let hall = ["[hall 4]", "-K2", ">[hall/room 2 2]", "-K5", ">>[hall/room 2/desk 1]", "-K4", ">[hall/room 10 1]", "-K1"];
    assert_eq!(tags(&v, &src), [&hall[..], &yard[..]].concat());
    v.toggle_group(&src, "hall/room 2");
    assert_eq!(tags(&v, &src)[..5], ["[hall 4]", "-K2", ">[hall/room 2 2 closed]", ">[hall/room 10 1]", "-K1"]);
    v.toggle_group(&src, "hall");
    assert_eq!(tags(&v, &src), [&["[hall 4 closed]"], &yard[..]].concat());
    v.set_query(&src, "-k4");
    assert_eq!(tags(&v, &src), ["[hall 1 closed]"]);
}

/// Criterion 1: the selection is a set of keys, so it survives sort and filter.
#[test]
fn selection_survives_sort_and_filter() {
    let src = demo();
    let mut v = ViewModel::default();
    v.rebuild(&src);
    let mut sel = Selection::default();
    sel.click(2);
    sel.extend_to(4, &v.visible_keys());
    assert_eq!(sel.keys().iter().copied().collect::<Vec<_>>(), [2, 3, 4], "range in the source order");
    v.set_sort(&src, Some((TAG, Dir::Desc)));
    v.set_query(&src, "contactor");
    assert_eq!(sel.keys().iter().copied().collect::<Vec<_>>(), [2, 3, 4]);
    assert_eq!(sel.in_order(&v.visible_keys()), [2, 4, 3], "shown first (-K2, -K1), then the filtered-out -Q1");
    sel.retain(|k| k != 3);
    assert_eq!(sel.keys().len(), 2);
}

/// Criterion 1: patching a touched key moves it to its sorted place without a rebuild, and only
/// its changed cells are reported for the tint.
#[test]
fn patching_a_key_moves_it_without_a_rebuild() {
    let mut src = demo();
    let mut v = ViewModel::default();
    v.rebuild(&src);
    v.set_sort(&src, Some((TAG, Dir::Asc)));
    let builds = v.builds;
    src.set(4, 0, "-K20");
    let changed = v.patch(&src, &[4]);
    assert_eq!(changed, [(4, TAG)], "only the tag cell changed");
    assert_eq!(tags(&v, &src), ["-K2", "-K10", "-K20", "-Q1", "-S3"]);
    assert_eq!(v.builds, builds, "no rebuild");
    assert_eq!(v.patches, 1);
    // Added and removed rows patch the same way.
    src.keys.push(6);
    src.rows.insert(6, ["-K5".into(), "New".into(), "5".into(), "coil".into()]);
    src.keys.retain(|k| *k != 3);
    src.rows.remove(&3);
    let changed = v.patch(&src, &[6, 3]);
    assert!(changed.is_empty(), "new and removed rows are not tinted: {changed:?}");
    assert_eq!(tags(&v, &src), ["-K2", "-K5", "-K10", "-K20", "-S3"]);
    assert_eq!(v.builds, builds);
}

/// With no sort column, a patch follows the source's new order, also for rows
/// that moved without being touched (a renamed device re-sorted in its list).
#[test]
fn patching_under_the_source_order_follows_a_reordered_source() {
    let mut src = demo();
    let mut v = ViewModel::default();
    v.rebuild(&src);
    assert_eq!(tags(&v, &src), ["-K10", "-K2", "-Q1", "-K1", "-S3"]);
    // -S3 renamed -A1: the source lists it first; -Q1 also moves behind -K1 untouched.
    src.set(5, 0, "-A1");
    src.keys = vec![5, 1, 2, 4, 3];
    let builds = v.builds;
    let changed = v.patch(&src, &[5]);
    assert_eq!(changed, [(5, TAG)]);
    assert_eq!(tags(&v, &src), ["-A1", "-K10", "-K2", "-K1", "-Q1"], "the source's order");
    assert_eq!(v.builds, builds, "no rebuild");
    // A row added in the middle of the source.
    src.keys = vec![5, 1, 6, 2, 4, 3];
    src.rows.insert(6, ["-B2".into(), "New".into(), "2".into(), "coil".into()]);
    v.patch(&src, &[6]);
    assert_eq!(tags(&v, &src), ["-A1", "-K10", "-B2", "-K2", "-K1", "-Q1"]);
    assert_eq!(v.item_count(), 6);
}

/// Criterion 1: the tint lasts 1.2 s and is only on the changed cells.
#[test]
fn the_tint_lasts_1_2_s_on_changed_cells_only() {
    let mut t = TintMap::default();
    t.mark([(4u32, TAG)], 10.0);
    assert_eq!(t.level(4, TAG, 10.0), 1.0);
    assert!(t.level(4, TAG, 10.6) > 0.4 && t.level(4, TAG, 10.6) < 0.6, "fading");
    assert_eq!(t.level(4, DESC, 10.1), 0.0, "other cells of the row");
    assert_eq!(t.level(3, TAG, 10.1), 0.0, "other rows");
    assert!(t.live(10.0 + TINT_SECONDS - 0.01));
    assert_eq!(t.level(4, TAG, 10.0 + TINT_SECONDS + 0.01), 0.0);
    assert!(!t.live(10.0 + TINT_SECONDS + 0.01));

    // Through the table's update map entry point.
    let mut src = demo();
    let mut table = Table::new("tint", "Devices");
    table.update_at(&src, Changed::All, 0.0);
    src.set(1, 1, "Pump contactor 2");
    table.update_at(&src, Changed::Keys(vec![1]), 5.0);
    assert_eq!(table.tint.tinted(5.5), [(1, DESC)]);
    assert_eq!(table.view.builds, 1);
    table.update_at(&src, Changed::Nothing, 6.0);
    assert_eq!((table.view.builds, table.view.patches), (1, 1), "nothing changed: nothing done");
}

/// CSV of the shown rows, quoted where needed.
#[test]
fn csv_has_the_shown_rows_and_columns() {
    let mut src = demo();
    src.set(3, 1, "Main, \"big\" switch");
    let csv = export::csv(&src, &src.cols, &[3, 2], &Words::default());
    assert_eq!(csv, "Tag,Description,Page,Kind\r\n-Q1,\"Main, \"\"big\"\" switch\",1,switch\r\n-K2,Fan contactor,1,coil\r\n");
}

/// The toolbar's CSV button says what it does: it copies the shown rows (the app puts them on the clipboard),
/// so it reads "Copy as CSV", never "Export"; the button beside it saves them as Excel, its numbers as numbers.
#[test]
fn the_csv_button_says_it_copies() {
    let mut h = widget(demo());
    assert!(h.query_by_label("Export CSV").is_none());
    h.get_by_label("Copy as CSV").click();
    h.run();
    assert!(
        h.state().2.iter().any(|e| matches!(e, TableEvent::Export(export::Export::Copy(csv)) if csv.starts_with("Tag,"))),
        "the shown rows as CSV"
    );
    h.get_by_label("Save as Excel\u{2026}").click();
    h.run();
    let grid = h.state().2.iter().find_map(|e| if let TableEvent::Export(export::Export::Excel(g)) = e { Some(g) } else { None }).unwrap();
    assert_eq!((grid.headings[0].as_str(), grid.rows.len()), ("Tag", h.state().0.view.item_count()));
}

/// A column off until ticked is on neither the table nor its CSV before its tick in the chooser.
#[test]
fn a_column_off_until_ticked_shows_once_it_is_ticked() {
    let mut src = demo();
    let page = src.cols.iter().position(|c| c.title == "Page").unwrap();
    src.cols[page] = src.cols[page].clone().off_until_ticked();
    let mut h = widget(src);
    let csv = |h: &mut egui_kittest::Harness<'static, _>| {
        h.get_by_label("Copy as CSV").click();
        h.run();
    };
    csv(&mut h);
    let last = |events: &[TableEvent<u32>]| {
        let csv = events.iter().rev().find_map(|e| if let TableEvent::Export(export::Export::Copy(c)) = e { Some(c.clone()) } else { None });
        csv.unwrap().lines().next().unwrap().to_string()
    };
    assert_eq!(last(&h.state().2), "Tag,Description,Kind");
    h.state_mut().0.columns_open = true;
    h.run();
    h.get_by_role_and_label(Role::CheckBox, "Page").click();
    h.run();
    h.state_mut().0.columns_open = false;
    h.run();
    csv(&mut h);
    assert_eq!(last(&h.state().2), "Tag,Description,Page,Kind");
}

/// A column hidden in the chooser is in neither the CSV nor the workbook: they hold what the table shows.
#[test]
fn a_column_hidden_on_screen_is_in_no_export() {
    let mut h = widget(demo());
    h.state_mut().0.columns_open = true;
    h.run();
    h.get_by_role_and_label(Role::CheckBox, "Description").click();
    h.run();
    let (t, src, _) = h.state();
    let csv = t.csv(src);
    assert_eq!(csv.lines().next(), Some("Tag,Page,Kind"));
    assert_eq!(t.grid(src).headings, ["Tag", "Page", "Kind"]);
}

/// A synthetic source of `n` rows.
fn big(n: u32) -> Demo {
    let rows: Vec<(u32, String, String, String, String)> = (0..n)
        .map(|i| {
            (
                i,
                format!("-K{}", (i * 7919) % n),
                format!("Device number {i} of the big list"),
                format!("{}", i % 500),
                ["coil", "switch", "fuse"][(i % 3) as usize].to_string(),
            )
        })
        .collect();
    let references: Vec<(u32, &str, &str, &str, &str)> =
        rows.iter().map(|(k, a, b, c, d)| (*k, a.as_str(), b.as_str(), c.as_str(), d.as_str())).collect();
    Demo::new(&references)
}

/// Criterion 6, fast part: 10 000 rows build, sort, group and filter within 10× the targets
/// (sort or group ≤ 20 ms, filter ≤ 10 ms in release); a generous bound, not a benchmark.
#[test]
fn ten_thousand_rows_sort_and_filter_within_a_generous_bound() {
    let src = big(10_000);
    // The best of three, so another program on the machine is not measured.
    let mut best = [f64::MAX; 3];
    for _ in 0..3 {
        let mut v = ViewModel::default();
        v.rebuild(&src);
        let mut time = |step: usize, run: &mut dyn FnMut(&mut ViewModel<u32>)| {
            let t = Instant::now();
            run(&mut v);
            best[step] = best[step].min(t.elapsed().as_secs_f64() * 1e3);
        };
        time(0, &mut |v| v.set_sort(&src, Some((TAG, Dir::Asc))));
        time(1, &mut |v| v.set_group(&src, Some(KIND)));
        time(2, &mut |v| v.set_query(&src, "number 12"));
        assert_eq!(v.visible_keys().len(), 111, "12, 120–129, 1200–1299");
    }
    let [sort, group, filter] = best;
    assert!(sort <= 200.0 && group <= 200.0 && filter <= 100.0, "sort {sort:.1} ms, group {group:.1} ms, filter {filter:.1} ms");
}

type State = (Table<u32>, Demo, Vec<TableEvent<u32>>);

fn widget(src: Demo) -> egui_kittest::Harness<'static, State> {
    harness(
        |ui, s: &mut State| {
            let events = s.0.show(ui, &s.1);
            s.2.extend(events);
        },
        (Table::new("demo", "Devices"), src, Vec::new()),
    )
}

fn commits(s: &State) -> Vec<(u32, ColumnId, String)> {
    s.2.iter()
        .filter_map(|e| match e {
            TableEvent::Commit { key, col, value } => Some((*key, *col, value.clone())),
            _ => None,
        })
        .collect()
}

/// Criterion 2: Enter on a set cell starts the edit, Enter commits one `Commit`, Esc reverts, Tab
/// goes to the next set cell.
#[test]
fn enter_edits_enter_commits_esc_reverts_tab_moves() {
    let mut h = widget(demo());
    h.get_by_label("Device -K2").click();
    h.run();
    assert_eq!(h.state().0.selection.keys().iter().copied().collect::<Vec<_>>(), [2]);
    // The click landed in the Description column (the row's middle); start on Tag instead.
    h.state_mut().0.cursor_col = Some(TAG);
    h.key_press(Key::Enter);
    h.run();
    assert!(h.state().0.edit.as_ref().is_some_and(|e| e.key == 2 && e.col == TAG), "{:?}", h.state().0.edit);
    let field = h.get_by_label("Edit Tag");
    field.type_text("0");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(commits(h.state()), [(2, TAG, "-K20".to_string())], "one commit");
    assert!(h.state().0.edit.is_none());

    // Esc reverts: nothing committed.
    h.state_mut().2.clear();
    h.key_press(Key::Enter);
    h.run();
    h.get_by_label("Edit Tag").type_text("zz");
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert!(commits(h.state()).is_empty() && h.state().0.edit.is_none(), "{:?}", h.state().2);

    // Tab commits and goes to the next set cell (Description of the same row).
    h.key_press(Key::Enter);
    h.run();
    h.get_by_label("Edit Tag").type_text("9");
    h.run();
    h.key_press(Key::Tab);
    h.run();
    assert_eq!(commits(h.state()), [(2, TAG, "-K29".to_string())]);
    assert!(h.state().0.edit.as_ref().is_some_and(|e| e.key == 2 && e.col == DESC && e.text == "Fan contactor"), "{:?}", h.state().0.edit);
}

/// Typing on a picked cell that is set here starts its edit with what is typed (it replaces the value): no
/// double-click or Enter needed, and nothing typed is lost; Ctrl+A in the edit is the editor's, not every row.
#[test]
fn typing_on_a_picked_cell_starts_its_edit() {
    let mut h = widget(demo());
    h.get_by_label("Device -K2").click();
    h.run();
    h.state_mut().0.cursor_col = Some(TAG);
    h.run();
    h.event(egui::Event::Text("-K7".into()));
    h.run();
    assert!(h.state().0.edit.as_ref().is_some_and(|e| e.key == 2 && e.col == TAG && e.text == "-K7"), "{:?}", h.state().0.edit);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.run();
    assert_eq!(h.state().0.selection.keys().len(), 1, "Ctrl+A in the edit selects no rows, only the editor's text");
    h.get_by_label("Edit Tag").type_text("-K8");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(commits(h.state()), [(2, TAG, "-K8".to_string())], "what was typed, whole");
}

/// Criterion 2: read cells cannot be edited; Enter or a click on one with a target emits `GoTo`.
#[test]
fn read_cells_do_not_edit_and_go_to() {
    let mut h = widget(demo());
    h.get_by_label("Device -Q1").click();
    h.run();
    h.state_mut().0.cursor_col = Some(PAGE);
    h.key_press(Key::Enter);
    h.run();
    assert!(h.state().0.edit.is_none(), "a read cell does not edit");
    assert!(h.state().2.contains(&TableEvent::GoTo { key: 3, col: PAGE }), "{:?}", h.state().2);
    h.key_press(Key::F2);
    h.run();
    assert!(h.state().0.edit.is_none());
    h.state_mut().2.clear();
    if let Some(n) = h.get_all_by_label("4").next() {
        n.click();
    }
    h.run();
    assert!(h.state().2.contains(&TableEvent::GoTo { key: 5, col: PAGE }), "{:?}", h.state().2);
}

/// Criterion 2: Shift-click selects a range in the shown order; Ctrl-click toggles.
#[test]
fn shift_click_selects_a_range() {
    let mut h = widget(demo());
    h.get_by_label("Device -K2").click();
    h.run();
    h.get_by_label("Device -S3").click_modifiers(egui::Modifiers::SHIFT);
    h.run();
    let sel: Vec<u32> = h.state().0.selection.keys().iter().copied().collect();
    assert_eq!(sel, [2, 3, 4, 5]);
    assert_eq!(h.state().2.last(), Some(&TableEvent::Selected(vec![2, 3, 4, 5])));
    h.get_by_label("Device -Q1").click_modifiers(egui::Modifiers::COMMAND);
    h.run();
    assert_eq!(h.state().0.selection.keys().iter().copied().collect::<Vec<_>>(), [2, 4, 5]);
}

/// Criterion 2: a refusal from the owner shows under the cell, and the value reverts.
#[test]
fn a_refusal_shows_under_the_cell_and_the_value_reverts() {
    let mut h = widget(demo());
    h.get_by_label("Device -K2").click();
    h.run();
    h.state_mut().0.cursor_col = Some(TAG);
    h.key_press(Key::Enter);
    h.run();
    h.get_by_label("Edit Tag").type_text("0");
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(commits(h.state()).len(), 1);
    // The owner's command refused it: the source keeps -K2.
    h.state_mut().0.refuse(2, TAG, "-K20 is used by another device.");
    h.run();
    h.get_by_label("-K20 is used by another device.");
    assert!(h.query_by_label("Device -K2").is_some(), "the row shows the source's value");
    h.get_by_label("Device -Q1").click();
    h.run();
    assert!(h.query_by_label("-K20 is used by another device.").is_none(), "gone at the next click");
}

/// Virtualised: 10 000 rows lay out only the visible ones.
#[test]
fn ten_thousand_rows_lay_out_only_the_visible_ones() {
    let h = widget(big(10_000));
    let drawn = h.state().0.rows_drawn;
    assert!(drawn > 5 && drawn < 40, "{drawn} rows laid out");
}

/// The `ui` measure (criterion 6): 10 000 rows, scrolled frame by frame; prints the table body's
/// time per frame, sort, group and filter. Run in release:
/// `cargo test -p ecad-widgets --release table::measure -- --ignored --nocapture`.
#[test]
#[ignore = "measure: run by hand in release (criterion 6)"]
fn measure_10k_rows() {
    let src = big(10_000);
    let mut v = ViewModel::default();
    let t = Instant::now();
    v.rebuild(&src);
    let build = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    v.set_sort(&src, Some((TAG, Dir::Asc)));
    let sort = t.elapsed().as_secs_f64() * 1e3;
    let t = Instant::now();
    v.set_group(&src, Some(KIND));
    let group = t.elapsed().as_secs_f64() * 1e3;
    let mut filter = 0.0f64;
    for q in ["n", "nu", "num", "numb", "number 1", "number 12"] {
        let t = Instant::now();
        v.set_query(&src, q);
        filter = filter.max(t.elapsed().as_secs_f64() * 1e3);
    }
    // Scrolling: the table body drawn while the scroll offset moves down the list.
    let mut times = Vec::new();
    let mut h = harness(
        |ui, s: &mut (Table<u32>, Demo, Vec<f64>)| {
            let t = Instant::now();
            s.0.show(ui, &s.1);
            s.2.push(t.elapsed().as_secs_f64() * 1e3);
        },
        (Table::new("measure", "Rows"), src, Vec::new()),
    );
    for _ in 0..300 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -600.0),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.input_mut().events.push(egui::Event::PointerMoved(egui::pos2(450.0, 400.0)));
        h.step();
    }
    times.extend(h.state().2.iter().skip(5).copied());
    times.sort_by(f64::total_cmp);
    let p = |q: f64| times.get(((times.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
    println!(
        "ui measure, 10 000 rows: build {build:.1} ms, sort {sort:.1} ms, group {group:.1} ms, filter keystroke max {filter:.2} ms; \
         table body per frame median {:.2} ms, p95 {:.2} ms, max {:.2} ms over {} frames",
        p(0.5),
        p(0.95),
        p(1.0),
        times.len()
    );
}

/// A source with a tree column and a choice column: row 1 has rows under it, row 2 is one of them.
#[derive(Debug)]
struct Kinds {
    cols: Vec<Column>,
    keys: Vec<u32>,
    open: bool,
    kind: [String; 2],
}

const WORDS: &[&str] = &["", "line", "return", "earth"];

impl TableSource for Kinds {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[u32] {
        &self.keys
    }
    fn cell(&self, key: u32, col: ColumnId) -> Cell {
        match (key, col.0) {
            (1, 0) => Cell::Tree { depth: 0, open: Some(self.open), text: "L1".into(), set: false },
            (2, 0) => Cell::Tree { depth: 1, open: None, text: "L2".into(), set: false },
            (k, 1) => Cell::Input(self.kind.get(k as usize - 1).cloned().unwrap_or_default()),
            _ => Cell::Empty,
        }
    }
    fn row_label(&self, key: u32, _: &Words) -> String {
        format!("Potential L{key}")
    }
}

fn kinds() -> egui_kittest::Harness<'static, (Table<u32>, Kinds, Vec<TableEvent<u32>>)> {
    let src = Kinds {
        cols: vec![Column::read(0, "Name", Width::Initial(120.0)), Column::choice(1, "Kind", Width::Remainder, WORDS)],
        keys: vec![1, 2],
        open: true,
        kind: ["line".into(), String::new()],
    };
    harness(
        |ui, s: &mut (Table<u32>, Kinds, Vec<TableEvent<u32>>)| {
            let events = s.0.show(ui, &s.1);
            s.2.extend(events);
        },
        (Table::new("kinds", "Potentials"), src, Vec::new()),
    )
}

/// A choice column edits with its words: Down steps to the next word and Enter commits it, and Esc
/// commits nothing.
#[test]
fn a_choice_cell_steps_through_its_words_and_commits_on_enter() {
    let mut h = kinds();
    h.get_by_label("Potential L1").click();
    h.run();
    h.state_mut().0.cursor_col = Some(ColumnId(1));
    h.key_press(Key::Enter);
    h.run();
    h.run();
    assert!(h.state().0.edit.as_ref().is_some_and(|e| e.col == ColumnId(1) && e.text == "line"), "{:?}", h.state().0.edit);
    h.key_press(Key::ArrowDown);
    h.run();
    h.key_press(Key::Enter);
    h.run();
    let commits: Vec<_> = h.state().2.iter().filter(|e| matches!(e, TableEvent::Commit { .. })).cloned().collect();
    assert_eq!(commits, [TableEvent::Commit { key: 1, col: ColumnId(1), value: "return".into() }]);

    h.state_mut().2.clear();
    h.get_by_label("Potential L2").click();
    h.run();
    h.state_mut().0.cursor_col = Some(ColumnId(1));
    h.key_press(Key::Enter);
    h.run();
    h.run();
    assert!(h.state().0.edit.as_ref().is_some_and(|e| e.text.is_empty()), "{:?}", h.state().0.edit);
    h.key_press(Key::ArrowDown);
    h.run();
    h.key_press(Key::Escape);
    h.run();
    assert!(h.state().0.edit.is_none() && !h.state().2.iter().any(|e| matches!(e, TableEvent::Commit { .. })), "{:?}", h.state().2);
}

/// Left on an open tree row folds it and Right on a folded one unfolds it, as a click on the
/// chevron does. Right on an open row goes to the first row under it, Left on a row with nothing
/// open under it goes to the row it is under; a top row goes nowhere.
#[test]
fn left_and_right_fold_tree_rows_and_walk_the_tree() {
    let mut h = kinds();
    h.get_by_label("Potential L1").click();
    h.run();
    let buttons = |s: &(Table<u32>, Kinds, Vec<TableEvent<u32>>)| s.2.iter().filter(|e| matches!(e, TableEvent::Button { .. })).count();
    h.state_mut().2.clear();
    h.key_press(Key::ArrowRight);
    h.run();
    assert_eq!(buttons(h.state()), 0, "already open");
    assert_eq!(h.state().0.selection.cursor(), Some(2), "to the first row under it");
    h.key_press(Key::ArrowLeft);
    h.run();
    assert_eq!(buttons(h.state()), 0, "nothing under L2");
    assert_eq!(h.state().0.selection.cursor(), Some(1), "back to the row it is under");
    h.key_press(Key::ArrowLeft);
    h.run();
    assert!(h.state().2.contains(&TableEvent::Button { key: 1, col: ColumnId(0), index: 0 }), "{:?}", h.state().2);
    h.state_mut().1.open = false;
    h.state_mut().2.clear();
    h.key_press(Key::ArrowLeft);
    h.run();
    assert_eq!((buttons(h.state()), h.state().0.selection.cursor()), (0, Some(1)), "a folded top row goes nowhere");
    h.key_press(Key::ArrowRight);
    h.run();
    assert!(h.state().2.contains(&TableEvent::Button { key: 1, col: ColumnId(0), index: 0 }), "{:?}", h.state().2);
}

/// A column starts wide enough for its heading: a heading longer than the width the source asked for
/// (a longer word in another language) is shown whole, not cut to an ellipsis.
#[test]
fn a_column_starts_wide_enough_for_its_heading() {
    let mut src = Demo::new(&[(1, "-K01", "Contactor", "1", "Coil")]);
    src.cols[2] = Column::read(2, "Pertes au régime assigné", Width::Initial(60.0));
    let mut h = widget(src);
    h.run();
    let headings: Vec<String> = h
        .output()
        .shapes
        .iter()
        .filter_map(|c| if let egui::Shape::Text(t) = &c.shape { Some(t.galley.rows.iter().map(|r| r.text()).collect::<String>()) } else { None })
        .filter(|t| t.starts_with("Pertes"))
        .collect();
    assert_eq!(headings, vec!["Pertes au régime assigné".to_string()]);
}

/// A group's heading is one row across: no column line shows in it, and the rows between have theirs.
#[test]
fn no_column_line_runs_through_a_group_heading() {
    let mut h =
        widget(Demo::new(&[(1, "-K01", "Contactor", "1", "Coil"), (2, "-K02", "Contactor", "1", "Coil"), (3, "-X01", "Strip", "2", "Terminal")]));
    let src = h.state().1.clone();
    h.state_mut().0.view.set_group(&src, Some(KIND));
    h.run();
    let shapes: Vec<egui::Shape> = h.output().shapes.iter().map(|c| c.shape.clone()).collect();
    let upright = |s: &egui::Shape| match s {
        egui::Shape::LineSegment { points: [a, b], .. } if a.x == b.x && (a.y - b.y).abs() > 40.0 => Some((a.x, a.y.min(b.y), a.y.max(b.y))),
        _ => None,
    };
    let lines: Vec<(usize, (f32, f32, f32))> = shapes.iter().enumerate().filter_map(|(i, s)| Some((i, upright(s)?))).collect();
    assert!(lines.len() >= 2, "the columns have lines between them");
    for name in ["Coil \u{b7} 2", "Terminal \u{b7} 1"] {
        let row = h.get_by_label(name).rect();
        for (i, (x, top, bottom)) in &lines {
            assert!(*top < row.center().y && *bottom > row.center().y, "the line at {x} passes {name}");
            let over = |s: &egui::Shape| matches!(s, egui::Shape::Rect(r) if r.fill.a() == 255 && r.rect.contains(egui::pos2(*x, row.center().y)) && r.rect.width() >= row.width());
            assert!(shapes.iter().skip(i + 1).any(over), "the line at {x} shows in the heading {name}");
        }
    }
}

/// Cores with a "Not used" toggle.
#[derive(Debug)]
struct Cores {
    cols: Vec<Column>,
    keys: Vec<u32>,
}

impl TableSource for Cores {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[u32] {
        &self.keys
    }
    fn cell(&self, key: u32, col: ColumnId) -> Cell {
        match col.0 {
            0 => Cell::Text(format!("core {key}")),
            _ => Cell::Toggle(key % 2 == 1),
        }
    }
}

/// A test translator: German for the toggle's words, whose order ("ja" before "nein") is not the
/// value's, so a sort by the text would show.
fn german(s: &str) -> &str {
    match s {
        "yes" => "ja",
        "no" => "nein",
        other => other,
    }
}

/// A toggle cell holds its value: it sorts by it, and it shows, filters, names its row and exports in
/// the words of the language shown, following a change of language.
#[test]
fn a_toggle_cell_sorts_by_its_value_and_reads_in_the_language_shown() {
    let src = Cores {
        cols: vec![Column::read(0, "Core", Width::Initial(80.0)), Column::read(1, "Not used", Width::Initial(80.0))],
        keys: vec![1, 2, 3, 4],
    };
    let mut h = harness(
        |ui, s: &mut (Table<u32>, Cores)| {
            s.0.show(ui, &s.1);
        },
        (Table::new("cores", "Cores"), src),
    );
    h.get_by_label("core 1, yes");
    ecad_widgets::i18n::install(&h.ctx, german, |n, one, other| (if n == 1 { one } else { other }).replace("{n}", &n.to_string()));
    h.run();
    h.get_by_label("core 1, ja");
    assert!(h.query_by_label("core 1, yes").is_none(), "the row is named in the language shown");
    let (t, src) = h.state_mut();
    t.view.set_sort(&*src, Some((ColumnId(1), Dir::Asc)));
    assert_eq!(t.view.visible_keys(), vec![2, 4, 1, 3], "off first, then on, by the value");
    assert!(t.csv(&*src).contains("core 1,ja"), "{}", t.csv(&*src));
    t.query = "nein".into();
    h.run();
    assert_eq!(h.state().0.view.visible_keys(), vec![2, 4], "the filter matches the words shown");
}

/// A go-to with more places than its column has room for stays on one line, inside its row.
#[test]
fn a_go_to_too_long_for_its_column_keeps_to_one_line() {
    let mut src = demo();
    let places = "2/B1, 3/C1, 3/B2, 3/C2, 4/A1";
    src.set(1, 2, places);
    let mut h = widget(src);
    h.run();
    let tall = h.get_by_role_and_label(Role::Link, places).rect().height();
    assert!(tall < 24.0, "one line, not {tall}");
}

/// A filter that hides every row says so: the table's own empty words are for a table with no rows at all.
#[test]
fn a_filter_that_hides_every_row_says_nothing_matches() {
    let mut h = widget(demo());
    h.run();
    {
        let s = h.state_mut();
        s.0.empty = "No devices yet.";
        s.0.query = "no such device".into();
    }
    h.run();
    assert!(h.query_by_label(ecad_widgets::table::NO_MATCH).is_some(), "the filter's words");
    assert!(h.query_by_label("No devices yet.").is_none(), "not the empty table's");
    let mut h = widget(Demo::new(&[]));
    h.state_mut().0.empty = "No devices yet.";
    h.run();
    assert!(h.query_by_label("No devices yet.").is_some(), "a table with no rows says its own words");
}

/// While every table is locked, an edit of a set cell is refused: the editor does not open, the reason shows under
/// the cell and is announced (not a silent no-op); unlocked, the same edit starts.
#[test]
fn a_locked_table_refuses_an_edit_in_words() {
    let mut h = widget(demo());
    h.get_by_label("Device -K2").click();
    h.run();
    h.state_mut().0.cursor_col = Some(TAG);
    ecad_widgets::table::lock_all(&h.ctx, Some("Revision A is open read-only, so nothing was changed."));
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert!(h.state().0.edit.is_none(), "no editor");
    assert!(h.state().0.refusal.as_ref().is_some_and(|r| r.message.contains("open read-only")), "the reason under the cell");
    assert_eq!(ecad_widgets::live::last(&h.ctx).as_deref(), Some("Revision A is open read-only, so nothing was changed."), "announced");
    ecad_widgets::table::lock_all(&h.ctx, None);
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert!(h.state().0.edit.is_some(), "unlocked: the edit starts");
}

/// A refusal under its cell is shown whole (wrapped), never cut off with "…": every word of a long reason is drawn.
#[test]
fn a_long_refusal_is_shown_whole() {
    let why = "Revision A is open read-only, so nothing was changed. Use Back to current to edit the project; the revision stays as it was issued, and every page, table and field reads it until you go back to the current project, then type the tag again.";
    let mut h = widget(demo());
    h.get_by_label("Device -K2").click();
    h.run();
    h.state_mut().0.cursor_col = Some(TAG);
    ecad_widgets::table::lock_all(&h.ctx, Some(why));
    h.run();
    h.key_press(Key::Enter);
    h.run();
    h.run();
    let mut drawn = Vec::new();
    for c in &h.output().shapes {
        collect_text(&c.shape, &mut drawn);
    }
    let note = drawn.iter().find(|(text, _)| text == why).unwrap_or_else(|| panic!("the reason is drawn: {drawn:?}"));
    assert!(!note.1, "drawn whole, not cut off with an ellipsis");
}

/// Each text drawn, and whether it was cut off to fit (elided).
fn collect_text(shape: &egui::Shape, out: &mut Vec<(String, bool)>) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| collect_text(s, out)),
        egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.elided)),
        _ => {}
    }
}

fn paged(mode: ecad_widgets::paging::LongLists, src: Demo) -> egui_kittest::Harness<'static, State> {
    harness(
        move |ui, s: &mut State| {
            mode.install(ui.ctx());
            let events = s.0.show(ui, &s.1);
            s.2.extend(events);
        },
        (Table::new("demo", "Devices"), src, Vec::new()),
    )
}

/// Long lists = Pages: a list longer than its room shows the rows that fit and a page bar; PageDown turns the page
/// while the pointer is over it, and moving the selection past the page turns to the row's page.
#[test]
fn pages_show_the_rows_that_fit_and_turn_with_page_down_and_the_selection() {
    use ecad_widgets::paging::LongLists;
    let mut h = paged(LongLists::Pages, big(500));
    assert!(h.query_by_label_contains("Page 1 of").is_some(), "the page bar says where it is");
    let per = h.state().0.rows_drawn;
    assert!(per > 5 && per < 40, "{per} rows on the page");
    h.event(egui::Event::PointerMoved(egui::pos2(300.0, 300.0)));
    h.run_steps(2);
    h.key_press(Key::PageDown);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Page 2 of").is_some(), "PageDown turns to page 2");
    h.key_press(Key::PageUp);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Page 1 of").is_some(), "and PageUp back");
    // A row far down is revealed: its page is shown.
    h.state_mut().0.reveal(&[499]);
    h.run_steps(3);
    let last = format!("Page {} of {}", 500usize.div_ceil(per), 500usize.div_ceil(per));
    assert!(h.query_by_label_contains(&last).is_some(), "the last row's page is shown: {last}");
}

/// A row picked from outside the list is shown: its page is turned to, or it is scrolled to. Rows read again leave the list
/// where it is, and so does a pick of a row in view.
#[test]
fn a_row_picked_from_outside_is_brought_into_view() {
    use ecad_widgets::paging::LongLists;
    let shown = |h: &egui_kittest::Harness<'static, State>| {
        h.query_all_by_role(Role::Row).any(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
    };
    for mode in [LongLists::Pages, LongLists::Scroll] {
        let mut h = paged(mode, big(500));
        h.state_mut().0.selection.set([400]);
        h.run_steps(3);
        assert!(shown(&h), "{mode:?}: set");
        h.state_mut().0.selection.click(3);
        h.run_steps(3);
        assert!(shown(&h), "{mode:?}: clicked");
        h.state_mut().0.selection.keep([400]);
        h.run_steps(3);
        assert!(!shown(&h), "{mode:?}: read again");
        // The list stands at its top, and the row under the third is in view.
        let top = |h: &egui_kittest::Harness<'static, State>| h.query_all_by_role(Role::Row).next().unwrap().accesskit_node().label();
        let was = top(&h);
        h.state_mut().0.selection.set([5]);
        h.run_steps(3);
        assert!(shown(&h) && top(&h) == was, "{mode:?}: in view already");
    }
}

/// Rows that fit are all on one page with no page bar, also the one that has the bar's own row; one more brings the bar.
#[test]
fn a_list_as_tall_as_its_rows_has_no_page_bar() {
    use ecad_widgets::paging::{LongLists, table_height};
    for (rows, drawn, bar) in [(4, 4, false), (5, 5, false), (6, 6, false), (7, 5, true)] {
        let mut table = Table::new("demo", "Devices");
        table.toolbar = false;
        let h = harness(
            move |ui, s: &mut State| {
                LongLists::Pages.install(ui.ctx());
                let high = table_height(ui.ctx(), rows as usize, 5);
                ui.allocate_ui(egui::vec2(ui.available_width(), high), |ui| s.0.show(ui, &s.1));
            },
            (table, big(rows), Vec::new()),
        );
        assert_eq!(h.query_by_label_contains("Page 1 of").is_some(), bar, "{rows} rows");
        assert_eq!(h.state().0.rows_drawn, drawn, "{rows} rows");
    }
}

/// Long lists = Scroll: one scrolling column, no page bar; and a list that fits has no bar in either mode.
#[test]
fn scroll_shows_no_page_bar_and_a_short_list_needs_none() {
    use ecad_widgets::paging::LongLists;
    let h = paged(LongLists::Scroll, big(500));
    assert!(h.query_by_label_contains("Page 1 of").is_none());
    let h = paged(LongLists::Pages, demo());
    assert!(h.query_by_label_contains("Page 1 of").is_none());
}

/// A source whose search looks in words of its own, and whose Size sorts by a number it does not show.
struct Own {
    cols: Vec<Column>,
    keys: Vec<u32>,
}

const SIZES: [(&str, Option<f64>); 4] = [("ten", Some(10.0)), ("", None), ("two", Some(2.0)), ("half", Some(0.5))];

impl TableSource for Own {
    type Key = u32;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[u32] {
        &self.keys
    }
    fn cell(&self, key: u32, _: ColumnId) -> Cell {
        Cell::read(SIZES[key as usize].0)
    }
    fn row_label(&self, key: u32, _: &Words) -> String {
        format!("Row {key}")
    }
    fn own_words(&self) -> bool {
        true
    }
    fn words(&self, key: u32) -> String {
        if key == 3 { "-w01 half".into() } else { SIZES[key as usize].0.into() }
    }
    fn rank(&self, key: u32, _: ColumnId) -> Option<ecad_model::naming::order::Rank> {
        use ecad_model::naming::order::Rank;
        Some(SIZES[key as usize].1.map_or_else(|| Rank::Text(String::new()), Rank::Number))
    }
}

#[test]
fn a_source_searches_its_own_words_and_sorts_by_its_own_rank_with_blanks_last() {
    let src = Own { cols: vec![Column::read(0, "Size", Width::Remainder)], keys: vec![0, 1, 2, 3] };
    let mut v = ViewModel::<u32>::default();
    v.rebuild(&src);
    v.set_sort(&src, Some((ColumnId(0), Dir::Asc)));
    assert_eq!(v.visible_keys(), [3, 2, 0, 1]);
    v.set_sort(&src, Some((ColumnId(0), Dir::Desc)));
    assert_eq!(v.visible_keys(), [0, 2, 3, 1]);
    v.set_query(&src, "W01");
    assert_eq!(v.visible_keys(), [3], "found by a word no column shows");
    v.set_query(&src, "");
    assert_eq!(v.visible_keys().len(), 4);
}
