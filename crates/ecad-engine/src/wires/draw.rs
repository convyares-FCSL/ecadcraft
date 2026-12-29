//! The engine half of [`crate::wires`]: wire routes in their colours, line types and dashes,
//! conductor labels as text entities in the page's text styles, the label layout measured with
//! the canvas's fonts, and the quiet ends of the cables drawn on a page.

use ecad_canvas::doc::{Common, Entity, EntityKind, HAlign, Handle, Text, VAlign};
use ecad_canvas::geom::Vec3;
use ecad_model::{Document, Form, ItemId, PageId, Pt, Subject};

use crate::styles::draw::{DrawApply as _, LOOK};
use {
    ecad_electrical::wires::DASH_LAYER, ecad_electrical::wires::LABEL_LAYER, ecad_electrical::wires::labels::WireLabel,
    ecad_electrical::wires::routes::LineWires,
};

/// [`labels_on_page`] without the routes whose items are `hidden` (a cable drawn as a fan: its
/// members' routes and their labels are not shown), measured with
/// the canvas's fonts ([`ecad_electrical::wires::labels::labels_measured`]); `lines`, `drawn` and `draws`: the wires
/// of the page's lines, its other texts and the project's wire types, read once for the page.
pub fn labels_on_page_with(
    doc: &Document, lines: &LineWires<'_>, page: PageId, hidden: &std::collections::BTreeSet<ItemId>,
    drawn: ecad_electrical::wires::labels::Drawn<'_>, draws: &ecad_electrical::styles::wire::WireDraws,
) -> Vec<WireLabel> {
    ecad_electrical::wires::labels::labels_clear_of(doc, lines, page, hidden, drawn, &LOOK, draws)
}

/// Draw the page's wires and cores in their colour codes: the route entity
/// takes the first colour, and a two-colour code adds the second colour's 2 mm on / 2 mm off
/// dashes over it on [`DASH_LAYER`], mapped to the conductor like its label (picking a dash
/// picks the wire, [`crate::cables::draw::pick_routes`]). Colours are those of `sheet`, the sheet the
/// page is projected for. An unknown code leaves the route in ink.
/// Derived on every projection of the page, never stored.
pub(crate) fn colour_routes(
    doc: &Document, lines: &LineWires<'_>, page: PageId, d: &mut ecad_canvas::doc::Drawing, ents: &mut Vec<Entity>,
    map: &mut crate::project::HandleMap, prev: &crate::project::HandleMap, sheet: &ecad_model::palette::Sheet,
    draws: &ecad_electrical::styles::wire::WireDraws,
) {
    use ecad_canvas::doc::color::Color;
    let routes = crate::cables::draw::coloured_routes(doc, lines, page, Some(map), sheet, draws);
    if routes.is_empty() {
        return;
    }
    if d.layer(DASH_LAYER).is_none() {
        d.layers.push(ecad_canvas::doc::Layer::new(DASH_LAYER));
    }
    let index: std::collections::HashMap<Handle, usize> = ents.iter().enumerate().map(|(i, e)| (e.handle, i)).collect();
    // The page's dash budget: past it a two-colour wire keeps its first colour only (Checks says).
    let budget = ecad_electrical::cables::words::dash_budget(doc, lines, page, draws);
    let mut dashes = Vec::new();
    for r in routes {
        let Some(route) = r.handle else { continue };
        let Some(e) = index.get(&route).and_then(|i| ents.get_mut(*i)) else { continue };
        e.common.color = Color::True(crate::cables::draw::rgb(r.colours.solid));
        map.insert_coloured(route);
        if !budget.dashed.contains(&r.rep) {
            continue;
        }
        let common = e.common.clone();
        for (i, mut dash) in route_dashes(&r, &common).into_iter().enumerate() {
            let Ok(i) = u32::try_from(i) else { break };
            dash.handle = prev.dash(r.rep, i).unwrap_or_else(|| d.new_handle());
            map.insert_dash(r.rep, r.conductor, i, dash.handle, route);
            dashes.push(dash);
        }
    }
    ents.extend(dashes);
}

