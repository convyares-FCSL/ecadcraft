//! The lines of History on the demo project: where a branch left, where it came back, a merged branch as one row until it
//! is opened, and the words of a step (`docs/user/history.md`, "The branches as lines"). Pictures are written when
//! `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; they are never committed.

use std::collections::BTreeSet;
use std::sync::Arc;

use ecad_app::history::lines::{Piece, Plan, Row, What};
use ecad_app::shell::state::LeftTab;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, doc, harness_with, ok, shot};
use crate::checks::ui::demo_file;

pub(super) type H = Harness<'static, ecad_app::shell::app::App>;

pub(super) fn demo(tag: &str, deltas: Option<Deltas>) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-history-lines-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(deltas);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(&mut h).page_order().to_vec();
    h.state_mut().show_page(order[0]).unwrap();
    h.run_steps(3);
    (tmp, h)
}

/// Draws wires, each a step, at a height of its own.
pub(super) struct Pen(pub(super) i32);

impl Pen {
    pub(super) fn wires(&mut self, h: &mut H, n: usize) {
        for _ in 0..n {
            self.0 += 1;
            let y = 140 + self.0;
            ok(h, &format!(r#"wire {{"points":[[0,{y}],[30,{y}]]}}"#));
        }
    }
}

pub(super) fn to(h: &mut H, branch: &str) {
    ok(h, &format!(r#"switchbranch {{"branch":"{branch}"}}"#));
}

/// Side leaves main and is merged; Inner leaves Side before that and is merged into it; Left and Right leave main at one
/// place and are not merged.
fn branched(h: &mut H) {
    let mut pen = Pen(0);
    pen.wires(h, 1);
    ok(h, r#"branch {"name":"Side"}"#);
    pen.wires(h, 2);
    ok(h, r#"branch {"name":"Inner"}"#);
    pen.wires(h, 1);
    ok(h, r#"merge {"from":"Inner"}"#);
    to(h, "main");
    pen.wires(h, 1);
    ok(h, r#"merge {"from":"Side"}"#);
    pen.wires(h, 1);
    ok(h, r#"branch {"name":"Left"}"#);
    pen.wires(h, 2);
    to(h, "main");
    ok(h, r#"branch {"name":"Right"}"#);
    pen.wires(h, 2);
    to(h, "main");
    pen.wires(h, 1);
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(6);
}

fn lines(h: &H) -> (Plan, Vec<Row>) {
    let (plan, rows) = h.state().panel.history.lines();
    (plan.clone(), rows.to_vec())
}

pub(super) fn index(plan: &Plan, name: &str) -> usize {
    plan.branches.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("{name}"))
}

/// The merge of `name`, as a row.
pub(super) fn merge_of(plan: &Plan, rows: &[Row], name: &str) -> Option<usize> {
    let b = index(plan, name);
    rows.iter().position(|r| matches!(r.what, What::Merge { source, .. } if source == b))
}

pub(super) fn fork_of(plan: &Plan, rows: &[Row], name: &str) -> Option<usize> {
    let b = index(plan, name);
    rows.iter().position(|r| r.what == What::Fork { child: b })
}

/// Every line is whole: what goes out of the foot of a row comes in at the top of the next one, in the same column and
/// for the same branch, and none runs off the end.
pub(super) fn whole_rows(rows: &[Row]) -> [Vec<BTreeSet<(usize, usize)>>; 2] {
    let foot = |r: &Row| -> BTreeSet<(usize, usize)> {
        let of = |p: &Piece| match *p {
            Piece::Down { column, branch, lower: true, .. } | Piece::Joins { column, branch, .. } => Some((column, branch)),
            _ => None,
        };
        r.pieces.iter().filter_map(of).collect()
    };
    let top = |r: &Row| -> BTreeSet<(usize, usize)> {
        let of = |p: &Piece| match *p {
            Piece::Down { column, branch, upper: true, .. } | Piece::Leaves { column, branch, .. } => Some((column, branch)),
            _ => None,
        };
        r.pieces.iter().filter_map(of).collect()
    };
    for (i, pair) in rows.windows(2).enumerate() {
        assert_eq!(foot(&pair[0]), top(&pair[1]), "between rows {i} and {}: {rows:#?}", i + 1);
    }
    assert!(rows.first().is_none_or(|r| top(r).is_empty()) && rows.last().is_none_or(|r| foot(r).is_empty()), "{rows:#?}");
    [rows.iter().map(top).collect(), rows.iter().map(foot).collect()]
}

/// [`whole_rows`] of the panel, and two branches never share a column in one row.
fn whole(h: &H) {
    let rows = h.state().panel.history.lines().1;
    let [top, foot] = whole_rows(rows);
    for (r, (top, foot)) in rows.iter().zip(top.into_iter().zip(foot)) {
        let mut columns: std::collections::BTreeMap<usize, BTreeSet<usize>> = std::collections::BTreeMap::new();
        for (c, b) in foot.into_iter().chain(top) {
            columns.entry(c).or_default().insert(b);
        }
        assert!(columns.values().all(|b| b.len() == 1), "{r:?}");
    }
}

#[test]
fn a_merged_branch_is_one_row_until_it_is_opened() {
    let (_tmp, mut h) = demo("merged", None);
    branched(&mut h);
    let (plan, rows) = lines(&h);
    let side = index(&plan, "Side");
    whole(&h);
    let at = merge_of(&plan, &rows, "Side").expect("the merge of Side");
    // Two wires and the merge of Inner.
    assert!(matches!(rows[at].what, What::Merge { steps: 3, open: false, .. }), "{:?}", rows[at]);
    assert!(rows.iter().all(|r| r.branch != side), "its steps are folded away: {rows:#?}");
    assert!(fork_of(&plan, &rows, "Side").is_some(), "the place it left is there");
    assert!(merge_of(&plan, &rows, "Inner").is_none() && fork_of(&plan, &rows, "Inner").is_none(), "what is inside it is folded with it");
    assert!(rows[at].pieces.contains(&Piece::Joins { column: plan.columns[side], branch: side, into: 0 }), "its line comes in at the merge");

    // A click opens it: its steps stand under the merge, in a column of their own.
    let name = "Side merged";
    let main = index(&plan, "main");
    let What::Merge { seq, .. } = rows[at].what else { panic!("{:?}", rows[at]) };
    let sel = ecad_app::history::panel::Sel { branch: plan.branches[main].id, seq, kind: ecad_file::history::NodeKind::Fork, name: None };
    // Selected, its page is the one shown.
    h.state_mut().panel.history.selected = Some(sel.clone());
    h.run_steps(3);
    h.get_by_label_contains(name).click();
    h.run_steps(4);
    let (opened, rows) = lines(&h);
    whole(&h);
    assert_eq!(opened.columns, plan.columns, "no line moves sideways");
    let own: Vec<usize> = (0..rows.len()).filter(|i| rows[*i].branch == side).collect();
    assert_eq!(own.first(), Some(&(at + 1)), "right under the merge");
    assert!(own.iter().all(|i| rows[*i].column == Some(plan.columns[side])) && plan.columns[side] != 0);
    let inner = merge_of(&plan, &rows, "Inner").expect("Inner is one row inside it");
    assert!(matches!(rows[inner].what, What::Merge { steps: 1, open: false, .. }));
    assert_eq!(h.state().panel.history.selected, Some(sel), "the merge is still selected");

    // The keyboard closes it again.
    h.get_by_label_contains(name).focus();
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    let (_, rows) = lines(&h);
    assert!(rows.iter().all(|r| r.branch != side), "folded: {rows:#?}");
    whole(&h);
}

#[test]
fn two_branches_side_by_side_have_a_column_each_and_the_one_shown_is_marked() {
    let (_tmp, mut h) = demo("side", None);
    branched(&mut h);
    let (plan, rows) = lines(&h);
    let (left, right) = (index(&plan, "Left"), index(&plan, "Right"));
    assert!(plan.columns[left] != plan.columns[right] && plan.columns[left] != 0 && plan.columns[right] != 0, "{:?}", plan.columns);
    for b in [left, right] {
        let own: Vec<usize> = (0..rows.len()).filter(|i| rows[*i].branch == b).collect();
        assert_eq!(own.len(), 2, "its own steps: {rows:#?}");
        let place = rows.iter().position(|r| r.what == What::Fork { child: b }).expect("where it left");
        assert!(own.iter().all(|i| *i < place));
        assert!(rows[place].pieces.contains(&Piece::Leaves { column: plan.columns[b], branch: b, to: 0 }), "it left main: {:?}", rows[place]);
    }
    let here = |rows: &[Row]| rows.iter().filter(|r| r.here).map(|r| r.branch).collect::<Vec<_>>();
    assert_eq!(here(&rows), [index(&plan, "main")]);
    assert!(matches!(rows[0].what, What::Day { open: true, .. }) && rows[1].here, "main's newest step is the first row under today");
    to(&mut h, "Right");
    h.run_steps(4);
    let (plan, rows) = lines(&h);
    whole(&h);
    assert_eq!(here(&rows), [index(&plan, "Right")]);
    assert!(rows[1].here, "the branch shown comes first");
}

#[test]
fn a_branch_brought_up_to_date_and_merged_twice_keeps_its_line_whole() {
    let (_tmp, mut h) = demo("twice", None);
    let mut pen = Pen(0);
    ok(&mut h, r#"branch {"name":"Side"}"#);
    pen.wires(&mut h, 1);
    ok(&mut h, r#"merge {"from":"Side","close":false}"#);
    pen.wires(&mut h, 2);
    to(&mut h, "Side");
    ok(&mut h, r#"merge {"from":"main"}"#);
    pen.wires(&mut h, 2);
    ok(&mut h, r#"merge {"from":"Side","close":false}"#);
    to(&mut h, "Side");
    pen.wires(&mut h, 1);
    // A branch with no step of its own yet.
    ok(&mut h, r#"branch {"name":"Empty"}"#);
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(6);
    let (plan, rows) = lines(&h);
    whole(&h);
    let empty = fork_of(&plan, &rows, "Empty").expect("the place Empty left");
    assert!(rows[empty].here, "the branch shown has no step: it is marked where it left");
    let merges: Vec<_> = plan.branches.iter().flat_map(|b| b.merges.iter().map(|m| (b.id, m.seq))).collect();
    assert_eq!(merges.len(), 3);
    h.state_mut().panel.history.open.merges.extend(merges);
    h.state_mut().panel.history.regroup();
    h.run_steps(3);
    let (plan, rows) = lines(&h);
    whole(&h);
    let side = index(&plan, "Side");
    let own = rows.iter().filter(|r| r.branch == side && matches!(r.what, What::Step { .. })).count() as u64;
    assert_eq!(own, plan.branches[side].head, "every step of Side has a row");
}

/// The steps read and the lines worked out are counted: once for a change, none for a frame, and one step more is one
/// step read.
#[test]
fn a_long_history_is_worked_out_once_and_only_a_page_is_drawn() {
    let (_tmp, mut h) = demo("long", None);
    Pen(0).wires(&mut h, 300);
    ok(&mut h, r#"branch {"name":"Side"}"#);
    Pen(301).wires(&mut h, 3);
    ok(&mut h, r#"merge {"from":"Side"}"#);
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(6);
    let counts = |h: &H| (h.state().panel.history.lines_built, h.state().panel.history.steps_read);
    let before = counts(&h);
    assert!(before.1 <= ecad_file::history::STEPS_PAGE, "a page of steps is read, not 300: {before:?}");
    assert!(h.query_all_by_label_contains("Step ").count() < 30, "only a page is drawn");
    h.run_steps(20);
    assert_eq!(counts(&h), before, "nothing for a frame");
    Pen(310).wires(&mut h, 1);
    h.run_steps(6);
    assert_eq!(counts(&h), (before.0 + 1, before.1 + 1), "one step more is one step read");
}

#[test]
fn a_step_says_what_was_done_and_to_what() {
    let (_tmp, mut h) = demo("words", None);
    let label = |h: &mut H| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.ledger.log().last().map(|t| t.label.to_string()).unwrap_or_default()).unwrap()
    };
    let d = doc(&mut h);
    let page = ecad_model::document::book::page_number(&d, d.page_order()[0]);
    Pen(0).wires(&mut h, 1);
    assert_eq!(label(&mut h), format!("Wire on page {page}"));
    ok(&mut h, r#"revision {"description":"For approval"}"#);
    let first = label(&mut h);
    assert!(first.starts_with("Rev ") && first.ends_with(": For approval"), "{first}");
    ok(&mut h, r#"revision {"checked":"JS"}"#);
    assert!(label(&mut h).ends_with(", checked: JS"), "{}", label(&mut h));
    ok(&mut h, "issuerevision {}");
    assert_eq!(label(&mut h), format!("Issue {first}"));
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(6);
    assert!(h.query_all_by_label_contains("For approval").count() > 0, "the words are on the row");
    assert_eq!(h.query_all_by_label_contains(": Revision").count(), 0, "no step says Revision alone");
}

/// The pictures of the lines, at the two sizes of window: a merged branch folded, the same one opened, and two branches
/// side by side.
#[test]
fn pictures_of_the_lines() {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let deltas: Deltas = Arc::default();
    let (_tmp, mut h) = demo("pictures", Some(deltas.clone()));
    let mut pen = Pen(0);
    pen.wires(&mut h, 1);
    ok(&mut h, r#"branch {"name":"Option B"}"#);
    pen.wires(&mut h, 3);
    to(&mut h, "main");
    pen.wires(&mut h, 1);
    ok(&mut h, r#"merge {"from":"Option B"}"#);
    ok(&mut h, r#"revision {"description":"For approval"}"#);
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(6);
    let take = |h: &mut H, name: &str| {
        for (w, height) in [(1920.0, 1080.0), (1366.0, 768.0)] {
            h.set_size(egui::vec2(w, height));
            h.run_steps(6);
            if shot(h, &deltas, &dir.join(format!("{name}-{w}x{height}.png"))).is_none() {
                eprintln!("no wgpu adapter: {name} skipped");
            }
        }
    };
    take(&mut h, "merged-closed");
    h.get_by_label_contains("Option B merged").click();
    h.run_steps(4);
    take(&mut h, "merged-opened");
    for name in ["Left", "Right"] {
        to(&mut h, "main");
        ok(&mut h, &format!(r#"branch {{"name":"{name}"}}"#));
        pen.wires(&mut h, 2);
    }
    h.state_mut().panel.history.selected = None;
    h.run_steps(4);
    // Branches folded, so the lower window has room for both.
    h.state_mut().panel.history.folded.insert("branches");
    take(&mut h, "side-by-side");
}
