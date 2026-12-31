//! PLC nodes and slots: nodes with numbered slots,
//! slots in them, and the kept `Plc` model the commands, Checks and lists read.
//!
//! # Semantics
//! - A node is a device whose stored type is a node ([`ecad_model::objects::plc::PlcNode`]), a slot one
//!   whose type is a slot ([`ecad_model::objects::plc::PlcSlot`]); a slot's node, slot, channel
//!   groups and channels are its fields. Every change is a `ModifyDevice` ([`edit`]).
//! - The model is kept with the report models: built on first show (`Plc::build`) and built again
//!   from scratch after every commit (3.9 ms on the large project, under the ~5 ms bar, so it keeps no
//!   update map). What changed is found by comparing with the model before.
//!
//! Excludes: the PLC manager and the node overview, any PLC-vendor knowledge.

pub mod address;
pub mod addressing;
pub mod channels;
pub mod commands;
pub mod draw;
pub mod drawn_overview;
pub mod edit;
pub(crate) mod exchange;
pub mod iolist;
pub mod kept;
pub(crate) mod new_slot;
pub mod node;
pub mod overview;
pub mod points;
pub mod rail;
pub(crate) mod runs;
pub mod sheets;
pub mod signals;
pub mod slot_kind;
pub mod tagtable;
pub mod terminals;
pub mod testsheet;
pub mod types;
pub mod variables_only;

use crate::CmdError;
use ecad_model::geometry::units::Degrees;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::plc::{ChannelSafety, Direction, Signal};
use ecad_model::objects::signal_range::SignalRange;
use ecad_model::{DeviceId, Document, ObjectRef, PageId, Subject};

use crate::checks::{Check, Fix, Kind, Object, Sentence};
use crate::language::{Language, Prints};
use node::{NodeRef, SlotKind};

/// What a PLC Checks row's buttons do, with [`Fix::Plc`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlcFix {
    /// `slot-twice`: **Move to slot n** (the next free slot of its node).
    NextFreeSlot,
    /// `node-missing`: **Put in node…**, **Take out of node**.
    NodeMissing,
    /// `slot-range`: **Raise the node's slots**, where that reaches the slot (`raise`), and **Move to slot n**, where one is
    /// free (`free`).
    SlotRange { raise: bool, free: bool },
    /// `no_node`: **Show** the slots in no node, each with **Put in node…**.
    NoNode,
    /// `channel-twice`: **Move to channel n** (the channel's index).
    ChannelTwice(u32),
    /// `channel-over`: **Raise to n channels** (the highest drawn index).
    ChannelOver(u32),
    /// `address-overlap`: **Move after** (pin its inputs or outputs at this byte), **Unpin**.
    Overlap { output: bool, free: u32 },
    /// `address-overflow`: **Unpin**.
    Unpin,
    /// `address-twice`: **Clear the typed address** (the channel's index).
    ClearTyped(u32),
    /// `no-address`: **Show** the nodes with style `none`.
    NoAddress,
    /// `plc-variable-twice`, `plc-variable-chars`: **Rename** (the channel's index). No command: the name is the person's, typed in
    /// the channel's PLC variable cell, which the button opens.
    Rename(u32),
}

/// The PLC type of device `c`, if it is a slot, read from its stored type.
pub fn slot_kind_of(doc: &Document, c: DeviceId) -> Option<SlotKind> {
    SlotKind::of_type(&doc.devices().get(&c)?.device_type)
}

/// The block of every slot in a node, read in one pass (for counting what a change moves).
pub(crate) fn all_blocks(doc: &Document) -> BTreeMap<DeviceId, address::Block> {
    let cpus: BTreeSet<DeviceId> = doc
        .devices()
        .values()
        .filter_map(|x| match &x.device_type {
            ecad_model::DeviceType::PlcSlot(m) => m.node,
            _ => None,
        })
        .filter(|r| edit::node_of(doc, *r).is_some())
        .map(|r| node::cpu_of(doc, r))
        .collect();
    cpus.into_iter().flat_map(|c| address::blocks(doc, c)).collect()
}

/// The slots whose automatic addresses a move of `slot` may shift, before it (a snapshot to compare
/// with [`moved_slots`]).
pub(crate) fn moved_blocks_before(doc: &Document, _slot: DeviceId) -> BTreeMap<DeviceId, address::Block> {
    all_blocks(doc)
}

/// How many slots other than `slot` changed address since `before`.
pub(crate) fn moved_slots(doc: &Document, slot: DeviceId, before: &BTreeMap<DeviceId, address::Block>) -> usize {
    let after = all_blocks(doc);
    let keys: BTreeSet<&DeviceId> = before.keys().chain(after.keys()).collect();
    keys.into_iter()
        .filter(|c| **c != slot)
        .filter(|c| before.get(c).map(|b| (b.input, b.output)) != after.get(c).map(|b| (b.input, b.output)))
        .count()
}

/// The drawn copies of channel `i` of slot `c`: the points of each symbol showing it.
pub fn copies(doc: &Document, c: DeviceId, i: u32) -> Vec<Vec<ecad_model::ConnectionPointId>> {
    let mut by_rep: BTreeMap<ecad_model::RepresentationId, Vec<ecad_model::ConnectionPointId>> = BTreeMap::new();
    let mut loose = Vec::new();
    for (t, _) in doc.connection_points_of(c) {
        if channels::point_of(doc, t).is_some_and(|(j, _)| j == i) {
            match doc.representations_showing(t).next() {
                Some((rid, _)) => by_rep.entry(rid).or_default().push(t),
                None => loose.push(t),
            }
        }
    }
    let mut out: Vec<Vec<ecad_model::ConnectionPointId>> = by_rep.into_values().collect();
    if !loose.is_empty() {
        out.push(loose);
    }
    out
}

/// The most connection points of one net a channel keeps to tell whether what it goes to changed.
const MAX_REACHED: usize = 64;

