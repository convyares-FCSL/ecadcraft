//! The mark of a list's row: how many checks the row has, and the worst of them.
//!
//! # Semantics
//! - A row's checks are those of [`super::shown`]: what a click on the mark lists is what the mark counts. A check about a row in
//!   two ways counts once.
//! - A check that counts over the project (`22 wires have no rating data`) is on each row it counts.
//! - A row whose wires and points are all on pages with checks and references off was not looked at: [`RowMarks::looked_at`].
//! - Only open checks count: one that is ignored or turned off marks nothing.
//!
//! **Update map.** The kept list of checks hands [`Marks`] what changed ([`super::kept`]): the checks now under the keys it changed.
//! [`RowMarks`] follows [`Marks`]: a change reads again the rows whose own parts it reached, and counts again those with a check
//! that came or went; of a check that counts over the project, those it counts now and did not, or the other way. Every row is read when a list is first shown, or when the checks were all worked out again.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use ecad_model::{DeviceId, Document, PageId, Subject};

use super::counted::Counted;
use super::key::Key;
use super::shown::{Place, parts, places};
use super::{About, Check, Kind, Severity};

/// How many changes a list may be behind before all its rows are read again.
const CHANGES_KEPT: usize = 32;

/// The checks on one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub worst: Severity,
    pub errors: usize,
    pub warnings: usize,
    pub notes: usize,
}

impl Mark {
    /// How many checks.
    pub fn count(&self) -> usize {
        self.errors + self.warnings + self.notes
    }
}

/// Which of a subject's rows a check is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Nth {
    Row(usize),
    /// One that counts over the project, whatever others there are: its kind, and what tells it from another of that kind.
    Counts(Kind, Arc<str>),
}

/// One open check: the subject it is kept under, and which of that subject's rows it is.
type CheckAt = (Key, Nth);

/// A check as it was last taken: how serious it is, what it is about and what it counts.
#[derive(Debug, Default)]
struct Taken {
    severity: Option<Severity>,
    about: BTreeSet<Place>,
    counted: Counted,
}

/// Which open checks are about each object.
#[derive(Debug, Default)]
pub struct Marks {
    of: BTreeMap<Key, BTreeMap<Nth, Taken>>,
    at: BTreeMap<Place, BTreeMap<CheckAt, Severity>>,
    /// The pages with checks and references off.
    off: BTreeSet<PageId>,
    /// Counts the changes.
    revision: u64,
    /// What each of the last changes reached, by its number: the parts of these objects may be others, or their checks.
    changes: VecDeque<(u64, Changed)>,
}

#[derive(Debug, Default)]
struct Changed {
    /// Whose parts may be others.
    parts: BTreeSet<Place>,
    /// Whose checks are others.
    checks: BTreeSet<Place>,
    /// What stands in the enclosures may be other.
    panel: bool,
}

impl Marks {
    /// Nothing marked yet, on a list whose pages with checks and references off are `off`; the changes are counted on from `self`.
    pub(super) fn emptied(&self, off: BTreeSet<PageId>) -> Self {
        Marks { revision: self.revision + 1, off, ..Marks::default() }
    }

    /// Take the open checks of a list new to it: those under each key.
    pub(super) fn take_all<'a, C: Iterator<Item = &'a Check>>(&mut self, doc: &Document, list: impl Iterator<Item = (Key, C)>) {
        for (key, open) in list {
            self.take(doc, key, open, &mut BTreeSet::new());
        }
    }

    /// Take what changed in the list: the open checks now under each key that has others, the objects `parts` whose parts may be
    /// others, and whether what stands in the enclosures may be other (`panel`).
    pub(super) fn take_changed<'a, C: Iterator<Item = &'a Check>>(
        &mut self, doc: &Document, list: impl Iterator<Item = (Key, C)>, parts: BTreeSet<Place>, panel: bool,
    ) {
        let mut changed = Changed { parts, checks: BTreeSet::new(), panel };
        for (key, open) in list {
            self.take(doc, key, open, &mut changed.checks);
        }
        self.revision += 1;
        self.changes.push_back((self.revision, changed));
        if self.changes.len() > CHANGES_KEPT {
            self.changes.pop_front();
        }
    }

