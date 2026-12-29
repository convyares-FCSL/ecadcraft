//! The rows of the History panel's **Changes** and the lines beside them: which step is on which row, the column of
//! each branch, where a branch left and where it came back.
//!
//! - A branch's steps stand together. Those of a merged branch are under the row that merged them, those of a branch
//!   that is not merged are over the place it left. The order comes from what the steps follow, never from the clock.
//! - A branch keeps one column from its first row to its last, whether merged branches are open or closed. Main has the
//!   first one.
//! - The order and the columns are worked out from the places where branches leave and come back ([`Plan`]); the rows
//!   from the steps read so far ([`Plan::rows`]). Both are made once for a change of the history, never for a frame.
//! - A line is drawn only for what is stored. Past [`MAX_COLUMNS`] a branch has its rows and no line.
//!
//! This module reads no project and draws nothing.

use std::collections::{BTreeMap, BTreeSet};

use ecad_engine::history::lines::BranchLine;
use ecad_file::schema::BranchId;

/// The most columns drawn.
pub const MAX_COLUMNS: usize = 6;

/// A merge as it is named: the branch merged into and its step.
pub type MergeKey = (BranchId, u64);

/// What a row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// A step.
    Step { seq: u64 },
    /// An agent's steps in a row, folded to one (`open`: they follow it).
    Session { first: u64, last: u64, open: bool },
    /// A step that merged another branch in: how many steps came with it, and whether they are shown under it.
    Merge { seq: u64, source: usize, steps: u64, open: bool },
    /// The place `child` left.
    Fork { child: usize },
}

/// A piece of a line in a row, in the colour of `branch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    /// Straight down its column: the upper half of the row, the lower half, or both.
    Down { column: usize, branch: usize, upper: bool, lower: bool },
    /// From the row's dot to `column` at the foot of the row: a branch that came in here.
    Joins { column: usize, branch: usize },
    /// From `column` at the top of the row to column `to` at its middle: a branch that left here.
    Leaves { column: usize, branch: usize, to: usize },
    /// From the row's dot to a dot of its own in `column`: a branch that left here and has no step yet.
    Tip { column: usize, branch: usize },
}

/// A row of Changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The branch it belongs to, as a place in [`Plan::branches`].
    pub branch: usize,
    pub what: What,
    /// The column of its dot; `None` past the last one drawn.
    pub column: Option<usize>,
    pub pieces: Vec<Piece>,
    /// Whether it is where the person is: the newest row of the branch shown.
    pub here: bool,
}

/// A run of one branch's steps with nothing leaving or coming back inside it. `hi < lo` when it has no steps.
#[derive(Debug, Clone, Default)]
struct Run {
    branch: usize,
    hi: u64,
    lo: u64,
    /// Branches that left after step `hi`.
    leaves: Vec<usize>,
    /// The runs that must stand above this one, and the ones that must stand below it.
    above: Vec<usize>,
    below: Vec<usize>,
    /// The merge its steps came in with, and the merge that is its lowest step, as places in [`Plan::merges`].
    came_with: Option<usize>,
    merge: Option<usize>,
}

#[derive(Debug, Clone)]
struct Merge {
    key: MergeKey,
    into: usize,
    source: usize,
    /// The run whose lowest step is the merge, and the one whose highest step was merged.
    run: usize,
    from: usize,
    /// Its steps fold under it: false when a branch was brought up to date from the one it left.
    folds: bool,
    steps: u64,
    /// The column of a line of its own, when another run of the source stands between the two.
    own_column: Option<usize>,
}

/// The order of the runs, and the columns.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub branches: Vec<BranchLine>,
    /// Each branch's column.
    pub columns: Vec<usize>,
    runs: Vec<Run>,
    order: Vec<usize>,
    merges: Vec<Merge>,
}

/// What [`Plan::rows`] made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rows {
    pub rows: Vec<Row>,
    /// There are older steps than the ones asked for.
    pub more: bool,
}

/// Columns taken so far, each with the stretches of the order it is busy over.
#[derive(Default)]
struct Columns(Vec<Vec<(usize, usize)>>);

