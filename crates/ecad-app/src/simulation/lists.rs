//! What is on **Operate** and on **Watch**, and what of a trial a person keeps for a project.
//!
//! # Semantics
//! - A list holds only what a person put there, in their order, before the circuit runs or while it does. It is the same on every page.
//! - It is kept for the project as the window's own state, by the ids of the project, so that it finds its things again after a rename. A
//!   thing the drawing has no more is left out, and kept.
//! - How a trial is set up, the rows of the graph and the time it shows, the speed, the step, what the page shows and the PLC it can be joined to are kept the same way.
//!   Of this only the setup can be in the project's file, where a person adds it ([`super::in_project`]).

use std::collections::BTreeSet;
use std::sync::Arc;

use ecad_engine::simulation::Shows;
use ecad_engine::simulation::graph::GraphRow;
use ecad_engine::simulation::things::Kept;
use ecad_model::{PageId, Pt};
use ecad_simulation::model::Thing;
use ecad_simulation::page::Symbol;
use ecad_simulation::setup::Setup;
use serde::{Deserialize, Deserializer, Serialize};

use super::graph_time::{TimeShown, time_or_usual};
use super::manage::Reading;
use crate::plc_link::kept::Kept as PlcKept;
use crate::shell::app::App;

/// What a person keeps for the trials of one project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    /// What a person gives beside the drawing, for every trial and test: the supply among it.
    #[serde(skip_serializing_if = "Setup::is_usual", deserialize_with = "setup_or_usual")]
    pub setup: Setup,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub operate: Vec<Kept>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub watch: Vec<Kept>,
    /// The rows of the graph, from the top down.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub graph: Vec<GraphRow>,
    /// How much time the graph shows, where that is not the usual.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "time_or_usual")]
    pub graph_time: Option<TimeShown>,
    /// Times as fast as real time, where it is not that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    /// The milliseconds of a single step, where they are not the usual ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_ms: Option<u32>,
    /// What the page shows, where that is not all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shows: Option<Shows>,
    /// The PLC the trials can be joined to: its address, the person's yes to it, and scales.
    #[serde(skip_serializing_if = "is_no_plc", deserialize_with = "plc_or_none")]
    pub plc: PlcKept,
}

fn is_no_plc(plc: &PlcKept) -> bool {
    *plc == PlcKept::default()
}

/// An address that is not understood any more is none, and nothing is approved then.
fn plc_or_none<'de, D: Deserializer<'de>>(from: D) -> Result<PlcKept, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(from)?).unwrap_or_default())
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

    pub(crate) fn of(&self, list: List) -> &Vec<Kept> {
        match list {
            List::Operate => &self.operate,
            List::Watch => &self.watch,
        }
    }

    pub(crate) fn of_mut(&mut self, list: List) -> &mut Vec<Kept> {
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
    /// The number of its page, where that is not the one shown.
    pub(crate) page: Option<String>,
}

/// What the rows were read for: the trial by its count, or the drawing while none runs.
type Of = (Result<u64, Option<Arc<Reading>>>, Option<PageId>, View);

/// The rows of both lists.
#[derive(Default)]
pub(crate) struct Lists {
    of: Option<Of>,
    operate: Vec<Row>,
    watch: Vec<Row>,
}

impl Lists {
    pub(crate) fn of(&self, list: List) -> &[Row] {
        match list {
            List::Operate => &self.operate,
            List::Watch => &self.watch,
        }
    }
}

fn is_same(a: &Of, b: &Of) -> bool {
    let circuit = match (&a.0, &b.0) {
        (Ok(a), Ok(b)) => a == b,
        (Err(Some(a)), Err(Some(b))) => Arc::ptr_eq(a, b),
        (Err(None), Err(None)) => true,
        (Ok(_) | Err(_), Ok(_) | Err(_)) => false,
    };
    circuit && a.1 == b.1 && a.2 == b.2
}

impl App {
    /// Reads the rows of both lists again, where the circuit, the page shown or the lists changed.
    pub(super) fn read_lists(&mut self) {
        let circuit = if self.simulation.is_on { Ok(self.simulation.serial) } else { Err(self.drawn()) };
        let page = self.panel.active;
        let of: Of = (circuit, page, self.simulation_view());
        if self.simulation.lists.of.as_ref().is_some_and(|was| is_same(was, &of)) {
            return;
        }
        let read = self.circuit(|p, t| {
            [List::Operate, List::Watch].map(|list| {
                let row = |kept: &Kept| {
                    let thing = t.thing_of(kept)?;
                    let elsewhere = p.trial_place(t, thing, page).map(|(on, _)| on).filter(|on| Some(*on) != page);
                    let number = elsewhere.map(|on| ecad_model::document::book::page_number(p.ledger.document(), on));
                    Some(Row { thing, kept: kept.clone(), name: t.name(thing), words: p.trial_words(t, thing), page: number })
                };
                of.2.of(list).iter().filter_map(row).collect::<Vec<Row>>()
            })
        });
        // Else the project is busy: they are read in the next frame.
        if let Some([operate, watch]) = read {
            self.simulation.lists = Lists { of: Some(of), operate, watch };
        }
    }

    /// Puts `things` on a list, each once, or takes them off.
    pub(super) fn put_on_list(&mut self, things: &[Thing], list: List, is_on: bool) {
        let kept = self.circuit(|_, t| things.iter().filter_map(|thing| t.kept(*thing)).collect::<Vec<Kept>>()).unwrap_or_default();
        self.keep_simulation_view(|v| {
            let own = v.of_mut(list);
            own.retain(|k| is_on || !kept.contains(k));
            for k in kept.into_iter().filter(|_| is_on) {
                if !own.contains(&k) {
                    own.push(k);
                }
            }
        });
        self.read_lists();
    }

    /// Puts on a list what the page shown has for it: on Operate what is worked, on Watch what answers.
    pub(super) fn put_page_on_list(&mut self, list: List) {
        let Some(picture) = self.panel.active.and_then(|page| self.circuit_picture(page)) else { return };
        let is_for = |(thing, control, answers): (Thing, bool, bool)| match list {
            List::Operate => control.then_some(thing),
            List::Watch => answers.then_some(thing),
        };
        let all = things_of(&picture.symbols);
        let read = self.circuit(|_, t| all.iter().map(|x| (*x, t.control(*x).is_some(), t.answers(*x))).collect::<Vec<_>>());
        let things: Vec<Thing> = read.unwrap_or_default().into_iter().filter_map(is_for).collect();
        self.put_on_list(&things, list, true);
    }
}

/// What `symbols` draw, from left to right and from the top down: each part, and each channel of a card.
pub(super) fn things_of(symbols: &[Symbol]) -> Vec<Thing> {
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
