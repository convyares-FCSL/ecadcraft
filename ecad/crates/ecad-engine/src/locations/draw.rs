//! The engine half of [`crate::locations`]: box labels as text entities, box outlines in their
//! location style, and the box line types in a drawing.

use ecad_model::{Document, ItemId, PageId, Subject};

use crate::styles::draw::DrawApply as _;
use {ecad_electrical::locations::LAYER, ecad_electrical::locations::LINETYPE, ecad_electrical::locations::boxes_on};

/// A box label as an entity on [`LAYER`], justified and turned as drawn, in the location label style of `draw`.
pub(crate) fn label_entity(
    draw: &crate::styles::draw::DrawStyles, l: &ecad_electrical::locations::BoxLabelText, handle: cadcraft_engine::doc::Handle,
) -> cadcraft_engine::doc::Entity {
    use ecad_model::look::TextKind;
    let h = draw.style(TextKind::LocationLabel).height;
    let mut e = crate::devices::draw::text_entity_with(
        &l.text,
        l.at,
        h,
        crate::convert::engine_halign(l.halign),
        crate::convert::engine_valign(l.valign),
        handle,
        LAYER,
    );
    if let cadcraft_engine::doc::EntityKind::Text(t) = &mut e.kind {
        t.rotation = l.rotation.radians();
    }
    draw.apply(&mut e, TextKind::LocationLabel);
    e
}

/// A box label in its box's label style when that is not the
/// location text kind's own style: the style's height, weight and colour.
pub(crate) fn styled_label_entity(
    doc: &Document, draw: &crate::styles::draw::DrawStyles, l: &ecad_electrical::locations::BoxLabelText, handle: cadcraft_engine::doc::Handle,
) -> cadcraft_engine::doc::Entity {
    use ecad_model::look::TextKind;
    let mut e = label_entity(draw, l, handle);
    let Some(c) = doc.representations().get(&l.rep).and_then(|r| match r.subject {
        Subject::Aid(a) => Some(a),
        _ => None,
    }) else {
        return e;
    };
    let label = ecad_drawing_style::catalogues::location::box_draw(doc, c).label_style;
    if label == ecad_drawing_style::text::style_of(doc, TextKind::LocationLabel, ecad_model::registry::Scope::project()) {
        return e;
    }
    // The label style as a whole (height, weight, font, colour), never a literal
    // style name; a font of its own is installed by the page (`install_family`).
    let own = ecad_drawing_style::text::own_style_of(doc, &label);
    if let cadcraft_engine::doc::EntityKind::Text(t) = &mut e.kind {
        t.height = own.style.height;
    }
    draw.apply_own(&mut e, TextKind::LocationLabel, &own);
    e
}

/// Draw the outlines of `page`'s boxes in their location style
/// (line type, weight and colour on `sheet`) instead of the stored item style. `item_handle` finds
/// a box item's entity among `ents`.
pub(crate) fn style_boxes(
    doc: &Document, page: PageId, ents: &mut [cadcraft_engine::doc::Entity], item_handle: impl Fn(ItemId) -> Option<cadcraft_engine::doc::Handle>,
    sheet: &ecad_model::palette::Sheet,
) {
    let boxes = boxes_on(doc, page);
    if boxes.is_empty() {
        return;
    }
    let index: std::collections::HashMap<cadcraft_engine::doc::Handle, usize> = ents.iter().enumerate().map(|(i, e)| (e.handle, i)).collect();
    for b in boxes {
        let draw = ecad_drawing_style::catalogues::location::box_draw(doc, b.aid);
        let Some(e) = item_handle(b.item).and_then(|h| index.get(&h)).and_then(|i| ents.get_mut(*i)) else { continue };
        e.common.linetype = draw.linetype.into();
        e.common.lineweight = cadcraft_engine::doc::Lineweight::Mm100(u16::try_from(draw.lineweight).unwrap_or(25));
        if let Some(rgb) = crate::cables::draw::colour_rgb(&draw.colour, sheet) {
            e.common.color = cadcraft_engine::doc::color::Color::True(rgb);
        }
    }
}

/// Load ECAD's own linetypes into `d` when they are missing: the fine dashed and dash-dot that wire and location box
/// styles draw, and the busbar runs' short dashes; and [`LINETYPE`] (a jumper bar's pieces) and the library dash-dot (a
/// panel view's centre lines) from CADCraft's standard linetypes.
pub(crate) fn add_linetype(d: &mut cadcraft_engine::doc::Drawing) {
    use cadcraft_engine::doc::Linetype;
    use ecad_model::palette::line::{DASHDOT, DASHDOT_DASH_MM, DASHDOT_GAP_MM, DASHED, DASHED_OFF_MM, DASHED_ON_MM};
    use ecad_model::palette::wire::{BUSBAR_DASH_OFF_MM, BUSBAR_DASH_ON_MM, BUSBAR_LINETYPE};
    let own = [
        Linetype::simple(BUSBAR_LINETYPE, "Busbar", &[BUSBAR_DASH_ON_MM, -BUSBAR_DASH_OFF_MM]),
        Linetype::simple(DASHED, "ECAD dashed", &[DASHED_ON_MM, -DASHED_OFF_MM]),
        Linetype::simple(DASHDOT, "ECAD dash-dot", &[DASHDOT_DASH_MM, -DASHDOT_GAP_MM, 0.0, -DASHDOT_GAP_MM]),
    ];
    for lt in own {
        if d.linetype(&lt.name).is_none() {
            d.linetypes.push(lt);
        }
    }
    for name in [LINETYPE, "DASHDOT"] {
        if d.linetype(name).is_some() {
            continue;
        }
        if let Some(lt) = cadcraft_engine::doc::library::standard_linetypes_for(d).into_iter().find(|l| l.name == name) {
            d.linetypes.push(lt);
        }
    }
}
