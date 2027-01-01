//! Snapshot chunks: the document split by key, each chunk
//! its objects in the compact form ([`crate::compact`]), content-addressed by [`super::schema::chunk_hash`].
//!
//! - `page:<PageId>`: the page, the items on it and the representations on it.
//! - `model:project`: page order, settings, named versions, the display bag, folders and
//!   folder order, which library is the standard, and (left out while empty) the project's style records and the device links.
//! - `library:<LibraryId>`: one library the project uses, with its copy when it is a layer of the standard. So no edit but one of that
//!   library writes its copy again.
//! - `model:<kind>:<b>`: the layers, devices, terminals, conductors, cables or definitions
//!   whose ID falls in bucket `b` of that kind. A kind with `n` objects has `B` buckets, the
//!   smallest power of two with `B × 1 024 ≥ n` (at least 1), and an object's bucket is a mix of
//!   its ID modulo `B`. An edit therefore rewrites one chunk; all of a kind's chunks are rewritten
//!   only when its count crosses a power of two.
//!
//! A chunk is serde's form of the model types (struct fields in declaration order, maps in
//! key order), and carries every name and session of IDs it uses, whatever the steps of its branch call them: equal
//! content gives equal bytes on every branch, and a chunk is read by itself. That form is part of the file
//! format: the golden fixture's chunk hashes are pinned with [`crate::SCHEMA_VERSION`] (see the
//! crate doc), so a model type whose shape changes asks for a bump. Building is incremental: only
//! the keys a range of transactions touched ([`Dirty`]) are rebuilt; the rest keep their hashes.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::fields::RuleLevel;
use ecad_model::{
    Cable, CableId, ConnectionPoint, ConnectionPointId, Definition, DefinitionId, Device, DeviceId, Document, DocumentParts, Folder, FolderId, Item,
    ItemId, Layer, LayerId, Library, LibraryId, ObjectRef, Op, Page, PageId, PointName, Project, ProjectSettings, Representation, RepresentationId,
    Route, RouteId, StyleCatalogues, StyleLayer, Touched, Wire, WireId,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::schema::chunk_hash;
use crate::FileError;
use crate::chain::{self, Hash};
use crate::compact::{self, CompactError, Names};

/// Objects per model chunk, before bucketing.
pub(crate) const CHUNK: usize = 1_024;
/// The chunk holding project-wide state.
pub const PROJECT_KEY: &str = "model:project";
/// The chunk holding state derived from the history that a snapshot must carry: a cache,
/// rebuilt by Verify from the history.
pub const META_KEY: &str = "model:meta";

/// What `model:meta` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelMeta {
    /// The highest number each tag prefix has had up to the snapshot's point, deleted and
    /// undone tags included.
    pub tag_high: ecad_model::naming::tag::HighWater,
}
/// Most buckets a kind may have (a bound on hostile files).
pub(crate) const MAX_BUCKETS: u32 = 1 << 20;

/// The model kinds split into chunks, by their key name.
pub const KINDS: [&str; 14] = [
    "layer",
    "device",
    "connection_point",
    "wire",
    "cable",
    "definition",
    "aid",
    "loose_part",
    "enclosure",
    "panel_item",
    "underlay",
    "image",
    "attachment",
    "placed_image",
];

/// A model kind that is split into chunks (the entries of [`KINDS`], as a type).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModelKind {
    Layer,
    Device,
    ConnectionPoint,
    Wire,
    Cable,
    Definition,
    Aid,
    LoosePart,
    Enclosure,
    PanelItem,
    Underlay,
    Image,
    Attachment,
    PlacedImage,
}

impl ModelKind {
    /// The kind named `name` in a chunk key (one of [`KINDS`]).
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "layer" => Self::Layer,
            "device" => Self::Device,
            "connection_point" => Self::ConnectionPoint,
            "wire" => Self::Wire,
            "cable" => Self::Cable,
            "definition" => Self::Definition,
            "aid" => Self::Aid,
            "loose_part" => Self::LoosePart,
            "enclosure" => Self::Enclosure,
            "panel_item" => Self::PanelItem,
            "underlay" => Self::Underlay,
            "image" => Self::Image,
            "attachment" => Self::Attachment,
            "placed_image" => Self::PlacedImage,
            _ => return None,
        })
    }
}

/// A chunk key read as what it names. The file stores keys as text; this is how a reader tells
/// the kinds apart without looking at the spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChunkKey {
    /// `model:meta`: state derived from the history.
    Meta,
    /// `model:project`: project-wide state.
    Project,
    /// One page's chunk.
    Page(PageId),
    /// One library's chunk.
    Library(LibraryId),
    /// One bucket of a model kind.
    Model { kind: ModelKind, bucket: u32 },
}

