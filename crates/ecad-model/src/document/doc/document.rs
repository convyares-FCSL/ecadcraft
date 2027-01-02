//! The document: every map of objects, its indexes and its checks.

use std::collections::{BTreeMap, BTreeSet};

use crate::document::index::{Index, referrers};

use serde::{Deserialize, Serialize};

use crate::error::{ModelError, Result};
use crate::naming::id::{CableId, ConnectionPointId, DefinitionId, DeviceId, FolderId, ItemId, LayerId, PageId, RepresentationId, RouteId, WireId};

use super::{Properties, cable::*, definition::*, device::*, drawing::*, settings::*};
use crate::objects::devices::DeviceType;
use crate::objects::role::PartRole;
use crate::objects::wire::{End, Wire};

/// The authoritative document: everything stored, nothing derived.
///
/// # Semantics
/// Maps are ordered by ID so iteration, serialisation and comparison are deterministic.
/// [`Document::check`] verifies every invariant and [`Document::check_touched`] those a change
/// could have affected; [`crate::Ledger`] runs the scoped check after each transaction so
/// an invalid state is never committed (see [`crate::document::invariant`]).
///
/// The document also keeps reverse indexes (the private `index` module) for queries such as
/// [`Document::cables_of`]. They are derived: not serialised, not compared by `==`, and kept up
/// to date by [`crate::Op::apply`]. The maps are read through accessors (`doc.devices()`); the file reader builds a
/// document with [`Document::from_parts`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(from = "DocumentData")]
pub struct Document {
    pub(crate) pages: BTreeMap<PageId, Page>,
    pub(crate) page_order: Vec<PageId>,
    pub(crate) layers: BTreeMap<LayerId, Layer>,
    pub(crate) items: BTreeMap<ItemId, Item>,
    pub(crate) devices: BTreeMap<DeviceId, Device>,
    pub(crate) connection_points: BTreeMap<ConnectionPointId, ConnectionPoint>,
    pub(crate) representations: BTreeMap<RepresentationId, Representation>,
    pub(crate) wires: BTreeMap<WireId, Wire>,
    pub(crate) cables: BTreeMap<CableId, Cable>,
    /// The lines drawn on pages.
    pub(crate) routes: BTreeMap<RouteId, crate::objects::route::Route>,
    /// The drawing aids: continuations and location boxes.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) aids: BTreeMap<crate::naming::id::AidId, crate::objects::aid::Aid>,
    /// The loose parts: panel-only material on the BOM.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) loose_parts: BTreeMap<crate::naming::id::LoosePartId, crate::objects::loose_part::LoosePart>,
    /// The enclosures: one per location entry at most.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) enclosures: BTreeMap<crate::naming::id::EnclosureId, crate::objects::panel::Enclosure>,
    /// The panel items: rails, trunking, cut-outs and dimensions on enclosures' faces.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) panel_items: BTreeMap<crate::naming::id::PanelItemId, crate::objects::panel::PanelItem>,
    /// The underlays: DXFs shown as a page's background, at most one per page.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) underlays: BTreeMap<crate::naming::id::UnderlayId, crate::objects::underlay::Underlay>,
    /// The images kept in the project; their bytes are assets.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) images: BTreeMap<crate::naming::id::ImageId, crate::objects::image::Image>,
    /// The attachments kept in the project; their bytes are assets.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) attachments: BTreeMap<crate::naming::id::AttachmentId, crate::objects::attachment::Attachment>,
    /// The images placed on pages.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) placed_images: BTreeMap<crate::naming::id::PlacedImageId, crate::objects::image::PlacedImage>,
    /// The typed links between devices.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) device_links: BTreeMap<crate::naming::id::LinkId, crate::objects::user::DeviceLink>,
    /// The ignored findings of Checks.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "crate::objects::checks::as_list")]
    pub(crate) ignored: crate::objects::checks::Ignored,
    /// The Order qty typed on rows of the BOM.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "crate::objects::bom::as_list")]
    pub(crate) bom_orders: crate::objects::bom::BomOrders,
    /// The groups a person named in the parts list.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) bom_groups: crate::objects::item_order::BomGroups,
    /// The places a person gave parts in the parts list.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "crate::objects::item_order::as_list")]
    pub(crate) bom_places: crate::objects::item_order::BomPlaces,
    /// The output sets.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) output_sets: crate::objects::output_set::OutputSets,
    /// The reports a person made or changed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) reports: crate::objects::report::Reports,
    pub(crate) definitions: BTreeMap<DefinitionId, Definition>,
    pub(crate) settings: ProjectSettings,
    /// Named versions (bookmarks): name → the `seq` it names. History, never pruned.
    #[serde(with = "crate::document::rev::as_points")]
    pub(crate) versions: BTreeMap<crate::PointName, u64>,
    /// The project's own display bag: title, drawing number, customer,
    /// status, default function and location, revisions (`rev.<n>.<field>`) and free ones.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) display: Properties,
    /// The project's own data: the location and function lists.
    #[serde(skip_serializing_if = "crate::document::project::Project::is_empty")]
    pub(crate) project: crate::document::project::Project,
    /// Folders of pages.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) folders: BTreeMap<FolderId, Folder>,
    /// Every folder once; siblings are ordered as they appear here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) folder_order: Vec<FolderId>,
    /// The libraries the project uses, with its copies of the layers of its standard.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) libraries: crate::objects::library::Libraries,
    /// The library picked as the project's standard.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) standard: Option<crate::naming::id::LibraryId>,
    /// The project layer of style records.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) styles: crate::objects::styles::StyleCatalogues,
    /// Derived reverse indexes; never serialised.
    #[serde(skip)]
    pub(crate) index: Index,
    /// Derived nets, kept by [`crate::Op::apply`]; never serialised.
    #[serde(skip)]
    pub(crate) conn: crate::connectivity::Connectivity,
    /// The book order as last read, let go of by [`crate::Op::apply`]; never serialised.
    #[serde(skip)]
    pub(crate) book: crate::document::book::KeptBook,
    /// The libraries of this computer that it asks for symbols; never serialised.
    #[serde(skip)]
    pub(crate) here: crate::document::symbols_here::Here,
}

