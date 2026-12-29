//! What the things of a circuit did over time, for a graph and as a table.
//!
//! # Semantics
//! - A person picks the rows: a thing, and one of what it has ([`shown_of`]): whether it is on, or a figure with its unit. A row begins
//!   when it is added.
//! - **Every step is seen.** Whoever drives a run hands [`Record::take`] to [`Run::advance_with`], and calls it after each act. A run that
//!   nobody records does nothing for it.
//! - **It is kept by change:** what stands still costs nothing. Of several changes at one moment the last is kept.
//! - Each row keeps so many changes. Then the oldest goes, and [`Row::whole_from_ms`] says from when nothing is missing.
//! - What is not known has no figure, and is never 0. Amps of which only a part is known are at least so much ([`Change::at_least`]).
//!
//! # Example
//! ```
//! use ecad_electrical::circuits::simulation::{model::{Circuit, Figures}, record::Record, run::Run};
//!
//! let mut run = Run::new(Circuit::default(), Figures::default());
//! let mut record = Record::new();
//! run.advance_with(20, |now| record.take(now));
//! assert_eq!(record.now_ms(), 20);
//! ```
//!
//! Excluded: how a graph looks, and the time between two cursors.

use std::collections::{BTreeSet, VecDeque};

use ecad_model::naming::words::Word;

use super::model::{Names, Thing};
use super::run::Run;
use super::script::{Expect, Is, Measure, looks};
use crate::reports::{self, Cell, Table};

/// The most changes a row keeps, when nothing else is said.
pub const MOST_CHANGES: usize = 20_000;

/// What a row shows of its thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// 1 while it is on, else 0. It is not known of what is neither, as a motor that is jammed.
    OnOff,
    Figure(Measure),
}

/// The rows a thing can have, the one that says most of it first: a value, a speed, whether it is on, its amps, its volts.
pub fn shown_of(run: &Run, thing: Thing) -> Vec<Shown> {
    let figure = |of: Measure| looks::can_look(run, thing, Expect::Above { of, than: 0.0 });
    let all = [
        (figure(Measure::Value), Shown::Figure(Measure::Value)),
        (figure(Measure::Speed), Shown::Figure(Measure::Speed)),
        (looks::can_look(run, thing, Expect::Is(Is::On)), Shown::OnOff),
        (figure(Measure::Amps), Shown::Figure(Measure::Amps)),
        (figure(Measure::Volts), Shown::Figure(Measure::Volts)),
    ];
    all.into_iter().filter(|(has, _)| *has).map(|(_, shown)| shown).collect()
}

/// What a row became, and when.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub at_ms: u64,
    /// The figure, or 1 for on and 0 for off. `None`: it is not known.
    pub is: Option<f64>,
    /// It is this much and what is not known.
    pub at_least: bool,
}

/// One thing of a circuit over time.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub thing: Thing,
    /// As on the drawing.
    pub name: String,
    pub shown: Shown,
    /// Of its figure; empty for on and off, and for a value whose range has none.
    pub unit: String,
    changes: VecDeque<Change>,
    until_ms: u64,
}

/// What a person watches of a run, over time.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    rows: Vec<Row>,
    most: usize,
    now_ms: u64,
}

impl Default for Record {
    fn default() -> Record {
        Record::new()
    }
}

impl Record {
    pub fn new() -> Record {
        Record::with_most(MOST_CHANGES)
    }

    /// One whose rows keep `most` changes each, at least 1.
    pub fn with_most(most: usize) -> Record {
        Record { rows: Vec::new(), most: most.max(1), now_ms: 0 }
    }

    /// Adds a row, that begins now: its place among [`Record::rows`]. One that is there already stays as it is. With no `shown` the first
    /// of [`shown_of`] is taken. `None`: the thing has nothing like that to show.
    pub fn add(&mut self, run: &Run, names: &dyn Names, thing: Thing, shown: Option<Shown>) -> Option<usize> {
        let can = shown_of(run, thing);
        let shown = shown.map_or_else(|| can.first().copied(), |shown| can.contains(&shown).then_some(shown))?;
        if let Some(place) = self.rows.iter().position(|r| r.thing == thing && r.shown == shown) {
            return Some(place);
        }
        let unit = match shown {
            Shown::OnOff => String::new(),
            Shown::Figure(Measure::Value) => run.circuit().takes(thing).and_then(|t| t.unit).map(|u| u.label().to_string()).unwrap_or_default(),
            Shown::Figure(of) => of.unit().to_string(),
        };
        let mut row = Row { thing, name: names.name(thing), shown, unit, changes: VecDeque::new(), until_ms: 0 };
        row.take(run, self.most);
        self.rows.push(row);
        Some(self.rows.len() - 1)
    }

    /// Takes the row at `place` off, with all it had. The ones after it move up.
    pub fn remove(&mut self, place: usize) {
        if place < self.rows.len() {
            self.rows.remove(place);
        }
    }

