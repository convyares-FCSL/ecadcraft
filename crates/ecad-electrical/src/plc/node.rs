//! Nodes, slots and slot types: the type catalogue, a slot's
//! node and slot number, and the commands `plcslot` and `plcnodes`.
//!
//! # Semantics
//! - A **node** is a device whose stored type is [`ecad_model::objects::plc::PlcNode`]; a
//!   **slot** one whose type is [`ecad_model::objects::plc::PlcSlot`].
//! - A slot is in a node when it names one (`node`, by ID) and has a number there (0–999).
//!   Everything shown names the node by its **tag**; only the file holds the ID, so retagging or
//!   renumbering a node changes nothing on its slots.
//! - A slot naming something that is not a node (deleted, or retyped) is a Checks row
//!   (`crate::plc::Plc::checks`), never a refusal on open and never a crash.
//! - `plc.node`, `plc.slot_number` and `plc.channels` are the `setprop` names of the slot's fields.
//!
//! Every write (the commands, in ecad-engine's `cmd::plc`) is one transaction.

use crate::CmdError;
use crate::checks::{Fill, Sentence};
use std::collections::BTreeSet;

use crate::language::Language;
use crate::symbols::StarterKey;
use ecad_model::objects::plc::{ChannelKind, Drive, DriveKind, PlcType as Stated, Signal};
use ecad_model::{Device, DeviceId, Document, Op};

use crate::plc::edit;

use crate::defaults::{self};
use ecad_model::registry::Scope;

/// The `setprop` name of a slot's node.
pub(crate) const NODE_KEY: &str = "plc.node";
/// The `setprop` name of the node whose CPU a node with a coupler belongs to.
pub const CPU_KEY: &str = "plc.cpu";
/// The `setprop` name of a slot's number.
pub(crate) const SLOT_KEY: &str = "plc.slot_number";
/// The `setprop` name of a slot's channel count.
pub(crate) const CHANNELS_KEY: &str = "plc.channels";
/// The highest slot number.
pub const MAX_SLOT: u32 = ecad_model::objects::plc::MAX_SLOT as u32;
/// The most channels a slot has.
pub const MAX_CHANNELS: u32 = ecad_model::objects::plc::MAX_CHANNELS as u32;

/// What a slot is, without its data: its stated type ([`ecad_model::objects::plc::PlcType`]) one for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotKind {
    Cpu,
    Im,
    Di,
    Dq,
    Ai,
    Ao,
    Mixed,
    Iol,
    Ps,
    Pm,
    Cm,
    Position,
    Drive,
    Measurement,
    SafetyLogic,
    PotentialDistribution,
    Fusing,
    EndCap,
    Shield,
    /// A type of the person's own; its name is [`type_name_of`].
    Custom,
}

impl SlotKind {
    /// Those with a slot body of their own, which a call names by their code.
    pub const ALL: [SlotKind; 10] = [
        SlotKind::Cpu,
        SlotKind::Im,
        SlotKind::Di,
        SlotKind::Dq,
        SlotKind::Ai,
        SlotKind::Ao,
        SlotKind::Iol,
        SlotKind::Ps,
        SlotKind::Pm,
        SlotKind::Cm,
    ];