/// One channel of a slot in the kept model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChannelData {
    /// (role, terminal, pin), roles in cell order; a role twice when the channel is drawn twice.
    pub points: Vec<(ecad_model::ChannelRole, ecad_model::ConnectionPointId, String)>,
    /// The symbols drawing it: (representation, page, how the channel each draws is wired).
    pub cells: Vec<(ecad_model::RepresentationId, PageId, Option<points::Wiring>)>,
    /// A point is on a net with another connection point.
    pub used: bool,
    /// The connection points its nets hold, the first [`MAX_REACHED`] of each, and how many there are.
    pub reached: Vec<ecad_model::ConnectionPointId>,
    pub reaches: usize,
    pub text: Option<String>,
    pub typed: Option<String>,
    /// Its PLC tag and its own safe state.
    pub plc_variable: Option<String>,
    pub safe: Option<String>,
    /// What its value stands for.
    pub range: Option<SignalRange>,
    /// Its own safety, when it is not its slot's to say.
    pub safety: Option<ChannelSafety>,
    /// Stated not to be used: its checks are quiet.
    pub not_used: bool,
}

impl ChannelData {
    /// The text that makes a free channel reserved: its description, else its tag
    /// Typing either reserves it).
    pub fn mark(&self) -> Option<&str> {
        self.text.as_deref().or(self.plc_variable.as_deref())
    }

    /// Used, reserved, spare or not used: the one rule every count and list reads.
    pub fn state(&self) -> ChannelState {
        ChannelState::of(self.used, self.mark(), self.not_used)
    }
}

/// A channel's state; written as its word (`used`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ChannelState {
    /// A wire joins one of its terminals to something else.
    Used,
    /// Not wired, but named (a description or a tag).
    Reserved,
    /// Neither.
    Spare,
    /// Neither, and stated not to be used.
    #[serde(rename = "not_used")]
    NotUsed,
}

impl ChannelState {
    /// The state of a channel `used` or not, named by `text`, stated `not_used` or not.
    pub(crate) fn of(used: bool, text: Option<&str>, not_used: bool) -> ChannelState {
        match (used, text.is_some_and(|t| !t.is_empty())) {
            (true, _) => ChannelState::Used,
            (false, true) => ChannelState::Reserved,
            (false, false) if not_used => ChannelState::NotUsed,
            (false, false) => ChannelState::Spare,
        }
    }

    /// Whether nothing is wired to it or said of it: a spare channel, or one not used.
    pub fn is_free(self) -> bool {
        matches!(self, ChannelState::Spare | ChannelState::NotUsed)
    }

    /// Its word: `used`, `reserved`, `spare` or `not used`.
    pub fn word(self) -> &'static str {
        match self {
            ChannelState::Used => "used",
            ChannelState::Reserved => "reserved",
            ChannelState::Spare => "spare",
            ChannelState::NotUsed => "not used",
        }
    }
}

/// How many channels are used, reserved, spare and not used, of those there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChannelCounts {
    pub used: u32,
    pub reserved: u32,
    pub spare: u32,
    pub not_used: u32,
}

impl ChannelCounts {
    /// Every channel counted.
    pub fn total(self) -> u32 {
        self.used.saturating_add(self.reserved).saturating_add(self.spare).saturating_add(self.not_used)
    }

    /// `9 used, 1 reserved, 6 spare`, and `, 1 not used` when one is.
    pub fn words(self) -> Sentence {
        let said = if self.not_used > 0 {
            Sentence::new("{used} used, {reserved} reserved, {spare} spare, {not_used} not used").with("not_used", self.not_used)
        } else {
            Sentence::new("{used} used, {reserved} reserved, {spare} spare")
        };
        said.with("used", self.used).with("reserved", self.reserved).with("spare", self.spare)
    }
}

impl std::iter::Sum for ChannelCounts {
    fn sum<I: Iterator<Item = ChannelCounts>>(iter: I) -> ChannelCounts {
        iter.fold(ChannelCounts::default(), |a, b| ChannelCounts {
            used: a.used.saturating_add(b.used),
            reserved: a.reserved.saturating_add(b.reserved),
            spare: a.spare.saturating_add(b.spare),
            not_used: a.not_used.saturating_add(b.not_used),
        })
    }
}

/// How many places of a node have a slot in them, of those it has beside its CPU or coupler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SlotCount {
    pub used: u32,
    pub of: u32,
}

impl SlotCount {
    /// `32 slots, 6 used`.
    pub fn words(self) -> Sentence {
        let said = if self.of == 1 { Sentence::new("1 slot, {used} used") } else { Sentence::new("{n} slots, {used} used").with("n", self.of) };
        said.with("used", self.used)
    }
}

/// A node in the kept model. Whatever a list, a tile or a page says of it is here or read as it is drawn: an update
/// redraws a node or a slot whose data here differs, and nothing else.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeData {
    pub id: DeviceId,
    /// The node whose CPU its channels belong to: the one it names, else itself.
    pub cpu: DeviceId,
    pub tag: String,
    /// The type of its CPU, else of its coupler, when it has either.
    pub controller: Option<SlotKind>,
    /// Its first slot and how many slots.
    pub first: u32,
    pub slots: u32,
    pub description: Option<String>,
    /// Where it is, the networks its slots are on and their addresses there, by slot.
    pub location: Option<String>,
    pub network: Option<String>,
    pub address: Option<String>,
    /// How each supply group goes along it, by the slots' tags.
    pub supplies: Vec<rail::Supply>,
}

impl NodeData {
    /// Its last slot.
    pub fn last(&self) -> u32 {
        self.first.saturating_add(self.slots).saturating_sub(1)
    }

    /// Whether slot `slot` has a number that is one of its places: a CPU or a coupler can stand before the first.
    pub fn has_slot(&self, slot: &SlotData) -> bool {
        let first = if slot.ty.starts_node() { 0 } else { self.first };
        slot.slot_number.is_some_and(|s| (first..=self.last()).contains(&s))
    }
}