impl ChunkKey {
    /// The key text `key` names, or `None` when it is not a valid chunk key.
    pub fn parse(key: &str) -> Option<Self> {
        if key == META_KEY {
            return Some(Self::Meta);
        }
        if key == PROJECT_KEY {
            return Some(Self::Project);
        }
        if let Some(hex) = key.strip_prefix("page:") {
            return PageId::parse(hex).map(Self::Page);
        }
        if let Some(hex) = key.strip_prefix(LIBRARY) {
            return LibraryId::parse(hex).map(Self::Library);
        }
        let (kind, b) = key.strip_prefix("model:")?.split_once(':')?;
        let bucket: u32 = b.parse().ok()?;
        Some(Self::Model { kind: ModelKind::from_name(kind)?, bucket })
    }
}

/// The key of page `id`'s chunk.
pub fn page_key(id: PageId) -> String {
    format!("page:{}", id.hex())
}

/// What the key of a library's chunk starts with.
const LIBRARY: &str = "library:";

/// The key of library `id`'s chunk.
pub fn library_key(id: LibraryId) -> String {
    format!("{LIBRARY}{}", id.hex())
}

/// The key of bucket `b` of `kind`.
pub fn model_key(kind: &str, b: u32) -> String {
    format!("model:{kind}:{b}")
}

/// How many buckets a kind of `n` objects has.
pub(crate) fn bucket_count(n: usize) -> u32 {
    let chunks = n.div_ceil(CHUNK).max(1);
    u32::try_from(chunks.next_power_of_two()).unwrap_or(MAX_BUCKETS).min(MAX_BUCKETS)
}

/// `mix(id)`, part of the file format: never changes with a
/// crate version. The 128-bit ID's two 64-bit halves XORed, then the SplitMix64 finaliser
/// (add `0x9E3779B97F4A7C15`; `z ^= z >> 30; z *= 0xBF58476D1CE4E5B9; z ^= z >> 27;
/// z *= 0x94D049BB133111EB; z ^= z >> 31`, all wrapping, 64-bit).
pub fn mix(id: u128) -> u64 {
    compact::ids::mix64((id as u64) ^ ((id >> 64) as u64))
}

/// The bucket of object `id` among `count` buckets (a power of two): `mix(id) mod count`.
pub fn bucket(id: u128, count: u32) -> u32 {
    (mix(id) & u64::from(count.max(1) - 1)) as u32
}

/// An object ID as its 128-bit value.
trait RawId: Copy + Ord + std::fmt::Display {
    fn raw(self) -> u128;
}

macro_rules! raw_id {
    ($($t:ty),*) => {$(impl RawId for $t { fn raw(self) -> u128 { self.0 } })*};
}
raw_id!(
    LayerId,
    DeviceId,
    ConnectionPointId,
    WireId,
    CableId,
    DefinitionId,
    ecad_model::AidId,
    ecad_model::LoosePartId,
    ecad_model::EnclosureId,
    ecad_model::PanelItemId,
    ecad_model::UnderlayId,
    ecad_model::ImageId,
    ecad_model::AttachmentId,
    ecad_model::PlacedImageId
);

/// A version row's `chunks`: key → hex hash.
pub(crate) type ChunkHashes = BTreeMap<String, String>;

/// A snapshot's chunk set: key → hash, and the bucket count of each model kind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChunkSet {
    pub chunks: BTreeMap<String, Hash>,
    pub buckets: BTreeMap<String, u32>,
}

impl ChunkSet {
    /// The set named by a version row's `chunks` (key → hex hash).
    ///
    /// # Errors
    /// A malformed key or hash.
    pub fn from_record(chunks: &ChunkHashes) -> Result<Self, FileError> {
        let mut set = ChunkSet::default();
        for (k, h) in chunks {
            let hash = chain::parse_hex(h).ok_or_else(|| FileError::ChunkHash { key: k.clone(), hash: h.clone() })?;
            if let Some(rest) = k.strip_prefix("model:")
                && let Some((kind, b)) = rest.split_once(':')
            {
                let b: u32 = b.parse().map_err(|_| FileError::ChunkBucket(k.clone()))?;
                if !KINDS.contains(&kind) || b >= MAX_BUCKETS {
                    return Err(FileError::NotModelChunk(k.clone()));
                }
                let n = set.buckets.entry(kind.to_string()).or_insert(0);
                *n = (*n).max(b + 1);
            } else if k != PROJECT_KEY && k != META_KEY && !k.starts_with("page:") && !k.starts_with(LIBRARY) {
                return Err(FileError::ChunkKey(k.clone()));
            }
            set.chunks.insert(k.clone(), hash);
        }
        for (kind, n) in &mut set.buckets {
            if !n.is_power_of_two() {
                return Err(FileError::NotPowerOfTwo { kind: kind.clone(), count: *n });
            }
        }
        Ok(set)
    }

    /// Key → hex hash, for a version row.
    pub(crate) fn to_record(&self) -> BTreeMap<String, String> {
        self.chunks.iter().map(|(k, h)| (k.clone(), chain::hex(h))).collect()
    }
}

/// What a range of transactions touched, by chunk.
#[derive(Debug, Clone, Default)]
pub struct Dirty {
    pub pages: BTreeSet<PageId>,
    /// Whether a library changed. Each is then written anew, and one that is as it was gives the chunk that is there.
    pub libraries: bool,
    pub objects: BTreeMap<&'static str, BTreeSet<u128>>,
}