    /// The type as written (`DI`, `CPU`).
    pub fn code(self) -> &'static str {
        match self {
            SlotKind::Cpu => "CPU",
            SlotKind::Im => "IM",
            SlotKind::Di => "DI",
            SlotKind::Dq => "DQ",
            SlotKind::Ai => "AI",
            SlotKind::Ao => "AO",
            SlotKind::Mixed => "MIXED",
            SlotKind::Iol => "IOL",
            SlotKind::Ps => "PS",
            SlotKind::Pm => "PM",
            SlotKind::Cm => "CM",
            SlotKind::Position => "POSITION",
            SlotKind::Drive => "DRIVE",
            SlotKind::Measurement => "MEASUREMENT",
            SlotKind::SafetyLogic => "SAFETY LOGIC",
            SlotKind::PotentialDistribution => "POTENTIAL",
            SlotKind::Fusing => "FUSING",
            SlotKind::EndCap => "END CAP",
            SlotKind::Shield => "SHIELD",
            SlotKind::Custom => "OTHER",
        }
    }

    /// The type a typed word names (`di`, `DQ`, `iol`…), ignoring case.
    pub fn parse(word: &str) -> Option<SlotKind> {
        let w = word.trim();
        SlotKind::ALL.into_iter().find(|t| t.code().eq_ignore_ascii_case(w) || (w.eq_ignore_ascii_case("do") && *t == SlotKind::Dq))
    }

    /// Its slot body's starter; `None` for a type with no built-in body.
    pub fn body(self) -> Option<StarterKey> {
        Some(match self {
            SlotKind::Cpu => StarterKey::Plccpu,
            SlotKind::Im => StarterKey::Plcim,
            SlotKind::Di => StarterKey::Plcdi,
            SlotKind::Dq => StarterKey::Plcdq,
            SlotKind::Ai => StarterKey::Plcai,
            SlotKind::Ao => StarterKey::Plcao,
            SlotKind::Iol => StarterKey::Plciol,
            SlotKind::Ps => StarterKey::Plcps,
            SlotKind::Pm => StarterKey::Plcpm,
            SlotKind::Cm => StarterKey::Plccm,
            SlotKind::Mixed
            | SlotKind::Position
            | SlotKind::Drive
            | SlotKind::Measurement
            | SlotKind::SafetyLogic
            | SlotKind::PotentialDistribution
            | SlotKind::Fusing
            | SlotKind::EndCap
            | SlotKind::Shield
            | SlotKind::Custom => return None,
        })
    }

    /// The symbol a slot of this type is drawn with: its own body, else the one of a slot with a supply (`L+`, `M`).
    /// `None`: nothing draws it.
    pub fn drawn_as(self) -> Option<StarterKey> {
        match self {
            SlotKind::EndCap | SlotKind::Shield => None,
            _ => Some(self.body().unwrap_or(StarterKey::Plcdi)),
        }
    }

    /// Whether its body has the terminals of an I/O slot's, at the same places: a drawn slot changes among these.
    pub fn is_on_io_body(self) -> bool {
        self.drawn_as().is_some_and(|k| IO_TYPES.into_iter().any(|t| t.body() == Some(k)))
    }

    /// The slot type a slot body symbol `s` draws, from the type it declares;
    /// `None` for a channel symbol or a symbol that is not a PLC slot's.
    pub fn of_symbol(s: &crate::symbols::Starter) -> Option<SlotKind> {
        match s.kind {
            crate::symbols::Kind::Channel(_) | crate::symbols::Kind::SlotTerminal => None,
            _ => SlotKind::of_type(&s.device_type()),
        }
    }

    /// The type of the slot that `s`, placed joining no device, begins in a node: a slot body's, or for a slot's terminal
    /// the one a channel symbol of a digital input begins; `None` for any other symbol.
    pub fn begun_by(s: &crate::symbols::Starter) -> Option<SlotKind> {
        match s.kind {
            crate::symbols::Kind::SlotTerminal => SlotKind::of_type(&s.device_type()),
            _ => SlotKind::of_symbol(s),
        }
    }

    /// Whether placing starter `s` joining no device (`joins` false) makes a new slot that goes in a node there is: a CPU
    /// or a coupler starts a node of its own unless one is named.
    pub fn new_slot(s: &crate::symbols::Starter, joins: bool) -> bool {
        SlotKind::begun_by(s).is_some_and(|t| !t.starts_node()) && !joins
    }

    /// Whether a new slot of this type starts a node of its own when none is named, and is not counted among the slots
    /// its node can have: a CPU or a coupler.
    pub fn starts_node(self) -> bool {
        matches!(self, SlotKind::Cpu | SlotKind::Im)
    }

    /// The signal its channels start with; `None` for a type whose channels are of several kinds, or that has none.
    pub fn first_signal(self) -> Option<Signal> {
        let kind = match self {
            SlotKind::Di => ChannelKind::DigitalIn,
            SlotKind::Dq => ChannelKind::DigitalOut,
            SlotKind::Ai => ChannelKind::AnalogIn,
            SlotKind::Ao => ChannelKind::AnalogOut,
            SlotKind::Iol => ChannelKind::IoLink,
            SlotKind::Position => ChannelKind::Position,
            SlotKind::Measurement => ChannelKind::Measurement,
            SlotKind::Cpu
            | SlotKind::Im
            | SlotKind::Mixed
            | SlotKind::Ps
            | SlotKind::Pm
            | SlotKind::Cm
            | SlotKind::Drive
            | SlotKind::SafetyLogic
            | SlotKind::PotentialDistribution
            | SlotKind::Fusing
            | SlotKind::EndCap
            | SlotKind::Shield
            | SlotKind::Custom => return None,
        };
        Some(Signal::first_of(kind))
    }

    /// Whether a new slot of this type is made with channels. Whether a slot has them is said by the slot itself
    /// ([`has_channels`]).
    pub fn has_channels(self) -> bool {
        self == SlotKind::Mixed || self.first_signal().is_some()
    }

    /// Whether a slot of this type can have channels of any kind, each saying its own: a slot that becomes one keeps
    /// those it has.
    pub fn keeps_channels(self) -> bool {
        matches!(self, SlotKind::Cpu | SlotKind::Im | SlotKind::Mixed | SlotKind::Drive | SlotKind::SafetyLogic | SlotKind::Custom)
    }

    /// The registry entry of its built-in channel count (`plc.<type>.channels`).
    pub(crate) fn channels_entry(self) -> Option<&'static ecad_model::registry::Entry> {
        defaults::plc::channels_entry(&self.code().to_ascii_lowercase())
    }

    /// The colour it is marked with on screen, as the project sets it.
    pub fn colour(self, doc: &ecad_model::Document) -> defaults::plc::TypeColour {
        let code = if SlotKind::ALL.contains(&self) { self.code().to_ascii_lowercase() } else { "mod".to_string() };
        defaults::plc::colour_entry(&code)
            .and_then(|e| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).choice())
            .unwrap_or(defaults::plc::TypeColour::None)
    }

    /// Its PLC type as a person reads it: its code (`DI`), else its word. A slot's own is [`type_name_of`].
    pub fn shown(self) -> &'static str {
        match self {
            SlotKind::Im => "Coupler",
            SlotKind::Mixed => "Mixed",
            SlotKind::Position => "Position",
            SlotKind::Drive => "Drive",
            SlotKind::Measurement => "Measurement",
            SlotKind::SafetyLogic => "Safety logic",
            SlotKind::PotentialDistribution => "Potential distribution",
            SlotKind::Fusing => "Fusing",
            SlotKind::EndCap => "End cap",
            SlotKind::Shield => "Shield",
            SlotKind::Custom => "Other",
            SlotKind::Cpu
            | SlotKind::Di
            | SlotKind::Dq
            | SlotKind::Ai
            | SlotKind::Ao
            | SlotKind::Iol
            | SlotKind::Ps
            | SlotKind::Pm
            | SlotKind::Cm => self.code(),
        }
    }

    /// The noun in sentences: `DI slot`, `CPU`, `bus coupler`.
    pub fn noun(self) -> &'static str {
        match self {
            SlotKind::Cpu => "CPU",
            SlotKind::Im => "bus coupler",
            SlotKind::Di => "DI slot",
            SlotKind::Dq => "DQ slot",
            SlotKind::Ai => "AI slot",
            SlotKind::Ao => "AO slot",
            SlotKind::Mixed => "mixed slot",
            SlotKind::Iol => "IO-Link master",
            SlotKind::Ps => "power supply",
            SlotKind::Pm => "power feed slot",
            SlotKind::Cm => "communication slot",
            SlotKind::Position => "position slot",
            SlotKind::Drive => "drive slot",
            SlotKind::Measurement => "measurement slot",
            SlotKind::SafetyLogic => "safety logic slot",
            SlotKind::PotentialDistribution => "potential distribution slot",
            SlotKind::Fusing => "fusing slot",
            SlotKind::EndCap => "end cap",
            SlotKind::Shield => "shield slot",
            SlotKind::Custom => "slot of another type",
        }
    }
}

