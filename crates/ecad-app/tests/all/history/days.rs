//! The days of History: a heading for each day and each month past, the branches' lines through a folded day, and the day
//! that opens for a step pointed at (`docs/user/history.md`, "The days"). The clock and the zone are the tests' own.
//! Pictures are written when `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; they are never committed.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use ecad_app::history::days::Clock;
use ecad_app::history::lines::{Day, Days, Open, Piece, Plan, Row, What};
use ecad_app::shell::state::LeftTab;
use ecad_engine::history::lines::{BranchLine, MergedIn};
use ecad_file::schema::{BranchId, BranchStatus};
use egui_kittest::kittest::Queryable;

use super::lines::{H, Pen, demo, fork_of, index, merge_of, to, whole_rows};
use crate::canvas::mouse::{Deltas, ok, shot};

/// `12-28` in 2026.
fn day(text: &str) -> Day {
    Some(NaiveDate::parse_from_str(&format!("2026-{text}"), "%Y-%m-%d").unwrap())
}

const TODAY: &str = "12-29";

/// A history written down: branches with the day of each step.
#[derive(Default)]
struct Made {
    lines: Vec<BranchLine>,
    days: Days,
}

impl Made {
    /// A branch that left `fork` (a branch and its step), the first one being main and the one shown.
    fn branch(&mut self, name: &str, fork: Option<(usize, u64)>) -> usize {
        let id = BranchId([self.lines.len() as u8 + 1; 16]);
        self.lines.push(BranchLine {
            id,
            name: name.into(),
            status: BranchStatus::Open,
            current: self.lines.is_empty(),
            fork: fork.map(|(b, seq)| (self.lines[b].id, seq)),
            head: 0,
            merges: Vec::new(),
        });
        self.days.insert(id, Vec::new());
        self.lines.len() - 1
    }

    fn steps(&mut self, branch: usize, days: &[&str]) {
        for d in days {
            self.step(branch, day(d));
        }
    }

    fn step(&mut self, branch: usize, day: Day) {
        self.lines[branch].head += 1;
        self.days.get_mut(&self.lines[branch].id).unwrap().push(day);
    }

    fn merge(&mut self, into: usize, source: usize, on: Day) {
        self.step(into, on);
        let merged = MergedIn { seq: self.lines[into].head, source: self.lines[source].id, source_head: self.lines[source].head };
        self.lines[into].merges.push(merged);
    }

    fn plan(&self) -> Plan {
        Plan::of(self.lines.clone(), &self.days, day(TODAY))
    }
}

fn open(days: &[&str]) -> Open {
    Open { days: days.iter().map(|d| day(d)).collect(), page: 50, ..Open::default() }
}

/// The rows with every step by itself, checked: each line whole, and no two in one column where a row meets the next.
fn rows(plan: &Plan, open: &Open) -> Vec<Row> {
    let rows = plan.rows(open, |_, hi, lo| (lo..=hi).rev().map(|s| (s, s, None)).collect());
    for side in whole_rows(&rows) {
        for lines in side {
            let columns: BTreeSet<usize> = lines.iter().map(|l| l.0).collect();
            assert_eq!(columns.len(), lines.len(), "{lines:?}");
        }
    }
    rows
}

/// The headings, as `12-28 3` with a `+` when it is open, and `2026-11 4`.
fn headings(rows: &[Row]) -> Vec<String> {
    let mark = |open: bool| if open { "+" } else { "" };
    let of = |r: &Row| match r.what {
        What::Day { day: Some(d), steps, open } => Some(format!("{} {steps}{}", d.format("%m-%d"), mark(open))),
        What::Day { day: None, steps, open } => Some(format!("none {steps}{}", mark(open))),
        What::Month { month: (y, m), steps, open } => Some(format!("{y}-{m} {steps}{}", mark(open))),
        _ => None,
    };
    rows.iter().filter_map(of).collect()
}

fn heading(rows: &[Row], on: &str) -> usize {
    rows.iter().position(|r| matches!(r.what, What::Day { day: d, .. } if d == day(on))).unwrap_or_else(|| panic!("{on}: {rows:#?}"))
}