/// The serialised form of [`Document`]: its stored fields, without the derived index.
#[derive(Deserialize)]
pub(super) struct DocumentData {
    pages: BTreeMap<PageId, Page>,
    page_order: Vec<PageId>,
    layers: BTreeMap<LayerId, Layer>,
    items: BTreeMap<ItemId, Item>,
    devices: BTreeMap<DeviceId, Device>,
    connection_points: BTreeMap<ConnectionPointId, ConnectionPoint>,
    representations: BTreeMap<RepresentationId, Representation>,
    wires: BTreeMap<WireId, Wire>,
    cables: BTreeMap<CableId, Cable>,
    #[serde(default)]
    routes: BTreeMap<RouteId, crate::objects::route::Route>,
    #[serde(default)]
    aids: BTreeMap<crate::naming::id::AidId, crate::objects::aid::Aid>,
    #[serde(default)]
    loose_parts: BTreeMap<crate::naming::id::LoosePartId, crate::objects::loose_part::LoosePart>,
    #[serde(default)]
    enclosures: BTreeMap<crate::naming::id::EnclosureId, crate::objects::panel::Enclosure>,
    #[serde(default)]
    panel_items: BTreeMap<crate::naming::id::PanelItemId, crate::objects::panel::PanelItem>,
    #[serde(default)]
    underlays: BTreeMap<crate::naming::id::UnderlayId, crate::objects::underlay::Underlay>,
    #[serde(default)]
    images: BTreeMap<crate::naming::id::ImageId, crate::objects::image::Image>,
    #[serde(default)]
    attachments: BTreeMap<crate::naming::id::AttachmentId, crate::objects::attachment::Attachment>,
    #[serde(default)]
    placed_images: BTreeMap<crate::naming::id::PlacedImageId, crate::objects::image::PlacedImage>,
    #[serde(default)]
    device_links: BTreeMap<crate::naming::id::LinkId, crate::objects::user::DeviceLink>,
    #[serde(default, with = "crate::objects::checks::as_list")]
    ignored: crate::objects::checks::Ignored,
    #[serde(default, with = "crate::objects::bom::as_list")]
    bom_orders: crate::objects::bom::BomOrders,
    #[serde(default)]
    bom_groups: crate::objects::item_order::BomGroups,
    #[serde(default, with = "crate::objects::item_order::as_list")]
    bom_places: crate::objects::item_order::BomPlaces,
    #[serde(default)]
    output_sets: crate::objects::output_set::OutputSets,
    #[serde(default)]
    reports: crate::objects::report::Reports,
    definitions: BTreeMap<DefinitionId, Definition>,
    settings: ProjectSettings,
    #[serde(with = "crate::document::rev::as_points")]
    versions: BTreeMap<crate::PointName, u64>,
    #[serde(default)]
    display: Properties,
    #[serde(default)]
    project: crate::document::project::Project,
    #[serde(default)]
    folders: BTreeMap<FolderId, Folder>,
    #[serde(default)]
    folder_order: Vec<FolderId>,
    #[serde(default)]
    libraries: crate::objects::library::Libraries,
    #[serde(default)]
    standard: Option<crate::naming::id::LibraryId>,
    #[serde(default)]
    styles: crate::objects::styles::StyleCatalogues,
}

impl From<DocumentData> for Document {
    fn from(d: DocumentData) -> Self {
        let DocumentData {
            pages,
            page_order,
            layers,
            items,
            devices,
            connection_points,
            representations,
            wires,
            cables,
            routes,
            aids,
            loose_parts,
            enclosures,
            panel_items,
            underlays,
            images,
            attachments,
            placed_images,
            device_links,
            ignored,
            bom_orders,
            bom_groups,
            bom_places,
            output_sets,
            reports,
            definitions,
            settings,
            versions,
            display,
            project,
            folders,
            folder_order,
            libraries,
            standard,
            styles,
        } = d;
        let mut doc = Document {
            pages,
            page_order,
            layers,
            items,
            devices,
            connection_points,
            representations,
            wires,
            cables,
            routes,
            aids,
            loose_parts,
            enclosures,
            panel_items,
            underlays,
            images,
            attachments,
            placed_images,
            device_links,
            ignored,
            bom_orders,
            bom_groups,
            bom_places,
            output_sets,
            reports,
            definitions,
            settings,
            versions,
            display,
            project,
            folders,
            folder_order,
            libraries,
            standard,
            styles,
            index: Index::default(),
            conn: crate::connectivity::Connectivity::default(),
            book: Default::default(),
            here: Default::default(),
        };
        doc.rebuild_index();
        doc
    }
}

/// Documents are equal when their stored objects are equal; the derived index is not compared.
impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        let Document {
            pages,
            page_order,
            layers,
            items,
            devices,
            connection_points,
            representations,
            wires,
            cables,
            routes,
            aids,
            loose_parts,
            enclosures,
            panel_items,
            underlays,
            images,
            attachments,
            placed_images,
            device_links,
            ignored,
            bom_orders,
            bom_groups,
            bom_places,
            output_sets,
            reports,
            definitions,
            settings,
            versions,
            display,
            project,
            folders,
            folder_order,
            libraries,
            standard,
            styles,
            index: _,
            conn: _,
            book: _,
            here: _,
        } = self;
        *pages == other.pages
            && *page_order == other.page_order
            && *layers == other.layers
            && *items == other.items
            && *devices == other.devices
            && *connection_points == other.connection_points
            && *representations == other.representations
            && *wires == other.wires
            && *cables == other.cables
            && *routes == other.routes
            && *aids == other.aids
            && *loose_parts == other.loose_parts
            && *enclosures == other.enclosures
            && *panel_items == other.panel_items
            && *underlays == other.underlays
            && *images == other.images
            && *attachments == other.attachments
            && *placed_images == other.placed_images
            && *device_links == other.device_links
            && *ignored == other.ignored
            && *bom_orders == other.bom_orders
            && *bom_groups == other.bom_groups
            && *bom_places == other.bom_places
            && *output_sets == other.output_sets
            && *reports == other.reports
            && *definitions == other.definitions
            && *settings == other.settings
            && *versions == other.versions
            && *display == other.display
            && *project == other.project
            && *folders == other.folders
            && *folder_order == other.folder_order
            && *libraries == other.libraries
            && *standard == other.standard
            && *styles == other.styles
    }
}

