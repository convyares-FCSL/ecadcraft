//! The PLC model: what its nodes and slots are, and the address block of each slot. Built from scratch when a change reaches a node
//! or slot ([`touched`]; see [`super`]).
//!
//! Excludes what is made from it: the check rows ([`crate::plc::checks`]), the I/O list and the test sheet
//! ([`crate::plc::iolist`], [`crate::plc::testsheet`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::devices::network;
use ecad_model::document::effect::Effect;
use ecad_model::{DeviceId, Document, ObjectRef};

use crate::plc::*;

/// Whether any of `effects` can change the model, looked up in `doc` (the state before them, then the state after). Those
/// that say so by themselves (the project's own data) are asked before those whose devices and nets have to be looked up,
/// and each net is gone through once, however many of its devices and wires they name.
pub(crate) fn touched(doc: &Document, effects: &ecad_model::document::effect::Effects<'_>) -> bool {
    use Effect as E;
    let clear = std::cell::RefCell::new(BTreeSet::new());
    let looked_up = |e: &Effect<'_>| {
        matches!(
            e,
            E::Device { .. }
                | E::DeviceDefinition { .. }
                | E::ConnectionPoint { .. }
                | E::Rep { .. }
                | E::Item { .. }
                | E::Wire { .. }
                | E::Route { .. }
        )
    };
    effects.iter().filter(|e| !looked_up(e)).any(|e| touches(doc, e, &clear))
        || effects.iter().filter(|e| looked_up(e)).any(|e| touches(doc, e, &clear))
}

/// Whether `effect` can change the model: a node or slot, a point or symbol of one, what the nets at its channels reach, a
/// page it is drawn on, or what they all inherit. `clear` holds the nets already found to reach none.
fn touches(doc: &Document, effect: &Effect<'_>, clear: &std::cell::RefCell<BTreeSet<ecad_model::connectivity::NetKey>>) -> bool {
    let is = |c: DeviceId| doc.devices().get(&c).is_some_and(is_plc);
    let typed = is_plc;
    let drawn = |r: &ecad_model::Representation| matches!(r.subject, ecad_model::Subject::Device(c) if is(c));
    let conn = doc.connectivity();
    let on_net = |n: ecad_model::Node| {
        let Some(id) = conn.net_of(&n).filter(|id| clear.borrow_mut().insert(*id)) else { return false };
        conn.net(id).is_some_and(|n| n.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device()).any(is))
    };
    let at = |t: ecad_model::ConnectionPointId| on_net(ecad_model::Node::ConnectionPoint(t));
    let wired = |c: DeviceId| doc.connection_points_of(c).any(|(t, _)| at(t));
    match effect {
        Effect::Device { before: Some(b), after: Some(a), id } if b.only_text_differs(a) => is(*id),
        Effect::Device { id, before, after } => is(*id) || before.iter().chain(after.iter()).any(|d| typed(d)) || wired(*id),
        Effect::DeviceDefinition { id, .. } => is(*id) || wired(*id),
        Effect::Prop { object: ObjectRef::Device(id), .. } => is(*id),
        Effect::ConnectionPoint { id, before, after } => at(*id) || before.iter().chain(after.iter()).filter_map(|t| t.device()).any(is),
        Effect::Rep { before, after, .. } => before.iter().chain(after.iter()).any(|r| drawn(r)),
        Effect::Item { id, .. } => doc.representation_of_item(*id).is_some_and(|(_, r)| drawn(r)),
        Effect::Wire { before: Some(b), after: Some(a), .. } if b.ends == a.ends => false,
        // A line joins what it ends on with no wire made for it: a point alone on its net gets company.
        Effect::Route { before: Some(b), after: Some(a), .. } if b.ends == a.ends => false,
        Effect::Route { id, .. } => on_net(ecad_model::Node::Route(*id)),
        Effect::Wire { before, after, .. } => before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()).any(|t| at(*t)),
        Effect::Aid { id, before, after } => {
            let named = before.iter().chain(after.iter()).filter_map(|a| a.continuation_name());
            doc.connection_points_of(*id).any(|(t, _)| at(t))
                || named.into_iter().any(|n| on_net(ecad_model::Node::Name(ecad_model::connectivity::name_key(n.as_str()))))
        }
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, .. }
        | Effect::Page { .. }
        | Effect::Folder { .. }
        | Effect::Definition { before: Some(_), after: Some(_), .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. } => true,
        // One that comes or goes is of no device but those that come, go or change with it.
        Effect::Definition { .. } => false,
        Effect::Style { catalogue, .. } => {
            !matches!(catalogue, ecad_model::StyleCatalogue::Wire | ecad_model::StyleCatalogue::Cable | ecad_model::StyleCatalogue::Gland)
        }
        Effect::Prop { .. }
        | Effect::Layer { .. }
        | Effect::Cable { .. }
        | Effect::Version { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// The kept PLC model.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plc {
    pub nodes: BTreeMap<DeviceId, NodeData>,
    pub slots: BTreeMap<DeviceId, SlotData>,
    /// The slots whose `plc.node` holds each ID (valid or not): a node's slots without a scan.
    pub naming: BTreeMap<DeviceId, BTreeSet<DeviceId>>,
    /// Slots in no node (the `no-node` count row).
    pub(crate) no_node: BTreeSet<DeviceId>,
    /// The nodes of each CPU, its own first; a node with no CPU is alone.
    pub by_cpu: BTreeMap<DeviceId, Vec<DeviceId>>,
    /// Each slot's address block, worked out per CPU.
    pub blocks: BTreeMap<DeviceId, address::Block>,
    /// Used channels without an address, by node (the `no-address` count row).
    pub(crate) no_address: BTreeMap<DeviceId, Vec<(DeviceId, u32)>>,
}

