//! The load tree's view (`PowerView`): the kept [`LoadTree`], built with the Checks list (whose Power
//! and Heat rows read it) and then kept from each commit's effects.
//!
//! # Update map
//! Kept per source: its walk from its outputs, and the connection points of the nets it walked.
//! Before the commit, on the state before, and after it, on the state after, each effect notes what
//! it reaches ([`PowerScope`]):
//!
//! | Effect | What the tree does |
//! | --- | --- |
//! | A wire made, removed, re-ended or given another potential; a route; a connection point made, removed or given another role; a continuation; a jumper bar | Re-walk the sources that walked a net of a touched point, and the sources of the devices owning a touched point |
//! | A device made or removed; its type, protection kind, operator, PLC station, connector or strip, or whether it has a supply current, changed; its definition switched; one of its symbols drawn, removed, drawing other points or given another definition | Its sources found again and walked, and the sources that walked its points re-walked |
//! | A symbol definition changed; the potentials table's names or kinds; a wire type | The whole tree again |
//! | A potential's fed by | The potentials attached through again; no re-walk |
//! | A device's datasheet values, rating or location; an enclosure; a `heattransfer` entry; `power.groups`; a registry key | Nothing: the sums are worked out again from the kept tree |
//! | Anything else | Nothing |
//!
//! After any re-walk the potentials attached through are worked out again. After every commit the
//! current through each net ([`PowerView::loads`]) is worked out again from the kept tree, as the
//! sums are. The outcome is empty: the rating results and the Checks list, the next stages, read the
//! tree and the currents. Until first show the view is not kept and notes
//! nothing.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::{AreaSet, Effect};
use ecad_model::document::view::{DerivedView, NoteCx, Outcome, ViewScope};
use ecad_model::objects::devices::{Operator, PowerSupply, ProtectionKind};
use ecad_model::{ConnectionPointId, Device, DeviceId, DeviceType, Document, Node, ObjectRef, Subject};

use super::load::NetLoads;
use super::load_tree::{self, LoadTree, SourceKey, SourceType, Walk};
use crate::views::Inputs;

/// The kept load tree.
#[derive(Debug, Default)]
pub struct PowerView {
    /// Each source's walk from its outputs, before any potential is attached through.
    base: BTreeMap<SourceKey, (SourceType, Walk)>,
    /// The connection points of the nets each source walked.
    points_of: BTreeMap<SourceKey, Vec<ConnectionPointId>>,
    /// The sources that walked a net with this point.
    by_point: BTreeMap<ConnectionPointId, BTreeSet<SourceKey>>,
    /// The tree as read: the walks with the potentials attached through.
    tree: LoadTree,
    /// The current through each net, for wire and cable ratings: worked out again after every
    /// commit, as the sums are.
    loads: std::sync::Arc<NetLoads>,
    /// Sources walked again by the last update.
    rewalked: usize,
}

impl PowerView {
    /// The whole tree, from scratch (first show).
    pub fn build(doc: &Document) -> Self {
        let mut v = PowerView::default();
        for (key, ty) in load_tree::sources(doc) {
            v.walk(doc, key, ty);
        }
        v.attach(doc);
        v.loads = std::sync::Arc::new(NetLoads::of(doc, &v.tree));
        v
    }

    /// The current through each net from the kept tree.
    pub fn loads(&self) -> &std::sync::Arc<NetLoads> {
        &self.loads
    }

    /// The kept tree.
    pub fn tree(&self) -> &LoadTree {
        &self.tree
    }

    /// How many sources the last update walked again (every one after a whole rebuild).
    pub fn rewalked(&self) -> usize {
        self.rewalked
    }

    /// The end of the Before phase: the view was kept then.
    pub fn close_before(&self, scope: &mut PowerScope) {
        scope.begun = true;
    }