/// The stored objects of a [`Document`], taken apart: what the file reader builds a document
/// from ([`Document::from_parts`]) and what fixtures change ([`Document::edit_parts`]).
#[derive(Debug, Clone, Default)]
pub struct DocumentParts {
    pub pages: BTreeMap<PageId, Page>,
    pub page_order: Vec<PageId>,
    pub layers: BTreeMap<LayerId, Layer>,
    pub items: BTreeMap<ItemId, Item>,
    pub devices: BTreeMap<DeviceId, Device>,
    pub connection_points: BTreeMap<ConnectionPointId, ConnectionPoint>,
    pub representations: BTreeMap<RepresentationId, Representation>,
    pub wires: BTreeMap<WireId, Wire>,
    pub cables: BTreeMap<CableId, Cable>,
    /// The lines drawn on pages.
    pub routes: BTreeMap<RouteId, crate::objects::route::Route>,
    /// The drawing aids: continuations and location boxes.
    pub aids: BTreeMap<crate::naming::id::AidId, crate::objects::aid::Aid>,
    /// The loose parts: panel-only material on the BOM.
    pub loose_parts: BTreeMap<crate::naming::id::LoosePartId, crate::objects::loose_part::LoosePart>,
    /// The enclosures: one per location entry at most.
    pub enclosures: BTreeMap<crate::naming::id::EnclosureId, crate::objects::panel::Enclosure>,
    /// The panel items on enclosures' faces.
    pub panel_items: BTreeMap<crate::naming::id::PanelItemId, crate::objects::panel::PanelItem>,
    /// The underlays: DXFs shown as a page's background, at most one per page.
    pub underlays: BTreeMap<crate::naming::id::UnderlayId, crate::objects::underlay::Underlay>,
    /// The images kept in the project.
    pub images: BTreeMap<crate::naming::id::ImageId, crate::objects::image::Image>,
    /// The attachments kept in the project.
    pub attachments: BTreeMap<crate::naming::id::AttachmentId, crate::objects::attachment::Attachment>,
    /// The images placed on pages.
    pub placed_images: BTreeMap<crate::naming::id::PlacedImageId, crate::objects::image::PlacedImage>,
    /// The typed links between devices.
    pub device_links: BTreeMap<crate::naming::id::LinkId, crate::objects::user::DeviceLink>,
    /// The ignored findings of Checks.
    pub ignored: crate::objects::checks::Ignored,
    /// The Order qty typed on rows of the BOM.
    pub bom_orders: crate::objects::bom::BomOrders,
    pub bom_groups: crate::objects::item_order::BomGroups,
    pub bom_places: crate::objects::item_order::BomPlaces,
    /// The output sets.
    pub output_sets: crate::objects::output_set::OutputSets,
    /// The reports a person made or changed.
    pub reports: crate::objects::report::Reports,
    pub definitions: BTreeMap<DefinitionId, Definition>,
    pub settings: ProjectSettings,
    /// Named versions (bookmarks): name → the `seq` it names. History, never pruned.
    pub versions: BTreeMap<crate::PointName, u64>,
    /// The project's own display bag: title, drawing number, customer,
    /// status, default function and location, revisions (`rev.<n>.<field>`) and free ones.
    pub display: Properties,
    /// The project's own data: the location and function lists.
    pub project: crate::document::project::Project,
    /// Folders of pages.
    pub folders: BTreeMap<FolderId, Folder>,
    /// Every folder once; siblings are ordered as they appear here.
    pub folder_order: Vec<FolderId>,
    /// The libraries the project uses, with its copies of the layers of its standard.
    pub libraries: crate::objects::library::Libraries,
    /// The library picked as the project's standard.
    pub standard: Option<crate::naming::id::LibraryId>,
    /// The project layer of style records.
    pub styles: crate::objects::styles::StyleCatalogues,
}

impl Document {
    /// Build a document from its stored objects and recompute its indexes.
    ///
    /// # Semantics
    /// Builds the indexes only, not [`Document::check`], so a file with a broken state can still be
    /// loaded and reported. The document it returns has current indexes, as every document outside
    /// this crate does: nothing else needs to rebuild them.
    #[must_use]
    pub fn from_parts(parts: DocumentParts) -> Document {
        let mut doc = Self::unindexed(parts);
        doc.rebuild_index();
        doc
    }

    /// [`Document::from_parts`] of a state that must be sound, with every invariant checked ([`Document::check`]) beside
    /// the building of the nets, which the check does not read.
    ///
    /// # Errors
    /// The first violation, as [`Document::check`] says it.
    pub fn from_parts_checked(parts: DocumentParts) -> crate::error::Result<Document> {
        let mut doc = Self::unindexed(parts);
        doc.index = Index::build(&doc);
        let (nets, sound) = rayon::join(|| crate::connectivity::Connectivity::build(&doc), || doc.check());
        sound?;
        doc.conn = nets;
        Ok(doc)
    }

    fn unindexed(parts: DocumentParts) -> Document {
        let DocumentParts {
            pages,
            page_order,
            layers,
            items,
            devices,
            connection_points,
            representations,
            wires,
            cables,
            routes,
            aids,
            loose_parts,
            enclosures,
            panel_items,
            underlays,
            images,
            attachments,
            placed_images,
            device_links,
            ignored,
            bom_orders,
            bom_groups,
            bom_places,
            output_sets,
            reports,
            definitions,
            settings,
            versions,
            display,
            project,
            folders,
            folder_order,
            libraries,
            standard,
            styles,
        } = parts;
        Document {
            pages,
            page_order,
            layers,
            items,
            devices,
            connection_points,
            representations,
            wires,
            cables,
            routes,
            aids,
            loose_parts,
            enclosures,
            panel_items,
            underlays,
            images,
            attachments,
            placed_images,
            device_links,
            ignored,
            bom_orders,
            bom_groups,
            bom_places,
            output_sets,
            reports,
            definitions,
            settings,
            versions,
            display,
            project,
            folders,
            folder_order,
            libraries,
            standard,
            styles,
            index: Index::default(),
            conn: crate::connectivity::Connectivity::default(),
            book: Default::default(),
            here: Default::default(),
        }
    }

    /// Take the document apart into its stored objects.
    #[must_use]
    pub fn into_parts(self) -> DocumentParts {
        let Document {
            pages,
            page_order,
            layers,
            items,
            devices,
            connection_points,
            representations,
            wires,
            cables,
            routes,
            aids,
            loose_parts,
            enclosures,
            panel_items,
            underlays,
            images,
            attachments,
            placed_images,
            device_links,
            ignored,
            bom_orders,
            bom_groups,
            bom_places,
            output_sets,
            reports,
            definitions,
            settings,
            versions,
            display,
            project,
            folders,
            folder_order,
            libraries,
            standard,
            styles,
            index: _,
            conn: _,
            book: _,
            here: _,
        } = self;
        DocumentParts {
            pages,
            page_order,
            layers,
            items,
            devices,
            connection_points,
            representations,
            wires,
            cables,
            routes,
            aids,
            loose_parts,
            enclosures,
            panel_items,
            underlays,
            images,
            attachments,
            placed_images,
            device_links,
            ignored,
            bom_orders,
            bom_groups,
            bom_places,
            output_sets,
            reports,
            definitions,
            settings,
            versions,
            display,
            project,
            folders,
            folder_order,
            libraries,
            standard,
            styles,
        }
    }