impl Dirty {
    /// Add what `ops` touch.
    pub fn add_ops(&mut self, ops: &[Op]) {
        let t = Touched::of(ops);
        let mut add = |kind: &'static str, ids: Vec<u128>| self.objects.entry(kind).or_default().extend(ids);
        add("layer", t.layers.iter().map(|i| i.0).collect());
        add("device", t.devices.iter().map(|i| i.0).collect());
        add("connection_point", t.connection_points.iter().map(|i| i.0).collect());
        add("wire", t.wires.iter().map(|i| i.0).collect());
        add("cable", t.cables.iter().map(|i| i.0).collect());
        add("definition", t.definitions.iter().map(|i| i.0).collect());
        add("aid", t.aids.iter().map(|i| i.0).collect());
        add("loose_part", t.loose_parts.iter().map(|i| i.0).collect());
        add("enclosure", t.enclosures.iter().map(|i| i.0).collect());
        add("panel_item", t.panel_items.iter().map(|i| i.0).collect());
        add("underlay", t.underlays.iter().map(|i| i.0).collect());
        add("image", t.images.iter().map(|i| i.0).collect());
        add("attachment", t.attachments.iter().map(|i| i.0).collect());
        add("placed_image", t.placed_images.iter().map(|i| i.0).collect());
        for op in ops {
            match op {
                Op::AddPage { id, .. } | Op::RemovePage { id, .. } | Op::ModifyPage { id, .. } => {
                    self.pages.insert(*id);
                }
                Op::SetLibrary { .. }
                | Op::SetProperty { object: ObjectRef::Standard, .. }
                | Op::SetStyle { layer: StyleLayer::Standard, .. }
                | Op::SetFieldRule { at: RuleLevel::Standard, .. }
                | Op::SetCheckSwitch { at: RuleLevel::Standard, .. } => self.libraries = true,
                Op::SetProperty { object: ObjectRef::Page(id), .. } => {
                    self.pages.insert(*id);
                }
                Op::AddItem { item, .. } | Op::RemoveItem { item, .. } => {
                    self.pages.insert(item.page);
                }
                Op::ModifyItem { before, after, .. } => {
                    self.pages.insert(before.page);
                    self.pages.insert(after.page);
                }
                Op::LinkRepresentation { rep, .. } | Op::UnlinkRepresentation { rep, .. } => {
                    self.pages.insert(rep.page);
                }
                Op::ModifyRepresentation { before, after, .. } => {
                    self.pages.insert(before.page);
                    self.pages.insert(after.page);
                }
                Op::AddRoute { route, .. } | Op::RemoveRoute { route, .. } => {
                    self.pages.insert(route.page);
                }
                Op::ModifyRoute { before, after, .. } => {
                    self.pages.insert(before.page);
                    self.pages.insert(after.page);
                }
                _ => {}
            }
        }
    }
}

#[derive(Serialize)]
struct PageChunkRef<'a> {
    page: &'a Page,
    items: BTreeMap<&'a ItemId, &'a Item>,
    representations: BTreeMap<&'a RepresentationId, &'a Representation>,
    /// The page's routes; left out while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    routes: BTreeMap<&'a RouteId, &'a Route>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PageChunk {
    page: Page,
    items: BTreeMap<ItemId, Item>,
    representations: BTreeMap<RepresentationId, Representation>,
    #[serde(default)]
    routes: BTreeMap<RouteId, Route>,
}

#[derive(Serialize)]
struct ProjectChunkRef<'a> {
    page_order: &'a [PageId],
    settings: &'a ProjectSettings,
    #[serde(with = "ecad_model::document::rev::as_points")]
    versions: &'a BTreeMap<PointName, u64>,
    display: &'a BTreeMap<String, String>,
    /// Left out while empty.
    #[serde(skip_serializing_if = "Project::is_empty")]
    project: &'a Project,
    /// Left out while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    device_links: &'a BTreeMap<ecad_model::LinkId, ecad_model::DeviceLink>,
    /// Left out while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "ecad_model::objects::checks::as_list")]
    ignored: &'a ecad_model::objects::checks::Ignored,
    /// Left out while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "ecad_model::objects::bom::as_list")]
    bom_orders: &'a ecad_model::objects::bom::BomOrders,
    /// Left out while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    bom_groups: &'a ecad_model::objects::item_order::BomGroups,
    /// Left out while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "ecad_model::objects::item_order::as_list")]
    bom_places: &'a ecad_model::objects::item_order::BomPlaces,
    /// Left out while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    output_sets: &'a ecad_model::objects::output_set::OutputSets,
    /// Left out while empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    reports: &'a ecad_model::objects::report::Reports,
    folders: &'a BTreeMap<FolderId, Folder>,
    folder_order: &'a [FolderId],
    /// Left out while empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    standard: Option<LibraryId>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    styles: &'a StyleCatalogues,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectChunk {
    page_order: Vec<PageId>,
    settings: ProjectSettings,
    #[serde(with = "ecad_model::document::rev::as_points")]
    versions: BTreeMap<PointName, u64>,
    display: BTreeMap<String, String>,
    #[serde(default)]
    project: Project,
    #[serde(default)]
    device_links: BTreeMap<ecad_model::LinkId, ecad_model::DeviceLink>,
    #[serde(default, with = "ecad_model::objects::checks::as_list")]
    ignored: ecad_model::objects::checks::Ignored,
    #[serde(default, with = "ecad_model::objects::bom::as_list")]
    bom_orders: ecad_model::objects::bom::BomOrders,
    #[serde(default)]
    bom_groups: ecad_model::objects::item_order::BomGroups,
    #[serde(default, with = "ecad_model::objects::item_order::as_list")]
    bom_places: ecad_model::objects::item_order::BomPlaces,
    #[serde(default)]
    output_sets: ecad_model::objects::output_set::OutputSets,
    #[serde(default)]
    reports: ecad_model::objects::report::Reports,
    folders: BTreeMap<FolderId, Folder>,
    folder_order: Vec<FolderId>,
    #[serde(default)]
    standard: Option<LibraryId>,
    #[serde(default)]
    styles: StyleCatalogues,
}