#[test]
fn a_day_is_a_heading_with_its_steps_and_a_past_month_is_one() {
    let mut m = Made::default();
    let main = m.branch("main", None);
    m.steps(main, &["10-30", "11-02", "11-30", "11-30", "12-01", "12-28", "12-28", "12-29"]);
    let plan = m.plan();
    assert_eq!(plan.newest_day(), Some(day(TODAY)));
    let folded = rows(&plan, &open(&[TODAY]));
    assert_eq!(headings(&folded), ["12-29 1+", "12-28 2", "12-01 1", "2026-11 3", "2026-10 1"]);
    assert_eq!(folded.len(), 6, "a heading each, and today's step");
    assert_eq!(folded[1].what, What::Step { seq: 8 });
    // A month opened shows its days, folded.
    let mut november = open(&[]);
    november.months.insert((2026, 11));
    assert_eq!(headings(&rows(&plan, &november)), ["12-29 1", "12-28 2", "12-01 1", "2026-11 3+", "11-30 2", "11-02 1", "2026-10 1"]);
    // On the first of a month, the day before is in the month past.
    let first = Plan::of(m.lines.clone(), &m.days, day("12-01"));
    assert_eq!(headings(&rows(&first, &open(&[]))), ["12-01 4", "2026-11 3", "2026-10 1"], "no step is after today");
}

#[test]
fn a_wrong_clock_moves_no_step_out_of_its_order() {
    let mut m = Made::default();
    let main = m.branch("main", None);
    m.steps(main, &["12-20", "12-10", "12-21"]);
    m.step(main, None);
    let shown = rows(&m.plan(), &open(&["12-20", "12-21"]));
    assert_eq!(headings(&shown), ["12-21 2+", "12-20 2+"], "a step stands no earlier than the one before it");
    let seqs: Vec<u64> = shown.iter().filter_map(|r| if let What::Step { seq } = r.what { Some(seq) } else { None }).collect();
    assert_eq!(seqs, [4, 3, 2, 1]);
}

#[test]
fn a_branch_over_several_days_goes_on_through_a_folded_one() {
    let mut m = Made::default();
    let main = m.branch("main", None);
    m.steps(main, &["12-24", "12-26"]);
    let side = m.branch("Side", Some((main, 1)));
    m.steps(side, &["12-25", "12-25", "12-27"]);
    m.steps(main, &["12-28"]);
    let plan = m.plan();
    let column = plan.columns[side];
    let all = ["12-24", "12-25", "12-26", "12-27", "12-28"];
    let shown = rows(&plan, &open(&all));
    assert_eq!(headings(&shown), ["12-28 1+", "12-27 1+", "12-26 1+", "12-25 2+", "12-24 1+"], "its steps are under their own days");
    let folded = rows(&plan, &open(&["12-24"]));
    let through = Piece::Down { column, branch: side, upper: true, lower: true };
    let passed = heading(&folded, "12-26");
    assert!(folded[passed].pieces.contains(&through), "{:?}", folded[passed]);
    assert_eq!(folded[passed].dots, [(0, main)], "that day only main has a step");
    assert_eq!(folded[heading(&folded, "12-25")].dots, [(column, side)]);
    // The line ends at its newest step's day, and at the place it left.
    let newest = Piece::Down { column, branch: side, upper: false, lower: true };
    assert!(folded[heading(&folded, "12-27")].pieces.contains(&newest));
    let left = fork_of(&plan, &folded, "Side").expect("its day is open");
    assert!(folded[left].pieces.contains(&Piece::Leaves { column, branch: side, to: 0 }));
}

