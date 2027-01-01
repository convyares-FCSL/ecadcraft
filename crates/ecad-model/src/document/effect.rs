//! What a transaction changed, classified once: [`Effects::of`].
//!
//! Every derived view (checks, reports, references, the change log's feeds) states its update map
//! against [`Effect`], never against [`Op`]. This module holds the **only** `match` on `Op` those
//! views rely on, with no wildcard arm: a new op does not compile until it is classified here.
//!
//! An effect is computed from the ops alone, but for an edited terminal type, which needs the strips that use it ([`Effects::with_types`]). Every op carries what it changes (whole objects for
//! add and remove, `before` and `after` for modify), so the classifier needs no document and never
//! fails. A view looks things up in the document itself.
//!
//! This module excludes what an effect means to a view (each view's `note` decides that) and the
//! document lookups.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeMap;

use crate::document::op::{ObjectRef, Op};
use crate::document::project::{DesignationEntry, Project};
use crate::naming::id::{CableId, ConnectionPointId, DefinitionId, DeviceId, FolderId, ItemId, LayerId, PageId, RepresentationId, RouteId, WireId};
use crate::naming::keys::{Area, area_of};
use crate::objects::fields::RuleLevel;
use crate::objects::library::{LayerCopy, Library};
use crate::objects::route::Route;
use crate::objects::styles::terminal::TERMINAL_TYPE_KEY;
use crate::objects::styles::{StyleCatalogue, StyleLayer, StyleRecord, StyleRef};
use crate::{Cable, ConnectionPoint, Definition, Device, Document, Folder, Item, Layer, Page, ProjectSettings, Representation, Wire};

/// A property key with its area, classified once ([`area_of`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key<'a> {
    pub raw: &'a str,
    pub area: Area,
}

