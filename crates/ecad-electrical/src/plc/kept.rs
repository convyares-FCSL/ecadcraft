//! The PLC model, built from scratch when a change reaches a node or slot ([`touched`]; see [`super`]). The rules that measure text
//! (an address wider than its cell) take the text look, [`ecad_model::look::Look`], which the
//! caller supplies.

use std::collections::{BTreeMap, BTreeSet};

use crate::checks::counted::Counted;
use crate::checks::shown::Place;
use crate::checks::{About, Fill, Sentence};
use crate::devices::network;
use ecad_model::document::effect::Effect;
use ecad_model::{DeviceId, Document, ObjectRef};
use serde_json::{Value, json};

use crate::plc::commands::nodes::{AddressRange, NodeEntry, NodePlan, SlotPlan};
use crate::plc::*;
use ecad_model::look::Look;

/// Whether any of `effects` can change the model, looked up in `doc` (the state before them, then the state after). Those
/// that say so by themselves (the project's own data) are asked before those whose devices and nets have to be looked up,
/// and each net is gone through once, however many of its devices and wires they name.
pub(crate) fn touched(doc: &Document, effects: &ecad_model::document::effect::Effects<'_>) -> bool {
    use Effect as E;
    let clear = std::cell::RefCell::new(BTreeSet::new());
    let looked_up = |e: &Effect<'_>| {
        matches!(e, E::Device { .. } | E::DeviceDefinition { .. } | E::ConnectionPoint { .. } | E::Rep { .. } | E::Item { .. } | E::Wire { .. })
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
        Effect::Wire { before, after, .. } => before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()).any(|t| at(*t)),
        Effect::Aid { id, before, after } => {
            let named = before.iter().chain(after.iter()).filter_map(|a| a.continuation_name());
            doc.connection_points_of(*id).any(|(t, _)| at(t))
                || named.into_iter().any(|n| on_net(ecad_model::Node::Name(ecad_model::connectivity::name_key(n.as_str()))))
        }
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, .. }
        | Effect::Page { .. }
        | Effect::Folder { .. }
        | Effect::Definition { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. } => true,
        Effect::Style { catalogue, .. } => {
            !matches!(catalogue, ecad_model::StyleCatalogue::Wire | ecad_model::StyleCatalogue::Cable | ecad_model::StyleCatalogue::Gland)
        }
        Effect::Prop { .. }
        | Effect::Layer { .. }
        | Effect::Route { .. }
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
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// The kept PLC model.
#[derive(Debug, Clone, Default)]
pub struct Plc {
    pub nodes: BTreeMap<DeviceId, NodeData>,
    pub slots: BTreeMap<DeviceId, SlotData>,
    /// The slots whose `plc.node` holds each ID (valid or not): a node's slots without a scan.
    pub naming: BTreeMap<DeviceId, BTreeSet<DeviceId>>,
    /// Checks rows by group, worked out for the groups an update touched.
    checks: BTreeMap<Group, Vec<Check>>,
    /// Slots in no node (the `no-node` count row).
    no_node: BTreeSet<DeviceId>,
    /// The nodes of each CPU, its own first; a node with no CPU is alone.
    pub by_cpu: BTreeMap<DeviceId, Vec<DeviceId>>,
    /// Each slot's address block, worked out per CPU.
    pub blocks: BTreeMap<DeviceId, address::Block>,
    /// Used channels without an address, by node (the `no-address` count row).
    no_address: BTreeMap<Group, Vec<(DeviceId, u32)>>,
    /// The I/O test sheet's slots and rows.
    tests: PerWidth<Vec<testsheet::Group>>,
}

/// What is laid out for a drawing area of one width, made when first asked for and kept with the model.
#[derive(Debug)]
struct PerWidth<T>(std::sync::Mutex<BTreeMap<u32, std::sync::Arc<T>>>);

impl<T> Default for PerWidth<T> {
    fn default() -> Self {
        PerWidth(std::sync::Mutex::default())
    }
}

impl<T> Clone for PerWidth<T> {
    /// Empty: the copy makes its own.
    fn clone(&self) -> Self {
        PerWidth::default()
    }
}

impl<T> PerWidth<T> {
    /// What `make` makes for an area `scale` as wide as A3's.
    fn get(&self, scale: f64, make: impl FnOnce() -> T) -> std::sync::Arc<T> {
        let key = (scale * 10_000.0).round() as u32;
        let kept = || self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(made) = kept().get(&key) {
            return made.clone();
        }
        let made = std::sync::Arc::new(make());
        kept().insert(key, made.clone());
        made
    }
}

