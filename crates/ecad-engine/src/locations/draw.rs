//! The engine half of [`crate::locations`]: box labels as text entities, box outlines in their
//! location style, and the box line types in a drawing.

use ecad_model::{Document, ItemId, PageId, Subject};

use crate::styles::draw::DrawApply as _;
use {ecad_electrical::locations::LAYER, ecad_electrical::locations::LINETYPE, ecad_electrical::locations::boxes_on};

/// A box label as an entity on [`LAYER`], justified and turned as drawn, in the location label style of `draw`.
pub(crate) fn label_entity(
    draw: &crate::styles::draw::DrawStyles, l: &ecad_electrical::locations::BoxLabelText, handle: ecad_canvas::doc::Handle,
) -> ecad_canvas::doc::Entity {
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
    if let ecad_canvas::doc::EntityKind::Text(t) = &mut e.kind {
        t.rotation = l.rotation.radians();
    }
    draw.apply(&mut e, TextKind::LocationLabel);
    e
}

/// A box label in its box's label style when that is not the
/// location text kind's own style: the style's height, weight and colour.
pub(crate) fn styled_label_entity(
    doc: &Document, draw: &crate::styles::draw::DrawStyles, l: &ecad_electrical::locations::BoxLabelText, handle: ecad_canvas::doc::Handle,
) -> ecad_canvas::doc::Entity {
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
    if let ecad_canvas::doc::EntityKind::Text(t) = &mut e.kind {
        t.height = own.style.height;
    }
    draw.apply_own(&mut e, TextKind::LocationLabel, &own);
    e
}

/// Draw the outlines of `page`'s boxes in their location style
/// (line type, weight and colour on `sheet`) instead of the stored item style. `item_handle` finds
/// a box item's entity among `ents`.
pub(crate) fn style_boxes(
    doc: &Document, page: PageId, ents: &mut [ecad_canvas::doc::Entity], item_handle: impl Fn(ItemId) -> Option<ecad_canvas::doc::Handle>,
    sheet: &ecad_model::palette::Sheet,
) {
    let boxes = boxes_on(doc, page).into_iter().map(|b| (b.aid, b.item));
    let outlines = ecad_electrical::locations::outlines::outlines_on(doc, page).into_iter().map(|o| (o.aid, o.item));
    let boxes: Vec<(ecad_model::AidId, ItemId)> = boxes.chain(outlines).collect();
    if boxes.is_empty() {
        return;
    }
    let index: std::collections::HashMap<ecad_canvas::doc::Handle, usize> = ents.iter().enumerate().map(|(i, e)| (e.handle, i)).collect();
    for (aid, item) in boxes {
        let draw = ecad_drawing_style::catalogues::location::box_draw(doc, aid);
        let Some(e) = item_handle(item).and_then(|h| index.get(&h)).and_then(|i| ents.get_mut(*i)) else { continue };
        e.common.linetype = draw.linetype.into();
        e.common.lineweight = ecad_canvas::doc::Lineweight::Mm100(u16::try_from(draw.lineweight).unwrap_or(25));
        if let Some(rgb) = crate::cables::draw::colour_rgb(doc.colours(), &draw.colour, sheet) {
            e.common.color = ecad_canvas::doc::color::Color::True(rgb);
        }
    }
}

/// Load ECAD's own linetypes into `d`, as the libraries of `doc` have them: the fine dashed and dash-dot that wire and location box
/// styles and a panel layout page draw, and the busbar runs' short dashes; and [`LINETYPE`] (a jumper bar's pieces) from the
/// canvas's standard linetypes.
pub(crate) fn add_linetype(doc: &Document, d: &mut ecad_canvas::doc::Drawing) {
    use ecad_canvas::doc::Linetype;
    use ecad_electrical::styles::wire::dashes_of;
    use ecad_model::palette::line::{DASHDOT, DASHED};
    use ecad_model::palette::wire::BUSBAR_LINETYPE;
    let own = [(BUSBAR_LINETYPE, "Busbar"), (DASHED, "ECAD dashed"), (DASHDOT, "ECAD dash-dot")].into_iter().filter_map(|(name, says)| {
        let [dash, gap] = dashes_of(doc, name)?;
        let dot = if name == DASHDOT { &[dash, -gap, 0.0, -gap][..] } else { &[dash, -gap] };
        Some(Linetype::simple(name, says, dot))
    });
    for lt in own {
        match d.linetypes.iter_mut().find(|l| l.name == lt.name) {
            Some(held) => *held = lt,
            None => d.linetypes.push(lt),
        }
    }
    if d.linetype(LINETYPE).is_none()
        && let Some(lt) = ecad_canvas::doc::library::standard_linetypes_for(d).into_iter().find(|l| l.name == LINETYPE)
    {
        d.linetypes.push(lt);
    }
}
