//! The rows of the History panel's **Changes** and the lines beside them: which step is on which row, the column of
//! each branch, where a branch left and where it came back.
//!
//! - A branch's steps stand together. Those of a merged branch are under the row that merged them, those of a branch
//!   that is not merged are over the place it left. The order comes from what the steps follow, never from the clock.
//! - A branch keeps one column from its first row to its last, whether merged branches are open or closed. Main has the
//!   first one.
//! - The order and the columns are worked out from the places where branches leave and come back ([`Plan`]); the rows
//!   from what is open ([`Plan::rows`]). Both are made once for a change of the history, never for a frame.
//! - **Days.** The steps stand under a heading for each day, and the days before this month under one for each month. A
//!   step is never under a day before that of a step it follows, or after today, whatever the clock said. What a merge
//!   brought stands in the day of the merge. A folded heading is one row with the lines through it: what is folded there
//!   is drawn on that row, and the columns stay as they are.
//! - A line is drawn only for what is stored. Past [`MAX_COLUMNS`] a branch has its rows and no line.
//!
//! This module reads no project and draws nothing.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate};
use ecad_engine::history::lines::BranchLine;
use ecad_file::schema::BranchId;

/// The most columns drawn.
pub const MAX_COLUMNS: usize = 6;

/// A merge as it is named: the branch merged into and its step.
pub type MergeKey = (BranchId, u64);

/// The day of a heading; `None`: no step under it says when it was made.
pub type Day = Option<NaiveDate>;

/// A month, by its year and its number from 1.
pub type Month = (i32, u32);

/// The day each step of a branch was made, the first step first.
pub type Days = BTreeMap<BranchId, Vec<Day>>;

/// What a row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// A month before this one, and how many steps it has.
    Month { month: Month, steps: u64, open: bool },
    /// A day, and how many steps it has: those a merge brought are the merge's.
    Day { day: Day, steps: u64, open: bool },
    /// The rest of a day too long to show at once.
    Earlier { day: Day, steps: u64 },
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
    /// From column `into` at the middle of the row to `column` at its foot: a branch that came in here.
    Joins { column: usize, branch: usize, into: usize },
    /// From `column` at the top of the row to column `to` at its middle: a branch that left here.
    Leaves { column: usize, branch: usize, to: usize },
    /// From column `from` at the middle of the row to a dot of its own in `column`: a branch that left here and is not
    /// back. It has no step yet, or its steps are folded into this row.
    Tip { column: usize, branch: usize, from: usize },
    /// Out from column `from` to `column` and back: a branch that left and came back in what is folded into this row.
    Loop { column: usize, branch: usize, from: usize },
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
    /// The columns that have a step folded into this row, each with its branch.
    pub dots: Vec<(usize, usize)>,
    /// The day of the heading it stands under.
    pub day: Day,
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
    /// The day of the heading it stands under.
    day: Day,
}

impl Run {
    fn steps(&self) -> u64 {
        (self.hi + 1).saturating_sub(self.lo)
    }
}

/// What is opened, and how much of a day is shown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Open {
    pub merges: BTreeSet<MergeKey>,
    pub days: BTreeSet<Day>,
    pub months: BTreeSet<Month>,
    /// The most steps shown of a day, where it is not [`Open::page`].
    pub shown: BTreeMap<Day, u64>,
    /// The most steps shown of any other day.
    pub page: u64,
}

impl Open {
    /// The most steps shown of `day`.
    pub fn limit(&self, day: Day) -> u64 {
        self.shown.get(&day).copied().unwrap_or(self.page)
    }
}

/// The runs under one heading.
#[derive(Debug, Clone)]
struct Group {
    day: Day,
    /// Where they stand in the order.
    order: std::ops::Range<usize>,
    steps: u64,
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
    /// Where each branch's runs are, the newest first.
    own: Vec<std::ops::Range<usize>>,
    groups: Vec<Group>,
    /// The day the plan was made on.
    today: Day,
}