impl Columns {
    fn take(&mut self, top: usize, bottom: usize) -> usize {
        let free = |busy: &Vec<(usize, usize)>| busy.iter().all(|(t, b)| bottom < *t || top > *b);
        // The first column is main's.
        let at = (1..self.0.len()).find(|c| self.0.get(*c).is_some_and(free)).unwrap_or(self.0.len().max(1));
        self.0.resize_with(self.0.len().max(at + 1), Vec::new);
        if let Some(busy) = self.0.get_mut(at) {
            busy.push((top, bottom));
        }
        at
    }
}

impl Plan {
    /// The order and the columns of `branches`: O(branches + merges) runs, whatever the number of steps.
    pub fn of(branches: Vec<BranchLine>) -> Plan {
        let index: BTreeMap<BranchId, usize> = branches.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
        let head = |i: usize| branches.get(i).map_or(0, |b| b.head);
        let forks: Vec<Option<(usize, u64)>> =
            branches.iter().map(|b| b.fork.and_then(|(p, at)| index.get(&p).map(|i| (*i, at.min(head(*i)))))).collect();
        // Where each branch's steps are cut: under its head, under every place something left or was merged from, and
        // under each merge, so what came in can stand right below it.
        let mut cuts: Vec<BTreeSet<u64>> = branches.iter().map(|b| BTreeSet::from([b.head])).collect();
        let mut cut = |b: usize, at: u64| {
            if let Some(c) = cuts.get_mut(b) {
                c.insert(at);
            }
        };
        for (parent, at) in forks.iter().flatten() {
            cut(*parent, *at);
        }
        for (i, b) in branches.iter().enumerate() {
            for m in b.merges.iter().filter(|m| m.seq >= 1 && m.seq <= b.head) {
                if let Some(s) = index.get(&m.source).filter(|s| **s != i) {
                    cut(i, m.seq - 1);
                    cut(*s, m.source_head.min(head(*s)));
                }
            }
        }
        let mut runs: Vec<Run> = Vec::new();
        let mut at: BTreeMap<(usize, u64), usize> = BTreeMap::new();
        let mut lowest: BTreeMap<(usize, u64), usize> = BTreeMap::new();
        let mut last: Vec<usize> = Vec::new();
        for (branch, cuts) in cuts.iter().enumerate() {
            let tops: Vec<u64> = cuts.iter().rev().copied().collect();
            for (k, hi) in tops.iter().enumerate() {
                let lo = tops.get(k + 1).map_or(1, |below| below + 1);
                at.insert((branch, *hi), runs.len());
                if *hi >= lo {
                    lowest.insert((branch, lo), runs.len());
                }
                runs.push(Run { branch, hi: *hi, lo, ..Run::default() });
            }
            last.push(runs.len() - 1);
        }
        let mut plan = Plan { runs, ..Plan::default() };
        // Within a branch, then a branch over the place it left, then a merge over what it brought.
        for i in 1..plan.runs.len() {
            if plan.runs[i - 1].branch == plan.runs[i].branch {
                plan.over(i - 1, i);
            }
        }
        for (child, fork) in forks.iter().enumerate() {
            let Some(place) = fork.and_then(|f| at.get(&f).copied()) else { continue };
            plan.over(last[child], place);
            plan.runs[place].leaves.push(child);
        }
        let ancestor = |of: usize, x: usize| {
            let mut at = of;
            for _ in 0..branches.len() {
                match forks.get(at).copied().flatten() {
                    Some((p, _)) if p == x => return true,
                    Some((p, _)) => at = p,
                    None => return false,
                }
            }
            false
        };
        for (into, b) in branches.iter().enumerate() {
            for m in b.merges.iter().filter(|m| m.seq >= 1 && m.seq <= b.head) {
                let Some(source) = index.get(&m.source).copied().filter(|s| *s != into) else { continue };
                let Some(from) = at.get(&(source, m.source_head.min(head(source)))).copied() else { continue };
                let Some(run) = lowest.get(&(into, m.seq)).copied() else { continue };
                plan.over(run, from);
                plan.runs[run].merge = Some(plan.merges.len());
                let folds = !ancestor(into, source);
                plan.merges.push(Merge { key: (b.id, m.seq), into, source, run, from, folds, steps: 0, own_column: None });
            }
        }
        plan.branches = branches;
        plan.brought();
        plan.sort();
        plan.place(&forks, &at);
        plan
    }