/// A channel count as stored: digits only, 0–[`MAX_CHANNELS`].
pub(crate) fn parse_channels(text: &str) -> Option<u32> {
    let t = text.trim();
    ecad_model::naming::words::uint(t, MAX_CHANNELS).filter(|_| t.len() <= 3)
}

/// What a slot's node names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeRef {
    /// No node.
    None,
    /// A node of this project.
    Node(DeviceId),
    /// An ID that is not a node of this project (deleted, or no longer a node).
    Missing(DeviceId),
}

/// What slot `c`'s node names.
pub fn node_ref(doc: &Document, c: DeviceId) -> NodeRef {
    match edit::slot_of(doc, c).and_then(|m| m.node) {
        None => NodeRef::None,
        Some(r) if r != c && edit::node_of(doc, r).is_some() => NodeRef::Node(r),
        Some(r) => NodeRef::Missing(r),
    }
}

/// Whether one of node `r`'s slots is a CPU.
pub fn has_cpu(doc: &Document, r: DeviceId) -> bool {
    edit::node_of(doc, r).is_some() && doc.plc_slots(r).any(|c| edit::slot_of(doc, c).is_some_and(|m| m.plc_type.is_cpu()))
}

/// The CPUs in node `r`, by their slot numbers.
pub fn cpus_in(doc: &Document, r: DeviceId) -> Vec<DeviceId> {
    let mut v: Vec<(Option<u32>, DeviceId)> =
        doc.plc_slots(r).filter(|c| edit::slot_of(doc, *c).is_some_and(|m| m.plc_type.is_cpu())).map(|c| (slot_number_of(doc, c), c)).collect();
    v.sort_unstable_by_key(|(n, c)| (n.is_none(), *n, *c));
    v.into_iter().map(|(_, c)| c).collect()
}

/// What to tell the person when slot `c` is a CPU in a node that has another: ` -N01 has 2 CPUs now: -K01, -K02.`, after
/// what was done. Empty when it is not.
pub fn second_cpu_words(doc: &Document, c: DeviceId) -> String {
    let NodeRef::Node(r) = node_ref(doc, c) else { return String::new() };
    let cpus = cpus_in(doc, r);
    if cpus.len() < 2 || !cpus.contains(&c) {
        return String::new();
    }
    let tag = |c: DeviceId| crate::devices::tags::tag_words(doc, c);
    format!(" {} has {} CPUs now: {}.", tag(r), cpus.len(), cpus.iter().map(|c| tag(*c)).collect::<Vec<_>>().join(", "))
}

/// What node `r` names as its CPU: `Missing` when it is not a node with a CPU. A node with a CPU of its own is controlled
/// by that one, whatever it names.
pub fn cpu_ref(doc: &Document, r: DeviceId) -> NodeRef {
    match edit::node_of(doc, r).and_then(|s| s.cpu).filter(|_| !has_cpu(doc, r)) {
        None => NodeRef::None,
        Some(c) if has_cpu(doc, c) => NodeRef::Node(c),
        Some(c) => NodeRef::Missing(c),
    }
}

/// The node whose CPU node `r`'s channels belong to: the one it names, else itself.
pub fn cpu_of(doc: &Document, r: DeviceId) -> DeviceId {
    match cpu_ref(doc, r) {
        NodeRef::Node(c) => c,
        NodeRef::None | NodeRef::Missing(_) => r,
    }
}

/// The nodes of the CPU of node `cpu`, itself first and the others by tag.
pub fn nodes_of(doc: &Document, cpu: DeviceId) -> Vec<DeviceId> {
    let mut v: Vec<(String, DeviceId)> = if has_cpu(doc, cpu) {
        doc.plc_nodes(cpu).filter(|n| *n != cpu && !has_cpu(doc, *n)).map(|n| (crate::devices::tags::tag_words(doc, n), n)).collect()
    } else {
        Vec::new()
    };
    v.sort();
    std::iter::once(cpu).chain(v.into_iter().map(|(_, n)| n)).collect()
}

/// The project's node with a CPU, when it has exactly one.
pub(crate) fn only_cpu(doc: &Document) -> Option<DeviceId> {
    let cpus: BTreeSet<DeviceId> = doc
        .devices()
        .values()
        .filter_map(|d| match &d.device_type {
            ecad_model::DeviceType::PlcSlot(m) if m.plc_type.is_cpu() => m.node,
            _ => None,
        })
        .filter(|r| edit::node_of(doc, *r).is_some())
        .collect();
    cpus.first().copied().filter(|_| cpus.len() == 1)
}

/// Slot `c`'s slot, when it has one.
pub(crate) fn slot_number_of(doc: &Document, c: DeviceId) -> Option<u32> {
    edit::slot_of(doc, c).and_then(|m| m.slot_number).map(u32::from)
}