impl Plc {
    /// The whole model, from scratch (open, reload, first show).
    pub fn build(doc: &Document) -> Plc {
        let mut p = Plc::default();
        let all: Vec<DeviceId> = doc.tagged().map(|(_, c)| c).collect();
        for c in all {
            p.set(doc, c);
        }
        // A node's addresses follow those of its CPU's other nodes, so every block is there before any is read.
        let cpus: BTreeSet<DeviceId> = p.nodes.values().map(|r| r.cpu).collect();
        for cpu in cpus {
            p.by_cpu.insert(cpu, node::nodes_of(doc, cpu));
            p.blocks.extend(address::blocks(doc, cpu));
        }
        let none = p.nodes.keys().map(|r| (*r, p.no_address_of(doc, *r))).filter(|(_, of)| !of.is_empty()).collect();
        p.no_address = none;
        p
    }

    /// Node `node` with its slots, their channels and addresses, read from `doc` alone: no other node's slots, and no checks.
    pub fn of_node(doc: &Document, node: DeviceId) -> Plc {
        let mut p = Plc::default();
        for c in std::iter::once(node).chain(doc.plc_slots(node)) {
            p.set(doc, c);
        }
        if p.nodes.contains_key(&node) {
            p.blocks = address::blocks(doc, node::cpu_of(doc, node));
        }
        p
    }