#[test]
fn a_branch_that_starts_or_comes_back_in_a_folded_day_shows_so_on_its_row() {
    let mut m = Made::default();
    let main = m.branch("main", None);
    m.steps(main, &["12-20"]);
    let side = m.branch("Side", Some((main, 1)));
    m.steps(side, &["12-21", "12-22"]);
    m.merge(main, side, day("12-23"));
    let within = m.branch("Within", Some((main, 2)));
    m.steps(within, &["12-24"]);
    m.merge(main, within, day("12-24"));
    let still = m.branch("Still", Some((main, 3)));
    m.steps(still, &["12-24"]);
    let plan = m.plan();
    let folded = rows(&plan, &open(&[]));
    assert_eq!(headings(&folded), ["12-24 2", "12-23 1", "12-20 1"], "what a merge brought is in the merge's day");
    let column = plan.columns[side];
    assert!(folded[1].pieces.contains(&Piece::Joins { column, branch: side, into: 0 }), "it came back here: {:?}", folded[1]);
    assert!(folded[2].pieces.contains(&Piece::Leaves { column, branch: side, to: 0 }), "it left here: {:?}", folded[2]);
    // One that left and came back in the day, and one that left and is not back.
    let own = |b: usize| folded[0].pieces.iter().find(|p| p.column() == plan.columns[b]).copied();
    assert!(own(within).is_some() && own(still).is_some_and(|p| matches!(p, Piece::Tip { .. })), "{:?}", folded[0]);
    // The day opened: the merge is one row, and no line has moved.
    let opened = rows(&plan, &open(&["12-23"]));
    let at = merge_of(&plan, &opened, "Side").expect("the merge");
    let under = heading(&opened, "12-23");
    assert_eq!((fork_of(&plan, &opened, "Within"), at), (Some(under + 1), under + 2), "Within left from the merge");
    assert!(opened[at].pieces.contains(&Piece::Joins { column, branch: side, into: 0 }));
    // Its own steps stand in the day of the merge.
    let mut inside = open(&["12-23"]);
    inside.merges.insert((plan.branches[main].id, 2));
    let inside = rows(&plan, &inside);
    let own: Vec<&Row> = inside.iter().filter(|r| r.branch == side && matches!(r.what, What::Step { .. })).collect();
    assert!(own.len() == 2 && own.iter().all(|r| r.day == day("12-23")), "{own:?}");
}

#[test]
fn two_branches_side_by_side_go_through_a_folded_day_in_their_own_columns() {
    let mut m = Made::default();
    let main = m.branch("main", None);
    m.steps(main, &["12-20"]);
    let (left, right) = (m.branch("Left", Some((main, 1))), m.branch("Right", Some((main, 1))));
    m.steps(left, &["12-21", "12-24"]);
    m.steps(right, &["12-22", "12-25"]);
    m.steps(main, &["12-23", "12-26"]);
    let plan = m.plan();
    assert_ne!(plan.columns[left], plan.columns[right]);
    let folded = rows(&plan, &open(&[]));
    let passed = &folded[heading(&folded, "12-23")];
    for b in [left, right] {
        assert!(passed.pieces.contains(&Piece::Down { column: plan.columns[b], branch: b, upper: true, lower: true }), "{passed:?}");
    }
    let opened = rows(&plan, &open(&["12-22", "12-24"]));
    let own = |b: usize| opened.iter().filter(|r| r.branch == b && r.column.is_some()).map(|r| r.column).collect::<BTreeSet<_>>();
    assert_eq!((own(left), own(right)), ([Some(plan.columns[left])].into(), [Some(plan.columns[right])].into()));
}

#[test]
fn the_line_starts_at_the_first_place_something_left() {
    let mut m = Made::default();
    let main = m.branch("main", None);
    m.steps(main, &["12-28"]);
    let (left, right) = (m.branch("Left", Some((main, 1))), m.branch("Right", Some((main, 1))));
    m.steps(left, &[TODAY]);
    m.steps(right, &[TODAY]);
    let plan = m.plan();
    let shown = rows(&plan, &open(&["12-28"]));
    let mut places = [fork_of(&plan, &shown, "Left").unwrap(), fork_of(&plan, &shown, "Right").unwrap()];
    places.sort_unstable();
    let on = |upper| Piece::Down { column: 0, branch: main, upper, lower: true };
    assert!(shown[places[0]].pieces.contains(&on(false)) && shown[places[1]].pieces.contains(&on(true)), "{shown:#?}");
}

