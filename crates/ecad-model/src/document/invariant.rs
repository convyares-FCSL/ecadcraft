//! The document's invariants: the full check and the check scoped to what a transaction touched.
//!
//! [`Document::check`] verifies every invariant over the whole document. [`Document::check_touched`]
//! verifies the same predicates, but only for the objects a transaction created, modified or
//! removed ([`Touched`]) and the objects whose invariants depend on them, found through the
//! reverse indexes (the private `index` module). Its cost follows the size of the change, not of the project.
//!
//! # Why the scoped check is enough
//! Every invariant below relates a fixed, small set of objects. A state that was valid before a
//! transaction can only become invalid where the transaction changed one of those objects. So
//! the scoped check re-checks every invariant instance that involves a touched object: the
//! touched object's own invariants, and those of every object that refers to it (looked up in
//! the end state of the transaction, where any dangling reference would be).
//!
//! | # | Invariant | Objects it relates | Re-checked for |
//! |---|-----------|--------------------|----------------|
//! | I1 | The page order lists each page exactly once | pages, page order | any page added or removed (whole order, which is short) |
//! | I2 | An item's page exists | item → page | touched items; items on a touched page |
//! | I3 | An item's layer exists | item → layer | touched items; items on a touched layer |
//! | I4 | A primitive item's geometry is finite | item | touched items |
//! | I5 | A symbol item's definition exists | item → definition | touched items; items placing a touched definition |
//! | I6 | A symbol item's placement is valid | item | touched items |
//! | I7 | A definition's geometry is finite, its connection point keys are unique, and each bridge key is one of them or a placement key (`.s`, `.p`, a level key); its text slots are finite, for known device texts, one per text; its defaults use the known keys; what it does names its own points, and no two states of one function hold at once; its panel side is well formed and gives a place to its own points alone, one each; it is not derived from its own origin | definition | touched definitions |
//! | I8 | A connection point's device exists | connection point → device | touched connection points; connection points of a touched device |
//! | I9 | A device's definition exists | device → definition | touched devices; devices using a touched definition |
//! | I10 | A representation's subject exists | representation → device, conductor or cable | touched representations; representations of a touched subject |
//! | I11 | A representation's page exists | representation → page | touched representations; representations on a touched page |
//! | I12 | A representation's items exist and lie on its page | representation → items | touched representations; representations listing a touched item |
//! | I13 | An item is listed once, by at most one representation | representation ↔ representation, through an item | touched representations (all listings of each of their items are counted); representations listing a touched item |
//! | I14 | A symbol representation holds exactly one symbol instance and depicts a device, a continuation or (role `cable-mark`) a cable, a cable mark showing an embedded definition with no connection points; without connection points it shows that device's own definition (with them, any embedded definition); only a reference arrow and a cable's reference end have a description; the symbol is made for a schematic | representation → item, representation → device → definition | touched representations; representations listing a touched item; representations of a touched device |
//! | I15 | A drawn representation holds no symbol instance | representation → items | touched representations; representations listing a touched item |
//! | I16 | Connection points belong to a device representation, name that device's connection points and are finite | representation → connection points → device | touched representations; representations placing a touched connection point; representations of a touched device |
//! | I17 | Wire ends attach to existing connection points | conductor → connection point | touched conductors; conductors attached to a touched connection point |
//! | I18 | Cable members exist and are listed once | cable → conductors | touched cables; cables listing a touched conductor |
//! | I19 | The folder order lists each folder exactly once | folders, folder order | any folder added or removed (whole order, which is short) |
//! | I20 | A folder's parent exists, the parents form no cycle and it nests at most 8 deep | folder → parent folders | touched folders, their sub-folders (all levels) and the sub-folders of a removed one |
//! | I21 | A page's `folder` property names an existing folder | page → folder | touched pages and pages whose properties changed; pages in a touched folder |
//! | I22 | The location and function trees are well formed: each id once, every parent there, no entry inside itself, a tag one level with its sign and once under its parent | project | any change to the project's own data |
//! | I23 | A route has 2 to 4096 finite points, lies on an existing page, and its ends land on existing connection points and on other routes of its page | route → page, connection points, routes | touched routes; routes on a touched page, landing on a touched connection point (a cable's or a cable reference's named points count as touched with it) or on a touched route |
//! | I25 | A drawing aid is well formed: a box's panel temperature is a number | aid | touched aids |
//! | I26 | A loose part is well formed: a description, a quantity more than 0 and at most 9 999, whole for pieces | loose part | touched loose parts |
//! | I27 | An enclosure is well formed and names a location entry of the project, which no other enclosure names; a panel layout page shows an existing enclosure, at most one page per enclosure | enclosure → location entry, page → enclosure | any enclosure, panel item, panel layout page, footprint or the project's own data touched (every enclosure and panel layout page: few) |
//! | I28 | A panel item is well formed and in an existing enclosure (a dimension's anchors may be gone: it is then an orphan) | panel item → enclosure | as I27 (every panel item) |
//! | I29 | A footprint depicts a device, lies on a panel layout page, holds no items or connection points and has a valid placement; a device has at most one; its rail is a rail of the page's enclosure on the same face; the footprint role and form go together | representation → device, page, panel item | touched representations; representations of a touched device; representations on every panel layout page when I27 is checked |
//! | I30 | A device's datasheet values are well formed, and only a terminal strip has a pitch | device | touched devices |
//! | I31 | An underlay is well formed and lies on an existing page, at most one per page | underlay → page | any underlay or page touched (every underlay: few) |
//! | I32 | An image is well formed; every image a device links to exists, once each | device → image | touched images; touched devices; every device when an image is removed |
//! | I33 | A placed image is well formed, and its image, page and layer exist | placed image → image, page, layer | any image, placed image, page or layer touched (every placed image: few) |
//! | I34 | An attachment is well formed; no two tests share a name, and there is one shared setup at most | | any attachment touched (all of them: few) |
//!
//! Not invariants of the document: properties (other than a page's `folder`), layer names, project
//! settings. Named versions are
//! checked by the ledger against the transaction's position (it needs the log, not the document).
//!
//! # Safety net
//! The ledger also runs the full check, and compares the kept index with a rebuilt one, after
//! every transaction with the `verify-invariants` cargo feature (on for every `cargo test`
//! through dev-dependencies), when `ECAD_VERIFY_INVARIANTS=1`, and in the debugger's Verify replay,, and treats
//! any disagreement as a bug ([`crate::document::ledger`]).
//!
//! This module changes nothing: it only reads the document.

use std::collections::{BTreeMap, BTreeSet};

use rayon::prelude::*;

use crate::document::effect::{Effect, Effects};
use crate::document::index::referrers;
use crate::document::op::{ObjectRef, Op};
use crate::error::{ModelError, Result};
use crate::geometry::point::PointKey;
use crate::naming::id::{CableId, ConnectionPointId, DefinitionId, DeviceId, FolderId, ItemId, LayerId, PageId, RepresentationId, RouteId, WireId};
use crate::{Cable, ConnectionPoint, Definition, Device, Document, Form, Item, ItemKind, Representation, Subject, Wire};