/// A node's slot range: its first slot and how many, each its own, else the project's.
pub(crate) fn slot_range(doc: &Document, node: DeviceId) -> (u32, u32) {
    let own = edit::node_of(doc, node);
    let n = own.and_then(|s| s.slots).map_or_else(
        || {
            let n = ecad_model::registry::resolve(doc, &defaults::plc::SLOTS, Scope::project()).number();
            // The registry only returns values in range; the cast is of 1–999.
            if n.is_finite() && n >= 1.0 { n as u32 } else { 32 }
        },
        u32::from,
    );
    let first = own
        .and_then(|s| s.first_slot)
        .or_else(|| ecad_model::registry::resolve(doc, &defaults::plc::SLOT_FIRST, Scope::project()).choice())
        .map_or(1, defaults::plc::FirstNumber::number);
    (first, n.min(MAX_SLOT))
}

/// The first and last number a slot of type `ty` can have in `node`: a CPU or a coupler can stand before the node's first
/// slot, at 0.
pub(crate) fn places(doc: &Document, node: DeviceId, ty: Option<SlotKind>) -> (u32, u32) {
    let (first, n) = slot_range(doc, node);
    (if ty.is_some_and(SlotKind::starts_node) { 0 } else { first }, first.saturating_add(n).saturating_sub(1))
}

/// Slot `c`'s channel count, over all its channel groups.
pub fn channel_count(doc: &Document, c: DeviceId) -> u32 {
    edit::slot_of(doc, c).map_or(0, ecad_model::objects::plc::PlcSlot::channel_count)
}

/// The nodes of the project, by tag (the order every list uses). Reads every component;
/// for prompts and commands, not per frame.
pub fn nodes(doc: &Document) -> Vec<DeviceId> {
    let mut v: Vec<(String, DeviceId)> =
        doc.tagged().map(|(_, c)| c).filter(|c| edit::node_of(doc, *c).is_some()).map(|c| (crate::devices::tags::tag_words(doc, c), c)).collect();
    v.sort();
    v.dedup_by_key(|x| x.1);
    v.into_iter().map(|(_, c)| c).collect()
}

/// The nodes with a CPU of their own, by tag.
pub fn cpus(doc: &Document) -> Vec<DeviceId> {
    nodes(doc).into_iter().filter(|r| has_cpu(doc, *r)).collect()
}

/// The slots of `node` in their order; without one, those in no node, by tag.
pub fn slots_of(doc: &Document, node: Option<DeviceId>) -> Vec<DeviceId> {
    let Some(node) = node else {
        let loose =
            doc.tagged().map(|(_, c)| c).filter(|c| crate::plc::slot_kind_of(doc, *c).is_some() && !matches!(node_ref(doc, *c), NodeRef::Node(_)));
        let mut v: Vec<(String, DeviceId)> = loose.map(|c| (crate::devices::tags::tag_words(doc, c), c)).collect();
        v.sort();
        return v.into_iter().map(|(_, c)| c).collect();
    };
    let mut v = slots_naming(doc, node);
    // One without a number after the others.
    v.sort_by_key(|(_, n)| (n.is_none(), *n));
    v.into_iter().map(|(c, _)| c).collect()
}

/// The slots that name `node` (a node or not), with their numbers, by slot number, then tag:
/// the index's node → slots map (`PlcNode::slots`).
pub fn slots_naming(doc: &Document, node: DeviceId) -> Vec<(DeviceId, Option<u32>)> {
    let mut v: Vec<(DeviceId, Option<u32>)> = doc.plc_slots(node).map(|c| (c, slot_number_of(doc, c))).collect();
    v.sort_by_key(|(c, s)| (*s, crate::devices::tags::tag_words(doc, *c)));
    v
}

/// Which slot of `node` (other than `except`) holds `slot_number`.
pub(crate) fn holder_of_slot(doc: &Document, node: DeviceId, slot_number: u32, except: Option<DeviceId>) -> Option<DeviceId> {
    slots_naming(doc, node).into_iter().find(|(c, s)| *s == Some(slot_number) && Some(*c) != except).map(|(c, _)| c)
}

/// The lowest number of `node` free for a slot of type `ty`, `except` not counting as holding one.
pub fn next_free_slot(doc: &Document, node: DeviceId, ty: Option<SlotKind>, except: Option<DeviceId>) -> Option<u32> {
    let taken: BTreeSet<u32> = slots_naming(doc, node).into_iter().filter(|(c, _)| Some(*c) != except).filter_map(|(_, s)| s).collect();
    let (first, last) = places(doc, node, ty);
    (first..=last).find(|s| !taken.contains(s))
}

/// The words for a node whose `n` slots are all taken.
fn full_words(doc: &Document, node: DeviceId, n: u32) -> CmdError {
    CmdError::refused(format!(
        "{}'s {n} slots are all taken. Raise its slot count (`plc.slots`), or put the slot in no node (`node: null`).",
        crate::devices::tags::tag_words(doc, node)
    ))
}

/// The free slots of a node, given out one after another in one edit.
pub(crate) struct FreeSlots {
    node: DeviceId,
    slots: u32,
    taken: BTreeSet<u32>,
    left: std::ops::Range<u32>,
}

impl FreeSlots {
    /// The free slots of `node`, but for a CPU or a coupler.
    pub(crate) fn of(doc: &Document, node: DeviceId) -> FreeSlots {
        let (first, slots) = slot_range(doc, node);
        let taken = doc.plc_slots(node).filter_map(|c| slot_number_of(doc, c)).collect();
        FreeSlots { node, slots, taken, left: first..first.saturating_add(slots) }
    }

