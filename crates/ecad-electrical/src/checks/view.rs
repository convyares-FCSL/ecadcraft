//! The Checks list's view (`ChecksView`): the kept [`Checks`], built on first
//! show and then kept from each commit's effects.
//!
//! # Update map
//! On the state before each commit and on the state after it: the subjects its effects name ([`crate::checks::Scope::note`]).
//! They are put together until the list is caught up with ([`crate::views::Views::catch_up`]), after the command, and only
//! those are checked again ([`Checks::update`]); a numbering or potentials setting, or a change to the pages with checks
//! off, builds the list again. The rating rows follow the rating results ([`RatingView`]), the Power and Heat rows the load
//! tree ([`PowerView`]), both caught up just before, and the PLC rows the PLC model.
//! The rows about texts that print over something are read page by page after that ([`Checks::read_texts`]): the window reads a few
//! pages a frame, a command's reply all that are behind.
//! The rows about the generated pages are set when the reports are brought up to date ([`Checks::set_pages`]).

use ecad_model::Document;

use crate::checks::Scope;
use crate::checks::kept::Checks;
use crate::circuits::kept::Kept;
use crate::circuits::load_tree::LoadTree;
use crate::circuits::power_view::PowerView;
use crate::circuits::view::RatingView;
use crate::plc::kept::Plc;
use crate::views::EngineInputs;
use ecad_model::look::Look;

/// The kept Checks list, with the tolerance it was built with.
#[derive(Debug)]
pub struct ChecksView {
    model: Checks,
    tol: f64,
}

impl ChecksView {
    /// The whole list, from scratch (first show), with tolerance `tol`, text measured in `m` and the
    /// rating rows from the kept results `rating` and the Power and Heat rows from the load tree `power`.
    pub fn build(
        doc: &Document, tol: f64, m: &dyn Look, registry: &ecad_model::registry::data::Registry, rating: &Kept, power: &LoadTree, plc: &Plc,
    ) -> Self {
        ChecksView { model: Checks::build_with(doc, tol, m, registry, rating, power, plc), tol }
    }

    /// The kept list.
    pub fn model(&self) -> &Checks {
        &self.model
    }

    /// The kept list, to mark it or read what moved since ([`Checks::mark`]).
    pub fn model_mut(&mut self) -> &mut Checks {
        &mut self.model
    }

    /// Bring the rows about texts of at most `most` pages up to date; whether none is behind ([`Checks::read_texts`]).
    pub(crate) fn read_texts(&mut self, doc: &Document, engine: &EngineInputs, most: usize) -> bool {
        self.model.read_texts(doc, &*engine.look, most)
    }

    /// Which pictures are lost, as the engine found.
    pub fn set_lost_images(&mut self, doc: &Document, lost: &std::sync::Arc<crate::checks::images::LostImages>) {
        self.model.set_lost_images(doc, lost);
    }

    /// Check what `scope` names again on `doc`.
    pub(crate) fn update(&mut self, doc: &Document, scope: Scope, engine: &EngineInputs, rating: &RatingView, power: &PowerView, plc: &Plc) {
        self.model.update(doc, scope, self.tol, &*engine.look, engine.registry, rating, power, plc);
    }
}
