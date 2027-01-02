//! Reverse indexes over the document: who refers to an object.
//!
//! The document stores references one way (a conductor names its terminals, a cable names its
//! conductors). Live editing and the scoped invariant check ([`crate::document::invariant`]) need the other
//! direction without scanning every object. [`Index`] holds it.
//!
//! # Semantics
//! - The index is derived data: it is never serialised, and [`Index::build`] recomputes it from
//!   the stored objects. Two documents with the same objects have equal indexes.
//! - [`crate::document::op::Op::apply`] keeps it up to date, so it holds for every state an op sequence
//!   reaches, including states inside a transaction that break invariants (a reference to a
//!   missing object is still indexed under that object's ID).
//! - Entries count references, so a cable that lists a conductor twice (refused at the end of a
//!   transaction, but reachable in between) stays indexed until both entries are gone. Empty
//!   entries are removed, so an incrementally kept index equals a rebuilt one.
//! - The maps can be changed directly only inside this crate, and the code that does so (building a
//!   document from its parts, a merge's working copy) rebuilds the index; the full check in verify
//!   mode reports a stale one. A document outside this crate is always indexed.
//!
//! This module holds no invariant logic and no I/O.

use std::collections::BTreeMap;

use crate::document::op::ObjectRef;
use crate::naming::id::{
    CableId, ConnectionPointId, DefinitionId, DeviceId, FolderId, ItemId, LayerId, LinkId, NetId, PageId, RepresentationId, RouteId, WireId,
};
use crate::objects::styles::terminal::TERMINAL_TYPE_KEY;
use crate::{Cable, ConnectionPoint, Core, Device, Document, End, Folder, Item, ItemKind, Page, Representation, Subject, Wire};

/// Whether a reference is being added or removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delta {
    Add,
    Remove,
}

/// `key → referrer → number of references`.
type Multi<K, V> = BTreeMap<K, BTreeMap<V, u32>>;

fn bump<K: Ord, V: Ord>(map: &mut Multi<K, V>, key: K, value: V, delta: Delta) {
    match delta {
        Delta::Add => {
            let n = map.entry(key).or_default().entry(value).or_insert(0);
            *n = n.saturating_add(1);
        }
        Delta::Remove => {
            let Some(inner) = map.get_mut(&key) else { return };
            if let Some(n) = inner.get_mut(&value) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    inner.remove(&value);
                }
            }
            if inner.is_empty() {
                map.remove(&key);
            }
        }
    }
}