    /// The next one.
    ///
    /// # Errors
    /// Every slot is taken.
    pub(crate) fn take(&mut self, doc: &Document) -> Result<u32, CmdError> {
        self.left.by_ref().find(|s| !self.taken.contains(s)).ok_or_else(|| full_words(doc, self.node, self.slots))
    }
}

/// Whether slot `c` has channels: it says so itself, whatever its type.
pub fn has_channels(doc: &Document, c: DeviceId) -> bool {
    edit::slot_of(doc, c).is_some_and(|m| !m.groups.is_empty())
}

/// What `c` is as a person reads it ([`SlotKind::shown`]), a type of the person's own by the name they gave it.
pub fn type_name_of(doc: &Document, c: DeviceId, ty: SlotKind) -> String {
    match edit::slot_of(doc, c).map(|m| &m.plc_type) {
        Some(t) => stated_name(t),
        None => ty.shown().to_string(),
    }
}

/// `Servo drive`.
pub fn drive_name(kind: DriveKind) -> &'static str {
    match kind {
        DriveKind::Stepper => "Stepper drive",
        DriveKind::Servo => "Servo drive",
        DriveKind::DcMotor => "DC motor drive",
    }
}

/// `DI 16`, `4 DI, 2 DQ, 2 AI`: a slot's type and what it has ([`summary`]).
pub(crate) fn type_words(doc: &Document, c: DeviceId) -> String {
    match crate::plc::slot_kind_of(doc, c) {
        Some(t) => {
            let m = edit::slot_of(doc, c);
            let signals = m.into_iter().flat_map(|m| (0..m.channel_count()).filter_map(|i| m.signal_of(i)));
            summary(Language::English, t, &type_name_of(doc, c, t), has_channels(doc, c), signals)
        }
        None => "?".into(),
    }
}

/// What a slot of type `ty`, called `name`, is and has: `DI 16` when all its channels are of its type's kind, else how
/// many of each kind (`4 DI, 2 DQ, 2 AI`), after its name where that says more than its channels do (`Safety logic, 8 DI`).
pub(crate) fn summary<'a>(lang: Language, ty: SlotKind, name: &str, has_channels: bool, signals: impl IntoIterator<Item = &'a Signal>) -> String {
    let counts = crate::plc::signals::kind_counts(signals);
    let own = ty.first_signal().map(|s| s.kind());
    match counts.as_slice() {
        _ if !has_channels => name.to_string(),
        [] if own.is_some() => format!("{name} 0"),
        [] => name.to_string(),
        [(kind, n)] if own == Some(*kind) => format!("{name} {n}"),
        _ if own.is_some() || ty == SlotKind::Mixed => crate::plc::signals::counts_in(lang, &counts),
        _ => format!("{name}, {}", crate::plc::signals::counts_in(lang, &counts)),
    }
}

/// The refusal of a taken slot, with the way out.
pub(crate) fn taken_words(doc: &Document, node: DeviceId, slot_number: u32, holder: DeviceId) -> String {
    // The slot's own slot counts as taken: Enter offers a slot it is not in.
    let next = next_free_slot(doc, node, None, None).map_or_else(|| "none is free".to_string(), |s| s.to_string());
    format!(
        "Slot {slot_number} of {} holds {} ({}). Pick another slot, or Enter for the next free one ({next}).",
        crate::devices::tags::tag_words(doc, node),
        crate::devices::tags::tag_words(doc, holder),
        type_words(doc, holder)
    )
}

/// Put `slot` in `node` at `slot_number` (or take it out with `None`), adding the change to `ops`.
pub fn put(doc: &Document, ops: &mut Vec<Op>, slot: DeviceId, to: Option<(DeviceId, u32)>) {
    edit::slot(doc, ops, slot, |m| {
        m.node = to.map(|(r, _)| r);
        m.slot_number = to.and_then(|(_, s)| u16::try_from(s).ok());
    });
}

/// The ops putting `slot` in `node` at `slot_number` (or taking it out with `None`), only what changes.
pub(crate) fn slot_ops(doc: &Document, slot: DeviceId, to: Option<(DeviceId, u32)>) -> Vec<Op> {
    let mut ops = Vec::new();
    put(doc, &mut ops, slot, to);
    ops
}

/// What deleting node `node` adds: every slot naming it
/// taken out of its slot, and how many slots that is; every node naming it as its CPU names none.
pub(crate) fn release_slots(doc: &Document, node: DeviceId, except: &BTreeSet<DeviceId>) -> (Vec<Op>, usize) {
    let mut ops = Vec::new();
    let mut n = 0;
    for c in doc.plc_slots(node).filter(|c| !except.contains(c)) {
        ops.extend(slot_ops(doc, c, None));
        n += 1;
    }
    for c in doc.plc_nodes(node).filter(|c| !except.contains(c)) {
        edit::node(doc, &mut ops, c, |s| s.cpu = None);
    }
    (ops, n)
}

/// `6 slots are now in no node.`
pub(crate) fn released_words(n: usize) -> String {
    if n == 1 { "1 slot is now in no node.".into() } else { format!("{n} slots are now in no node.") }
}

/// A node named by `t`: a hex ID or a tag.
///
/// # Errors
/// Nothing of that name, or it is not a node.
pub fn node_named(doc: &Document, t: &str) -> Result<DeviceId, CmdError> {
    let c = crate::devices::tags::device_named(doc, t)?;
    if edit::node_of(doc, c).is_some() {
        return Ok(c);
    }
    let who = crate::devices::tags::tag_words(doc, c);
    Err(CmdError::refused(match edit::slot_of(doc, c).and_then(|s| s.node) {
        Some(n) => format!("{who} is a slot, not a node: its node is {}.", crate::devices::tags::tag_words(doc, n)),
        None => format!("{who} is not a node."),
    }))
}

