//! The load tree's view (`PowerView`): the kept [`LoadTree`], built with the Checks list (whose Power
//! and Heat rows read it) and then kept from each commit's effects.
//!
//! # Update map
//! Kept per source: its walk from its outputs, and the connection points of the nets it walked, and of the net it is fed on
//! where it came back to it.
//! Before the commit, on the state before, and after it, on the state after, each effect notes what
//! it reaches ([`PowerScope`]):
//!
//! | Effect | What the tree does |
//! | --- | --- |
//! | A wire made, removed, re-ended or given another potential; a route; a connection point made, removed or given another role; a continuation; a jumper bar | Re-walk the sources that walked a net of a touched point, and the sources of the devices owning a touched point |
//! | A device made or removed; its type, protection kind, operator, PLC node, connector or strip, or whether it has a current drawn typed, changed; its definition switched; one of its symbols drawn, removed, drawing other points or given another definition | Its sources found again and walked, and the sources that walked its points re-walked |
//! | A symbol definition changed; the potentials table's names or kinds; a wire type | The whole tree again |
//! | A potential's fed by | The potentials attached through again; no re-walk |
//! | A device's datasheet values, rating or location; an enclosure; a `heattransfer` entry; `power.groups`; a registry key | Nothing: the sums, and the temperatures of Heat, are worked out again from the kept tree |
//! | Anything else | Nothing |
//!
//! After any re-walk the potentials attached through are worked out again. After every commit the
//! current through each net ([`PowerView::loads`]) is worked out again from the kept tree, as the
//! sums are. The outcome is empty: the rating results and the Checks list, the next stages, read the
//! tree and the currents. Until first show the view is not kept and notes
//! nothing.

use std::collections::{BTreeMap, BTreeSet};

use super::paths::Paths;
use ecad_model::document::effect::Effect;
use ecad_model::objects::devices::{Operator, PowerSupply, ProtectionKind};
use ecad_model::{ConnectionPointId, Device, DeviceId, DeviceType, Document, Node, ObjectRef, Subject};

use super::load::NetLoads;
use super::load_tree::{self, LoadTree, SourceKey, SourceType, Walk};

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
    /// The connection points of the nets above the first protective devices.
    above: BTreeSet<ConnectionPointId>,
    /// The current through each net, for wire and cable ratings, and the returns: worked out again when a commit reaches a net
    /// a source or a load is on, one on the way back, or a value the sums read.
    loads: std::sync::Arc<NetLoads>,
    /// Sources walked again by the last update.
    rewalked: usize,
    /// Whether the last update worked the currents out again.
    reached: bool,
}