/// A chunk's bytes, ready to store (it may already be stored: chunks are inserted only if absent).
#[derive(Debug, Clone)]
pub struct NewChunk {
    pub hash: Hash,
    pub body: Vec<u8>,
}

fn encode<T: Serialize>(v: &T) -> Result<NewChunk, FileError> {
    let body = compact::write(v, &mut Names::default(), 0).map_err(|e| FileError::Compact(e.to_string()))?;
    Ok(NewChunk { hash: chunk_hash(&body), body })
}

/// The model kind `kind`'s objects in bucket `b` (of `count`) as a chunk.
fn model_chunk(doc: &Document, kind: &str, b: u32, count: u32) -> Result<NewChunk, FileError> {
    fn pick<'a, K: RawId + 'a, V>(map: &'a BTreeMap<K, V>, b: u32, count: u32) -> BTreeMap<&'a K, &'a V> {
        map.iter().filter(|(k, _)| bucket(k.raw(), count) == b).collect()
    }
    match kind {
        "layer" => encode(&pick(doc.layers(), b, count)),
        "device" => encode(&pick(doc.devices(), b, count)),
        "connection_point" => encode(&pick(doc.connection_points(), b, count)),
        "wire" => encode(&pick(doc.wires(), b, count)),
        "cable" => encode(&pick(doc.cables(), b, count)),
        "definition" => encode(&pick(doc.definitions(), b, count)),
        "aid" => encode(&pick(doc.aids(), b, count)),
        "loose_part" => encode(&pick(doc.loose_parts(), b, count)),
        "enclosure" => encode(&pick(doc.enclosures(), b, count)),
        "panel_item" => encode(&pick(doc.panel_items(), b, count)),
        "underlay" => encode(&pick(doc.underlays(), b, count)),
        "image" => encode(&pick(doc.images(), b, count)),
        "attachment" => encode(&pick(doc.attachments(), b, count)),
        "placed_image" => encode(&pick(doc.placed_images(), b, count)),
        other => Err(FileError::ModelKind(other.to_string())),
    }
}

fn kind_len(doc: &Document, kind: &str) -> usize {
    match kind {
        "layer" => doc.layers().len(),
        "device" => doc.devices().len(),
        "connection_point" => doc.connection_points().len(),
        "wire" => doc.wires().len(),
        "cable" => doc.cables().len(),
        "definition" => doc.definitions().len(),
        "aid" => doc.aids().len(),
        "loose_part" => doc.loose_parts().len(),
        "enclosure" => doc.enclosures().len(),
        "panel_item" => doc.panel_items().len(),
        "underlay" => doc.underlays().len(),
        "image" => doc.images().len(),
        "attachment" => doc.attachments().len(),
        "placed_image" => doc.placed_images().len(),
        _ => 0,
    }
}

/// The chunks of the pages in `pages` that exist in `doc` (one pass over items and
/// representations).
fn page_chunks(doc: &Document, pages: &BTreeSet<PageId>) -> Result<Vec<(PageId, NewChunk)>, FileError> {
    let mut items: BTreeMap<PageId, BTreeMap<&ItemId, &Item>> = BTreeMap::new();
    let mut reps: BTreeMap<PageId, BTreeMap<&RepresentationId, &Representation>> = BTreeMap::new();
    let all = pages.len() == doc.pages().len();
    for (id, item) in doc.items() {
        if all || pages.contains(&item.page) {
            items.entry(item.page).or_default().insert(id, item);
        }
    }
    for (id, rep) in doc.representations() {
        if all || pages.contains(&rep.page) {
            reps.entry(rep.page).or_default().insert(id, rep);
        }
    }
    let mut routes: BTreeMap<PageId, BTreeMap<&RouteId, &Route>> = BTreeMap::new();
    for (id, r) in doc.routes() {
        if all || pages.contains(&r.page) {
            routes.entry(r.page).or_default().insert(id, r);
        }
    }
    let mut out = Vec::new();
    for id in pages {
        let Some(page) = doc.pages().get(id) else { continue };
        let chunk = PageChunkRef {
            page,
            items: items.remove(id).unwrap_or_default(),
            representations: reps.remove(id).unwrap_or_default(),
            routes: routes.remove(id).unwrap_or_default(),
        };
        out.push((*id, encode(&chunk)?));
    }
    Ok(out)
}

