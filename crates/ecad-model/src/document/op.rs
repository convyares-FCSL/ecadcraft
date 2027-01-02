//! Ops: the smallest recorded changes.
//!
//! Every op records resolved intent and carries the values it replaces, so its
//! inverse is computed from the op alone and replay checks its preconditions.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::document::index::Delta;
use crate::error::{ModelError, Result};
use crate::naming::id::{
    CableId, ConnectionPointId, DefinitionId, DeviceId, FolderId, ItemId, LayerId, LibraryId, PageId, RepresentationId, RouteId, WireId,
};
use crate::objects::library::Library;
use crate::objects::route::Route;
use crate::objects::styles::{StyleCatalogue, StyleLayer, StyleRecord, StyleRef};
use crate::{Cable, ConnectionPoint, Definition, Device, Document, Folder, Item, Layer, Page, ProjectSettings, Representation, Wire};

/// An object that carries properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ObjectRef {
    Device(DeviceId),
    Wire(WireId),
    Cable(CableId),
    /// A page's properties.
    Page(PageId),
    /// The project's own properties.
    Project,
    /// The registry values of the company's layer: a value at the Standard level. Refused
    /// while the project's standard has none ([`Document::company`]).
    Standard,
}

impl ObjectRef {
    /// The kind of holder it is; `None` for the company's registry values.
    pub fn holder(self) -> Option<crate::naming::keys::Holder> {
        use crate::naming::keys::Holder;
        match self {
            ObjectRef::Device(_) => Some(Holder::Device),
            ObjectRef::Wire(_) => Some(Holder::Wire),
            ObjectRef::Cable(_) => Some(Holder::Cable),
            ObjectRef::Page(_) => Some(Holder::Page),
            ObjectRef::Project => Some(Holder::Project),
            ObjectRef::Standard => None,
        }
    }
}

/// Settle the document's nets after ops applied with [`Op::apply_unsettled`].
pub(crate) fn settle(doc: &mut Document) {
    let mut conn = std::mem::take(&mut doc.conn);
    conn.settle(doc);
    doc.conn = conn;
}