/// One thing a transaction changed. `before: None` = created, `after: None` = removed.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect<'a> {
    /// A page added, removed, changed in place (`ModifyPage`, which states no index), or removed
    /// and added in one transaction (a move: the indexes differ).
    Page {
        id: PageId,
        before: Option<&'a Page>,
        after: Option<&'a Page>,
        index_before: Option<usize>,
        index_after: Option<usize>,
    },
    Layer {
        id: LayerId,
        before: Option<&'a Layer>,
        after: Option<&'a Layer>,
    },
    Item {
        id: ItemId,
        before: Option<&'a Item>,
        after: Option<&'a Item>,
    },
    Device {
        id: DeviceId,
        before: Option<&'a Device>,
        after: Option<&'a Device>,
    },
    /// A component's definition switched (`None`: no definition).
    DeviceDefinition {
        id: DeviceId,
        before: Option<DefinitionId>,
        after: Option<DefinitionId>,
    },
    /// A connection point added, removed, or both (a relabel).
    ConnectionPoint {
        id: ConnectionPointId,
        before: Option<&'a ConnectionPoint>,
        after: Option<&'a ConnectionPoint>,
    },
    Rep {
        id: RepresentationId,
        before: Option<&'a Representation>,
        after: Option<&'a Representation>,
    },
    Wire {
        id: WireId,
        before: Option<&'a Wire>,
        after: Option<&'a Wire>,
    },
    /// A route drawn, removed or changed.
    Route {
        id: RouteId,
        before: Option<&'a Route>,
        after: Option<&'a Route>,
    },
    Cable {
        id: CableId,
        before: Option<&'a Cable>,
        after: Option<&'a Cable>,
    },
    Prop {
        object: ObjectRef,
        key: Key<'a>,
        before: Option<&'a str>,
        after: Option<&'a str>,
    },
    Definition {
        id: DefinitionId,
        before: Option<&'a Definition>,
        after: Option<&'a Definition>,
    },
    Settings {
        before: &'a ProjectSettings,
        after: &'a ProjectSettings,
    },
    /// A version named (`named`) or unnamed at log position `at`.
    Version {
        name: &'a crate::PointName,
        at: u64,
        named: bool,
    },
    /// A folder added, removed, changed in place, or removed and added again. `index_before` and
    /// `index_after` are the places in the folder order the ops state: an add states the new
    /// place, a remove the old one, and a change in place (`ModifyFolder`) states none.
    Folder {
        id: FolderId,
        before: Option<&'a Folder>,
        after: Option<&'a Folder>,
        index_before: Option<usize>,
        index_after: Option<usize>,
    },
    /// A style record set.
    Style {
        layer: StyleLayer,
        catalogue: StyleCatalogue,
        id: &'a StyleRef,
        before: Option<&'a StyleRecord>,
        after: Option<&'a StyleRecord>,
    },
    /// The layers of the project's standard, or what one of them says, changed as a whole (`SetLibrary`, `SetStandard`): any value may be
    /// another one.
    Standard {
        /// Whether anything in them is another than before.
        changed: bool,
    },
    /// One level's rule for a field set, changed or removed (`SetFieldRule`).
    FieldRule {
        at: crate::objects::fields::RuleLevel,
        field: crate::objects::fields::FieldId,
    },
    /// Which checks are on, or which findings are ignored, changed (`SetCheckSwitch`, `SetIgnore`).
    CheckChoice,
    /// What a person decides about the BOM's rows changed: an Order qty (`SetBomOrder`), a group of the parts list or a part's
    /// place in it (`SetBomGroup`, `SetBomPlace`).
    BomOrder,
    /// An output set made, removed or changed (`CreateOutputSet`, `DeleteOutputSet`, `ModifyOutputSet`, `SetOutputPage`).
    /// Nothing drawn or listed reads one.
    OutputSet,
    /// A report made, removed or changed (`CreateReport`, `DeleteReport`, `ModifyReport`): the pages that show it read
    /// differently, and nothing in them does.
    Report,
    /// A location or function added, taken out or changed. What stands under it reads differently with it
    /// ([`DesignationEntry::reads_as`]).
    Designation {
        before: Option<&'a DesignationEntry>,
        after: Option<&'a DesignationEntry>,
    },
    /// The project's own data changed, but not its locations and functions (`ModifyProject`).
    Project {
        before: &'a Project,
        after: &'a Project,
    },
    /// A drawing aid made, removed or changed.
    Aid {
        id: crate::naming::id::AidId,
        before: Option<&'a crate::objects::aid::Aid>,
        after: Option<&'a crate::objects::aid::Aid>,
    },
    /// A loose part made, removed or changed.
    LoosePart {
        id: crate::naming::id::LoosePartId,
        before: Option<&'a crate::objects::loose_part::LoosePart>,
        after: Option<&'a crate::objects::loose_part::LoosePart>,
    },
    /// An enclosure made, removed or changed.
    Enclosure {
        id: crate::naming::id::EnclosureId,
        before: Option<&'a crate::objects::panel::Enclosure>,
        after: Option<&'a crate::objects::panel::Enclosure>,
    },
    /// A panel item made, removed or changed.
    PanelItem {
        id: crate::naming::id::PanelItemId,
        before: Option<&'a crate::objects::panel::PanelItem>,
        after: Option<&'a crate::objects::panel::PanelItem>,
    },
    Underlay {
        id: crate::naming::id::UnderlayId,
        before: Option<&'a crate::objects::underlay::Underlay>,
        after: Option<&'a crate::objects::underlay::Underlay>,
    },
    /// An image kept in the project.
    Image {
        id: crate::naming::id::ImageId,
        before: Option<&'a crate::objects::image::Image>,
        after: Option<&'a crate::objects::image::Image>,
    },
    /// An attachment kept in the project.
    Attachment {
        id: crate::naming::id::AttachmentId,
        before: Option<&'a crate::objects::attachment::Attachment>,
        after: Option<&'a crate::objects::attachment::Attachment>,
    },
    /// An image placed on a page.
    PlacedImage {
        id: crate::naming::id::PlacedImageId,
        before: Option<&'a crate::objects::image::PlacedImage>,
        after: Option<&'a crate::objects::image::PlacedImage>,
    },
    /// A device link made or removed.
    DeviceLink {
        id: crate::naming::id::LinkId,
        before: Option<&'a crate::objects::user::DeviceLink>,
        after: Option<&'a crate::objects::user::DeviceLink>,
    },
}