#[test]
fn a_long_day_shows_a_page_and_the_rest_is_a_row() {
    let mut m = Made::default();
    let main = m.branch("main", None);
    m.steps(main, &["12-27"]);
    m.steps(main, &[TODAY; 120]);
    let plan = m.plan();
    let mut open = open(&[TODAY]);
    let shown = rows(&plan, &open);
    assert_eq!(shown.len(), 1 + 50 + 1 + 1, "today, a page of it, the rest, and the day before");
    assert_eq!(shown[51].what, What::Earlier { day: day(TODAY), steps: 70 });
    // A step further down is reached by opening as much of the day.
    assert!(plan.reveal(plan.branches[main].id, 12, &mut open));
    let shown = rows(&plan, &open);
    assert_eq!(shown[110].what, What::Step { seq: 12 });
    assert!(!plan.reveal(plan.branches[main].id, 12, &mut open), "it is there");
}

/// Any history: each line is whole whatever is open, the headings go down in time and count every step once, no column
/// moves, and a step pointed at is shown.
#[test]
fn any_history_keeps_its_lines_whole_whatever_is_folded() {
    let mut seed = 0x5EED_u64;
    let mut below = |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    for _ in 0..400 {
        let mut m = Made::default();
        m.branch("main", None);
        m.steps(0, &["10-20"]);
        let mut date = day("10-20").unwrap();
        for _ in 0..below(40) + 2 {
            let b = below(m.lines.len() as u64) as usize;
            match below(6) {
                0 if m.lines.len() < 9 => {
                    let at = below(m.lines[b].head + 1);
                    m.branch("b", Some((b, at)));
                }
                1 | 2 if m.lines.len() > 1 => {
                    // Into its parent, or from it.
                    let parent = m.lines[b].fork.and_then(|(p, _)| m.lines.iter().position(|x| x.id == p));
                    let Some(parent) = parent else { continue };
                    let (into, from) = if below(3) == 0 { (b, parent) } else { (parent, b) };
                    let had = m.lines[into].merges.iter().filter(|x| x.source == m.lines[from].id).map(|x| x.source_head).max().unwrap_or(0);
                    if m.lines[from].head > had {
                        m.merge(into, from, Some(date));
                    }
                }
                3 => date = date + chrono::Days::new(below(9)),
                _ => {
                    // Now and then a clock is wrong or not known.
                    let at = [Some(date), Some(date), Some(date), date.checked_sub_days(chrono::Days::new(20)), None][below(5) as usize];
                    m.step(b, at);
                }
            }
        }
        let shown = below(m.lines.len() as u64) as usize;
        m.lines.iter_mut().enumerate().for_each(|(i, b)| b.current = i == shown);
        let plan = m.plan();
        let columns = plan.columns.clone();
        let every = rows(&plan, &Open { page: 50, ..Open::default() });
        let mut open = Open { page: 1 + below(6), ..Open::default() };
        for r in &every {
            if let What::Month { month, .. } = r.what {
                open.months.insert(month);
            }
        }
        for r in rows(&plan, &open) {
            if let What::Day { day, .. } = r.what
                && below(2) == 0
            {
                open.days.insert(day);
            }
        }
        for b in &m.lines {
            open.merges.extend(b.merges.iter().filter(|_| below(2) == 0).map(|x| (b.id, x.seq)));
        }
        // Where the person is opens by itself.
        plan.reveal(m.lines[shown].id, m.lines[shown].head, &mut open);
        let some = rows(&plan, &open);
        let days: Vec<Day> = some.iter().filter_map(|r| if let What::Day { day, .. } = r.what { Some(day) } else { None }).collect();
        assert!(days.windows(2).all(|d| d[0] > d[1]), "{days:?}");
        let here = some.iter().filter(|r| r.here).count();
        assert!(here == 1 || (here == 0 && m.lines[shown].head == 0), "{some:#?}");
        let b = below(m.lines.len() as u64) as usize;
        if m.lines[b].head > 0 {
            let seq = 1 + below(m.lines[b].head);
            plan.reveal(m.lines[b].id, seq, &mut open);
            let found = rows(&plan, &open);
            let is = |r: &Row| r.branch == b && matches!(r.what, What::Step { seq: s } | What::Merge { seq: s, .. } if s == seq);
            assert_eq!(found.iter().filter(|r| is(r)).count(), 1, "step {seq} of {b}: {found:#?}");
        }
        assert_eq!(plan.columns, columns);
    }
}

