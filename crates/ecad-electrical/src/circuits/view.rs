//! The rating results' view (`RatingView`): the kept [`Kept`], built on first show (the Wires and
//! Cables tabs, or the Checks list, whose rating rows read it) and then kept from each commit's
//! effects.
//!
//! # Update map
//! On the state before each commit and on the state after it: what each effect reaches ([`Touch::note`]), put together until
//! the results are caught up with ([`crate::views::Views::catch_up`]), after the command. That is evaluated again then, and
//! the wires and cables on every net whose current from Power changed (the load tree's view, caught up first)
//! ([`Kept::update`]); [`Kept::last`] and [`RatingView::reached`] tell the Checks list which rating rows to work out again.

use ecad_model::Document;

use super::kept::{Kept, Touch};
use super::power_view::PowerView;

/// The kept rating results, and whether the last commit reached them.
#[derive(Debug, Default)]
pub struct RatingView {
    kept: Kept,
    reached: bool,
}

impl RatingView {
    /// Every result, from scratch (first show), with the current from Power of the kept load tree.
    pub fn build(doc: &Document, power: &super::power_view::PowerView) -> Self {
        RatingView { kept: Kept::build_with(doc, power.loads().clone()), reached: false }
    }

    /// The kept results.
    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    /// Whether the last update's ops reached anything here (the Checks list then works out its
    /// count rows again, even when no result changed).
    pub fn reached(&self) -> bool {
        self.reached
    }

    /// Let go of the currents of the load tree, before it is updated ([`Kept::let_go_of_currents`]).
    pub(crate) fn let_go_of_currents(&mut self) {
        self.kept.let_go_of_currents();
    }

    /// Evaluate what `touch` reaches again on `doc`, with the currents of `power` and what its last update changed of them.
    pub(crate) fn update(&mut self, doc: &Document, touch: &Touch, power: &PowerView) {
        let changed = self.kept.update(doc, touch, Some(power));
        self.reached = touch.any() || !changed.is_empty();
    }
}
