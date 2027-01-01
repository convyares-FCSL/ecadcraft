//! Which edits change the pages that are checked and whose references are followed: a page's type says whether it is.

use ecad_model::Document;

/// Whether `effect` changes which pages have checks and references off: a
/// page's type moved to or from such a type, such a page added or removed, a type record whose
/// `checks` changed. Looked up in `doc` (call it on the state before and after).
pub(crate) fn checks_changed(doc: &Document, effect: &ecad_model::document::effect::Effect<'_>) -> bool {
    use ecad_model::document::effect::Effect;
    let off = |page: &ecad_model::Page| !ecad_model::document::sheet::type_checks(doc, &ecad_model::document::sheet::page_type_of(doc, page));
    match effect {
        Effect::Page { before: Some(b), after: Some(a), index_before: None, index_after: None, .. } => {
            b.page_type != a.page_type && (off(b) || off(a))
        }
        // Added, removed, or both (a move).
        Effect::Page { before, after, .. } => before.is_some_and(off) || after.is_some_and(off),
        Effect::Style { catalogue: ecad_model::StyleCatalogue::Page, before, after, .. } => {
            let c = |r: Option<&ecad_model::StyleRecord>| r.and_then(|r| r.body.page()).and_then(|p| p.checks);
            c(*before) != c(*after)
        }
        Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Definition { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Style { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::Aid { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}