/// What a transaction created, modified or removed: the input of [`Document::check_touched`].
///
/// # Semantics
/// Only the objects an op names directly. The objects that depend on them are found by
/// [`Document::check_touched`] through the reverse indexes, in the state being checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touched {
    /// A page was added or removed, so the page order changed.
    pub page_order: bool,
    pub pages: BTreeSet<PageId>,
    pub layers: BTreeSet<LayerId>,
    pub items: BTreeSet<ItemId>,
    pub devices: BTreeSet<DeviceId>,
    pub connection_points: BTreeSet<ConnectionPointId>,
    pub representations: BTreeSet<RepresentationId>,
    pub wires: BTreeSet<WireId>,
    pub cables: BTreeSet<CableId>,
    /// Routes drawn, removed or changed.
    pub routes: BTreeSet<RouteId>,
    /// Drawing aids made, removed or changed.
    pub aids: BTreeSet<crate::naming::id::AidId>,
    /// Loose parts made, removed or changed.
    pub loose_parts: BTreeSet<crate::naming::id::LoosePartId>,
    /// Enclosures made, removed or changed.
    pub enclosures: BTreeSet<crate::naming::id::EnclosureId>,
    /// Panel items made, removed or changed.
    pub panel_items: BTreeSet<crate::naming::id::PanelItemId>,
    /// Underlays made, removed or changed.
    pub underlays: BTreeSet<crate::naming::id::UnderlayId>,
    /// An underlay or a page made, removed or changed: I31 is checked for every underlay.
    pub underlay_refs: bool,
    /// Images made, removed or changed.
    pub images: BTreeSet<crate::naming::id::ImageId>,
    /// Attachments made, removed or changed.
    pub attachments: BTreeSet<crate::naming::id::AttachmentId>,
    /// Placed images made, removed or changed.
    pub placed_images: BTreeSet<crate::naming::id::PlacedImageId>,
    /// An image, a placed image, a page or a layer made, removed or changed: I33 is checked for every placed image.
    pub image_refs: bool,
    /// An enclosure, a panel item, a panel layout page (or a page with panel labels) or a footprint made, removed or changed, or the project's
    /// own data changed: I27 to I29 are checked for every panel record.
    pub panel: bool,
    pub definitions: BTreeSet<DefinitionId>,
    /// A folder was added or removed, so the folder order changed.
    pub folder_order: bool,
    pub folders: BTreeSet<FolderId>,
    /// Pages whose properties changed (only I21 depends on them).
    pub page_properties: BTreeSet<PageId>,
    /// The libraries, the standard or a style record changed: their invariants are checked.
    pub styles: bool,
    /// The project's own data changed: I22 is checked.
    pub project: bool,
}

impl Touched {
    /// What `ops` touch, together.
    pub fn of(ops: &[Op]) -> Self {
        let mut t = Touched::default();
        for e in &Effects::of(ops) {
            t.add_effect(e);
        }
        t
    }

    /// Add what `op` touches.
    pub fn add(&mut self, op: &Op) {
        for e in &Effects::of(std::slice::from_ref(op)) {
            self.add_effect(e);
        }
    }

    /// Add what `effect` touches (the invariant check and the derived views share
    /// one classifier).
    pub(crate) fn add_effect(&mut self, effect: &Effect<'_>) {
        match effect {
            Effect::Page { id, before, after, .. } => {
                self.page_order = true;
                self.pages.insert(*id);
                self.underlay_refs = true;
                self.image_refs = true;
                if [before, after]
                    .into_iter()
                    .flatten()
                    .any(|p| p.kind.enclosure().is_some() || !p.panel_labels.is_default() || !p.panel_looks.is_empty())
                {
                    self.panel = true;
                }
            }
            Effect::Layer { id, .. } => {
                self.layers.insert(*id);
                self.image_refs = true;
            }
            Effect::Item { id, .. } => {
                self.items.insert(*id);
            }
            Effect::Device { id, .. } | Effect::DeviceDefinition { id, .. } => {
                self.devices.insert(*id);
            }
            Effect::ConnectionPoint { id, .. } => {
                self.connection_points.insert(*id);
            }
            Effect::Rep { id, before, after } => {
                self.representations.insert(*id);
                if [before, after].into_iter().flatten().any(|r| r.role == crate::Role::Footprint) {
                    self.panel = true;
                }
                // A cable reference places named points: the routes landing
                // on the points it placed or places are re-checked (I23).
                for r in [before, after].into_iter().flatten().filter(|r| matches!(r.subject, Subject::Cable(_))) {
                    self.connection_points.extend(r.connection_points.keys().copied());
                }
            }
            Effect::Wire { id, .. } => {
                self.wires.insert(*id);
            }
            Effect::Cable { id, before, after } => {
                self.cables.insert(*id);
                // Its cores' named points: the routes landing on them are re-checked (I23).
                for c in [before, after].into_iter().flatten() {
                    self.connection_points.extend(c.cores.iter().flat_map(|m| m.through.iter().copied()));
                }
            }
            Effect::Route { id, .. } => {
                self.routes.insert(*id);
            }
            Effect::Aid { id, .. } => {
                self.aids.insert(*id);
            }
            Effect::LoosePart { id, .. } => {
                self.loose_parts.insert(*id);
            }
            Effect::Enclosure { id, .. } => {
                self.enclosures.insert(*id);
                self.panel = true;
            }
            Effect::Underlay { id, .. } => {
                self.underlays.insert(*id);
                self.underlay_refs = true;
            }
            Effect::Image { id, .. } => {
                self.images.insert(*id);
                self.image_refs = true;
            }
            Effect::Attachment { id, .. } => {
                self.attachments.insert(*id);
            }
            Effect::PlacedImage { id, .. } => {
                self.placed_images.insert(*id);
                self.image_refs = true;
            }
            Effect::PanelItem { id, .. } => {
                self.panel_items.insert(*id);
                self.panel = true;
            }
            Effect::Prop { object, .. } => match object {
                ObjectRef::Device(id) => {
                    self.devices.insert(*id);
                }
                ObjectRef::Wire(id) => {
                    self.wires.insert(*id);
                }
                ObjectRef::Cable(id) => {
                    self.cables.insert(*id);
                }
                ObjectRef::Page(id) => {
                    self.page_properties.insert(*id);
                }
                ObjectRef::Project | ObjectRef::Standard => {}
            },
            Effect::Definition { id, .. } => {
                self.definitions.insert(*id);
            }
            Effect::Settings { .. } | Effect::Version { .. } => {}
            // Links are checked with the project (I24).
            Effect::DeviceLink { .. } => {
                self.project = true;
            }
            Effect::Folder { id, index_before, index_after, .. } => {
                // An add or a remove changes the folder order; a change in place does not.
                if index_before.is_some() || index_after.is_some() {
                    self.folder_order = true;
                }
                self.folders.insert(*id);
            }
            Effect::Style { .. } | Effect::Standard { .. } => self.styles = true,
            // A rule is read by checks and reports only; no stored object refers to it.
            Effect::FieldRule { .. } | Effect::CheckChoice | Effect::BomOrder | Effect::OutputSet | Effect::Report => {}
            Effect::Designation { .. } | Effect::Project { .. } => {
                self.project = true;
                // An enclosure's location entry may be gone (I27).
                self.panel = true;
            }
        }
    }
}