    fn over(&mut self, above: usize, below: usize) {
        self.runs[above].below.push(below);
        self.runs[below].above.push(above);
    }

    /// Which merge each run came in with: the first one that reached it.
    fn brought(&mut self) {
        let mut by: Vec<usize> = (0..self.merges.len()).filter(|m| self.merges[*m].folds).collect();
        by.sort_by_key(|m| self.runs[self.merges[*m].from].hi);
        for m in by {
            let (source, head) = (self.merges[m].source, self.runs[self.merges[m].from].hi);
            let mut steps = 0;
            // A branch's runs are stored together, the newest first.
            let mut i = self.merges[m].from;
            while let Some(r) = self.runs.get_mut(i).filter(|r| r.branch == source && r.hi <= head && r.came_with.is_none()) {
                r.came_with = Some(m);
                steps += (r.hi + 1).saturating_sub(r.lo);
                i += 1;
            }
            self.merges[m].steps = steps;
        }
    }

    /// The order of the runs: from the tip of the branch shown, each run after all those above it, and what a merge
    /// brought right below the merge.
    fn sort(&mut self) {
        let mut wait: Vec<usize> = self.runs.iter().map(|r| r.above.len()).collect();
        let mut done = vec![false; self.runs.len()];
        let current = self.branches.iter().position(|b| b.current).unwrap_or(0);
        let mut blocked: Vec<usize> = self.runs.iter().position(|r| r.branch == current).into_iter().collect();
        let mut ready: Vec<usize> = Vec::new();
        while self.order.len() < self.runs.len() {
            let next = ready.pop().or_else(|| {
                // What stands above the last run that had to wait.
                while blocked.last().is_some_and(|b| done[*b]) {
                    blocked.pop();
                }
                let mut at = blocked.last().copied().or_else(|| done.iter().position(|d| !d))?;
                for _ in 0..self.runs.len() {
                    match self.runs[at].above.iter().rev().find(|a| !done[**a]) {
                        Some(a) => at = *a,
                        None => return Some(at),
                    }
                }
                // Runs that wait for each other: a history no command makes.
                None
            });
            let Some(run) = next.filter(|r| !done[*r]) else { break };
            done[run] = true;
            self.order.push(run);
            // The last one pushed is the next one taken: what was merged goes before the branch's own older steps.
            for below in self.runs[run].below.clone() {
                wait[below] = wait[below].saturating_sub(1);
                if wait[below] == 0 { ready.push(below) } else { blocked.push(below) }
            }
        }
    }

    /// The columns, over the whole order, so opening or closing a merged branch moves no line sideways.
    fn place(&mut self, forks: &[Option<(usize, u64)>], at: &BTreeMap<(usize, u64), usize>) {
        let mut position = vec![0; self.runs.len()];
        for (i, r) in self.order.iter().enumerate() {
            position[*r] = i;
        }
        let end = self.order.len();
        let mut spans: Vec<(usize, usize, usize)> = Vec::new();
        for (b, fork) in forks.iter().enumerate() {
            let Some(place) = fork.and_then(|f| at.get(&f)) else { continue };
            let own = self.runs.iter().enumerate().filter(|(_, r)| r.branch == b).map(|(i, _)| position[i]).min().unwrap_or(end);
            let top = self.merges.iter().filter(|m| m.source == b).map(|m| position[m.run]).min().map_or(own, |m| m.min(own));
            spans.push((b, top, position[*place]));
        }
        // The branch that left lowest first: the nearest to main.
        spans.sort_by_key(|(b, top, bottom)| (std::cmp::Reverse(*bottom), std::cmp::Reverse(*top), *b));
        let mut columns = Columns(vec![Vec::new()]);
        self.columns = vec![0; self.branches.len()];
        for (b, top, bottom) in spans {
            self.columns[b] = columns.take(top, bottom);
        }
        // A merge whose source has other steps between the two has a line of its own.
        for m in 0..self.merges.len() {
            let (from, to) = (position[self.merges[m].run], position[self.merges[m].from]);
            let source = self.merges[m].source;
            let between = self
                .order
                .get(from + 1..to)
                .is_some_and(|o| o.iter().any(|r| self.runs[*r].branch == source && self.runs[*r].hi >= self.runs[*r].lo));
            if between {
                self.merges[m].own_column = Some(columns.take(from, to));
            }
        }
    }