/// Draw `page`'s wire routes in their wire type's line type and
/// weight where these differ from the built-in (continuous, 0.25 mm), on screen and in print (a
/// mono print keeps them: they are not colour). `item_handle` finds a route item's entity.
pub(crate) fn style_routes(
    doc: &Document, lines: &LineWires<'_>, page: PageId, draws: &ecad_electrical::styles::wire::WireDraws, ents: &mut [Entity],
    item_handle: impl Fn(ItemId) -> Option<Handle>,
) {
    let index: std::collections::HashMap<Handle, usize> = ents.iter().enumerate().map(|(i, e)| (e.handle, i)).collect();
    let busbar = ecad_electrical::defaults::line_weight(doc, &ecad_electrical::defaults::wires::BUSBAR_WEIGHT);
    for (_, r) in doc.representations_on(page) {
        let Subject::Route(x) = r.subject else { continue };
        if r.form != Form::Drawn {
            continue;
        }
        // A line looks as the wire it stands for.
        let Some(c) = lines.wire(x) else { continue };
        // A busbar run: heavy and short-dashed, whatever its wire type says.
        if doc.wires().get(&c).is_some_and(|w| w.busbar.is_some()) {
            let Some(e) = r.items.first().and_then(|i| item_handle(*i)).and_then(|h| index.get(&h)).and_then(|i| ents.get_mut(*i)) else { continue };
            e.common.linetype = ecad_model::palette::wire::BUSBAR_LINETYPE.into();
            e.common.lineweight = ecad_canvas::doc::Lineweight::Mm100(busbar);
            continue;
        }
        let draw = draws.draw(doc, c);
        let weight = (draw.line_weight * 100.0).round().clamp(0.0, 211.0) as u16;
        if draw.line_type == "continuous" && weight == ecad_electrical::cables::words::WIRE_WEIGHT {
            continue;
        }
        let Some(e) = r.items.first().and_then(|i| item_handle(*i)).and_then(|h| index.get(&h)).and_then(|i| ents.get_mut(*i)) else { continue };
        if draw.line_type != "continuous" {
            e.common.linetype = ecad_electrical::styles::wire::linetype(draw.line_type).into();
        }
        e.common.lineweight = ecad_canvas::doc::Lineweight::Mm100(weight);
    }
}

/// The dash entities of a two-colour route (handles unset): the second colour's 2 mm on / 2 mm
/// off lines on [`DASH_LAYER`], continuous, with the route entity's `common` otherwise (its lineweight).
/// None for a one-colour route. Also what the page check expects ([`crate::dev::verify`]).
pub(crate) fn route_dashes(r: &crate::cables::draw::ColouredRoute, route: &Common) -> Vec<Entity> {
    use ecad_canvas::doc::color::Color;
    let Some(second) = r.colours.dashes else { return Vec::new() };
    let (on, off) = (f64::from(ecad_model::palette::wire::DASH_ON_MM), f64::from(ecad_model::palette::wire::DASH_OFF_MM));
    let color = Color::True(crate::cables::draw::rgb(second));
    let common = Common { layer: DASH_LAYER.into(), color, linetype: Common::default().linetype, ..route.clone() };
    ecad_electrical::cables::words::dash_segments(&r.points, on, off)
        .into_iter()
        .map(|(a, b)| Entity {
            handle: Handle::default(),
            common: common.clone(),
            kind: EntityKind::Line(ecad_canvas::doc::Line { a: Vec3::new(a.x, a.y, 0.0), b: Vec3::new(b.x, b.y, 0.0) }),
        })
        .collect()
}

/// Every conductor label on `page`: one per route, on its longest segment.
pub fn labels_on_page(doc: &Document, page: PageId) -> Vec<WireLabel> {
    labels_on_page_with(
        doc,
        &LineWires::new(doc),
        page,
        &std::collections::BTreeSet::new(),
        ecad_electrical::wires::labels::Drawn::default(),
        &ecad_electrical::styles::wire::WireDraws::new(doc),
    )
}

/// A label as an entity on [`LABEL_LAYER`].
///
/// Its style (the wire-label kind's font, weight, and bold lineweight in the stroke font) comes
/// from the page's resolved `draw` of the page ([`crate::styles::draw::DrawStyles::apply`]).
pub fn label_entity(draw: &crate::styles::draw::DrawStyles, l: &WireLabel, handle: Handle) -> Entity {
    text_entity(draw, l, &l.text, l.at, l.height, HAlign::Center, VAlign::Bottom, handle)
}