    /// Take `open`, the open checks now under `key`; the objects with another check for it go to `changed`.
    fn take<'a>(&mut self, doc: &Document, key: Key, open: impl Iterator<Item = &'a Check>, changed: &mut BTreeSet<Place>) {
        let mut was = self.of.remove(&key).unwrap_or_default();
        let mut now = BTreeMap::new();
        for (i, c) in open.enumerate() {
            let nth = c.said.counted().map_or(Nth::Row(i), |_| Nth::Counts(c.kind, c.said.unsaid().into()));
            let counted = c.said.counted().cloned().unwrap_or_default();
            now.insert(nth, Taken { severity: Some(c.severity()), about: places(doc, c).into_iter().collect(), counted });
        }
        for (nth, new) in &now {
            let old = was.remove(nth).unwrap_or_default();
            // Of a check as serious as before, only what it is about now and was not, or the other way.
            let same = old.severity == new.severity;
            let (gone, come): (Vec<Place>, Vec<Place>) = if same {
                let gone = old.about.difference(&new.about).copied().chain(old.counted.not_in(&new.counted));
                (gone.collect(), new.about.difference(&old.about).copied().chain(new.counted.not_in(&old.counted)).collect())
            } else {
                (old.about.iter().copied().chain(old.counted.iter()).collect(), new.about.iter().copied().chain(new.counted.iter()).collect())
            };
            let at = (key, nth.clone());
            for p in gone.into_iter().filter(|p| !(new.about.contains(p) || new.counted.has(p))) {
                self.lift(&at, p, changed);
            }
            for p in come {
                self.at.entry(p).or_default().insert(at.clone(), new.severity.unwrap_or(Severity::Note));
                changed.insert(p);
            }
        }
        for (nth, old) in was {
            let at = (key, nth);
            old.about.iter().copied().chain(old.counted.iter()).for_each(|p| self.lift(&at, p, changed));
        }
        if !now.is_empty() {
            self.of.insert(key, now);
        }
    }

    /// Check `at` is no longer on `p`.
    fn lift(&mut self, at: &CheckAt, p: Place, changed: &mut BTreeSet<Place>) {
        if let Some(on) = self.at.get_mut(&p) {
            on.remove(at);
            if on.is_empty() {
                self.at.remove(&p);
            }
        }
        changed.insert(p);
    }

    /// Whether all that `row` is of is on pages with checks and references off, so nothing found on it is not a pass.
    pub fn off(&self, doc: &Document, row: &[Place]) -> bool {
        let off = |s: Subject| {
            let mut on = doc.representations_of(s).map(|(_, r)| r.page).peekable();
            on.peek().is_some() && on.all(|p| self.off.contains(&p))
        };
        !self.off.is_empty()
            && !row.is_empty()
            && row.iter().all(|a| match a {
                Place::About(About::Wire(w)) => {
                    let pages = crate::wires::routes::wire_pages(doc, *w);
                    !pages.is_empty() && pages.iter().all(|p| self.off.contains(p))
                }
                Place::About(About::Route(r)) => off(Subject::Route(*r)),
                Place::About(About::ConnectionPoint(t)) => doc.connection_points().get(t).and_then(|t| t.device()).is_some_and(|d| {
                    let mut on = doc.representations_of(Subject::Device(d)).filter(|(_, r)| r.connection_points.contains_key(t)).peekable();
                    on.peek().is_some() && on.all(|(_, r)| self.off.contains(&r.page))
                }),
                _ => false,
            })
    }

    /// Counts the changes: a list whose marks are of this number has nothing to do.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The changes after change `seen`; `None` when they are not all known.
    fn since(&self, seen: u64) -> Option<impl Iterator<Item = &Changed>> {
        let known = seen == self.revision || self.changes.front().is_some_and(|(n, _)| *n <= seen + 1);
        known.then(|| self.changes.iter().filter(move |(n, _)| *n > seen).map(|(_, c)| c))
    }

    /// The mark of `row`, read now; `None` when it has no check. A list keeps the marks of its rows in [`RowMarks`].
    pub fn of(&self, doc: &Document, row: &[Place]) -> Option<Mark> {
        self.mark(&row.iter().flat_map(|a| parts(doc, *a)).collect())
    }

    /// The channels of PLC slot `slot` that a check is of.
    pub fn channels(&self, slot: DeviceId) -> BTreeSet<u32> {
        let of = self.at.range(Place::Channel(slot, 0)..=Place::Channel(slot, u32::MAX));
        of.filter_map(|(p, _)| if let Place::Channel(_, i) = p { Some(*i) } else { None }).collect()
    }

    /// The mark of the row that brings `places`.
    fn mark(&self, places: &BTreeSet<Place>) -> Option<Mark> {
        let on: BTreeMap<&CheckAt, Severity> = places.iter().filter_map(|p| self.at.get(p)).flatten().map(|(k, s)| (k, *s)).collect();
        let of = |s: Severity| on.values().filter(|x| **x == s).count();
        let worst = on.values().min().copied()?;
        Some(Mark { worst, errors: of(Severity::Error), warnings: of(Severity::Warning), notes: of(Severity::Note) })
    }
}