    /// Whether the steps merge `m` brought are shown: it was opened, or they are the branch the person is on.
    fn is_open(&self, m: &Merge, open: &BTreeSet<MergeKey>) -> bool {
        open.contains(&m.key) || self.branches.get(m.source).is_some_and(|b| b.current)
    }

    /// The rows, newest first, with `open` merges opened and at most `limit` steps shown. `sessions(branch, hi, lo)` is
    /// how the steps `hi..=lo` of a branch fold: each part as its newest step, its oldest, and `Some(open)` for an
    /// agent's session. O(rows x columns).
    pub fn rows(&self, open: &BTreeSet<MergeKey>, limit: u64, mut sessions: impl FnMut(usize, u64, u64) -> Vec<(u64, u64, Option<bool>)>) -> Rows {
        let mut out = Rows::default();
        let mut hidden = vec![false; self.runs.len()];
        let mut starts: BTreeMap<usize, usize> = BTreeMap::new();
        let mut left = limit;
        for &i in &self.order {
            let run = &self.runs[i];
            hidden[i] = run.came_with.map(|m| &self.merges[m]).is_some_and(|m| !self.is_open(m, open) || hidden[m.run]);
            starts.insert(i, out.rows.len());
            for &child in &run.leaves {
                // Its own steps are all folded away with this place: so is the place it left.
                let folded = hidden[i] && self.folded_whole(child, &hidden);
                if !folded {
                    out.rows.push(Row { branch: run.branch, what: What::Fork { child }, column: None, pieces: Vec::new(), here: false });
                }
            }
            if hidden[i] || run.hi < run.lo {
                continue;
            }
            let lo = run.lo.max((run.hi + 1).saturating_sub(left));
            if lo > run.hi {
                out.more = true;
                break;
            }
            left -= run.hi + 1 - lo;
            starts.insert(i, out.rows.len());
            let merge = run.merge.filter(|_| lo == run.lo);
            let plain = lo + u64::from(merge.is_some());
            if plain <= run.hi {
                for (hi, lo, session) in sessions(run.branch, run.hi, plain) {
                    let row = |what| Row { branch: run.branch, what, column: None, pieces: Vec::new(), here: false };
                    if let Some(open) = session {
                        out.rows.push(row(What::Session { first: lo, last: hi, open }));
                    }
                    if session != Some(false) {
                        out.rows.extend((lo..=hi).rev().map(|seq| row(What::Step { seq })));
                    }
                }
            }
            if let Some(m) = merge.map(|m| &self.merges[m]) {
                let what = if m.folds {
                    What::Merge { seq: m.key.1, source: m.source, steps: m.steps, open: self.is_open(m, open) }
                } else {
                    What::Step { seq: m.key.1 }
                };
                out.rows.push(Row { branch: run.branch, what, column: None, pieces: Vec::new(), here: false });
            }
            if lo > run.lo {
                out.more = true;
                break;
            }
        }
        self.draw(&mut out, &starts);
        out
    }

    /// Whether every step of `branch` came in with merges whose rows are folded away.
    fn folded_whole(&self, branch: usize, hidden: &[bool]) -> bool {
        let mut any = false;
        for (i, r) in self.runs.iter().enumerate().filter(|(_, r)| r.branch == branch && r.hi >= r.lo) {
            any = true;
            let away = hidden[i] && r.came_with.is_some_and(|m| hidden[self.merges[m].run]);
            if !away {
                return false;
            }
        }
        any
    }