impl PartialEq for Plc {
    fn eq(&self, o: &Self) -> bool {
        self.nodes == o.nodes
            && self.slots == o.slots
            && self.naming == o.naming
            && self.checks == o.checks
            && self.no_node == o.no_node
            && self.by_cpu == o.by_cpu
            && self.blocks == o.blocks
            && self.no_address == o.no_address
    }
}

impl Plc {
    /// The whole model, from scratch (open, reload, first show), with text measured in `m`.
    pub fn build_with(doc: &Document, m: &dyn Look) -> Plc {
        let mut p = Plc::default();
        let all: Vec<DeviceId> = doc.tagged().map(|(_, c)| c).collect();
        let mut groups = BTreeSet::new();
        for c in all {
            p.set(doc, c, &mut groups);
        }
        // A node's addresses follow those of its CPU's other nodes, so every block is there before any is checked.
        let cpus: BTreeSet<DeviceId> = p.nodes.values().map(|r| r.cpu).collect();
        for cpu in cpus {
            p.by_cpu.insert(cpu, node::nodes_of(doc, cpu));
            p.blocks.extend(address::blocks(doc, cpu));
        }
        let mut on = draw::PageRuns::default();
        for g in groups {
            p.set_checks(doc, g, &mut on, m);
        }
        p
    }

    /// Node `node` with its slots, their channels and addresses, read from `doc` alone: no other node's slots, and no checks.
    pub fn of_node(doc: &Document, node: DeviceId) -> Plc {
        let mut p = Plc::default();
        let mut groups = BTreeSet::new();
        for c in std::iter::once(node).chain(doc.plc_slots(node)) {
            p.set(doc, c, &mut groups);
        }
        if p.nodes.contains_key(&node) {
            p.blocks = address::blocks(doc, node::cpu_of(doc, node));
        }
        p
    }

