//! Recovery-path verification: does a rebuilt page show the authoritative document?
//!
//! Two checks guard projections, and they answer different questions:
//!
//! - **Normal path (fidelity).** After a canvas command commits, the page is reprojected with the
//!   engine's handles kept, and each entity is compared *by handle* with what the engine
//!   committed (`FidelityMismatch` events). Handles are the identity there.
//! - **Recovery path (this module).** After a rebuild (fresh handles) or an owner recovery, handle
//!   numbers mean nothing: they were all reissued. [`verify_page`] decodes the drawing back into
//!   ECAD terms and compares it with the document by content: every item's geometry and style,
//!   each symbol's placement, every terminal position (drawn markers and the markers inside each
//!   symbol block, transformed by the placement), group membership, the handle map, and the
//!   relationships the page shows (attached conductor ends sit on their terminals). Handles are
//!   used only as the drawing's internal references (map entries, group members), never compared
//!   with earlier values.
//!
//! The domain relationships themselves (components, terminals, attachments, cables) live in the
//! ledger, which recovery never writes; tests compare the document and head before and after.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_canvas::doc::{Drawing, Entity, EntityKind, Handle};
use ecad_model::{CableId, Document, End, Form, ItemId, ItemKind, PageId, Pt, Subject};

use crate::convert::{ECAD_PREFIX, item_from, kind_for_primitive, marker_position};
use crate::project::{HandleMap, Mapped, part_entity};
use ecad_electrical::pages::frames::AsOf;
use ecad_electrical::pages::laid_out::ReportPages;

/// What [`verify_page`] compared and what disagreed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verification {
    pub items: usize,
    pub connection_points: usize,
    pub groups: usize,
    pub attached_ends: usize,
    /// Every disagreement, in words. Empty when the page shows the document.
    pub problems: Vec<String>,
}

impl Verification {
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }

    /// One line for the event log.
    pub fn summary(&self) -> String {
        let counts = format!(
            "{} items, {} connection points, {} groups, {} attached ends",
            self.items, self.connection_points, self.groups, self.attached_ends
        );
        match self.problems.first() {
            None => format!("rebuilt page agrees with the document: {counts}"),
            Some(p) => format!("{} problems ({counts}); first: {p}", self.problems.len()),
        }
    }
}

const TOL: f64 = 1e-9;

fn near(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() <= TOL && (a.y - b.y).abs() <= TOL
}

/// Terminal positions of an insert of an ECAD block, read from the drawing: the block's marker
/// points mapped by the insert's own scale, rotation and position.
fn block_connection_points(d: &Drawing, e: &Entity) -> Vec<Pt> {
    let EntityKind::Insert(i) = &e.kind else { return Vec::new() };
    let Some(b) = d.blocks.get(&i.block) else { return Vec::new() };
    let (s, c) = i.rotation.sin_cos();
    b.entities
        .iter()
        .filter_map(|m| marker_position(m))
        .map(|p| {
            let (x, y) = (p.x * i.scale.x, p.y * i.scale.y);
            Pt::new(i.insert.x + c * x - s * y, i.insert.y + s * x + c * y)
        })
        .collect()
}

/// Sorted multiset of points, for order-free comparison.
fn sorted(mut v: Vec<Pt>) -> Vec<Pt> {
    v.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    v
}

fn same_points(a: Vec<Pt>, b: Vec<Pt>) -> bool {
    let (a, b) = (sorted(a), sorted(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(p, q)| near(*p, *q))
}

/// Check that `drawing` (with `map`) shows `page` of `doc`, without relying on handle numbers.
/// Pages drawn from the report models are expected with `reports`
/// ([`crate::pages::generated::parts_of`]).
pub fn verify_page(doc: &Document, page: PageId, drawing: &Drawing, map: &HandleMap, reports: Option<&ReportPages>) -> Verification {
    verify_page_with(doc, page, drawing, map, &BTreeSet::new(), 0.0, reports)
}

/// [`verify_page`] for a page projected with cable views: the cables in `fan` whose
/// fan can be drawn on the page must show exactly their fan ([`crate::cables::views::fan_on_page`] with
/// tolerance `tol`) on the reserved layer, and the items the fan replaces must not be drawn.
pub(crate) fn verify_page_with(
    doc: &Document, page: PageId, drawing: &Drawing, map: &HandleMap, fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportPages>,
) -> Verification {
    verify_page_shown(doc, page, drawing, map, fan, tol, Default::default(), reports)
}

/// [`verify_page_with`] for a page that shows what `extras` says beside the drawing: hidden texts, dimmed, and wire order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn verify_page_shown(
    doc: &Document, page: PageId, drawing: &Drawing, map: &HandleMap, fan: &BTreeSet<CableId>, tol: f64, extras: crate::project::Extras,
    reports: Option<&ReportPages>,
) -> Verification {
    verify_page_pending(doc, page, drawing, map, fan, tol, extras, AsOf::default(), 0, reports, &ecad_model::palette::sheet::PAPER)
}