/// A slot in the kept model, as [`NodeData`] is a node.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotData {
    pub id: DeviceId,
    pub tag: String,
    pub ty: SlotKind,
    /// Its PLC type as a person reads it ([`node::type_name_of`]).
    pub type_name: String,
    pub node: NodeRef,
    pub slot_number: Option<u32>,
    pub channels: u32,
    /// Whether it has channels at all, whatever its type ([`node::has_channels`]).
    pub has_channels: bool,
    pub page: Option<PageId>,
    pub manufacturer_part_no: Option<String>,
    pub manufacturer: Option<String>,
    /// Its channels with points, text or a typed address, by index.
    pub chans: BTreeMap<u32, ChannelData>,
    /// Its first channel number (`plc.channel.first`).
    pub first: u32,
    /// Who states it to be safety-rated, if anyone.
    pub safety: signals::SafetyRated,
    /// Its own description (not the body's name a placement writes).
    pub description: Option<String>,
    /// What it is: `16 outputs, relay`.
    pub kind: crate::checks::Sentence,
    /// Each channel's signal and where it is among the slot's inputs and outputs, by index: those it has, and any drawn or
    /// described beyond them.
    pub signals: Vec<Option<Signal>>,
    pub places: Vec<address::Places>,
    /// How its addresses are written, its own style or its node's (`None`: in no node).
    pub style: Option<address::Style>,
    /// The safe states its outputs take when they have none of their own.
    pub safe_defaults: signals::SafeDefaults,
    /// Its terminals, set on it or its part's, and which of the two; counted when nobody says them.
    pub terminals: Option<ecad_model::objects::slot_terminals::SlotTerminals>,
    pub terminals_from: terminals::Source,
}

impl SlotData {
    /// Used, reserved, spare or not used: channel `i`.
    pub fn state(&self, i: u32) -> ChannelState {
        self.chans.get(&i).map_or(ChannelState::Spare, ChannelData::state)
    }

    /// `DI 16`, or what it has where its channels are not all of its type's kind: `4 DI, 2 DQ, 2 AI`.
    pub fn summary(&self) -> String {
        self.summary_in(Language::English)
    }

    /// [`SlotData::summary`] in `lang`.
    pub(crate) fn summary_in(&self, lang: Language) -> String {
        let has = usize::try_from(self.channels).unwrap_or(usize::MAX);
        node::summary(lang, self.ty, self.type_shown(lang), self.has_channels, self.signals.iter().take(has).flatten())
    }

    /// Its type's name in `lang`; one of a person's own as they typed it.
    pub(crate) fn type_shown(&self, lang: Language) -> &str {
        if self.ty == SlotKind::Custom { &self.type_name } else { lang.say(&self.type_name) }
    }

    /// Its type's code, as a call names it; a type without one by its name.
    pub fn type_code(&self) -> String {
        if SlotKind::ALL.contains(&self.ty) { self.ty.code().to_string() } else { self.type_name.clone() }
    }

    /// What channel `i` carries.
    pub fn signal(&self, i: u32) -> Option<&Signal> {
        self.signals.get(usize::try_from(i).ok()?)?.as_ref()
    }

    /// Whether its channels are of more than one kind, so that a list says each one's.
    pub fn is_mixed(&self) -> bool {
        let mut kinds = self.signals.iter().flatten().map(Signal::kind);
        let first = kinds.next();
        kinds.any(|k| Some(k) != first)
    }

    /// Whether channel `i` is a safety channel: its own, else its slot's. `None`: nobody says.
    pub fn safety_of(&self, i: u32) -> Option<ChannelSafety> {
        let own = self.chans.get(&i).and_then(|c| c.safety);
        own.or_else(|| self.safety.is_rated().then_some(ChannelSafety::Safety))
    }

    /// Whether channel `i`'s range ends where it starts; never of one stated not to be used.
    pub fn has_flat_range(&self, i: u32) -> bool {
        self.chans.get(&i).is_some_and(|c| !c.not_used && c.range.as_ref().is_some_and(SignalRange::is_flat))
    }

    /// Whether channel `i` is stated not to be used.
    pub fn is_not_used(&self, i: u32) -> bool {
        self.chans.get(&i).is_some_and(|c| c.not_used)
    }

    /// Its channels counted: those it has, not one drawn beyond them. None for a slot without channels.
    pub fn counts(&self) -> ChannelCounts {
        if !self.has_channels {
            return ChannelCounts::default();
        }
        // Only the stored channels can be other than spare.
        let n = |s: ChannelState| u32::try_from(self.chans.range(..self.channels).filter(|(_, ch)| ch.state() == s).count()).unwrap_or(u32::MAX);
        let (used, reserved, not_used) = (n(ChannelState::Used), n(ChannelState::Reserved), n(ChannelState::NotUsed));
        let spare = self.channels.saturating_sub(used).saturating_sub(reserved).saturating_sub(not_used);
        ChannelCounts { used, reserved, spare, not_used }
    }
}

/// Whether a wire joins connection point `t` to another.
fn is_wired(conn: &ecad_model::connectivity::Connectivity, t: ecad_model::ConnectionPointId) -> bool {
    conn.net_of_connection_point(t).and_then(|n| conn.net(n)).is_some_and(|n| n.connection_points.len() > 1)
}

/// The group a Checks row belongs to: a node (its slots' slot rows) or a slot (its own rows).
type Group = DeviceId;

/// The page of device `c`'s first representation.
fn first_page(doc: &Document, c: DeviceId) -> Option<PageId> {
    let pages: BTreeSet<PageId> = doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page).collect();
    doc.page_order().iter().find(|p| pages.contains(p)).copied()
}