/// The referrers of `key`, in ID order.
pub(crate) fn referrers<'a, K: Ord, V: Copy + 'a>(map: &'a Multi<K, V>, key: &K) -> impl Iterator<Item = V> + use<'a, K, V> {
    map.get(key).into_iter().flat_map(|inner| inner.keys().copied())
}

/// The reverse indexes.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Index {
    /// Terminal → conductor ends attached to it.
    pub(crate) connection_point_ends: Multi<ConnectionPointId, (WireId, End)>,
    /// Wire → cables listing it.
    pub(crate) conductor_cables: Multi<WireId, CableId>,
    /// Route → the cables with a core on it (a line with no wire yet).
    pub(crate) route_cables: Multi<RouteId, CableId>,
    /// The cables with a core on a wire that runs along the line.
    pub(crate) line_cables: Multi<RouteId, CableId>,
    /// A cable reference's named point → the cable whose core lists it, and that core's place among its cores.
    pub(crate) cable_points: Multi<ConnectionPointId, (CableId, usize)>,
    /// Device → its terminals.
    pub(crate) component_connection_points: Multi<crate::ConnectionPointOwner, ConnectionPointId>,
    /// A position of a device (its label) → the level and side points there: keys no symbol lists, whose joins
    /// inside the device are by label ([`crate::connectivity::bridged`]).
    pub(crate) position_points: Multi<(crate::ConnectionPointOwner, Option<crate::document::doc::device::PointLabel>), ConnectionPointId>,
    /// PLC node → the slots naming it.
    pub(crate) node_slots: Multi<DeviceId, (u16, DeviceId)>,
    /// PLC CPU → the nodes whose coupler names it.
    pub(crate) cpu_nodes: Multi<DeviceId, DeviceId>,
    /// Manufacturer Part No of a PLC part, in small letters → the records of it, the standard's before the project's.
    pub(crate) plc_parts: Multi<String, (crate::StyleLayer, crate::StyleRef)>,
    /// Manufacturer Part No, in small letters → the records of the parts that the project took from a library.
    pub(crate) kept_parts: Multi<String, crate::StyleRef>,
    /// Manufacturer Part No, in small letters → the devices whose main part has it.
    pub(crate) part_devices: Multi<String, DeviceId>,
    /// Network and address → the connections there: the device and its place in the device's list.
    pub(crate) network_places: Multi<crate::objects::network::NetworkPlace, (DeviceId, usize)>,
    /// A device's network port ([`crate::objects::network::port_key`]) → the cables with an end at it.
    pub(crate) port_cables: Multi<(DeviceId, String), CableId>,
    /// Device → its sub-parts.
    pub(crate) sub_parts: Multi<DeviceId, DeviceId>,
    /// Device → the links naming it.
    pub(crate) device_links: Multi<DeviceId, LinkId>,
    /// Busbar → the wires that are its runs.
    pub(crate) busbar_runs: Multi<DeviceId, WireId>,
    /// Subject → representations depicting it.
    pub(crate) subject_reps: Multi<Subject, RepresentationId>,
    /// Page → representations on it.
    pub(crate) page_reps: Multi<PageId, RepresentationId>,
    /// Item → representations listing it.
    pub(crate) item_reps: Multi<ItemId, RepresentationId>,
    /// Terminal → representations giving it a connection point.
    pub(crate) connection_point_reps: Multi<ConnectionPointId, RepresentationId>,
    /// Page → items on it.
    pub(crate) page_items: Multi<PageId, ItemId>,
    /// Layer → items using it.
    pub(crate) layer_items: Multi<LayerId, ItemId>,
    /// Definition → symbol-instance items placing it.
    pub(crate) definition_items: Multi<DefinitionId, ItemId>,
    /// Definition → components using it.
    pub(crate) definition_components: Multi<DefinitionId, DeviceId>,
    /// Tag key ([`crate::naming::tag::Key`]: the tag's key and whether it is provisional) → components
    /// holding it.
    pub(crate) tags: Multi<crate::naming::tag::Key, DeviceId>,
    /// Tag key → cables whose `tag` property has it (devices and cables share one tag
    /// namespace).
    pub(crate) cable_tags: Multi<crate::naming::tag::Key, CableId>,
    /// Continuation name key ([`crate::connectivity::name_key`]) → continuation components with
    /// that name.
    pub(crate) continuations: Multi<String, crate::naming::id::AidId>,
    /// Device → its outlines.
    pub(crate) outlines: Multi<DeviceId, crate::naming::id::AidId>,
    /// PLC node → its overviews.
    pub(crate) overviews: Multi<DeviceId, crate::naming::id::AidId>,
    /// Device → its single-line symbols.
    pub(crate) single_line_symbols: Multi<DeviceId, crate::naming::id::AidId>,
    /// Cable → the single-line lines that stand for it.
    pub(crate) single_line_cables: Multi<CableId, crate::naming::id::AidId>,
    /// Single-line symbol or busbar → the lines that end on it.
    pub(crate) single_line_ends: Multi<crate::naming::id::AidId, crate::naming::id::AidId>,
    /// Folder → pages whose `folder` property names it.
    pub(crate) folder_pages: Multi<FolderId, PageId>,
    /// Folder → folders whose parent it is.
    pub(crate) folder_children: Multi<FolderId, FolderId>,
    /// (stored style ID, choice key) → objects whose own property chooses it (the explicit users
    /// of a style), for the keys [`crate::objects::styles::is_choice_key`]
    /// names.
    pub(crate) style_users: Multi<(String, String), ObjectRef>,
    /// Page → routes drawn on it.
    pub(crate) page_routes: Multi<PageId, RouteId>,
    /// Terminal → routes landing on it.
    pub(crate) connection_point_routes: Multi<ConnectionPointId, RouteId>,
    /// Route → routes landing on its middle (a T).
    pub(crate) route_tees: Multi<RouteId, RouteId>,
    /// Net → its wires.
    pub(crate) net_wires: Multi<NetId, WireId>,
    /// What the project's libraries say otherwise than the program's.
    pub(crate) said: crate::registry::layers::Kept,
    /// The pictures of placed symbols that draw themselves ([`crate::document::pictures`]).
    pub(crate) pictures: crate::document::pictures::Pictures,
    /// What a reader made of the project's terminal types.
    pub(crate) terminal_types: crate::objects::styles::terminal::KeptTypes,
}