/// The kind of an [`Effect`], without its data: for tests, the update-map matrix and cheap "any
/// effect of kind X?" questions ([`EffectKindSet`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EffectKind {
    Page,
    Layer,
    Item,
    Device,
    DeviceDefinition,
    ConnectionPoint,
    Rep,
    Wire,
    Route,
    Cable,
    Prop,
    Definition,
    Settings,
    Version,
    Folder,
    Style,
    Standard,
    FieldRule,
    CheckChoice,
    BomOrder,
    OutputSet,
    Report,
    Designation,
    Project,
    DeviceLink,
    Aid,
    LoosePart,
    Enclosure,
    PanelItem,
    Underlay,
    Image,
    Attachment,
    PlacedImage,
}

impl EffectKind {
    /// Every kind, in declaration order.
    pub const ALL: [EffectKind; 33] = [
        EffectKind::Page,
        EffectKind::Layer,
        EffectKind::Item,
        EffectKind::Device,
        EffectKind::DeviceDefinition,
        EffectKind::ConnectionPoint,
        EffectKind::Rep,
        EffectKind::Wire,
        EffectKind::Route,
        EffectKind::Cable,
        EffectKind::Prop,
        EffectKind::Definition,
        EffectKind::Settings,
        EffectKind::Version,
        EffectKind::Folder,
        EffectKind::Style,
        EffectKind::Standard,
        EffectKind::Project,
        EffectKind::DeviceLink,
        EffectKind::Aid,
        EffectKind::LoosePart,
        EffectKind::Enclosure,
        EffectKind::PanelItem,
        EffectKind::Underlay,
        EffectKind::Image,
        EffectKind::Attachment,
        EffectKind::PlacedImage,
        EffectKind::FieldRule,
        EffectKind::CheckChoice,
        EffectKind::BomOrder,
        EffectKind::OutputSet,
        EffectKind::Report,
        EffectKind::Designation,
    ];

    fn bit(self) -> u64 {
        1 << (self as u32)
    }
}

/// A set of [`EffectKind`]s.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EffectKindSet(u64);

impl EffectKindSet {
    /// Whether `kind` is in the set.
    pub fn contains(self, kind: EffectKind) -> bool {
        self.0 & kind.bit() != 0
    }

    /// Add `kind`.
    pub fn insert(&mut self, kind: EffectKind) {
        self.0 |= kind.bit();
    }

    /// Whether the set is empty.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// A set of property [`Area`]s, buildable in a `const` (a view's `AREAS`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AreaSet(u64);

impl AreaSet {
    /// No area.
    pub const NONE: AreaSet = AreaSet(0);
    /// Every area, [`Area::Free`] included.
    pub const ALL: AreaSet = AreaSet(u64::MAX);

    /// The set of `areas`.
    pub const fn of(areas: &[Area]) -> AreaSet {
        let mut bits = 0u64;
        let mut i = 0;
        while i < areas.len() {
            bits |= 1 << (areas[i] as u64);
            i += 1;
        }
        AreaSet(bits)
    }