    /// Change the stored objects directly, then recompute the indexes.
    ///
    /// For test fixtures and the file reader. Production changes go through ops and the ledger,
    /// which keep the history, the checks and the indexes.
    ///
    /// Call it once per fixture: each call rebuilds every index.
    pub fn edit_parts<R>(&mut self, edit: impl FnOnce(&mut DocumentParts) -> R) -> R {
        let mut parts = std::mem::take(self).into_parts();
        let out = edit(&mut parts);
        *self = Document::from_parts(parts);
        out
    }

    /// The `pages` of the document.
    #[must_use]
    pub fn pages(&self) -> &BTreeMap<PageId, Page> {
        &self.pages
    }

    /// The `page_order` of the document.
    #[must_use]
    pub fn page_order(&self) -> &[PageId] {
        &self.page_order
    }

    /// The `layers` of the document.
    #[must_use]
    pub fn layers(&self) -> &BTreeMap<LayerId, Layer> {
        &self.layers
    }

    /// The layer everything is drawn on, `0`: made with the project, and needed to open it.
    pub fn drawing_layer(&self) -> Option<LayerId> {
        self.layers.iter().find(|(_, l)| l.name == "0").map(|(id, _)| *id)
    }

    /// The `items` of the document.
    #[must_use]
    pub fn items(&self) -> &BTreeMap<ItemId, Item> {
        &self.items
    }

    /// The `devices` of the document.
    #[must_use]
    pub fn devices(&self) -> &BTreeMap<DeviceId, Device> {
        &self.devices
    }

    /// The `connection_points` of the document.
    #[must_use]
    pub fn connection_points(&self) -> &BTreeMap<ConnectionPointId, ConnectionPoint> {
        &self.connection_points
    }

    /// The `representations` of the document.
    #[must_use]
    pub fn representations(&self) -> &BTreeMap<RepresentationId, Representation> {
        &self.representations
    }

    /// The `wires` of the document.
    #[must_use]
    pub fn wires(&self) -> &BTreeMap<WireId, Wire> {
        &self.wires
    }

    /// The `cables` of the document.
    #[must_use]
    pub fn cables(&self) -> &BTreeMap<CableId, Cable> {
        &self.cables
    }

    /// The `routes` of the document.
    #[must_use]
    pub fn routes(&self) -> &BTreeMap<RouteId, crate::objects::route::Route> {
        &self.routes
    }

    /// The `aids` of the document.
    #[must_use]
    pub fn aids(&self) -> &BTreeMap<crate::naming::id::AidId, crate::objects::aid::Aid> {
        &self.aids
    }

    /// The `loose_parts` of the document.
    #[must_use]
    pub fn loose_parts(&self) -> &BTreeMap<crate::naming::id::LoosePartId, crate::objects::loose_part::LoosePart> {
        &self.loose_parts
    }

    /// The `enclosures` of the document.
    #[must_use]
    pub fn enclosures(&self) -> &BTreeMap<crate::naming::id::EnclosureId, crate::objects::panel::Enclosure> {
        &self.enclosures
    }

    /// The `panel_items` of the document.
    #[must_use]
    pub fn panel_items(&self) -> &BTreeMap<crate::naming::id::PanelItemId, crate::objects::panel::PanelItem> {
        &self.panel_items
    }

    /// The images kept in the project; their bytes are assets.
    pub fn images(&self) -> &BTreeMap<crate::naming::id::ImageId, crate::objects::image::Image> {
        &self.images
    }

    /// The attachments kept in the project; their bytes are assets.
    pub fn attachments(&self) -> &BTreeMap<crate::naming::id::AttachmentId, crate::objects::attachment::Attachment> {
        &self.attachments
    }

    /// The setup that the tests of the simulation share, where one is kept.
    pub fn simulation_setup(&self) -> Option<(crate::naming::id::AttachmentId, &crate::objects::attachment::Attachment)> {
        let kind = crate::objects::attachment::AttachmentKind::SimulationSetup;
        self.attachments.iter().find(|(_, x)| x.kind == kind).map(|(id, x)| (*id, x))
    }

    /// The pictures its objects name in the file's `assets` table: the images' bytes and the part views of panels from 3D.
    /// One that is lost there leaves the project as it is.
    pub fn pictures(&self) -> std::collections::BTreeSet<crate::objects::underlay::AssetHash> {
        let mut out = self.part_views();
        out.extend(self.images.values().map(|i| i.hash));
        out.extend(self.attachments.values().map(|x| x.hash));
        out
    }

    /// The part views its panels from 3D name, each once.
    pub fn part_views(&self) -> std::collections::BTreeSet<crate::objects::underlay::AssetHash> {
        let devices = self.representations.values().flat_map(|r| r.form.views());
        devices.chain(self.enclosures.values().flat_map(crate::Enclosure::views)).collect()
    }

    /// The images placed on pages.
    pub fn placed_images(&self) -> &BTreeMap<crate::naming::id::PlacedImageId, crate::objects::image::PlacedImage> {
        &self.placed_images
    }

    /// The `underlays` of the document.
    pub fn underlays(&self) -> &BTreeMap<crate::naming::id::UnderlayId, crate::objects::underlay::Underlay> {
        &self.underlays
    }

    /// The underlay on page `page`, if it has one.
    pub fn underlay_on(&self, page: crate::naming::id::PageId) -> Option<(crate::naming::id::UnderlayId, &crate::objects::underlay::Underlay)> {
        self.underlays.iter().find(|(_, u)| u.page == page).map(|(id, u)| (*id, u))
    }

    /// The Order qty typed on rows of the BOM.
    pub fn bom_orders(&self) -> &crate::objects::bom::BomOrders {
        &self.bom_orders
    }

    /// The groups a person named in the parts list, by id.
    pub fn bom_groups(&self) -> &crate::objects::item_order::BomGroups {
        &self.bom_groups
    }

    /// The place of each part that a person gave one in the parts list.
    pub fn bom_places(&self) -> &crate::objects::item_order::BomPlaces {
        &self.bom_places
    }

    /// The output sets.
    pub fn output_sets(&self) -> &crate::objects::output_set::OutputSets {
        &self.output_sets
    }

    /// The reports a person made, and the ready-made ones that were changed ([`crate::objects::report::report`] reads both).
    pub fn reports(&self) -> &crate::objects::report::Reports {
        &self.reports
    }

    /// The ignored findings of Checks.
    pub fn ignored(&self) -> &crate::objects::checks::Ignored {
        &self.ignored
    }