/// The extra pages a property change on component `c` redraws: a node's tag or
/// slot range shows in its slots' captions.
pub fn pages_touched(doc: &Document, kept: Option<&kept::Plc>, c: DeviceId, key: &str, after: Option<&str>) -> Vec<PageId> {
    if !(key == ecad_model::naming::tag::TAG_KEY || ecad_model::naming::keys::in_area(key, ecad_model::naming::keys::Area::Plc)) {
        return Vec::new();
    }
    // A node's slots from the kept index; a walk only without the models.
    let pages_of = |r: DeviceId| -> Vec<PageId> {
        let slots: Vec<DeviceId> = match kept {
            Some(p) => p.naming.get(&r).into_iter().flatten().copied().collect(),
            None => node::slots_naming(doc, r).into_iter().map(|(c, _)| c).collect(),
        };
        slots.into_iter().flat_map(|slot| doc.representations_of(Subject::Device(slot)).map(|(_, x)| x.page).collect::<Vec<_>>()).collect()
    };
    // Every node of a CPU: its slots' addresses follow those of the nodes before it.
    let pages_of = |r: DeviceId| -> Vec<PageId> { node::nodes_of(doc, node::cpu_of(doc, r)).into_iter().flat_map(pages_of).collect() };
    if edit::node_of(doc, c).is_some() {
        return pages_of(c);
    }
    // A slot's own text or typed address shows on its own cells only.
    if key == ecad_model::naming::tag::TAG_KEY || key.starts_with(channels::CH_PREFIX) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let node::NodeRef::Node(r) = node::node_ref(doc, c) {
        out.extend(pages_of(r));
    }
    if key == node::NODE_KEY
        && let Some(r) = after.and_then(|v| DeviceId::parse(v.trim())).filter(|r| edit::node_of(doc, *r).is_some())
    {
        out.extend(pages_of(r));
    }
    out
}

/// Whether `d` is a PLC node or slot.
pub(crate) fn is_plc(d: &ecad_model::Device) -> bool {
    matches!(d.device_type, ecad_model::DeviceType::PlcNode(_) | ecad_model::DeviceType::PlcSlot(_))
}

/// What of slot `d` its own addresses and those of the slots after it follow: its place, its block and what its channels are.
/// `None` for what is no slot.
pub(crate) fn address_place(d: &ecad_model::Device) -> Option<impl PartialEq + use<>> {
    let ecad_model::DeviceType::PlcSlot(m) = &d.device_type else { return None };
    let kinds: Vec<_> = (0..m.channel_count()).map(|i| m.signal_of(i).map(Signal::kind)).collect();
    let part_no = d.main.as_deref().and_then(|x| x.manufacturer_part_no()).map(ToString::to_string);
    Some((m.node, m.slot_number, m.address, m.channel_bytes, kinds, m.terminals.clone(), part_no))
}

/// The extra pages a `ModifyDevice` of node or slot `c` redraws (the update
/// map: a node's slots' pages (they read its tag and address style), and a
/// slot's old and new node's slots' pages (a slot, count or pinned block moves the addresses of
/// the slots after it, and its terminals say what the rail feeds them).
pub(crate) fn pages_modified(
    doc: &Document, kept: Option<&kept::Plc>, c: DeviceId, before: &ecad_model::Device, after: &ecad_model::Device,
) -> Vec<PageId> {
    let pages_of = |r: DeviceId| -> Vec<PageId> {
        let slots: Vec<DeviceId> = match kept {
            Some(p) => p.naming.get(&r).into_iter().flatten().copied().collect(),
            None => node::slots_naming(doc, r).into_iter().map(|(c, _)| c).collect(),
        };
        slots.into_iter().flat_map(|slot| doc.representations_of(Subject::Device(slot)).map(|(_, x)| x.page).collect::<Vec<_>>()).collect()
    };
    let node_of = |d: &ecad_model::Device| match &d.device_type {
        ecad_model::DeviceType::PlcSlot(m) => m.node,
        ecad_model::DeviceType::PlcNode(_) => Some(c),
        _ => None,
    };
    // A slot's own channel data and attributes show on its own pages only.
    if address_place(before).is_some() && address_place(before) == address_place(after) {
        return Vec::new();
    }
    let cpu_of = |d: &ecad_model::Device| match &d.device_type {
        ecad_model::DeviceType::PlcNode(s) => s.cpu,
        _ => None,
    };
    // Every node of the CPU each belongs to, before and after: their slots' addresses follow one another.
    let nodes: BTreeSet<DeviceId> = [node_of(before), node_of(after), cpu_of(before), cpu_of(after)]
        .into_iter()
        .flatten()
        .flat_map(|r| node::nodes_of(doc, node::cpu_of(doc, r)).into_iter().chain([r]))
        .collect();
    nodes.into_iter().flat_map(pages_of).collect()
}

/// Slot `c`'s name when the project names slots by their slot number (`plc.slot.tag` is `slot`) and it is in a
/// node's slot: the node's tag with the slot name after it (`-N01S02`). `None` otherwise: the
/// slot is then named by its own tag.
pub fn slot_tag(doc: &Document, c: DeviceId) -> Option<String> {
    let (node::NodeRef::Node(r), Some(slot_number)) = (node::node_ref(doc, c), node::slot_number_of(doc, c)) else { return None };
    slot_tag_at(doc, r, slot_number)
}

/// [`slot_tag`] of a slot at `number` of node `r`, there or about to be.
pub fn slot_tag_at(doc: &Document, r: DeviceId, slot_number: u32) -> Option<String> {
    let p = ecad_model::registry::Scope::project();
    if ecad_model::registry::resolve(doc, &crate::defaults::plc::SLOT_TAG, p).choice() != Some(crate::defaults::plc::SlotTag::Slot) {
        return None;
    }
    let node_tag = doc.devices().get(&r).and_then(ecad_model::Device::tag_shown).unwrap_or_else(|| "?".into());
    let name = ecad_model::registry::resolve(doc, &crate::defaults::plc::SLOT_NAME, p)
        .text()
        .replace("{slot_number:02}", &format!("{slot_number:02}"))
        .replace("{slot_number}", &slot_number.to_string());
    Some(format!("{node_tag}{name}"))
}