fn project_chunk(doc: &Document) -> Result<NewChunk, FileError> {
    encode(&ProjectChunkRef {
        page_order: doc.page_order(),
        settings: doc.settings(),
        versions: doc.versions(),
        display: doc.display(),
        project: doc.project(),
        device_links: doc.device_links(),
        ignored: doc.ignored(),
        bom_orders: doc.bom_orders(),
        bom_groups: doc.bom_groups(),
        bom_places: doc.bom_places(),
        output_sets: doc.output_sets(),
        reports: doc.reports(),
        folders: doc.folders(),
        folder_order: doc.folder_order(),
        standard: doc.standard(),
        styles: doc.styles(),
    })
}

/// Every chunk of `doc`: its chunk set and the chunks' bytes.
///
/// # Errors
/// An object could not be encoded.
pub fn build_full(doc: &Document, meta: &ModelMeta) -> Result<(ChunkSet, Vec<NewChunk>), FileError> {
    let mut dirty = Dirty { pages: doc.pages().keys().copied().collect(), libraries: true, objects: BTreeMap::new() };
    for kind in KINDS {
        dirty.objects.insert(kind, BTreeSet::new());
    }
    build(doc, &ChunkSet::default(), &dirty, true, meta)
}

/// The chunk set of `doc`, given `prev` (the chunk set of a state that differs from `doc` only in
/// what `dirty` names): only touched keys are rebuilt. Returns the new set and the chunks it
/// names that `prev` does not.
///
/// # Errors
/// An object could not be encoded.
pub(crate) fn build_incremental(doc: &Document, prev: &ChunkSet, dirty: &Dirty, meta: &ModelMeta) -> Result<(ChunkSet, Vec<NewChunk>), FileError> {
    build(doc, prev, dirty, false, meta)
}

fn build(doc: &Document, prev: &ChunkSet, dirty: &Dirty, full: bool, meta: &ModelMeta) -> Result<(ChunkSet, Vec<NewChunk>), FileError> {
    let mut set = prev.clone();
    let mut new = Vec::new();
    let mut put = |set: &mut ChunkSet, key: String, chunk: NewChunk| {
        if set.chunks.get(&key) != Some(&chunk.hash) {
            new.push(chunk.clone());
        }
        set.chunks.insert(key, chunk.hash);
    };
    put(&mut set, PROJECT_KEY.into(), project_chunk(doc)?);
    put(&mut set, META_KEY.into(), encode(meta)?);
    // Pages: rebuild the touched ones; drop the chunks of pages that no longer exist.
    for (id, chunk) in page_chunks(doc, &dirty.pages)? {
        put(&mut set, page_key(id), chunk);
    }
    for id in &dirty.pages {
        if !doc.pages().contains_key(id) {
            set.chunks.remove(&page_key(*id));
        }
    }
    if dirty.libraries {
        let keys: BTreeSet<String> = doc.libraries().keys().map(|id| library_key(*id)).collect();
        set.chunks.retain(|k, _| !k.starts_with(LIBRARY) || keys.contains(k));
        for (id, library) in doc.libraries() {
            put(&mut set, library_key(*id), encode(library)?);
        }
    }
    for kind in KINDS {
        let count = bucket_count(kind_len(doc, kind));
        let old = if full { 0 } else { prev.buckets.get(kind).copied().unwrap_or(0) };
        let rebuild: BTreeSet<u32> = if count != old {
            set.chunks.retain(|k, _| !k.starts_with(&format!("model:{kind}:")));
            (0..count).collect()
        } else {
            dirty.objects.get(kind).map(|ids| ids.iter().map(|id| bucket(*id, count)).collect()).unwrap_or_default()
        };
        for b in rebuild {
            put(&mut set, model_key(kind, b), model_chunk(doc, kind, b, count)?);
        }
        set.buckets.insert(kind.to_string(), count);
    }
    // One copy of each new body.
    let mut seen = BTreeSet::new();
    new.retain(|p| seen.insert(p.hash));
    Ok((set, new))
}

/// Insert `from` into `into`, refusing an ID already present.
fn merge<K: Ord + Copy + std::fmt::Display, V>(into: &mut BTreeMap<K, V>, from: BTreeMap<K, V>, what: &'static str) -> Result<(), FileError> {
    for (k, v) in from {
        if into.insert(k, v).is_some() {
            return Err(FileError::InTwoChunks { what, id: k.to_string() });
        }
    }
    Ok(())
}