    /// Add device `c` (a node, a slot, or neither) and note the check groups it touches.
    fn set(&mut self, doc: &Document, c: DeviceId, groups: &mut BTreeSet<Group>) {
        if !doc.devices().get(&c).is_some_and(is_plc) {
            return;
        }
        let tag = crate::devices::tags::tag_words(doc, c);
        groups.insert(c);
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
            groups.insert(x);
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

    /// Work out group `g`'s Checks rows.
    fn set_checks(&mut self, doc: &Document, g: Group, on: &mut draw::PageRuns, m: &dyn Look) {
        if self.nodes.contains_key(&g) {
            let of = self.no_address_of(doc, g);
            if !of.is_empty() {
                self.no_address.insert(g, of);
            }
        }
        let rows = self.group_checks(doc, g, on, m);
        if !rows.is_empty() {
            self.checks.insert(g, rows);
        }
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

    fn tag_of(&self, c: DeviceId) -> String {
        self.slots.get(&c).map(|x| x.tag.clone()).or_else(|| self.nodes.get(&c).map(|x| x.tag.clone())).unwrap_or_else(|| "?".into())
    }

    /// The next number of node `r` free for a slot of type `ty` in the model.
    pub(crate) fn next_free(&self, r: DeviceId, ty: SlotKind) -> Option<u32> {
        let node = self.nodes.get(&r)?;
        let taken: BTreeSet<u32> =
            self.naming.get(&r).into_iter().flatten().filter_map(|c| self.slots.get(c)).filter_map(|c| c.slot_number).collect();
        (if ty.starts_node() { 0 } else { node.first }..=node.last()).find(|s| !taken.contains(s))
    }

    /// How many slots node `r` needs for slot `slot` to be within them: `None` when more would not reach it.
    fn slots_to_reach(r: &NodeData, slot: &SlotData) -> Option<u32> {
        let n = slot.slot_number?.checked_sub(r.first)?.saturating_add(1);
        (n > r.slots && n <= node::MAX_SLOT).then_some(n)
    }

    /// The buttons of a slot outside its node's slots: only those that can do something.
    fn slot_range_fix(&self, r: &NodeData, slot: &SlotData) -> Option<Fix> {
        let (raise, free) = (Self::slots_to_reach(r, slot).is_some(), self.next_free(r.id, slot.ty).is_some());
        (raise || free).then_some(Fix::Plc(slot.id, PlcFix::SlotRange { raise, free }))
    }

    fn group_checks(&self, doc: &Document, g: Group, on: &mut draw::PageRuns, m: &dyn Look) -> Vec<Check> {
        let mut out = Vec::new();
        if let Some(slot) = self.slots.get(&g) {
            self.channel_checks(doc, slot, &mut out);
            Self::common_checks(doc, slot, &mut out);
            // The slot on its pages.
            draw::through_checks(doc, slot.id, &slot.tag, on, m, &mut out);
            let address = |i| if slot.is_not_used(i) { None } else { self.address_of(slot.id, i).0 };
            draw::wide_checks(doc, slot.id, &slot.tag, address, on, m, &mut out);
        }
        if let Some(slot) = self.slots.get(&g)
            && matches!(slot.node, NodeRef::Missing(_))
        {
            out.push(Check {
                kind: Kind::NodeMissing,
                page: slot.page,
                at: None,
                object: Object::Device(slot.id),
                said: Sentence::new("{slot} names a node that is not in the project").with("slot", Fill::own(slot.tag.clone())),
                fix: Some(Fix::Plc(slot.id, PlcFix::NodeMissing)),
            });
        }
        let Some(node) = self.nodes.get(&g) else { return out };
        let mut by_slot: BTreeMap<u32, Vec<&SlotData>> = BTreeMap::new();
        for slot in self.naming.get(&g).into_iter().flatten().filter_map(|c| self.slots.get(c)) {
            match slot.slot_number {
                Some(s) if node.has_slot(slot) => by_slot.entry(s).or_default().push(slot),
                Some(s) => out.push(Check {
                    kind: Kind::SlotRange,
                    page: slot.page,
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot} has slot number {slot_number}; {node} has slots {first}–{last}")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("slot_number", s)
                        .with("node", Fill::name(About::Device(node.id), node.tag.clone()))
                        .with("first", node.first)
                        .with("last", node.last()),
                    fix: self.slot_range_fix(node, slot),
                }),
                None => out.push(Check {
                    kind: Kind::SlotRange,
                    page: slot.page,
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot} is in {node} but has no slot number")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("node", Fill::name(About::Device(node.id), node.tag.clone())),
                    fix: self.slot_range_fix(node, slot),
                }),
            }
        }
        if node.cpu == node.id {
            self.address_checks(doc, node, &mut out);
        }
        let mut cpus: Vec<&SlotData> =
            self.naming.get(&g).into_iter().flatten().filter_map(|c| self.slots.get(c)).filter(|s| s.ty == SlotKind::Cpu).collect();
        cpus.sort_by_key(|s| (s.slot_number.is_none(), s.slot_number, s.id));
        if let Some(second) = cpus.get(1) {
            let tags: Vec<&str> = cpus.iter().map(|s| s.tag.as_str()).collect();
            out.push(Check {
                kind: Kind::SecondCpu,
                page: second.page,
                at: None,
                object: Object::Device(second.id),
                said: Sentence::new("{node} has {n} CPUs: {cpus}")
                    .with("node", Fill::name(About::Device(node.id), node.tag.clone()))
                    .with("n", cpus.len())
                    .with("cpus", Fill::names(cpus.iter().map(|s| About::Device(s.id)), tags.join(", "))),
                fix: None,
            });
        }
        for (s, mut slots) in by_slot {
            if slots.len() < 2 {
                continue;
            }
            slots.sort_by(|a, b| (a.tag.as_str(), a.id).cmp(&(b.tag.as_str(), b.id)));
            // By their own tags: one slot number is one name where the project names slots by their slot number.
            let names: Vec<String> =
                slots.iter().map(|c| doc.devices().get(&c.id).and_then(ecad_model::Device::tag_shown).unwrap_or_else(|| c.tag.clone())).collect();
            for later in slots.iter().skip(1) {
                out.push(Check {
                    kind: Kind::SlotTwice,
                    page: later.page,
                    at: None,
                    object: Object::Device(later.id),
                    said: Sentence::new("{node} slot {slot_number} is given to {slots}")
                        .with("node", Fill::name(About::Device(node.id), node.tag.clone()))
                        .with("slot_number", s)
                        .with("slots", Fill::names(slots.iter().map(|c| About::Device(c.id)), names.join(", "))),
                    fix: self.next_free(node.id, later.ty).map(|_| Fix::Plc(later.id, PlcFix::NextFreeSlot)),
                });
            }
        }
        out
    }

