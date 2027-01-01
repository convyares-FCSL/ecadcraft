//! The Devices feed (`DevicesFeed`): what a commit could change in the Devices
//! list and the symbol search ([`DeviceTouch`]), for the change log.
//!
//! # Update map
//! Before the ops (each looked up on the document before them):
//! - A device created, deleted or changed, its definition switched, or any property of it
//!   written (every area: the list shows its fields and properties): that device.
//! - A representation linked, unlinked or changed: the devices it shows, before and after.
//! - An item changed in place: the device its representation shows (a symbol moved).
//! - A project symbol's version embedded or removed: the devices showing its lineage ("update
//!   available").
//! - A frame effect (`title_blocks::frame_reach_of`): the devices on the pages it reaches, or every
//!   page's places (`pages`) when it reaches any page.
//! - A page changed in place: its number or sheet, the devices on it; its folder, see below.
//! - A page or a folder added, removed or moved, or a page refiled: the book order may change.
//!   The book positions before are kept, and after the commit the devices on every page whose
//!   position changed are added.
//! - The project settings: `settings` (the symbol search's prefixes and next tags); the sheet,
//!   the length unit or the reference style also `pages`.
//! - A device given another tag or location: its sub-parts and its PLC slots too, which are named by it. Another
//!   separator between a device and its sub-part, or other words or another choice for the name of a PLC slot: every
//!   sub-part and slot.
//! - A location or function renamed, added or removed in the project's lists: the devices storing it.
//! - Every other effect (wires, ends, cables, members, connection points, layers, plain item adds
//!   and removes, styles other than frames, the rest of the project's own data, versions) changes nothing.
//!
//! After the commit it notes nothing: the numbering pass's ops renumber wires only.
//!
//! It keeps the change log's [`DeviceTouch`] of the last commit, which `Views::finish` takes.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::{AreaSet, Effect};
use ecad_model::document::view::{DerivedView, NoteCx, Outcome, Phase, ViewScope};
use ecad_model::{DeviceId, Document, ObjectRef, PageId, Subject};

use crate::title_blocks::{Reach, frame_reach_of};
use crate::views::Inputs;

/// The project's settings that sub-parts and PLC slots are named with.
const NAMED_WITH: [&ecad_model::registry::Entry; 3] =
    [&crate::defaults::print::SUB_SEPARATOR, &crate::defaults::plc::SLOT_TAG, &crate::defaults::plc::SLOT_NAME];

/// The Devices feed.
#[derive(Debug, Default)]
pub(crate) struct DevicesFeed {
    touch: DeviceTouch,
}

impl DevicesFeed {
    /// The last commit's touch, taken for the change log.
    pub(crate) fn take(&mut self) -> DeviceTouch {
        std::mem::take(&mut self.touch)
    }
}

/// What the Devices list must read again.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct DevicesScope {
    pub touch: DeviceTouch,
    /// The book positions before the ops, kept when an effect may move pages.
    pub book_before: Option<BTreeMap<PageId, usize>>,
    /// The devices given another tag or location: their sub-parts and PLC slots are named by it.
    pub parents: BTreeSet<DeviceId>,
    /// What every sub-part's or PLC slot's name is printed with changed.
    pub all_named: bool,
}

impl ViewScope for DevicesScope {
    fn is_empty(&self) -> bool {
        self.touch.leaves_search() && self.book_before.is_none() && !self.all_named
    }

    fn is_all(&self) -> bool {
        false
    }
}

/// The devices shown on `page` of `doc`.
fn on_page(doc: &Document, page: PageId, out: &mut BTreeSet<DeviceId>) {
    for (_, r) in doc.representations_on(page) {
        if let Subject::Device(c) = r.subject {
            out.insert(c);
        }
    }
}

impl<'i> DerivedView<Inputs<'i>> for DevicesFeed {
    type Scope = DevicesScope;
    const NAME: &'static str = "devices";
    const AREAS: AreaSet = AreaSet::ALL;