/// The row each thing is on, whether it is shown there or folded into it.
#[derive(Default)]
struct Places {
    /// Each branch's newest and oldest row, and the row of the place it left.
    top: Vec<Option<usize>>,
    lowest: Vec<Option<usize>>,
    fork: Vec<Option<usize>>,
    /// The row of each merge.
    merge: Vec<Option<usize>>,
    /// The row each run starts at.
    starts: Vec<Option<usize>>,
}

impl Places {
    fn see(&mut self, branch: usize, row: usize) {
        self.top[branch].get_or_insert(row);
        self.lowest[branch] = Some(row);
    }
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
    /// The order, the days and the columns of `branches`, with the day of each step in `days` and `today` as the last day
    /// there is. O(steps), and a run for each branch, merge and day.
    pub fn of(branches: Vec<BranchLine>, days: &Days, today: Day) -> Plan {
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
        plan.today = today;
        plan.brought();
        plan.sort();
        let first = plan.split(days);
        let places: Vec<Option<usize>> = forks.iter().map(|f| f.and_then(|f| at.get(&f)).and_then(|r| first.get(*r)).copied()).collect();
        plan.place(&places);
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

    /// Cut the runs where the day changes, and put the days in order, the newest first; within a day the order stays.
    /// Returns the first piece of each run.
    fn split(&mut self, days: &Days) -> Vec<usize> {
        let before = std::mem::take(&mut self.runs);
        let order = std::mem::take(&mut self.order);
        // The days of each run's steps, from the oldest up: none is before the day of a step it follows.
        let mut top: Vec<Day> = vec![None; before.len()];
        let mut cuts: Vec<Vec<(u64, Day)>> = vec![Vec::new(); before.len()];
        for &i in order.iter().rev() {
            let run = &before[i];
            let mut day = run.below.iter().filter_map(|b| top[*b]).max();
            let own = self.branches.get(run.branch).and_then(|b| days.get(&b.id));
            for seq in run.lo..=run.hi {
                let at = own.and_then(|d| d.get(usize::try_from(seq - 1).ok()?).copied().flatten());
                let next = day.max(at.map(|d| self.today.map_or(d, |t| d.min(t))));
                if seq > run.lo && next != day {
                    cuts[i].push((seq - 1, day));
                }
                day = next;
            }
            top[i] = day;
        }
        // What a merge brought, and a place before the first step, stand with what is over them.
        let empty = |i: usize| before[i].hi < before[i].lo;
        let tip = |i: usize| empty(i) && before[i].above.is_empty();
        let mut heading = top;
        for &i in order.iter().filter(|i| before[**i].came_with.is_some() || empty(**i)) {
            if let Some(over) = before[i].above.iter().filter(|a| !tip(**a)).map(|a| heading[*a]).min() {
                heading[i] = over;
            }
        }
        for &i in order.iter().filter(|i| tip(**i)) {
            if let Some(below) = before[i].below.first() {
                heading[i] = heading[*below];
            }
        }
        let mut first = vec![0; before.len()];
        for (i, run) in before.iter().enumerate() {
            first[i] = self.runs.len();
            let whole = run.came_with.is_some();
            let mut hi = run.hi;
            let mut day = heading[i];
            for (cut, under) in cuts[i].iter().rev().filter(|_| !whole) {
                self.runs.push(Run { branch: run.branch, hi, lo: cut + 1, day, ..Run::default() });
                (hi, day) = (*cut, *under);
            }
            self.runs.push(Run { branch: run.branch, hi, lo: run.lo, day, came_with: run.came_with, merge: run.merge, ..Run::default() });
            self.runs[first[i]].leaves.clone_from(&run.leaves);
        }
        let last = |i: usize| first.get(i + 1).map_or(self.runs.len(), |n| *n) - 1;
        for m in &mut self.merges {
            (m.run, m.from) = (last(m.run), first[m.from]);
        }
        self.order = order.iter().flat_map(|i| first[*i]..=last(*i)).collect();
        self.order.sort_by_key(|i| std::cmp::Reverse(self.runs[*i].day));
        self.own = vec![0..0; self.branches.len()];
        for (i, r) in self.runs.iter().enumerate() {
            let own = &mut self.own[r.branch];
            *own = if own.start == own.end { i..i + 1 } else { own.start..i + 1 };
        }
        for (at, r) in self.order.iter().map(|i| &self.runs[*i]).enumerate() {
            let steps = if r.came_with.is_some() { 0 } else { r.steps() };
            match self.groups.last_mut().filter(|g| g.day == r.day) {
                Some(g) => (g.order.end, g.steps) = (at + 1, g.steps + steps),
                None => self.groups.push(Group { day: r.day, order: at..at + 1, steps }),
            }
        }
        first
    }

    /// The columns, over the whole order, so opening or closing a day or a merged branch moves no line sideways. `places`
    /// is the run each branch left.
    fn place(&mut self, places: &[Option<usize>]) {
        let end = self.order.len();
        let mut position = vec![end; self.runs.len()];
        for (i, r) in self.order.iter().enumerate() {
            position[*r] = i;
        }
        let mut top: Vec<usize> = self.own.iter().map(|o| self.runs.get(o.start).map_or(end, |_| position[o.start])).collect();
        for m in &self.merges {
            top[m.source] = top[m.source].min(position[m.run]);
        }
        let mut spans: Vec<(usize, usize, usize)> =
            places.iter().enumerate().filter_map(|(b, place)| Some((b, top[b], position[(*place)?]))).collect();
        // The branch that left lowest first: the nearest to main.
        spans.sort_by_key(|(b, top, bottom)| (std::cmp::Reverse(*bottom), std::cmp::Reverse(*top), *b));
        let mut columns = Columns(vec![Vec::new()]);
        self.columns = vec![0; self.branches.len()];
        for (b, top, bottom) in spans {
            self.columns[b] = columns.take(top, bottom);
        }
        // A merge whose source has other steps between the two has a line of its own.
        for m in 0..self.merges.len() {
            let (run, from, source) = (self.merges[m].run, self.merges[m].from, self.merges[m].source);
            // The source's next steps up are the nearest it has: a run is over every older one of its branch.
            let newer = from.checked_sub(1).filter(|n| self.own[source].contains(n));
            if newer.is_some_and(|n| position[n] > position[run]) {
                self.merges[m].own_column = Some(columns.take(position[run], position[from]));
            }
        }
    }

    /// Whether the steps merge `m` brought are shown: it was opened, or they are the branch the person is on.
    fn is_open(&self, m: &Merge, open: &BTreeSet<MergeKey>) -> bool {
        open.contains(&m.key) || self.branches.get(m.source).is_some_and(|b| b.current)
    }

    /// The runs folded into a merge that is not opened.
    fn hidden(&self, open: &BTreeSet<MergeKey>) -> Vec<bool> {
        let mut hidden = vec![false; self.runs.len()];
        for &i in &self.order {
            hidden[i] = self.runs[i].came_with.map(|m| &self.merges[m]).is_some_and(|m| !self.is_open(m, open) || hidden[m.run]);
        }
        hidden
    }

    /// The month `day` is folded into: none in this month, or without a date.
    pub fn month(&self, day: Day) -> Option<Month> {
        let of = |d: NaiveDate| (d.year(), d.month());
        day.map(of).filter(|m| self.today.is_none_or(|t| *m < of(t)))
    }

    /// The day the steps start with: today, or the last day that has any.
    pub fn newest_day(&self) -> Option<Day> {
        self.groups.first().map(|g| g.day)
    }

    /// The day `branch`'s newest step stands under, or the place it left while it has no step.
    pub fn day_of(&self, branch: BranchId) -> Option<Day> {
        let at = self.branches.iter().position(|b| b.id == branch)?;
        self.runs.get(self.own.get(at)?.start).map(|r| r.day)
    }

    /// Open the headings and the merged branches that step `seq` of `branch` is folded into. Returns whether anything
    /// was opened.
    pub fn reveal(&self, branch: BranchId, seq: u64, open: &mut Open) -> bool {
        let Some(at) = self.branches.iter().position(|b| b.id == branch) else { return false };
        let Some(run) = self.own.get(at).and_then(|own| own.clone().find(|i| self.runs[*i].lo <= seq && seq <= self.runs[*i].hi)) else {
            return false;
        };
        let was = open.clone();
        let mut merge = self.runs[run].came_with;
        while let Some(m) = merge.map(|m| &self.merges[m]) {
            if !self.is_open(m, &open.merges) {
                open.merges.insert(m.key);
            }
            merge = self.runs[m.run].came_with;
        }
        let day = self.runs[run].day;
        open.days.insert(day);
        open.months.extend(self.month(day));
        // As much of the day as reaches down to it.
        let hidden = self.hidden(&open.merges);
        if let Some(g) = self.groups.iter().find(|g| g.day == day) {
            let over = self.order[g.order.clone()].iter().take_while(|i| **i != run).filter(|i| !hidden[**i]);
            let need = over.map(|i| self.runs[*i].steps()).sum::<u64>() + self.runs[run].hi + 1 - seq;
            if need > open.limit(day) {
                open.shown.insert(day, need);
            }
        }
        *open != was
    }

    /// The rows, newest first: a heading for each day, and one for each month before this one, with the steps of the
    /// ones that are open under them. `sessions(branch, hi, lo)` is how the steps `hi..=lo` of a branch fold: each part
    /// as its newest step, its oldest, and `Some(open)` for an agent's session. O(runs + rows x columns).
    pub fn rows(&self, open: &Open, mut sessions: impl FnMut(usize, u64, u64) -> Vec<(u64, u64, Option<bool>)>) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let hidden = self.hidden(&open.merges);
        let whole: Vec<bool> = self.own.iter().map(|own| self.folded_whole(own.clone(), &hidden)).collect();
        let branches = self.branches.len();
        let mut at = Places {
            top: vec![None; branches],
            lowest: vec![None; branches],
            fork: vec![None; branches],
            merge: vec![None; self.merges.len()],
            starts: vec![None; self.runs.len()],
        };
        let row = |branch: usize, what: What, day: Day| Row {
            branch,
            what,
            column: self.columns.get(branch).copied().filter(|c| *c < MAX_COLUMNS),
            pieces: Vec::new(),
            dots: Vec::new(),
            day,
            here: false,
        };
        let heading = |what: What, day: Day| Row { column: None, ..row(0, what, day) };
        // The steps of runs `runs`, from step `below` of the first one down, folded into row `into`.
        let fold = |at: &mut Places, row: &mut Row, into: usize, runs: &[usize], below: Option<u64>| {
            for (k, &i) in runs.iter().enumerate() {
                let run = &self.runs[i];
                let rest = below.filter(|_| k == 0);
                if rest.is_none() {
                    at.starts[i] = Some(into);
                    for &child in run.leaves.iter().filter(|c| !(hidden[i] && whole[**c])) {
                        at.fork[child] = Some(into);
                        at.see(run.branch, into);
                    }
                }
                if hidden[i] || rest.unwrap_or(run.hi) < run.lo {
                    continue;
                }
                at.see(run.branch, into);
                if let Some(m) = run.merge {
                    at.merge[m] = Some(into);
                }
                let dot = (self.columns[run.branch], run.branch);
                if dot.0 < MAX_COLUMNS && !row.dots.iter().any(|d| d.0 == dot.0) {
                    row.dots.push(dot);
                }
            }
        };
        let mut last: Option<Month> = None;
        for (g, group) in self.groups.iter().enumerate() {
            let runs = &self.order[group.order.clone()];
            let day = group.day;
            if let Some(month) = self.month(day) {
                let is_open = open.months.contains(&month);
                if last != Some(month) {
                    last = Some(month);
                    let steps = self.groups[g..].iter().take_while(|g| self.month(g.day) == Some(month)).map(|g| g.steps).sum();
                    rows.push(heading(What::Month { month, steps, open: is_open }, day));
                }
                if !is_open {
                    let into = rows.len() - 1;
                    fold(&mut at, &mut rows[into], into, runs, None);
                    continue;
                }
            }
            let is_open = open.days.contains(&day);
            rows.push(heading(What::Day { day, steps: group.steps, open: is_open }, day));
            if !is_open {
                let into = rows.len() - 1;
                fold(&mut at, &mut rows[into], into, runs, None);
                continue;
            }
            let mut left = open.limit(day);
            for (k, &i) in runs.iter().enumerate() {
                let run = &self.runs[i];
                let lo = run.lo.max((run.hi + 1).saturating_sub(left));
                let shown = hidden[i] || run.hi < run.lo || lo <= run.hi;
                if shown {
                    at.starts[i] = Some(rows.len());
                    // Where its own steps are all folded away with this place, so is the place it left.
                    for &child in run.leaves.iter().filter(|c| !(hidden[i] && whole[**c])) {
                        at.fork[child] = Some(rows.len());
                        at.see(run.branch, rows.len());
                        rows.push(row(run.branch, What::Fork { child }, day));
                    }
                    if hidden[i] || run.hi < run.lo {
                        continue;
                    }
                    at.see(run.branch, rows.len());
                    left -= run.hi + 1 - lo;
                    at.starts[i] = Some(rows.len());
                    let merge = run.merge.filter(|_| lo == run.lo);
                    let plain = lo + u64::from(merge.is_some());
                    if plain <= run.hi {
                        for (hi, lo, session) in sessions(run.branch, run.hi, plain) {
                            if let Some(open) = session {
                                rows.push(row(run.branch, What::Session { first: lo, last: hi, open }, day));
                            }
                            if session != Some(false) {
                                rows.extend((lo..=hi).rev().map(|seq| row(run.branch, What::Step { seq }, day)));
                            }
                        }
                    }
                    if let Some((n, m)) = merge.map(|n| (n, &self.merges[n])) {
                        at.merge[n] = Some(rows.len());
                        let what = if m.folds {
                            What::Merge { seq: m.key.1, source: m.source, steps: m.steps, open: self.is_open(m, &open.merges) }
                        } else {
                            What::Step { seq: m.key.1 }
                        };
                        rows.push(row(run.branch, what, day));
                    }
                    at.see(run.branch, rows.len() - 1);
                    if lo == run.lo {
                        continue;
                    }
                }
                // The rest of a long day is one row.
                let rest = &runs[k..];
                let steps =
                    rest.iter().filter(|i| !hidden[**i]).map(|i| self.runs[*i].steps()).sum::<u64>() - if shown { run.hi + 1 - lo } else { 0 };
                let mut earlier = heading(What::Earlier { day, steps }, day);
                fold(&mut at, &mut earlier, rows.len(), rest, shown.then(|| lo - 1));
                rows.push(earlier);
                break;
            }
        }
        self.draw(&mut rows, &at);
        rows
    }

