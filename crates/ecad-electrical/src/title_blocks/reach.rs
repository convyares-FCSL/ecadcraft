//! What a change reaches through the pages' frames.

use ecad_model::document::sheet;
use ecad_model::objects::title_block::TitleBlockLayout;
use ecad_model::{Document, PageId};

/// What an op can change of the pages' grids and keep-out strips through their frames:
/// what the kept references and place indexes must follow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reach {
    /// Not a frame op: the index's own rules apply.
    NotFrame,
    /// A frame op that changes no page's sheet, margins or block height (a weight, a colour, a
    /// field moved): nothing to follow.
    Unchanged,
    /// The pages whose grid or keep-out may change.
    Pages(std::collections::BTreeSet<PageId>),
    /// Any page (the project's or the standard's frame choice, a standard switched).
    Wide,
}

/// What a frame record sets that the grid and the keep-out read: its sheet, its margins and its
/// block's heights, with the width below which the narrower arrangement is used.
type Geometry = (Option<ecad_model::objects::styles::frame::FrameSheet>, Option<ecad_model::objects::styles::frame::FrameMargins>, Vec<Option<u64>>);

fn geometry(r: Option<&ecad_model::StyleRecord>) -> Option<Geometry> {
    let f = r?.body.frame()?;
    let heights = |b: &TitleBlockLayout| {
        let below = b.narrow.as_ref().map(|n| n.below.to_bits());
        b.arrangements().map(|a| a.height().map(f64::to_bits)).chain([below]).collect()
    };
    Some((f.sheet, f.margins, f.title_block.as_ref().map(heights).unwrap_or_default()))
}

/// What `effect` reaches through the frames (see [`Reach`]). `doc` is the state the effect applies
/// to or came from; callers that see both states call it with each. Bounded: a frame record's
/// change walks the pages once.
pub(crate) fn frame_reach_of(doc: &Document, effect: &ecad_model::document::effect::Effect<'_>) -> Reach {
    use ecad_model::ObjectRef;
    use ecad_model::document::effect::Effect;
    match effect {
        Effect::Prop { object: ObjectRef::Page(p), key, .. } if key.raw == sheet::FRAME_STYLE_KEY => Reach::Pages([*p].into()),
        Effect::Page { id, before: Some(before), after: Some(after), index_before: None, index_after: None }
            if before.title_block != after.title_block || before.page_type != after.page_type =>
        {
            Reach::Pages([*id].into())
        }
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if key.raw == sheet::FRAME_STYLE_KEY => Reach::Wide,
        Effect::Standard { changed: true } => Reach::Wide,
        Effect::Style { catalogue, id, before, after, .. } if *catalogue == sheet::FRAME_CATALOGUE => {
            match (geometry(*before), geometry(*after)) {
                (Some(a), Some(b)) if a == b => Reach::Unchanged,
                // A frame made or deleted: a choice naming it starts or stops resolving.
                (None, _) | (_, None) => Reach::Wide,
                // Every frame with no block of its own takes the sheet's.
                _ if **id == ecad_model::StyleRef::Builtin("sheet".to_string()) => Reach::Wide,
                _ => Reach::Pages(
                    doc.page_order()
                        .iter()
                        .copied()
                        .filter(|p| sheet::frame_style(doc, *p) == **id || sheet::title_block_style(doc, *p) == **id)
                        .collect(),
                ),
            }
        }
        Effect::Page { .. }
        | Effect::Layer { .. }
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
        | Effect::DeviceLink { .. } => Reach::NotFrame,
    }
}
