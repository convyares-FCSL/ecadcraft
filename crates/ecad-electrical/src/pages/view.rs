//! The drawn pages' feed (`PagesView`): the pages whose drawing a commit could
//! change, for the change log and the redraw, and the pages its ops name directly, one of which an
//! undo or redo brings to the front ([`PagesView::take_named`]). It keeps nothing between commits.
//!
//! # Update map
//! Before the commit, for the ops given to `begin`, each looked up on the document before them:
//! - An item, a representation or a route added, removed or changed: its pages, before and after
//!   (also the pages the ops name).
//! - A symbol of a PLC slot drawn, moved or removed: every page the slot is on, as each says where the rest is, and those
//!   of the slots its node's rail may feed from it.
//! - A page changed in place: that page, and when its number changed the page before it in book
//!   order (its Next box); its folder changed: every page (the book order).
//! - A property of a page: that page.
//! - A device changed, its definition switched or a property of it written: the pages of its
//!   symbols; a node's tag or a PLC slot's place also its slots' pages
//!   (`crate::plc::pages_touched`, `crate::plc::pages_modified`, walking the node's slots
//!   through the document's index). A continuation made or removed: nothing (its own symbol
//!   ops and the reference index name its pages). A name or kind written on a device that is
//!   not a continuation: every page.
//! - A device's tag or a connection point changed while wire ends show where they go
//!   (`wiring.label_ends`): also the pages of the wires that end there.
//! - An enclosure or a panel item added, removed or changed: its enclosure's panel layout page.
//! - A new device, connection point, wire or definition: nothing (it is drawn through the objects
//!   that show it). A connection point removed or relabelled: its device's symbols' pages.
//! - A wire removed: the pages of the routes at its ends; changed, or a property of it written:
//!   the pages its labels are on.
//! - A cable changed: its slashes' pages and its cores' pages; its cores changed: every page.
//! - A definition removed that nothing shows after the transaction: nothing.
//! - The project's data: the pages of the devices, boxes and pages storing a renamed list entry;
//!   every page when the info, the revisions or a default is changed.
//! - A project property: a tag-numbering high mark, a connector default (`ConnectorsView` names
//!   those pages) or a strip accessory default: nothing; any other: every page. A standard's value
//!   is a project property while the project holds no value of its own.
//! - A style record: its users' pages (`crate::styles::pages_touched`); the standard's header:
//!   nothing.
//! - Every other effect (a page, layer or folder added, removed or moved, a device deleted, a
//!   cable made or removed, a cable property, the settings, a version): every page.
//!
//! After the commit, the effects past those the Before phase saw (the transaction's extension: the
//! wire rewrite, and the numbering pass), each looked up on the
//! document after them: a wire made or removed, the pages of the routes at its ends; changed, or
//! a property of it written, the pages its labels are on. Nothing else.

use std::collections::BTreeSet;

use ecad_model::document::effect::{AreaSet, Effect, Effects};
use ecad_model::document::view::{DerivedView, NoteCx, Outcome, PageSet, Phase, ViewScope};
use ecad_model::objects::fields::Object;
use ecad_model::{DefinitionId, Document, ItemKind, ObjectRef, Op, PageId, Subject};

use crate::views::Inputs;

/// The drawn pages' feed.
#[derive(Debug)]
pub struct PagesView {
    named: BTreeSet<PageId>,
    /// The registry whose entries and catalogues a style or standard change is read against.
    registry: &'static ecad_model::registry::data::Registry,
}

impl PagesView {
    /// The feed, reading style and standard changes against `registry`.
    pub fn new(registry: &'static ecad_model::registry::data::Registry) -> Self {
        PagesView { named: BTreeSet::new(), registry }
    }

    /// The pages the last commit's ops named directly, taken for the change log.
    pub fn take_named(&mut self) -> BTreeSet<PageId> {
        std::mem::take(&mut self.named)
    }
}

/// What the pages' feed found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagesScope {
    /// The pages whose drawing could change.
    pub pages: PageSet,
    /// The pages the ops name directly (items and representations).
    pub named: BTreeSet<PageId>,
    /// The nets gone through for the overviews of PLC nodes, before the edit and after it.
    nets: BTreeSet<ecad_model::NetKey>,
    nets_after: BTreeSet<ecad_model::NetKey>,
    /// How many effects the Before phase saw; the After phase reads only those past them.
    seen: usize,
    /// How many effects the After phase has been given so far.
    after: usize,
}