    /// Whether `area` is in the set.
    pub const fn contains(self, area: Area) -> bool {
        self.0 & (1 << (area as u64)) != 0
    }
}

impl Effect<'_> {
    /// This effect's kind.
    pub fn kind(&self) -> EffectKind {
        match self {
            Effect::Page { .. } => EffectKind::Page,
            Effect::Layer { .. } => EffectKind::Layer,
            Effect::Item { .. } => EffectKind::Item,
            Effect::Device { .. } => EffectKind::Device,
            Effect::DeviceDefinition { .. } => EffectKind::DeviceDefinition,
            Effect::ConnectionPoint { .. } => EffectKind::ConnectionPoint,
            Effect::Rep { .. } => EffectKind::Rep,
            Effect::Wire { .. } => EffectKind::Wire,
            Effect::Route { .. } => EffectKind::Route,
            Effect::Cable { .. } => EffectKind::Cable,
            Effect::Prop { .. } => EffectKind::Prop,
            Effect::Definition { .. } => EffectKind::Definition,
            Effect::Settings { .. } => EffectKind::Settings,
            Effect::Version { .. } => EffectKind::Version,
            Effect::Folder { .. } => EffectKind::Folder,
            Effect::Style { .. } => EffectKind::Style,
            Effect::Standard { .. } => EffectKind::Standard,
            Effect::FieldRule { .. } => EffectKind::FieldRule,
            Effect::CheckChoice => EffectKind::CheckChoice,
            Effect::BomOrder => EffectKind::BomOrder,
            Effect::OutputSet => EffectKind::OutputSet,
            Effect::Report => EffectKind::Report,
            Effect::Designation { .. } => EffectKind::Designation,
            Effect::Project { .. } => EffectKind::Project,
            Effect::DeviceLink { .. } => EffectKind::DeviceLink,
            Effect::Aid { .. } => EffectKind::Aid,
            Effect::LoosePart { .. } => EffectKind::LoosePart,
            Effect::Enclosure { .. } => EffectKind::Enclosure,
            Effect::PanelItem { .. } => EffectKind::PanelItem,
            Effect::Underlay { .. } => EffectKind::Underlay,
            Effect::Image { .. } => EffectKind::Image,
            Effect::Attachment { .. } => EffectKind::Attachment,
            Effect::PlacedImage { .. } => EffectKind::PlacedImage,
        }
    }
}

/// The effects of a transaction's ops, in op order, with pairs folded.
///
/// # Semantics
/// One effect per op, but for the record of a terminal type, which is read by the strips that use it alone ([`Effects::with_types`]), a library
/// ([`Op::SetLibrary`]), which has those of each thing its copy says anew beside its own, and a remove followed by an add of the same page, connection point
/// or folder in one transaction folds into one effect with both sides, standing where the remove
/// stood. A pair separated by another op naming that object (another effect on it, or for a page
/// a property of the page) is not folded.
///
/// # Example
/// ```
/// use ecad_model::document::effect::{EffectKind, Effects};
/// use ecad_model::{Op, ProjectSettings};
/// let s = ProjectSettings::default();
/// let ops = [Op::SetProjectSettings { before: s.clone(), after: s }];
/// let e = Effects::of(&ops);
/// assert!(e.kinds().contains(EffectKind::Settings));
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Effects<'a> {
    list: Vec<Effect<'a>>,
}

/// The object a fold waits for an add of: which kind, and the id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Page(PageId),
    ConnectionPoint(ConnectionPointId),
    Folder(FolderId),
}

/// What a layer of the standard says that it did not, or no longer: as the ops that write one thing of a layer say it.
fn said_by_a_layer<'a>(before: Option<&'a LayerCopy>, after: Option<&'a LayerCopy>, list: &mut Vec<Effect<'a>>) {
    if before == after {
        return;
    }
    for (key, b, a) in differences([before, after].map(|c| c.map(|c| &c.values))) {
        list.push(Effect::Prop {
            object: ObjectRef::Standard,
            key: Key { raw: key, area: area_of(key) },
            before: b.map(String::as_str),
            after: a.map(String::as_str),
        });
    }
    for (catalogue, b, a) in differences([before, after].map(|c| c.map(|c| &c.styles))) {
        let styles = differences([b, a]);
        list.extend(styles.map(|(id, before, after)| Effect::Style { layer: StyleLayer::Standard, catalogue: *catalogue, id, before, after }));
    }
    for (field, _, _) in differences([before, after].map(|c| c.map(|c| &c.fields))) {
        list.push(Effect::FieldRule { at: RuleLevel::Standard, field: *field });
    }
    if before.map(|c| &c.checks) != after.map(|c| &c.checks) {
        list.push(Effect::CheckChoice);
    }
}

