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
//! | A device made or removed; its type, protection kind, operator, a sensor's output, PLC node, a slot's channels or part, connector or strip, or whether it has a current drawn typed, changed; its definition switched; one of its symbols drawn, removed, drawing other points or given another definition | Its sources found again and walked, and the sources that walked its points re-walked |
//! | A symbol definition changed; the potentials table's names or kinds; a wire type | The whole tree again |
//! | A potential's fed by | The potentials attached through again; no re-walk |
//! | A device's datasheet values, rating or location; an enclosure; a `heattransfer` entry; `power.groups`; a registry key | Nothing: the currents alone, as below |
//! | Anything else | Nothing |
//!
//! After any re-walk the potentials attached through are worked out again.
//!
//! The currents ([`PowerView::loads`]) and the sums they come from are worked out again after it, for what the commit reaches:
//!
//! | Change | Worked out again |
//! | --- | --- |
//! | A device's values; a device with nothing on its points made, changed or taken away | What the device draws, the sources that feed it with all that feeds them, and the nets of those ([`Reach`]) |
//! | The same, of a device that feeds and draws nothing; a device's texts | Nothing |
//! | An enclosure, or where a device is | The temperatures of Heat |
//! | A net with a wire, a line, a name or another device's point on it; a setting, a standard, a style, a property of anything but a device; a definition changed; while sources feed each other | All of them |
//!
//! The outcome is empty: the rating results and the Checks list, the next stages, read the
//! tree and the currents. Until first show the view is not kept and notes
//! nothing.

use std::collections::{BTreeMap, BTreeSet};

use super::paths::Paths;
use ecad_model::document::effect::Effect;
use ecad_model::objects::devices::{Operator, PowerSupply, ProtectionKind};
use ecad_model::{ConnectionPointId, Device, DeviceId, DeviceType, Document, Node, ObjectRef, Subject};