impl Default for PagesScope {
    fn default() -> Self {
        PagesScope {
            pages: PageSet::Only(BTreeSet::new()),
            named: BTreeSet::new(),
            nets: BTreeSet::new(),
            nets_after: BTreeSet::new(),
            seen: 0,
            after: 0,
        }
    }
}

impl ViewScope for PagesScope {
    fn is_empty(&self) -> bool {
        self.pages.is_empty() && self.named.is_empty()
    }

    fn is_all(&self) -> bool {
        self.pages.as_option().is_none()
    }
}

/// Add `pages` to `set`.
fn extend(set: &mut PageSet, pages: impl IntoIterator<Item = PageId>) {
    for p in pages {
        set.insert(p);
    }
}

/// The pages of `s`'s representations in `doc`, and of a device's outlines, which say its tag.
fn subject_pages(doc: &Document, s: Subject) -> impl Iterator<Item = PageId> + '_ {
    let outlines = if let Subject::Device(c) = s { doc.outlines_of(c) } else { Vec::new() };
    let drawn = outlines.into_iter().flat_map(|a| doc.representations_of(Subject::Aid(a)));
    let laid = if let Subject::Device(c) = s { laid_page(doc, c) } else { None };
    doc.representations_of(s).chain(drawn).map(|(_, r)| r.page).chain(laid)
}

/// The panel layout page busbar `c` is laid on.
fn laid_page(doc: &Document, c: ecad_model::DeviceId) -> Option<PageId> {
    crate::panel::busbar_place(doc, c).and_then(|(_, it)| crate::panel::page_of(doc, it.enclosure))
}

/// The panel layout pages of the busbars a wire, changing from `before` to `after`, is or was a run of: with Auto ends they lie across
/// the devices their runs join.
fn run_pages(doc: &Document, before: Option<&ecad_model::Wire>, after: Option<&ecad_model::Wire>, out: &mut PageSet) {
    extend(out, before.into_iter().chain(after).filter_map(|w| w.busbar).filter_map(|b| laid_page(doc, b)));
}

/// The pages where the routes landing on connection points `points` are drawn (a wire's labels),
/// through the index.
pub fn points_pages(doc: &Document, points: &[ecad_model::ConnectionPointId]) -> BTreeSet<PageId> {
    points.iter().flat_map(|t| doc.routes_at(*t)).filter_map(|r| doc.routes().get(&r).map(|x| x.page)).collect()
}

/// The pages where a wire's other end names one of connection points `points` (`wiring.label_ends`).
fn far_end_pages(doc: &Document, points: impl IntoIterator<Item = ecad_model::ConnectionPointId>, out: &mut PageSet) {
    if !crate::defaults::wires::label_shows(doc).ends {
        return;
    }
    for (w, _) in points.into_iter().flat_map(|t| doc.ends_at(t)) {
        extend(out, doc.wires().get(&w).map(|w| points_pages(doc, &w.ends)).unwrap_or_default());
    }
}

/// [`far_end_pages`] of every point of device `c` and of its sub-parts, which print its tag.
fn far_ends_of(doc: &Document, c: ecad_model::DeviceId, out: &mut PageSet) {
    for d in std::iter::once(c).chain(doc.all_sub_parts_of(c)) {
        far_end_pages(doc, doc.connection_points_of(d).map(|(t, _)| t), out);
    }
}

/// Whether definition `id` is shown by nothing after `effects` (its last copies
/// moved off it or removed in the same transaction); `doc` is the document before them.
fn unused_after(doc: &Document, id: DefinitionId, effects: &Effects<'_>) -> bool {
    let item_left = |i: &ecad_model::ItemId| {
        // Removed, or changed to show another definition.
        !effects.iter().any(|e| {
            if let Effect::Item { id: x, before, after } = e {
                x == i
                    && match after {
                        None => true,
                        Some(a) => before.is_some() && !matches!(&a.kind, ItemKind::Symbol(sym) if sym.definition == id),
                    }
            } else {
                false
            }
        })
    };
    let comp_left = |c: &ecad_model::DeviceId| {
        // Deleted, or switched to another definition.
        !effects.iter().any(|e| {
            if let Effect::Device { id: x, after: None, .. } = e {
                x == c
            } else if let Effect::DeviceDefinition { id: x, after, .. } = e {
                x == c && *after != Some(id)
            } else {
                false
            }
        })
    };
    !doc.items_using(id).iter().any(item_left) && !doc.components_using(id).iter().any(comp_left)
}