    /// Walk source `key` from its outputs and index the points of the nets it walked.
    fn walk(&mut self, doc: &Document, key: SourceKey, ty: SourceType) {
        self.forget(&key);
        let walk = load_tree::walk_source(doc, &key, ty);
        let conn = doc.connectivity();
        let points: Vec<ConnectionPointId> =
            walk.nets.iter().filter_map(|n| conn.net(*n)).flat_map(|net| net.connection_points.iter().copied()).collect();
        for p in &points {
            self.by_point.entry(*p).or_default().insert(key.clone());
        }
        self.points_of.insert(key.clone(), points);
        self.base.insert(key, (ty, walk));
        self.rewalked += 1;
    }

    /// Drop source `key`'s walk and its points from the index.
    fn forget(&mut self, key: &SourceKey) {
        self.base.remove(key);
        for p in self.points_of.remove(key).unwrap_or_default() {
            if let Some(set) = self.by_point.get_mut(&p) {
                set.remove(key);
                if set.is_empty() {
                    self.by_point.remove(&p);
                }
            }
        }
    }

    /// The kept sources of device `c`.
    fn keys_of(&self, c: DeviceId) -> Vec<SourceKey> {
        self.base.range(SourceKey { device: c, output: None }..).take_while(|(k, _)| k.device == c).map(|(k, _)| k.clone()).collect()
    }

    /// The tree as read: the walks, then the potentials attached through.
    fn attach(&mut self, doc: &Document) {
        let mut tree = LoadTree { sources: self.base.clone(), unfed: BTreeMap::new() };
        load_tree::attach_through(doc, &mut tree);
        self.tree = tree;
    }

    fn update_with(&mut self, doc: &Document, scope: PowerScope) {
        self.rewalked = 0;
        if scope.all {
            *self = PowerView::build(doc);
            return;
        }
        let mut dirty: BTreeSet<SourceKey> = BTreeSet::new();
        for p in &scope.points {
            dirty.extend(self.by_point.get(p).into_iter().flatten().cloned());
        }
        for c in &scope.owners {
            dirty.extend(self.keys_of(*c));
        }
        // A changed device: its sources as they are now.
        for c in &scope.devices {
            let now = load_tree::device_sources(doc, *c);
            for k in self.keys_of(*c) {
                if !now.iter().any(|(n, _)| *n == k) {
                    self.forget(&k);
                    dirty.remove(&k);
                }
            }
            for (k, ty) in now {
                dirty.remove(&k);
                self.walk(doc, k, ty);
            }
        }
        for k in dirty {
            match self.base.get(&k).map(|(ty, _)| *ty) {
                Some(ty) => self.walk(doc, k, ty),
                None => self.forget(&k),
            }
        }
        if self.rewalked > 0 || scope.through || !scope.points.is_empty() || !scope.devices.is_empty() {
            self.attach(doc);
        }
    }
}

/// What a device's walk depends on: everything else on it changes only the sums.
#[derive(PartialEq)]
struct Shape<'a> {
    kind: std::mem::Discriminant<DeviceType>,
    protection: Option<(ProtectionKind, bool)>,
    operator: Option<std::mem::Discriminant<Operator>>,
    rack: Option<DeviceId>,
    mating: Option<bool>,
    strip: Option<&'a ecad_model::objects::devices::TerminalStrip>,
    supply: Option<std::mem::Discriminant<PowerSupply>>,
    supply_current: bool,
}

fn shape(d: &Device) -> Shape<'_> {
    use crate::devices::traits::Protects;
    let t = &d.device_type;
    Shape {
        kind: std::mem::discriminant(t),
        protection: if let DeviceType::Protection(p) = t { Some((p.kind(), p.overcurrent())) } else { None },
        operator: if let DeviceType::Switching(s) = t { Some(std::mem::discriminant(&s.operator)) } else { None },
        rack: if let DeviceType::PlcModule(m) = t { m.rack } else { None },
        mating: t.as_connector().map(|x| x.mating),
        strip: if let DeviceType::TerminalStrip(x) = t { Some(x) } else { None },
        supply: if let DeviceType::PowerSupply(p) = t { Some(std::mem::discriminant(p)) } else { None },
        supply_current: d.datasheet.power.usable().supply_current.is_some(),
    }
}