/// The tag slot `c` prints with when it is the first of its node and the project leaves that slot's number off the drawing:
/// its node's. `None` for any other.
pub(crate) fn first_slot_tag(doc: &Document, c: DeviceId) -> Option<String> {
    let node::NodeRef::Node(r) = node::node_ref(doc, c) else { return None };
    let shown = ecad_model::registry::resolve(doc, &crate::defaults::plc::SLOT_FIRST_SHOW, ecad_model::registry::Scope::project()).flag();
    if shown || doc.plc_slots(r).next() != Some(c) {
        return None;
    }
    slot_tag(doc, c)?;
    doc.devices().get(&r)?.tag_shown()
}

/// Slot `c`'s caption and whether it is shown: the registry pattern with the
/// node's tag and the slot, when the slot is in a node; `None` otherwise. `plc.text.caption.show`
/// is read at the slot's level.
pub fn caption(doc: &Document, c: DeviceId) -> Option<(String, bool)> {
    let (node::NodeRef::Node(r), Some(slot_number)) = (node::node_ref(doc, c), node::slot_number_of(doc, c)) else { return None };
    let at = ecad_model::registry::Scope { component: Some(c), ..ecad_model::registry::Scope::project() };
    let pattern = ecad_model::registry::resolve(doc, &crate::defaults::plc::CAPTION, at).text();
    let shown = ecad_model::registry::resolve(doc, &crate::defaults::plc::CAPTION_SHOW, at).flag();
    let text = pattern
        .replace("{node}", &crate::devices::tags::tag_words(doc, r))
        .replace("{slot_number:02}", &format!("{slot_number:02}"))
        .replace("{slot_number}", &slot_number.to_string());
    Some((text, shown))
}

/// The caption text of representation `r` of slot `c` at `pl`, when `r` shows the slot's body and
/// the slot is in a slot.
pub fn caption_text(
    doc: &Document, c: DeviceId, rep: ecad_model::RepresentationId, r: &ecad_model::Representation, pl: &ecad_model::Placement,
    m: &dyn ecad_model::look::Look,
) -> Option<crate::devices::texts::PageText> {
    let s = crate::devices::tags::rep_starter(doc, r)?;
    SlotKind::of_symbol(s)?;
    // A slot named by its slot number already says it on its name block.
    if slot_tag(doc, c).is_some() {
        return None;
    }
    let (value, shown) = caption(doc, c)?;
    let anchor = crate::symbols::anchors::anchors(s).into_iter().find(|a| a.role == crate::symbols::anchors::TextRole::Caption)?;
    let at = pl.apply(anchor.at);
    if !at.is_finite() {
        return None;
    }
    // One kind for height and style, the one `TextOf::Caption` draws in.
    let height = m.text_style(doc, crate::devices::texts::kind_of(crate::devices::texts::TextOf::Caption)).height;
    Some(crate::devices::texts::PageText {
        text: crate::devices::texts::DerivedText {
            rep,
            of: crate::devices::texts::TextOf::Caption,
            value,
            at,
            height,
            halign: ecad_model::TextHAlign::Left,
            valign: ecad_model::TextVAlign::Top,
            aci: None,
            own: None,
            kind: crate::devices::texts::kind_of(crate::devices::texts::TextOf::Caption),
            rotation: ecad_model::TextTurn::Upright,
        },
        shown,
        moved: false,
    })
}

// ---------------------------------------------------------------- Properties

/// Properties ▸ Slot and ▸ Node rows of device `c`: a slot's Node (its tag,
/// never the ID), Slot and Channels; a node's Slots and First slot (its own typed fields, faint when
/// they follow the project's).
pub(crate) fn props_rows(doc: &Document, c: DeviceId, rows: &mut Vec<crate::properties::Row>) {
    let row = |key: &str, label: &str, value: String, inherited: bool, choices: Vec<String>| crate::properties::Row {
        kind: crate::properties::RowKind::Value,
        key: key.into(),
        label: label.into(),
        value,
        editable: true,
        inherited,
        varies: false,
        choices,
        entries: Vec::new(),
        proposal: None,
        tag_state: None,
        place: crate::properties::DevicePlace::Notes,
        says: Vec::new(),
        below: None,
        by_hand: false,
    };
    if let Some(own) = edit::node_of(doc, c) {
        let (first, n) = node::slot_range(doc, c);
        if !node::has_cpu(doc, c) {
            let mut choices: Vec<String> = node::cpus(doc).into_iter().take(64).map(|r| crate::devices::tags::tag_words(doc, r)).collect();
            choices.push("None".into());
            rows.push(row(node::CPU_KEY, "CPU", cpu_words(doc, c), false, choices));
        }
        rows.push(row(crate::defaults::plc::SLOTS.key, "Slots", n.to_string(), own.slots.is_none(), Vec::new()));
        rows.push(row(crate::defaults::plc::SLOT_FIRST.key, "First slot", first.to_string(), own.first_slot.is_none(), vec!["0".into(), "1".into()]));
        return;
    }
    if edit::slot_of(doc, c).is_none() {
        return;
    }
    let mut choices: Vec<String> = node::nodes(doc).into_iter().take(64).map(|r| crate::devices::tags::tag_words(doc, r)).collect();
    choices.push("None".into());
    let node_value = match node::node_ref(doc, c) {
        NodeRef::Node(r) => crate::devices::tags::tag_words(doc, r),
        NodeRef::Missing(_) => "(missing node)".into(),
        NodeRef::None => "None".into(),
    };
    rows.push(row(node::NODE_KEY, "Node", node_value, false, choices));
    rows.push(row(node::SLOT_KEY, "Slot", node::slot_number_of(doc, c).map(|s| s.to_string()).unwrap_or_default(), false, Vec::new()));
    if node::has_channels(doc, c) {
        rows.push(row(node::CHANNELS_KEY, "Channels", node::channel_count(doc, c).to_string(), false, Vec::new()));
    }
}