/// Whether a project property write of `key` is drawn on no page (`false`: on every page).
fn project_key_drawn_nowhere(key: ecad_model::document::effect::Key<'_>) -> bool {
    let area = key.area;
    // A connector default's pages come from `ConnectorsView`.
    area == ecad_model::naming::keys::Area::Connector
}

/// What a change of the project's data redraws.
fn project_pages(before: &ecad_model::document::project::Project, after: &ecad_model::document::project::Project, out: &mut PageSet) {
    use crate::locations::designations::{Aspect, default_key};
    // The info and the revision rows are drawn in every page's frame, a new default on every page that sets none.
    let defaults = Aspect::ALL.into_iter().any(|a| default_key(before, a) != default_key(after, a));
    if before.info != after.info || before.revisions != after.revisions || defaults {
        *out = PageSet::All;
    }
}

/// What a change of a location or function redraws, read in `doc` before it: the pages that are in it or in one
/// under it, and those that show a device or a box that is.
fn designation_pages(doc: &Document, effect: &Effect<'_>, out: &mut PageSet) {
    use crate::locations::designations::{Aspect, box_key, changed_entries, default_key, device_keys, inherited_key};
    let reads = !matches!(effect, Effect::Designation { before: Some(b), after: Some(a) } if b.reads_as(a));
    for a in Aspect::ALL {
        let changed: BTreeSet<String> = changed_entries(doc, effect, a).into_iter().collect();
        if changed.is_empty() {
            continue;
        }
        for (b, x) in doc.aids() {
            if x.as_box().and_then(|x| box_key(x, a)).is_some_and(|k| changed.contains(&k)) {
                extend(out, subject_pages(doc, Subject::Aid(*b)));
            }
        }
        // A description is drawn on a box's label alone.
        if !reads {
            continue;
        }
        if default_key(doc.project(), a).is_some_and(|k| changed.contains(&k)) {
            *out = PageSet::All;
            return;
        }
        for (c, x) in doc.devices() {
            if device_keys(x).iter().any(|(_, v)| changed.contains(v)) {
                extend(out, subject_pages(doc, Subject::Device(*c)));
                sub_part_pages(doc, *c, out);
            }
        }
        extend(out, doc.pages().keys().copied().filter(|p| inherited_key(doc, *p, a).is_some_and(|k| changed.contains(&k))));
    }
}

/// The pages of every sub-part below device `c`: each prints its device's tag, after its device's function and location
/// where the page has others.
fn sub_part_pages(doc: &Document, c: ecad_model::DeviceId, out: &mut PageSet) {
    for s in doc.all_sub_parts_of(c) {
        extend(out, subject_pages(doc, Subject::Device(s)));
    }
}