/// What differs between two maps: the key, and what each has.
fn differences<K: Ord, V: PartialEq>(of: [Option<&BTreeMap<K, V>>; 2]) -> impl Iterator<Item = (&K, Option<&V>, Option<&V>)> {
    let [before, after] = of;
    let gone = before.into_iter().flatten().map(move |(k, b)| (k, Some(b), after.and_then(|a| a.get(k))));
    let made = after.into_iter().flatten().filter(move |(k, _)| before.is_none_or(|b| !b.contains_key(k))).map(|(k, a)| (k, None, Some(a)));
    gone.filter(|(_, b, a)| b != a).chain(made)
}

/// The strip's own value that a change of its terminal types stands for.
const TYPE_EDITED: &str = "terminal_block.level.separator";

impl<'a> Effects<'a> {
    /// Classify `ops`.
    pub fn of(ops: &'a [Op]) -> Self {
        let mut list: Vec<Effect<'a>> = Vec::with_capacity(ops.len());
        // Removes waiting for an add of the same object: (object, index in `list`).
        let mut open: Vec<(Open, usize)> = Vec::new();
        let is_read = |op: &&Op| !matches!(op, Op::SetStyle { catalogue: StyleCatalogue::TerminalType, .. });
        for op in ops.iter().filter(is_read) {
            let e = classify(op);
            // An add that completes a waiting remove fills its `after` side.
            if let Some(k) = fold_key(&e, false)
                && let Some(at) = open.iter().position(|(o, _)| *o == k)
            {
                let (_, i) = open.swap_remove(at);
                if let Some(slot) = list.get_mut(i) {
                    fill_after(slot, e);
                }
                continue;
            }
            // Any other effect naming a waiting object ends the wait.
            open.retain(|(o, _)| !names(&e, *o));
            if let Some(k) = fold_key(&e, true) {
                open.push((k, list.len()));
            }
            list.push(e);
            if let Op::SetLibrary { before, after, .. } = op {
                let copy = |l: &'a Option<Box<Library>>| l.as_ref().and_then(|l| l.copy.as_ref());
                said_by_a_layer(copy(before), copy(after), &mut list);
            }
        }
        Effects { list }
    }

    /// [`Effects::of`], and for a terminal type that changes an effect on each strip of `doc` that uses it: as if the strip's own names of
    /// its levels changed, so what follows a strip follows its types. A type that comes or goes does so with the strip that names it.
    pub fn with_types(doc: &'a Document, ops: &'a [Op]) -> Self {
        let mut of = Effects::of(ops);
        for op in ops {
            if let Op::SetStyle { catalogue: StyleCatalogue::TerminalType, id, before: Some(_), after: Some(_), .. } = op {
                let key = Key { raw: TYPE_EDITED, area: area_of(TYPE_EDITED) };
                let on = |object| Effect::Prop { object, key, before: None, after: Some("") };
                let users: Vec<ObjectRef> = doc.style_users(TERMINAL_TYPE_KEY, &id.text()).collect();
                of.list.extend(users.into_iter().map(on));
            }
        }
        of
    }

    /// The effects, in op order.
    pub fn iter(&self) -> std::slice::Iter<'_, Effect<'a>> {
        self.list.iter()
    }

