//! The Checks list's view (`ChecksView`): the kept [`Checks`], built on first
//! show and then kept from each commit's effects.
//!
//! # Update map
//! Before the commit, on the state before, and after it, on the state after: the subjects each
//! effect names ([`crate::checks::Scope::note`]: nets, wires, routes, connection points, devices,
//! cables, the style, title block and project rows, and whether the pages with checks off may
//! change). The update re-checks what was noted ([`Checks::update`]); a numbering or potentials
//! setting, or a change to the pages with checks off, rebuilds the list. The rating rows follow the
//! rating results' view ([`RatingView`]), updated in the stage before and passed in [`Inputs`]; the
//! Power and Heat rows the load tree's view ([`PowerView`]), passed the same way.
//! The cover's rows follow the cover when the generated pages' view reports it changed
//! ([`ChecksView::set_cover`]). The outcome is empty: the Checks panel reads the list's revision.
//! Every other effect changes nothing. Until first show the view is not kept and notes nothing.

use ecad_model::Document;
use ecad_model::document::effect::{AreaSet, Effect};
use ecad_model::document::view::{DerivedView, NoteCx, Outcome, ViewScope};

use crate::checks::Scope;
use crate::checks::kept::Checks;
use crate::circuits::kept::Kept;
use crate::circuits::load_tree::LoadTree;
use crate::circuits::power_view::PowerView;
use crate::circuits::view::RatingView;
use crate::views::Inputs;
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
    pub fn build(doc: &Document, tol: f64, m: &dyn Look, registry: &ecad_model::registry::data::Registry, rating: &Kept, power: &LoadTree) -> Self {
        ChecksView { model: Checks::build_with(doc, tol, m, registry, rating, power), tol }
    }

    /// The kept list.
    pub fn model(&self) -> &Checks {
        &self.model
    }

    /// The kept list, to mark it or read what moved since ([`Checks::mark`]).
    pub fn model_mut(&mut self) -> &mut Checks {
        &mut self.model
    }

    /// The cover's rows again: the cover changed, or a cover page came or went.
    pub fn set_cover(&mut self, doc: &Document, m: &dyn Look) {
        self.model.set_cover(doc, m);
    }

    /// Which pictures are lost, as the engine found.
    pub fn set_lost_images(&mut self, doc: &Document, lost: &std::sync::Arc<crate::checks::images::LostImages>) {
        self.model.set_lost_images(doc, lost);
    }

    /// The end of the Before phase: the view was kept then.
    pub fn close_before(&self, scope: &mut ChecksScope) {
        scope.begun = true;
    }
}

/// What a commit could change in the list: noted on both states.
#[derive(Debug, Default)]
pub struct ChecksScope {
    scope: Scope,
    /// The Before phase was closed ([`ChecksView::close_before`]): the view was kept then.
    begun: bool,
}

impl ViewScope for ChecksScope {
    fn is_empty(&self) -> bool {
        !self.begun
    }

    /// A numbering or potentials setting, or the pages with checks off: the list is built again.
    fn is_all(&self) -> bool {
        self.scope.is_all()
    }
}

impl<'i> DerivedView<Inputs<'i>> for ChecksView {
    type Scope = ChecksScope;
    const NAME: &'static str = "checks";
    const AREAS: AreaSet = AreaSet::ALL;

    fn note(&self, cx: &NoteCx<'_>, effect: &Effect<'_>, scope: &mut ChecksScope) {
        scope.scope.note(cx.doc, effect);
    }

    fn update(&mut self, doc: &Document, scope: ChecksScope, cx: &Inputs<'i>) -> Outcome {
        let ChecksScope { scope, begun } = scope;
        // `Views` keeps the rating and power views whenever it keeps this one; updated without
        // them, the list follows no rating results and an empty load tree.
        let (lone_rating, lone_power);
        let rating = match cx.rating {
            Some(r) => r,
            None => {
                lone_rating = RatingView::default();
                &lone_rating
            }
        };
        let power = match cx.power {
            Some(p) => p,
            None => {
                lone_power = PowerView::default();
                &lone_power
            }
        };
        if begun {
            self.model.update(doc, scope, self.tol, &*cx.engine.look, cx.engine.registry, rating, power);
        }
        Outcome::default()
    }

    fn verify(&self, _doc: &Document, _cx: &Inputs<'i>) -> Option<String> {
        None
    }
}