    /// Whether every step of the branch with the runs `own` came in with merges whose rows are folded away.
    fn folded_whole(&self, own: std::ops::Range<usize>, hidden: &[bool]) -> bool {
        let away = |i: usize| hidden[i] && self.runs[i].came_with.is_some_and(|m| hidden[self.merges[m].run]);
        let mut steps = own.filter(|i| self.runs[*i].hi >= self.runs[*i].lo).peekable();
        steps.peek().is_some() && steps.all(away)
    }

    /// Put the lines and the mark of where the person is on `rows`.
    fn draw(&self, rows: &mut [Row], at: &Places) {
        // Where the person is: the branch's newest row, or the place it left while it has no step.
        if let Some(b) = self.branches.iter().position(|b| b.current)
            && let Some(row) = at.top[b].or(at.fork[b]).and_then(|i| rows.get_mut(i))
        {
            row.here = true;
        }
        let count = rows.len();
        let mut add = |row: usize, column: usize, piece: Piece| {
            if let Some(r) = rows.get_mut(row).filter(|_| column < MAX_COLUMNS) {
                r.pieces.push(piece);
            }
        };
        // The merges. The source's own line comes up to the merge, or a line beside it does.
        let mut joined: Vec<Option<usize>> = vec![None; self.branches.len()];
        for (n, m) in self.merges.iter().enumerate() {
            let Some(row) = at.merge[n] else { continue };
            let (branch, into) = (m.source, self.columns[m.into]);
            let Some(column) = m.own_column else {
                // One that ends in the same folded row, or is folded away elsewhere, has no line down from it.
                if at.fork[branch].or(at.lowest[branch]).is_some_and(|end| end > row) {
                    add(row, self.columns[branch], Piece::Joins { column: self.columns[branch], branch, into });
                }
                joined[branch] = Some(joined[branch].map_or(row, |j| j.min(row)));
                continue;
            };
            let Some(end) = at.starts[m.from].filter(|end| *end > row && *end < count) else { continue };
            add(row, column, Piece::Joins { column, branch, into });
            for i in row + 1..end {
                add(i, column, Piece::Down { column, branch, upper: true, lower: true });
            }
            // At the place the source left, the two end together.
            let to = if at.fork[branch] == Some(end) { branch_of(&self.branches, branch, &self.columns) } else { self.columns[branch] };
            add(end, column, Piece::Leaves { column, branch, to });
        }
        // The branches that leave and end in one folded row, once the lines through it are known.
        let mut inside: Vec<(usize, Piece)> = Vec::new();
        for (branch, column) in self.columns.iter().copied().enumerate() {
            let from = branch_of(&self.branches, branch, &self.columns);
            let start = match (joined[branch], at.top[branch]) {
                (Some(j), Some(t)) => Some(j.min(t)),
                (j, t) => j.or(t),
            };
            let Some(start) = start.filter(|s| at.fork[branch] != Some(*s)) else {
                if let Some(f) = at.fork[branch] {
                    let back = joined[branch].is_some();
                    inside.push((f, if back { Piece::Loop { column, branch, from } } else { Piece::Tip { column, branch, from } }));
                }
                continue;
            };
            // It comes from a merge over its first step, or starts with that step.
            let (first, from_above) = match joined[branch] {
                Some(j) if at.top[branch].is_none_or(|t| j < t) => (j + 1, true),
                _ => (start, false),
            };
            let last = at.fork[branch].or(at.lowest[branch].map(|l| l + 1)).unwrap_or(first);
            for i in first..last {
                let (upper, lower) = (i > first || from_above, at.fork[branch].is_some() || i + 1 < last);
                if upper || lower {
                    add(i, column, Piece::Down { column, branch, upper, lower });
                }
            }
            if let Some(f) = at.fork[branch] {
                add(f, column, Piece::Leaves { column, branch, to: from });
            }
        }
        // A folded row has room for one of them in a column no line is in.
        for (row, piece) in inside {
            let (Piece::Loop { column, .. } | Piece::Tip { column, .. }) = piece else { continue };
            if let Some(r) = rows.get_mut(row).filter(|r| column < MAX_COLUMNS && r.pieces.iter().all(|p| p.column() != column)) {
                r.pieces.push(piece);
            }
        }
    }
}

impl Piece {
    /// The column its line is in.
    pub fn column(&self) -> usize {
        match *self {
            Piece::Down { column, .. }
            | Piece::Joins { column, .. }
            | Piece::Leaves { column, .. }
            | Piece::Tip { column, .. }
            | Piece::Loop { column, .. } => column,
        }
    }
}

/// The column of the branch that `branch` left.
fn branch_of(branches: &[BranchLine], branch: usize, columns: &[usize]) -> usize {
    let parent = branches.get(branch).and_then(|b| b.fork).map(|f| f.0);
    branches.iter().position(|b| Some(b.id) == parent).and_then(|p| columns.get(p).copied()).unwrap_or(0)
}