/// What a commit reaches of the tree: noted on both states.
#[derive(Debug, Default)]
pub struct PowerScope {
    /// Connection points of the nets touched.
    points: BTreeSet<ConnectionPointId>,
    /// Devices owning a point touched directly: their sources walk again.
    owners: BTreeSet<DeviceId>,
    /// Devices whose sources are found again.
    devices: BTreeSet<DeviceId>,
    /// The potentials attached through again.
    through: bool,
    /// The whole tree again.
    all: bool,
    /// The Before phase was closed ([`PowerView::close_before`]): the view was kept then.
    begun: bool,
}

impl PowerScope {
    /// Every point of the net of `node` in `doc`.
    fn net(&mut self, doc: &Document, node: Node) {
        let conn = doc.connectivity();
        if let Some(net) = conn.net_of(&node).and_then(|n| conn.net(n)) {
            self.points.extend(net.connection_points.iter().copied());
        }
    }

    /// Point `t` touched directly: its net, and its device's sources.
    fn point(&mut self, doc: &Document, t: ConnectionPointId) {
        self.net(doc, Node::ConnectionPoint(t));
        if let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) {
            self.owners.insert(c);
        }
    }

    /// Device `c` changed in what its walk depends on.
    fn device(&mut self, doc: &Document, c: DeviceId) {
        self.devices.insert(c);
        for (t, _) in doc.connection_points_of(c) {
            self.net(doc, Node::ConnectionPoint(t));
        }
        // A PLC card is a load of its station's backplane.
        if let Some(DeviceType::PlcModule(m)) = doc.devices().get(&c).map(|d| &d.device_type)
            && let Some(rack) = m.rack
        {
            self.devices.insert(rack);
        }
    }

    /// Add what one effect reaches, looked up in `doc` (call once on the state before, once after).
    pub fn note(&mut self, doc: &Document, effect: &Effect<'_>) {
        if self.all {
            return;
        }
        match effect {
            // Its number, size or colours: no net changes.
            Effect::Wire { before: Some(b), after: Some(a), .. } if b.ends == a.ends && b.potential == a.potential && b.wire_type == a.wire_type => {}
            Effect::Wire { id, before, after } => {
                self.net(doc, Node::Wire(*id));
                for t in before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()) {
                    self.point(doc, *t);
                }
            }
            Effect::Prop { object: ObjectRef::Wire(c), .. } => self.net(doc, Node::Wire(*c)),
            Effect::Route { id, before, after } => {
                self.net(doc, Node::Route(*id));
                for t in before.iter().chain(after.iter()).flat_map(|r| crate::checks::cables::route_points(doc, r)) {
                    self.point(doc, t);
                }
            }
            Effect::ConnectionPoint { id, before, after } => {
                self.point(doc, *id);
                for c in before.iter().chain(after.iter()).filter_map(|t| t.device()) {
                    self.device(doc, c);
                }
            }
            Effect::DeviceDefinition { id, .. } => self.device(doc, *id),
            Effect::Device { id, before: Some(b), after: Some(a) } => {
                if shape(b) != shape(a) {
                    self.device(doc, *id);
                    if let DeviceType::PlcModule(m) = &b.device_type
                        && let Some(rack) = m.rack
                    {
                        self.devices.insert(rack);
                    }
                }
            }
            Effect::Device { id, .. } => self.device(doc, *id),
            Effect::Rep { before, after, .. } => {
                let same = matches!((before, after), (Some(b), Some(a))
                    if b.subject == a.subject && b.role == a.role && b.connection_points.keys().eq(a.connection_points.keys()));
                if !same {
                    for r in before.iter().chain(after.iter()) {
                        if let Subject::Device(c) = r.subject {
                            self.device(doc, c);
                        }
                    }
                }
            }
            Effect::Aid { id, before, after } => {
                for n in before.iter().chain(after.iter()).filter_map(|a| a.continuation_name()) {
                    self.net(doc, Node::Name(ecad_model::connectivity::name_key(n.as_str())));
                }
                if before.is_none() || after.is_none() {
                    for (t, _) in doc.connection_points_of(*id) {
                        self.point(doc, t);
                    }
                }
            }
            Effect::Prop { object: ObjectRef::Device(c), key, .. } => {
                if ecad_model::naming::keys::area_of(key.raw) == ecad_model::naming::keys::Area::JumperBar {
                    for (t, _) in doc.connection_points_of(*c) {
                        self.point(doc, t);
                    }
                }
            }
            Effect::DeviceLink { .. } => {}
            // A symbol given another definition can change what its device's points are (a plain
            // terminal block to a fuse): re-walk through them. A move or a new item changes nothing.
            Effect::Item { id, before: Some(b), after: Some(a) } => {
                let def = |i: &ecad_model::Item| match &i.kind {
                    ecad_model::ItemKind::Symbol(s) => Some(s.definition),
                    _ => None,
                };
                if def(b) != def(a)
                    && let Some((_, r)) = doc.representation_of_item(*id)
                    && let ecad_model::Subject::Device(c) = r.subject
                {
                    self.device(doc, c);
                }
            }
            Effect::Definition { .. } => self.all = true,
            Effect::Style { catalogue, .. } => self.all |= *catalogue == crate::styles::wire::CATALOGUE.catalogue,
            Effect::Settings { before, after } => {
                let (b, a) = (&before.wiring.potentials, &after.wiring.potentials);
                if b != a {
                    let walked = |p: &ecad_model::connectivity::wiring::PotentialDef| (p.name.clone(), p.kind);
                    if b.len() != a.len() || b.iter().map(walked).ne(a.iter().map(walked)) {
                        self.all = true;
                    } else {
                        self.through |= b.iter().map(|p| p.fed_by).ne(a.iter().map(|p| p.fed_by));
                    }
                }
            }
            Effect::Prop { .. }
            | Effect::Page { .. }
            | Effect::Layer { .. }
            | Effect::Item { .. }
            | Effect::Cable { .. }
            | Effect::Version { .. }
            | Effect::Folder { .. }
            | Effect::Standard { .. }
            | Effect::Project { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. } => {}
        }
    }
}