    /// The `device_links` of the document.
    #[must_use]
    pub fn device_links(&self) -> &BTreeMap<crate::naming::id::LinkId, crate::objects::user::DeviceLink> {
        &self.device_links
    }

    /// The `definitions` of the document.
    #[must_use]
    pub fn definitions(&self) -> &BTreeMap<DefinitionId, Definition> {
        &self.definitions
    }

    /// The `settings` of the document.
    #[must_use]
    pub fn settings(&self) -> &ProjectSettings {
        &self.settings
    }

    /// The `versions` of the document.
    #[must_use]
    pub fn versions(&self) -> &BTreeMap<crate::PointName, u64> {
        &self.versions
    }

    /// The `display` of the document.
    #[must_use]
    pub fn display(&self) -> &Properties {
        &self.display
    }

    /// The `project` of the document.
    #[must_use]
    pub fn project(&self) -> &crate::document::project::Project {
        &self.project
    }

    /// The `folders` of the document.
    #[must_use]
    pub fn folders(&self) -> &BTreeMap<FolderId, Folder> {
        &self.folders
    }

    /// The `folder_order` of the document.
    #[must_use]
    pub fn folder_order(&self) -> &[FolderId] {
        &self.folder_order
    }

    /// The `styles` of the document.
    #[must_use]
    pub fn styles(&self) -> &crate::objects::styles::StyleCatalogues {
        &self.styles
    }

    /// Recompute the reverse indexes and the nets from the stored objects.
    ///
    /// # Semantics
    /// Needed only where this crate changes the stored maps directly: building a document
    /// ([`Document::from_parts`], [`Document::edit_parts`], reading one) and a merge's working
    /// copy. [`crate::Op::apply`] keeps the indexes current on its own, so a document outside this
    /// crate is always indexed.
    pub(crate) fn rebuild_index(&mut self) {
        self.index = Index::build(self);
        self.conn = crate::connectivity::Connectivity::build(self);
        self.book.forget();
    }

    /// Build the nets again from the stored objects, and keep those when the kept ones differ. Whether they did: never
    /// expected, and then every net's [`crate::NetKey`] is new. For a document made by applying many ops.
    pub fn renew_nets(&mut self) -> bool {
        let fresh = crate::connectivity::Connectivity::build(self);
        let differ = !self.conn.agrees_with(&fresh);
        debug_assert_eq!(differ, self.conn.differs_from(&fresh).is_some(), "the two comparisons of nets agree");
        if differ {
            self.conn = fresh;
        }
        differ
    }

    /// Whether the index built on threads (as on open) equals one built on a single thread.
    /// For tests.
    #[doc(hidden)]
    pub fn index_build_is_deterministic(&self) -> bool {
        Index::build(self) == Index::build_serial(self)
    }

    /// Whether the kept index equals one rebuilt from the stored objects.
    ///
    /// # Errors
    /// [`ModelError::Invariant`] when the index is stale.
    pub fn check_index(&self) -> Result<()> {
        if self.index != Index::build(self) {
            return Err(ModelError::Invariant("the reverse indexes differ from the stored objects".into()));
        }
        if !self.book.agrees_with(self) {
            return Err(ModelError::Invariant("the kept book order is not that of the pages and folders".into()));
        }
        // The kept nets are derived the same way: they must equal a fresh build.
        if let Some(diff) = self.conn.differs_from(&crate::connectivity::Connectivity::build(self)) {
            return Err(ModelError::Invariant(format!("the kept nets differ from a fresh build: {diff}")));
        }
        Ok(())
    }

    /// The nets, kept up to date by every op.
    pub fn connectivity(&self) -> &crate::connectivity::Connectivity {
        &self.conn
    }

    /// Continuations (drawing aids) whose name has the key `key`
    /// ([`crate::connectivity::name_key`]), in ID order, through the name index.
    pub fn continuations_named(&self, key: &str) -> Vec<crate::naming::id::AidId> {
        referrers(&self.index.continuations, &key.to_string()).collect()
    }

    /// The reference arrow that `a` is linked with: each names the other.
    pub fn linked_arrow(&self, a: crate::naming::id::AidId) -> Option<crate::naming::id::AidId> {
        let other = self.aids.get(&a)?.continuation_link()?;
        (other != a && self.aids.get(&other)?.continuation_link() == Some(a)).then_some(other)
    }

    /// The outlines (drawing aids) of device `c`, in ID order.
    pub fn outlines_of(&self, c: DeviceId) -> Vec<crate::naming::id::AidId> {
        referrers(&self.index.outlines, &c).collect()
    }

    /// The overviews (drawing aids) of PLC node `node`, in ID order.
    pub fn overviews_of(&self, node: DeviceId) -> Vec<crate::naming::id::AidId> {
        referrers(&self.index.overviews, &node).collect()
    }