/// The Before phase: what `effect` could redraw, read in `doc` before the ops.
fn before(doc: &Document, registry: &ecad_model::registry::data::Registry, effects: &Effects<'_>, effect: &Effect<'_>, scope: &mut PagesScope) {
    let out = &mut scope.pages;
    extend(out, crate::plc::drawn_overview::pages_touched(doc, effect, &mut scope.nets));
    extend(out, crate::single_line::pages_touched(doc, effect));
    if let Effect::Wire { before, after, .. } = effect {
        run_pages(doc, *before, *after, out);
    }
    match effect {
        // A device link is a relationship, drawn on no page.
        Effect::DeviceLink { .. } => {}
        Effect::Item { id, before, after } => {
            for p in before.iter().chain(after.iter()).map(|i| i.page) {
                out.insert(p);
                scope.named.insert(p);
            }
            // Moved: its place is said on the slot's other pages.
            if let Some((_, r)) = doc.representation_of_item(*id) {
                extend(out, crate::plc::terminals::pages_naming(doc, r));
            }
        }
        Effect::Rep { before, after, .. } => {
            for r in before.iter().chain(after.iter()) {
                extend(out, crate::plc::terminals::pages_naming(doc, r));
            }
            for p in before.iter().chain(after.iter()).map(|r| r.page) {
                out.insert(p);
                scope.named.insert(p);
            }
        }
        Effect::Route { before, after, .. } => extend(out, before.iter().chain(after.iter()).map(|r| r.page)),
        // A continuation's partners list it on their pages (the
        // reference index's part), and its own pages come from its representation effects. A
        // location box's pages likewise (its label and the tag prefixes of the devices inside are
        // drawn on its own pages only).
        Effect::Aid { before: None, .. } | Effect::Aid { after: None, .. } => {}
        // A continuation renamed or captioned, a box's values changed: its own pages
        Effect::Aid { id, .. } => extend(out, subject_pages(doc, Subject::Aid(*id))),
        // A loose part is drawn on no page.
        Effect::LoosePart { .. } => {}
        // An enclosure or a panel item is drawn on its enclosure's panel layout pages (`every_view` adds the detail views).
        Effect::Enclosure { id, .. } => extend(out, crate::panel::page_of(doc, *id)),
        Effect::PanelItem { before, after, .. } => {
            extend(out, before.iter().chain(after.iter()).filter_map(|it| crate::panel::page_of(doc, it.enclosure)));
        }
        // An underlay is drawn on its own page.
        Effect::Underlay { before, after, .. } => extend(out, before.iter().chain(after.iter()).map(|u| u.page)),
        // A logo is on every page of its frames.
        Effect::Image { id, .. } if crate::images::is_logo(doc, *id) || !crate::images::title_blocks_with(doc, *id).is_empty() => *out = PageSet::All,
        // Its copies on pages, wherever its picture changed.
        Effect::Image { id, .. } => extend(out, doc.placed_images().values().filter(|p| p.image == *id).map(|p| p.page)),
        // A test is on no page.
        Effect::Attachment { .. } => {}
        Effect::PlacedImage { before, after, .. } => extend(out, before.iter().chain(after.iter()).map(|p| p.page)),
        Effect::Device { id, before: None, after: Some(_) } if !doc.devices().contains_key(id) => {}
        Effect::Wire { id, before: None, after: Some(_) } if !doc.wires().contains_key(id) => {}
        Effect::Wire { before: Some(w), after: None, .. } => extend(out, points_pages(doc, &w.ends)),
        Effect::Wire { id, before: Some(_), after: Some(_) } => extend(out, crate::wires::routes::wire_pages(doc, *id)),
        Effect::Prop { object: ObjectRef::Wire(c), .. } => extend(out, crate::wires::routes::wire_pages(doc, *c)),
        // A connection point relabelled (removed and added) is drawn by its device's
        // symbols only. A new one is drawn through its device.
        Effect::ConnectionPoint { id, before: None, after: Some(_) } if !doc.connection_points().contains_key(id) => {}
        Effect::ConnectionPoint { id, before, after } => {
            far_end_pages(doc, [*id], out);
            for t in before.iter().chain(after.iter()) {
                extend(out, subject_pages(doc, t.owner.subject()));
            }
        }
        Effect::Definition { id, before: None, after: Some(_) } if !doc.definitions().contains_key(id) => {}
        // A superseded version nothing shows after the transaction is drawn
        // nowhere; its last copies' own effects name their pages.
        Effect::Definition { id, before: Some(_), after: None } if unused_after(doc, *id, effects) => {}
        // A page's own properties show in its frame. A folder move changes the book
        // order (Next boxes, unnumbered pages) anywhere.
        Effect::Page { id: p, before: Some(b), after: Some(a), index_before: None, index_after: None } => {
            let ch = b.change(a);
            if ch.folder {
                *out = PageSet::All;
                return;
            }
            out.insert(*p);
            // The page before it in book order shows its number in its Next box.
            if ch.number {
                let book = ecad_model::document::book::Book::of(doc);
                if let Some(prev) = book.position(*p).and_then(|i| i.checked_sub(2)).and_then(|i| book.order.get(i)) {
                    out.insert(*prev);
                }
                // A slot's cells on other pages say its number for a terminal drawn on it.
                for (_, r) in doc.representations_on(*p) {
                    extend(out, crate::plc::terminals::pages_naming(doc, r));
                }
            }
        }
        Effect::Prop { object: ObjectRef::Page(p), .. } => out.insert(*p),
        // A symbol's own texts are drawn beside it alone.
        Effect::Prop { object: ObjectRef::Device(_), key, .. } if crate::devices::text_place::symbol_of_key(key.raw).is_some() => {
            let rep = crate::devices::text_place::symbol_of_key(key.raw);
            extend(out, rep.and_then(|r| doc.representations().get(&r)).map(|r| r.page));
        }
        // A device's tag is drawn beside each of its symbols.
        Effect::Prop { object: ObjectRef::Device(c), key, after, .. } => {
            extend(out, subject_pages(doc, Subject::Device(*c)));
            // A node's tag shows in its slots' captions, and a
            // slot's number or size moves the addresses of the slots after it.
            extend(out, crate::plc::pages_touched(doc, None, *c, key.raw, *after));
        }
        Effect::DeviceDefinition { id, .. } => extend(out, subject_pages(doc, Subject::Device(*id))),
        // A device's typed fields show beside its symbols; a PLC node's or slot's
        // fields on its node's slots' pages.
        Effect::Device { id: c, before: Some(b), after: Some(a) } => {
            extend(out, subject_pages(doc, Subject::Device(*c)));
            if b.tag != a.tag {
                far_ends_of(doc, *c, out);
                extend(out, crate::plc::pages_touched(doc, None, *c, ecad_model::naming::tag::TAG_KEY, a.tag()));
            }
            if crate::locations::sub_parts_read(b) != crate::locations::sub_parts_read(a) {
                sub_part_pages(doc, *c, out);
            }
            if crate::plc::is_plc(b) || crate::plc::is_plc(a) {
                extend(out, crate::plc::pages_modified(doc, None, *c, b, a));
            }
        }
        // A cable's fields are drawn by its slashes and its cores' lines; a
        // change of its cores redraws every page.
        Effect::Cable { id, before: Some(b), after: Some(a) } => {
            if b.cores != a.cores {
                *out = PageSet::All;
                return;
            }
            extend(out, subject_pages(doc, Subject::Cable(*id)));
            for m in &a.cores {
                extend(out, crate::cables::member_pages(doc, m));
            }
        }
        Effect::Project { before, after } => project_pages(before, after, out),
        Effect::Designation { .. } => designation_pages(doc, effect, out),
        Effect::Prop { object: ObjectRef::Project, key, .. } => {
            if !project_key_drawn_nowhere(*key) {
                *out = PageSet::All;
            }
        }
        // A standard's value acts like a project-level write of its key, and changes nothing on
        // a page while the project holds its own value.
        Effect::Prop { object: ObjectRef::Standard, key, .. } => {
            let hidden = registry.find(key.raw).is_some_and(|e| {
                ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).from == ecad_model::registry::Source::Project
            });
            if !hidden && !project_key_drawn_nowhere(*key) {
                *out = PageSet::All;
            }
        }
        // A style record marks its users' pages (every page when the
        // project's choice resolves to it); the standard's header none.
        Effect::Style { layer, catalogue, id, before, after } => {
            let op = Op::SetStyle { layer: *layer, catalogue: *catalogue, id: (*id).clone(), before: before.cloned(), after: after.cloned() };
            match crate::styles::pages_touched(doc, registry, &op) {
                Some(ps) => extend(out, ps),
                None => *out = PageSet::All,
            }
        }
        // The pages of the wires that take from a potential changed so are added by what follows them ([`crate::wires::given`]).
        Effect::Settings { before, after } if before.rewired(after).is_some() => {}
        // Any page may have one.
        Effect::FieldRule { field, .. } if is_drawn_field(*field) => *out = PageSet::All,
        // The other user fields are columns of the reports.
        Effect::FieldRule { field, .. } if field.user_no().is_some() => extend(out, report_pages(doc)),
        Effect::Report => extend(out, report_pages(doc)),
        Effect::Standard { .. } | Effect::FieldRule { .. } | Effect::CheckChoice | Effect::BomOrder | Effect::OutputSet => {}
        Effect::Page { .. }
        | Effect::Layer { .. }
        | Effect::Device { .. }
        | Effect::Wire { .. }
        | Effect::Definition { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. } => *out = PageSet::All,
    }
}