/// One map of the objects of `maps`, the chunks of one kind. IDs are spread over the chunks at random, so they are
/// sorted together and the map is built in one go, not key by key.
fn union<K: Ord + Copy + Send + std::fmt::Display, V: Send>(maps: Vec<BTreeMap<K, V>>, what: &'static str) -> Result<BTreeMap<K, V>, FileError> {
    let mut all: Vec<(K, V)> = Vec::with_capacity(maps.iter().map(BTreeMap::len).sum());
    all.extend(maps.into_iter().flatten());
    all.par_sort_unstable_by_key(|(k, _)| *k);
    match all.windows(2).find_map(|w| if let [(a, _), (b, _)] = w { (a == b).then_some(a) } else { None }) {
        Some(k) => Err(FileError::InTwoChunks { what, id: k.to_string() }),
        None => Ok(all.into_iter().collect()),
    }
}

/// Check that every ID of a chunk belongs in it.
fn check_bucket<K: RawId, V>(map: &BTreeMap<K, V>, key: &str, b: u32, count: u32) -> Result<(), FileError> {
    match map.keys().find(|k| bucket(k.raw(), count) != b) {
        Some(k) => Err(FileError::WrongBucket { id: k.to_string(), key: key.to_string() }),
        None => Ok(()),
    }
}

/// One chunk, parsed and checked on its own (every object in the chunk its key names).
enum Parsed {
    Meta(ModelMeta),
    // Boxed: the project chunk holds the style records.
    Project(Box<ProjectChunk>),
    // Boxed: a page carries its typed fields.
    Page(PageId, Box<PageChunk>),
    Library(LibraryId, Box<Library>),
    Layer(BTreeMap<LayerId, Layer>),
    Device(BTreeMap<DeviceId, Device>),
    ConnectionPoint(BTreeMap<ConnectionPointId, ConnectionPoint>),
    Wire(BTreeMap<WireId, Wire>),
    Cable(BTreeMap<CableId, Cable>),
    Definition(BTreeMap<DefinitionId, Definition>),
    Aid(BTreeMap<ecad_model::AidId, ecad_model::Aid>),
    LoosePart(BTreeMap<ecad_model::LoosePartId, ecad_model::objects::loose_part::LoosePart>),
    Enclosure(BTreeMap<ecad_model::EnclosureId, ecad_model::Enclosure>),
    PanelItem(BTreeMap<ecad_model::PanelItemId, ecad_model::PanelItem>),
    Underlay(BTreeMap<ecad_model::UnderlayId, ecad_model::Underlay>),
    Image(BTreeMap<ecad_model::ImageId, ecad_model::Image>),
    Attachment(BTreeMap<ecad_model::AttachmentId, ecad_model::Attachment>),
    PlacedImage(BTreeMap<ecad_model::PlacedImageId, ecad_model::PlacedImage>),
}

/// A model chunk's objects, checked to belong in bucket `b` of `count`.
fn typed<K: RawId + serde::de::DeserializeOwned, V: serde::de::DeserializeOwned>(
    body: &[u8], key: &str, b: u32, count: u32,
) -> Result<BTreeMap<K, V>, FileError> {
    let m: BTreeMap<K, V> =
        compact::read(body, &Names::default()).map_err(|e| FileError::ChunkBody { key: key.to_string(), error: e.to_string() })?;
    check_bucket(&m, key, b, count)?;
    Ok(m)
}

/// The devices a `model:device:<b>` chunk of `set` holds (naming the devices a
/// version changed without building the document).
///
/// # Errors
/// Not a component chunk of `set`, or its body does not decode.
pub(crate) fn devices_of(set: &ChunkSet, key: &str, body: &[u8]) -> Result<BTreeMap<DeviceId, Device>, FileError> {
    match parse_chunk(set, key, body)? {
        Parsed::Device(m) => Ok(m),
        _ => Err(FileError::NotDeviceChunk(key.to_string())),
    }
}