    /// Add device `c` (a node, a slot, or neither).
    fn set(&mut self, doc: &Document, c: DeviceId) {
        if !doc.devices().get(&c).is_some_and(is_plc) {
            return;
        }
        let tag = crate::devices::tags::tag_words(doc, c);
        let device = doc.devices().get(&c);
        let text = |k: &str| device.and_then(|d| d.get(k)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let Some(ty) = slot_kind_of(doc, c) else {
            let (first, slots) = node::slot_range(doc, c);
            self.nodes.insert(
                c,
                NodeData {
                    id: c,
                    cpu: node::cpu_of(doc, c),
                    tag,
                    controller: doc.plc_slots(c).filter_map(|x| slot_kind_of(doc, x)).filter(|t| t.starts_node()).min(),
                    first,
                    slots,
                    description: overview::description(doc, c),
                    location: crate::locations::resolve(doc, c).value,
                    network: network::line(network::of_node(doc, c).map(|(_, x)| x), |x| x.network_words()),
                    address: network::line(network::of_node(doc, c).map(|(_, x)| x), network::address_words),
                    supplies: rail::supplies(doc, c),
                },
            );
            return;
        };
        let page = first_page(doc, c);
        let r = node::node_ref(doc, c);
        if let NodeRef::Node(x) | NodeRef::Missing(x) = r {
            self.naming.entry(x).or_default().insert(c);
        }
        if r == NodeRef::None {
            self.no_node.insert(c);
        }
        let channels = node::channel_count(doc, c);
        let data = edit::slot_of(doc, c);
        let chans = channel_data(doc, c);
        let listed = channels.max(chans.last_key_value().map_or(0, |(i, _)| i.saturating_add(1)));
        let layout = data.map(|m| address::Layout::new(m, address::ChannelBytes::of(doc, c)));
        self.slots.insert(
            c,
            SlotData {
                id: c,
                tag,
                ty,
                type_name: node::type_name_of(doc, c, ty),
                node: r,
                slot_number: node::slot_number_of(doc, c),
                channels,
                has_channels: node::has_channels(doc, c),
                page,
                manufacturer_part_no: text("manufacturer_part_no"),
                manufacturer: text("manufacturer"),
                chans,
                first: channels::first_number(doc, c),
                safety: crate::plc::signals::safety_of(doc, c),
                description: overview::description(doc, c),
                kind: overview::kind_sentence(doc, c, ty),
                signals: (0..listed).map(|i| data.and_then(|m| m.signal_of(i)).cloned()).collect(),
                places: (0..listed).map(|i| layout.as_ref().map(|l| l.places(i)).unwrap_or_default()).collect(),
                style: match r {
                    NodeRef::Node(x) => Some(address::Style::of_slot(doc, x, c)),
                    NodeRef::None | NodeRef::Missing(_) => None,
                },
                safe_defaults: signals::SafeDefaults::of(doc, c),
                terminals: terminals::of(doc, c).map(|(t, _)| t.clone()),
                terminals_from: terminals::source(doc, c),
            },
        );
    }

    /// The node slot `slot` is a slot of, when it is in one the project has.
    pub fn node_of(&self, slot: &SlotData) -> Option<&NodeData> {
        match slot.node {
            NodeRef::Node(r) => self.nodes.get(&r),
            NodeRef::None | NodeRef::Missing(_) => None,
        }
    }

    /// The node whose CPU slot `slot`'s channels belong to; `None` for a slot in no node.
    pub fn cpu_of(&self, slot: &SlotData) -> Option<DeviceId> {
        self.node_of(slot).map(|r| r.cpu)
    }

    /// The address of channel `i` of slot `c` as shown (typed, else automatic) and whether typed.
    pub fn address_of(&self, c: DeviceId, i: u32) -> (Option<String>, bool) {
        let Some(slot) = self.slots.get(&c) else { return (None, false) };
        if let Some(t) = slot.chans.get(&i).and_then(|x| x.typed.clone()) {
            return (Some(t), true);
        }
        (self.automatic(c, i, slot.signal(i).is_some_and(address::shows_output)), false)
    }

    /// The automatic address of channel `i` of slot `c` (`output`: its output address).
    pub fn automatic(&self, c: DeviceId, i: u32, output: bool) -> Option<String> {
        let slot = self.slots.get(&c)?;
        let style = slot.style?;
        let b = self.blocks.get(&c)?;
        let slot_number = slot.slot_number?;
        let (input, out) = slot.places.get(usize::try_from(i).ok()?).copied()?;
        address::automatic(style, b, slot_number, if output { out } else { input }?, i.saturating_add(slot.first), output)
    }

    /// Used channels of node `r`'s slots with no address, but in the slots that give none as the project gives none.
    fn no_address_of(&self, doc: &Document, r: DeviceId) -> Vec<(DeviceId, u32)> {
        let on_purpose = address::Style::of_project(doc) == address::Style::None;
        let mut of = Vec::new();
        for slot in self.slots_of(r).into_iter().filter(|s| !(on_purpose && s.style == Some(address::Style::None))) {
            for (i, ch) in &slot.chans {
                if ch.used && !ch.not_used && self.address_of(slot.id, *i).0.is_none() {
                    of.push((slot.id, *i));
                }
            }
        }
        of
    }

    pub(crate) fn tag_of(&self, c: DeviceId) -> String {
        self.slots.get(&c).map(|x| x.tag.clone()).or_else(|| self.nodes.get(&c).map(|x| x.tag.clone())).unwrap_or_else(|| "?".into())
    }

    /// The next number of node `r` free for a slot of type `ty` in the model.
    pub(crate) fn next_free(&self, r: DeviceId, ty: SlotKind) -> Option<u32> {
        let node = self.nodes.get(&r)?;
        let taken: BTreeSet<u32> =
            self.naming.get(&r).into_iter().flatten().filter_map(|c| self.slots.get(c)).filter_map(|c| c.slot_number).collect();
        (if ty.starts_node() { 0 } else { node.first }..=node.last()).find(|s| !taken.contains(s))
    }

    /// The nodes by tag.
    pub fn nodes_by_tag(&self) -> Vec<&NodeData> {
        let mut v: Vec<&NodeData> = self.nodes.values().collect();
        v.sort_by(|a, b| (a.tag.as_str(), a.id).cmp(&(b.tag.as_str(), b.id)));
        v
    }

    /// The slots in no node (or naming one that is missing), by tag.
    pub(crate) fn no_node_by_tag(&self) -> Vec<DeviceId> {
        let mut v: Vec<&SlotData> = self.slots.values().filter(|c| !matches!(c.node, NodeRef::Node(_))).collect();
        v.sort_by(|a, b| (a.tag.as_str(), a.id).cmp(&(b.tag.as_str(), b.id)));
        v.into_iter().map(|c| c.id).collect()
    }

    /// The slots of node `r` in slot order (then tag).
    pub fn slots_of(&self, r: DeviceId) -> Vec<&SlotData> {
        let mut v: Vec<&SlotData> =
            self.naming.get(&r).into_iter().flatten().filter_map(|c| self.slots.get(c)).filter(|c| c.node == NodeRef::Node(r)).collect();
        v.sort_by(|a, b| (a.slot_number, a.tag.as_str(), a.id).cmp(&(b.slot_number, b.tag.as_str(), b.id)));
        v
    }

    /// How many of node `r`'s places have a slot in them: each place once, whatever shares it, and nothing outside
    /// them. A CPU or a coupler is not counted, nor the place it takes.
    pub fn slot_count(&self, r: &NodeData) -> crate::plc::SlotCount {
        let (heads, others): (Vec<&SlotData>, Vec<&SlotData>) =
            self.slots_of(r.id).into_iter().filter(|c| r.has_slot(c)).partition(|c| c.ty.starts_node());
        let places = |v: Vec<&SlotData>| -> BTreeSet<u32> { v.into_iter().filter_map(|c| c.slot_number).filter(|s| *s >= r.first).collect() };
        let (heads, others) = (places(heads), places(others));
        let n = |s: usize| u32::try_from(s).unwrap_or(u32::MAX);
        crate::plc::SlotCount { used: n(others.len()), of: r.slots.saturating_sub(n(heads.difference(&others).count())) }
    }
}