/// Whether `field` may be drawn on a page: a title block may show a page's user field, and one that prints stands beside a
/// connector's or a PLC slot's symbol or on a location's box.
pub(crate) fn is_drawn_field(field: ecad_model::objects::fields::FieldId) -> bool {
    field.user_no().is_some() && matches!(field.object(), Object::Page | Object::Connector | Object::Plc | Object::Designation)
}

/// The pages of the reports.
fn report_pages(doc: &Document) -> impl Iterator<Item = PageId> {
    doc.pages().iter().filter(|(_, p)| p.kind.report().is_some()).map(|(id, _)| *id)
}

/// The After phase, for an effect of the transaction's extension: the wire labels it moves and the
/// busbars whose runs it changes, read in `doc` after the commit.
fn extension(doc: &Document, effect: &Effect<'_>, scope: &mut PagesScope) {
    let out = &mut scope.pages;
    extend(out, crate::plc::drawn_overview::pages_touched(doc, effect, &mut scope.nets_after));
    extend(out, crate::single_line::pages_touched(doc, effect));
    if let Effect::Wire { before, after, .. } = effect {
        run_pages(doc, *before, *after, out);
    }
    match effect {
        Effect::DeviceLink { .. } => {}
        Effect::Prop { object: ObjectRef::Wire(c), .. } | Effect::Wire { id: c, before: Some(_), after: Some(_) } => {
            extend(out, crate::wires::routes::wire_pages(doc, *c));
        }
        // The rewrite's wires: labelled on the routes at their ends.
        Effect::Wire { before: Some(w), after: None, .. } | Effect::Wire { before: None, after: Some(w), .. } => {
            extend(out, points_pages(doc, &w.ends));
        }
        Effect::Wire { .. }
        | Effect::Prop { .. }
        | Effect::Page { .. }
        | Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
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
        | Effect::PlacedImage { .. } => {}
    }
}