/// A slot named by `t`: a hex ID or a tag, of a device that is a slot (not a node).
///
/// # Errors
/// Nothing of that name, a node, or a device that is not a PLC slot.
pub(crate) fn slot_named(doc: &Document, t: &str) -> Result<DeviceId, CmdError> {
    let c = crate::devices::tags::device_named(doc, t)?;
    match crate::plc::slot_kind_of(doc, c) {
        Some(_) => Ok(c),
        None if edit::node_of(doc, c).is_some() => {
            Err(CmdError::refused(format!("{} is a PLC node, not one of its slots.", crate::devices::tags::tag_words(doc, c))))
        }
        None => Err(CmdError::refused(format!("{} is not a PLC slot.", crate::devices::tags::tag_words(doc, c)))),
    }
}

/// The node a slot goes in when none is named: its own, else the only node.
///
/// # Errors
/// No node, or several and none named.
pub fn default_node(doc: &Document, slot: Option<DeviceId>) -> Result<DeviceId, CmdError> {
    if let Some(NodeRef::Node(r)) = slot.map(|c| node_ref(doc, c)) {
        return Ok(r);
    }
    let all = nodes(doc);
    match all.as_slice() {
        [] => Err(CmdError::refused("The project has no node: add one, by its CPU or bus coupler, first.")),
        [only] => Ok(*only),
        many => {
            let tags: Vec<String> = many.iter().take(8).map(|c| crate::devices::tags::tag_words(doc, *c)).collect();
            let more = if many.len() > 8 { ", …" } else { "" };
            Err(CmdError::refused(format!("Name a node: the project has {} ({}{more}).", many.len(), tags.join(", "))))
        }
    }
}

/// A slot written as text: a whole number 0–999.
///
/// # Errors
/// Anything else, in words.
pub fn read_slot_number(text: &str) -> Result<u32, CmdError> {
    crate::fields::plc_slot_number(text)
        .ok()
        .filter(|n| *n <= MAX_SLOT)
        .ok_or_else(|| CmdError::refused(format!("A slot is a whole number from 0 to {MAX_SLOT}.")))
}

/// Where a slot goes, worked out against `doc`.
///
/// # Errors
/// The refusals: no node, a taken slot (unless `swap`), a slot outside the node.
pub(crate) fn plan_slot(doc: &Document, slot: DeviceId, node: Option<DeviceId>, slot_number: Option<u32>, swap: bool) -> Result<Vec<Op>, CmdError> {
    let node = match node {
        Some(r) => r,
        None => default_node(doc, Some(slot))?,
    };
    let ty = crate::plc::slot_kind_of(doc, slot);
    let (first, last) = places(doc, node, ty);
    let n = slot_range(doc, node).1;
    let node_words = crate::devices::tags::tag_words(doc, node);
    let slot_number = match slot_number {
        Some(s) => s,
        // `slot_number` absent is the next free one; the slot's own number
        // counts as taken, so a slot already in the node moves.
        None => next_free_slot(doc, node, ty, None).ok_or_else(|| {
            CmdError::refused(format!("{node_words}'s {n} slots are all taken. Raise its slot count (plc.slots), or pick another node."))
        })?,
    };
    if !(first..=last).contains(&slot_number) {
        return Err(CmdError::refused(format!(
            "{node_words} has slots {first}–{last}. Pick a slot in that range, or raise its slot count (plc.slots)."
        )));
    }
    let mut ops = Vec::new();
    put(doc, &mut ops, slot, Some((node, slot_number)));
    if let Some(other) = holder_of_slot(doc, node, slot_number, Some(slot)) {
        if !swap {
            return Err(CmdError::refused(taken_words(doc, node, slot_number, other)));
        }
        // The other slot takes this slot's place: its old slot in a node, else no node.
        let back = match (node_ref(doc, slot), slot_number_of(doc, slot)) {
            (NodeRef::Node(r), Some(s)) => Some((r, s)),
            _ => None,
        };
        put(doc, &mut ops, other, back);
    }
    Ok(ops)
}

/// `-N01 slot 5`, or `no node`.
pub fn place_words(doc: &Document, slot: DeviceId) -> String {
    match (node_ref(doc, slot), slot_number_of(doc, slot)) {
        (NodeRef::Node(r), Some(s)) => format!("{} slot {s}", crate::devices::tags::tag_words(doc, r)),
        (NodeRef::Node(r), None) => format!("{} (no slot)", crate::devices::tags::tag_words(doc, r)),
        _ => "no node".into(),
    }
}

/// Where a slot body of type `ty` `place`d goes: `node` (`None`: absent, the node of the
/// last slot placed, else the only node, else none; `Some(None)`: null, no node; else an ID or a
/// tag) and `slot_number` as written (absent: the next free one). `Ok(None)` when the slot goes in no node.
///
/// # Errors
/// An unknown node, a slot that is not a number or not in the node, a taken slot.
pub fn place_target(
    doc: &Document, ty: Option<SlotKind>, node: Option<Option<&str>>, slot_number: Option<&str>, last_slot: Option<DeviceId>,
) -> Result<Option<(DeviceId, u32)>, CmdError> {
    let node = match node {
        Some(None) => return Ok(None),
        Some(Some(t)) => node_named(doc, t)?,
        None => {
            let last = last_slot.and_then(|c| match node_ref(doc, c) {
                NodeRef::Node(r) => Some(r),
                _ => None,
            });
            match last.or_else(|| default_node(doc, None).ok()) {
                Some(r) => r,
                None => return Ok(None),
            }
        }
    };
    let (first, last) = places(doc, node, ty);
    let n = slot_range(doc, node).1;
    let slot_number = match slot_number {
        None => next_free_slot(doc, node, ty, None).ok_or_else(|| full_words(doc, node, n))?,
        Some(t) => read_slot_number(t)?,
    };
    if !(first..=last).contains(&slot_number) {
        return Err(CmdError::refused(format!(
            "{} has slots {first}–{last}. Pick a slot in that range.",
            crate::devices::tags::tag_words(doc, node)
        )));
    }
    if let Some(other) = holder_of_slot(doc, node, slot_number, None) {
        return Err(CmdError::refused(taken_words(doc, node, slot_number, other)));
    }
    Ok(Some((node, slot_number)))
}