    /// Rows of one slot: a common with no wire, drawn or not, though a channel it serves is used.
    fn common_checks(doc: &Document, slot: &SlotData, out: &mut Vec<Check>) {
        use ecad_model::objects::slot_terminals::TerminalRole;
        let commons: Vec<_> = terminals::own(doc, slot.id).into_iter().filter(|(x, _)| x.role == TerminalRole::Common).collect();
        if commons.is_empty() {
            return;
        }
        let conn = doc.connectivity();
        let points: BTreeMap<&str, ecad_model::ConnectionPointId> =
            doc.connection_points_of(slot.id).filter_map(|(t, x)| Some((x.label.as_deref()?, t))).collect();
        for (x, served) in commons {
            let used: Vec<u16> =
                served.iter().copied().filter(|i| slot.chans.get(&u32::from(*i)).is_some_and(|ch| ch.used && !ch.not_used)).collect();
            let point = points.get(x.name.as_str()).copied();
            if used.is_empty() || point.is_some_and(|t| is_wired(conn, t)) {
                continue;
            }
            let shown = point.and_then(|t| doc.representations_showing(t).next());
            out.push(Check {
                kind: Kind::CommonUnwired,
                page: shown.map(|(_, r)| r.page).or(slot.page),
                at: shown.and_then(|(_, r)| crate::devices::tags::rep_definition(doc, r)).map(|(_, pl)| pl.origin),
                object: Object::Device(slot.id),
                said: match used.as_slice() {
                    [one] => Sentence::new("{slot} common {terminal} has no wire; its channel {channel} is used")
                        .with("channel", u32::from(*one).saturating_add(slot.first)),
                    _ => Sentence::new("{slot} common {terminal} has no wire; its channels {channels} are used")
                        .with("channels", Fill::own(terminals::served_words(doc, slot.id, &used))),
                }
                .with("slot", Fill::own(slot.tag.clone()))
                .with("terminal", Fill::own(x.name.to_string())),
                fix: None,
            });
        }
    }

