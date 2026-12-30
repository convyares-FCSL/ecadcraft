//! What is kept beside the outcome of a test, so that it can be printed whenever a person likes: the test as it ran, what its things did over
//! time, and what was found, in every language a project prints in.
//!
//! # Semantics
//! - **The graph of a test** ([`KeptGraph`]) has the rows the person had on the graph, else a row for each thing its steps are about: what a
//!   check looks at, else what says most of the thing. A row whose thing the circuit does not have is no row.
//! - **It stays small.** A row with more changes than there is room for is drawn coarser ([`thinned`]): the least and the most of each stretch
//!   stay, so that no pulse is lost, and the graph says so ([`KeptGraph::is_coarser`]). What is left out is said too.
//! - An outcome read from a file has English texts alone. What a page needs of them in the project's language is written here when the test is
//!   over.

use ecad_electrical::checks::{Fill, Sentence};
use ecad_electrical::circuits::simulation::model::{Names, Thing};
use ecad_electrical::circuits::simulation::record::{Change, Record, Shown, shown_of};
use ecad_electrical::circuits::simulation::run::Run;
use ecad_electrical::circuits::simulation::script::{Expect, Measure, Outcome, Script, Step};
use ecad_electrical::language::{Language, Prints};
use serde::{Deserialize, Serialize};

use super::graph::GraphRow;

/// The most rows a graph has that is kept.
const MOST_ROWS: usize = 40;
/// The most changes kept of all graphs of one run together, and the least each row of them has.
const MOST_CHANGES: usize = 16_000;
const LEAST_CHANGES: usize = 80;

/// What is kept beside an outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Beside {
    /// The text of the test as it ran, with the settings under its own setup.
    script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<KeptGraph>,
    /// Of the step that failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<Found>,
    /// What each notice of the outcome says, in their order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<InEach>,
}

/// A text in every language a project prints in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InEach {
    en: String,
    fr: String,
    de: String,
}

impl InEach {
    fn of(sentence: &Sentence) -> InEach {
        let [en, fr, de] = [Language::English, Language::French, Language::German].map(|language| language.said(sentence));
        InEach { en, fr, de }
    }

    pub fn get(&self, language: Language) -> &str {
        match language {
            Language::English => &self.en,
            Language::French => &self.fr,
            Language::German => &self.de,
        }
    }
}

/// Why a step failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Found {
    /// A check: how the thing stood, and how long after the step began, or after it came true.
    Stood { how: InEach, after_ms: Option<u64> },
    /// It could not be done, or took too long.
    Refused(InEach),
}

impl Found {
    fn of(why: &Sentence) -> Found {
        let value = |name: &str| why.values().iter().find(|(own, _)| *own == name).map(|(_, value)| value);
        let after_ms =
            ["after_ms", "within_ms"].into_iter().find_map(|name| if let Fill::Number(ms, _) = value(name)? { Some(*ms as u64) } else { None });
        match value("found") {
            Some(Fill::Said(how)) => Found::Stood { how: InEach::of(how), after_ms },
            Some(_) | None => Found::Refused(InEach::of(why)),
        }
    }
}

/// What the rows of a graph did in a test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptGraph {
    pub rows: Vec<KeptRow>,
    /// When the test was over.
    pub until_ms: u64,
    /// How many more things there were to show.
    #[serde(default, skip_serializing_if = "is_none")]
    pub left_out: usize,
}

fn is_none(count: &usize) -> bool {
    *count == 0
}

/// One row of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptRow {
    pub name: String,
    /// `None`: whether it was on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure: Option<Measure>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// When it changed, and to what. `None`: it was not known.
    changes: Vec<(u64, Option<f64>)>,
    /// It was coarser made than it came.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_coarser: bool,
}

impl KeptRow {
    pub fn shown(&self) -> Shown {
        self.figure.map_or(Shown::OnOff, Shown::Figure)
    }

    pub fn changes(&self) -> Vec<Change> {
        self.changes.iter().map(|(at_ms, is)| Change { at_ms: *at_ms, is: *is, at_least: false }).collect()
    }
}

impl KeptGraph {
    /// Whether a row of it is coarser than what happened.
    pub fn is_coarser(&self) -> bool {
        self.rows.iter().any(|row| row.is_coarser)
    }

    /// When the first of its rows begins, where that is not the beginning of the test: what was before is not kept.
    pub fn from_ms(&self) -> Option<u64> {
        self.rows.iter().filter_map(|row| Some(row.changes.first()?.0)).max().filter(|ms| *ms > 0)
    }
}