/// The tag prefix of a new node, as the project sets it.
pub fn prefix(doc: &Document) -> String {
    ecad_model::registry::resolve(doc, &defaults::plc::NODE_PREFIX, Scope::project()).text().to_string()
}

/// Adds to `ops` a new node with the tag `given`, holding the new slot `slot` that `ops` make, at `slot_number`. A node
/// without a CPU of its own names the project's one CPU, when it has one and no other. The node takes the slot's function
/// and location.
///
/// # Errors
/// The tag is not one a device can have.
pub fn start(
    doc: &Document, ids: &mut ecad_model::IdAllocator, ops: &mut Vec<Op>, given: &ecad_model::naming::tag::Given, slot: DeviceId, slot_number: u32,
) -> Result<DeviceId, CmdError> {
    let made = edit::current(doc, ops, slot).unwrap_or_default();
    let is_cpu = matches!(&made.device_type, ecad_model::DeviceType::PlcSlot(m) if m.plc_type.is_cpu());
    let data = ecad_model::objects::plc::PlcNode { cpu: if is_cpu { None } else { only_cpu(doc) }, ..Default::default() };
    let node: DeviceId = ids.fresh();
    let device = Device { device_type: ecad_model::DeviceType::PlcNode(data), function: made.function, location: made.location, ..Device::default() };
    ops.insert(0, Op::CreateDevice { id: node, device: crate::devices::with_given(device, given)? });
    put(doc, ops, slot, Some((node, slot_number)));
    Ok(node)
}

/// A new slot placed in a slot: its node and slot number set on the device the place transaction
/// creates (in `ops`).
pub fn put_new_slot(doc: &Document, ops: &mut Vec<Op>, slot: DeviceId, node: DeviceId, slot_number: u32) {
    put(doc, ops, slot, Some((node, slot_number)));
}

/// What merging node `from` into node `into` adds to `ops` (the merge's ops so far): `from`'s slots are re-pointed to it (a
/// slot clash then shows as `slot-twice`, with its fix). Nothing when `from` is not a node.
pub(crate) fn merge_into(doc: &Document, ops: &mut Vec<Op>, from: DeviceId, into: DeviceId) {
    if edit::node_of(doc, from).is_none() {
        return;
    }
    for (c, _) in slots_naming(doc, from) {
        if c != into {
            edit::slot(doc, ops, c, |m| m.node = Some(into));
        }
    }
    for c in doc.plc_nodes(from) {
        edit::node(doc, ops, c, |s| s.cpu = Some(into).filter(|x| *x != c));
    }
}

/// The I/O slot types with a body of their own:
/// their bodies have the same connection points (`L+`, `M`) at the same places, so the
/// body's symbol is swapped and nothing it is wired to moves.
pub const IO_TYPES: [SlotKind; 5] = [SlotKind::Di, SlotKind::Dq, SlotKind::Ai, SlotKind::Ao, SlotKind::Iol];

/// An I/O slot type as a call names it: one of [`IO_TYPES`] by its code (`DO` reads as DQ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoType(pub SlotKind);

impl crate::commands::input::Words for IoType {
    const WORDS: &'static [&'static str] = &["DI", "DQ", "AI", "AO", "IOL"];

    fn read(text: &str) -> Option<IoType> {
        SlotKind::parse(text).filter(|t| IO_TYPES.contains(t)).map(IoType)
    }
}

/// What a list of slot types is grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeGroup {
    /// A CPU or a bus coupler.
    Controllers,
    Channels,
    PositionAndDrives,
    Supply,
    Other,
}

/// What a slot can be, in the order they are offered: the word a call names each by, and its group in a list. A type of
/// the person's own ([`OWN_TYPE`]) is after them. End caps and shields are not here: they are accessories.
pub fn slot_types() -> Vec<(&'static str, TypeGroup, Stated)> {
    use TypeGroup as G;
    let drive = |kind| Stated::Drive(Drive { kind, axes: 1 });
    let of = |t: SlotKind| crate::plc::types::stated(t);
    let mut out = Vec::new();
    for (group, types) in [
        (G::Controllers, &[SlotKind::Cpu, SlotKind::Im][..]),
        (G::Channels, &[SlotKind::Di, SlotKind::Dq, SlotKind::Ai, SlotKind::Ao, SlotKind::Mixed, SlotKind::Iol]),
        (G::PositionAndDrives, &[SlotKind::Position, SlotKind::Measurement]),
    ] {
        out.extend(types.iter().filter_map(|t| Some((t.code(), group, of(*t)?))));
    }
    for (word, kind) in [("STEPPER DRIVE", DriveKind::Stepper), ("SERVO DRIVE", DriveKind::Servo), ("DC MOTOR DRIVE", DriveKind::DcMotor)] {
        out.push((word, G::PositionAndDrives, drive(kind)));
    }
    for (group, types) in [
        (G::Supply, &[SlotKind::Ps, SlotKind::Pm, SlotKind::PotentialDistribution, SlotKind::Fusing][..]),
        (G::Other, &[SlotKind::Cm, SlotKind::SafetyLogic]),
    ] {
        out.extend(types.iter().filter_map(|t| Some((t.code(), group, of(*t)?))));
    }
    out
}