    /// How many effects there are.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The kinds present.
    pub fn kinds(&self) -> EffectKindSet {
        let mut s = EffectKindSet::default();
        for e in &self.list {
            s.insert(e.kind());
        }
        s
    }
}

impl<'e, 'a> IntoIterator for &'e Effects<'a> {
    type Item = &'e Effect<'a>;
    type IntoIter = std::slice::Iter<'e, Effect<'a>>;
    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}

/// The one classification of an op.
fn classify(op: &Op) -> Effect<'_> {
    match op {
        Op::AddPage { id, page, index } => Effect::Page { id: *id, before: None, after: Some(page), index_before: None, index_after: Some(*index) },
        Op::RemovePage { id, page, index } => {
            Effect::Page { id: *id, before: Some(page), after: None, index_before: Some(*index), index_after: None }
        }
        Op::ModifyPage { id, before, after } => {
            Effect::Page { id: *id, before: Some(before), after: Some(after), index_before: None, index_after: None }
        }
        Op::AddLayer { id, layer } => Effect::Layer { id: *id, before: None, after: Some(layer) },
        Op::RemoveLayer { id, layer } => Effect::Layer { id: *id, before: Some(layer), after: None },
        Op::AddItem { id, item } => Effect::Item { id: *id, before: None, after: Some(item) },
        Op::ModifyItem { id, before, after } => Effect::Item { id: *id, before: Some(before), after: Some(after) },
        Op::RemoveItem { id, item } => Effect::Item { id: *id, before: Some(item), after: None },
        Op::CreateDevice { id, device } => Effect::Device { id: *id, before: None, after: Some(device) },
        Op::DeleteDevice { id, device } => Effect::Device { id: *id, before: Some(device), after: None },
        Op::ModifyDevice { id, before, after } => Effect::Device { id: *id, before: Some(before), after: Some(after) },
        Op::SetDeviceDefinition { id, before, after } => Effect::DeviceDefinition { id: *id, before: *before, after: *after },
        Op::AddConnectionPoint { id, connection_point } => Effect::ConnectionPoint { id: *id, before: None, after: Some(connection_point) },
        Op::RemoveConnectionPoint { id, connection_point } => Effect::ConnectionPoint { id: *id, before: Some(connection_point), after: None },
        Op::ModifyConnectionPoint { id, before, after } => Effect::ConnectionPoint { id: *id, before: Some(before), after: Some(after) },
        Op::LinkRepresentation { id, rep } => Effect::Rep { id: *id, before: None, after: Some(rep) },
        Op::ModifyRepresentation { id, before, after } => Effect::Rep { id: *id, before: Some(before), after: Some(after) },
        Op::UnlinkRepresentation { id, rep } => Effect::Rep { id: *id, before: Some(rep), after: None },
        Op::CreateWire { id, wire } => Effect::Wire { id: *id, before: None, after: Some(wire) },
        Op::DeleteWire { id, wire } => Effect::Wire { id: *id, before: Some(wire), after: None },
        Op::ModifyWire { id, before, after } => Effect::Wire { id: *id, before: Some(before), after: Some(after) },
        Op::AddRoute { id, route } => Effect::Route { id: *id, before: None, after: Some(route) },
        Op::RemoveRoute { id, route } => Effect::Route { id: *id, before: Some(route), after: None },
        Op::ModifyRoute { id, before, after } => Effect::Route { id: *id, before: Some(before), after: Some(after) },
        Op::CreateCable { id, cable } => Effect::Cable { id: *id, before: None, after: Some(cable) },
        Op::DeleteCable { id, cable } => Effect::Cable { id: *id, before: Some(cable), after: None },
        Op::ModifyCable { id, before, after } => Effect::Cable { id: *id, before: Some(before), after: Some(after) },
        Op::SetProperty { object, key, before, after } => {
            Effect::Prop { object: *object, key: Key { raw: key, area: area_of(key) }, before: before.as_deref(), after: after.as_deref() }
        }
        Op::EmbedDefinition { id, definition } => Effect::Definition { id: *id, before: None, after: Some(definition) },
        Op::RemoveDefinition { id, definition } => Effect::Definition { id: *id, before: Some(definition), after: None },
        Op::SetProjectSettings { before, after } => Effect::Settings { before, after },
        Op::NameVersion { name, at, .. } => Effect::Version { name, at: *at, named: true },
        Op::UnnameVersion { name, at, .. } => Effect::Version { name, at: *at, named: false },
        Op::AddFolder { id, folder, index } => {
            Effect::Folder { id: *id, before: None, after: Some(folder), index_before: None, index_after: Some(*index) }
        }
        Op::RemoveFolder { id, folder, index } => {
            Effect::Folder { id: *id, before: Some(folder), after: None, index_before: Some(*index), index_after: None }
        }
        Op::ModifyFolder { id, before, after } => {
            Effect::Folder { id: *id, before: Some(before), after: Some(after), index_before: None, index_after: None }
        }
        Op::SetStyle { layer, catalogue, id, before, after } => {
            Effect::Style { layer: *layer, catalogue: *catalogue, id, before: before.as_ref(), after: after.as_ref() }
        }
        Op::SetLibrary { before, after, .. } => Effect::Standard { changed: before != after },
        Op::SetStandard { before, after } => Effect::Standard { changed: before != after },
        Op::SetFieldRule { at, field, .. } => Effect::FieldRule { at: *at, field: *field },
        Op::SetCheckSwitch { .. } | Op::SetIgnore { .. } => Effect::CheckChoice,
        Op::SetBomOrder { .. } | Op::SetBomGroup { .. } | Op::SetBomPlace { .. } => Effect::BomOrder,
        Op::CreateOutputSet { .. } | Op::DeleteOutputSet { .. } | Op::ModifyOutputSet { .. } | Op::SetOutputPage { .. } => Effect::OutputSet,
        Op::CreateReport { .. } | Op::DeleteReport { .. } | Op::ModifyReport { .. } => Effect::Report,
        Op::AddDesignation(e) => Effect::Designation { before: None, after: Some(e) },
        Op::RemoveDesignation(e) => Effect::Designation { before: Some(e), after: None },
        Op::ModifyDesignation { before, after } => Effect::Designation { before: Some(before), after: Some(after) },
        Op::ModifyProject { before, after } => Effect::Project { before, after },
        Op::AddDeviceLink { id, link } => Effect::DeviceLink { id: *id, before: None, after: Some(link) },
        Op::RemoveDeviceLink { id, link } => Effect::DeviceLink { id: *id, before: Some(link), after: None },
        Op::CreateAid { id, aid } => Effect::Aid { id: *id, before: None, after: Some(aid) },
        Op::DeleteAid { id, aid } => Effect::Aid { id: *id, before: Some(aid), after: None },
        Op::ModifyAid { id, before, after } => Effect::Aid { id: *id, before: Some(before), after: Some(after) },
        Op::CreateLoosePart { id, part } => Effect::LoosePart { id: *id, before: None, after: Some(part) },
        Op::DeleteLoosePart { id, part } => Effect::LoosePart { id: *id, before: Some(part), after: None },
        Op::ModifyLoosePart { id, before, after } => Effect::LoosePart { id: *id, before: Some(before), after: Some(after) },
        Op::CreateEnclosure { id, enclosure } => Effect::Enclosure { id: *id, before: None, after: Some(enclosure) },
        Op::DeleteEnclosure { id, enclosure } => Effect::Enclosure { id: *id, before: Some(enclosure), after: None },
        Op::ModifyEnclosure { id, before, after } => Effect::Enclosure { id: *id, before: Some(before), after: Some(after) },
        Op::CreatePanelItem { id, item } => Effect::PanelItem { id: *id, before: None, after: Some(item) },
        Op::DeletePanelItem { id, item } => Effect::PanelItem { id: *id, before: Some(item), after: None },
        Op::ModifyPanelItem { id, before, after } => Effect::PanelItem { id: *id, before: Some(before), after: Some(after) },
        Op::CreateUnderlay { id, underlay } => Effect::Underlay { id: *id, before: None, after: Some(underlay) },
        Op::DeleteUnderlay { id, underlay } => Effect::Underlay { id: *id, before: Some(underlay), after: None },
        Op::ModifyUnderlay { id, before, after } => Effect::Underlay { id: *id, before: Some(before), after: Some(after) },
        Op::CreateImage { id, image } => Effect::Image { id: *id, before: None, after: Some(image) },
        Op::DeleteImage { id, image } => Effect::Image { id: *id, before: Some(image), after: None },
        Op::ModifyImage { id, before, after } => Effect::Image { id: *id, before: Some(before), after: Some(after) },
        Op::CreateAttachment { id, attachment } => Effect::Attachment { id: *id, before: None, after: Some(attachment) },
        Op::DeleteAttachment { id, attachment } => Effect::Attachment { id: *id, before: Some(attachment), after: None },
        Op::ModifyAttachment { id, before, after } => Effect::Attachment { id: *id, before: Some(before), after: Some(after) },
        Op::CreatePlacedImage { id, placed } => Effect::PlacedImage { id: *id, before: None, after: Some(placed) },
        Op::DeletePlacedImage { id, placed } => Effect::PlacedImage { id: *id, before: Some(placed), after: None },
        Op::ModifyPlacedImage { id, before, after } => Effect::PlacedImage { id: *id, before: Some(before), after: Some(after) },
    }
}