impl<'i> DerivedView<Inputs<'i>> for PagesView {
    type Scope = PagesScope;
    const NAME: &'static str = "pages";
    const AREAS: AreaSet = AreaSet::ALL;

    fn note(&self, cx: &NoteCx<'_>, effect: &Effect<'_>, scope: &mut PagesScope) {
        match cx.phase {
            Phase::Before => {
                scope.seen += 1;
                if !scope.is_all() {
                    // The effect's own pages are gathered apart, so that the views of their enclosures are looked up for
                    // these alone and not for every page gathered so far.
                    let so_far = std::mem::replace(&mut scope.pages, PageSet::Only(BTreeSet::new()));
                    before(cx.doc, self.registry, cx.effects, effect, scope);
                    every_view(cx.doc, &mut scope.pages);
                    let own = std::mem::replace(&mut scope.pages, so_far);
                    scope.pages.union(own);
                } else if let Effect::Item { before, after, .. } = effect {
                    scope.named.extend(before.iter().chain(after.iter()).map(|i| i.page));
                } else if let Effect::Rep { before, after, .. } = effect {
                    scope.named.extend(before.iter().chain(after.iter()).map(|r| r.page));
                }
            }
            Phase::After => {
                scope.after += 1;
                if scope.after > scope.seen && !scope.is_all() {
                    extension(cx.doc, effect, scope);
                }
            }
        }
    }

    fn update(&mut self, _doc: &Document, scope: PagesScope, _cx: &Inputs<'i>) -> Outcome {
        self.named = scope.named;
        Outcome { pages: scope.pages, ..Outcome::default() }
    }

    fn verify(&self, _doc: &Document, _cx: &Inputs<'i>) -> Option<String> {
        None
    }
}

/// `pages` with every view of each enclosure one of them shows: an enclosure's panel layout pages (its overview and
/// its detail views) all draw from the same records, so redrawing one redraws them all.
fn every_view(doc: &Document, pages: &mut PageSet) {
    let Some(set) = pages.as_option() else { return };
    let enclosures: BTreeSet<_> = set.iter().filter_map(|p| doc.pages().get(p).and_then(|x| x.kind.enclosure())).collect();
    for e in enclosures {
        extend(pages, crate::panel::pages_of(doc, e).collect::<Vec<_>>());
    }
}