    fn note(&self, cx: &NoteCx<'_>, effect: &Effect<'_>, scope: &mut DevicesScope) {
        if cx.phase != Phase::Before {
            return;
        }
        let doc = cx.doc;
        let t = &mut scope.touch;
        // A frame decides its pages' grids, so the places of
        // the devices on them.
        match frame_reach_of(doc, effect) {
            Reach::Pages(ps) => {
                for p in ps {
                    on_page(doc, p, &mut t.devices);
                }
            }
            Reach::Wide => t.pages = true,
            Reach::NotFrame | Reach::Unchanged => {}
        }
        let mut subject = |s: &Subject| {
            if let Subject::Device(c) = s {
                t.devices.insert(*c);
            }
        };
        let mut moves = false;
        match effect {
            // A device link is not shown in the list.
            Effect::DeviceLink { .. } => {}
            Effect::Device { id, before, after } => {
                subject(&Subject::Device(*id));
                if before.map(crate::locations::sub_parts_read) != after.map(crate::locations::sub_parts_read) {
                    scope.parents.insert(*id);
                }
            }
            Effect::DeviceDefinition { id, .. } => subject(&Subject::Device(*id)),
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if NAMED_WITH.iter().any(|e| key.raw == e.key) => {
                scope.all_named = true;
            }
            Effect::Prop { object: ObjectRef::Device(c), .. } => subject(&Subject::Device(*c)),
            Effect::Rep { before, after, .. } => {
                for r in before.iter().chain(after.iter()) {
                    subject(&r.subject);
                }
            }
            Effect::Item { id, before: Some(_), after: Some(_) } => {
                if let Some((_, r)) = doc.representation_of_item(*id) {
                    subject(&r.subject);
                }
            }
            // A project symbol's new or removed version changes "update available" on
            // the devices showing its lineage.
            Effect::Definition { before, after, .. } => {
                let origin = after.or(*before).and_then(|d| d.origin.as_ref()).filter(|o| o.library == crate::symbols::project::PROJECT_SYMBOLS);
                if let Some(o) = origin {
                    for v in crate::symbols::project::versions_of(doc, o.definition) {
                        for item in doc.items_using(v.id) {
                            if let Some((_, r)) = doc.representation_of_item(item) {
                                subject(&r.subject);
                            }
                        }
                    }
                }
            }
            // A page's number or sheet changes the place of the symbols on it; the book
            // order (folders) may change every place.
            Effect::Page { id, before: Some(b), after: Some(a), index_before: None, index_after: None } => {
                let ch = b.change(a);
                if ch.number || ch.sheet {
                    on_page(doc, *id, &mut t.devices);
                }
                moves = ch.folder;
            }
            Effect::Page { .. } | Effect::Folder { .. } => moves = true,
            Effect::Settings { before, after } => {
                t.settings = true;
                if before.sheet != after.sheet || before.length_unit != after.length_unit || before.reference_style != after.reference_style {
                    t.pages = true;
                }
            }
            Effect::Item { .. }
            | Effect::Prop { .. }
            | Effect::Layer { .. }
            | Effect::ConnectionPoint { .. }
            | Effect::Wire { .. }
            | Effect::Route { .. }
            | Effect::Cable { .. }
            | Effect::Version { .. }
            | Effect::Style { .. }
            | Effect::Standard { .. }
            | Effect::FieldRule { .. }
            | Effect::CheckChoice
            | Effect::BomOrder
            | Effect::OutputSet
            | Effect::Report
            | Effect::Aid { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::Attachment { .. }
            | Effect::PlacedImage { .. } => {}
            Effect::Project { .. } => {}
            // An entry reads otherwise: the devices storing it, or one under it, show that.
            Effect::Designation { .. } => {
                use crate::locations::designations::{Aspect, changed_entries, device_keys};
                let changed: BTreeSet<String> = Aspect::ALL.into_iter().flat_map(|a| changed_entries(doc, effect, a)).collect();
                if !changed.is_empty() {
                    for (c, x) in doc.devices() {
                        if device_keys(x).iter().any(|(_, v)| changed.contains(v)) {
                            t.devices.insert(*c);
                        }
                    }
                }
            }
        }
        if moves && scope.book_before.is_none() {
            scope.book_before = Some(ecad_model::document::book::Book::of(doc).positions.clone());
        }
    }

    fn update(&mut self, doc: &Document, scope: DevicesScope, _cx: &Inputs<'i>) -> Outcome {
        let DevicesScope { mut touch, book_before, parents, all_named } = scope;
        // Pages whose book position changed: only their symbols' places and order may differ; a
        // rename in place or an append moves none.
        if let Some(before) = book_before {
            let after = &ecad_model::document::book::Book::of(doc).positions;
            for (p, i) in &before {
                if after.get(p) != Some(i) {
                    on_page(doc, *p, &mut touch.devices);
                }
            }
        }
        if all_named || !parents.is_empty() {
            let of = |d: &ecad_model::Device| match node_of(d) {
                Some(node) => all_named || parents.contains(&node),
                None => all_named && d.part_of.is_some(),
            };
            touch.devices.extend(doc.devices().iter().filter(|(_, d)| of(d)).map(|(c, _)| *c));
            touch.devices.extend(parents.iter().flat_map(|p| doc.all_sub_parts_of(*p)));
        }
        self.touch = touch;
        Outcome::default()
    }

    fn verify(&self, _doc: &Document, _cx: &Inputs<'i>) -> Option<String> {
        None
    }
}

/// What a change could change in the Devices list (act only on the ops that
/// matter): the devices whose row or symbol rows may differ, and whether page numbers moved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceTouch {
    pub devices: BTreeSet<DeviceId>,
    /// Pages were added, removed, moved or renamed: the `/page.column` texts may differ.
    pub pages: bool,
    /// The project settings changed (tag prefixes, padding): the Devices list shows none of them,
    /// but the symbol search's prefixes and next tags may differ.
    pub settings: bool,
}

impl DeviceTouch {
    /// Nothing in the list can differ.
    pub fn is_empty(&self) -> bool {
        self.devices.is_empty() && !self.pages
    }

    /// Nothing the symbol search shows can differ (its rows and its second step): no device, no
    /// page and no setting was touched.
    pub fn leaves_search(&self) -> bool {
        self.is_empty() && !self.settings
    }
}

/// The node whose slot device `d` is.
pub(crate) fn node_of(d: &ecad_model::Device) -> Option<DeviceId> {
    if let ecad_model::DeviceType::PlcSlot(m) = &d.device_type { m.node } else { None }
}