impl ViewScope for PowerScope {
    fn is_empty(&self) -> bool {
        !self.begun
    }

    fn is_all(&self) -> bool {
        self.all
    }
}

impl<'i> DerivedView<Inputs<'i>> for PowerView {
    type Scope = PowerScope;
    const NAME: &'static str = "power";
    const AREAS: AreaSet = AreaSet::ALL;

    fn note(&self, cx: &NoteCx<'_>, effect: &Effect<'_>, scope: &mut PowerScope) {
        scope.note(cx.doc, effect);
    }

    fn update(&mut self, doc: &Document, scope: PowerScope, _cx: &Inputs<'i>) -> Outcome {
        if scope.begun {
            self.update_with(doc, scope);
            let loads = NetLoads::of(doc, &self.tree);
            if loads != *self.loads {
                self.loads = std::sync::Arc::new(loads);
            }
        }
        Outcome::default()
    }

    fn verify(&self, doc: &Document, _cx: &Inputs<'i>) -> Option<String> {
        let fresh = load_tree::tree(doc);
        if fresh != self.tree {
            return Some("the kept load tree differs from one traced from scratch".to_string());
        }
        (NetLoads::of(doc, &fresh) != *self.loads).then(|| "the kept currents from Power differ from ones worked out from scratch".to_string())
    }
}