impl Index {
    /// The index of `doc`, computed from its stored objects.
    pub(crate) fn build(doc: &Document) -> Self {
        // Items and representations are most of a large project, and fill maps of their own: they
        // are indexed side by side with the rest (rayon; opening a version 2 snapshot builds the
        // whole index).
        let items = || {
            let mut ix = Index::default();
            for (id, item) in &doc.items {
                ix.item(*id, item, Delta::Add);
            }
            ix
        };
        let reps = || {
            let mut ix = Index::default();
            for (id, r) in &doc.representations {
                ix.representation(*id, r, Delta::Add);
            }
            ix
        };
        let rest = || {
            let mut ix = Index::default();
            ix.add_rest(doc);
            ix
        };
        let (a, (b, mut ix)) = rayon::join(items, || rayon::join(reps, rest));
        ix.page_items = a.page_items;
        ix.layer_items = a.layer_items;
        ix.definition_items = a.definition_items;
        ix.subject_reps = b.subject_reps;
        ix.page_reps = b.page_reps;
        ix.item_reps = b.item_reps;
        ix.connection_point_reps = b.connection_point_reps;
        ix.pictures = crate::document::pictures::Pictures::build(doc, &ix);
        ix
    }

    /// The index built on one thread, every object into one index: what [`Index::build`]'s
    /// threads must equal (a test compares them).
    pub(crate) fn build_serial(doc: &Document) -> Self {
        let mut ix = Index::default();
        for (id, item) in &doc.items {
            ix.item(*id, item, Delta::Add);
        }
        for (id, r) in &doc.representations {
            ix.representation(*id, r, Delta::Add);
        }
        ix.add_rest(doc);
        ix.pictures = crate::document::pictures::Pictures::build(doc, &ix);
        ix
    }

    /// Everything but items and representations.
    fn add_rest(&mut self, doc: &Document) {
        let rest = self;
        for (id, c) in &doc.devices {
            rest.device(*id, c, Delta::Add);
        }
        for (id, t) in &doc.connection_points {
            rest.connection_point(*id, t, Delta::Add);
        }
        for (id, a) in &doc.aids {
            rest.aid(*id, a, Delta::Add);
        }
        for (id, c) in &doc.wires {
            rest.conductor(*id, c, Delta::Add);
        }
        for (id, c) in &doc.cables {
            rest.cable(*id, c, Delta::Add);
        }
        for (id, p) in &doc.pages {
            rest.page(*id, p, Delta::Add);
        }
        for (id, f) in &doc.folders {
            rest.folder(*id, f, Delta::Add);
        }
        for (id, r) in &doc.routes {
            rest.route(*id, r, Delta::Add);
        }
        for (id, l) in &doc.device_links {
            rest.device_link(*id, l, Delta::Add);
        }
        rest.company(doc.company(), Delta::Add);
        for of in [crate::StyleCatalogue::PlcPart, crate::StyleCatalogue::Part] {
            for (id, r) in doc.styles.get(&of).into_iter().flatten() {
                rest.style(crate::StyleLayer::Project, id, r, Delta::Add);
            }
        }
    }

    /// The PLC parts that the company's layer `copy` has.
    pub(crate) fn company(&mut self, copy: Option<&crate::objects::library::LayerCopy>, delta: Delta) {
        for (id, r) in copy.and_then(|c| c.styles.get(&crate::StyleCatalogue::PlcPart)).into_iter().flatten() {
            self.style(crate::StyleLayer::Standard, id, r, delta);
        }
    }

    pub(crate) fn route(&mut self, id: RouteId, r: &crate::objects::route::Route, delta: Delta) {
        bump(&mut self.page_routes, r.page, id, delta);
        for e in r.ends {
            match e {
                crate::objects::route::RouteEnd::Point(t) => bump(&mut self.connection_point_routes, t, id, delta),
                crate::objects::route::RouteEnd::On { route, .. } => bump(&mut self.route_tees, route, id, delta),
                crate::objects::route::RouteEnd::Free => {}
            }
        }
    }