    /// Rows of one slot: a channel drawn twice, beyond the count, or by a
    /// symbol for another kind of channel. None for a channel stated not used.
    fn channel_checks(&self, doc: &Document, slot: &SlotData, out: &mut Vec<Check>) {
        let first = channels::first_number(doc, slot.id);
        let place = |rid: ecad_model::RepresentationId| -> String {
            let Some(r) = doc.representations().get(&rid) else { return "?".into() };
            let at = crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| pl.origin);
            at.and_then(|a| ecad_model::connectivity::wiring::place(doc, r.page, a))
                .map_or_else(|| crate::references::cables::page_number_words(doc, r.page), |p| p.text(doc.settings().reference_style()))
        };
        let mut highest: Option<u32> = None;
        for (i, ch) in slot.chans.iter().filter(|(_, ch)| !ch.not_used) {
            if let Some(range) = ch.range.as_ref().filter(|_| slot.has_flat_range(*i)) {
                out.push(Check {
                    kind: Kind::ChannelRange,
                    page: ch.cells.first().map(|(_, page, _)| *page).or(slot.page),
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot} channel {channel}: the minimum and maximum of {range} are the same")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("channel", i + first)
                        .with("range", range.to_string()),
                    fix: None,
                });
            }
            if ch.points.is_empty() {
                continue;
            }
            if ch.cells.len() > 1 {
                let places: Vec<String> = ch.cells.iter().take(4).map(|(r, _, _)| place(*r)).collect();
                let (r, page, _) = ch.cells.get(1).copied().unwrap_or((ch.cells[0].0, ch.cells[0].1, None));
                let _ = r;
                out.push(Check {
                    kind: Kind::ChannelTwice,
                    page: Some(page),
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot} channel {channel} is drawn twice ({places})")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("channel", i + first)
                        .with("places", Fill::names(ch.cells.iter().map(|(r, _, _)| About::Symbol(*r)), places.join(", "))),
                    fix: Some(Fix::Plc(slot.id, PlcFix::ChannelTwice(*i))),
                });
            }
            if *i >= slot.channels {
                highest = Some(highest.map_or(*i, |h| h.max(*i)));
            }
            // How a temperature is wired is the person's choice; an input drawn as an output is not.
            let kind = slot.signal(*i).map(Signal::kind);
            for (_, page, w) in &ch.cells {
                if let (Some(w), Some(kind)) = (w, kind)
                    && w.kind() != kind
                {
                    out.push(Check {
                        kind: Kind::ChannelType,
                        page: Some(*page),
                        at: None,
                        object: Object::Device(slot.id),
                        said: Sentence::new("{slot} channel {channel} is {noun}; it is drawn as {drawn}")
                            .with("slot", Fill::own(slot.tag.clone()))
                            .with("channel", i + first)
                            .with("noun", Fill::Word(signals::kind_noun(kind)))
                            .with("drawn", Fill::Word(signals::kind_noun(w.kind()))),
                        fix: None,
                    });
                }
            }
        }
        if let Some(h) = highest {
            out.push(Check {
                kind: Kind::ChannelOver,
                page: slot.page,
                at: None,
                object: Object::Device(slot.id),
                said: Sentence::new("{slot} has channel {channel} drawn; it has {n} channels")
                    .with("slot", Fill::own(slot.tag.clone()))
                    .with("channel", h + first)
                    .with("n", slot.channels),
                fix: (h < node::MAX_CHANNELS).then_some(Fix::Plc(slot.id, PlcFix::ChannelOver(h))),
            });
        }
    }

    /// Rows of the nodes of one CPU, the one of node `node`: blocks that overlap or overflow, an address
    /// given twice.
    fn address_checks(&self, doc: &Document, node: &NodeData, out: &mut Vec<Check>) {
        let slots: Vec<&SlotData> = self.by_cpu.get(&node.id).into_iter().flatten().flat_map(|n| self.slots_of(*n)).collect();
        for slot in &slots {
            if self.blocks.get(&slot.id).is_some_and(|b| b.overflow) {
                out.push(Check {
                    kind: Kind::AddressOverflow,
                    page: slot.page,
                    at: None,
                    object: Object::Device(slot.id),
                    said: Sentence::new("{slot}'s block passes byte {byte}")
                        .with("slot", Fill::own(slot.tag.clone()))
                        .with("byte", address::MAX_BYTE),
                    fix: Some(Fix::Plc(slot.id, PlcFix::Unpin)),
                });
            }
        }
        for output in [false, true] {
            let spans: Vec<(&SlotData, (u32, u32))> = slots
                .iter()
                .filter_map(|c| {
                    let b = self.blocks.get(&c.id)?;
                    Some((*c, if output { b.output? } else { b.input? }))
                })
                .collect();
            let free = spans.iter().map(|(_, (a, b))| a.saturating_add(*b)).max().unwrap_or(0);
            // The row goes on the later slot in node and slot order, naming the first earlier one it overlaps. One that
            // starts after all before it end overlaps none.
            let mut end = 0;
            for (k, (later, (s, n))) in spans.iter().enumerate() {
                let clear = *s >= end;
                end = end.max(s.saturating_add(*n));
                if clear {
                    continue;
                }
                let style = later.style.unwrap_or(address::Style::None);
                let earlier = spans.iter().take(k).find(|(_, (s2, n2))| s2.saturating_add(*n2) > *s && *s2 < s.saturating_add(*n));
                if let Some((e, span)) = earlier {
                    let dir = Fill::Word(if output { "outputs" } else { "inputs" });
                    out.push(Check {
                        kind: Kind::AddressOverlap,
                        page: later.page,
                        at: None,
                        object: Object::Device(later.id),
                        said: Sentence::new("{later} {dir} {block} overlap {earlier} {dir} {earlier_block} ({node})")
                            .with("later", Fill::own(later.tag.clone()))
                            .with("dir", dir)
                            .with("block", address::block_words(style, output, (*s, *n)))
                            .with("earlier", Fill::name(About::Device(e.id), e.tag.clone()))
                            .with("earlier_block", address::block_words(style, output, *span))
                            .with("node", Fill::name(About::Device(node.id), node.tag.clone())),
                        fix: Some(Fix::Plc(later.id, PlcFix::Overlap { output, free })),
                    });
                }
            }
        }
        // An address given twice on this CPU (at least one of them typed).
        // One address however it is written: `%I2.0` and `I2.0`.
        let mut seen: BTreeMap<String, (String, Vec<(&SlotData, u32, bool)>)> = BTreeMap::new();
        for slot in &slots {
            let typed: BTreeSet<u32> = slot.chans.iter().filter(|(_, ch)| ch.typed.is_some()).map(|(i, _)| *i).collect();
            for i in 0..slot.channels.max(slot.chans.keys().next_back().map_or(0, |x| x + 1)) {
                if slot.is_not_used(i) {
                    continue;
                }
                let (a, t) = self.address_of(slot.id, i);
                // A channel that goes both ways has an output address beside its input one.
                let both = slot.signal(i).is_some_and(|s| s.direction() == Direction::Both);
                let second = if both { self.automatic(slot.id, i, true).map(|a| (a, false)) } else { None };
                for (a, t) in a.map(|a| (a, t || typed.contains(&i))).into_iter().chain(second) {
                    seen.entry(addressing::same_address(&a)).or_insert_with(|| (a, Vec::new())).1.push((slot, i, t));
                }
            }
        }
        for (a, who) in seen.into_values() {
            if who.len() < 2 || !who.iter().any(|(_, _, t)| *t) {
                continue;
            }
            let words: Vec<Sentence> = who
                .iter()
                .take(4)
                .map(|(c, i, t)| {
                    if *t { Sentence::new("{slot} channel {channel} (typed)") } else { Sentence::new("{slot} channel {channel}") }
                        .with("slot", Fill::name(About::Device(c.id), c.tag.clone()))
                        .with("channel", i + channels::first_number(doc, c.id))
                })
                .collect();
            if let Some((c, i, _)) = who.iter().find(|(_, _, t)| *t) {
                out.push(Check {
                    kind: Kind::AddressTwice,
                    page: c.page,
                    at: None,
                    object: Object::Device(c.id),
                    said: Sentence::new("{address} is the address of {channels}").with("address", a).with("channels", Fill::Saids(words)),
                    fix: Some(Fix::Plc(c.id, PlcFix::ClearTyped(*i))),
                });
            }
        }
    }

    /// The Checks rows about each node and slot.
    pub(crate) fn group_rows(&self) -> &BTreeMap<Group, Vec<Check>> {
        &self.checks
    }

    /// The Checks rows about them together: how many are in no node or have no address, and the names channels share.
    pub(crate) fn project_rows(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let n = self.no_node.len();
        if n > 0 {
            let said = if n == 1 { Sentence::new("1 PLC slot is in no node") } else { Sentence::new("{n} PLC slots are in no node").with("n", n) };
            let of: Counted = self.no_node.iter().map(|c| About::Device(*c)).collect();
            out.push(Check {
                kind: Kind::NoNode,
                page: None,
                at: None,
                object: Object::None,
                said: said.counting(of),
                fix: Some(Fix::Plc(DeviceId(0), PlcFix::NoNode)),
            });
        }
        out.extend(self.signal_checks());
        let n = self.no_address.values().map(Vec::len).sum::<usize>();
        if n > 0 {
            let said =
                if n == 1 { Sentence::new("1 used channel has no address") } else { Sentence::new("{n} used channels have no address").with("n", n) };
            let channels = self.no_address.values().flatten();
            let of: Counted = channels.flat_map(|(c, i)| [Place::About(About::Device(*c)), Place::Channel(*c, *i)]).collect();
            out.push(Check {
                kind: Kind::NoAddress,
                page: None,
                at: None,
                object: Object::None,
                said: said.counting(of),
                fix: Some(Fix::Plc(DeviceId(0), PlcFix::NoAddress)),
            });
        }
        out
    }

    /// Rows: a tag two channels
    /// of one PLC share (possible after a merge or a raw `setprop`), and a tag an export leaves
    /// out. Worked out from the kept model when asked; bounded by its channels.
    fn signal_checks(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let format: &dyn tagtable::TagFormat = &tagtable::GenericCsv;
        let mut by_plc: BTreeMap<Option<DeviceId>, BTreeMap<String, Vec<(&SlotData, u32)>>> = BTreeMap::new();
        for slot in self.slots.values().filter(|c| c.has_channels) {
            let plc = self.cpu_of(slot);
            for (i, ch) in slot.chans.iter().filter(|(_, ch)| !ch.not_used) {
                let Some(t) = &ch.plc_variable else { continue };
                by_plc.entry(plc).or_default().entry(signals::name_key(t)).or_default().push((slot, *i));
                if !format.name_ok(t) {
                    out.push(Check {
                        kind: Kind::PlcVariableChars,
                        page: slot.page,
                        at: None,
                        object: Object::Device(slot.id),
                        said: Sentence::new("{slot} channel {channel}").with("slot", Fill::own(slot.tag.clone())).with("channel", i + slot.first),
                        fix: Some(Fix::Plc(slot.id, PlcFix::Rename(*i))),
                    });
                }
            }
        }
        for tags in by_plc.values() {
            for holders in tags.values().filter(|h| h.len() > 1) {
                let words = |(c, i): &(&SlotData, u32)| {
                    Sentence::new("{slot} channel {channel}")
                        .with("slot", Fill::name(About::Device(c.id), c.tag.clone()))
                        .with("channel", i + c.first)
                };
                for (k, h) in holders.iter().enumerate() {
                    let others: Vec<Sentence> = holders.iter().enumerate().filter(|(j, _)| *j != k).take(3).map(|(_, o)| words(o)).collect();
                    let tag = h.0.chans.get(&h.1).and_then(|x| x.plc_variable.clone()).unwrap_or_default();
                    out.push(Check {
                        kind: Kind::PlcVariableTwice,
                        page: h.0.page,
                        at: None,
                        object: Object::Device(h.0.id),
                        said: Sentence::new("{channel}: \"{tag}\" is also the PLC variable of {others}")
                            .with("channel", words(h))
                            .with("tag", tag)
                            .with("others", Fill::Saids(others)),
                        fix: Some(Fix::Plc(h.0.id, PlcFix::Rename(h.1))),
                    });
                }
            }
        }
        out
    }

    /// The buttons of a PLC Checks row's fix, each a label, a command and its parameters. The parameters stay
    /// JSON: they are another command's params (`plcslot`, `plcchannel`, `plcaddress`, `setprop`), as a Checks
    /// row's fix carries them. Empty when the row's slot is gone.
    pub(crate) fn fix_commands(&self, c: DeviceId, fix: PlcFix) -> Vec<(String, &'static str, Value)> {
        let tag = self.tag_of(c);
        match fix {
            PlcFix::NextFreeSlot => {
                let Some(slot) = self.slots.get(&c) else { return Vec::new() };
                let NodeRef::Node(r) = slot.node else { return Vec::new() };
                match self.next_free(r, slot.ty) {
                    Some(s) => vec![(format!("Move {tag} to slot {s}"), "plcslot", json!({"slot": c.hex(), "slot_number": s}))],
                    None => Vec::new(),
                }
            }
            PlcFix::NodeMissing => vec![
                (format!("Put {tag} in node…"), "plcslot", json!({"slot": c.hex()})),
                ("Take out of node".to_string(), "plcslot", json!({"slot": c.hex(), "node": null})),
            ],
            PlcFix::SlotRange { .. } => {
                let Some(slot) = self.slots.get(&c) else { return Vec::new() };
                let NodeRef::Node(r) = slot.node else { return Vec::new() };
                let Some(node) = self.nodes.get(&r) else { return Vec::new() };
                let mut out = Vec::new();
                if let Some(n) = Self::slots_to_reach(node, slot) {
                    out.push((
                        format!("Raise {} to {n} slots", node.tag),
                        "setprop",
                        json!({"device": r.hex(), "key": crate::defaults::plc::SLOTS.key, "value": n.to_string()}),
                    ));
                }
                if let Some(s) = self.next_free(r, slot.ty) {
                    out.push((format!("Move to slot {s}"), "plcslot", json!({"slot": c.hex(), "slot_number": s})));
                }
                out
            }
            PlcFix::ChannelTwice(i) => {
                let Some(slot) = self.slots.get(&c) else { return Vec::new() };
                let free = (0..channels::MAX_INDEX).find(|j| !slot.chans.get(j).is_some_and(|x| !x.points.is_empty())).unwrap_or(0);
                let (first, i_shown) = (self.first_of(c), i);
                vec![(
                    format!("Move to channel {}", free + first),
                    "plcchannel",
                    json!({"slot": c.hex(), "channel": i_shown + first, "move_to": free + first}),
                )]
            }
            PlcFix::ChannelOver(h) => {
                let n = h.saturating_add(1);
                if n > node::MAX_CHANNELS {
                    return Vec::new();
                }
                vec![(format!("Raise to {n} channels"), "setprop", json!({"device": c.hex(), "key": node::CHANNELS_KEY, "value": n.to_string()}))]
            }
            PlcFix::Overlap { output, free } => {
                let start = if output { "output_start" } else { "input_start" };
                vec![
                    (format!("Move {tag} after the others (pin at byte {free})"), "plcaddress", json!({"slot": c.hex(), start: free})),
                    (format!("Unpin {tag}"), "plcaddress", json!({"slot": c.hex(), start: null})),
                ]
            }
            PlcFix::Unpin => vec![(format!("Unpin {tag}"), "plcaddress", json!({"slot": c.hex(), "input_start": null, "output_start": null}))],
            PlcFix::ClearTyped(i) => {
                let first = self.first_of(c);
                vec![("Clear the typed address".to_string(), "plcchannel", json!({"slot": c.hex(), "channel": i + first, "address": null}))]
            }
            PlcFix::NoAddress => self
                .nodes_by_tag()
                .into_iter()
                .filter(|r| self.no_address.contains_key(&r.id))
                .map(|r| (format!("Set {}'s address style", r.tag), "plcaddress", json!({"node": r.id.hex(), "style": "byte.bit"})))
                .collect(),
            PlcFix::Rename(_) => Vec::new(),
            PlcFix::NoNode => {
                self.no_node_by_tag().into_iter().map(|c| (format!("Put {} in node…", self.tag_of(c)), "plcslot", json!({"slot": c.hex()}))).collect()
            }
        }
    }

    /// The first channel number of slot `c` as the model last read it.
    fn first_of(&self, c: DeviceId) -> u32 {
        self.slots.get(&c).map_or(0, |x| x.first)
    }

    /// The I/O test sheet's slots and rows on a drawing area `scale` as wide as A3's.
    pub fn test_groups(&self, doc: &Document, scale: f64) -> std::sync::Arc<Vec<testsheet::Group>> {
        let scale = scale.min(1.0);
        self.tests.get(scale, || testsheet::groups(doc, self, scale))
    }

    /// The Checks rows about device `c` (a slot or a node), from its own group, its node's (slot rows sit there) and its
    /// CPU's (address rows).
    pub(crate) fn checks_naming(&self, c: DeviceId) -> impl Iterator<Item = &Check> {
        let node = self.slots.get(&c).and_then(|x| match x.node {
            NodeRef::Node(r) | NodeRef::Missing(r) => Some(r),
            _ => None,
        });
        let own = self.checks.get(&c).into_iter().flatten();
        let cpu = self.nodes.get(&node.unwrap_or(c)).map(|r| r.cpu);
        let more = node.filter(|r| *r != c).and_then(|r| self.checks.get(&r)).into_iter().flatten();
        let of_cpu = cpu.filter(|r| *r != c && Some(*r) != node).and_then(|r| self.checks.get(&r)).into_iter().flatten();
        own.chain(more).chain(of_cpu).filter(move |k| overview::names(&k.object, c))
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

    /// One slot as `plcnodes` lists it.
    pub(crate) fn slot_plan(&self, doc: &Document, c: DeviceId) -> Option<SlotPlan> {
        let slot = self.slots.get(&c)?;
        let tile = overview::slot_tile(doc, self, slot, String::new());
        let (inputs, outputs) = overview::spans(self, slot);
        let node = match slot.node {
            NodeRef::Node(r) => Some(self.tag_of(r)),
            NodeRef::Missing(_) => Some("missing".to_string()),
            NodeRef::None => None,
        };
        let counts = slot.counts();
        let span = |x: Option<(u32, u32)>| x.map(|(s, n)| [s, s.saturating_add(n).saturating_sub(1)]);
        let block = self.blocks.get(&c);
        Some(SlotPlan {
            slot: c,
            tag: slot.tag.clone(),
            plc_type: slot.type_code(),
            node,
            slot_number: slot.slot_number,
            channels: slot.channels,
            used: counts.used,
            reserved: counts.reserved,
            spare: counts.spare,
            not_used: counts.not_used,
            kind_words: slot.kind.english(),
            inputs: span(block.and_then(|b| b.input)),
            outputs: span(block.and_then(|b| b.output)),
            pinned: block.is_some_and(|b| !b.pinned.is_none()),
            manufacturer_part_no: slot.manufacturer_part_no.clone(),
            manufacturer: slot.manufacturer.clone(),
            pages: tile.pages.iter().map(|p| crate::references::cables::page_number(doc, *p)).collect(),
            checks: tile.checks,
            range: AddressRange { inputs, outputs },
        })
    }

    /// One node as `plcnodes` lists it: its slots in order, free ones too, then the slots outside its slots.
    pub(crate) fn node_plan(&self, doc: &Document, r: &NodeData) -> NodePlan {
        let slots = self.slots_of(r.id);
        let mut entries = Vec::new();
        let lowest = slots.iter().filter(|c| r.has_slot(c)).filter_map(|c| c.slot_number).min();
        for s in lowest.map_or(r.first, |n| n.min(r.first))..=r.last() {
            let here: Vec<&&SlotData> = slots.iter().filter(|c| c.slot_number == Some(s) && r.has_slot(c)).collect();
            if here.is_empty() && s >= r.first {
                entries.push(NodeEntry::Free { slot_number: s });
            }
            entries.extend(here.into_iter().filter_map(|c| self.slot_plan(doc, c.id)).map(|c| NodeEntry::Slot(Box::new(c))));
        }
        let outside = slots.iter().filter(|c| !r.has_slot(c));
        entries.extend(outside.filter_map(|c| self.slot_plan(doc, c.id)).map(|c| NodeEntry::Outside(Box::new(c))));
        NodePlan { node: r.id, tag: r.tag.clone(), first: r.first, slot_count: r.slots, slots: entries }
    }
}