    /// The PLC nodes that have an overview on a page, in ID order. A node may be gone.
    pub fn nodes_with_overview(&self) -> impl Iterator<Item = DeviceId> + '_ {
        self.index.overviews.keys().copied()
    }

    /// The single-line symbols of device `c`, in ID order.
    pub fn single_line_symbols_of(&self, c: DeviceId) -> Vec<crate::naming::id::AidId> {
        referrers(&self.index.single_line_symbols, &c).collect()
    }

    /// The lines of single-line pages that stand for cable `k`, in ID order.
    pub fn single_lines_of(&self, k: CableId) -> Vec<crate::naming::id::AidId> {
        referrers(&self.index.single_line_cables, &k).collect()
    }

    /// The lines that end on single-line symbol or busbar `a`, in ID order.
    pub fn single_lines_on(&self, a: crate::naming::id::AidId) -> Vec<crate::naming::id::AidId> {
        referrers(&self.index.single_line_ends, &a).collect()
    }

    /// Every continuation name key and its continuations, through the name index.
    pub fn continuation_names(&self) -> impl Iterator<Item = (&str, crate::naming::id::AidId)> {
        self.index.continuations.iter().flat_map(|(k, ids)| ids.keys().map(move |c| (k.as_str(), *c)))
    }

    /// Components made from `definition`, in ID order.
    pub fn components_using(&self, definition: DefinitionId) -> Vec<DeviceId> {
        referrers(&self.index.definition_components, &definition).collect()
    }

    /// Symbol items placing `definition`, in ID order (a definition's placed copies).
    pub fn items_using(&self, definition: DefinitionId) -> Vec<ItemId> {
        referrers(&self.index.definition_items, &definition).collect()
    }

    /// The representation an item belongs to, if any (an item belongs to at most one).
    pub fn representation_of_item(&self, item: ItemId) -> Option<(RepresentationId, &Representation)> {
        referrers(&self.index.item_reps, &item).find_map(|id| self.representations.get(&id).map(|r| (id, r)))
    }

    /// Representations of `subject`, in ID order.
    pub fn representations_of(&self, subject: Subject) -> impl Iterator<Item = (RepresentationId, &Representation)> {
        referrers(&self.index.subject_reps, &subject).filter_map(|id| self.representations.get(&id).map(|r| (id, r)))
    }

    /// Representations of `subject` on `page`, in ID order. It goes through the shorter of the two lists: a terminal
    /// strip can be drawn on every page of the project.
    pub fn representations_of_on(&self, subject: Subject, page: PageId) -> impl Iterator<Item = (RepresentationId, &Representation)> {
        let (of, on) = (self.index.subject_reps.get(&subject), self.index.page_reps.get(&page));
        let (short, long) = if of.map_or(0, |m| m.len()) <= on.map_or(0, |m| m.len()) { (of, on) } else { (on, of) };
        let both = short.into_iter().flat_map(|m| m.keys()).filter(move |id| long.is_some_and(|m| m.contains_key(id)));
        both.filter_map(|id| self.representations.get(id).map(|r| (*id, r)))
    }

    /// Representations on `page`, in ID order (through the page index, without going through the
    /// whole document).
    pub fn representations_on(&self, page: PageId) -> impl Iterator<Item = (RepresentationId, &Representation)> {
        referrers(&self.index.page_reps, &page).filter_map(|id| self.representations.get(&id).map(|r| (id, r)))
    }

    /// Items on `page`, in ID order (through the page index, without going through the whole
    /// document).
    pub fn items_on(&self, page: PageId) -> impl Iterator<Item = (ItemId, &Item)> {
        referrers(&self.index.page_items, &page).filter_map(|id| self.items.get(&id).map(|i| (id, i)))
    }

    /// Representations that show `connection_point` through an explicit connection point, in ID order
    /// (a level terminal is always shown that way).
    pub fn representations_showing(&self, connection_point: ConnectionPointId) -> impl Iterator<Item = (RepresentationId, &Representation)> {
        referrers(&self.index.connection_point_reps, &connection_point).filter_map(|id| self.representations.get(&id).map(|r| (id, r)))
    }

    /// The definition a symbol representation places (its one symbol instance), if any, with what is drawn of it there.
    pub fn rep_definition(&self, r: &Representation) -> Option<&Definition> {
        r.items.iter().find_map(|i| self.drawn_symbol(*i))
    }

    /// The connection points symbol `r` draws, in ID order, each with where it sits in the symbol's definition: those it lists,
    /// or for a symbol that lists none one point of its owner for each key of the definition. Where several points have that key,
    /// it is the one no other symbol lists: a later contact block has the numbers it was given for its keys, and they can be
    /// those of the first block's definition. None for anything but a symbol.
    pub fn points_of_symbol(&self, r: &Representation) -> Vec<(ConnectionPointId, crate::Pt)> {
        if r.form != crate::Form::Symbol {
            return Vec::new();
        }
        if !r.connection_points.is_empty() {
            return r.connection_points.iter().map(|(t, at)| (*t, *at)).collect();
        }
        let owner: ConnectionPointOwner = match r.subject {
            Subject::Device(d) => d.into(),
            Subject::Aid(a) => a.into(),
            Subject::Wire(_) | Subject::Cable(_) | Subject::Route(_) => return Vec::new(),
        };
        let Some(def) = self.rep_definition(r) else { return Vec::new() };
        let mut out: Vec<(ConnectionPointId, usize)> = Vec::with_capacity(def.connection_points.len());
        for (t, point) in self.connection_points_of(owner) {
            let Some(i) = point.key.as_ref().and_then(|k| def.connection_points.iter().position(|d| d.key == *k)) else { continue };
            let is_listed = |t: ConnectionPointId| self.representations_showing(t).next().is_some();
            match out.iter().position(|(_, x)| *x == i) {
                None => out.push((t, i)),
                Some(at) if out.get(at).is_some_and(|(first, _)| is_listed(*first)) && !is_listed(t) => {
                    out.remove(at);
                    out.push((t, i));
                }
                Some(_) => {}
            }
        }
        out.into_iter().filter_map(|(t, i)| Some((t, def.connection_points.get(i)?.at))).collect()
    }

    /// `r` as it is to be copied away from the other symbols of its device: with the points it draws listed, where another point of
    /// the device has the key of one of them.
    pub fn symbol_apart(&self, r: &Representation) -> Representation {
        let mut out = r.clone();
        if let (crate::Form::Symbol, Subject::Device(d), true) = (&r.form, r.subject, r.connection_points.is_empty()) {
            let drawn = self.points_of_symbol(r);
            let key = |t: ConnectionPointId| self.connection_points.get(&t).and_then(|p| p.key.as_ref());
            let keys: BTreeSet<&crate::PointKey> = drawn.iter().filter_map(|(t, _)| key(*t)).collect();
            if self.connection_points_of(d).filter(|(_, p)| p.key.as_ref().is_some_and(|k| keys.contains(k))).count() > drawn.len() {
                out.connection_points = drawn.into_iter().collect();
            }
        }
        out
    }

    /// Connection points of `owner` (a device or a drawing aid), in ID order.
    pub fn connection_points_of(&self, owner: impl Into<ConnectionPointOwner>) -> impl Iterator<Item = (ConnectionPointId, &ConnectionPoint)> {
        referrers(&self.index.component_connection_points, &owner.into()).filter_map(|id| self.connection_points.get(&id).map(|t| (id, t)))
    }

    /// The side of its device connection point `t` is on: its own, and of a protective device with no side on any point, what
    /// its symbol gives, by its point or by the marking ([`Protection::marked_side`]). The points of an auxiliary contact
    /// and an earth have none.
    ///
    /// [`Protection::marked_side`]: crate::objects::devices::Protection::marked_side
    pub fn point_role(&self, t: ConnectionPointId) -> Option<PointRole> {
        let point = self.connection_points.get(&t)?;
        if point.role.is_some() {
            return point.role;
        }
        let device = point.device()?;
        let DeviceType::Protection(p) = &self.devices.get(&device)?.device_type else { return None };
        if point.protective_earth || self.connection_points_of(device).any(|(_, x)| x.role.is_some()) {
            return None;
        }
        let (definition, from) = self.symbol_point(t)?;
        let marked = |label: Option<&str>| p.marked_side(label.filter(|_| definition.part_role != PartRole::Contact)?, point.polarity);
        // A point given another label is still the one its symbol marks.
        from.role.or_else(|| marked(point.label.as_deref())).or_else(|| marked(from.label.as_deref().or(from.key.as_def())))
    }

    /// The symbol that draws connection point `t`, and the point of it that `t` was made from.
    pub fn symbol_point(&self, t: ConnectionPointId) -> Option<(&Definition, &ConnectionPointDef)> {
        let point = self.connection_points.get(&t)?;
        let key = point.key.as_ref()?;
        let shows = |r: &Representation| {
            if r.connection_points.is_empty() { self.points_of_symbol(r).iter().any(|(x, _)| *x == t) } else { r.connection_points.contains_key(&t) }
        };
        let drawn = self.representations_of(point.owner.subject()).filter(|(_, r)| shows(r));
        drawn.filter_map(|(_, r)| self.rep_definition(r)).find_map(|d| {
            let from = d.connection_points.iter().find(|x| x.key == *key)?;
            Some((d, from))
        })
    }

    /// Whether connection point `t` is on the load side of an overcurrent protective device: what is wired there is what the
    /// device protects.
    pub fn load_side(&self, t: ConnectionPointId) -> bool {
        let Some(point) = self.connection_points.get(&t) else { return false };
        match point.device().and_then(|c| self.devices.get(&c)).map(|d| &d.device_type) {
            Some(DeviceType::Protection(p)) => p.is_load_side(self.point_role(t), point.label.as_deref()),
            _ => false,
        }
    }

    /// Whether any conductor end is attached to `connection_point`, through the index, without listing them.
    pub fn has_ends(&self, connection_point: ConnectionPointId) -> bool {
        self.index.connection_point_ends.get(&connection_point).is_some_and(|m| !m.is_empty())
    }

    /// Wire ends attached to `connection_point`, in conductor ID order, end A before end B.
    pub fn ends_at(&self, connection_point: ConnectionPointId) -> Vec<(WireId, End)> {
        referrers(&self.index.connection_point_ends, &connection_point).collect()
    }

    /// The wires of net `net`, in ID order, through the index.
    pub fn wires_of_net(&self, net: crate::naming::id::NetId) -> impl Iterator<Item = WireId> + '_ {
        referrers(&self.index.net_wires, &net).inspect(|_| crate::connectivity::wire_order::walked(1))
    }

    /// The routes with an end on connection point `t`, in ID order, through the index.
    pub fn routes_at(&self, t: ConnectionPointId) -> impl Iterator<Item = crate::naming::id::RouteId> + '_ {
        referrers(&self.index.connection_point_routes, &t)
    }

    /// The routes ending on the middle of route `r` (its T-joins), in ID order, through the index.
    pub fn tees_of(&self, r: crate::naming::id::RouteId) -> impl Iterator<Item = crate::naming::id::RouteId> + '_ {
        referrers(&self.index.route_tees, &r)
    }

    /// The routes drawn on page `page`, in ID order, through the index.
    pub fn routes_on(&self, page: PageId) -> impl Iterator<Item = crate::naming::id::RouteId> + '_ {
        referrers(&self.index.page_routes, &page)
    }

    /// Devices whose real (not provisional) tag is the same tag as `tag` (equal
    /// [`crate::naming::tag::key`]), in ID order, through the tag index: the cost does not grow with
    /// the project.
    pub fn components_tagged(&self, tag: &str) -> Vec<DeviceId> {
        self.components_with(&crate::naming::tag::Key::real(tag))
    }

    /// Devices holding tag identity `key` (text and state), in ID order, through the tag index.
    pub fn components_with(&self, key: &crate::naming::tag::Key) -> Vec<DeviceId> {
        referrers(&self.index.tags, key).collect()
    }

    /// The sub-parts of device `parent` ([`crate::objects::sub_part`]), in ID order, through the
    /// index.
    pub fn sub_parts_of(&self, parent: DeviceId) -> impl Iterator<Item = DeviceId> + '_ {
        referrers(&self.index.sub_parts, &parent)
    }

    /// Every sub-part below device `c`, its own first, then theirs; `c` is never one of them.
    pub fn all_sub_parts_of(&self, c: DeviceId) -> Vec<DeviceId> {
        let mut seen = BTreeSet::from([c]);
        let mut out: Vec<DeviceId> = Vec::new();
        let mut at = Some(c);
        let mut next = 0;
        while let Some(d) = at {
            out.extend(self.sub_parts_of(d).filter(|s| seen.insert(*s)));
            at = out.get(next).copied();
            next += 1;
        }
        out
    }

    /// The devices sub-part `c` belongs to, nearest first, the device of its own last. It ends early where one no longer
    /// exists, or where two belong to each other (left by a merge): its last is then a sub-part, or there is none.
    pub fn belongs_to(&self, c: DeviceId) -> Vec<DeviceId> {
        let mut out = Vec::new();
        let mut at = c;
        while let Some(p) = self.devices.get(&at).and_then(|d| d.part_of.as_ref()).map(|p| p.device) {
            if p == c || out.contains(&p) || !self.devices.contains_key(&p) {
                break;
            }
            out.push(p);
            at = p;
        }
        out
    }

    /// The links naming device `d`, in ID order, through the index.
    pub fn links_of(&self, d: DeviceId) -> impl Iterator<Item = (crate::naming::id::LinkId, &crate::objects::user::DeviceLink)> {
        referrers(&self.index.device_links, &d).filter_map(|id| self.device_links.get(&id).map(|l| (id, l)))
    }

    /// The wires that are runs of busbar `bar`, in ID order, through the index.
    pub fn runs_of(&self, bar: DeviceId) -> impl Iterator<Item = WireId> + '_ {
        referrers(&self.index.busbar_runs, &bar)
    }

    /// The wires that are runs of a busbar, whichever, through the index.
    pub fn busbar_runs(&self) -> impl Iterator<Item = WireId> + '_ {
        self.index.busbar_runs.values().flat_map(|runs| runs.keys().copied())
    }

    /// Every tagged device through the tag index, by tag key, then ID: no scan of the
    /// devices.
    pub fn tagged(&self) -> impl Iterator<Item = (&crate::naming::tag::Key, DeviceId)> {
        self.index.tags.iter().flat_map(|(k, ids)| ids.keys().map(move |c| (k, *c)))
    }

    /// Cables whose real tag is the same tag as `tag`, in ID order, through the tag index.
    pub fn cables_tagged(&self, tag: &str) -> Vec<CableId> {
        self.cables_with(&crate::naming::tag::Key::real(tag))
    }

    /// Cables holding tag identity `key`, in ID order.
    pub fn cables_with(&self, key: &crate::naming::tag::Key) -> Vec<CableId> {
        referrers(&self.index.cable_tags, key).collect()
    }

    /// Every tagged cable through the tag index, by tag key, then ID.
    pub fn tagged_cables(&self) -> impl Iterator<Item = (&crate::naming::tag::Key, CableId)> {
        self.index.cable_tags.iter().flat_map(|(k, ids)| ids.keys().map(move |c| (k, *c)))
    }

    /// Real tag keys starting with `start` held by devices or cables, through a range of
    /// the tag indexes: the cost follows the keys with that start, not the project. Provisional tags
    /// are not among them.
    pub(crate) fn tag_keys_starting(&self, start: &str) -> impl Iterator<Item = &str> {
        let from = crate::naming::tag::Key { provisional: false, text: start.to_string() };
        let a = self.index.tags.range(from.clone()..).map(|(k, _)| k);
        let b = self.index.cable_tags.range(from..).map(|(k, _)| k);
        let (s1, s2) = (start.to_string(), start.to_string());
        a.take_while(move |k| !k.provisional && k.text.starts_with(s1.as_str()))
            .chain(b.take_while(move |k| !k.provisional && k.text.starts_with(s2.as_str())))
            .map(|k| k.text.as_str())
    }

    /// The provisional tag keys of `prefix` (upper case, without `-`) held by devices or cables:
    /// the numbers a new provisional tag must skip.
    pub fn provisional_keys(&self, prefix: &str) -> impl Iterator<Item = &str> {
        let from = crate::naming::tag::Key { provisional: true, text: prefix.to_string() };
        let a = self.index.tags.range(from.clone()..).map(|(k, _)| k);
        let b = self.index.cable_tags.range(from..).map(|(k, _)| k);
        let (s1, s2) = (prefix.to_string(), prefix.to_string());
        a.take_while(move |k| k.provisional && k.text.starts_with(s1.as_str()))
            .chain(b.take_while(move |k| k.provisional && k.text.starts_with(s2.as_str())))
            .map(|k| k.text.as_str())
    }

    /// Whether a device or a cable holds the real tag `tag` (one namespace).
    pub fn tag_taken(&self, tag: &str) -> bool {
        let k = crate::naming::tag::Key::real(tag);
        self.index.tags.get(&k).is_some_and(|m| !m.is_empty()) || self.index.cable_tags.get(&k).is_some_and(|m| !m.is_empty())
    }

    /// Pages whose `folder` property names `folder`, in ID order (through the folder index).
    pub fn pages_in_folder(&self, folder: FolderId) -> Vec<PageId> {
        referrers(&self.index.folder_pages, &folder).collect()
    }

    /// Folders whose parent is `folder`, in ID order (through the folder index).
    pub fn subfolders(&self, folder: FolderId) -> Vec<FolderId> {
        referrers(&self.index.folder_children, &folder).collect()
    }

    /// Objects whose own style choice `key` names the stored style ID `value` (the
    /// style's explicit users), in order, through the index: no scan of the project.
    pub fn style_users(&self, key: &str, value: &str) -> impl Iterator<Item = crate::document::op::ObjectRef> + '_ {
        referrers(&self.index.style_users, &(value.trim().to_string(), key.to_string()))
    }

    /// Every style choice an object holds, through the index: (stored style ID,
    /// choice key, object), by ID then key.
    pub fn style_choices(&self) -> impl Iterator<Item = (&str, &str, crate::document::op::ObjectRef)> + '_ {
        self.index.style_users.iter().flat_map(|((v, k), objs)| objs.keys().map(move |o| (v.as_str(), k.as_str(), *o)))
    }

    /// Cables `conductor` is a member of, in ID order.
    pub fn cables_of(&self, conductor: WireId) -> Vec<CableId> {
        referrers(&self.index.conductor_cables, &conductor).collect()
    }

    /// The cables with a core on route `r` (a line with no wire yet).
    pub fn cables_on_route(&self, r: RouteId) -> Vec<CableId> {
        referrers(&self.index.route_cables, &r).collect()
    }

    /// The cores on a wire that runs along line `r`: each with its cable and wire.
    pub fn cores_along(&self, r: RouteId) -> impl Iterator<Item = (CableId, &crate::Core, WireId)> + '_ {
        let cores = move |k: CableId| self.cables.get(&k).into_iter().flat_map(|c| &c.cores).filter(move |m| m.line == Some(r));
        referrers(&self.index.line_cables, &r).flat_map(move |k| cores(k).filter_map(move |m| Some((k, m, m.wire()?))))
    }

    /// The cable and core index whose named point `t` is (a point of a cable reference), through the index.
    pub fn cable_point(&self, t: ConnectionPointId) -> Option<(CableId, usize)> {
        referrers(&self.index.cable_points, &t).next()
    }

    /// Whether `t` is a connection point: a component's terminal or a cable reference's point.
    pub(crate) fn has_point(&self, t: ConnectionPointId) -> bool {
        self.connection_points.contains_key(&t) || self.cable_point(t).is_some()
    }

    /// The named points joined to `t` (`t` included), when `t` is one: a
    /// cable reference's point joins the core's points on the cable's other references; a
    /// continuation's point joins the points of every continuation with the same name and of the one linked with it (one with
    /// neither, its own). `None` for a device's own point. Named points are aids: a wire
    /// runs through them, never to them, so it runs device point to device point across pages.
    pub fn named_points(&self, t: ConnectionPointId) -> Option<Vec<ConnectionPointId>> {
        if let Some((cable, i)) = self.cable_point(t) {
            return self.cables.get(&cable)?.cores.get(i).map(|c| c.through.clone());
        }
        let aid = self.connection_points.get(&t)?.owner.aid()?;
        Some(self.continuation_points(aid, self.aids.get(&aid)?))
    }

    /// The points of continuation `id` (as `aid`, before or after an edit), of its partners by name and of the one linked
    /// with it, in ID order.
    pub(crate) fn continuation_points(&self, id: crate::naming::id::AidId, aid: &crate::objects::aid::Aid) -> Vec<ConnectionPointId> {
        let aids = match crate::connectivity::continuation_key(aid) {
            Some(k) => self.continuations_named(&k),
            None => Vec::new(),
        };
        let aids = aids.into_iter().chain(self.linked_arrow(id)).chain(std::iter::once(id));
        let mut out: Vec<ConnectionPointId> = aids.into_iter().flat_map(|a| self.connection_points_of(a).map(|(t, _)| t)).collect();
        out.sort();
        out.dedup();
        out
    }
}