/// Part `part` of label `l` as an entity on [`LABEL_LAYER`] (`None` for a part it does not have): a run's text; an
/// inline label's gap or box (0), number (1), size (2) and colour (3). Each part keeps its handle from draw to draw.
pub fn label_part_entity(draw: &crate::styles::draw::DrawStyles, l: &WireLabel, part: u8, handle: Handle) -> Option<Entity> {
    use ecad_electrical::wires::labels::{INLINE_SIDE_GAP, LabelShape};
    let LabelShape::Inline(i) = &l.shape else { return (part == 0).then(|| label_entity(draw, l, handle)) };
    let (d, n) = (ecad_model::Pt::new(l.rotation.cos(), l.rotation.sin()), ecad_model::Pt::new(-l.rotation.sin(), l.rotation.cos()));
    let at = |u: f64, v: f64| ecad_model::Pt::new(l.at.x + d.x * u + n.x * v, l.at.y + d.y * u + n.y * v);
    let (hl, ha, hb) = (i.length / 2.0, i.across / 2.0, i.beside / 2.0);
    // The side texts: below the number (right of an upward-reading wire), their tops a gap from it.
    let side = -(ha + INLINE_SIDE_GAP);
    match part {
        0 => {
            let corners = [at(-hl, -ha), at(hl, -ha), at(hl, ha), at(-hl, ha)];
            let mut e = label_entity(draw, l, handle);
            // A wipeout: it hides the wire under the number (labels are drawn last), and its line is the box.
            let boundary: Vec<_> = corners.iter().map(|c| ecad_canvas::geom::Vec2::new(c.x, c.y)).collect();
            e.kind = EntityKind::Wipeout(ecad_canvas::doc::Wipeout { line: i.boxed, ..ecad_canvas::doc::Wipeout::new(boundary) });
            Some(e)
        }
        1 => Some(text_entity(draw, l, &i.number, at(0.0, 0.0), l.height, HAlign::Center, VAlign::Middle, handle)),
        2 => i.size.as_deref().map(|t| text_entity(draw, l, t, at(-hb, side), i.side_height, HAlign::Left, VAlign::Top, handle)),
        3 => i.colour.as_deref().map(|t| text_entity(draw, l, t, at(hb, side), i.side_height, HAlign::Right, VAlign::Top, handle)),
        _ => None,
    }
}

/// A text of label `l` (its value, place, height and alignment), in the wire-label style.
#[allow(clippy::too_many_arguments)]
fn text_entity(
    draw: &crate::styles::draw::DrawStyles, l: &WireLabel, value: &str, at: ecad_model::Pt, height: f64, halign: HAlign, valign: VAlign,
    handle: Handle,
) -> Entity {
    let p = Vec3::new(at.x, at.y, 0.0);
    let color = if l.error {
        ecad_canvas::doc::color::Color::Index(ecad_electrical::references::cables::ORPHAN_ACI)
    } else if l.provisional {
        ecad_canvas::doc::color::Color::Index(ecad_electrical::devices::PROVISIONAL_ACI)
    } else {
        ecad_canvas::doc::color::Color::ByLayer
    };
    let mut e = Entity {
        handle,
        common: Common { layer: LABEL_LAYER.into(), color, ..Common::default() },
        kind: EntityKind::Text(Text {
            insert: p,
            align_pt: Some(p),
            height,
            value: value.to_string(),
            rotation: l.rotation,
            width_factor: 1.0,
            oblique: 0.0,
            style: ecad_drawing_style::text::PLACEHOLDER_STYLE.into(),
            halign,
            valign,
            backwards: false,
            upside_down: false,
        }),
    };
    match &l.own {
        Some(o) => draw.apply_own(&mut e, ecad_model::look::TextKind::WireLabel, o),
        None => draw.apply(&mut e, ecad_model::look::TextKind::WireLabel),
    }
    // The style sets the label's height; an inline label's size and colour keep their share of it.
    if let EntityKind::Text(t) = &mut e.kind
        && l.height > 0.0
        && (height - l.height).abs() > 1e-9
    {
        t.height *= height / l.height;
    }
    // An error or provisional label keeps its own colour over the style's.
    if l.error || l.provisional {
        e.common.color = color;
    } else if let Some(rgb) = draw.number_copy.filter(|_| l.copy) {
        e.common.color = ecad_canvas::doc::color::Color::True(rgb);
    }
    e
}