fn parse_chunk(set: &ChunkSet, key: &str, body: &[u8]) -> Result<Parsed, FileError> {
    let json = |e: CompactError| FileError::ChunkBody { key: key.to_string(), error: e.to_string() };
    let names = Names::default();
    if key == META_KEY {
        return compact::read(body, &names).map(Parsed::Meta).map_err(json);
    }
    if key == PROJECT_KEY {
        return compact::read::<ProjectChunk>(body, &names).map(|p| Parsed::Project(Box::new(p))).map_err(json);
    }
    if let Some(hex) = key.strip_prefix("page:") {
        let id = PageId::parse(hex).ok_or_else(|| FileError::ChunkPage(key.to_string()))?;
        let p: PageChunk = compact::read(body, &names).map_err(json)?;
        if let Some((i, _)) = p.items.iter().find(|(_, it)| it.page != id) {
            return Err(FileError::OnAnotherPage { what: "item", id: i.to_string(), page: id.to_string() });
        }
        if let Some((r, _)) = p.representations.iter().find(|(_, r)| r.page != id) {
            return Err(FileError::OnAnotherPage { what: "representation", id: r.to_string(), page: id.to_string() });
        }
        return Ok(Parsed::Page(id, Box::new(p)));
    }
    if let Some(hex) = key.strip_prefix(LIBRARY) {
        let id = LibraryId::parse(hex).ok_or_else(|| FileError::ChunkKey(key.to_string()))?;
        return Ok(Parsed::Library(id, Box::new(compact::read(body, &names).map_err(json)?)));
    }
    let Some((kind, b)) = key.strip_prefix("model:").and_then(|r| r.split_once(':')) else {
        return Err(FileError::ChunkKey(key.to_string()));
    };
    let b: u32 = b.parse().map_err(|_| FileError::ChunkBucket(key.to_string()))?;
    let count = set.buckets.get(kind).copied().ok_or_else(|| FileError::ChunkKindUnknown(key.to_string()))?;
    Ok(match kind {
        "layer" => Parsed::Layer(typed(body, key, b, count)?),
        "device" => Parsed::Device(typed(body, key, b, count)?),
        "connection_point" => Parsed::ConnectionPoint(typed(body, key, b, count)?),
        "wire" => Parsed::Wire(typed(body, key, b, count)?),
        "cable" => Parsed::Cable(typed(body, key, b, count)?),
        "definition" => Parsed::Definition(typed(body, key, b, count)?),
        "aid" => Parsed::Aid(typed(body, key, b, count)?),
        "loose_part" => Parsed::LoosePart(typed(body, key, b, count)?),
        "enclosure" => Parsed::Enclosure(typed(body, key, b, count)?),
        "panel_item" => Parsed::PanelItem(typed(body, key, b, count)?),
        "underlay" => Parsed::Underlay(typed(body, key, b, count)?),
        "image" => Parsed::Image(typed(body, key, b, count)?),
        "attachment" => Parsed::Attachment(typed(body, key, b, count)?),
        "placed_image" => Parsed::PlacedImage(typed(body, key, b, count)?),
        other => return Err(FileError::ChunkKind { key: key.to_string(), kind: other.to_string() }),
    })
}

/// The document a chunk set describes, from its chunks as stored (key, hash, flag, stored body):
/// each is decompressed, checked against its hash and parsed in parallel (rayon, one task per
/// chunk; the results keep the chunks' order), then merged. Neither indexed nor checked yet.
///
/// # Errors
/// As [`assemble`], or a chunk that does not decompress or match its hash.
pub(crate) fn assemble_stored(set: &ChunkSet, stored: Vec<(String, Hash, u8, Vec<u8>)>) -> Result<(DocumentParts, Option<ModelMeta>), FileError> {
    let parsed = stored
        .into_par_iter()
        .map(|(key, hash, flag, body)| {
            let body = super::pack::unpack(flag, &body)?;
            if chunk_hash(&body) != hash {
                return Err(FileError::ChunkMismatch(key));
            }
            parse_chunk(set, &key, &body)
        })
        .collect();
    merge_parsed(parsed)
}

/// The document a chunk set describes, from its chunks' uncompressed bodies (key, body).
///
/// # Semantics
/// Every object must be in exactly the chunk its key says (its page's chunk, its kind's bucket),
/// and the set must hold the project chunk. The document's derived index is not built here.
///
/// # Errors
/// A chunk that does not parse, an object in the wrong chunk or in two chunks, or a missing
/// project chunk.
pub fn assemble(set: &ChunkSet, bodies: Vec<(String, Vec<u8>)>) -> Result<(Document, Option<ModelMeta>), FileError> {
    let (parts, meta) = merge_parsed(bodies.iter().map(|(k, b)| parse_chunk(set, k, b)).collect())?;
    Ok((Document::from_parts(parts), meta))
}