/// Only the steps of the days that are open are asked for, however many days there are.
#[test]
fn the_steps_of_a_folded_day_are_not_asked_for() {
    let mut m = Made::default();
    let main = m.branch("main", None);
    let first = day("06-01").unwrap();
    for d in 0..200 {
        for _ in 0..3 {
            m.step(main, Some(first + chrono::Days::new(d)));
        }
    }
    let plan = m.plan();
    let mut asked = 0;
    let shown = plan.rows(&open(&["12-17"]), |_, hi, lo| {
        asked += hi + 1 - lo;
        vec![(hi, lo, None)]
    });
    assert_eq!(asked, 3);
    assert_eq!(headings(&shown).len(), 17 + 6, "December's days, and six months");
}

/// The time of the panel: each stretch of the test is on a day of its own, in a zone that says so.
#[derive(Clone, Default)]
struct Time(Arc<Mutex<Vec<(u64, i64)>>>);

fn real_ms() -> u64 {
    ecad_engine::now_ms().unwrap()
}

impl Time {
    /// All that is there was made on 20 October.
    fn from_october() -> Time {
        let time = Time::default();
        time.push(0, "10-20 09:00");
        time
    }

    fn push(&self, from: u64, at: &str) {
        let at = chrono::NaiveDateTime::parse_from_str(&format!("2026-{at}"), "%Y-%m-%d %H:%M").unwrap();
        self.0.lock().unwrap().push((from, at.and_utc().timestamp() - (real_ms() / 1000) as i64));
    }

    /// From here on it is `at` (`12-28 14:05`).
    fn is(&self, at: &str) {
        std::thread::sleep(std::time::Duration::from_millis(3));
        self.push(real_ms(), at);
        std::thread::sleep(std::time::Duration::from_millis(3));
    }

    fn clock(&self) -> Clock {
        let stretches = self.0.clone();
        let offset = move |ms: u64| {
            let s = stretches.lock().unwrap();
            s.iter().rev().find(|(from, _)| *from <= ms).or(s.first()).map(|s| s.1)
        };
        Clock { now_ms: Arc::new(real_ms), offset: Arc::new(offset) }
    }
}