/// Whether a point name reads as a channel in the old written form: `I` or `Q`, digits, a dot,
/// digits (`I1.3`, `Q0.0`).
fn reads_as_old_channel(k: &str) -> bool {
    let Some(rest) = k.strip_prefix(['I', 'Q']) else { return false };
    let Some((a, b)) = rest.split_once('.') else { return false };
    crate::naming::words::is_digits(a) && crate::naming::words::is_digits(b)
}

fn bad(m: String) -> Result<()> {
    Err(ModelError::Invariant(m))
}

/// Run `check` on every object of `map`, side by side when there are many; the first violation in the map's order.
fn every<K: Copy + Ord + Sync, V: Sync>(map: &BTreeMap<K, V>, check: impl Fn(K, &V) -> Result<()> + Sync) -> Result<()> {
    /// Fewer objects than this are not worth a thread of their own.
    const SIDE_BY_SIDE: usize = 1024;
    if map.len() <= SIDE_BY_SIDE {
        return map.iter().try_for_each(|(id, v)| check(*id, v));
    }
    let all: Vec<(&K, &V)> = map.iter().collect();
    match all.into_par_iter().with_min_len(SIDE_BY_SIDE).find_map_first(|(id, v)| check(*id, v).err()) {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

impl Document {
    /// Verify every invariant (I1 to I18 in [`crate::document::invariant`]). Each object is checked by reading the
    /// document alone, so those of a kind are checked side by side; the violation named is the same on any computer.
    ///
    /// # Errors
    /// [`ModelError::Invariant`] naming the first violation found.
    pub fn check(&self) -> Result<()> {
        self.check_page_order()?;
        every(&self.items, |id, item| self.check_item(id, item))?;
        every(&self.definitions, check_definition)?;
        every(&self.connection_points, |id, t| self.check_connection_point(id, t))?;
        every(&self.devices, |id, c| self.check_component(id, c))?;
        every(&self.representations, |id, r| self.check_representation(id, r, |_| Ok(())))?;
        self.check_owners()?;
        every(&self.wires, |id, c| self.check_conductor(id, c))?;
        every(&self.cables, |id, c| self.check_cable(id, c))?;
        every(&self.routes, |id, r| self.check_route(id, r))?;
        every(&self.aids, |id, a| self.check_aid(id, a))?;
        every(&self.loose_parts, |id, p| self.check_loose_part(id, p))?;
        self.check_panel()?;
        self.check_underlays()?;
        self.check_images()?;
        self.check_attachments()?;
        self.check_folder_order()?;
        for id in self.folders.keys() {
            self.check_folder(*id)?;
        }
        for id in self.pages.keys() {
            self.check_page_folder(*id)?;
        }
        self.check_styles()?;
        self.check_project()?;
        Ok(())
    }

    /// An item belongs to one representation at most.
    fn check_owners(&self) -> Result<()> {
        let mut owned: Vec<(ItemId, RepresentationId)> =
            self.representations.iter().flat_map(|(id, r)| r.items.iter().map(|item| (*item, *id))).collect();
        owned.par_sort_unstable();
        match owned.windows(2).find_map(|w| if let [(a, x), (b, y)] = w { (a == b).then_some((a, x, y)) } else { None }) {
            Some((item, one, other)) => bad(format!("item {item} belongs to representations {one} and {other}")),
            None => Ok(()),
        }
    }

    /// I22: the location and function lists are well formed
    /// ([`crate::document::project::Project::problem`]). A page or the project naming an id with no entry
    /// is not a breach: it shows `?`.
    ///
    /// I25: a drawing aid is well formed.
    fn check_aid(&self, id: crate::naming::id::AidId, a: &crate::objects::aid::Aid) -> Result<()> {
        match a.problem() {
            Some(e) => bad(format!("aid {id}: {e}")),
            None => Ok(()),
        }
    }

    /// I26: a loose part is well formed.
    fn check_loose_part(&self, id: crate::naming::id::LoosePartId, p: &crate::objects::loose_part::LoosePart) -> Result<()> {
        match p.problem() {
            Some(e) => bad(format!("loose part {id}: {e}")),
            None => Ok(()),
        }
    }

    /// I27 and I28: every enclosure, panel layout page and panel item. (The footprints are I29, checked with the
    /// representations.)
    fn check_panel(&self) -> Result<()> {
        let mut locations = BTreeSet::new();
        for (id, e) in &self.enclosures {
            if let Some(p) = e.problem() {
                return bad(format!("enclosure {id}: {p}"));
            }
            if self.project.location(e.location).is_none() {
                return bad(format!("enclosure {id} is at location entry {}, which the project does not list", e.location));
            }
            if !locations.insert(e.location) {
                return bad(format!("enclosure {id} is at location entry {}, which another enclosure is at", e.location));
            }
        }
        let mut shown = BTreeSet::new();
        for (id, p) in &self.pages {
            let Some(e) = p.kind.enclosure() else {
                if !p.panel_labels.is_default() {
                    return bad(format!("page {id} has panel labels and is not a panel layout page"));
                }
                if !p.panel_looks.is_empty() {
                    return bad(format!("page {id} has looks of panel items and is not a panel layout page"));
                }
                continue;
            };
            if let Some(why) = p.panel_labels.problem().or_else(|| crate::objects::panel_looks::problem(&p.panel_looks)) {
                return bad(format!("panel layout page {id}: {why}"));
            }
            if !self.enclosures.contains_key(&e) {
                return bad(format!("panel layout page {id} shows a missing enclosure {e}"));
            }
            let crate::PageKind::PanelLayout { view, .. } = p.kind else { continue };
            if let Some(why) = view.problem() {
                return bad(format!("panel layout page {id}: {why}"));
            }
            // One overview per enclosure (it holds the footprints); detail views as many as wanted. A rail
            // or rails crop naming a rail that is gone is no breach: the view shows the face whole.
            if view.is_overview() && !shown.insert(e) {
                return bad(format!("enclosure {e} has more than one panel layout overview page"));
            }
        }
        for (id, it) in &self.panel_items {
            if let Some(p) = it.problem() {
                return bad(format!("panel item {id}: {p}"));
            }
            if !self.enclosures.contains_key(&it.enclosure) {
                return bad(format!("panel item {id} is in a missing enclosure {}", it.enclosure));
            }
            if let Some(plate) = it.plate
                && !self.is_plate_there(plate, it.enclosure, it.face)
            {
                return bad(format!("panel item {id} stands on {plate}, which is not a fitted plate of its enclosure on the same face"));
            }
        }
        Ok(())
    }

    /// Whether `plate` is a fitted plate on `face` of `enclosure`.
    fn is_plate_there(&self, plate: crate::PanelItemId, enclosure: crate::EnclosureId, face: crate::Face) -> bool {
        self.panel_items.get(&plate).is_some_and(|it| it.is_fitted_plate() && it.enclosure == enclosure && it.face == face)
    }

    /// I31: every underlay.
    fn check_underlays(&self) -> Result<()> {
        let mut pages = BTreeSet::new();
        for (id, u) in &self.underlays {
            if let Some(p) = u.problem() {
                return bad(format!("underlay {id}: {p}"));
            }
            if !self.pages.contains_key(&u.page) {
                return bad(format!("underlay {id} is on a missing page {}", u.page));
            }
            if !pages.insert(u.page) {
                return bad(format!("page {} has more than one underlay", u.page));
            }
        }
        Ok(())
    }

    /// I34: every attachment is well formed, no two of one kind share a name, and there is one shared setup at most.
    fn check_attachments(&self) -> Result<()> {
        use crate::objects::attachment::AttachmentKind;
        let mut names = BTreeSet::new();
        for (id, x) in &self.attachments {
            if let Some(p) = x.problem() {
                return bad(format!("attachment {id}: {p}"));
            }
            let name = match x.kind {
                AttachmentKind::Test => x.name.to_lowercase(),
                AttachmentKind::SimulationSetup => String::new(),
            };
            if !names.insert((x.kind, name)) {
                return bad(format!("attachment {id}: another {} is called {}", x.kind.name(), x.name));
            }
        }
        Ok(())
    }

    /// I32 and I33: every image and placed image. (A device's links are checked with the device.)
    fn check_images(&self) -> Result<()> {
        for (id, i) in &self.images {
            if let Some(p) = i.problem() {
                return bad(format!("image {id}: {p}"));
            }
        }
        for (id, p) in &self.placed_images {
            if let Some(e) = p.problem() {
                return bad(format!("placed image {id}: {e}"));
            }
            if !self.images.contains_key(&p.image) {
                return bad(format!("placed image {id} names a missing image {}", p.image));
            }
            if !self.pages.contains_key(&p.page) {
                return bad(format!("placed image {id} is on a missing page {}", p.page));
            }
            if !self.layers.contains_key(&p.layer) {
                return bad(format!("placed image {id} is on a missing layer {}", p.layer));
            }
        }
        Ok(())
    }

    /// I32 for the images device `id` links to, and the bounds of its network connections.
    fn check_device_lists(&self, id: DeviceId, d: &crate::Device) -> Result<()> {
        if d.network_connections.len() > crate::objects::network::MAX_CONNECTIONS
            || d.network_connections.iter().any(|c| c.ports.len() > crate::objects::network::MAX_PORTS)
        {
            return bad(format!("device {id} has too many network connections or ports"));
        }
        if d.device_type.is_collection() && !d.network_connections.is_empty() {
            return bad(format!("device {id} is a PLC node: a network connection is one of its slots'"));
        }
        let parts = d.main.as_deref().into_iter().chain(d.accessories.iter().map(|a| &a.line));
        if let Some(why) = d.behaviour.iter().chain(parts.filter_map(|l| l.behaviour.as_ref())).find_map(|b| b.problem()) {
            return bad(format!("device {id} does not say well what it does: {why}"));
        }
        if d.images.len() > crate::objects::image::MAX_DEVICE_IMAGES {
            return bad(format!("device {id} links to more than {} images", crate::objects::image::MAX_DEVICE_IMAGES));
        }
        for (n, i) in d.images.iter().enumerate() {
            if !self.images.contains_key(i) {
                return bad(format!("device {id} names a missing image {i}"));
            }
            if d.images.iter().take(n).any(|x| x == i) {
                return bad(format!("device {id} names image {i} twice"));
            }
        }
        Ok(())
    }

    /// The representations on every panel layout page: I29 is re-checked for them when a panel record changes.
    fn panel_page_reps(&self) -> BTreeSet<RepresentationId> {
        let mut out = BTreeSet::new();
        for (id, _) in self.pages.iter().filter(|(_, p)| p.kind.enclosure().is_some()) {
            out.extend(referrers(&self.index.page_reps, id));
        }
        out
    }

    /// I29 for footprint `id`.
    fn check_footprint(&self, id: RepresentationId, r: &Representation, at: &crate::objects::panel::PanelPlacement) -> Result<()> {
        let Subject::Device(device) = r.subject else {
            return bad(format!("footprint {id} must depict a device"));
        };
        if r.role != crate::Role::Footprint {
            return bad(format!("footprint {id} has role {}, not footprint", r.role));
        }
        if !r.items.is_empty() || !r.connection_points.is_empty() {
            return bad(format!("footprint {id} holds items or connection points"));
        }
        if !at.is_valid() {
            return bad(format!("footprint {id} has an invalid placement"));
        }
        let Some(enclosure) = self.pages.get(&r.page).and_then(|p| p.kind.enclosure()) else {
            return bad(format!("footprint {id} is not on a panel layout page"));
        };
        if let Some(rail) = at.rail
            && !self.panel_items.get(&rail).is_some_and(|it| it.is_rail() && it.enclosure == enclosure && it.face == at.face)
        {
            return bad(format!("footprint {id} sits on {rail}, which is not a rail of its enclosure on the same face"));
        }
        if let Some(plate) = at.plate {
            if at.rail.is_some() {
                return bad(format!("footprint {id} names both a rail and a fitted plate"));
            }
            if !self.is_plate_there(plate, enclosure, at.face) {
                return bad(format!("footprint {id} stands on {plate}, which is not a fitted plate of its enclosure on the same face"));
            }
        }
        let count = referrers(&self.index.subject_reps, &r.subject)
            .filter(|o| self.representations.get(o).is_some_and(|o| matches!(o.form, Form::Footprint(_))))
            .count();
        if count > 1 {
            return bad(format!("device {device} has {count} footprints; a device has at most one"));
        }
        Ok(())
    }

    /// I24: every device link joins two different devices that exist, once; every field rule is one its field can have; the
    /// project's diversity groups are well formed.
    fn check_project(&self) -> Result<()> {
        if let Some(p) = self.project.problem() {
            return bad(p);
        }
        if let Some(p) = self.settings.power.problem() {
            return bad(p);
        }
        if let Some(p) = self.settings.strips.problem() {
            return bad(p);
        }
        for (f, r) in self.settings.fields.iter().chain(self.libraries.values().filter_map(|l| l.copy.as_ref()).flat_map(|c| &c.fields)) {
            if let Some(p) = crate::objects::fields::rule_problem(*f, r) {
                return bad(p);
            }
        }
        self.check_device_links()
    }

    fn check_device_links(&self) -> Result<()> {
        let mut seen = BTreeSet::new();
        for (id, l) in &self.device_links {
            if l.a == l.b || !self.devices.contains_key(&l.a) || !self.devices.contains_key(&l.b) {
                return bad(format!("device link {id} does not join two different devices that exist"));
            }
            if !seen.insert((l.kind, l.a.min(l.b), l.a.max(l.b))) {
                return bad(format!("device link {id} repeats another link"));
            }
        }
        Ok(())
    }

    /// I-styles: the layers of the project's standard are all there, each with its copy, and no other library has one; every
    /// catalogue word is well formed. A dangling style reference is not a breach: it falls through.
    fn check_styles(&self) -> Result<()> {
        if let Some(p) = crate::objects::library::problem(&self.libraries, self.standard) {
            return bad(p);
        }
        let copies = self.libraries.values().filter_map(|l| l.copy.as_ref());
        let layers = std::iter::once(&self.styles).chain(copies.map(|c| &c.styles));
        for cats in layers {
            for (word, styles) in cats {
                if styles.is_empty() {
                    return bad(format!("style catalogue {word} is listed with no styles"));
                }
            }
        }
        Ok(())
    }

    /// Verify the invariants that the change described by `touched` could have broken, assuming
    /// they all held before it.
    ///
    /// # Semantics
    /// Checks the same predicates as [`Document::check`], for the touched objects and the objects
    /// that depend on them (the table in [`crate::document::invariant`]). When the state before the change
    /// was valid, it passes exactly when [`Document::check`] passes; the error it reports may name
    /// a different violation when there are several.
    ///
    /// # Errors
    /// [`ModelError::Invariant`] naming a violation.
    pub fn check_touched(&self, touched: &Touched) -> Result<()> {
        let ix = &self.index;
        if touched.page_order {
            self.check_page_order()?;
        }

        let mut items = touched.items.clone();
        for p in &touched.pages {
            items.extend(referrers(&ix.page_items, p));
        }
        for l in &touched.layers {
            items.extend(referrers(&ix.layer_items, l));
        }
        for d in &touched.definitions {
            items.extend(referrers(&ix.definition_items, d));
        }
        for id in &items {
            if let Some(item) = self.items.get(id) {
                self.check_item(*id, item)?;
            }
        }

        for id in &touched.definitions {
            if let Some(d) = self.definitions.get(id) {
                check_definition(*id, d)?;
            }
        }

        let mut connection_points = touched.connection_points.clone();
        for c in &touched.devices {
            connection_points.extend(referrers(&ix.component_connection_points, &crate::ConnectionPointOwner::Device(*c)));
        }
        for id in &connection_points {
            if let Some(t) = self.connection_points.get(id) {
                self.check_connection_point(*id, t)?;
            }
        }

        let mut devices = touched.devices.clone();
        for d in &touched.definitions {
            devices.extend(referrers(&ix.definition_components, d));
        }
        for id in &devices {
            if let Some(c) = self.devices.get(id) {
                self.check_component(*id, c)?;
            }
        }

        let mut reps = touched.representations.clone();
        let subjects = (touched.devices.iter().map(|c| Subject::Device(*c)))
            .chain(touched.wires.iter().map(|c| Subject::Wire(*c)))
            .chain(touched.cables.iter().map(|c| Subject::Cable(*c)))
            .chain(touched.routes.iter().map(|c| Subject::Route(*c)))
            .chain(touched.aids.iter().map(|c| Subject::Aid(*c)));
        for s in subjects {
            reps.extend(referrers(&ix.subject_reps, &s));
        }
        for p in &touched.pages {
            reps.extend(referrers(&ix.page_reps, p));
        }
        if touched.panel {
            reps.extend(self.panel_page_reps());
        }
        for i in &touched.items {
            reps.extend(referrers(&ix.item_reps, i));
        }
        for t in &touched.connection_points {
            reps.extend(referrers(&ix.connection_point_reps, t));
        }
        for id in &reps {
            if let Some(r) = self.representations.get(id) {
                let id = *id;
                self.check_representation(id, r, |item| {
                    if ix.item_listings(item) > 1 { bad(format!("item {item} is listed more than once, by {id} and others")) } else { Ok(()) }
                })?;
            }
        }

        let mut conductors = touched.wires.clone();
        for t in &touched.connection_points {
            conductors.extend(referrers(&ix.connection_point_ends, t).map(|(c, _)| c));
        }
        for id in &conductors {
            if let Some(c) = self.wires.get(id) {
                self.check_conductor(*id, c)?;
            }
        }

        let mut cables = touched.cables.clone();
        for c in &touched.wires {
            cables.extend(referrers(&ix.conductor_cables, c));
        }
        for r in &touched.routes {
            cables.extend(referrers(&ix.route_cables, r));
            cables.extend(referrers(&ix.line_cables, r));
        }
        for id in &cables {
            if let Some(c) = self.cables.get(id) {
                self.check_cable(*id, c)?;
            }
        }

        let mut routes = touched.routes.clone();
        for p in &touched.pages {
            routes.extend(referrers(&ix.page_routes, p));
        }
        for t in &touched.connection_points {
            routes.extend(referrers(&ix.connection_point_routes, t));
        }
        for r in &touched.routes {
            routes.extend(referrers(&ix.route_tees, r));
        }
        for id in &routes {
            if let Some(r) = self.routes.get(id) {
                self.check_route(*id, r)?;
            }
        }
        for id in &touched.aids {
            if let Some(a) = self.aids.get(id) {
                self.check_aid(*id, a)?;
            }
        }
        for id in &touched.loose_parts {
            if let Some(p) = self.loose_parts.get(id) {
                self.check_loose_part(*id, p)?;
            }
        }
        if touched.panel {
            self.check_panel()?;
        }
        if touched.underlay_refs {
            self.check_underlays()?;
        }
        if touched.image_refs {
            self.check_images()?;
        }
        if !touched.attachments.is_empty() {
            self.check_attachments()?;
        }
        if touched.images.iter().any(|i| !self.images.contains_key(i)) {
            for (id, d) in &self.devices {
                self.check_device_lists(*id, d)?;
            }
        }

        if touched.folder_order {
            self.check_folder_order()?;
        }
        // A folder's depth depends on its parents, so its sub-folders (all levels) are checked too.
        let mut folders: BTreeSet<FolderId> = BTreeSet::new();
        let mut todo: Vec<FolderId> = touched.folders.iter().copied().collect();
        while let Some(f) = todo.pop() {
            if folders.insert(f) {
                todo.extend(referrers(&ix.folder_children, &f));
            }
            // The index is kept for any state, so a folder count bounds the walk even for a cycle.
            if folders.len() > self.folders.len() + touched.folders.len() {
                break;
            }
        }
        for id in &folders {
            if self.folders.contains_key(id) {
                self.check_folder(*id)?;
            }
        }
        let mut pages: BTreeSet<PageId> = touched.pages.union(&touched.page_properties).copied().collect();
        for f in &touched.folders {
            pages.extend(referrers(&ix.folder_pages, f));
        }
        for id in &pages {
            if self.pages.contains_key(id) {
                self.check_page_folder(*id)?;
            }
        }
        if touched.styles {
            self.check_styles()?;
        }
        if touched.project {
            self.check_project()?;
        }
        Ok(())
    }

    /// I19.
    fn check_folder_order(&self) -> Result<()> {
        let order: BTreeSet<_> = self.folder_order.iter().collect();
        if order.len() != self.folder_order.len() || order.len() != self.folders.len() || !self.folders.keys().all(|f| order.contains(f)) {
            return bad("folder order does not list each folder exactly once".into());
        }
        Ok(())
    }

    /// I20.
    fn check_folder(&self, id: FolderId) -> Result<()> {
        if crate::document::book::folder_depth(self, id).is_none() {
            return bad(format!(
                "folder {id} has a missing parent, is inside itself or nests more than {} deep",
                crate::document::book::MAX_FOLDER_DEPTH
            ));
        }
        Ok(())
    }

    /// I21.
    fn check_page_folder(&self, id: PageId) -> Result<()> {
        match self.pages.get(&id).and_then(|p| p.folder) {
            Some(f) if !self.folders.contains_key(&f) => bad(format!("page {id} names a missing folder")),
            Some(_) | None => Ok(()),
        }
    }

    /// I1.
    fn check_page_order(&self) -> Result<()> {
        let order: BTreeSet<_> = self.page_order.iter().collect();
        if order.len() != self.page_order.len() || order.len() != self.pages.len() || !self.pages.keys().all(|p| order.contains(p)) {
            return bad("page order does not list each page exactly once".into());
        }
        Ok(())
    }

    /// I2 to I6.
    fn check_item(&self, id: ItemId, item: &Item) -> Result<()> {
        if !self.pages.contains_key(&item.page) {
            return bad(format!("item {id} is on a missing page"));
        }
        if !self.layers.contains_key(&item.style.layer) {
            return bad(format!("item {id} uses a missing layer"));
        }
        if !item.fill_fits() {
            return bad(format!("item {id} has a fill it cannot have"));
        }
        match &item.kind {
            ItemKind::Primitive(p) if !p.is_finite() => bad(format!("item {id} has non-finite geometry")),
            ItemKind::Primitive(p) if !p.bulges_fit() => bad(format!("item {id} has a bulge on a segment its polyline does not have")),
            ItemKind::Symbol(s) if !self.definitions.contains_key(&s.definition) => bad(format!("item {id} places a missing definition")),
            ItemKind::Symbol(s) if !s.placement.is_valid() => bad(format!("item {id} has an invalid placement")),
            _ => Ok(()),
        }
    }

    /// I8.
    fn check_connection_point(&self, id: ConnectionPointId, t: &ConnectionPoint) -> Result<()> {
        let device = match t.owner {
            crate::ConnectionPointOwner::Device(d) => d,
            crate::ConnectionPointOwner::Aid(a) => {
                return match self.aids.get(&a) {
                    Some(crate::objects::aid::Aid::Continuation { .. }) => Ok(()),
                    Some(_) => bad(format!("connection point {id} belongs to drawing aid {a}, which is not a reference arrow")),
                    None => bad(format!("connection point {id} belongs to a missing drawing aid")),
                };
            }
        };
        let Some(c) = self.devices.get(&device) else {
            return bad(format!("connection point {id} belongs to a missing device"));
        };
        // A PLC module's channel point is keyed by its channel (`.3.in`); nothing reads a channel
        // out of a point's text. A point keyed in the old channel form (`I1.3`, `Q0.0`) is
        // unknown unless the module's own symbol has that point. Points of any other symbol drawn
        // for the module (`L+`, a coil's `A1`) keep their symbol's names.
        if let crate::objects::devices::DeviceType::PlcSlot(_) = &c.device_type
            && let Some(crate::PointKey::Def(k)) = &t.key
            && reads_as_old_channel(k)
            && !c.definition.and_then(|d| self.definitions.get(&d)).is_some_and(|d| d.connection_points.iter().any(|td| td.key.as_def() == Some(k)))
        {
            return bad(format!("connection point {id} of PLC slot {} is keyed {k}: neither a channel point nor a point of its symbol", device));
        }
        Ok(())
    }

    /// I9.
    fn check_component(&self, id: DeviceId, c: &Device) -> Result<()> {
        if let Some(d) = c.definition
            && !self.definitions.contains_key(&d)
        {
            return bad(format!("device {id} uses a missing definition"));
        }
        // A key that became a device field is never in the device's bag.
        if let Some(k) = c.properties.keys().find(|k| crate::naming::keys::is_reserved_on(crate::naming::keys::Holder::Device, k)) {
            return bad(format!("device {id} holds {k} in its properties; it is a field"));
        }
        self.check_device_lists(id, c)?;
        // I30.
        if let Some(p) = c.datasheet.problem() {
            return bad(format!("device {id}'s datasheet values: {p}"));
        }
        if c.datasheet.pitch.is_some() && !matches!(c.device_type, crate::objects::devices::DeviceType::TerminalStrip(_)) {
            return bad(format!("device {id} has a pitch, which only a terminal strip has"));
        }
        if let Some(p) = c.device_type.problem() {
            return bad(format!("device {id}: {p}"));
        }
        // A strip's main part is its feed-through terminals', counted from the strip.
        if c.device_type.as_strip().is_some()
            && let Some(why) = c.main.as_deref().and_then(crate::objects::parts::PartLine::problem_in_pieces)
        {
            return bad(format!("device {id}: its main part: {why}"));
        }
        // The contacts its parts bring are as many as one list holds.
        if let Err(why) = c.part_contacts() {
            return bad(format!("device {id}: {why}"));
        }
        // A sub-part is named by its parent: no tag of its own, never its own parent.
        if let Some(p) = &c.part_of {
            if !c.tag.is_none() {
                return bad(format!("device {id} is a sub-part and has a tag of its own"));
            }
            if p.device == id {
                return bad(format!("device {id} is a sub-part of itself"));
            }
            if let Some(why) = p.problem() {
                return bad(format!("device {id}: {why}"));
            }
        }
        // A symbol link joins 2 or more of the device's own symbols; a symbol is in one group at most.
        let mut linked = std::collections::BTreeSet::new();
        for l in &c.symbol_links {
            if let Some(why) = l.problem() {
                return bad(format!("device {id}: {why}"));
            }
            for r in &l.symbols {
                let own = self.representations.get(r).is_some_and(|x| x.subject == crate::Subject::Device(id) && x.form == crate::Form::Symbol);
                if !own {
                    return bad(format!("device {id} links {r}, which is not one of its symbols"));
                }
                if !linked.insert(*r) {
                    return bad(format!("device {id} links symbol {r} in two groups"));
                }
            }
        }
        // A protective device's ratings (a fuse bank's per output) and a
        // strip's fuse position ratings are fields.
        if let crate::objects::devices::DeviceType::Protection(_) | crate::objects::devices::DeviceType::TerminalStrip(_) = &c.device_type
            && let Some(k) = c.properties.keys().find(|k| k.starts_with(crate::objects::devices::RATING_OF_PREFIX))
        {
            return bad(format!("device {id} holds {k} in its properties; it is a field"));
        }
        Ok(())
    }

    /// I23: a route is well formed, on an existing page, and lands on existing connection points
    /// and on existing routes of its own page.
    fn check_route(&self, id: RouteId, r: &crate::objects::route::Route) -> Result<()> {
        if let Err(e) = r.check(id) {
            return bad(format!("route {id}: {e}"));
        }
        if !self.pages.contains_key(&r.page) {
            return bad(format!("route {id} is on a missing page"));
        }
        for e in r.ends {
            match e {
                crate::objects::route::RouteEnd::Point(t) if !self.has_point(t) => {
                    return bad(format!("route {id} lands on a missing connection point {t}"));
                }
                crate::objects::route::RouteEnd::On { route, .. } if self.routes.get(&route).is_none_or(|o| o.page != r.page) => {
                    return bad(format!("route {id} lands on route {route}, which is not on its page"));
                }
                crate::objects::route::RouteEnd::Point(_) | crate::objects::route::RouteEnd::On { .. } | crate::objects::route::RouteEnd::Free => {}
            }
        }
        Ok(())
    }

    /// I10 to I16. `doc05` is called for each listed item, in order, and decides I13.
    fn check_representation(&self, id: RepresentationId, r: &Representation, mut doc05: impl FnMut(ItemId) -> Result<()>) -> Result<()> {
        let subject_exists = match r.subject {
            Subject::Device(c) => self.devices.contains_key(&c),
            Subject::Wire(c) => self.wires.contains_key(&c),
            Subject::Cable(c) => self.cables.contains_key(&c),
            Subject::Route(c) => self.routes.contains_key(&c),
            Subject::Aid(c) => self.aids.contains_key(&c),
        };
        if !subject_exists {
            return bad(format!("representation {id} depicts a missing subject"));
        }
        if !self.pages.contains_key(&r.page) {
            return bad(format!("representation {id} is on a missing page"));
        }
        for item in &r.items {
            let Some(it) = self.items.get(item) else {
                return bad(format!("representation {id} lists missing item {item}"));
            };
            if it.page != r.page {
                return bad(format!("representation {id} lists item {item} from another page"));
            }
            doc05(*item)?;
        }
        match &r.form {
            Form::Symbol => {
                let instance = match r.items.as_slice() {
                    [only] => match self.items.get(only).map(|i| &i.kind) {
                        Some(ItemKind::Symbol(inst)) => Some(inst),
                        _ => None,
                    },
                    _ => None,
                };
                let Some(inst) = instance else {
                    return bad(format!("symbol representation {id} must hold exactly one symbol instance"));
                };
                let (made_for, page) = match r.role {
                    crate::Role::SingleLine => (crate::DrawnFor::SingleLine, "single-line page"),
                    _ => (crate::DrawnFor::Schematic, "schematic"),
                };
                if self.definitions.get(&inst.definition).is_some_and(|d| d.drawn_for != made_for) {
                    return bad(format!("symbol representation {id} shows a symbol that is not made for a {page}"));
                }
                if let Some(d) = self.definitions.get(&inst.definition)
                    && let Some(why) = r.draws.problem(d.smart.as_deref(), &d.behaviour.main)
                {
                    return bad(format!("symbol representation {id} {why}"));
                }
                match r.subject {
                    // Without connection points its terminals are matched to the definition by key,
                    // so the symbol shown must be the component's own definition. With them (one
                    // device drawn as a coil and its contacts), any embedded definition
                    // (I5).
                    Subject::Device(c) => {
                        if r.connection_points.is_empty() && self.devices.get(&c).and_then(|c| c.definition) != Some(inst.definition) {
                            return bad(format!("symbol representation {id} shows a definition its device does not use"));
                        }
                    }
                    // A continuation's arrow: an aid has no definition of its own.
                    Subject::Aid(a) if matches!(self.aids.get(&a), Some(crate::objects::aid::Aid::Continuation { .. })) => {}
                    // A single-line symbol is a picture: its definition's points are where lines are drawn to, and
                    // are never on a net.
                    Subject::Aid(a) if self.aids.get(&a).and_then(|a| a.as_single_line()).is_some_and(crate::SingleLine::is_symbol) => {
                        if !self.definitions.contains_key(&inst.definition) {
                            return bad(format!("single-line symbol {id} shows a definition the project does not embed"));
                        }
                    }
                    // A cable mark (a twist, a screen): an embedded definition with no connection points, so it never
                    // touches a net.
                    Subject::Cable(_) if r.role == crate::Role::CableMark => match self.definitions.get(&inst.definition) {
                        None => return bad(format!("cable mark {id} shows a definition the project does not embed")),
                        Some(d) if !d.connection_points.is_empty() => {
                            return bad(format!("cable mark {id} shows a definition with connection points"));
                        }
                        Some(_) => {}
                    },
                    _ => return bad(format!("symbol representation {id} must depict a device, a reference arrow or a cable mark")),
                }
            }
            Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. } => {
                if r.items.iter().filter_map(|i| self.items.get(i)).any(|i| matches!(i.kind, ItemKind::Symbol(_))) {
                    return bad(format!("drawn representation {id} holds a symbol instance"));
                }
            }
            Form::Footprint(at) => self.check_footprint(id, r, at)?,
        }
        if (r.role == crate::Role::Slash) != r.form.slash().is_some() {
            return bad(format!("representation {id} is a slash by its role or by its form, not by both"));
        }
        if r.form.cable_end().is_some() != (r.role == crate::Role::Reference && matches!(r.subject, Subject::Cable(_))) {
            return bad(format!("representation {id} is a cable's reference end by its role or by its form, not by both"));
        }
        self.check_slash(id, r)?;
        // A description says where a reference leads; a device's symbol says its device's.
        let describes = match r.subject {
            Subject::Aid(a) => self.aids.get(&a).is_some_and(|a| a.kind() == crate::AidKind::Continuation),
            Subject::Cable(_) => matches!(r.form, Form::CableEnd { .. }),
            Subject::Device(_) | Subject::Wire(_) | Subject::Route(_) => false,
        };
        if r.description.is_some() && !describes {
            return bad(format!("representation {id} has a description but is not a reference"));
        }
        if r.role == crate::Role::CableMark && !(r.form == Form::Symbol && matches!(r.subject, Subject::Cable(_))) {
            return bad(format!("representation {id} has the cable-mark role but is not a symbol of a cable"));
        }
        let overview = matches!(r.subject, Subject::Aid(a) if self.aids.get(&a).is_some_and(|a| a.as_overview().is_some()));
        if overview != (r.role == crate::Role::NodeOverview) {
            return bad(format!("representation {id} is a node's overview by its role or by its subject, not by both"));
        }
        let single = match r.subject {
            Subject::Aid(a) => self.aids.get(&a).and_then(|a| a.as_single_line()),
            Subject::Device(_) | Subject::Wire(_) | Subject::Cable(_) | Subject::Route(_) => None,
        };
        if single.is_some() != (r.role == crate::Role::SingleLine) {
            return bad(format!("representation {id} is of a single-line page by its role or by its subject, not by both"));
        }
        if let Some(s) = single {
            let form = if s.is_symbol() { Form::Symbol } else { Form::Drawn };
            if r.form != form || !r.connection_points.is_empty() {
                return bad(format!("representation {id} of a single-line page has another form, or connection points"));
            }
            let is_open = |i: &ItemId| {
                let Some(ItemKind::Primitive(p)) = self.items.get(i).map(|i| &i.kind) else { return false };
                matches!(p, crate::Primitive::Line { .. }) || matches!(p, crate::Primitive::Polyline { closed: false, .. })
            };
            if form == Form::Drawn && !matches!(r.items.as_slice(), [only] if is_open(only)) {
                return bad(format!("representation {id} of a single-line page is not one open line"));
            }
        }
        let is_point = |i: &ItemId| matches!(self.items.get(i).map(|i| &i.kind), Some(ItemKind::Primitive(crate::Primitive::Point { .. })));
        if overview && !(r.form == Form::Drawn && r.connection_points.is_empty() && matches!(r.items.as_slice(), [only] if is_point(only))) {
            return bad(format!("representation {id} of a node's overview is not one point"));
        }
        if r.role == crate::Role::Footprint && !matches!(r.form, Form::Footprint(_)) {
            return bad(format!("representation {id} has the footprint role but is not a footprint"));
        }
        // A symbol's own text places: only on a symbol, and at finite points.
        if r.form != Form::Symbol && !r.draws.is_empty() {
            return bad(format!("representation {id} says how many are drawn but is not a symbol"));
        }
        if !r.texts.is_empty() && r.form != Form::Symbol {
            return bad(format!("representation {id} places texts but is not a symbol"));
        }
        if !r.texts.is_finite() {
            return bad(format!("representation {id} places a text at a non-finite point"));
        }
        for (t, p) in &r.connection_points {
            // A cable reference places the named points of its cable's cores.
            if let Subject::Cable(k) = r.subject {
                if r.role != crate::Role::Reference || self.cable_point(*t).map(|(c, _)| c) != Some(k) {
                    return bad(format!("representation {id} places point {t}, which is not a point of its cable's cores"));
                }
                if !p.is_finite() {
                    return bad(format!("representation {id} has a non-finite connection point"));
                }
                continue;
            }
            if !matches!(r.subject, Subject::Device(_) | Subject::Aid(_)) {
                return bad(format!("representation {id} of a non-device has connection points"));
            }
            if self.connection_points.get(t).map(|t| t.owner.subject()) != Some(r.subject) {
                return bad(format!("representation {id} places connection point {t} of another device"));
            }
            if !p.is_finite() {
                return bad(format!("representation {id} has a non-finite connection point"));
            }
        }
        Ok(())
    }

    /// I17.
    fn check_conductor(&self, id: WireId, c: &Wire) -> Result<()> {
        for t in &c.ends {
            if !self.connection_points.contains_key(t) {
                return bad(format!("wire {id} is attached to missing connection point {t}"));
            }
        }
        if c.ends[0] == c.ends[1] {
            return bad(format!("wire {id} ends twice at connection point {}", c.ends[0]));
        }
        if c.net_order == 0 {
            return bad(format!("wire {id} has no place in its net's order"));
        }
        Ok(())
    }

    /// A slash shows cores of its own cable.
    fn check_slash(&self, id: RepresentationId, r: &Representation) -> Result<()> {
        let Some(cores) = r.form.slash() else { return Ok(()) };
        let Subject::Cable(k) = r.subject else { return bad(format!("slash {id} is not a cable's")) };
        let has: BTreeSet<_> = self.cables.get(&k).into_iter().flat_map(|c| &c.cores).map(|m| m.id).collect();
        match cores.iter().find(|c| !has.contains(c)) {
            Some(c) => bad(format!("slash {id} shows core {c}, which its cable does not have")),
            None => Ok(()),
        }
    }

    /// I18.
    fn check_cable(&self, id: CableId, c: &Cable) -> Result<()> {
        // A key that became a cable field is never in the cable's bag.
        if let Some(k) = c.properties.keys().find(|k| crate::naming::keys::is_reserved_on(crate::naming::keys::Holder::Cable, k)) {
            return bad(format!("cable {id} holds {k} in its properties; it is a field"));
        }
        let mut seen = BTreeSet::new();
        let mut points = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (rep, r) in self.representations_of(Subject::Cable(id)) {
            self.check_slash(rep, r)?;
        }
        for m in &c.cores {
            if !ids.insert(m.id) {
                return bad(format!("cable {id} has two cores with the id {}", m.id));
            }
            // Each named point is one core's, placed by one reference of the cable.
            for t in &m.through {
                if !points.insert(*t) || self.connection_points.contains_key(t) {
                    return bad(format!("cable {id} lists point {t} twice, or a device's connection point as a named point"));
                }
                let placed =
                    self.representations_showing(*t).filter(|(_, r)| r.subject == Subject::Cable(id) && r.role == crate::Role::Reference).count();
                if placed != 1 {
                    return bad(format!("cable {id}'s point {t} is placed by {placed} references, not one"));
                }
            }
            if let Some(line) = m.line {
                if m.wire().is_none() {
                    return bad(format!("cable {id} has a core along line {line} with no wire"));
                }
                if !self.routes.contains_key(&line) {
                    return bad(format!("cable {id} has a core along missing line {line}"));
                }
            }
            match m.position {
                crate::CorePosition::Unplaced => continue,
                crate::CorePosition::Wire(w) if !self.wires.contains_key(&w) => {
                    return bad(format!("cable {id} lists missing wire {w}"));
                }
                crate::CorePosition::Route { route, .. } if !self.routes.contains_key(&route) => {
                    return bad(format!("cable {id} has a core on missing route {route}"));
                }
                crate::CorePosition::Route { landed: Some(t), .. } if !self.has_point(t) => {
                    return bad(format!("cable {id} has a core landed at missing point {t}"));
                }
                crate::CorePosition::Wire(_) | crate::CorePosition::Route { .. } => {}
            }
            if !seen.insert(m.position) {
                return bad(format!("cable {id} lists {:?} twice", m.position));
            }
        }
        Ok(())
    }
}

/// I7.
fn check_definition(id: DefinitionId, d: &Definition) -> Result<()> {
    if !d.graphics.iter().all(|g| g.is_finite()) || !d.connection_points.iter().all(|t| t.at.is_finite()) {
        return bad(format!("definition {id} has non-finite geometry"));
    }
    if let Some(smart) = &d.smart {
        if let Some(why) = smart.problem() {
            return bad(format!("definition {id} does not draw itself: {why}"));
        }
        let picture = smart.first_picture(&d.behaviour.main);
        if picture.graphics != d.graphics || picture.points != d.connection_points {
            return bad(format!("definition {id} is not drawn as what it is made of says"));
        }
    }
    let drawn: BTreeSet<&PointKey> = d.connection_points.iter().map(|t| &t.key).collect();
    if drawn.len() != d.connection_points.len() {
        return bad(format!("definition {id} repeats a connection point key"));
    }
    let keys = d.every_key();
    // A bridge names keys a placement can write.
    if let Some(k) = d.bridges.iter().flatten().find(|k| !keys.contains(k) && !is_placement_key(k)) {
        return bad(format!("definition {id} bridges key {k}, which it has no connection point for and no placement writes"));
    }
    let mut texts = BTreeSet::new();
    for slot in &d.texts {
        if !slot.at.is_finite() || !slot.rotation.is_finite() {
            return bad(format!("definition {id} has a text slot at a non-finite position"));
        }
        if !texts.insert(&slot.text) {
            return bad(format!("definition {id} has two slots for {:?}", slot.text.word()));
        }
    }
    if let (Some(from), Some(own)) = (&d.derived_from, &d.origin)
        && from.library == own.library
        && from.definition == own.definition
        && from.library_seq == own.library_seq
    {
        return bad(format!("definition {id} is derived from itself"));
    }
    if let Some(why) = d.behaviour.problem(&keys, &d.device_type).or_else(|| d.states.problem(&d.graphics, &d.behaviour)) {
        return bad(format!("definition {id} does not say well what it does: {why}"));
    }
    if let Some(why) = d.panel.problem(&keys) {
        return bad(format!("definition {id} does not say well how it stands on a panel: {why}"));
    }
    Ok(())
}

/// A connection point key a placement writes that need not be one of the definition's own keys: a connector
/// side key (`.s`, `.p`) or a strip level clamp key (`.1.1`, `.2.2`). A bridge may name these; any other key
/// it names must be one of the definition's own.
pub fn is_placement_key(k: &PointKey) -> bool {
    matches!(k, PointKey::Side(_)) || (matches!(k, PointKey::Level { .. }) && crate::connectivity::jumper_bars::level_of_key(Some(k)).is_some())
}
