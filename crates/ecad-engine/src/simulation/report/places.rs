//! Where the things of a test are drawn, as the project writes a place.

use std::collections::BTreeMap;

use ecad_electrical::circuits::simulation::held::Held;
use ecad_electrical::circuits::simulation::model::Thing;
use ecad_model::connectivity::derive::place_on;
use ecad_model::document::book::page_number;
use ecad_model::document::sheet::Grid;

use crate::project::Project;
use crate::simulation::drawn::Drawn;

/// Where a thing is drawn, and what it does in the plant.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Spot {
    /// `3/C1`, in the style the project's references have.
    pub(super) text: String,
    pub(super) page: String,
    pub(super) column: String,
    pub(super) row: String,
    pub(super) words: String,
}

/// The places asked for so far.
pub(super) struct Places<'a> {
    project: &'a Project,
    drawn: &'a Drawn,
    known: BTreeMap<Thing, Option<Spot>>,
}

impl<'a> Places<'a> {
    pub(super) fn new(project: &'a Project, drawn: &'a Drawn) -> Places<'a> {
        Places { project, drawn, known: BTreeMap::new() }
    }

    pub(super) fn of(&mut self, what: &Held) -> Option<Spot> {
        self.thing(what.thing(self.drawn.names()).ok()?)
    }

    /// Of what is called `name`.
    pub(super) fn named(&mut self, name: &str) -> Option<Spot> {
        self.thing(self.drawn.names().find(name)?)
    }

    fn thing(&mut self, thing: Thing) -> Option<Spot> {
        if let Some(known) = self.known.get(&thing) {
            return known.clone();
        }
        let spot = self.found(thing);
        self.known.insert(thing, spot.clone());
        spot
    }

    fn found(&self, thing: Thing) -> Option<Spot> {
        let doc = self.project.ledger.document();
        let (page, at) = self.project.thing_place(self.drawn.rest(), thing)?;
        let place = place_on(&Grid::of(doc, page), &page_number(doc, page), at)?;
        Some(Spot {
            text: place.text(doc.settings().reference_style()),
            words: self.project.trial_words(self.drawn.rest(), thing),
            page: place.page,
            column: place.column_label,
            row: place.row_label,
        })
    }
}