    /// Put the dots, the lines and the mark of where the person is on `out`'s rows. `starts` is the row each run starts
    /// at, whether its steps are shown or folded away.
    fn draw(&self, out: &mut Rows, starts: &BTreeMap<usize, usize>) {
        let n = out.rows.len();
        let mut top: Vec<Option<usize>> = vec![None; self.branches.len()];
        let mut lowest = top.clone();
        let mut fork = top.clone();
        let mut steps: BTreeMap<(usize, u64), usize> = BTreeMap::new();
        for (i, row) in out.rows.iter_mut().enumerate() {
            row.column = self.columns.get(row.branch).copied().filter(|c| *c < MAX_COLUMNS);
            top[row.branch].get_or_insert(i);
            lowest[row.branch] = Some(i);
            match row.what {
                What::Fork { child } => fork[child] = Some(i),
                What::Step { seq } | What::Merge { seq, .. } => {
                    steps.insert((row.branch, seq), i);
                }
                What::Session { .. } => {}
            }
        }
        // Where the person is: the branch's newest row, or the place it left while it has no step.
        if let Some(b) = self.branches.iter().position(|b| b.current)
            && let Some(row) = top[b].or(fork[b]).and_then(|i| out.rows.get_mut(i))
        {
            row.here = true;
        }
        let mut add = |row: usize, column: usize, piece: Piece| {
            if let Some(r) = out.rows.get_mut(row).filter(|_| column < MAX_COLUMNS) {
                r.pieces.push(piece);
            }
        };
        // The merges. The source's own line comes up to the merge, or a line beside it does.
        let mut joined: Vec<Option<usize>> = vec![None; self.branches.len()];
        for m in &self.merges {
            let Some(row) = steps.get(&(m.into, m.key.1)).copied() else { continue };
            let branch = m.source;
            let Some(column) = m.own_column else {
                add(row, self.columns[branch], Piece::Joins { column: self.columns[branch], branch });
                joined[branch] = Some(joined[branch].map_or(row + 1, |j| j.min(row + 1)));
                continue;
            };
            let end = starts.get(&m.from).copied().filter(|e| *e < n);
            if end.is_none() && !out.more {
                continue;
            }
            add(row, column, Piece::Joins { column, branch });
            for i in row + 1..end.unwrap_or(n) {
                add(i, column, Piece::Down { column, branch, upper: true, lower: true });
            }
            if let Some(end) = end {
                // At the place the source left, the two end together.
                let to = if fork[branch] == Some(end) { branch_of(&self.branches, branch, &self.columns) } else { self.columns[branch] };
                add(end, column, Piece::Leaves { column, branch, to });
            }
        }
        for (branch, column) in self.columns.iter().copied().enumerate() {
            let (first, from_above) = match (joined[branch], top[branch]) {
                (Some(j), Some(t)) if j <= t => (j, true),
                (_, Some(t)) => (t, false),
                (Some(j), None) => (j, true),
                (None, None) => {
                    if let Some(f) = fork[branch] {
                        add(f, column, Piece::Tip { column, branch });
                    }
                    continue;
                }
            };
            let last = match fork[branch] {
                Some(f) => f,
                None if out.more => n,
                None => lowest[branch].map_or(first, |l| l + 1),
            };
            for i in first..last {
                let lower = fork[branch].is_some() || out.more || i + 1 < last;
                add(i, column, Piece::Down { column, branch, upper: i > first || from_above, lower });
            }
            if let Some(f) = fork[branch] {
                add(f, column, Piece::Leaves { column, branch, to: branch_of(&self.branches, branch, &self.columns) });
            }
        }
    }
}

/// The column of the branch that `branch` left.
fn branch_of(branches: &[BranchLine], branch: usize, columns: &[usize]) -> usize {
    let parent = branches.get(branch).and_then(|b| b.fork).map(|f| f.0);
    branches.iter().position(|b| Some(b.id) == parent).and_then(|p| columns.get(p).copied()).unwrap_or(0)
}