use super::budget::{self, Budget, Options};
use super::load::{NetLoads, Reach, Sums};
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
    /// The sources that would have gone on at this point, were it on no return or earth.
    shut_at: BTreeMap<ConnectionPointId, BTreeSet<SourceKey>>,
    /// The tree as read: the walks with the potentials attached through.
    tree: LoadTree,
    /// The connection points of the nets above the first protective devices.
    above: BTreeSet<ConnectionPointId>,
    /// The current through each net, for wire and cable ratings, and the returns: worked out again when a commit reaches a net
    /// a source or a load is on, one on the way back, or a value the sums read.
    loads: std::sync::Arc<NetLoads>,
    /// What they are worked out from.
    sums: Sums,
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
        let (loads, sums) = NetLoads::with_sums(doc, &v.tree);
        (v.loads, v.sums) = (std::sync::Arc::new(loads), sums);
        v
    }

    /// The sums of every source before derating by the project's own starts; none when those are not the ones kept.
    pub(crate) fn sums(&self, doc: &Document) -> Option<&Budget> {
        self.sums_with(Options { all_start: crate::defaults::power::all_start(doc), ..Options::default() })
    }

    fn sums_with(&self, opts: Options) -> Option<&Budget> {
        (opts == Options::default()).then_some(&self.sums.budget)
    }

    /// Every source's sums derated, and the enclosures' heat budgets ([`budget::derated`]).
    pub fn derated(&self, doc: &Document, opts: Options) -> (Budget, Vec<crate::panel::heat::EnclosureBudget>) {
        match self.sums_with(opts) {
            Some(sums) => budget::derated_from(doc, &self.tree, sums.clone()),
            None => budget::derated(doc, &self.tree, opts),
        }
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
        let walk = load_tree::walk_source(doc, &key, ty);
        self.keep(doc, key, ty, walk);
    }

    /// Keep `walk`, source `key`'s own.
    fn keep(&mut self, doc: &Paths<'_>, key: SourceKey, ty: SourceType, walk: Walk) {
        self.forget(&key);
        let conn = doc.connectivity();
        // The net it is fed on, where it stopped, may be cut in two there.
        let stopped = walk.fed_on.values().filter(|n| !walk.nets.contains(n)).collect::<BTreeSet<_>>();
        let points: Vec<ConnectionPointId> =
            walk.nets.iter().chain(stopped).filter_map(|n| conn.net(*n)).flat_map(|net| net.connection_points.iter().copied()).collect();
        for p in &points {
            self.by_point.entry(*p).or_default().insert(key.clone());
        }
        self.points_of.insert(key.clone(), points);
        for p in &walk.shut {
            self.shut_at.entry(*p).or_default().insert(key.clone());
        }
        self.base.insert(key, (ty, walk));
        self.rewalked += 1;
    }

    /// Drop source `key`'s walk and its points from the index.
    fn forget(&mut self, key: &SourceKey) {
        let shut = self.base.remove(key).map(|(_, walk)| walk.shut).unwrap_or_default();
        let points = self.points_of.remove(key).unwrap_or_default();
        for (index, at) in [(&mut self.by_point, points), (&mut self.shut_at, shut.into_iter().collect())] {
            for p in at {
                if let Some(set) = index.get_mut(&p) {
                    set.remove(key);
                    if set.is_empty() {
                        index.remove(&p);
                    }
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
        self.tree = tree;
        self.note_above(doc);
    }

    /// Index the points of the nets above the first protective devices.
    fn note_above(&mut self, doc: &Paths<'_>) {
        let nets: BTreeSet<_> = self.tree.incoming.iter().flat_map(|w| &w.nets).collect();
        self.above = nets.into_iter().filter_map(|n| doc.connectivity().net(*n)).flat_map(|net| net.connection_points.iter().copied()).collect();
    }

    /// Follow a change of devices that no net with anything else on it is reached by ([`PowerScope::is_of_devices`]): their own
    /// sources, and the currents of what they are fed by. `false`, with nothing done, when more than that may be reached.
    fn follow(&mut self, doc: &Document, scope: &PowerScope) -> bool {
        let feeds_by_name = |c: &DeviceId| doc.settings().wiring.potentials.iter().any(|p| p.fed_by == Some(*c));
        if !self.sums.budget.loops.is_empty() || scope.devices.iter().any(feeds_by_name) {
            return false;
        }
        let paths = &Paths::new(doc);
        let mut now: BTreeMap<SourceKey, (SourceType, Walk)> = BTreeMap::new();
        for (key, ty) in scope.devices.iter().flat_map(|c| load_tree::device_sources(doc, *c)) {
            let walk = load_tree::walk_source(paths, &key, ty);
            // Joined to something inside its own device.
            if ty != SourceType::PlcBackplane && !(walk.loads.is_empty() && walk.branches.is_empty() && walk.ends.is_empty()) {
                return false;
            }
            now.insert(key, (ty, walk));
        }
        let mut reach = Reach { devices: scope.devices.union(&scope.changed).copied().collect(), ..Reach::default() };
        let is_source = |v: &PowerView, c: &DeviceId| !v.keys_of(*c).is_empty();
        reach.circuits = reach.devices.iter().any(|c| is_source(self, c));
        // The incoming supply comes to a source by its own points.
        let mut fed = false;
        for key in scope.devices.iter().flat_map(|c| self.keys_of(*c)).filter(|k| !now.contains_key(k)).collect::<Vec<_>>() {
            if let Some((ty, walk)) = self.tree.sources.remove(&key) {
                reach.nets.extend(walk.nets);
                fed |= ty != SourceType::PlcBackplane;
            }
            reach.sources.insert(key.clone());
            self.forget(&key);
        }
        for (key, (ty, walk)) in now {
            fed |= ty != SourceType::PlcBackplane;
            if let Some((_, was)) = self.tree.sources.insert(key.clone(), (ty, walk.clone())) {
                reach.nets.extend(was.nets);
            }
            reach.sources.insert(key.clone());
            self.keep(paths, key, ty, walk);
        }
        reach.circuits |= reach.devices.iter().any(|c| is_source(self, c));
        if fed {
            let was = std::mem::take(&mut self.tree.incoming);
            let incoming = super::incoming::walks(paths, &self.tree);
            let gone = was.iter().filter(|w| !incoming.contains(w));
            let new = incoming.iter().filter(|w| !was.contains(w));
            reach.nets.extend(gone.chain(new).flat_map(|w| &w.nets));
            self.tree.incoming = incoming;
            self.note_above(paths);
        }
        self.find_fed(&mut reach);
        let draws = |c: &DeviceId| self.loads.has_drawn(*c) || budget::draws(doc, *c);
        self.reached = !reach.sources.is_empty() || !reach.nets.is_empty() || reach.devices.iter().any(draws);
        if self.reached {
            let loads = self.loads.follow(doc, &self.tree, &mut self.sums, &reach);
            if loads != *self.loads {
                self.loads = std::sync::Arc::new(loads);
            }
        } else if scope.heat {
            self.warm(doc);
        }
        true
    }

    /// Add to `reach` the sources that feed its devices, all that feeds a source of it, and the nets of them all.
    fn find_fed(&self, reach: &mut Reach) {
        let sources = &self.tree.sources;
        let under = |walk: &Walk, c: DeviceId| {
            let first = walk.branches.range(SourceKey { device: c, output: None }..).next();
            walk.loads.contains_key(&c) || first.is_some_and(|k| k.device == c)
        };
        let feeds = |(k, (_, walk)): &(&SourceKey, &(SourceType, Walk))| reach.devices.iter().any(|c| k.device == *c || under(walk, *c));
        let mut left: Vec<&SourceKey> = sources.iter().filter(feeds).map(|(k, _)| k).collect();
        if !left.is_empty() {
            let mut parents: BTreeMap<&SourceKey, Vec<&SourceKey>> = BTreeMap::new();
            for (key, (_, walk)) in sources {
                walk.branches.iter().for_each(|k| parents.entry(k).or_default().push(key));
            }
            let mut found: BTreeSet<&SourceKey> = BTreeSet::new();
            while let Some(k) = left.pop() {
                if found.insert(k) {
                    left.extend(parents.get(k).into_iter().flatten());
                }
            }
            reach.sources.extend(found.into_iter().cloned());
        }
        let nets = reach.sources.iter().filter_map(|k| sources.get(k)).flat_map(|(_, walk)| &walk.nets);
        reach.nets.extend(nets);
        let above = |w: &&Walk| w.branches.iter().any(|k| reach.sources.contains(k)) || reach.devices.iter().any(|c| under(w, *c));
        let above: Vec<_> = self.tree.incoming.iter().filter(above).flat_map(|w| &w.nets).copied().collect();
        reach.nets.extend(above);
    }

    /// The temperatures of Heat again, the currents being what they were.
    fn warm(&mut self, doc: &Document) {
        if let Some(loads) = self.loads.with_temperatures(doc, &self.sums) {
            self.loads = std::sync::Arc::new(loads);
        }
    }

    /// Walk again what `scope` reaches on `doc`, and work out the currents.
    pub(crate) fn update(&mut self, doc: &Document, scope: PowerScope) {
        self.rewalked = 0;
        if scope.is_of_devices() && self.follow(doc, &scope) {
            return;
        }
        // A load on no source draws by what its own net carries.
        let on_net = |t: &ConnectionPointId| {
            self.by_point.contains_key(t)
                || self.shut_at.contains_key(t)
                || self.above.contains(t)
                || self.loads.returns().has(*t)
                || doc.connection_points().get(t).and_then(|x| x.device()).is_some_and(|c| super::budget::draws(doc, c))
        };
        let heat = scope.heat;
        self.reached = scope.values || scope.all || !scope.changed.is_empty() || !scope.devices.is_empty() || scope.points.iter().any(on_net);
        self.reached |= !scope.points.is_empty() && self.loads.follow_a_motor();
        if !scope.is_empty() {
            self.update_with(doc, scope);
        }
        if !self.reached {
            if heat {
                self.warm(doc);
            }
            return;
        }
        let (loads, sums) = NetLoads::with_sums(doc, &self.tree);
        self.sums = sums;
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
        let (loads, sums) = NetLoads::with_sums(doc, &fresh);
        if loads != *self.loads {
            return Some("the kept currents from Power differ from ones worked out from scratch".to_string());
        }
        (!sums.same(&self.sums)).then(|| "the kept sums of Power differ from ones worked out from scratch".to_string())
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
            if let Some(shut) = self.shut_at.get(p)
                && doc.connectivity().net_of_connection_point(*p).is_some_and(|n| !doc.not_walked(n))
            {
                dirty.extend(shut.iter().cloned());
            }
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
    /// A contact that draws a current is a load.
    no_load_current: bool,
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
        no_load_current: matches!(t, DeviceType::Sensor(s) if s.no_load_current.is_some()),
    }
}

/// Whether `a` and `b` are the same but for figures no walk goes by, beside [`Shape`]: ratings, the datasheet, names, texts, the place.
fn only_figures_differ(a: &Device, b: &Device) -> bool {
    let bare = |d: &Device| match &d.device_type {
        DeviceType::PlcSlot(m) => DeviceType::PlcSlot(ecad_model::objects::plc::PlcSlot {
            supply: None,
            power: None,
            backplane_capacity: None,
            backplane_current_drawn: None,
            ..m.clone()
        }),
        t => t.unrated(),
    };
    // A slot's terminals are its part's.
    let part = |d: &Device| matches!(d.device_type, DeviceType::PlcSlot(_)).then(|| d.main.clone());
    bare(a) == bare(b) && part(a) == part(b)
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
    /// A value the sums read may be another: a potential's, the project's.
    values: bool,
    /// Devices with other values, or made or taken away.
    changed: BTreeSet<DeviceId>,
    /// A net with more on it than one device's own points.
    joined: bool,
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
        self.changed.extend(other.changed);
        self.joined |= other.joined;
        self.heat |= other.heat;
    }

    /// Whether nothing it names can change the tree.
    fn is_empty(&self) -> bool {
        !(self.all || self.through) && self.points.is_empty() && self.owners.is_empty() && self.devices.is_empty()
    }

    /// Whether it is of devices alone: their values, and those with nothing on their points.
    fn is_of_devices(&self) -> bool {
        !(self.all || self.through || self.values || self.joined)
    }

    /// Device `c` has other values, or comes or goes; a PLC slot is part of what its node's backplane gives.
    fn change(&mut self, c: DeviceId, d: &Device) {
        self.changed.insert(c);
        if let DeviceType::PlcSlot(m) = &d.device_type {
            self.changed.extend(m.node);
        }
    }

    /// Every point of the net of `node` in `doc`.
    fn net(&mut self, doc: &Document, node: Node) {
        let conn = doc.connectivity();
        if let Some(net) = conn.net_of(&node).and_then(|n| conn.net(n)) {
            self.points.extend(net.connection_points.iter().copied());
            let mut owners = net.connection_points.iter().map(|t| doc.connection_points().get(t).and_then(|x| x.device()));
            let first = owners.next().flatten();
            self.joined |= first.is_none()
                || owners.any(|c| c != first)
                || !(net.wires.is_empty() && net.routes.is_empty() && net.names.is_empty() && net.potentials.is_empty())
                || ecad_model::connectivity::wiring::net_potential(doc, net).name.is_some();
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
            Effect::Definition { before: Some(_), after: Some(_), .. }
                | Effect::Style { .. }
                | Effect::Settings { .. }
                | Effect::Standard { .. }
                | Effect::Project { .. }
                | Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard | ObjectRef::Wire(_) | ObjectRef::Cable(_), .. }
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
            Effect::DeviceDefinition { id, .. } => {
                self.changed.insert(*id);
                self.device(doc, *id);
            }
            Effect::Prop { object: ObjectRef::Device(c), .. } => {
                self.changed.insert(*c);
                self.heat = true;
            }
            // A slot's part says what its terminals are.
            Effect::Device { before: Some(b), after: Some(a), .. } if b.only_text_differs(a) && !matches!(a.device_type, DeviceType::PlcSlot(_)) => {}
            Effect::Device { id, before: Some(b), after: Some(a) } => {
                self.change(*id, b);
                self.change(*id, a);
                self.heat = true;
                if shape(b) != shape(a) || !only_figures_differ(b, a) {
                    self.device(doc, *id);
                    if let DeviceType::PlcSlot(m) = &b.device_type
                        && let Some(node) = m.node
                    {
                        self.devices.insert(node);
                    }
                }
            }
            Effect::Device { id, before, after } => {
                before.iter().chain(after.iter()).for_each(|d| self.change(*id, d));
                self.heat = true;
                self.device(doc, *id);
            }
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
            // One that comes or goes is of no device but those that come, go or change with it.
            Effect::Definition { before, after, .. } => self.all |= before.is_some() && after.is_some(),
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