    /// Moves the row at `place` to the place `to`; those between make room. Nothing of what it had is lost.
    pub fn move_row(&mut self, place: usize, to: usize) {
        if place < self.rows.len() {
            let row = self.rows.remove(place);
            self.rows.insert(to.min(self.rows.len()), row);
        }
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The time of the run when it was looked at last.
    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// Looks at the run as it stands now. One that was reset since is recorded from its beginning.
    pub fn take(&mut self, run: &Run) {
        if run.now_ms() < self.now_ms {
            self.rows.iter_mut().for_each(|r| r.changes.clear());
        }
        self.now_ms = run.now_ms();
        for row in &mut self.rows {
            row.take(run, self.most);
        }
    }

    /// Empties every row, and begins them again now.
    pub fn reset(&mut self, run: &Run) {
        self.rows.iter_mut().for_each(|r| r.changes.clear());
        self.now_ms = 0;
        self.take(run);
    }

    /// All of it as CSV: the time in ms and a column for each row, with a line for each moment one of them changed. A figure that is
    /// not known, or only in part, is empty. With `excel_safe` a name that Excel would take for a formula has a `'` before it.
    pub fn to_csv(&self, excel_safe: bool) -> String {
        let times: BTreeSet<u64> = self.rows.iter().flat_map(|r| &r.changes).map(|c| c.at_ms).collect();
        let cell = |row: &Row, ms: u64| {
            let is = row.at(ms).filter(|c| !c.at_least).and_then(|c| c.is);
            Cell::ok(is.map(|v| v.to_string()).unwrap_or_default())
        };
        let line = |ms: u64| std::iter::once(Cell::ok(ms.to_string())).chain(self.rows.iter().map(|r| cell(r, ms))).collect();
        let table = Table {
            headers: vec![""; self.rows.len() + 1],
            rows: times.into_iter().map(line).collect(),
            names: std::iter::once("time (ms)".to_string()).chain(self.rows.iter().map(Row::title)).map(Some).collect(),
            units: Vec::new(),
        };
        // A figure below nothing is no formula.
        reports::csv_guarding(&table, |s| excel_safe && reports::reads_as_formula(s) && s.parse::<f64>().is_err())
    }
}

impl Row {
    /// Its name with what it shows: `-M1 speed (%)`, `-B1 (bar)`, `-K1 (0/1)`.
    pub fn title(&self) -> String {
        let name = &self.name;
        match self.shown {
            Shown::OnOff => format!("{name} (0/1)"),
            Shown::Figure(Measure::Value) if self.unit.is_empty() => name.clone(),
            Shown::Figure(Measure::Value) => format!("{name} ({})", self.unit),
            Shown::Figure(of) => format!("{name} {} ({})", of.word(), self.unit),
        }
    }

    /// From when nothing of it is missing: since it was added, or since the oldest change that is kept.
    pub fn whole_from_ms(&self) -> u64 {
        self.changes.front().map_or(self.until_ms, |c| c.at_ms)
    }

    /// What it was at `ms`, with the time it became so. `None`: before the row is whole, or after now.
    pub fn at(&self, ms: u64) -> Option<Change> {
        let after = self.changes.partition_point(|c| c.at_ms <= ms);
        self.changes.get(after.checked_sub(1)?).copied().filter(|_| ms <= self.until_ms)
    }

    /// What it was from `from_ms` to `to_ms`: first as it was at the beginning, or where the row begins to be whole, then each change.
    pub fn between(&self, from_ms: u64, to_ms: u64) -> Vec<Change> {
        let from_ms = from_ms.max(self.whole_from_ms());
        if from_ms > to_ms {
            return Vec::new();
        }
        let first = self.at(from_ms).map(|c| Change { at_ms: from_ms, ..c });
        let rest = self.changes.range(self.changes.partition_point(|c| c.at_ms <= from_ms)..);
        first.into_iter().chain(rest.copied().take_while(|c| c.at_ms <= to_ms)).collect()
    }

    /// The first change after `ms`.
    pub fn next_edge(&self, ms: u64) -> Option<Change> {
        // What it began with is no change.
        self.changes.get(self.changes.partition_point(|c| c.at_ms <= ms).max(1)).copied()
    }

    /// The last change before `ms`.
    pub fn last_edge(&self, ms: u64) -> Option<Change> {
        let place = self.changes.partition_point(|c| c.at_ms < ms).checked_sub(1)?;
        self.changes.get(place).copied().filter(|_| place > 0)
    }

    fn take(&mut self, run: &Run, most: usize) {
        self.until_ms = run.now_ms();
        let now = Change { at_ms: self.until_ms, ..seen(run, self.thing, self.shown) };
        if self.changes.back().is_some_and(|c| c.at_ms == now.at_ms) {
            self.changes.pop_back();
        }
        if self.changes.back().is_none_or(|c| (c.is, c.at_least) != (now.is, now.at_least)) {
            self.changes.push_back(now);
        }
        if self.changes.len() > most {
            self.changes.pop_front();
        }
    }
}

/// What a thing shows at this moment.
fn seen(run: &Run, thing: Thing, shown: Shown) -> Change {
    let (is, at_least) = match shown {
        Shown::OnOff => (looks::is_on(run, thing).map(|on| f64::from(u8::from(on))), false),
        Shown::Figure(of) => match looks::measured(run, thing, of) {
            // More digits are only rounding of the calculation, and no change.
            Some((figure, complete)) => (Some((figure * 1e6).round() / 1e6 + 0.0).filter(|f| complete || *f != 0.0), !complete),
            None => (None, false),
        },
    };
    Change { at_ms: run.now_ms(), is, at_least: at_least && is.is_some() }
}