fn merge_parsed(parsed: Vec<Result<Parsed, FileError>>) -> Result<(DocumentParts, Option<ModelMeta>), FileError> {
    let mut doc = DocumentParts::default();
    // The kinds a project has most of: each made into its map beside the others.
    let (mut items, mut representations, mut routes) = (Vec::new(), Vec::new(), Vec::new());
    let (mut devices, mut points, mut wires) = (Vec::new(), Vec::new(), Vec::new());
    let mut project = false;
    let mut meta = None;
    for p in parsed {
        match p? {
            Parsed::Meta(m) => meta = Some(m),
            Parsed::Library(id, l) => merge(&mut doc.libraries, BTreeMap::from([(id, *l)]), "library")?,
            Parsed::Project(p) => {
                doc.page_order = p.page_order;
                doc.settings = p.settings;
                doc.versions = p.versions;
                doc.display = p.display;
                doc.project = p.project;
                doc.device_links = p.device_links;
                doc.ignored = p.ignored;
                doc.bom_orders = p.bom_orders;
                doc.bom_groups = p.bom_groups;
                doc.bom_places = p.bom_places;
                doc.output_sets = p.output_sets;
                doc.reports = p.reports;
                doc.folders = p.folders;
                doc.folder_order = p.folder_order;
                doc.standard = p.standard;
                doc.styles = p.styles;
                project = true;
            }
            Parsed::Page(id, p) => {
                if doc.pages.insert(id, p.page).is_some() {
                    return Err(FileError::InTwoChunks { what: "page", id: id.to_string() });
                }
                items.push(p.items);
                representations.push(p.representations);
                routes.push(p.routes);
            }
            Parsed::Layer(m) => merge(&mut doc.layers, m, "layer")?,
            Parsed::Device(m) => devices.push(m),
            Parsed::ConnectionPoint(m) => points.push(m),
            Parsed::Wire(m) => wires.push(m),
            Parsed::Cable(m) => merge(&mut doc.cables, m, "cable")?,
            Parsed::Definition(m) => merge(&mut doc.definitions, m, "definition")?,
            Parsed::Aid(m) => merge(&mut doc.aids, m, "aid")?,
            Parsed::LoosePart(m) => merge(&mut doc.loose_parts, m, "loose part")?,
            Parsed::Enclosure(m) => merge(&mut doc.enclosures, m, "enclosure")?,
            Parsed::PanelItem(m) => merge(&mut doc.panel_items, m, "panel item")?,
            Parsed::Underlay(m) => merge(&mut doc.underlays, m, "underlay")?,
            Parsed::Image(m) => merge(&mut doc.images, m, "image")?,
            Parsed::Attachment(m) => merge(&mut doc.attachments, m, "attachment")?,
            Parsed::PlacedImage(m) => merge(&mut doc.placed_images, m, "placed_image")?,
        }
    }
    if !project {
        return Err(FileError::NoProjectChunk);
    }
    let ((items, representations), ((routes, wires), (devices, points))) = rayon::join(
        || rayon::join(|| union(items, "item"), || union(representations, "representation")),
        || {
            rayon::join(
                || rayon::join(|| union(routes, "route"), || union(wires, "wire")),
                || rayon::join(|| union(devices, "device"), || union(points, "connection_point")),
            )
        },
    );
    (doc.items, doc.representations, doc.routes) = (items?, representations?, routes?);
    (doc.devices, doc.connection_points, doc.wires) = (devices?, points?, wires?);
    // Every page in the order has its chunk, and every chunk's page is in the order.
    let ordered: BTreeSet<PageId> = doc.page_order.iter().copied().collect();
    let chunked: BTreeSet<PageId> = doc.pages.keys().copied().collect();
    if ordered != chunked || ordered.len() != doc.page_order.len() {
        return Err(FileError::PageOrder);
    }
    Ok((doc, meta))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn bucket_counts_are_powers_of_two_and_buckets_are_stable() {
        assert_eq!(bucket_count(0), 1);
        assert_eq!(bucket_count(1_024), 1);
        assert_eq!(bucket_count(1_025), 2);
        assert_eq!(bucket_count(25_000), 32);
        for id in [0u128, 1, u128::MAX, 0x1234_5678_9abc_def0_1122_3344_5566_7788] {
            assert_eq!(bucket(id, 1), 0);
            assert!(bucket(id, 32) < 32);
            assert_eq!(bucket(id, 32), bucket(id, 32));
        }
        // Sequential IDs spread over the buckets.
        let mut counts = [0u32; 8];
        for id in 0..8_000u128 {
            counts[bucket(1_000_000 + id, 8) as usize] += 1;
        }
        assert!(counts.iter().all(|c| (800..1_200).contains(c)), "{counts:?}");
        // The function is part of the format: fixed values.
        assert_eq!(mix(0), 0xE220_A839_7B1D_CDAF);
        assert_eq!(mix(1), 0x910A_2DEC_8902_5CC1);
    }

    #[test]
    fn one_insert_rewrites_one_chunk() {
        use ecad_model::{Device, DeviceId, Document, Op};
        let mut doc = Document::default();
        for i in 0..5_000u128 {
            ecad_model::Op::CreateDevice { id: DeviceId(0x1000 + i * 7), device: Device::default() }.apply(&mut doc).unwrap();
        }
        let meta = ModelMeta::default();
        let (set, _) = build_full(&doc, &meta).unwrap();
        assert_eq!(set.buckets.get("device"), Some(&8));
        let add = Op::CreateDevice { id: DeviceId(0x9_9999), device: Device::default() };
        add.apply(&mut doc).unwrap();
        let mut dirty = Dirty::default();
        dirty.add_ops(std::slice::from_ref(&add));
        let (next, new) = build_incremental(&doc, &set, &dirty, &meta).unwrap();
        assert_eq!(new.len(), 1, "one chunk written");
        let changed: Vec<_> = next.chunks.iter().filter(|(k, h)| set.chunks.get(*k) != Some(*h)).map(|(k, _)| k).collect();
        assert_eq!(changed, vec![&model_key("device", bucket(0x9_9999, 8))]);
        // The same set as building everything again.
        assert_eq!(next, build_full(&doc, &meta).unwrap().0);
    }

    #[test]
    fn an_object_held_by_two_pages_is_damage() {
        let page = |ids: &[u128]| ids.iter().map(|i| (LayerId(*i), *i)).collect::<BTreeMap<_, _>>();
        let whole = union(vec![page(&[1, 7]), page(&[4])], "item").unwrap();
        assert_eq!(whole.into_values().collect::<Vec<_>>(), [1, 4, 7]);
        assert!(matches!(union(vec![page(&[1, 7]), page(&[4]), page(&[7])], "item"), Err(FileError::InTwoChunks { .. })));
    }
}
