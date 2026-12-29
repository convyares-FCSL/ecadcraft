//! What is on **Operate** and on **Watch**, and what of a trial a person keeps for a project.
//!
//! # Semantics
//! - Until a person changes a list it follows the page shown: **Operate** has what is worked there, **Watch** what answers.
//! - A list a person changed is theirs: it stays as it is on every page, and is kept for the project as the window's own state, by the
//!   ids of the project, so that it finds its things again after a rename. A thing the drawing has no more is left out, and kept.
//! - How a trial is set up, the rows of the graph, the speed, the step and what the page shows are kept the same way. Nothing of this is ever
//!   in the project's file.

use std::collections::BTreeSet;

use ecad_electrical::circuits::simulation::model::Thing;
use ecad_electrical::circuits::simulation::page::Symbol;
use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_engine::Project;
use ecad_engine::simulation::Shows;
use ecad_engine::simulation::graph::GraphRow;
use ecad_engine::simulation::things::Kept;
use ecad_model::{PageId, Pt};
use serde::{Deserialize, Deserializer, Serialize};

/// What a person keeps for the trials of one project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// What a person gives beside the drawing, for every trial and test: the supply among it.
    #[serde(skip_serializing_if = "Setup::is_usual", deserialize_with = "setup_or_usual")]
    pub setup: Setup,
    /// Their own lists; `None` while a list follows the page shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operate: Option<Vec<Kept>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watch: Option<Vec<Kept>>,
    /// The rows of the graph, from the top down.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub graph: Vec<GraphRow>,
    /// Times as fast as real time, where it is not that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    /// The milliseconds of a single step, where they are not the usual ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_ms: Option<u32>,
    /// What the page shows, where that is not all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shows: Option<Shows>,
}

/// A setup that is not understood any more is as if none was given: the rest of what is kept stays.
fn setup_or_usual<'de, D: Deserializer<'de>>(from: D) -> Result<Setup, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(from)?).unwrap_or_default())
}

/// The two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum List {
    Operate,
    Watch,
}

impl View {
    /// Whether nothing is kept.
    pub fn is_empty(&self) -> bool {
        *self == View::default()
    }

    pub(crate) fn own(&self, list: List) -> Option<&Vec<Kept>> {
        match list {
            List::Operate => self.operate.as_ref(),
            List::Watch => self.watch.as_ref(),
        }
    }

    pub(crate) fn own_mut(&mut self, list: List) -> &mut Option<Vec<Kept>> {
        match list {
            List::Operate => &mut self.operate,
            List::Watch => &mut self.watch,
        }
    }
}

/// A row of a list: its thing, with its name and what it does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) thing: Thing,
    pub(crate) kept: Kept,
    pub(crate) name: String,
    pub(crate) words: String,
}

/// The rows of both lists, and what they were read for.
#[derive(Debug, Default)]
pub(crate) struct Lists {
    key: Option<(u64, Option<PageId>, View)>,
    pub(crate) operate: Vec<Row>,
    pub(crate) watch: Vec<Row>,
}

impl Lists {
    /// The rows for `page`, read again when the trial (`serial`), the page or the person's own lists changed.
    pub(crate) fn refresh(&mut self, p: &mut Project, serial: u64, page: Option<PageId>, view: &View) {
        if self.key.as_ref().is_some_and(|(s, on, v)| (*s, *on) == (serial, page) && v == view) {
            return;
        }
        let drawn = page.and_then(|page| p.trial_picture(page)).map(|picture| things_of(&picture.symbols)).unwrap_or_default();
        let rows = |list: List| -> Vec<Row> {
            let Some(trial) = p.trial() else { return Vec::new() };
            let things: Vec<Thing> = match view.own(list) {
                Some(own) => own.iter().filter_map(|kept| trial.thing_of(kept)).collect(),
                None => {
                    let has = |thing: &Thing| match list {
                        List::Operate => trial.control(*thing).is_some(),
                        List::Watch => trial.answers(*thing),
                    };
                    drawn.iter().copied().filter(has).collect()
                }
            };
            let row = |thing: Thing| Some(Row { thing, kept: trial.kept(thing)?, name: trial.name(thing), words: p.trial_words(thing) });
            things.into_iter().filter_map(row).collect()
        };
        (self.operate, self.watch) = (rows(List::Operate), rows(List::Watch));
        self.key = Some((serial, page, view.clone()));
    }

    pub(crate) fn of(&self, list: List) -> &[Row] {
        match list {
            List::Operate => &self.operate,
            List::Watch => &self.watch,
        }
    }
}

/// What `symbols` draw that is worked or watched, from left to right and from the top down: each part, and each channel of a card.
fn things_of(symbols: &[Symbol]) -> Vec<Thing> {
    let mut all: Vec<(Pt, Thing)> = Vec::new();
    for s in symbols {
        all.push((Pt::new(s.at.lo.x, s.at.hi.y), Thing::Part(s.part)));
        all.extend(s.channels.iter().map(|c| {
            let thing = if c.output { Thing::Output(s.part, c.number) } else { Thing::Input(s.part, c.number) };
            (c.at, thing)
        }));
    }
    all.sort_by(|(a, x), (b, y)| a.x.total_cmp(&b.x).then(b.y.total_cmp(&a.y)).then(x.cmp(y)));
    let mut said = BTreeSet::new();
    all.into_iter().map(|(_, t)| t).filter(|t| said.insert(*t)).collect()
}