/// One recorded change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Op {
    AddPage {
        id: PageId,
        page: Page,
        index: usize,
    },
    RemovePage {
        id: PageId,
        page: Page,
        index: usize,
    },
    /// Change a page in place: its title, number, folder, look or display
    /// choices, or a panel layout page's scale. Its place in the page order and its kind stay.
    ModifyPage {
        id: PageId,
        before: Page,
        after: Page,
    },
    AddLayer {
        id: LayerId,
        layer: Layer,
    },
    RemoveLayer {
        id: LayerId,
        layer: Layer,
    },
    AddItem {
        id: ItemId,
        item: Item,
    },
    ModifyItem {
        id: ItemId,
        before: Item,
        after: Item,
    },
    RemoveItem {
        id: ItemId,
        item: Item,
    },
    CreateDevice {
        id: DeviceId,
        device: Device,
    },
    DeleteDevice {
        id: DeviceId,
        device: Device,
    },
    /// Change a device's stored fields, its type among them: the whole device
    /// before and after, so the inverse swaps them.
    ModifyDevice {
        id: DeviceId,
        before: Device,
        after: Device,
    },
    /// Change which embedded definition a component's symbols use, keeping
    /// its properties, terminals and representations.
    SetDeviceDefinition {
        id: DeviceId,
        before: Option<DefinitionId>,
        after: Option<DefinitionId>,
    },
    AddConnectionPoint {
        id: ConnectionPointId,
        connection_point: ConnectionPoint,
    },
    RemoveConnectionPoint {
        id: ConnectionPointId,
        connection_point: ConnectionPoint,
    },
    /// A connection point's values change, the whole struct recorded. Only its role, its polarity and whether it is
    /// marked not used may change: its owner, label, key, accepts and protective earth stay (a point with other values is another
    /// point).
    ModifyConnectionPoint {
        id: ConnectionPointId,
        before: ConnectionPoint,
        after: ConnectionPoint,
    },
    LinkRepresentation {
        id: RepresentationId,
        rep: Representation,
    },
    ModifyRepresentation {
        id: RepresentationId,
        before: Representation,
        after: Representation,
    },
    UnlinkRepresentation {
        id: RepresentationId,
        rep: Representation,
    },
    CreateWire {
        id: WireId,
        wire: Wire,
    },
    DeleteWire {
        id: WireId,
        wire: Wire,
    },
    /// A wire's values, net or place in its net's order change, the whole struct recorded.
    /// Its ends and conductor id never change: a wire between other points is another
    /// wire.
    ModifyWire {
        id: WireId,
        before: Wire,
        after: Wire,
    },
    /// A route drawn.
    AddRoute {
        id: RouteId,
        route: Route,
    },
    RemoveRoute {
        id: RouteId,
        route: Route,
    },
    /// A route redrawn or its ends moved, the whole struct recorded.
    ModifyRoute {
        id: RouteId,
        before: Route,
        after: Route,
    },
    /// A drawing aid made.
    CreateAid {
        id: crate::naming::id::AidId,
        aid: crate::objects::aid::Aid,
    },
    DeleteAid {
        id: crate::naming::id::AidId,
        aid: crate::objects::aid::Aid,
    },
    /// A drawing aid's values changed, the whole aid recorded.
    ModifyAid {
        id: crate::naming::id::AidId,
        before: crate::objects::aid::Aid,
        after: crate::objects::aid::Aid,
    },
    /// A loose part added to the BOM.
    CreateLoosePart {
        id: crate::naming::id::LoosePartId,
        part: crate::objects::loose_part::LoosePart,
    },
    DeleteLoosePart {
        id: crate::naming::id::LoosePartId,
        part: crate::objects::loose_part::LoosePart,
    },
    /// A loose part's values changed, the whole part recorded.
    ModifyLoosePart {
        id: crate::naming::id::LoosePartId,
        before: crate::objects::loose_part::LoosePart,
        after: crate::objects::loose_part::LoosePart,
    },
    /// An enclosure made at a location entry.
    CreateEnclosure {
        id: crate::naming::id::EnclosureId,
        enclosure: crate::objects::panel::Enclosure,
    },
    DeleteEnclosure {
        id: crate::naming::id::EnclosureId,
        enclosure: crate::objects::panel::Enclosure,
    },
    /// An enclosure's sizes or part changed, the whole record recorded.
    ModifyEnclosure {
        id: crate::naming::id::EnclosureId,
        before: crate::objects::panel::Enclosure,
        after: crate::objects::panel::Enclosure,
    },
    /// A rail, trunking run, cut-out or dimension drawn on an enclosure's face.
    CreatePanelItem {
        id: crate::naming::id::PanelItemId,
        item: crate::objects::panel::PanelItem,
    },
    DeletePanelItem {
        id: crate::naming::id::PanelItemId,
        item: crate::objects::panel::PanelItem,
    },
    /// A panel item moved or changed, the whole record recorded.
    ModifyPanelItem {
        id: crate::naming::id::PanelItemId,
        before: crate::objects::panel::PanelItem,
        after: crate::objects::panel::PanelItem,
    },
    /// A drawing from another program placed on a page.
    CreateUnderlay {
        id: crate::naming::id::UnderlayId,
        underlay: Box<crate::objects::underlay::Underlay>,
    },
    DeleteUnderlay {
        id: crate::naming::id::UnderlayId,
        underlay: Box<crate::objects::underlay::Underlay>,
    },
    /// An underlay moved, scaled or changed, the whole record recorded.
    ModifyUnderlay {
        id: crate::naming::id::UnderlayId,
        before: Box<crate::objects::underlay::Underlay>,
        after: Box<crate::objects::underlay::Underlay>,
    },
    /// An image kept in the project; the op names its bytes by their hash.
    CreateImage {
        id: crate::naming::id::ImageId,
        image: Box<crate::objects::image::Image>,
    },
    DeleteImage {
        id: crate::naming::id::ImageId,
        image: Box<crate::objects::image::Image>,
    },
    ModifyImage {
        id: crate::naming::id::ImageId,
        before: Box<crate::objects::image::Image>,
        after: Box<crate::objects::image::Image>,
    },
    CreateAttachment {
        id: crate::naming::id::AttachmentId,
        attachment: Box<crate::objects::attachment::Attachment>,
    },
    DeleteAttachment {
        id: crate::naming::id::AttachmentId,
        attachment: Box<crate::objects::attachment::Attachment>,
    },
    ModifyAttachment {
        id: crate::naming::id::AttachmentId,
        before: Box<crate::objects::attachment::Attachment>,
        after: Box<crate::objects::attachment::Attachment>,
    },
    /// An image placed on a page.
    CreatePlacedImage {
        id: crate::naming::id::PlacedImageId,
        placed: Box<crate::objects::image::PlacedImage>,
    },
    DeletePlacedImage {
        id: crate::naming::id::PlacedImageId,
        placed: Box<crate::objects::image::PlacedImage>,
    },
    ModifyPlacedImage {
        id: crate::naming::id::PlacedImageId,
        before: Box<crate::objects::image::PlacedImage>,
        after: Box<crate::objects::image::PlacedImage>,
    },
    CreateCable {
        id: CableId,
        cable: Cable,
    },
    DeleteCable {
        id: CableId,
        cable: Cable,
    },
    /// A cable's fields or cores changed, the whole struct recorded.
    ModifyCable {
        id: CableId,
        before: Cable,
        after: Cable,
    },
    /// Link two devices (F-ops `AddDeviceLink`/`RemoveDeviceLink`).
    AddDeviceLink {
        id: crate::naming::id::LinkId,
        link: crate::objects::user::DeviceLink,
    },
    RemoveDeviceLink {
        id: crate::naming::id::LinkId,
        link: crate::objects::user::DeviceLink,
    },
    SetProperty {
        object: ObjectRef,
        key: String,
        before: Option<String>,
        after: Option<String>,
    },
    EmbedDefinition {
        id: DefinitionId,
        definition: Definition,
    },
    RemoveDefinition {
        id: DefinitionId,
        definition: Definition,
    },
    SetProjectSettings {
        before: ProjectSettings,
        after: ProjectSettings,
    },
    /// Bookmark transaction `at` under `name`.
    NameVersion {
        name: crate::PointName,
        at: u64,
        /// A version's description; left out of the record when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    UnnameVersion {
        name: crate::PointName,
        at: u64,
        /// A version's description; left out of the record when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    /// A folder of pages at `index` in the folder order.
    AddFolder {
        id: FolderId,
        folder: Folder,
        index: usize,
    },
    RemoveFolder {
        id: FolderId,
        folder: Folder,
        index: usize,
    },
    /// Rename or re-parent a folder.
    ModifyFolder {
        id: FolderId,
        before: Folder,
        after: Folder,
    },
    /// A location or function added to its tree.
    AddDesignation(crate::document::project::DesignationEntry),
    /// A location or function taken out of its tree.
    RemoveDesignation(crate::document::project::DesignationEntry),
    /// One location or function renamed, described or put under another parent.
    ModifyDesignation {
        before: crate::document::project::DesignationEntry,
        after: crate::document::project::DesignationEntry,
    },
    /// Change the project's own data, as one whole value: anything but its locations and functions, which change
    /// through their own ops.
    ModifyProject {
        before: crate::document::project::Project,
        after: crate::document::project::Project,
    },
    /// Write one whole style record: `None` is no record. A `Standard` layer
    /// write goes to the company's layer, and is refused while there is none.
    SetStyle {
        layer: StyleLayer,
        catalogue: StyleCatalogue,
        id: StyleRef,
        before: Option<StyleRecord>,
        after: Option<StyleRecord>,
    },
    /// A library the project uses added, changed or taken out, with its copy when it is a layer of the standard. A file records
    /// the fields that changed.
    SetLibrary {
        id: LibraryId,
        before: Option<Box<Library>>,
        after: Option<Box<Library>>,
    },
    /// Pick the library that is the project's standard.
    SetStandard {
        before: Option<LibraryId>,
        after: Option<LibraryId>,
    },
    /// Set, change or remove one level's rule for a field (`None`: no rule). At the Standard level
    /// it is the company's.
    SetFieldRule {
        at: crate::objects::fields::RuleLevel,
        field: crate::objects::fields::FieldId,
        before: Option<crate::objects::fields::FieldRule>,
        after: Option<crate::objects::fields::FieldRule>,
    },
    /// Switch a check on or off at one level (`None`: the level below decides). At the Standard level it is
    /// the company's.
    SetCheckSwitch {
        at: crate::objects::fields::RuleLevel,
        check: crate::objects::checks::CheckKind,
        before: Option<bool>,
        after: Option<bool>,
    },
    /// An output set made.
    CreateOutputSet {
        id: crate::naming::id::OutputSetId,
        set: crate::objects::output_set::OutputSet,
    },
    /// An output set removed.
    DeleteOutputSet {
        id: crate::naming::id::OutputSetId,
        set: crate::objects::output_set::OutputSet,
    },
    /// An output set's name or settings changed: anything but its pages.
    ModifyOutputSet {
        id: crate::naming::id::OutputSetId,
        before: crate::objects::output_set::OutputSettings,
        after: crate::objects::output_set::OutputSettings,
    },
    /// What an output set leaves out of one page (`None`: nothing).
    SetOutputPage {
        id: crate::naming::id::OutputSetId,
        page: crate::naming::id::PageId,
        before: Option<crate::objects::output_set::LeftOut>,
        after: Option<crate::objects::output_set::LeftOut>,
    },
    /// A report made, or a ready-made one changed for the first time (then its whole record).
    CreateReport {
        id: crate::ReportId,
        report: crate::objects::report::Report,
    },
    /// A report removed; a ready-made one is as shipped again.
    DeleteReport {
        id: crate::ReportId,
        report: crate::objects::report::Report,
    },
    /// The choices of a report changed.
    ModifyReport {
        id: crate::ReportId,
        before: crate::objects::report::Report,
        after: crate::objects::report::Report,
    },
    /// Type the Order qty of a BOM row, change it, or clear it (`None`: worked out). (Boxed: it keeps every op small.)
    SetBomOrder {
        row: Box<crate::objects::bom::BomRowId>,
        before: Option<crate::objects::bom::OrderQty>,
        after: Option<crate::objects::bom::OrderQty>,
    },
    /// Name a group of the parts list, rename or move it, or take it away (`None`). (Boxed: it keeps every op small.)
    SetBomGroup {
        id: crate::BomGroupId,
        before: Option<Box<crate::objects::item_order::ItemGroup>>,
        after: Option<Box<crate::objects::item_order::ItemGroup>>,
    },
    /// Give a part its place in the parts list, move it, or let it wait again (`None`). (Boxed: it keeps every op small.)
    SetBomPlace {
        part: Box<crate::objects::bom::RowPart>,
        before: Option<Box<crate::objects::item_order::ItemPlace>>,
        after: Option<Box<crate::objects::item_order::ItemPlace>>,
    },
    /// Ignore a finding, change its reason, or put it back (`None`: not ignored).
    SetIgnore {
        finding: crate::objects::checks::Finding,
        before: Option<crate::objects::checks::Ignore>,
        after: Option<crate::objects::checks::Ignore>,
    },
}

fn pre(msg: String) -> ModelError {
    ModelError::Precondition(msg)
}

/// Precondition: `id` is not in `map`.
fn absent<K: Ord + Copy + std::fmt::Display, V>(map: &BTreeMap<K, V>, id: K, what: &str) -> Result<()> {
    if map.contains_key(&id) {
        return Err(pre(format!("{what} {id} already exists")));
    }
    Ok(())
}

/// Precondition: `map` holds exactly `v` at `id` (only that it holds something at `id` when not
/// `checked`).
fn holds<K: Ord + Copy + std::fmt::Display, V: PartialEq>(map: &BTreeMap<K, V>, id: K, v: &V, what: &str, checked: bool) -> Result<()> {
    match map.get(&id) {
        Some(cur) if !checked || cur == v => Ok(()),
        Some(_) => Err(pre(format!("{what} {id} differs from the recorded value"))),
        None => Err(pre(format!("{what} {id} does not exist"))),
    }
}

impl Op {
    /// The `ModifyCable` that makes cable `id` from `before` into `after`; `None` when they are
    /// the same.
    pub fn modify_cable(id: CableId, before: &Cable, after: Cable) -> Option<Op> {
        (before != &after).then(|| Op::ModifyCable { id, before: before.clone(), after })
    }