/// What a row is, as its checks are looked for: the objects it stands for, or the PLC channel.
pub type Row = Vec<Place>;

/// The marks of the rows of one list.
#[derive(Debug, Default)]
pub struct RowMarks {
    rows: BTreeMap<Row, (BTreeSet<Place>, Option<Mark>)>,
    /// The rows on pages with checks and references off alone.
    off: BTreeSet<Row>,
    /// The rows that bring each object.
    with: BTreeMap<Place, BTreeSet<Row>>,
    /// The change of [`Marks`] they are of.
    seen: Option<u64>,
    /// How many rows were read, since the list was opened.
    read: u64,
}

impl RowMarks {
    /// Bring the marks of `rows` up to date. The rows whose mark is another than before.
    pub fn follow(&mut self, doc: &Document, marks: &Marks, rows: impl IntoIterator<Item = Row>) -> BTreeSet<Row> {
        let rows: BTreeSet<Row> = rows.into_iter().collect();
        let gone: Vec<Row> = self.rows.keys().filter(|r| !rows.contains(*r)).cloned().collect();
        gone.iter().for_each(|r| self.forget(r));
        let (mut again, mut count) = (BTreeSet::new(), BTreeSet::new());
        match self.seen.and_then(|seen| marks.since(seen)) {
            Some(changes) => {
                for c in changes {
                    again.extend(c.parts.iter().filter_map(|p| self.with.get(p)).flatten().cloned());
                    count.extend(c.checks.iter().filter_map(|p| self.with.get(p)).flatten().cloned());
                    if c.panel {
                        again.extend(rows.iter().filter(|r| r.iter().any(|a| matches!(a, Place::About(About::Enclosure(_))))).cloned());
                    }
                }
                again.extend(rows.into_iter().filter(|r| !self.rows.contains_key(r)));
            }
            None => again = rows,
        }
        self.seen = Some(marks.revision);
        count.retain(|r| !again.contains(r));
        let mut other = BTreeSet::new();
        for (row, whole) in again.into_iter().map(|r| (r, true)).chain(count.into_iter().map(|r| (r, false))) {
            self.read += 1;
            let was = (self.rows.get(&row).and_then(|(_, m)| *m), self.off.contains(&row));
            if whole {
                self.forget(&row);
                let brings: BTreeSet<Place> = row.iter().flat_map(|a| parts(doc, *a)).collect();
                for p in &brings {
                    self.with.entry(*p).or_default().insert(row.clone());
                }
                self.rows.insert(row.clone(), (brings, None));
                if marks.off(doc, &row) {
                    self.off.insert(row.clone());
                }
            }
            let Some((brings, mark)) = self.rows.get_mut(&row) else { continue };
            *mark = marks.mark(brings);
            if (*mark, self.off.contains(&row)) != was {
                other.insert(row);
            }
        }
        other
    }

    fn forget(&mut self, row: &Row) {
        self.off.remove(row);
        for p in self.rows.remove(row).into_iter().flat_map(|(brings, _)| brings) {
            if let Some(with) = self.with.get_mut(&p) {
                with.remove(row);
                if with.is_empty() {
                    self.with.remove(&p);
                }
            }
        }
    }

    /// The mark of `row`; `None` when it has no check.
    pub fn of(&self, row: &[Place]) -> Option<Mark> {
        self.rows.get(row).and_then(|(_, m)| *m)
    }

    /// Whether the checks look at `row`: not when all it is of is on pages with checks and references off.
    pub fn looked_at(&self, row: &[Place]) -> bool {
        !self.off.contains(row)
    }

    /// How many rows were read, since the list was opened.
    pub fn read(&self) -> u64 {
        self.read
    }
}