/// Before the name of a slot type of the person's own, where a type is written as text (`custom: Weighing`).
pub const OWN_TYPE: &str = ecad_model::objects::plc::CUSTOM_SIGNAL;

/// The name a person reads for the stated type `t`: `DI`, `Servo drive`, or their own name for it.
pub fn stated_name(t: &Stated) -> String {
    match t {
        Stated::Custom(name) => name.to_string(),
        Stated::Drive(d) => drive_name(d.kind).to_string(),
        _ => SlotKind::of_stated(t).shown().to_string(),
    }
}

/// A slot's PLC type as a call names it: one of [`slot_types`] by its word (`DO` reads as DQ, `coupler` as IM), or
/// `custom:` and a name of the person's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotType(pub Stated);

impl SlotType {
    /// As a call names it: what [`crate::commands::input::Words::read`] reads back.
    pub fn text(&self) -> String {
        if let Stated::Custom(name) = &self.0 {
            return format!("{OWN_TYPE} {name}");
        }
        // A drive by what it drives, however many axes it has.
        let same = |t: &Stated| match (t, &self.0) {
            (Stated::Cpu(_), Stated::Cpu(_)) => true,
            (Stated::Drive(a), Stated::Drive(b)) => a.kind == b.kind,
            (a, b) => a == b,
        };
        let word = slot_types().into_iter().find(|(_, _, t)| same(t)).map(|(w, ..)| w);
        word.unwrap_or_else(|| SlotKind::of_stated(&self.0).code()).to_string()
    }
}

impl crate::commands::input::Words for SlotType {
    const WORDS: &'static [&'static str] = &[
        "CPU",
        "IM",
        "DI",
        "DQ",
        "AI",
        "AO",
        "MIXED",
        "IOL",
        "POSITION",
        "MEASUREMENT",
        "STEPPER DRIVE",
        "SERVO DRIVE",
        "DC MOTOR DRIVE",
        "PS",
        "PM",
        "POTENTIAL",
        "FUSING",
        "CM",
        "SAFETY LOGIC",
        "custom: <name>",
    ];
    const OPEN: bool = true;

    fn read(text: &str) -> Option<SlotType> {
        let t = text.trim();
        if let Some(own) = t.get(..OWN_TYPE.len()).filter(|p| p.eq_ignore_ascii_case(OWN_TYPE)).and_then(|p| t.get(p.len()..)) {
            return ecad_model::naming::text::Text::new(own).ok().map(|n| SlotType(Stated::Custom(n)));
        }
        let t = match t.to_ascii_lowercase().as_str() {
            "do" => "DQ",
            "coupler" => "IM",
            _ => t,
        };
        slot_types().into_iter().find(|(w, ..)| w.eq_ignore_ascii_case(t)).map(|(.., s)| SlotType(s))
    }
}

/// `a DQ slot`, `an AO slot`.
pub fn with_article(t: SlotKind) -> String {
    article_said(t).english()
}

/// [`with_article`] as a sentence, for a screen in any language.
pub fn article_said(t: SlotKind) -> Sentence {
    let an = matches!(t, SlotKind::Ai | SlotKind::Ao | SlotKind::Iol | SlotKind::EndCap);
    let said = if an { Sentence::new("an {noun}") } else { Sentence::new("a {noun}") };
    said.with("noun", Fill::Word(t.noun()))
}

/// What a slot type's channels are: `digital outputs`, `analogue inputs`.
pub(crate) fn signal_words(t: SlotKind) -> &'static str {
    match t {
        SlotKind::Di => "digital inputs",
        SlotKind::Dq => "digital outputs",
        SlotKind::Ai => "analogue inputs",
        SlotKind::Ao => "analogue outputs",
        SlotKind::Iol => "IO-Link ports",
        _ => "channels",
    }
}

/// What changing a slot's type does, for the confirm step and the echo: it keeps its `channels` (`None`: it has
/// none), or this says why it cannot. `Its channels become analogue outputs (they were digital outputs); PLC variables and descriptions stay. It
/// keeps its 16 channels.`
pub fn change_said(from: SlotKind, to: SlotKind, channels: Option<u32>) -> Sentence {
    let Some(n) = channels else {
        return if to.has_channels() {
            Sentence::new("It takes the project's channel count for its new type.")
        } else {
            Sentence::new("Neither type has channels.")
        };
    };
    let one = n == 1;
    let said = if to.first_signal().is_some() {
        let said = if one {
            Sentence::new("Its channels become {to} (they were {from}); PLC variables and descriptions stay. It keeps its 1 channel.")
        } else {
            Sentence::new("Its channels become {to} (they were {from}); PLC variables and descriptions stay. It keeps its {n} channels.")
        };
        said.with("to", Fill::Word(signal_words(to))).with("from", Fill::Word(signal_words(from)))
    } else if to.keeps_channels() {
        if one { Sentence::new("It keeps its 1 channel, as it is.") } else { Sentence::new("It keeps its {n} channels, each as it is.") }
    } else {
        let said = if one {
            Sentence::new("It cannot keep its 1 channel: {type} has none.")
        } else {
            Sentence::new("It cannot keep its {n} channels: {type} has none.")
        };
        said.with("type", article_said(to))
    };
    if one { said } else { said.with("n", n) }
}

/// [`change_said`] in English.
pub fn change_words(from: SlotKind, to: SlotKind, channels: Option<u32>) -> String {
    change_said(from, to, channels).english()
}