impl PowerView {
    /// The whole tree, from scratch (first show).
    pub fn build(doc: &Document) -> Self {
        let doc = &Paths::new(doc);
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

    /// Whether the last update reached the tree or a value its sums read: else no sum is other than it was.
    pub(crate) fn reached(&self) -> bool {
        self.reached
    }

    /// Walk source `key` from its outputs and index the points of the nets it walked.
    fn walk(&mut self, doc: &Paths<'_>, key: SourceKey, ty: SourceType) {
        self.forget(&key);
        let walk = load_tree::walk_source(doc, &key, ty);
        let conn = doc.connectivity();
        // The net it is fed on, where it stopped, may be cut in two there.
        let stopped = walk.fed_on.values().filter(|n| !walk.nets.contains(n)).collect::<BTreeSet<_>>();
        let points: Vec<ConnectionPointId> =
            walk.nets.iter().chain(stopped).filter_map(|n| conn.net(*n)).flat_map(|net| net.connection_points.iter().copied()).collect();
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
    fn attach(&mut self, doc: &Paths<'_>) {
        let mut tree = LoadTree { sources: self.base.clone(), ..LoadTree::default() };
        load_tree::attach_through(doc, &mut tree);
        self.reached |= tree != self.tree;
        let nets: BTreeSet<_> = tree.incoming.iter().flat_map(|w| &w.nets).collect();
        self.above = nets.into_iter().filter_map(|n| doc.connectivity().net(*n)).flat_map(|net| net.connection_points.iter().copied()).collect();
        self.tree = tree;
    }

    /// Walk again what `scope` reaches on `doc`, and work out the currents.
    pub(crate) fn update(&mut self, doc: &Document, scope: PowerScope) {
        self.rewalked = 0;
        // A load on no source draws by what its own net carries.
        let on_net = |t: &ConnectionPointId| {
            self.by_point.contains_key(t)
                || self.above.contains(t)
                || self.loads.returns().has(*t)
                || doc.connection_points().get(t).and_then(|x| x.device()).is_some_and(|c| super::budget::draws(doc, c))
        };
        let heat = scope.heat;
        self.reached = scope.values || scope.all || !scope.devices.is_empty() || scope.points.iter().any(on_net);
        self.reached |= !scope.points.is_empty() && self.loads.follow_a_motor();
        if !scope.is_empty() {
            self.update_with(doc, scope);
        }
        if !self.reached {
            if heat && let Some(loads) = self.loads.with_temperatures(doc, &self.tree) {
                self.loads = std::sync::Arc::new(loads);
            }
            return;
        }
        let loads = NetLoads::of(doc, &self.tree);
        if loads != *self.loads {
            self.loads = std::sync::Arc::new(loads);
        }
    }

    /// Verify mode: how the kept tree differs from one worked out from scratch, if it does.
    pub(crate) fn verify(&self, doc: &Document) -> Option<String> {
        let fresh = load_tree::tree(doc);
        if fresh != self.tree {
            return Some("the kept load tree differs from one traced from scratch".to_string());
        }
        (NetLoads::of(doc, &fresh) != *self.loads).then(|| "the kept currents from Power differ from ones worked out from scratch".to_string())
    }

    fn update_with(&mut self, doc: &Document, scope: PowerScope) {
        if scope.all {
            *self = PowerView { reached: true, ..PowerView::build(doc) };
            return;
        }
        let doc = &Paths::new(doc);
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
    node: Option<DeviceId>,
    /// Whether a PLC slot feeds its backplane, and whether its power is typed.
    slot: Option<(bool, bool)>,
    mating: Option<bool>,
    strip: Option<&'a ecad_model::objects::devices::TerminalStrip>,
    supply: Option<std::mem::Discriminant<PowerSupply>>,
    current_drawn: bool,
}

fn shape(d: &Device) -> Shape<'_> {
    use crate::devices::traits::Protects;
    let t = &d.device_type;
    Shape {
        kind: std::mem::discriminant(t),
        protection: if let DeviceType::Protection(p) = t { Some((p.kind(), p.overcurrent())) } else { None },
        operator: if let DeviceType::Switching(s) = t { Some(std::mem::discriminant(&s.operator)) } else { None },
        node: if let DeviceType::PlcSlot(m) = t { m.node } else { None },
        slot: if let DeviceType::PlcSlot(m) = t { Some((m.feeds_backplane(), m.power.is_some())) } else { None },
        mating: t.as_connector().map(|x| x.mating),
        strip: if let DeviceType::TerminalStrip(x) = t { Some(x) } else { None },
        supply: if let DeviceType::PowerSupply(p) = t { Some(std::mem::discriminant(p)) } else { None },
        current_drawn: d.datasheet.power.usable().current_drawn.is_some(),
    }
}

/// What a commit reaches of the tree: noted on both states.
#[derive(Debug, Clone, Default)]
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
    /// A value the sums read may be another: a device's, a potential's, the project's.
    values: bool,
    /// What Heat reads beside may be another: an enclosure, or where a device is.
    heat: bool,
}

impl PowerScope {
    /// Add what `other`, a later change, reaches.
    pub(crate) fn extend(&mut self, other: PowerScope) {
        self.points.extend(other.points);
        self.owners.extend(other.owners);
        self.devices.extend(other.devices);
        self.through |= other.through;
        self.all |= other.all;
        self.values |= other.values;
        self.heat |= other.heat;
    }

    /// Whether nothing it names can change the tree.
    fn is_empty(&self) -> bool {
        !(self.all || self.through) && self.points.is_empty() && self.owners.is_empty() && self.devices.is_empty()
    }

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
        // A PLC slot is a load of its node's backplane.
        if let Some(DeviceType::PlcSlot(m)) = doc.devices().get(&c).map(|d| &d.device_type)
            && let Some(node) = m.node
        {
            self.devices.insert(node);
        }
    }

    /// Add what one effect reaches, looked up in `doc` (call once on the state before, once after).
    pub fn note(&mut self, doc: &Document, effect: &Effect<'_>) {
        if self.all {
            return;
        }
        self.values |= matches!(
            effect,
            Effect::Device { .. }
                | Effect::DeviceDefinition { .. }
                | Effect::Definition { .. }
                | Effect::Style { .. }
                | Effect::Settings { .. }
                | Effect::Standard { .. }
                | Effect::Project { .. }
                | Effect::Prop { .. }
        );
        self.heat |= matches!(effect, Effect::Enclosure { .. } | Effect::Designation { .. } | Effect::Aid { .. } | Effect::Page { .. })
            || matches!(effect, Effect::Rep { before, after, .. }
                if before.iter().chain(after.iter()).any(|r| !matches!(r.subject, Subject::Wire(_) | Subject::Route(_))));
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
                    if let DeviceType::PlcSlot(m) = &b.device_type
                        && let Some(node) = m.node
                    {
                        self.devices.insert(node);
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
            | Effect::FieldRule { .. }
            | Effect::CheckChoice
            | Effect::BomOrder
            | Effect::OutputSet
            | Effect::Report
            | Effect::Designation { .. }
            | Effect::Project { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::PlacedImage { .. } => {}
        }
    }
}