/// The demo of 20 October with a wire on 3 and two on 12 November; Option B leaves on 22 December, has steps on the 23rd
/// and the 28th and is not merged; Panel door leaves on the 22nd and is merged on the 27th; and three wires today.
fn over_months(tag: &str, deltas: Option<Deltas>) -> (tempfile::TempDir, H, Time) {
    let (tmp, mut h) = demo(tag, deltas);
    let time = Time::from_october();
    let mut pen = Pen(0);
    time.is("11-03 10:00");
    pen.wires(&mut h, 1);
    time.is("11-12 11:15");
    pen.wires(&mut h, 2);
    time.is("12-22 08:30");
    pen.wires(&mut h, 2);
    ok(&mut h, r#"branch {"name":"Option B"}"#);
    to(&mut h, "main");
    ok(&mut h, r#"branch {"name":"Panel door"}"#);
    pen.wires(&mut h, 2);
    time.is("12-23 09:10");
    to(&mut h, "Option B");
    pen.wires(&mut h, 2);
    time.is("12-24 10:20");
    to(&mut h, "main");
    pen.wires(&mut h, 3);
    time.is("12-27 13:40");
    ok(&mut h, r#"merge {"from":"Panel door"}"#);
    time.is("12-28 15:00");
    to(&mut h, "Option B");
    pen.wires(&mut h, 1);
    to(&mut h, "main");
    pen.wires(&mut h, 1);
    time.is("12-29 14:05");
    pen.wires(&mut h, 3);
    // Room for every heading on one page.
    h.set_size(egui::vec2(1920.0, 1400.0));
    h.state_mut().panel.history.set_clock(time.clock());
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(6);
    (tmp, h, time)
}

fn shown(h: &H) -> Vec<Row> {
    let rows = h.state().panel.history.lines().1.to_vec();
    whole_rows(&rows);
    rows
}

#[test]
fn today_is_open_and_the_days_before_are_a_row_each() {
    let (_tmp, mut h, _time) = over_months("days", None);
    let rows = shown(&h);
    let said = headings(&rows);
    assert_eq!(said[..7], ["12-29 3+", "12-28 2", "12-27 1", "12-24 3", "12-23 2", "12-22 2", "2026-11 3"], "{said:?}");
    assert!(said.len() == 8 && said[7].starts_with("2026-10 "), "{said:?}");
    assert!(rows[1].here, "you are here is under today");
    for name in ["Today, 3 steps", "Yesterday, 2 steps", "27 December 2026, 1 step", "November 2026, 3 steps"] {
        h.get_by_label(name);
    }
    // A row under a heading says the time, and not the date.
    let columns = h.state().panel.history.lines().0.columns.clone();
    h.get_by_label("27 December 2026, 1 step").click();
    h.run_steps(4);
    let rows = shown(&h);
    let plan = h.state().panel.history.lines().0.clone();
    assert_eq!(merge_of(&plan, &rows, "Panel door"), Some(heading(&rows, "12-27") + 1));
    assert_eq!(plan.columns, columns, "no line moves sideways");
    // The keyboard folds it again.
    h.get_by_label("27 December 2026, 1 step").focus();
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(headings(&shown(&h)), said);
    // The month opens to its days, folded.
    h.get_by_label("November 2026, 3 steps").click();
    h.run_steps(4);
    assert_eq!(headings(&shown(&h))[6..9], ["2026-11 3+", "11-12 2", "11-03 1"]);
}

#[test]
fn a_time_under_its_day_has_no_date() {
    let clock = Clock { now_ms: Arc::new(|| 1_798_540_000_000), offset: Arc::new(|_| Some(3600)) };
    // 29 December 2026 at 09:20 UTC.
    let ms = 1_798_536_000_000;
    assert_eq!(clock.day(ms), day(TODAY).unwrap());
    assert_eq!(clock.under(Some(ms), day(TODAY)), "10:20");
    assert_eq!(clock.under(Some(ms), day("12-30")), "12-29 10:20", "one brought by a merge of another day keeps its date");
    assert_eq!(clock.day(ms - 10 * 3_600_000 - 1_300_000), day("12-28").unwrap(), "before midnight in the zone");
}

#[test]
fn a_step_pointed_at_opens_its_day_and_where_you_are_does_too() {
    let (_tmp, mut h, _time) = over_months("point", None);
    let main = h.state().panel.history.lines().0.branches[0].clone();
    // Go to the first wire, in November.
    let plan = h.state().panel.history.lines().0.clone();
    let first = (1..=main.head).find(|s| {
        let mut open = Open::default();
        plan.reveal(main.id, *s, &mut open);
        open.days.contains(&day("11-03"))
    });
    let first = first.expect("a step on 3 November");
    h.state_mut().open_history_at(first);
    h.run_steps(5);
    let said = headings(&shown(&h));
    assert!(said.contains(&"2026-11 3+".to_string()) && said.contains(&"11-03 1+".to_string()), "{said:?}");
    assert!(h.query_all_by_label_contains(&format!("Step {first}: ")).count() == 1, "its page is the one shown");
    // Folded by hand it stays folded, with the step still selected.
    h.get_by_label("3 November 2026, 1 step").click();
    h.run_steps(5);
    assert!(headings(&shown(&h)).contains(&"11-03 1".to_string()));

    // On another branch, the day of its newest step opens.
    to(&mut h, "Option B");
    h.run_steps(5);
    let rows = shown(&h);
    assert!(headings(&rows).contains(&"12-28 2+".to_string()));
    assert!(rows[heading(&rows, "12-28") + 1].here || rows.iter().any(|r| r.here && r.day == day("12-28")), "{rows:#?}");
    to(&mut h, "main");
    h.run_steps(5);

    // Today folded says where you are; a restore opens it, as Back to the start of this session makes.
    ecad_widgets::paging::set_page(&h.ctx, egui::Id::unique("ecad.history.changes"), 0);
    h.run_steps(2);
    h.get_by_label("Today, 3 steps").click();
    h.run_steps(4);
    let rows = shown(&h);
    assert!(rows[0].here && headings(&rows)[0] == "12-29 3", "{:?}", rows[0]);
    ok(&mut h, r#"restore {"opened":true}"#);
    h.run_steps(5);
    let rows = shown(&h);
    assert_eq!(headings(&rows)[0], "12-29 4+");
    assert!(rows[1].here);
}

/// Work is counted: the times are read once, the days are worked out once for a change and never for a frame, one step
/// more is one step read, and only a page of rows is drawn.
#[test]
fn a_history_of_many_days_is_worked_out_once_for_a_change() {
    let (_tmp, mut h) = demo("many", None);
    let time = Time::from_october();
    let mut pen = Pen(0);
    for d in 1..=28 {
        time.is(&format!("{}-{d:02} 10:00", if d < 9 { 11 } else { 12 }));
        pen.wires(&mut h, 3);
    }
    time.is("12-29 10:00");
    pen.wires(&mut h, 4);
    let counts = |h: &H| {
        let p = &h.state().panel.history;
        (p.lines_built, p.steps_read, p.times_read)
    };
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(6);
    let real = counts(&h);
    h.state_mut().panel.history.set_clock(time.clock());
    h.run_steps(6);
    let now = counts(&h);
    let before = (now.0 - real.0, now.1 - real.1, now.2 - real.2);
    let head = h.state().panel.history.lines().0.branches[0].head;
    assert!(head > 88 && before.2 == head, "each time once: {before:?} of {head}");
    assert_eq!(before.1, 4, "only today's steps are read");
    h.run_steps(20);
    assert_eq!(counts(&h), now, "nothing for a frame");
    pen.wires(&mut h, 1);
    h.run_steps(6);
    assert_eq!(counts(&h), (now.0 + 1, now.1 + 1, now.2 + 1), "one step more");
    let rows = shown(&h);
    assert_eq!(rows.len(), 1 + 5 + 20 + 2, "today and its steps, December's days, and two months: {:?}", headings(&rows));
    assert!(h.query_all_by_label_contains(" 2026, ").count() < 24, "only a page is drawn");
}

/// The pictures of the days, at the two sizes of window.
#[test]
fn pictures_of_the_days() {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let deltas: Deltas = Arc::default();
    let (_tmp, mut h, _time) = over_months("pictures", Some(deltas.clone()));
    h.state_mut().panel.history.folded.insert("branches");
    let take = |h: &mut H, name: &str| {
        for (w, height) in [(1920.0, 1080.0), (1366.0, 768.0)] {
            h.set_size(egui::vec2(w, height));
            h.run_steps(6);
            if shot(h, &deltas, &dir.join(format!("{name}-{w}x{height}.png"))).is_none() {
                eprintln!("no wgpu adapter: {name} skipped");
            }
        }
        h.set_size(egui::vec2(1920.0, 1080.0));
        h.run_steps(6);
    };
    h.set_size(egui::vec2(1920.0, 1080.0));
    h.run_steps(6);
    take(&mut h, "days-folded");
    let plan = h.state().panel.history.lines().0.clone();
    assert!(index(&plan, "Option B") > 0);
    for at in ["Today, 3 steps", "27 December 2026, 1 step"] {
        h.get_by_label(at).click();
        h.run_steps(4);
    }
    take(&mut h, "day-opened");
    for at in ["27 December 2026, 1 step", "November 2026, 3 steps"] {
        h.get_by_label(at).click();
        h.run_steps(4);
    }
    take(&mut h, "month-opened");
}