/// [`verify_page_shown`] for a project whose title block marks a pending revision (the frame is
/// expected with the project's pending flag) and whose generated page shows sheet `sheet`.
#[allow(clippy::too_many_arguments)]
pub fn verify_page_pending(
    doc: &Document, page: PageId, drawing: &Drawing, map: &HandleMap, fan: &BTreeSet<CableId>, tol: f64, extras: crate::project::Extras, when: AsOf,
    sheet: usize, reports: Option<&ReportPages>, colours: &'static ecad_model::palette::Sheet,
) -> Verification {
    let mut v = Verification::default();
    // A text's signs as the page draws them, on both sides.
    let computed_key = |e: &Entity| {
        let mut e = e.clone();
        crate::styles::draw::printable(drawing, &mut e);
        computed_key(&e)
    };
    let lines = ecad_electrical::wires::routes::LineWires::new(doc);
    let (fans, mut hidden) =
        ecad_electrical::cables::layout::cables_drawn(doc, &lines, page, fan, tol, &crate::cables::draw::font_width, &crate::styles::draw::LOOK);
    let shown = ecad_electrical::releases::clouds::shown(doc, page, when.pending).map(|(id, _, _)| id).collect();
    hidden.extend(ecad_electrical::releases::clouds::hidden(doc, page, &shown));
    let mut fan_shown: BTreeMap<String, usize> = BTreeMap::new();
    let mut fan_expected: BTreeMap<String, usize> = BTreeMap::new();
    let mut dots_shown: Vec<(ecad_model::RouteId, EntityKind)> = Vec::new();
    let mut strokes_shown: Vec<(ecad_model::RouteId, Pt, Pt)> = Vec::new();
    let mut covers_shown: Vec<(ecad_model::RouteId, EntityKind)> = Vec::new();
    let draw = crate::styles::draw::DrawStyles::new(doc, colours);
    for f in fans.values() {
        for part in &f.parts {
            let e = part_entity(&draw, part, Handle(0));
            *fan_expected.entry(computed_key(&e)).or_default() += 1;
        }
    }
    // Device tags and terminal labels, derived like the cable parts.
    let mut labelled: BTreeSet<ecad_model::RepresentationId> = BTreeSet::new();
    let texts = crate::devices::draw::all_texts_on_page(doc, page);
    for t in &texts {
        if t.shown && matches!(t.text.of, ecad_electrical::devices::texts::TextOf::ConnectionPoint(_)) {
            labelled.insert(t.text.rep);
        }
        if !t.shown && !extras.hidden_text {
            continue;
        }
        let mut e = crate::devices::draw::text_entity(&draw, &t.text, Handle(0));
        if !t.shown {
            crate::styles::draw::dim_hidden(&mut e);
        }
        *fan_expected.entry(computed_key(&e)).or_default() += 1;
    }
    // Device cross-references, derived the same way.
    let mut table_parts: BTreeMap<ecad_model::RepresentationId, Vec<_>> = BTreeMap::new();
    for part in crate::references::draw::devices::parts_on_page(doc, page) {
        let e = crate::project::device_reference_entity(&draw, &part, Handle(0));
        *fan_expected.entry(computed_key(&e)).or_default() += 1;
        if ecad_electrical::references::devices::classify::shows_contact_table(doc, part.rep) {
            table_parts.entry(part.rep).or_default().push(part.index);
        }
    }
    // PLC slot frames, derived the same way.
    for part in crate::plc::draw::slot::parts_on_page(doc, page) {
        *fan_expected.entry(computed_key(&crate::project::device_reference_entity(&draw, &part, Handle(0)))).or_default() += 1;
    }
    // The overviews of PLC nodes, derived the same way: how many parts each has.
    let mut overview_parts: Vec<(ecad_electrical::plc::drawn_overview::DrawnOverview, usize)> = Vec::new();
    for o in ecad_electrical::plc::drawn_overview::on_page(doc, page) {
        let parts = crate::plc::draw::sheets::node_overview(doc, &draw, page, o.node, o.at);
        overview_parts.push((o, parts.len()));
        for part in parts {
            *fan_expected.entry(computed_key(&crate::pages::frame::entity(&part, Handle(0)))).or_default() += 1;
        }
    }
    // What is on a single-line page, derived the same way.
    let single_line = crate::project::single_line_parts(doc, page);
    for part in single_line.values().flatten() {
        *fan_expected.entry(computed_key(&crate::project::device_reference_entity(&draw, part, Handle(0)))).or_default() += 1;
    }
    // Level ticks, derived the same way.
    for part in ecad_electrical::terminal_strips::level_ticks::level_ticks(doc, page, &labelled) {
        *fan_expected.entry(computed_key(&crate::project::device_reference_entity(&draw, &part, Handle(0)))).or_default() += 1;
    }
    // The crosses on points marked not used, derived the same way.
    for part in ecad_electrical::devices::commands::point_not_used::crosses_on_page(doc, page) {
        *fan_expected.entry(computed_key(&crate::project::device_reference_entity(&draw, &part, Handle(0)))).or_default() += 1;
    }
    // The headings over groups of points, derived the same way.
    for part in ecad_electrical::devices::commands::point_heading::headings_on_page(doc, page, &texts, &crate::styles::draw::LOOK) {
        *fan_expected.entry(computed_key(&crate::project::device_reference_entity(&draw, &part, Handle(0)))).or_default() += 1;
    }
    // Jumper bar lines, derived the same way.
    for part in ecad_electrical::terminal_strips::jumper_bars::parts_on_page(doc, page) {
        *fan_expected.entry(computed_key(&crate::project::jumper_bar_entity(&part, Handle(0)))).or_default() += 1;
    }
    // The dashed lines between linked symbols, derived the same way.
    for part in ecad_electrical::devices::commands::symbol_links::parts_on_page(doc, page) {
        *fan_expected.entry(computed_key(&crate::project::symbol_link_entity(&part, Handle(0)))).or_default() += 1;
    }
    // A panel layout page's drawing and a background drawing, derived the same way.
    let views = crate::panel::views::Views::of(doc, page, &drawing.picture_files);
    let mut panel_seen: BTreeMap<crate::panel::draw::PanelObject, usize> = BTreeMap::new();
    for part in crate::panel::draw::parts_on_page(doc, page, &draw, &views, reports.map(|o| &o.rows)) {
        *panel_seen.entry(part.of).or_default() += 1;
        *fan_expected.entry(computed_key(&crate::panel::draw::entity(&draw, &part, Handle(0), colours))).or_default() += 1;
    }
    for part in crate::underlay::draw::parts_on_page(doc, page) {
        *fan_expected.entry(computed_key(&crate::underlay::draw::entity(&draw.lines, &part, Handle(0), colours))).or_default() += 1;
    }
    // The page's images.
    for (_, placed) in ecad_electrical::images::on_page(doc, page) {
        if let Some(e) = crate::images::draw::entity(doc, placed, Handle(0), &Default::default()) {
            *fan_expected.entry(computed_key(&e)).or_default() += 1;
        }
    }
    // Location box labels, derived the same way.
    for l in ecad_electrical::locations::labels_on_page(doc, page) {
        *fan_expected.entry(computed_key(&crate::locations::draw::styled_label_entity(doc, &draw, &l, Handle(0)))).or_default() += 1;
    }
    // Wire labels, derived the same way, with the wire types read once.
    let draws = ecad_electrical::styles::wire::WireDraws::new(doc);
    let drawn = ecad_electrical::wires::labels::Drawn { cables: Some(&fans), ..Default::default() };
    for l in crate::wires::draw::labels_on_page_with(doc, &lines, page, &hidden, drawn, &draws) {
        for part in 0..l.parts() {
            if let Some(e) = crate::wires::draw::label_part_entity(&draw, &l, part, Handle(0)) {
                *fan_expected.entry(computed_key(&e)).or_default() += 1;
            }
        }
    }
    // The potentials' names at open ends, derived the same way.
    for (_, e) in crate::wires::draw::end_names(doc, page, map.quiet_ends(), &draw) {
        *fan_expected.entry(computed_key(&e)).or_default() += 1;
    }
    if extras.wire_order {
        for (_, e) in crate::wires::draw::order_numbers(doc, page, &hidden, &draw, colours) {
            *fan_expected.entry(computed_key(&e)).or_default() += 1;
        }
    }
    // The sheet frame, derived like the cable parts.
    // Generated pages and Total in sheets come from the same function.
    let frame_rgb = crate::pages::frame::line_colour(doc, page, colours);
    for part in crate::pages::generated::shown_parts(doc, page, reports, when, sheet) {
        *fan_expected.entry(computed_key(&crate::pages::frame::styled_entity(&part, Handle(0), frame_rgb, colours))).or_default() += 1;
    }
    let mut problems: Vec<String> = Vec::new();
    let entities: HashMap<Handle, &Entity> = drawing.model.iter().map(|e| (e.handle, e.as_ref())).collect();
    // The dashes of a wire of several colours, derived from its route like the labels.
    let budget = ecad_electrical::cables::words::dash_budget(doc, &lines, page, &draws);
    for r in crate::cables::draw::coloured_routes(doc, &lines, page, Some(map), colours, &draws) {
        if !budget.dashed.contains(&r.rep) {
            continue;
        }
        let Some(route) = r.handle.and_then(|h| entities.get(&h)) else { continue };
        for e in crate::wires::draw::route_dashes(&r, &route.common) {
            *fan_expected.entry(computed_key(&e)).or_default() += 1;
        }
    }
    // The lines drawn in a shape other than their own: a twisted pair's, bent across each other, and a core line broken
    // under a twist mark, whose further pieces are copies of its first.
    let mut shapes: BTreeMap<ItemId, EntityKind> =
        fans.values().flat_map(|f| &f.bent).map(|(i, path)| (*i, crate::project::piece_kind(path.clone()))).collect();
    shapes.extend(ecad_electrical::single_line::lines_on(doc, page).map(|l| (l.item, crate::project::piece_kind(l.path))));
    for (item, pieces) in ecad_electrical::cables::cable_marks::breaks(doc, page) {
        let Some(line) = map.item(item).and_then(|h| entities.get(&h)) else { continue };
        let mut pieces = pieces.into_iter();
        shapes.insert(item, crate::project::piece_kind(pieces.next().unwrap_or_default()));
        for path in pieces {
            let mut e = (*line).clone();
            e.kind = crate::project::piece_kind(path);
            *fan_expected.entry(computed_key(&e)).or_default() += 1;
        }
    }
    // A route drawn in its wire colour reads back as its item in the item's own colour, and a line drawn in another shape
    // as its item in its own.
    let plain = |e: &Entity| -> Entity {
        let mut e = e.clone();
        if let Some(Mapped::Item(id)) = map.get(e.handle)
            && shapes.get(&id) == Some(&e.kind)
            && let Some(own) = doc.items().get(&id).and_then(|item| crate::convert::entity_for(doc, Some(id), item, e.handle))
        {
            e.kind = own.kind;
        }
        if map.is_coloured(e.handle)
            && let Some(Mapped::Item(id)) = map.get(e.handle)
            && let Some(own) = doc.items().get(&id).and_then(|item| crate::convert::entity_for(doc, Some(id), item, e.handle))
        {
            e.common.color = own.common.color;
        }
        // A location box outline drawn in its location style reads back as its item, and a slash in the cable line;
        // A wire route drawn in its wire type's line type and weight likewise, and a single-line page's busbar in its weight.
        if let Some(Mapped::Item(id)) = map.get(e.handle)
            && doc.representation_of_item(id).is_some_and(|(_, r)| {
                use ecad_model::Role;
                matches!(r.role, Role::LocationBox | Role::DeviceOutline | Role::Slash | Role::SingleLine)
                    || matches!(r.subject, ecad_model::Subject::Route(_))
            })
            && let Some(own) = doc.items().get(&id).and_then(|item| crate::convert::entity_for(doc, Some(id), item, e.handle))
        {
            e.common.color = own.common.color;
            e.common.linetype = own.common.linetype;
            e.common.lineweight = own.common.lineweight;
        }
        e
    };

    // Where it lies from back to front is not on the entity.
    let order_of = |h| if let Some(Mapped::Item(id)) = map.get(h) { doc.items().get(&id).map_or(0, |i| i.order) } else { 0 };

    // 1. Content: the drawing's entities, decoded, are exactly the page's items (as a multiset).
    let mut shown: BTreeMap<String, usize> = BTreeMap::new();
    let mut markers_shown = Vec::new();
    for e in entities.values() {
        if let Some(p) = marker_position(e) {
            markers_shown.push(p);
            continue;
        }
        if let Some(Mapped::Fan(_)) = map.get(e.handle) {
            if e.common.layer != crate::cables::views::LAYER {
                problems.push(format!("a fan line is not on layer {}", crate::cables::views::LAYER));
            }
            *fan_shown.entry(computed_key(e)).or_default() += 1;
            continue;
        }
        if let Some(Mapped::Image(i)) = map.get(e.handle) {
            if doc.placed_images().get(&i).is_none_or(|x| x.page != page) {
                problems.push(format!("an image is drawn for {i}, which is not on the page"));
            }
            *fan_shown.entry(computed_key(e)).or_default() += 1;
            continue;
        }
        // A reference end's text (the live text in the marker): one of the computed
        // parts, mapped to its reference.
        if let Some(Mapped::RefText(r)) = map.get(e.handle) {
            if !doc.representations().contains_key(&r) {
                problems.push(format!("a reference text is drawn for {r}, which does not exist"));
            }
            *fan_shown.entry(computed_key(e)).or_default() += 1;
            continue;
        }
        if let Some(Mapped::Label(c)) = map.get(e.handle) {
            if !doc.wires().contains_key(&c) {
                problems.push(format!("a label is drawn for {c}, which does not exist"));
            }
            *fan_shown.entry(computed_key(e)).or_default() += 1;
            continue;
        }
        // A T's dot, where its route ends on another route; or its strokes, one across a corner, and what covers the end of
        // its line.
        if let Some(Mapped::Tee(r)) = map.get(e.handle) {
            match &e.kind {
                EntityKind::Line(l) => strokes_shown.push((r, Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y))),
                EntityKind::LwPolyline(p) if p.closed => dots_shown.push((r, e.kind.clone())),
                EntityKind::LwPolyline(_) => covers_shown.push((r, e.kind.clone())),
                _ => problems.push(format!("a part of the T of {r} is no dot, stroke or cover")),
            }
            continue;
        }
        if let Some(
            Mapped::Frame(_) | Mapped::JumperBar(..) | Mapped::SymbolLink(..) | Mapped::Panel(_) | Mapped::EndName(_) | Mapped::WireOrder(_),
        ) = map.get(e.handle)
        {
            *fan_shown.entry(computed_key(e)).or_default() += 1;
            continue;
        }
        if let Some(Mapped::DeviceReference(r)) = map.get(e.handle) {
            if !doc.representations().contains_key(&r) {
                problems.push(format!("a cross-reference is drawn for {r}, which does not exist"));
            }
            *fan_shown.entry(computed_key(e)).or_default() += 1;
            continue;
        }
        if let Some(Mapped::Tag(r)) = map.get(e.handle) {
            if !doc.representations().contains_key(&r) {
                problems.push(format!("a tag text is drawn for {r}, which does not exist"));
            }
            *fan_shown.entry(computed_key(e)).or_default() += 1;
            continue;
        }
        // A further piece of a broken line.
        if let Some(Mapped::Item(id)) = map.get(e.handle)
            && map.item(id) != Some(e.handle)
        {
            *fan_shown.entry(computed_key(e)).or_default() += 1;
            continue;
        }
        match item_from(doc, page, &plain(e), order_of(e.handle)) {
            Ok(item) => *shown.entry(serde_json::to_string(&item).unwrap_or_default()).or_default() += 1,
            Err(m) => problems.push(format!("an entity cannot be read back as an item: {m}")),
        }
    }
    let mut expected: BTreeMap<String, usize> = BTreeMap::new();
    for item in doc.items().iter().filter(|(id, i)| i.page == page && !hidden.contains(id)).map(|(_, i)| i) {
        *expected.entry(serde_json::to_string(item).unwrap_or_default()).or_default() += 1;
    }
    let items: usize = expected.values().sum();
    if shown != expected {
        let missing = expected.iter().filter(|(k, n)| shown.get(*k) != Some(n)).count();
        problems.push(format!("drawn items differ from the document's items ({missing} kinds of item differ)"));
    }
    // T's: at each route end on another route, one dot, or its strokes and the cover of its line's end.
    let strokes: Vec<ecad_electrical::wires::tee_marks::TeeStroke> = ecad_electrical::wires::tee_marks::strokes_on_page(doc, page)
        .into_iter()
        .filter(|s| ecad_electrical::wires::routes::route_item(doc, s.route).is_some_and(|(_, i, _)| !hidden.contains(&i)))
        .collect();
    let (turned, dots): (Vec<_>, Vec<_>) = ecad_electrical::wires::routes::tees_on_page(doc, page)
        .into_iter()
        .filter(|(r, _, _)| ecad_electrical::wires::routes::route_item(doc, *r).is_some_and(|(_, i, _)| !hidden.contains(&i)))
        .partition(|(r, end, _)| strokes.iter().any(|s| (s.route, s.end) == (*r, *end)));
    let radius = ecad_electrical::defaults::wires::dot_radius(doc);
    // And one where a line parts from a line it runs along.
    let shown_line = |r| ecad_electrical::wires::routes::route_item(doc, r).is_some_and(|(_, i, _)| !hidden.contains(&i));
    let parted = ecad_electrical::wires::parted::parted_on_page(doc, page, shown_line);
    let dots: Vec<_> = dots.iter().chain(&parted).map(|(r, _, at)| (*r, crate::project::dot_kind(*at, radius))).collect();
    if dots_shown.len() != dots.len() || !dots_shown.iter().all(|d| dots.contains(d)) {
        problems.push("the T dots drawn differ from the T's of the document".into());
    }
    let as_worked_out = |(r, a, b): &(ecad_model::RouteId, Pt, Pt)| strokes.iter().any(|s| s.route == *r && near(s.from, *a) && near(s.to, *b));
    if strokes_shown.len() != strokes.len() || !strokes_shown.iter().all(as_worked_out) {
        problems.push("the strokes at the T's differ from the way the wires run".into());
    }
    let cover = |(r, end, at): &(ecad_model::RouteId, u8, Pt)| {
        strokes.iter().find(|s| (s.route, s.end) == (*r, *end)).map(|s| (*r, crate::project::tee_cover(*at, s.from)))
    };
    let covers: Vec<_> = turned.iter().filter_map(cover).collect();
    if covers_shown.len() != covers.len() || !covers_shown.iter().all(|c| covers.contains(c)) {
        problems.push("the covers at the T's differ from the ends of the lines that turn there".into());
    }
    if fan_shown != fan_expected {
        problems.push("what the page works out (fans, texts, references, the frame, a panel) differs from what the document gives".into());
    }

    // 2. Identity: each mapped handle shows the item (or marker) it is mapped to, and the map
    //    covers the drawing one-to-one.
    if !map.is_consistent() {
        problems.push("the handle map is not one-to-one".into());
    }
    if map.len() != entities.len() {
        problems.push(format!("{} entities but {} mapped handles", entities.len(), map.len()));
    }
    for (id, item) in doc.items().iter().filter(|(id, i)| i.page == page && !hidden.contains(id)) {
        match map.item(*id).and_then(|h| entities.get(&h)) {
            Some(e) if item_from(doc, page, &plain(e), item.order).is_ok_and(|x| x == *item) => {}
            Some(_) => problems.push(format!("item {id} is mapped to an entity that shows something else")),
            None => problems.push(format!("item {id} is not drawn")),
        }
    }

    // 3. Terminal positions: drawn markers where the connection points are, and symbol terminals
    //    (from the block's markers and the insert) where the definition and placement put them.
    let points_shown = ecad_model::connectivity::derive::connection_point_positions(doc, page);
    let mut expected_markers = Vec::new();
    for (rid, r) in doc.representations().iter().filter(|(_, r)| r.page == page) {
        match &r.form {
            // A footprint draws no items and shows no connection points.
            Form::Footprint(_) => {}
            Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. } => {
                for (t, at) in &r.connection_points {
                    expected_markers.push(*at);
                    v.connection_points += 1;
                    match map.marker(*rid, *t).and_then(|h| entities.get(&h)).and_then(|e| marker_position(e)) {
                        Some(p) if near(p, *at) => {}
                        _ => problems.push(format!("connection point {t} of representation {rid} is not marked at its position")),
                    }
                }
            }
            Form::Symbol => {
                let Some(item) = r.items.first() else { continue };
                let Some(e) = map.item(*item).and_then(|h| entities.get(&h)) else { continue };
                let Some(ItemKind::Symbol(inst)) = doc.items().get(item).map(|i| &i.kind) else { continue };
                if !matches!(&e.kind, EntityKind::Insert(i) if i.block.strip_prefix(ECAD_PREFIX) == Some(doc.picture_key(*item, inst.definition).as_str()))
                {
                    problems.push(format!("symbol of representation {rid} is not an insert of its definition's block"));
                    continue;
                }
                v.connection_points += points_shown.iter().filter(|(_, rep, _)| rep == rid).count();
                let want = doc.drawn_symbol(*item).map(|d| d.connection_points.iter().map(|t| inst.placement.apply(t.at)).collect());
                if !want.is_some_and(|w| same_points(block_connection_points(drawing, e), w)) {
                    problems.push(format!("symbol of representation {rid} does not show its connection points where its definition puts them"));
                }
            }
        }
    }
    if !same_points(markers_shown, expected_markers) {
        problems.push("connection point markers in the drawing differ from the document's connection points".into());
    }

    // 4. Blocks: one per definition used on the page, with what of its graphics its symbol draws there.
    for (name, b) in drawing.blocks.iter().filter(|(n, _)| n.starts_with(ECAD_PREFIX)) {
        let Some(def) = name.strip_prefix(ECAD_PREFIX).and_then(|key| doc.symbol_of_key(key)) else {
            problems.push(format!("block {name} has no definition in the document"));
            continue;
        };
        let graphics: Vec<EntityKind> = b.entities.iter().filter(|e| marker_position(e).is_none()).map(|e| e.kind.clone()).collect();
        let want: Vec<EntityKind> = ecad_electrical::symbols::catalogue::on_page(def).iter().map(|g| kind_for_primitive(&g.shape)).collect();
        if graphics != want {
            problems.push(format!("block {name} does not show its definition's graphics"));
        }
        let terms: Vec<Pt> = b.entities.iter().filter_map(|e| marker_position(e)).collect();
        if !same_points(terms, def.connection_points.iter().map(|t| t.at).collect()) {
            problems.push(format!("block {name} does not mark its definition's connection points"));
        }
    }

    // 5. Groups: each drawn component with several parts is one group of exactly those parts, and so is each contact
    //    table under a head and each label and device of a panel layout.
    let groups: HashMap<&str, BTreeSet<Handle>> =
        drawing.groups.iter().filter(|g| g.name.starts_with(ECAD_PREFIX)).map(|g| (g.name.as_str(), g.members.iter().copied().collect())).collect();
    let mut wanted_groups = 0;
    for (rid, r) in doc.representations().iter().filter(|(_, r)| r.page == page && r.form == Form::Drawn) {
        let mut members: BTreeSet<Handle> = r.items.iter().filter_map(|i| map.item(*i)).collect();
        members.extend(r.connection_points.keys().filter_map(|t| map.marker(*rid, *t)));
        if !matches!(r.subject, Subject::Device(_)) || members.len() < 2 {
            continue;
        }
        wanted_groups += 1;
        let name = format!("{ECAD_PREFIX}{:032x}", rid.0);
        let ok = groups.get(name.as_str()).is_some_and(|g| *g == members);
        if !ok {
            problems.push(format!("component representation {rid} is not grouped with exactly its parts"));
        }
        // Every member is a part of this representation according to the map.
        for h in &members {
            match map.get(*h) {
                Some(Mapped::Item(i)) if r.items.contains(&i) => {}
                Some(Mapped::Marker(x, _)) if x == *rid => {}
                _ => problems.push(format!("group of {rid} holds a handle that is not one of its parts")),
            }
        }
    }
    for (rep, parts) in table_parts.iter().filter(|(_, p)| p.len() > 1) {
        wanted_groups += 1;
        let members: BTreeSet<Handle> = parts.iter().filter_map(|i| map.reference(*rep, *i)).collect();
        let name = format!("{ECAD_PREFIX}{}{:032x}", crate::project::TABLE_GROUP, rep.0);
        if members.len() != parts.len() || groups.get(name.as_str()).is_none_or(|g| *g != members) {
            problems.push(format!("the contact table of representation {rep} is not grouped with exactly its parts"));
        }
    }
    for (o, parts) in overview_parts {
        wanted_groups += 1;
        let drawn = (0u32..).take(parts).filter_map(|i| map.reference(o.rep, i));
        let members: BTreeSet<Handle> = map.item(o.item).into_iter().chain(drawn).collect();
        let name = format!("{ECAD_PREFIX}{}{:032x}", crate::project::OVERVIEW_GROUP, o.rep.0);
        if members.len() != parts + 1 || groups.get(name.as_str()).is_none_or(|g| *g != members) {
            problems.push(format!("the node's overview of representation {} is not grouped with exactly its parts", o.rep));
        }
    }
    for (rep, parts) in &single_line {
        wanted_groups += 1;
        let item = doc.representations().get(rep).and_then(|r| r.items.first()).and_then(|i| map.item(*i));
        let members: BTreeSet<Handle> = item.into_iter().chain(parts.iter().filter_map(|p| map.reference(*rep, p.index))).collect();
        let name = format!("{ECAD_PREFIX}{}{:032x}", crate::project::SINGLE_LINE_GROUP, rep.0);
        if members.len() != parts.len() + 1 || groups.get(name.as_str()).is_none_or(|g| *g != members) {
            problems.push(format!("the single-line drawing of representation {rep} is not grouped with exactly its parts"));
        }
    }
    let labels = panel_seen.iter().filter(|(of, parts)| matches!(of, crate::panel::draw::PanelObject::Label(_)) && **parts > 1);
    for (of, parts) in labels {
        wanted_groups += 1;
        let members: BTreeSet<Handle> = (0..*parts).filter_map(|i| map.panel(*of, i)).collect();
        if members.len() != *parts || !groups.values().any(|g| *g == members) {
            problems.push("a panel label is not grouped with exactly its parts".into());
        }
    }
    for (of, parts) in panel_seen.iter().filter(|(_, parts)| **parts > 1) {
        let Some(name) = crate::panel::draw::group_name(doc, *of) else { continue };
        wanted_groups += 1;
        let members: BTreeSet<Handle> = (0..*parts).filter_map(|i| map.panel(*of, i)).collect();
        let name = format!("{ECAD_PREFIX}{name}");
        if members.len() != *parts || groups.get(name.as_str()).is_none_or(|g| *g != members) {
            problems.push(format!("{of:?} is not grouped with exactly its parts"));
        }
    }
    if groups.len() != wanted_groups {
        problems.push(format!("{} ECAD groups in the drawing, {wanted_groups} expected", groups.len()));
    }
    v.groups = wanted_groups;

    // 6. Relationships points_shown on the page: a route end on a connection point drawn here ends on a
    //    terminal position read from the drawing (markers and symbol blocks), not from the document.
    let mut drawn_connection_points: Vec<Pt> = entities.values().filter_map(|e| marker_position(e)).collect();
    drawn_connection_points.extend(entities.values().flat_map(|e| block_connection_points(drawing, e)));
    for rid in doc.routes_on(page) {
        let Some(c) = doc.routes().get(&rid) else { continue };
        let Some((item, _)) = doc.representations_of(ecad_model::Subject::Route(rid)).find_map(|(_, r)| r.items.first().map(|i| (*i, r))) else {
            continue;
        };
        let Some(e) = map.item(item).and_then(|h| entities.get(&h)) else { continue };
        let Some(path) = item_from(doc, page, &plain(e), order_of(e.handle)).ok().and_then(|i| match i.kind {
            ItemKind::Primitive(p) => p.path_ends(),
            ItemKind::Symbol(_) => None,
        }) else {
            problems.push(format!("route {rid} is not a path in the drawing"));
            continue;
        };
        for (end, landed) in End::BOTH.into_iter().zip(c.ends) {
            let Some(t) = landed.point() else { continue };
            if !points_shown.iter().any(|(x, _, _)| *x == t) {
                continue;
            }
            v.attached_ends += 1;
            let at = if end == End::A { path.0 } else { path.1 };
            if !drawn_connection_points.iter().any(|p| near(*p, at)) {
                problems.push(format!("route {rid} end {end:?} is on a connection point but not drawn on it"));
            }
        }
    }
    v.items = items;
    v.problems = problems;
    v
}

/// What a computed entity draws, for comparing multisets: its kind, lineweight and colour. An image's is the same whether
/// or not its bytes are there.
fn computed_key(e: &Entity) -> String {
    if let EntityKind::Picture(p) = &e.kind
        && p.source.bytes.is_some()
    {
        let mut bare = e.clone();
        if let EntityKind::Picture(p) = &mut bare.kind {
            p.source.bytes = None;
        }
        return computed_key(&bare);
    }
    format!("{:?} {:?} {:?} {}", e.kind, e.common.lineweight, e.common.color, e.common.layer)
}
