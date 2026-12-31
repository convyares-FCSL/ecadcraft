//! What the views read besides the document, and how each of them is told of a change.

use ecad_model::document::effect::Effect;
use ecad_model::document::view::{DerivedView, NoteCx};
use ecad_model::look::Look;
use std::sync::Arc;

/// What the engine supplies to the views: the text look, and any later
/// engine-made input. ecad-engine fills it in.
#[derive(Clone)]
pub struct EngineInputs {
    /// How a text is drawn on this machine, and how wide.
    pub look: Arc<dyn Look + Send + Sync>,
    /// Every crate's defaults and style catalogues.
    pub registry: &'static ecad_model::registry::data::Registry,
    /// The pictures whose bytes are lost, as far as the engine knows ([`crate::views::Views::set_lost_images`]).
    pub lost_images: Arc<crate::checks::images::LostImages>,
}

impl std::fmt::Debug for EngineInputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineInputs").finish_non_exhaustive()
    }
}

/// What a view's update reads besides the document: the engine's inputs and the outcomes of
/// earlier stages.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    pub engine: &'a EngineInputs,
    /// The page whose frame is kept (`FrameView`), if any.
    pub frame_page: Option<ecad_model::PageId>,
}

/// Note every effect of `cx.effects` for `view`, dropping a property write outside the view's
/// areas. A view that is not kept notes nothing.
pub fn note_view<V, Cx>(view: &V, cx: &NoteCx<'_>, scope: &mut V::Scope)
where
    V: DerivedView<Cx>,
    Cx: ?Sized,
{
    if !view.kept() {
        return;
    }
    for effect in cx.effects {
        if let Effect::Prop { key, .. } = effect
            && !V::AREAS.contains(key.area)
        {
            continue;
        }
        view.note(cx, effect, scope);
    }
}