/// The object a removing (`remove`) or adding (`!remove`) effect may fold on, if it is one.
fn fold_key(e: &Effect<'_>, remove: bool) -> Option<Open> {
    match e {
        Effect::Page { id, before: Some(_), after: None, .. } if remove => Some(Open::Page(*id)),
        Effect::Page { id, before: None, after: Some(_), .. } if !remove => Some(Open::Page(*id)),
        Effect::ConnectionPoint { id, before: Some(_), after: None } if remove => Some(Open::ConnectionPoint(*id)),
        Effect::ConnectionPoint { id, before: None, after: Some(_) } if !remove => Some(Open::ConnectionPoint(*id)),
        Effect::Folder { id, before: Some(_), after: None, .. } if remove => Some(Open::Folder(*id)),
        Effect::Folder { id, before: None, after: Some(_), .. } if !remove => Some(Open::Folder(*id)),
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
        | Effect::DeviceLink { .. }
        | Effect::Aid { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. } => None,
    }
}

/// Whether `e` names the waiting object `o` (so a later add must not fold over it).
fn names(e: &Effect<'_>, o: Open) -> bool {
    match (e, o) {
        (Effect::Page { id, .. }, Open::Page(p)) => *id == p,
        (Effect::Prop { object: ObjectRef::Page(id), .. }, Open::Page(p)) => *id == p,
        (Effect::ConnectionPoint { id, .. }, Open::ConnectionPoint(t)) => *id == t,
        (Effect::Folder { id, .. }, Open::Folder(f)) => *id == f,
        _ => false,
    }
}

/// Fill the `after` side of a waiting remove with the add `add`.
fn fill_after<'a>(slot: &mut Effect<'a>, add: Effect<'a>) {
    match (slot, add) {
        (Effect::Page { after, index_after, .. }, Effect::Page { after: a, index_after: i, .. }) => {
            *after = a;
            *index_after = i;
        }
        (Effect::ConnectionPoint { after, .. }, Effect::ConnectionPoint { after: a, .. }) => *after = a,
        (Effect::Folder { after, index_after, .. }, Effect::Folder { after: a, index_after: i, .. }) => {
            *after = a;
            *index_after = i;
        }
        _ => {}
    }
}