/// The CPU node `c` names, by its node's tag, or `None`.
pub fn cpu_words(doc: &Document, c: DeviceId) -> String {
    match node::cpu_ref(doc, c) {
        NodeRef::Node(r) => crate::devices::tags::tag_words(doc, r),
        NodeRef::Missing(_) => "(missing node)".into(),
        NodeRef::None => "None".into(),
    }
}

/// The objects Properties ▸ Slot reads besides the slot: its node, or a node's CPU (its tag is shown).
pub fn props_deps(doc: &Document, c: DeviceId) -> Option<ObjectRef> {
    match node::node_ref(doc, c) {
        NodeRef::Node(r) | NodeRef::Missing(r) => Some(ObjectRef::Device(r)),
        NodeRef::None => edit::node_of(doc, c).and_then(|s| s.cpu).map(ObjectRef::Device),
    }
}

/// The command line a Slot row writes (`plcslot`), or `None` for any other key.
pub fn edit_line(c: DeviceId, key: &str, value: Option<&str>) -> Option<String> {
    use crate::commands::input::TextOrNumber;
    use crate::commands::request::line;
    use commands::channel::{Plcchannel, PlcchannelParams};
    use commands::nodes::{Plcslot, PlcslotParams};
    let v = value.map(str::trim).filter(|v| !v.is_empty());
    let mut p = PlcslotParams { slot: c.hex(), node: None, slot_number: None, swap: None };
    match key {
        node::NODE_KEY => p.node = Some(v.filter(|t| !t.eq_ignore_ascii_case("none")).map(str::to_string)),
        node::SLOT_KEY => p.slot_number = v.map(|t| TextOrNumber::Text(t.to_string())),
        k => {
            // Properties ▸ Channel: a pin row (`plc.pin#<i>#<role>`) writes `plcchannel {pins}`.
            let (i, role) = k.strip_prefix("plc.pin#")?.split_once('#')?;
            let i: u32 = i.parse().ok()?;
            let pins = BTreeMap::from([(role.to_string(), v.unwrap_or_default().to_string())]);
            let p = PlcchannelParams {
                slot: c.hex(),
                index: Some(TextOrNumber::Number(i.into())),
                pins: Some(Some(pins)),
                ..PlcchannelParams::default()
            };
            return line::<Plcchannel>(&p).ok();
        }
    }
    line::<Plcslot>(&p).ok()
}

/// Slot `c`'s channels read from the document: points, cells, net state, text and typed address.
pub(crate) fn channel_data(doc: &Document, c: DeviceId) -> BTreeMap<u32, ChannelData> {
    let mut out: BTreeMap<u32, ChannelData> = BTreeMap::new();
    let conn = doc.connectivity();
    for (t, term) in doc.connection_points_of(c) {
        let Some((i, role)) = channels::point_of(doc, t) else { continue };
        let ch = out.entry(i).or_default();
        ch.points.push((role, t, term.label.as_ref().map(ToString::to_string).unwrap_or_default()));
        ch.used |= is_wired(conn, t);
        if let Some(net) = conn.net_of_connection_point(t).and_then(|n| conn.net(n)) {
            ch.reached.extend(net.connection_points.iter().take(MAX_REACHED));
            ch.reaches = ch.reaches.saturating_add(net.connection_points.len());
        }
        for (rid, r) in doc.representations_showing(t) {
            if !ch.cells.iter().any(|(x, _, _)| *x == rid) {
                let ty = crate::devices::tags::rep_starter(doc, r).and_then(channels::cell_type);
                ch.cells.push((rid, r.page, ty));
            }
        }
    }
    if let Some(m) = edit::slot_of(doc, c) {
        for (i, x) in m.channels() {
            let ch = out.entry(i).or_default();
            ch.text = x.text.as_ref().map(ToString::to_string);
            ch.plc_variable = x.plc_variable.as_ref().map(ToString::to_string);
            ch.safe = x.safe.as_ref().map(ToString::to_string);
            ch.typed = x.address.as_ref().map(ToString::to_string);
            ch.range = x.range.clone();
            ch.safety = x.safety;
            ch.not_used = x.not_used;
        }
    }
    for ch in out.values_mut() {
        ch.points.sort_by_key(|(r, t, _)| (*r, *t));
    }
    out
}