    pub(crate) fn page(&mut self, id: PageId, p: &Page, delta: Delta) {
        if let Some(f) = p.folder {
            bump(&mut self.folder_pages, f, id, delta);
        }
        if let Some(t) = &p.page_type {
            self.style_choice(ObjectRef::Page(id), crate::document::sheet::PAGE_TYPE_KEY, &t.to_string(), delta);
        }
        self.style_choices(ObjectRef::Page(id), &p.display, delta);
    }

    /// Every style choice among `props`.
    fn style_choices(&mut self, object: ObjectRef, props: &crate::Properties, delta: Delta) {
        for (k, v) in props.iter().filter(|(k, _)| crate::objects::styles::is_choice_key(k)) {
            self.style_choice(object, k, v, delta);
        }
    }

    /// `object`'s style choice `key` = `value` is added or removed.
    pub(crate) fn style_choice(&mut self, object: ObjectRef, key: &str, value: &str, delta: Delta) {
        if crate::objects::styles::is_choice_key(key) {
            bump(&mut self.style_users, (value.trim().to_string(), key.to_string()), object, delta);
        }
    }

    pub(crate) fn folder(&mut self, id: FolderId, f: &Folder, delta: Delta) {
        if let Some(parent) = f.parent {
            bump(&mut self.folder_children, parent, id, delta);
        }
    }

    pub(crate) fn item(&mut self, id: ItemId, item: &Item, delta: Delta) {
        bump(&mut self.page_items, item.page, id, delta);
        bump(&mut self.layer_items, item.style.layer, id, delta);
        if let ItemKind::Symbol(s) = &item.kind {
            bump(&mut self.definition_items, s.definition, id, delta);
        }
    }

    pub(crate) fn device(&mut self, id: DeviceId, c: &Device, delta: Delta) {
        if let Some(d) = c.definition {
            bump(&mut self.definition_components, d, id, delta);
        }
        if let crate::DeviceType::PlcSlot(m) = &c.device_type
            && let Some(r) = m.node
        {
            bump(&mut self.node_slots, r, (m.slot_number.unwrap_or(u16::MAX), id), delta);
        }
        if let crate::DeviceType::PlcNode(s) = &c.device_type
            && let Some(cpu) = s.cpu
        {
            bump(&mut self.cpu_nodes, cpu, id, delta);
        }
        for (n, x) in c.network_connections.iter().enumerate() {
            bump(&mut self.network_places, x.place(), (id, n), delta);
        }
        if let Some(p) = &c.part_of {
            bump(&mut self.sub_parts, p.device, id, delta);
        }
        if let Some(k) = c.tag_key() {
            bump(&mut self.tags, k, id, delta);
        }
        if let Some(no) = c.manufacturer_part_no() {
            bump(&mut self.part_devices, no.trim().to_lowercase(), id, delta);
        }
        // The listed part types of its accessories are used by it.
        for t in c.accessories.iter().filter_map(crate::objects::parts::Accessory::listed_type) {
            bump(&mut self.style_users, (t.text(), crate::objects::parts::PART_TYPE_KEY.to_string()), ObjectRef::Device(id), delta);
        }
        for t in c.device_type.as_strip().into_iter().flat_map(|s| s.types()) {
            bump(&mut self.style_users, (t.style().text(), TERMINAL_TYPE_KEY.to_string()), ObjectRef::Device(id), delta);
        }
        self.style_choices(ObjectRef::Device(id), &c.properties, delta);
    }

    /// A style record: only a part is looked up by its name.
    pub(crate) fn style(&mut self, layer: crate::StyleLayer, id: &crate::StyleRef, r: &crate::objects::styles::StyleRecord, delta: Delta) {
        if r.body.plc_part().is_some() {
            bump(&mut self.plc_parts, r.name_str().to_lowercase(), (layer, id.clone()), delta);
        }
        if layer == crate::StyleLayer::Project && r.body.part().is_some() {
            bump(&mut self.kept_parts, r.name_str().to_lowercase(), id.clone(), delta);
        }
    }

    pub(crate) fn device_link(&mut self, id: LinkId, l: &crate::objects::user::DeviceLink, delta: Delta) {
        for d in [l.a, l.b] {
            bump(&mut self.device_links, d, id, delta);
        }
    }