/// Of `changes` at most about `most`: the first, the least, the most and the last of each stretch of time, and one that is not known.
pub fn thinned(changes: &[(u64, Option<f64>)], most: usize) -> Vec<(u64, Option<f64>)> {
    let (Some(first), Some(last)) = (changes.first(), changes.last()) else { return Vec::new() };
    if changes.len() <= most {
        return changes.to_vec();
    }
    let stretches = (most / 5).max(1) as u64;
    let wide = ((last.0 - first.0) / stretches + 1).max(1);
    let mut out = Vec::new();
    for group in changes.chunk_by(|a, b| (a.0 - first.0) / wide == (b.0 - first.0) / wide) {
        let known = || group.iter().enumerate().filter_map(|(i, (_, is))| Some((i, (*is)?)));
        let least = known().min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
        let highest = known().max_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i);
        let unknown = group.iter().position(|(_, is)| is.is_none());
        let mut places: Vec<usize> = [Some(0), least, highest, unknown, group.len().checked_sub(1)].into_iter().flatten().collect();
        places.sort_unstable();
        places.dedup();
        out.extend(places.into_iter().filter_map(|i| group.get(i)).copied());
    }
    out
}

/// Records a test while it runs, for its graph.
#[derive(Debug)]
pub(super) struct Follow {
    script: Script,
    record: Record,
    left_out: usize,
}

impl Follow {
    /// `script`, that is about to begin on `run`. `rows`: those the person has on the graph.
    pub(super) fn new(script: Script, run: &Run, names: &dyn Names, rows: &[GraphRow]) -> Follow {
        let mut of: Vec<(Thing, Shown)> = Vec::new();
        for row in rows.iter().filter_map(|row| Some((names.with_id(&row.thing)?, row.shown()))) {
            if shown_of(run, row.0).contains(&row.1) && !of.contains(&row) {
                of.push(row);
            }
        }
        if of.is_empty() {
            for step in script.steps.iter().map(|noted| &noted.step) {
                let Some(thing) = step.what().and_then(|what| what.thing(names).ok()) else { continue };
                let can = shown_of(run, thing);
                let shown = asked(step).filter(|shown| can.contains(shown)).or_else(|| can.first().copied());
                if let Some(row) = shown.map(|shown| (thing, shown)).filter(|row| !of.contains(row)) {
                    of.push(row);
                }
            }
        }
        let mut record = Record::new();
        for (thing, shown) in of.iter().take(MOST_ROWS) {
            record.add(run, names, *thing, Some(*shown));
        }
        Follow { script, record, left_out: of.len().saturating_sub(MOST_ROWS) }
    }

    pub(super) fn take(&mut self, run: &Run) {
        self.record.take(run);
    }

    /// What is kept beside `outcome`, that is one of `of` in the run.
    pub(super) fn beside(&self, outcome: &Outcome, of: usize) -> Beside {
        let until_ms = self.record.now_ms();
        let most = (MOST_CHANGES / of.max(1) / self.record.rows().len().max(1)).max(LEAST_CHANGES);
        let rows = self.record.rows().iter().map(|row| {
            let all: Vec<_> = row.between(0, until_ms).into_iter().map(|c| (c.at_ms, c.is)).collect();
            let changes = thinned(&all, most);
            let figure = if let Shown::Figure(of) = row.shown { Some(of) } else { None };
            KeptRow { name: row.name.clone(), figure, unit: row.unit.clone(), is_coarser: changes.len() < all.len(), changes }
        });
        let rows: Vec<KeptRow> = rows.collect();
        let failed = outcome.steps.iter().find(|step| step.ok == Some(false));
        Beside {
            script: self.script.to_json().unwrap_or_default(),
            graph: (!rows.is_empty()).then_some(KeptGraph { rows, until_ms, left_out: self.left_out }),
            found: failed.and_then(|step| step.found_said.sentence()).map(Found::of),
            notices: outcome.notices.iter().filter_map(|told| told.said.sentence()).map(InEach::of).collect(),
        }
    }
}

/// What the check `step` looks at.
fn asked(step: &Step) -> Option<Shown> {
    match step {
        Step::Check(check) => match check.expect {
            Expect::Above { of, .. } | Expect::Below { of, .. } => Some(Shown::Figure(of)),
            Expect::Is(_) => None,
        },
        Step::Do { .. } | Step::Wait { .. } => None,
    }
}

impl Beside {
    /// The test as it ran.
    pub fn script(&self) -> Option<Script> {
        Script::from_json(&self.script).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_made_coarser_keeps_every_pulse_and_what_is_not_known() {
        let mut all: Vec<(u64, Option<f64>)> = (0..5_000).map(|i| (i * 5, Some(1.0))).collect();
        (all[1_234].1, all[3_000].1, all[4_400].1) = (Some(9.0), Some(-3.0), None);
        let few = thinned(&all, 200);
        assert!(few.len() <= 250, "{}", few.len());
        for i in [0, 1_234, 3_000, 4_400, 4_999] {
            assert!(few.contains(&all[i]), "{:?}", all[i]);
        }
        assert!(few.is_sorted_by_key(|(ms, _)| *ms));
        assert_eq!(thinned(&all, 5_000), all);
    }
}