/// The potentials' names at `page`'s open ends as entities, at the wire labels' height and in their
/// style, on [`LABEL_LAYER`]. `quiet`: the ends that are no open ends.
pub(crate) fn end_names(
    doc: &Document, page: PageId, quiet: &[Pt], draw: &crate::styles::draw::DrawStyles,
) -> Vec<(ecad_electrical::wires::end_names::EndName, Entity)> {
    use ecad_model::look::{Look as _, TextKind};
    let height = LOOK.text_style(doc, TextKind::WireLabel).height;
    let entity = |n: &ecad_electrical::wires::end_names::EndName| {
        let p = Vec3::new(n.at.x, n.at.y, 0.0);
        let mut e = Entity {
            handle: Handle(0),
            common: Common { layer: LABEL_LAYER.into(), ..Common::default() },
            kind: EntityKind::Text(Text {
                insert: p,
                align_pt: Some(p),
                height,
                value: n.text.clone(),
                rotation: n.rotation,
                width_factor: 1.0,
                oblique: 0.0,
                style: ecad_drawing_style::text::PLACEHOLDER_STYLE.into(),
                halign: if n.ends_here { HAlign::Right } else { HAlign::Left },
                valign: VAlign::Middle,
                backwards: false,
                upside_down: false,
            }),
        };
        draw.apply(&mut e, TextKind::WireLabel);
        e
    };
    ecad_electrical::wires::end_names::on_page(doc, page, quiet, height).into_iter().map(|n| (n.clone(), entity(&n))).collect()
}

/// The wire order numbers of `page` as they are drawn, in the colour of what is worked out: none at a line in `hidden`
/// (a cable shown as a fan).
pub(crate) fn order_numbers(
    doc: &Document, page: PageId, hidden: &std::collections::BTreeSet<ecad_model::ItemId>, draw: &crate::styles::draw::DrawStyles,
    colours: &ecad_model::palette::Sheet,
) -> Vec<(ecad_electrical::wires::order_numbers::OrderNumber, Entity)> {
    use ecad_model::look::{Look as _, TextKind};
    let height = LOOK.text_style(doc, TextKind::WireLabel).height;
    let mut out = Vec::new();
    for n in ecad_electrical::wires::order_numbers::on_page(doc, page, height) {
        if ecad_electrical::wires::routes::route_item(doc, n.route).is_some_and(|(_, item, _)| hidden.contains(&item)) {
            continue;
        }
        let p = Vec3::new(n.at.x, n.at.y, 0.0);
        let mut e = Entity {
            handle: Handle(0),
            common: Common { layer: LABEL_LAYER.into(), ..Common::default() },
            kind: EntityKind::Text(Text {
                insert: p,
                align_pt: Some(p),
                height,
                value: n.text.clone(),
                rotation: 0.0,
                width_factor: 1.0,
                oblique: 0.0,
                style: ecad_drawing_style::text::PLACEHOLDER_STYLE.into(),
                halign: if n.ends_here { HAlign::Right } else { HAlign::Center },
                valign: VAlign::Middle,
                backwards: false,
                upside_down: false,
            }),
        };
        draw.apply(&mut e, TextKind::WireLabel);
        e.common.color = ecad_canvas::doc::color::Color::True(crate::cables::draw::rgb(colours.color(ecad_model::palette::Meaning::Selection)));
        out.push((n, e));
    }
    out
}

/// The quiet wire ends on `page` (cable reference ends): the ends a new wire
/// never joins and that show no loose-end square. Derived from the document and the cables shown
/// as fans (`fan`), never from what is on screen. Only a page with a
/// cable reference has any, so other pages cost nothing.
pub fn quiet_ends_of(doc: &Document, page: PageId, fan: &std::collections::BTreeSet<ecad_model::CableId>, tol: f64) -> Vec<Pt> {
    if ecad_electrical::references::cables::markers_on_page(doc, page, &crate::styles::draw::LOOK).is_empty() {
        return Vec::new();
    }
    crate::cables::views::drawings_on_page(doc, page, fan, tol).into_values().flat_map(|d| d.quiet).collect()
}