/// The channel texts of cell `rid` (representation `r` at `pl`) of slot `c`: its
/// channel number, its address and its description (`Spare` for a drawn spare, `Not used` for one stated so), at the cell's
/// anchors, the last two in the middle of the channel's terminals (`shift`). `cache` holds the nodes' blocks for one page draw.
pub(crate) fn channel_texts(
    doc: &Document, c: DeviceId, rid: ecad_model::RepresentationId, r: &ecad_model::Representation, pl: &ecad_model::Placement,
    kept: Option<&kept::Plc>, cache: &mut BTreeMap<DeviceId, BTreeMap<DeviceId, address::Block>>, m: &dyn ecad_model::look::Look,
    shift: draw::marks::Shift,
) -> Vec<crate::devices::texts::PageText> {
    use crate::devices::texts::{DerivedText, PageText, TextOf};
    use crate::symbols::anchors::TextRole;
    let Some(s) = crate::devices::tags::rep_starter(doc, r) else { return Vec::new() };
    if channels::cell_type(s).is_none() {
        return Vec::new();
    }
    // The channel this symbol shows: its first point's.
    let shown_points = crate::devices::merge::shown_connection_points(doc, c, r);
    let Some(i) = shown_points.iter().find_map(|(t, _)| channels::point_of(doc, *t)).map(|x| x.0) else { return Vec::new() };
    let at = ecad_model::registry::Scope { component: Some(c), ..ecad_model::registry::Scope::project() };
    let on = |e: &ecad_model::registry::Entry| ecad_model::registry::resolve(doc, e, at).flag();
    let first = channels::first_number(doc, c);
    let (auto, _) = address::of_channel(doc, c, i, kept, cache);
    let (addr, _) = address::shown(doc, c, i, auto);
    let own = edit::slot_of(doc, c).and_then(|m| m.channel(i));
    let text = own.and_then(|x| x.text.as_ref()).map(ToString::to_string);
    let variable = own.and_then(|x| x.plc_variable.as_ref()).map(ToString::to_string);
    let conn = doc.connectivity();
    let used = doc.connection_points_of(c).filter(|(t, _)| channels::point_of(doc, *t).is_some_and(|x| x.0 == i)).any(|(t, _)| is_wired(conn, t));
    let word = |e| Some(crate::language::Language::of(doc).own(doc, e));
    let description = match (&text, ChannelState::of(used, text.as_deref().or(variable.as_deref()), false)) {
        (Some(t), _) => Some(t.clone()),
        (None, _) if own.is_some_and(|x| x.not_used) => word(&crate::defaults::plc::NOT_USED_TEXT),
        (None, ChannelState::Spare | ChannelState::NotUsed) => word(&crate::defaults::plc::SPARE_TEXT),
        (None, ChannelState::Used | ChannelState::Reserved) => None,
    };
    let rotated =
        ecad_model::registry::resolve(doc, &crate::defaults::plc::ROTATION, at).choice() == Some(crate::defaults::plc::SlotRotation::Quarter);
    let anchors = crate::symbols::anchors::anchors(s);
    let number_h = m.text_style(doc, ecad_model::look::TextKind::ChannelNumber).height;
    // The two text styles of their own.
    let addr_h = m.text_style(doc, ecad_model::look::TextKind::Address).height;
    let desc_h = m.text_style(doc, ecad_model::look::TextKind::ChannelText).height;
    // A cell at 180° keeps its texts upright and in their bands.
    let upside = pl.rotation.is_finite() && (Degrees::from(pl.rotation).0.rem_euclid(360.0) - 180.0).abs() < 0.5;
    let mut out = Vec::new();
    let mut push = |role: TextRole, of: TextOf, value: String, height: f64, shown: bool, horizontal: bool| {
        let Some(a) = anchors.iter().find(|x| x.role == role) else { return };
        let mut p = pl.apply(a.at);
        if !p.is_finite() {
            return;
        }
        if role != TextRole::ChannelNo {
            p.x += shift.right;
        }
        if role == TextRole::Address {
            p.y += if upside { shift.deeper } else { -shift.deeper };
        }
        let (h, v) = if horizontal && role == TextRole::ChannelText {
            let v = if upside { ecad_model::TextVAlign::Bottom } else { ecad_model::TextVAlign::Top };
            (ecad_model::TextHAlign::Center, v)
        } else if upside && role == TextRole::ChannelText {
            // Above the slot, reading upwards from 2 over its frame.
            (ecad_model::TextHAlign::Left, ecad_model::TextVAlign::Middle)
        } else if upside {
            // Turned with the cell, the anchor's sides swap: swap the alignment back. A cell turned over keeps its left and
            // right.
            let h = match a.h {
                crate::symbols::anchors::HAlign::Left if pl.mirror => ecad_model::TextHAlign::Left,
                crate::symbols::anchors::HAlign::Right if pl.mirror => ecad_model::TextHAlign::Right,
                crate::symbols::anchors::HAlign::Left => ecad_model::TextHAlign::Right,
                crate::symbols::anchors::HAlign::Centre => ecad_model::TextHAlign::Center,
                crate::symbols::anchors::HAlign::Right => ecad_model::TextHAlign::Left,
            };
            let v = match a.v {
                crate::symbols::anchors::VAlign::Bottom => ecad_model::TextVAlign::Top,
                crate::symbols::anchors::VAlign::Middle => ecad_model::TextVAlign::Middle,
                crate::symbols::anchors::VAlign::Top => ecad_model::TextVAlign::Bottom,
            };
            (h, v)
        } else {
            let h = match a.h {
                crate::symbols::anchors::HAlign::Left => ecad_model::TextHAlign::Left,
                crate::symbols::anchors::HAlign::Centre => ecad_model::TextHAlign::Center,
                crate::symbols::anchors::HAlign::Right => ecad_model::TextHAlign::Right,
            };
            let v = match a.v {
                crate::symbols::anchors::VAlign::Bottom => ecad_model::TextVAlign::Bottom,
                crate::symbols::anchors::VAlign::Middle => ecad_model::TextVAlign::Middle,
                crate::symbols::anchors::VAlign::Top => ecad_model::TextVAlign::Top,
            };
            (h, v)
        };
        out.push(PageText {
            text: DerivedText {
                rep: rid,
                of,
                value,
                at: p,
                height,
                halign: h,
                valign: v,
                aci: None,
                own: None,
                kind: crate::devices::texts::kind_of(of),
                // A channel description written across the cell reads upwards.
                rotation: if role == TextRole::ChannelText && !horizontal { ecad_model::TextTurn::Quarter } else { ecad_model::TextTurn::Upright },
            },
            shown,
            moved: false,
        });
    };
    // Shown or hidden as its own kind of text (`text.channel_number.show`, applied by the caller), apart from the pins.
    push(TextRole::ChannelNo, TextOf::ChannelNo, (i + first).to_string(), number_h, true, false);
    if let Some(a) = addr {
        push(TextRole::Address, TextOf::Address, a, addr_h, on(&crate::defaults::plc::ADDRESS_SHOW), false);
    }
    if let Some(d) = description {
        push(TextRole::ChannelText, TextOf::ChannelText, d, desc_h, true, !rotated);
    }
    out
}