    /// The ops that make the project's own data `before` into `after`: one for each location and function added,
    /// taken out or changed, then a `ModifyProject` for the rest.
    pub fn of_project(before: &crate::Project, after: &crate::Project) -> Vec<Op> {
        use crate::document::project::{DesignationEntry, ListEntry};
        fn entries<I: Copy + Ord>(a: &[ListEntry<I>], b: &[ListEntry<I>], of: fn(ListEntry<I>) -> DesignationEntry, out: &mut Vec<Op>) {
            let find = |l: &[ListEntry<I>], id: I| l.iter().find(|e| e.id == id).cloned();
            out.extend(a.iter().filter(|e| find(b, e.id).is_none()).map(|e| Op::RemoveDesignation(of(e.clone()))));
            for e in b {
                match find(a, e.id) {
                    None => out.push(Op::AddDesignation(of(e.clone()))),
                    Some(was) if was != *e => out.push(Op::ModifyDesignation { before: of(was), after: of(e.clone()) }),
                    Some(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        entries(&before.locations, &after.locations, DesignationEntry::Location, &mut out);
        entries(&before.functions, &after.functions, DesignationEntry::Function, &mut out);
        // The rest changes between projects that hold the same trees, in the order the ops leave them.
        let mut trees = after.clone();
        trees.locations.sort_by_key(|e| e.id);
        trees.functions.sort_by_key(|e| e.id);
        let rest = crate::Project { locations: trees.locations.clone(), functions: trees.functions.clone(), ..before.clone() };
        if rest != trees {
            out.push(Op::ModifyProject { before: rest, after: trees });
        }
        out
    }

    /// Edit cable `id` within `ops` (a cable is written whole): `edit` changes the
    /// `after` of the `ModifyCable` that `ops` already holds for it, or of a new one from `doc`'s
    /// cable. A `ModifyCable` left unchanged is dropped; nothing when the cable is not there.
    pub fn edit_cable(doc: &Document, ops: &mut Vec<Op>, id: CableId, edit: impl FnOnce(&mut Cable)) {
        let at = ops.iter().position(|o| matches!(o, Op::ModifyCable { id: k, .. } if *k == id));
        match at {
            Some(i) => {
                if let Some(Op::ModifyCable { before, after, .. }) = ops.get_mut(i) {
                    edit(after);
                    if before == after {
                        ops.remove(i);
                    }
                }
            }
            None => {
                let Some(cab) = doc.cables.get(&id) else { return };
                let mut after = cab.clone();
                edit(&mut after);
                ops.extend(Op::modify_cable(id, cab, after));
            }
        }
    }

    /// Set property `key` of cable `id` to `value` within `ops` ([`Op::edit_cable`]).
    pub fn set_cable_property(doc: &Document, ops: &mut Vec<Op>, id: CableId, key: &str, value: Option<String>) {
        // A tag or description that does not read (too long, a hidden character) is left as it was:
        // the commands rule it out with the text types first.
        Op::edit_cable(doc, ops, id, |c| {
            let _ = c.set_value(key, value.as_deref());
        });
    }

    /// The op that undoes this one.
    pub fn inverse(&self) -> Op {
        match self.clone() {
            Op::AddPage { id, page, index } => Op::RemovePage { id, page, index },
            Op::RemovePage { id, page, index } => Op::AddPage { id, page, index },
            Op::ModifyPage { id, before, after } => Op::ModifyPage { id, before: after, after: before },
            Op::AddLayer { id, layer } => Op::RemoveLayer { id, layer },
            Op::RemoveLayer { id, layer } => Op::AddLayer { id, layer },
            Op::AddItem { id, item } => Op::RemoveItem { id, item },
            Op::RemoveItem { id, item } => Op::AddItem { id, item },
            Op::ModifyItem { id, before, after } => Op::ModifyItem { id, before: after, after: before },
            Op::CreateDevice { id, device } => Op::DeleteDevice { id, device },
            Op::DeleteDevice { id, device } => Op::CreateDevice { id, device },
            Op::ModifyDevice { id, before, after } => Op::ModifyDevice { id, before: after, after: before },
            Op::SetDeviceDefinition { id, before, after } => Op::SetDeviceDefinition { id, before: after, after: before },
            Op::AddConnectionPoint { id, connection_point } => Op::RemoveConnectionPoint { id, connection_point },
            Op::RemoveConnectionPoint { id, connection_point } => Op::AddConnectionPoint { id, connection_point },
            Op::ModifyConnectionPoint { id, before, after } => Op::ModifyConnectionPoint { id, before: after, after: before },
            Op::LinkRepresentation { id, rep } => Op::UnlinkRepresentation { id, rep },
            Op::UnlinkRepresentation { id, rep } => Op::LinkRepresentation { id, rep },
            Op::ModifyRepresentation { id, before, after } => Op::ModifyRepresentation { id, before: after, after: before },
            Op::CreateWire { id, wire } => Op::DeleteWire { id, wire },
            Op::DeleteWire { id, wire } => Op::CreateWire { id, wire },
            Op::ModifyWire { id, before, after } => Op::ModifyWire { id, before: after, after: before },
            Op::AddRoute { id, route } => Op::RemoveRoute { id, route },
            Op::RemoveRoute { id, route } => Op::AddRoute { id, route },
            Op::ModifyRoute { id, before, after } => Op::ModifyRoute { id, before: after, after: before },
            Op::CreateAid { id, aid } => Op::DeleteAid { id, aid },
            Op::DeleteAid { id, aid } => Op::CreateAid { id, aid },
            Op::ModifyAid { id, before, after } => Op::ModifyAid { id, before: after, after: before },
            Op::CreateLoosePart { id, part } => Op::DeleteLoosePart { id, part },
            Op::DeleteLoosePart { id, part } => Op::CreateLoosePart { id, part },
            Op::ModifyLoosePart { id, before, after } => Op::ModifyLoosePart { id, before: after, after: before },
            Op::CreateEnclosure { id, enclosure } => Op::DeleteEnclosure { id, enclosure },
            Op::DeleteEnclosure { id, enclosure } => Op::CreateEnclosure { id, enclosure },
            Op::ModifyEnclosure { id, before, after } => Op::ModifyEnclosure { id, before: after, after: before },
            Op::CreatePanelItem { id, item } => Op::DeletePanelItem { id, item },
            Op::DeletePanelItem { id, item } => Op::CreatePanelItem { id, item },
            Op::ModifyPanelItem { id, before, after } => Op::ModifyPanelItem { id, before: after, after: before },
            Op::CreateUnderlay { id, underlay } => Op::DeleteUnderlay { id, underlay },
            Op::DeleteUnderlay { id, underlay } => Op::CreateUnderlay { id, underlay },
            Op::ModifyUnderlay { id, before, after } => Op::ModifyUnderlay { id, before: after, after: before },
            Op::CreateImage { id, image } => Op::DeleteImage { id, image },
            Op::DeleteImage { id, image } => Op::CreateImage { id, image },
            Op::ModifyImage { id, before, after } => Op::ModifyImage { id, before: after, after: before },
            Op::CreateAttachment { id, attachment } => Op::DeleteAttachment { id, attachment },
            Op::DeleteAttachment { id, attachment } => Op::CreateAttachment { id, attachment },
            Op::ModifyAttachment { id, before, after } => Op::ModifyAttachment { id, before: after, after: before },
            Op::CreatePlacedImage { id, placed } => Op::DeletePlacedImage { id, placed },
            Op::DeletePlacedImage { id, placed } => Op::CreatePlacedImage { id, placed },
            Op::ModifyPlacedImage { id, before, after } => Op::ModifyPlacedImage { id, before: after, after: before },
            Op::CreateCable { id, cable } => Op::DeleteCable { id, cable },
            Op::DeleteCable { id, cable } => Op::CreateCable { id, cable },
            Op::ModifyCable { id, before, after } => Op::ModifyCable { id, before: after, after: before },
            Op::SetProperty { object, key, before, after } => Op::SetProperty { object, key, before: after, after: before },
            Op::EmbedDefinition { id, definition } => Op::RemoveDefinition { id, definition },
            Op::RemoveDefinition { id, definition } => Op::EmbedDefinition { id, definition },
            Op::SetProjectSettings { before, after } => Op::SetProjectSettings { before: after, after: before },
            Op::NameVersion { name, at, description } => Op::UnnameVersion { name, at, description },
            Op::UnnameVersion { name, at, description } => Op::NameVersion { name, at, description },
            Op::AddFolder { id, folder, index } => Op::RemoveFolder { id, folder, index },
            Op::RemoveFolder { id, folder, index } => Op::AddFolder { id, folder, index },
            Op::ModifyFolder { id, before, after } => Op::ModifyFolder { id, before: after, after: before },
            Op::SetStyle { layer, catalogue, id, before, after } => Op::SetStyle { layer, catalogue, id, before: after, after: before },
            Op::SetLibrary { id, before, after } => Op::SetLibrary { id, before: after, after: before },
            Op::SetStandard { before, after } => Op::SetStandard { before: after, after: before },
            Op::SetFieldRule { at, field, before, after } => Op::SetFieldRule { at, field, before: after, after: before },
            Op::SetCheckSwitch { at, check, before, after } => Op::SetCheckSwitch { at, check, before: after, after: before },
            Op::SetBomOrder { row, before, after } => Op::SetBomOrder { row, before: after, after: before },
            Op::SetBomGroup { id, before, after } => Op::SetBomGroup { id, before: after, after: before },
            Op::SetBomPlace { part, before, after } => Op::SetBomPlace { part, before: after, after: before },
            Op::SetIgnore { finding, before, after } => Op::SetIgnore { finding, before: after, after: before },
            Op::CreateOutputSet { id, set } => Op::DeleteOutputSet { id, set },
            Op::DeleteOutputSet { id, set } => Op::CreateOutputSet { id, set },
            Op::ModifyOutputSet { id, before, after } => Op::ModifyOutputSet { id, before: after, after: before },
            Op::CreateReport { id, report } => Op::DeleteReport { id, report },
            Op::DeleteReport { id, report } => Op::CreateReport { id, report },
            Op::ModifyReport { id, before, after } => Op::ModifyReport { id, before: after, after: before },
            Op::SetOutputPage { id, page, before, after } => Op::SetOutputPage { id, page, before: after, after: before },
            Op::AddDesignation(e) => Op::RemoveDesignation(e),
            Op::RemoveDesignation(e) => Op::AddDesignation(e),
            Op::ModifyDesignation { before, after } => Op::ModifyDesignation { before: after, after: before },
            Op::ModifyProject { before, after } => Op::ModifyProject { before: after, after: before },
            Op::AddDeviceLink { id, link } => Op::RemoveDeviceLink { id, link },
            Op::RemoveDeviceLink { id, link } => Op::AddDeviceLink { id, link },
        }
    }

    /// Apply to `doc`, checking the recorded preconditions.
    ///
    /// # Semantics
    /// - **Atomic:** every precondition is checked before anything changes, so on error `doc` is
    ///   exactly as it was.
    /// - Applies one op only; invariants that span ops are checked once per transaction by the
    ///   ledger, so a state between two ops of a transaction may break them.
    /// - Keeps the document's reverse indexes up to date.
    /// - After `op.apply(doc)` succeeds, `op.inverse().apply(doc)` succeeds and restores `doc`
    ///   exactly, unless a recorded value holds NaN (which never equals itself). The ledger's rollback
    ///   uses a variant that does not compare recorded values, so it always succeeds.
    ///
    /// # Errors
    /// [`ModelError::Precondition`] when the document does not hold the recorded `before` state.
    pub fn apply(&self, doc: &mut Document) -> Result<()> {
        let r = self.apply_unsettled(doc, true);
        settle(doc);
        r
    }

    /// [`Op::apply`] without settling the nets: the ledger settles them once after a
    /// whole transaction ([`settle`]).
    pub(crate) fn apply_unsettled(&self, doc: &mut Document, checked: bool) -> Result<()> {
        let mut conn = std::mem::take(&mut doc.conn);
        conn.before_op(doc, self);
        let r = self.apply_with(doc, checked);
        match &r {
            Ok(()) => conn.after_op(doc, self),
            Err(_) => conn.repair(doc, self),
        }
        doc.conn = conn;
        r
    }

    /// Undo this op, which was the last change applied to `doc`, by applying its inverse without
    /// comparing recorded values (only that the objects it names exist and positions are in
    /// range).
    ///
    /// # Semantics
    /// Used by the ledger to roll back a refused transaction. Comparing recorded values could
    /// refuse a rollback that must succeed: a value holding NaN (refused by the end-of-transaction
    /// check) never equals itself. The index is updated from the values actually displaced.
    ///
    /// It writes the recorded value back, which need not be bit-identical to what the document
    /// held when that value compared equal: `-0.0` where the document held `0.0`, for example.
    /// So it is only for undoing the op just applied, whose recorded value is what it wrote.
    ///
    /// # Errors
    /// [`ModelError::Precondition`] only when `doc` is not the state this op produced.
    pub(crate) fn revert(&self, doc: &mut Document) -> Result<()> {
        self.inverse().apply_unsettled(doc, false)
    }

    fn apply_with(&self, doc: &mut Document, checked: bool) -> Result<()> {
        self.change(doc, checked)?;
        self.redraw(doc);
        Ok(())
    }

    /// Works out the pictures of the placed symbols this op touched, and of no other ([`crate::document::pictures`]).
    #[allow(clippy::wildcard_enum_match_arm)]
    fn redraw(&self, doc: &mut Document) {
        let said = |d: &Device| d.behaviour.as_ref().map(|s| (s.main.closed_in.clone(), s.main.figures.position_names.clone()));
        let of_device = |doc: &mut Document, id: DeviceId| {
            for rep in crate::document::index::referrers(&doc.index.subject_reps, &crate::Subject::Device(id)).collect::<Vec<_>>() {
                doc.redraw(rep);
            }
        };
        match self {
            Op::AddItem { id, .. } | Op::ModifyItem { id, .. } | Op::RemoveItem { id, .. } => doc.redraw_item(*id),
            Op::CreateDevice { id, device } | Op::DeleteDevice { id, device } if said(device).is_some() => of_device(doc, *id),
            Op::ModifyDevice { id, before, after } if said(before) != said(after) => of_device(doc, *id),
            Op::LinkRepresentation { rep, .. } | Op::UnlinkRepresentation { rep, .. } => rep.items.iter().for_each(|i| doc.redraw_item(*i)),
            Op::ModifyRepresentation { before, after, .. } => before.items.iter().chain(&after.items).for_each(|i| doc.redraw_item(*i)),
            Op::EmbedDefinition { id, definition } | Op::RemoveDefinition { id, definition } if definition.smart.is_some() => doc.redraw_symbol(*id),
            _ => {}
        }
    }

    fn change(&self, doc: &mut Document, checked: bool) -> Result<()> {
        match self {
            Op::AddPage { id, page, index } => {
                absent(&doc.pages, *id, "page")?;
                if *index > doc.page_order.len() {
                    return Err(pre(format!("page index {index} is past the end")));
                }
                doc.index.page(*id, page, Delta::Add);
                doc.pages.insert(*id, page.clone());
                doc.page_order.insert(*index, *id);
                doc.book.forget();
            }
            Op::RemovePage { id, page, index } => {
                if doc.page_order.get(*index) != Some(id) {
                    return Err(pre(format!("page {id} is not at index {index}")));
                }
                holds(&doc.pages, *id, page, "page", checked)?;
                if let Some(old) = doc.pages.remove(id) {
                    doc.index.page(*id, &old, Delta::Remove);
                }
                doc.page_order.remove(*index);
                doc.book.forget();
            }
            Op::ModifyPage { id, before, after } => {
                holds(&doc.pages, *id, before, "page", checked)?;
                if checked && !before.kind.same_kind(after.kind) {
                    return Err(pre(format!(
                        "page {id}: a page's kind is set when it is made (a panel layout page's scale and the report a report page shows may change)"
                    )));
                }
                if before.folder != after.folder {
                    doc.book.forget();
                }
                if let Some(old) = doc.pages.insert(*id, after.clone()) {
                    doc.index.page(*id, &old, Delta::Remove);
                }
                doc.index.page(*id, after, Delta::Add);
            }
            Op::AddLayer { id, layer } => {
                absent(&doc.layers, *id, "layer")?;
                doc.layers.insert(*id, layer.clone());
            }
            Op::RemoveLayer { id, layer } => {
                holds(&doc.layers, *id, layer, "layer", checked)?;
                doc.layers.remove(id);
            }
            Op::AddItem { id, item } => {
                absent(&doc.items, *id, "item")?;
                doc.index.item(*id, item, Delta::Add);
                doc.items.insert(*id, item.clone());
            }
            Op::ModifyItem { id, before, after } => {
                holds(&doc.items, *id, before, "item", checked)?;
                if let Some(old) = doc.items.insert(*id, after.clone()) {
                    doc.index.item(*id, &old, Delta::Remove);
                }
                doc.index.item(*id, after, Delta::Add);
            }
            Op::RemoveItem { id, item } => {
                holds(&doc.items, *id, item, "item", checked)?;
                if let Some(old) = doc.items.remove(id) {
                    doc.index.item(*id, &old, Delta::Remove);
                }
            }
            Op::CreateDevice { id, device } => {
                absent(&doc.devices, *id, "device")?;
                doc.index.device(*id, device, Delta::Add);
                doc.devices.insert(*id, device.clone());
            }
            Op::DeleteDevice { id, device } => {
                holds(&doc.devices, *id, device, "device", checked)?;
                if doc.links_of(*id).next().is_some() {
                    return Err(pre(format!("device {id} is linked to another device; remove its links first")));
                }
                if let Some(old) = doc.devices.remove(id) {
                    doc.index.device(*id, &old, Delta::Remove);
                }
            }
            Op::ModifyDevice { id, before, after } => {
                holds(&doc.devices, *id, before, "device", checked)?;
                if let Some(old) = doc.devices.insert(*id, after.clone()) {
                    doc.index.device(*id, &old, Delta::Remove);
                }
                doc.index.device(*id, after, Delta::Add);
            }
            Op::SetDeviceDefinition { id, before, after } => {
                let c = doc.devices.get(id).ok_or_else(|| pre(format!("device {id} does not exist")))?;
                if checked && c.definition != *before {
                    return Err(pre(format!("device {id}'s definition differs from the recorded value")));
                }
                if let Some(old) = doc.devices.remove(id) {
                    doc.index.device(*id, &old, Delta::Remove);
                    let new = Device { definition: *after, ..old };
                    doc.index.device(*id, &new, Delta::Add);
                    doc.devices.insert(*id, new);
                }
            }
            Op::AddConnectionPoint { id, connection_point } => {
                absent(&doc.connection_points, *id, "connection_point")?;
                doc.index.connection_point(*id, connection_point, Delta::Add);
                doc.connection_points.insert(*id, connection_point.clone());
            }
            Op::RemoveConnectionPoint { id, connection_point } => {
                holds(&doc.connection_points, *id, connection_point, "connection_point", checked)?;
                if let Some(old) = doc.connection_points.remove(id) {
                    doc.index.connection_point(*id, &old, Delta::Remove);
                }
            }
            Op::ModifyConnectionPoint { id, before, after } => {
                if !before.same_point(after) {
                    return Err(pre(format!("connection point {id}: only its role, polarity, not used mark, heading and seat change")));
                }
                let x = doc.connection_points.get_mut(id).ok_or_else(|| pre(format!("connection point {id} does not exist")))?;
                if checked && *before != *x {
                    return Err(pre(format!("connection point {id} differs from the recorded value")));
                }
                let old = std::mem::replace(x, after.clone());
                doc.index.connection_point(*id, &old, Delta::Remove);
                doc.index.connection_point(*id, after, Delta::Add);
            }
            Op::LinkRepresentation { id, rep } => {
                absent(&doc.representations, *id, "representation")?;
                doc.index.representation(*id, rep, Delta::Add);
                doc.representations.insert(*id, rep.clone());
            }
            Op::ModifyRepresentation { id, before, after } => {
                holds(&doc.representations, *id, before, "representation", checked)?;
                if let Some(old) = doc.representations.insert(*id, after.clone()) {
                    doc.index.representation(*id, &old, Delta::Remove);
                }
                doc.index.representation(*id, after, Delta::Add);
            }
            Op::UnlinkRepresentation { id, rep } => {
                holds(&doc.representations, *id, rep, "representation", checked)?;
                if let Some(old) = doc.representations.remove(id) {
                    doc.index.representation(*id, &old, Delta::Remove);
                }
            }
            Op::CreateWire { id, wire } => {
                absent(&doc.wires, *id, "wire")?;
                if wire.ends[0] == wire.ends[1] {
                    return Err(pre(format!("wire {id} would end twice at one connection point")));
                }
                doc.index.conductor(*id, wire, Delta::Add);
                doc.wires.insert(*id, wire.clone());
            }
            Op::DeleteWire { id, wire } => {
                holds(&doc.wires, *id, wire, "wire", checked)?;
                if let Some(old) = doc.wires.remove(id) {
                    doc.index.conductor(*id, &old, Delta::Remove);
                }
            }
            Op::ModifyWire { id, before, after } => {
                if !before.same_wire(after) {
                    return Err(pre(format!("wire {id}: a wire's ends and conductor never change")));
                }
                let w = doc.wires.get_mut(id).ok_or_else(|| pre(format!("wire {id} does not exist")))?;
                if checked && *before != *w {
                    return Err(pre(format!("wire {id} differs from the recorded value")));
                }
                let old = std::mem::replace(w, after.clone());
                doc.index.conductor(*id, &old, Delta::Remove);
                doc.index.conductor(*id, after, Delta::Add);
            }
            Op::AddRoute { id, route } => {
                absent(&doc.routes, *id, "route")?;
                route.check(*id).map_err(|e| pre(format!("route {id}: {e}")))?;
                doc.index.route(*id, route, Delta::Add);
                doc.routes.insert(*id, route.clone());
            }
            Op::RemoveRoute { id, route } => {
                holds(&doc.routes, *id, route, "route", checked)?;
                if let Some(old) = doc.routes.remove(id) {
                    doc.index.route(*id, &old, Delta::Remove);
                }
            }
            Op::ModifyRoute { id, before, after } => {
                holds(&doc.routes, *id, before, "route", checked)?;
                after.check(*id).map_err(|e| pre(format!("route {id}: {e}")))?;
                if let Some(old) = doc.routes.insert(*id, after.clone()) {
                    doc.index.route(*id, &old, Delta::Remove);
                }
                doc.index.route(*id, after, Delta::Add);
            }
            Op::CreateAid { id, aid } => {
                absent(&doc.aids, *id, "aid")?;
                if let Some(e) = aid.problem() {
                    return Err(pre(format!("aid {id}: {e}")));
                }
                doc.index.aid(*id, aid, Delta::Add);
                doc.aids.insert(*id, aid.clone());
            }
            Op::DeleteAid { id, aid } => {
                holds(&doc.aids, *id, aid, "aid", checked)?;
                if let Some(old) = doc.aids.remove(id) {
                    doc.index.aid(*id, &old, Delta::Remove);
                }
            }
            Op::ModifyAid { id, before, after } => {
                holds(&doc.aids, *id, before, "aid", checked)?;
                if let Some(e) = after.problem() {
                    return Err(pre(format!("aid {id}: {e}")));
                }
                if let Some(old) = doc.aids.insert(*id, after.clone()) {
                    doc.index.aid(*id, &old, Delta::Remove);
                }
                doc.index.aid(*id, after, Delta::Add);
            }
            Op::CreateLoosePart { id, part } => {
                absent(&doc.loose_parts, *id, "loose part")?;
                if let Some(e) = part.problem() {
                    return Err(pre(format!("loose part {id}: {e}")));
                }
                doc.loose_parts.insert(*id, part.clone());
            }
            Op::DeleteLoosePart { id, part } => {
                holds(&doc.loose_parts, *id, part, "loose part", checked)?;
                doc.loose_parts.remove(id);
            }
            Op::ModifyLoosePart { id, before, after } => {
                holds(&doc.loose_parts, *id, before, "loose part", checked)?;
                if let Some(e) = after.problem() {
                    return Err(pre(format!("loose part {id}: {e}")));
                }
                doc.loose_parts.insert(*id, after.clone());
            }
            Op::CreateEnclosure { id, enclosure } => {
                absent(&doc.enclosures, *id, "enclosure")?;
                if let Some(e) = enclosure.problem() {
                    return Err(pre(format!("enclosure {id}: {e}")));
                }
                doc.enclosures.insert(*id, enclosure.clone());
            }
            Op::DeleteEnclosure { id, enclosure } => {
                holds(&doc.enclosures, *id, enclosure, "enclosure", checked)?;
                doc.enclosures.remove(id);
            }
            Op::ModifyEnclosure { id, before, after } => {
                holds(&doc.enclosures, *id, before, "enclosure", checked)?;
                if let Some(e) = after.problem() {
                    return Err(pre(format!("enclosure {id}: {e}")));
                }
                doc.enclosures.insert(*id, after.clone());
            }
            Op::CreatePanelItem { id, item } => {
                absent(&doc.panel_items, *id, "panel item")?;
                if let Some(e) = item.problem() {
                    return Err(pre(format!("panel item {id}: {e}")));
                }
                doc.panel_items.insert(*id, item.clone());
            }
            Op::DeletePanelItem { id, item } => {
                holds(&doc.panel_items, *id, item, "panel item", checked)?;
                doc.panel_items.remove(id);
            }
            Op::ModifyPanelItem { id, before, after } => {
                holds(&doc.panel_items, *id, before, "panel item", checked)?;
                if let Some(e) = after.problem() {
                    return Err(pre(format!("panel item {id}: {e}")));
                }
                doc.panel_items.insert(*id, after.clone());
            }
            Op::CreateUnderlay { id, underlay } => {
                absent(&doc.underlays, *id, "underlay")?;
                if let Some(e) = underlay.problem() {
                    return Err(pre(format!("underlay {id}: {e}")));
                }
                doc.underlays.insert(*id, (**underlay).clone());
            }
            Op::DeleteUnderlay { id, underlay } => {
                holds(&doc.underlays, *id, underlay, "underlay", checked)?;
                doc.underlays.remove(id);
            }
            Op::ModifyUnderlay { id, before, after } => {
                holds(&doc.underlays, *id, before, "underlay", checked)?;
                if let Some(e) = after.problem() {
                    return Err(pre(format!("underlay {id}: {e}")));
                }
                doc.underlays.insert(*id, (**after).clone());
            }
            Op::CreateImage { id, image } => {
                absent(&doc.images, *id, "image")?;
                if let Some(e) = image.problem() {
                    return Err(pre(format!("image {id}: {e}")));
                }
                doc.images.insert(*id, (**image).clone());
            }
            Op::DeleteImage { id, image } => {
                holds(&doc.images, *id, image, "image", checked)?;
                doc.images.remove(id);
            }
            Op::ModifyImage { id, before, after } => {
                holds(&doc.images, *id, before, "image", checked)?;
                if let Some(e) = after.problem() {
                    return Err(pre(format!("image {id}: {e}")));
                }
                doc.images.insert(*id, (**after).clone());
            }
            Op::CreateAttachment { id, attachment } => {
                absent(&doc.attachments, *id, "attachment")?;
                if let Some(e) = attachment.problem() {
                    return Err(pre(format!("attachment {id}: {e}")));
                }
                doc.attachments.insert(*id, (**attachment).clone());
            }
            Op::DeleteAttachment { id, attachment } => {
                holds(&doc.attachments, *id, attachment, "attachment", checked)?;
                doc.attachments.remove(id);
            }
            Op::ModifyAttachment { id, before, after } => {
                holds(&doc.attachments, *id, before, "attachment", checked)?;
                if let Some(e) = after.problem() {
                    return Err(pre(format!("attachment {id}: {e}")));
                }
                doc.attachments.insert(*id, (**after).clone());
            }
            Op::CreatePlacedImage { id, placed } => {
                absent(&doc.placed_images, *id, "placed image")?;
                if let Some(e) = placed.problem() {
                    return Err(pre(format!("placed image {id}: {e}")));
                }
                doc.placed_images.insert(*id, (**placed).clone());
            }
            Op::DeletePlacedImage { id, placed } => {
                holds(&doc.placed_images, *id, placed, "placed image", checked)?;
                doc.placed_images.remove(id);
            }
            Op::ModifyPlacedImage { id, before, after } => {
                holds(&doc.placed_images, *id, before, "placed image", checked)?;
                if let Some(e) = after.problem() {
                    return Err(pre(format!("placed image {id}: {e}")));
                }
                doc.placed_images.insert(*id, (**after).clone());
            }
            Op::CreateCable { id, cable } => {
                absent(&doc.cables, *id, "cable")?;
                doc.index.cable(*id, cable, Delta::Add);
                doc.cables.insert(*id, cable.clone());
            }
            Op::DeleteCable { id, cable } => {
                holds(&doc.cables, *id, cable, "cable", checked)?;
                if let Some(old) = doc.cables.remove(id) {
                    doc.index.cable(*id, &old, Delta::Remove);
                }
            }
            Op::ModifyCable { id, before, after } => {
                holds(&doc.cables, *id, before, "cable", checked)?;
                if let Some(old) = doc.cables.insert(*id, after.clone()) {
                    doc.index.cable(*id, &old, Delta::Remove);
                }
                doc.index.cable(*id, after, Delta::Add);
            }
            Op::SetProperty { object, key, before, after } => {
                let reserved = match object.holder() {
                    Some(h) => crate::naming::keys::is_reserved_on(h, key),
                    None => crate::naming::keys::is_reserved(key),
                };
                if reserved {
                    return Err(pre(format!("property {key} is a field of its object; that object's Modify op changes it")));
                }
                // A cable is written whole; only ModifyCable changes it.
                if matches!(object, ObjectRef::Cable(_)) {
                    return Err(pre(format!("property {key} of a cable is written with the cable; ModifyCable changes it")));
                }
                let props = match object {
                    ObjectRef::Device(id) => doc.devices.get_mut(id).map(|c| &mut c.properties),
                    ObjectRef::Wire(id) => doc.wires.get_mut(id).map(|c| &mut c.display),
                    ObjectRef::Cable(_) => None,
                    ObjectRef::Page(id) => doc.pages.get_mut(id).map(|p| &mut p.display),
                    ObjectRef::Project => Some(&mut doc.display),
                    ObjectRef::Standard => doc.company_mut().map(|s| &mut s.values),
                }
                .ok_or_else(|| pre(format!("{object:?} does not exist")))?;
                if checked && props.get(key) != before.as_ref() {
                    return Err(pre(format!("property {key} of {object:?} differs from the recorded value")));
                }
                let old = match after {
                    Some(v) => props.insert(key.clone(), v.clone()),
                    None => props.remove(key),
                };
                // A style choice is indexed: the style's explicit users.
                if crate::objects::styles::is_choice_key(key) {
                    let obj = *object;
                    if !matches!(obj, ObjectRef::Project | ObjectRef::Standard) {
                        if let Some(old) = &old {
                            doc.index.style_choice(obj, key, old, Delta::Remove);
                        }
                        if let Some(new) = after {
                            doc.index.style_choice(obj, key, new, Delta::Add);
                        }
                    }
                }
            }
            Op::EmbedDefinition { id, definition } => {
                absent(&doc.definitions, *id, "definition")?;
                doc.definitions.insert(*id, definition.clone());
            }
            Op::RemoveDefinition { id, definition } => {
                holds(&doc.definitions, *id, definition, "definition", checked)?;
                doc.definitions.remove(id);
            }
            Op::AddDeviceLink { id, link } => {
                absent(&doc.device_links, *id, "device link")?;
                if link.a == link.b || !doc.devices.contains_key(&link.a) || !doc.devices.contains_key(&link.b) {
                    return Err(pre(format!("device link {id} must join two different devices that exist")));
                }
                if doc.links_of(link.a).any(|(_, l)| l.same_as(link)) {
                    return Err(pre(format!("device link {id} repeats a link the devices already have")));
                }
                doc.index.device_link(*id, link, Delta::Add);
                doc.device_links.insert(*id, *link);
            }
            Op::RemoveDeviceLink { id, link } => {
                holds(&doc.device_links, *id, link, "device link", checked)?;
                if let Some(old) = doc.device_links.remove(id) {
                    doc.index.device_link(*id, &old, Delta::Remove);
                }
            }
            Op::AddDesignation(e) => doc.project.change_entry(None, Some(e), checked)?,
            Op::RemoveDesignation(e) => doc.project.change_entry(Some(e), None, checked)?,
            Op::ModifyDesignation { before, after } => doc.project.change_entry(Some(before), Some(after), checked)?,
            Op::ModifyProject { before, after } => {
                if checked && &doc.project != before {
                    return Err(pre("the project's own data differ from the recorded value".into()));
                }
                if before.locations != after.locations || before.functions != after.functions {
                    return Err(pre("a location or function changes through its own op".into()));
                }
                doc.project = after.clone();
            }
            Op::SetProjectSettings { before, after } => {
                if checked && &doc.settings != before {
                    return Err(pre("project settings differ from the recorded value".into()));
                }
                doc.settings = after.clone();
            }
            Op::NameVersion { name, at, .. } => {
                if doc.versions.contains_key(name) {
                    return Err(pre(format!("{} {name:?} is already named", kind_word(name))));
                }
                doc.versions.insert(name.clone(), *at);
            }
            Op::UnnameVersion { name, at, .. } => {
                if doc.versions.get(name) != Some(at) {
                    return Err(pre(format!("version name {name:?} does not name transaction {at}")));
                }
                doc.versions.remove(name);
            }
            Op::AddFolder { id, folder, index } => {
                absent(&doc.folders, *id, "folder")?;
                if *index > doc.folder_order.len() {
                    return Err(pre(format!("folder index {index} is past the end")));
                }
                doc.index.folder(*id, folder, Delta::Add);
                doc.folders.insert(*id, folder.clone());
                doc.folder_order.insert(*index, *id);
                doc.book.forget();
            }
            Op::RemoveFolder { id, folder, index } => {
                if doc.folder_order.get(*index) != Some(id) {
                    return Err(pre(format!("folder {id} is not at index {index}")));
                }
                holds(&doc.folders, *id, folder, "folder", checked)?;
                if let Some(old) = doc.folders.remove(id) {
                    doc.index.folder(*id, &old, Delta::Remove);
                }
                doc.folder_order.remove(*index);
                doc.book.forget();
            }
            Op::ModifyFolder { id, before, after } => {
                holds(&doc.folders, *id, before, "folder", checked)?;
                if let Some(old) = doc.folders.insert(*id, after.clone()) {
                    doc.index.folder(*id, &old, Delta::Remove);
                }
                doc.index.folder(*id, after, Delta::Add);
                doc.book.forget();
            }
            Op::SetStyle { layer, catalogue, id, before, after } => {
                if *catalogue == crate::StyleCatalogue::TerminalType {
                    doc.terminal_types_changed();
                }
                let cats = match layer {
                    StyleLayer::Project => &mut doc.styles,
                    StyleLayer::Standard => {
                        &mut doc.company_mut().ok_or_else(|| pre(format!("style {catalogue}/{id}: the project has no standard of its own")))?.styles
                    }
                };
                if let Some(r) = after.as_ref().filter(|r| r.catalogue() != *catalogue) {
                    return Err(pre(format!("style {catalogue}/{id}: a {} record filed under {catalogue}", r.catalogue())));
                }
                if let Some(why) = after.as_ref().and_then(|r| r.body.part()).and_then(crate::objects::styles::KeptPart::problem) {
                    return Err(pre(format!("style {catalogue}/{id}: {why}")));
                }
                let current = cats.get(catalogue).and_then(|c| c.get(id));
                if checked && current != before.as_ref() {
                    return Err(pre(format!("style {catalogue}/{id} ({}) differs from the recorded value", layer.word())));
                }
                if let Some(old) = crate::objects::styles::put(cats, *catalogue, id, after.as_ref()) {
                    doc.index.style(*layer, id, &old, Delta::Remove);
                }
                if let Some(r) = after {
                    doc.index.style(*layer, id, r, Delta::Add);
                }
            }
            Op::SetLibrary { id, before, after } => {
                if checked && doc.libraries.get(id) != before.as_deref() {
                    return Err(pre(format!("library {id} differs from the recorded value")));
                }
                doc.change_layers(|d| match after {
                    Some(l) => drop(d.libraries.insert(*id, (**l).clone())),
                    None => drop(d.libraries.remove(id)),
                });
            }
            Op::SetStandard { before, after } => {
                if checked && doc.standard != *before {
                    return Err(pre("the project's standard differs from the recorded value".into()));
                }
                doc.change_layers(|d| d.standard = *after);
            }
            Op::SetFieldRule { at, field, before, after } => {
                if let Some(p) = after.as_ref().and_then(|r| crate::objects::fields::rule_problem(*field, r)) {
                    return Err(pre(p));
                }
                let rules = match at {
                    crate::objects::fields::RuleLevel::Project => &mut doc.settings.fields,
                    crate::objects::fields::RuleLevel::Standard => match doc.company_mut() {
                        Some(s) => &mut s.fields,
                        None => return Err(pre("the project has no standard of its own to hold field rules".into())),
                    },
                };
                if checked && rules.get(field) != before.as_ref() {
                    return Err(pre(format!("the rule for {} differs from the recorded value", field.word())));
                }
                match after {
                    Some(r) => {
                        rules.insert(*field, r.clone());
                    }
                    None => {
                        rules.remove(field);
                    }
                }
            }
            Op::SetCheckSwitch { at, check, before, after } => {
                let switches = match at {
                    crate::objects::fields::RuleLevel::Project => &mut doc.settings.checks,
                    crate::objects::fields::RuleLevel::Standard => match doc.company_mut() {
                        Some(s) => &mut s.checks,
                        None => return Err(pre("the project has no standard of its own to hold check switches".into())),
                    },
                };
                if checked && switches.get(check) != before.as_ref() {
                    return Err(pre(format!("the switch of {} differs from the recorded value", check.name())));
                }
                match after {
                    Some(on) => switches.insert(*check, *on),
                    None => switches.remove(check),
                };
            }
            Op::SetBomOrder { row, before, after } => {
                if checked && doc.bom_orders.get(row) != before.as_ref() {
                    return Err(pre("the Order qty of a BOM row differs from the recorded value".into()));
                }
                if let Some(m) = after.as_ref().and_then(crate::objects::bom::OrderQty::problem) {
                    return Err(pre(m));
                }
                match after {
                    Some(o) => doc.bom_orders.insert((**row).clone(), o.clone()),
                    None => doc.bom_orders.remove(row),
                };
            }
            Op::SetBomGroup { id, before, after } => {
                if checked && doc.bom_groups.get(id) != before.as_deref() {
                    return Err(pre("a group of the parts list differs from the recorded value".into()));
                }
                if before.is_none() && after.is_some() && doc.bom_groups.len() >= crate::objects::item_order::MAX_GROUPS {
                    return Err(pre(format!("a project has at most {} groups in its parts list", crate::objects::item_order::MAX_GROUPS)));
                }
                match after {
                    Some(g) => doc.bom_groups.insert(*id, (**g).clone()),
                    None => doc.bom_groups.remove(id),
                };
            }
            Op::SetBomPlace { part, before, after } => {
                if checked && doc.bom_places.get(part) != before.as_deref() {
                    return Err(pre("the place of a part in the parts list differs from the recorded value".into()));
                }
                match after {
                    Some(p) => doc.bom_places.insert((**part).clone(), (**p).clone()),
                    None => doc.bom_places.remove(part),
                };
            }
            Op::CreateOutputSet { id, set } => {
                absent(&doc.output_sets, *id, "output set")?;
                doc.output_sets.insert(*id, set.clone());
            }
            Op::DeleteOutputSet { id, set } => {
                holds(&doc.output_sets, *id, set, "output set", checked)?;
                doc.output_sets.remove(id);
            }
            Op::ModifyOutputSet { id, before, after } => match doc.output_sets.get_mut(id) {
                Some(set) if !checked || set.settings == *before => set.settings = after.clone(),
                Some(_) => return Err(pre(format!("output set {id} differs from the recorded value"))),
                None => return Err(pre(format!("output set {id} does not exist"))),
            },
            Op::SetOutputPage { id, page, before, after } => {
                let Some(set) = doc.output_sets.get_mut(id) else { return Err(pre(format!("output set {id} does not exist"))) };
                if checked && set.left_out.get(page) != before.as_ref() {
                    return Err(pre(format!("what output set {id} leaves out of page {page} differs from the recorded value")));
                }
                match after {
                    Some(l) => set.left_out.insert(*page, l.clone()),
                    None => set.left_out.remove(page),
                };
            }
            Op::CreateReport { id, report } => {
                absent(&doc.reports, *id, "report")?;
                doc.reports.insert(*id, report.clone());
            }
            Op::DeleteReport { id, report } => {
                holds(&doc.reports, *id, report, "report", checked)?;
                doc.reports.remove(id);
            }
            Op::ModifyReport { id, before, after } => {
                holds(&doc.reports, *id, before, "report", checked)?;
                doc.reports.insert(*id, after.clone());
            }
            Op::SetIgnore { finding, before, after } => {
                if checked && doc.ignored.get(finding) != before.as_ref() {
                    return Err(pre(format!("whether a finding of {} is ignored differs from the recorded value", finding.check.name())));
                }
                match after {
                    Some(i) => doc.ignored.insert(finding.clone(), i.clone()),
                    None => doc.ignored.remove(finding),
                };
            }
        }
        Ok(())
    }

    /// The assets the op names (an underlay's kept DXF and [`Op::pictures`]): what a save puts in the file.
    pub fn assets(&self) -> Vec<crate::objects::underlay::AssetHash> {
        match self {
            Op::CreateUnderlay { underlay, .. } | Op::DeleteUnderlay { underlay, .. } => vec![underlay.dxf],
            Op::ModifyUnderlay { before, after, .. } if before.dxf == after.dxf => vec![after.dxf],
            Op::ModifyUnderlay { before, after, .. } => vec![before.dxf, after.dxf],
            _ => self.pictures(),
        }
    }

    /// The pictures among [`Op::assets`], an image's bytes and the part views of a panel from 3D: read only when one is
    /// shown, never to open a project, and a project whose copy is lost still opens and saves.
    pub fn pictures(&self) -> Vec<crate::objects::underlay::AssetHash> {
        match self {
            Op::CreateImage { image, .. } | Op::DeleteImage { image, .. } => vec![image.hash],
            Op::ModifyImage { before, after, .. } if before.hash == after.hash => vec![after.hash],
            Op::ModifyImage { before, after, .. } => vec![before.hash, after.hash],
            Op::CreateAttachment { attachment, .. } | Op::DeleteAttachment { attachment, .. } => vec![attachment.hash],
            Op::ModifyAttachment { before, after, .. } if before.hash == after.hash => vec![after.hash],
            Op::ModifyAttachment { before, after, .. } => vec![before.hash, after.hash],
            Op::LinkRepresentation { rep, .. } | Op::UnlinkRepresentation { rep, .. } => rep.form.views().collect(),
            Op::ModifyRepresentation { before, after, .. } => {
                before.form.views().filter(|b| after.form.views().all(|a| a != *b)).chain(after.form.views()).collect()
            }
            Op::CreateEnclosure { enclosure, .. } | Op::DeleteEnclosure { enclosure, .. } => enclosure.views().collect(),
            Op::ModifyEnclosure { before, after, .. } => before.views().filter(|b| after.views().all(|a| a != *b)).chain(after.views()).collect(),
            _ => Vec::new(),
        }
    }

    /// A short name for listings.
    pub fn name(&self) -> &'static str {
        match self {
            Op::AddPage { .. } => "AddPage",
            Op::ModifyPage { .. } => "ModifyPage",
            Op::RemovePage { .. } => "RemovePage",
            Op::AddLayer { .. } => "AddLayer",
            Op::RemoveLayer { .. } => "RemoveLayer",
            Op::AddItem { .. } => "AddItem",
            Op::ModifyItem { .. } => "ModifyItem",
            Op::RemoveItem { .. } => "RemoveItem",
            Op::CreateDevice { .. } => "CreateDevice",
            Op::DeleteDevice { .. } => "DeleteDevice",
            Op::ModifyDevice { .. } => "ModifyDevice",
            Op::SetDeviceDefinition { .. } => "SetDeviceDefinition",
            Op::AddConnectionPoint { .. } => "AddConnectionPoint",
            Op::RemoveConnectionPoint { .. } => "RemoveConnectionPoint",
            Op::ModifyConnectionPoint { .. } => "ModifyConnectionPoint",
            Op::LinkRepresentation { .. } => "LinkRepresentation",
            Op::ModifyRepresentation { .. } => "ModifyRepresentation",
            Op::UnlinkRepresentation { .. } => "UnlinkRepresentation",
            Op::CreateWire { .. } => "CreateWire",
            Op::DeleteWire { .. } => "DeleteWire",
            Op::ModifyWire { .. } => "ModifyWire",
            Op::AddRoute { .. } => "AddRoute",
            Op::RemoveRoute { .. } => "RemoveRoute",
            Op::ModifyRoute { .. } => "ModifyRoute",
            Op::CreateAid { .. } => "CreateAid",
            Op::DeleteAid { .. } => "DeleteAid",
            Op::ModifyAid { .. } => "ModifyAid",
            Op::CreateLoosePart { .. } => "CreateLoosePart",
            Op::DeleteLoosePart { .. } => "DeleteLoosePart",
            Op::ModifyLoosePart { .. } => "ModifyLoosePart",
            Op::CreateEnclosure { .. } => "CreateEnclosure",
            Op::DeleteEnclosure { .. } => "DeleteEnclosure",
            Op::ModifyEnclosure { .. } => "ModifyEnclosure",
            Op::CreatePanelItem { .. } => "CreatePanelItem",
            Op::DeletePanelItem { .. } => "DeletePanelItem",
            Op::ModifyPanelItem { .. } => "ModifyPanelItem",
            Op::CreateUnderlay { .. } => "CreateUnderlay",
            Op::DeleteUnderlay { .. } => "DeleteUnderlay",
            Op::ModifyUnderlay { .. } => "ModifyUnderlay",
            Op::CreateImage { .. } => "CreateImage",
            Op::DeleteImage { .. } => "DeleteImage",
            Op::ModifyImage { .. } => "ModifyImage",
            Op::CreateAttachment { .. } => "CreateAttachment",
            Op::DeleteAttachment { .. } => "DeleteAttachment",
            Op::ModifyAttachment { .. } => "ModifyAttachment",
            Op::CreatePlacedImage { .. } => "CreatePlacedImage",
            Op::DeletePlacedImage { .. } => "DeletePlacedImage",
            Op::ModifyPlacedImage { .. } => "ModifyPlacedImage",
            Op::CreateCable { .. } => "CreateCable",
            Op::DeleteCable { .. } => "DeleteCable",
            Op::ModifyCable { .. } => "ModifyCable",
            Op::SetProperty { .. } => "SetProperty",
            Op::EmbedDefinition { .. } => "EmbedDefinition",
            Op::RemoveDefinition { .. } => "RemoveDefinition",
            Op::SetProjectSettings { .. } => "SetProjectSettings",
            Op::NameVersion { .. } => "NameVersion",
            Op::UnnameVersion { .. } => "UnnameVersion",
            Op::AddFolder { .. } => "AddFolder",
            Op::RemoveFolder { .. } => "RemoveFolder",
            Op::ModifyFolder { .. } => "ModifyFolder",
            Op::SetStyle { .. } => "SetStyle",
            Op::SetLibrary { .. } => "SetLibrary",
            Op::SetStandard { .. } => "SetStandard",
            Op::SetFieldRule { .. } => "SetFieldRule",
            Op::SetCheckSwitch { .. } => "SetCheckSwitch",
            Op::SetIgnore { .. } => "SetIgnore",
            Op::SetBomOrder { .. } => "SetBomOrder",
            Op::SetBomGroup { .. } => "SetBomGroup",
            Op::SetBomPlace { .. } => "SetBomPlace",
            Op::CreateOutputSet { .. } => "CreateOutputSet",
            Op::DeleteOutputSet { .. } => "DeleteOutputSet",
            Op::ModifyOutputSet { .. } => "ModifyOutputSet",
            Op::SetOutputPage { .. } => "SetOutputPage",
            Op::CreateReport { .. } => "CreateReport",
            Op::DeleteReport { .. } => "DeleteReport",
            Op::ModifyReport { .. } => "ModifyReport",
            Op::AddDesignation(_) => "AddDesignation",
            Op::RemoveDesignation(_) => "RemoveDesignation",
            Op::ModifyDesignation { .. } => "ModifyDesignation",
            Op::ModifyProject { .. } => "ModifyProject",
            Op::AddDeviceLink { .. } => "AddDeviceLink",
            Op::RemoveDeviceLink { .. } => "RemoveDeviceLink",
        }
    }
}

/// What a named point is called in a message.
fn kind_word(name: &crate::PointName) -> &'static str {
    match name.kind() {
        crate::PointKind::Version => "version",
        crate::PointKind::Revision => "revision",
    }
}