    /// A drawing aid is added or removed: a continuation's name key, an outline's device, an overview's node,
    /// what a single-line page names.
    pub(crate) fn aid(&mut self, id: crate::naming::id::AidId, aid: &crate::objects::aid::Aid, delta: Delta) {
        if let Some(k) = crate::connectivity::continuation_key(aid) {
            bump(&mut self.continuations, k, id, delta);
        }
        if let Some(o) = aid.as_outline() {
            bump(&mut self.outlines, o.device, id, delta);
        }
        if let Some(node) = aid.as_overview() {
            bump(&mut self.overviews, node, id, delta);
        }
        let Some(s) = aid.as_single_line() else { return };
        if let Some(device) = s.device() {
            bump(&mut self.single_line_symbols, device, id, delta);
        }
        if let Some(line) = s.as_line() {
            if let Some(cable) = line.cable {
                bump(&mut self.single_line_cables, cable, id, delta);
            }
            for e in &line.ends {
                bump(&mut self.single_line_ends, e.on(), id, delta);
            }
        }
    }

    pub(crate) fn connection_point(&mut self, id: ConnectionPointId, t: &ConnectionPoint, delta: Delta) {
        bump(&mut self.component_connection_points, t.owner, id, delta);
        if t.key.as_ref().is_some_and(|k| k.as_def().is_none()) {
            bump(&mut self.position_points, (t.owner, t.label.clone()), id, delta);
        }
    }

    pub(crate) fn representation(&mut self, id: RepresentationId, r: &Representation, delta: Delta) {
        bump(&mut self.subject_reps, r.subject, id, delta);
        bump(&mut self.page_reps, r.page, id, delta);
        for item in &r.items {
            bump(&mut self.item_reps, *item, id, delta);
        }
        for t in r.connection_points.keys() {
            bump(&mut self.connection_point_reps, *t, id, delta);
        }
    }

    pub(crate) fn conductor(&mut self, id: WireId, c: &Wire, delta: Delta) {
        for end in End::BOTH {
            bump(&mut self.connection_point_ends, c.end(end), (id, end), delta);
        }
        bump(&mut self.net_wires, c.net, id, delta);
        if let Some(bar) = c.busbar {
            bump(&mut self.busbar_runs, bar, id, delta);
        }
        if let Some(t) = &c.wire_type {
            self.style_choice(ObjectRef::Wire(id), crate::connectivity::wiring::WIRE_TYPE, &t.text(), delta);
        }
        self.style_choices(ObjectRef::Wire(id), &c.display, delta);
    }

    pub(crate) fn cable(&mut self, id: CableId, c: &Cable, delta: Delta) {
        for (i, m) in c.cores.iter().enumerate() {
            self.cable_member(id, i, m, delta);
        }
        if let Some(k) = c.tag_key() {
            bump(&mut self.cable_tags, k, id, delta);
        }
        // A cable's type is a style user, though no registry level chooses one.
        if let Some(t) = &c.cable_type {
            bump(&mut self.style_users, (t.text(), crate::document::doc::cable::CABLE_TYPE_KEY.to_string()), ObjectRef::Cable(id), delta);
        }
        for p in [&c.ends.from.port, &c.ends.to.port].into_iter().flatten() {
            bump(&mut self.port_cables, (p.device, p.key()), id, delta);
        }
        // So are the gland types picked on its ends.
        for t in c.ends.picked_glands() {
            bump(&mut self.style_users, (t.text(), crate::document::doc::cable::GLAND_KEY.to_string()), ObjectRef::Cable(id), delta);
        }
        self.style_choices(ObjectRef::Cable(id), &c.properties, delta);
    }

    fn cable_member(&mut self, id: CableId, at: usize, m: &Core, delta: Delta) {
        if let Some(w) = m.wire() {
            bump(&mut self.conductor_cables, w, id, delta);
        }
        if let Some(r) = m.route() {
            bump(&mut self.route_cables, r, id, delta);
        }
        if let Some(r) = m.line {
            bump(&mut self.line_cables, r, id, delta);
        }
        for t in &m.through {
            bump(&mut self.cable_points, *t, (id, at), delta);
        }
    }

    /// How many times representations list `item`, in total (an item may be listed once).
    pub(crate) fn item_listings(&self, item: ItemId) -> u32 {
        self.item_reps.get(&item).map_or(0, |inner| inner.values().fold(0u32, |a, n| a.saturating_add(*n)))
    }
}