/// The value rule of the registry's object-level `plc.*` entries written with `setprop`,
/// called where the symbol one is. A slot's and node's own fields are the `setprop` rows of
/// `crate::properties::commands::plc`. `None`: not a PLC registry entry.
pub(crate) fn setprop_rule(_doc: &Document, _c: DeviceId, key: &str, value: Option<&str>) -> Option<Result<Option<String>, CmdError>> {
    let entry = crate::defaults::find(key).filter(|e| ecad_model::naming::keys::in_area(e.key, ecad_model::naming::keys::Area::Plc))?;
    let v = value.map(str::trim).filter(|v| !v.is_empty());
    Some(match v {
        None => Ok(None),
        Some(_) if !entry.allows(ecad_model::registry::Level::Object) => {
            Err(CmdError::refused(format!("{key} is a project setting; set it with setdefault at project level.")))
        }
        Some(t) if entry.parse(t).is_some() => Ok(Some(t.to_string())),
        Some(t) => Err(CmdError::refused(format!("{t} is not a value of {key}."))),
    })
}

/// Properties ▸ Channel rows of a channel symbol: the channel (read), its
/// description and typed address (placeholder: the automatic one), and one pin per role.
pub(crate) fn channel_rows(
    doc: &Document, kept: Option<&kept::Plc>, c: DeviceId, symbol: Option<ecad_model::RepresentationId>, rows: &mut Vec<crate::properties::Row>,
) {
    let Some(r) = symbol.and_then(|s| doc.representations().get(&s)) else { return };
    if crate::devices::tags::rep_starter(doc, r).and_then(channels::cell_type).is_none() {
        return;
    }
    let shown = crate::devices::merge::shown_connection_points(doc, c, r);
    let Some(i) = shown.iter().find_map(|(t, _)| channels::point_of(doc, *t)).map(|x| x.0) else { return };
    let first = channels::first_number(doc, c);
    let row = |key: String, label: &str, value: String, editable: bool, inherited: bool| crate::properties::Row {
        kind: crate::properties::RowKind::Value,
        key,
        label: label.into(),
        value,
        editable,
        inherited,
        varies: false,
        choices: Vec::new(),
        entries: Vec::new(),
        proposal: None,
        tag_state: None,
        place: crate::properties::DevicePlace::Notes,
        says: Vec::new(),
        below: None,
        by_hand: false,
    };
    rows.push(row(format!("plc.channel#{i}"), "Channel", (i + first).to_string(), false, false));
    let own = edit::slot_of(doc, c).and_then(|m| m.channel(i));
    let text = own.and_then(|x| x.text.as_ref()).map(ToString::to_string);
    rows.push(row(channels::ch_key(i, "text"), "Description", text.unwrap_or_default(), true, false));
    let typed = own.and_then(|x| x.address.as_ref()).map(ToString::to_string);
    // The kept blocks when the models are built; a walk of one node otherwise.
    let auto = address::of_channel(doc, c, i, kept, &mut BTreeMap::new()).0.unwrap_or_default();
    let inherited = typed.is_none();
    rows.push(row(channels::ch_key(i, "address"), "Address", typed.unwrap_or(auto), true, inherited));
    let data = edit::slot_of(doc, c);
    if let Some(m) = data.filter(|m| m.signal_of(i).is_some_and(|s| s.kind().has_range())) {
        let range = m.channel(i).and_then(|x| x.range.as_ref()).map(SignalRange::text);
        rows.push(row(channels::ch_key(i, signals::RANGE), "Range", range.unwrap_or_default(), true, false));
    }
    if let Some(m) = data {
        let safety = m.safety_of(i, signals::safety_of(doc, c) == signals::SafetyRated::Part);
        let from_slot = own.is_none_or(|x| x.safety.is_none());
        let words = safety.map(signals::safety_choice).unwrap_or_default();
        let mut row = row(channels::ch_key(i, signals::SAFETY), "Safety", words.into(), true, from_slot && safety.is_some());
        row.choices = <ChannelSafety as ecad_model::Word>::ALL
            .iter()
            .map(|s| signals::safety_choice(*s))
            .chain([signals::AS_ITS_SLOT])
            .map(Into::into)
            .collect();
        rows.push(row);
    }
    for (t, _) in &shown {
        if let (Some((_, role)), Some(term)) = (channels::point_of(doc, *t), doc.connection_points().get(t)) {
            rows.push(row(
                format!("plc.pin#{i}#{}", ecad_model::Word::word(role)),
                &format!("Pin {}", ecad_model::Word::word(role)),
                term.label.as_ref().map(ToString::to_string).unwrap_or_default(),
                true,
                false,
            ));
        }
    }
}

/// Whether `page` shows a PLC channel cell (its texts read addresses).
pub fn page_has_cells(doc: &Document, page: PageId) -> bool {
    doc.representations_on(page).any(|(_, r)| crate::devices::tags::rep_starter(doc, r).and_then(channels::cell_type).is_some())
}

/// `pages 106, 107`; more than three: `pages 106–112 (5)`.
pub fn pages_words(numbers: &[String]) -> Vec<String> {
    match numbers {
        [] => Vec::new(),
        [one] => vec![format!("page {one}")],
        many if many.len() <= 3 => {
            // `pages 106, 107`: each number its own link, the comma with the one before.
            let last = many.len() - 1;
            many.iter()
                .enumerate()
                .map(|(k, n)| {
                    let comma = if k < last { "," } else { "" };
                    if k == 0 { format!("pages {n}{comma}") } else { format!("{n}{comma}") }
                })
                .collect()
        }
        many => vec![format!(
            "pages {}\u{2013}{} ({})",
            many.first().map(String::as_str).unwrap_or_default(),
            many.last().map(String::as_str).unwrap_or_default(),
            many.len()
        )],
    }
}
