//! Racks, slots and card types: the type catalogue, a module's
//! station and slot, and the commands `plcslot` and `plcracks`.
//!
//! # Semantics
//! - A **rack** (a station) is a device whose stored type is [`ecad_model::objects::plc::PlcRack`]; a
//!   **card** (a module) one whose type is [`ecad_model::objects::plc::PlcModule`].
//! - A card is in a slot when its module names a station (`rack`, by ID) and a slot (0–999).
//!   Everything shown names the rack by its **tag**; only the file holds the ID, so retagging or
//!   renumbering a rack changes nothing on its cards.
//! - A module naming something that is not a station (deleted, or retyped) is a Checks row
//!   (`crate::plc::Plc::checks`), never a refusal on open and never a crash.
//! - `plc.rack`, `plc.slot` and `plc.channels` are the `setprop` names of the module's fields.
//!
//! Every write (the commands, in ecad-engine's `cmd::plc`) is one transaction.

use crate::CmdError;
use std::collections::BTreeSet;

use crate::language::Language;
use crate::symbols::StarterKey;
use ecad_model::objects::plc::{ChannelKind, Drive, DriveKind, PlcType as Stated, Signal};
use ecad_model::{DeviceId, Document, Op};

use crate::plc::edit;

use crate::defaults::{self};
use ecad_model::registry::Scope;

/// The `setprop` name of a module's station.
pub(crate) const RACK_KEY: &str = "plc.rack";
/// The `setprop` name of the station whose CPU a station with a coupler belongs to.
pub const CPU_KEY: &str = "plc.cpu";
/// The `setprop` name of a module's slot.
pub(crate) const SLOT_KEY: &str = "plc.slot";
/// The `setprop` name of a module's channel count.
pub(crate) const CHANNELS_KEY: &str = "plc.channels";
/// The highest slot number.
pub const MAX_SLOT: u32 = ecad_model::objects::plc::MAX_SLOT as u32;
/// The most channels a card has.
pub const MAX_CHANNELS: u32 = ecad_model::objects::plc::MAX_CHANNELS as u32;

/// What a slot or a node's head is, without its data: its stated type ([`ecad_model::objects::plc::PlcType`]) one for
/// one, or its [`ecad_model::objects::plc::RackHead`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CardType {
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

impl CardType {
    /// Those with a slot body of their own, which a call names by their code.
    pub const ALL: [CardType; 10] = [
        CardType::Cpu,
        CardType::Im,
        CardType::Di,
        CardType::Dq,
        CardType::Ai,
        CardType::Ao,
        CardType::Iol,
        CardType::Ps,
        CardType::Pm,
        CardType::Cm,
    ];

    /// The type as written (`DI`, `CPU`).
    pub fn code(self) -> &'static str {
        match self {
            CardType::Cpu => "CPU",
            CardType::Im => "IM",
            CardType::Di => "DI",
            CardType::Dq => "DQ",
            CardType::Ai => "AI",
            CardType::Ao => "AO",
            CardType::Mixed => "MIXED",
            CardType::Iol => "IOL",
            CardType::Ps => "PS",
            CardType::Pm => "PM",
            CardType::Cm => "CM",
            CardType::Position => "POSITION",
            CardType::Drive => "DRIVE",
            CardType::Measurement => "MEASUREMENT",
            CardType::SafetyLogic => "SAFETY LOGIC",
            CardType::PotentialDistribution => "POTENTIAL",
            CardType::Fusing => "FUSING",
            CardType::EndCap => "END CAP",
            CardType::Shield => "SHIELD",
            CardType::Custom => "OTHER",
        }
    }

    /// The type a typed word names (`di`, `DQ`, `iol`…), ignoring case.
    pub fn parse(word: &str) -> Option<CardType> {
        let w = word.trim();
        CardType::ALL.into_iter().find(|t| t.code().eq_ignore_ascii_case(w) || (w.eq_ignore_ascii_case("do") && *t == CardType::Dq))
    }

    /// Its card body's starter; `None` for a type with no built-in body.
    pub fn body(self) -> Option<StarterKey> {
        Some(match self {
            CardType::Cpu => StarterKey::Plccpu,
            CardType::Im => StarterKey::Plcim,
            CardType::Di => StarterKey::Plcdi,
            CardType::Dq => StarterKey::Plcdq,
            CardType::Ai => StarterKey::Plcai,
            CardType::Ao => StarterKey::Plcao,
            CardType::Iol => StarterKey::Plciol,
            CardType::Ps => StarterKey::Plcps,
            CardType::Pm => StarterKey::Plcpm,
            CardType::Cm => StarterKey::Plccm,
            CardType::Mixed
            | CardType::Position
            | CardType::Drive
            | CardType::Measurement
            | CardType::SafetyLogic
            | CardType::PotentialDistribution
            | CardType::Fusing
            | CardType::EndCap
            | CardType::Shield
            | CardType::Custom => return None,
        })
    }

    /// The symbol a slot of this type is drawn with: its own body, else the one of a slot with a supply (`L+`, `M`).
    /// `None`: nothing draws it.
    pub fn drawn_as(self) -> Option<StarterKey> {
        match self {
            CardType::EndCap | CardType::Shield => None,
            _ => Some(self.body().unwrap_or(StarterKey::Plcdi)),
        }
    }

    /// Whether its body has the terminals of an I/O slot's, at the same places: a drawn slot changes among these.
    pub fn is_on_io_body(self) -> bool {
        self.drawn_as().is_some_and(|k| IO_TYPES.into_iter().any(|t| t.body() == Some(k)))
    }

    /// The card type a card body symbol `s` draws, from the type it declares;
    /// `None` for a channel symbol or a symbol that is not a PLC card's.
    pub fn of_symbol(s: &crate::symbols::Starter) -> Option<CardType> {
        match s.kind {
            crate::symbols::Kind::Channel(_) => None,
            _ => CardType::of_type(&s.device_type()),
        }
    }

    /// Whether placing starter `s` joining no device (`joins` false) makes a new card: a card body
    /// that is not a rack.
    pub fn new_card(s: &crate::symbols::Starter, joins: bool) -> bool {
        CardType::of_symbol(s).is_some_and(|t| !t.is_rack()) && !joins
    }

    /// Whether a device of this type is a rack (a CPU or a head module).
    pub fn is_rack(self) -> bool {
        matches!(self, CardType::Cpu | CardType::Im)
    }

    /// The signal its channels start with; `None` for a type whose channels are of several kinds, or that has none.
    pub fn first_signal(self) -> Option<Signal> {
        let kind = match self {
            CardType::Di => ChannelKind::DigitalIn,
            CardType::Dq => ChannelKind::DigitalOut,
            CardType::Ai => ChannelKind::AnalogIn,
            CardType::Ao => ChannelKind::AnalogOut,
            CardType::Iol => ChannelKind::IoLink,
            CardType::Position => ChannelKind::Position,
            CardType::Measurement => ChannelKind::Measurement,
            CardType::Cpu
            | CardType::Im
            | CardType::Mixed
            | CardType::Ps
            | CardType::Pm
            | CardType::Cm
            | CardType::Drive
            | CardType::SafetyLogic
            | CardType::PotentialDistribution
            | CardType::Fusing
            | CardType::EndCap
            | CardType::Shield
            | CardType::Custom => return None,
        };
        Some(Signal::first_of(kind))
    }

    /// Whether a new slot of this type is made with channels. Whether a slot has them is said by the slot itself
    /// ([`has_channels`]).
    pub fn has_channels(self) -> bool {
        self == CardType::Mixed || self.first_signal().is_some()
    }

    /// Whether a slot of this type can have channels of any kind, each saying its own: a slot that becomes one keeps
    /// those it has.
    pub fn keeps_channels(self) -> bool {
        matches!(self, CardType::Mixed | CardType::Drive | CardType::SafetyLogic | CardType::Custom)
    }

    /// The registry entry of its built-in channel count (`plc.<type>.channels`).
    pub(crate) fn channels_entry(self) -> Option<&'static ecad_model::registry::Entry> {
        defaults::plc::channels_entry(&self.code().to_ascii_lowercase())
    }

    /// The colour it is marked with on screen, as the project sets it.
    pub fn colour(self, doc: &ecad_model::Document) -> defaults::plc::TypeColour {
        let code = if CardType::ALL.contains(&self) { self.code().to_ascii_lowercase() } else { "mod".to_string() };
        defaults::plc::colour_entry(&code)
            .and_then(|e| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).choice())
            .unwrap_or(defaults::plc::TypeColour::None)
    }

    /// Its PLC type as a person reads it: its code (`DI`), else its word. A slot's own is [`type_name_of`].
    pub fn shown(self) -> &'static str {
        match self {
            CardType::Im => "Coupler",
            CardType::Mixed => "Mixed",
            CardType::Position => "Position",
            CardType::Drive => "Drive",
            CardType::Measurement => "Measurement",
            CardType::SafetyLogic => "Safety logic",
            CardType::PotentialDistribution => "Potential distribution",
            CardType::Fusing => "Fusing",
            CardType::EndCap => "End cap",
            CardType::Shield => "Shield",
            CardType::Custom => "Other",
            CardType::Cpu
            | CardType::Di
            | CardType::Dq
            | CardType::Ai
            | CardType::Ao
            | CardType::Iol
            | CardType::Ps
            | CardType::Pm
            | CardType::Cm => self.code(),
        }
    }

    /// The noun in sentences: `DI slot`, `CPU`, `bus coupler`.
    pub fn noun(self) -> &'static str {
        match self {
            CardType::Cpu => "CPU",
            CardType::Im => "bus coupler",
            CardType::Di => "DI slot",
            CardType::Dq => "DQ slot",
            CardType::Ai => "AI slot",
            CardType::Ao => "AO slot",
            CardType::Mixed => "mixed slot",
            CardType::Iol => "IO-Link master",
            CardType::Ps => "power supply",
            CardType::Pm => "power feed slot",
            CardType::Cm => "communication slot",
            CardType::Position => "position slot",
            CardType::Drive => "drive slot",
            CardType::Measurement => "measurement slot",
            CardType::SafetyLogic => "safety logic slot",
            CardType::PotentialDistribution => "potential distribution slot",
            CardType::Fusing => "fusing slot",
            CardType::EndCap => "end cap",
            CardType::Shield => "shield slot",
            CardType::Custom => "slot of another type",
        }
    }
}

/// A channel count as stored: digits only, 0–[`MAX_CHANNELS`].
pub(crate) fn parse_channels(text: &str) -> Option<u32> {
    let t = text.trim();
    ecad_model::naming::words::uint(t, MAX_CHANNELS).filter(|_| t.len() <= 3)
}

/// What a module's station names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RackRef {
    /// No station.
    None,
    /// A station of this project.
    Rack(DeviceId),
    /// An ID that is not a station of this project (deleted, or no longer a station).
    Missing(DeviceId),
}

/// What card `c`'s station names.
pub fn rack_ref(doc: &Document, c: DeviceId) -> RackRef {
    match edit::module_of(doc, c).and_then(|m| m.rack) {
        None => RackRef::None,
        Some(r) if r != c && edit::station_of(doc, r).is_some() => RackRef::Rack(r),
        Some(r) => RackRef::Missing(r),
    }
}

/// Whether node `r` has a CPU at its head.
fn has_cpu(doc: &Document, r: DeviceId) -> bool {
    edit::station_of(doc, r).is_some_and(|s| s.head.is_cpu())
}

/// What node `r` names as its CPU: `Missing` when it is not a node with a CPU.
pub fn cpu_ref(doc: &Document, r: DeviceId) -> RackRef {
    match edit::station_of(doc, r).and_then(|s| s.head.cpu()) {
        None => RackRef::None,
        Some(c) if has_cpu(doc, c) => RackRef::Rack(c),
        Some(c) => RackRef::Missing(c),
    }
}

/// The node whose CPU node `r`'s channels belong to: the one it names, else itself.
pub fn cpu_of(doc: &Document, r: DeviceId) -> DeviceId {
    match cpu_ref(doc, r) {
        RackRef::Rack(c) => c,
        RackRef::None | RackRef::Missing(_) => r,
    }
}

/// The nodes of the CPU of node `cpu`, itself first and the others by tag.
pub fn nodes_of(doc: &Document, cpu: DeviceId) -> Vec<DeviceId> {
    let mut v: Vec<(String, DeviceId)> = if has_cpu(doc, cpu) {
        doc.plc_nodes(cpu).filter(|n| *n != cpu).map(|n| (crate::devices::tags::tag_words(doc, n), n)).collect()
    } else {
        Vec::new()
    };
    v.sort();
    std::iter::once(cpu).chain(v.into_iter().map(|(_, n)| n)).collect()
}

/// The project's node with a CPU, when it has exactly one.
pub(crate) fn only_cpu(doc: &Document) -> Option<DeviceId> {
    let mut cpus = doc.devices().iter().filter(|(_, d)| matches!(&d.device_type, ecad_model::DeviceType::PlcRack(s) if s.head.is_cpu()));
    let (first, _) = cpus.next()?;
    cpus.next().is_none().then_some(*first)
}

/// Card `c`'s slot, when it has one.
pub(crate) fn slot_of(doc: &Document, c: DeviceId) -> Option<u32> {
    edit::module_of(doc, c).and_then(|m| m.slot).map(u32::from)
}

/// A rack's slot range: its first slot and how many, each its own, else the project's.
pub(crate) fn slot_range(doc: &Document, rack: DeviceId) -> (u32, u32) {
    let own = edit::station_of(doc, rack);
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

/// Card `c`'s channel count, over all its channel groups.
pub fn channel_count(doc: &Document, c: DeviceId) -> u32 {
    edit::module_of(doc, c).map_or(0, ecad_model::objects::plc::PlcModule::channel_count)
}

/// The racks of the project, by tag (the order every list uses). Reads every component's head;
/// for prompts and commands, not per frame.
pub fn racks(doc: &Document) -> Vec<DeviceId> {
    let mut v: Vec<(String, DeviceId)> =
        doc.tagged().map(|(_, c)| c).filter(|c| edit::station_of(doc, *c).is_some()).map(|c| (crate::devices::tags::tag_words(doc, c), c)).collect();
    v.sort();
    v.dedup_by_key(|x| x.1);
    v.into_iter().map(|(_, c)| c).collect()
}

/// The nodes with a CPU of their own, by tag.
pub fn cpus(doc: &Document) -> Vec<DeviceId> {
    racks(doc).into_iter().filter(|r| has_cpu(doc, *r)).collect()
}

/// The cards whose module names `rack` (a station or not), with their slots, by slot then tag:
/// the index's station → modules map (`PlcRack::modules`).
pub(crate) fn cards_naming(doc: &Document, rack: DeviceId) -> Vec<(DeviceId, Option<u32>)> {
    let mut v: Vec<(DeviceId, Option<u32>)> = doc.plc_modules(rack).map(|c| (c, slot_of(doc, c))).collect();
    v.sort_by_key(|(c, s)| (*s, crate::devices::tags::tag_words(doc, *c)));
    v
}

/// Which card of `rack` (other than `except`) holds `slot`.
pub(crate) fn holder_of_slot(doc: &Document, rack: DeviceId, slot: u32, except: Option<DeviceId>) -> Option<DeviceId> {
    cards_naming(doc, rack).into_iter().find(|(c, s)| *s == Some(slot) && Some(*c) != except).map(|(c, _)| c)
}

/// The lowest free slot of `rack`, `except` not counting as holding one.
pub fn next_free_slot(doc: &Document, rack: DeviceId, except: Option<DeviceId>) -> Option<u32> {
    let taken: BTreeSet<u32> = cards_naming(doc, rack).into_iter().filter(|(c, _)| Some(*c) != except).filter_map(|(_, s)| s).collect();
    let (first, n) = slot_range(doc, rack);
    (first..first.saturating_add(n)).find(|s| !taken.contains(s))
}

/// The words for a node whose `n` slots are all taken.
fn full_words(doc: &Document, rack: DeviceId, n: u32) -> CmdError {
    CmdError::refused(format!(
        "{}'s {n} slots are all taken. Raise its slot count (`plc.slots`), or put the slot in no node (`rack: null`).",
        crate::devices::tags::tag_words(doc, rack)
    ))
}

/// The free slots of a node, given out one after another in one edit.
pub(crate) struct FreeSlots {
    rack: DeviceId,
    slots: u32,
    taken: BTreeSet<u32>,
    left: std::ops::Range<u32>,
}

impl FreeSlots {
    /// The free slots of `rack`.
    pub(crate) fn of(doc: &Document, rack: DeviceId) -> FreeSlots {
        let (first, slots) = slot_range(doc, rack);
        let taken = doc.plc_modules(rack).filter_map(|c| slot_of(doc, c)).collect();
        FreeSlots { rack, slots, taken, left: first..first.saturating_add(slots) }
    }

    /// The next one.
    ///
    /// # Errors
    /// Every slot is taken.
    pub(crate) fn take(&mut self, doc: &Document) -> Result<u32, CmdError> {
        self.left.by_ref().find(|s| !self.taken.contains(s)).ok_or_else(|| full_words(doc, self.rack, self.slots))
    }
}

/// Whether slot `c` has channels: it says so itself, whatever its type.
pub fn has_channels(doc: &Document, c: DeviceId) -> bool {
    edit::module_of(doc, c).is_some_and(|m| !m.groups.is_empty())
}

/// What `c` is as a person reads it ([`CardType::shown`]), a type of the person's own by the name they gave it.
pub fn type_name_of(doc: &Document, c: DeviceId, ty: CardType) -> String {
    match edit::module_of(doc, c).map(|m| &m.plc_type) {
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

/// `DI 16`, `4 DI, 2 DQ, 2 AI`: a card's type and what it has ([`summary`]).
pub(crate) fn type_words(doc: &Document, c: DeviceId) -> String {
    match crate::plc::card_type_of(doc, c) {
        Some(t) => {
            let m = edit::module_of(doc, c);
            let signals = m.into_iter().flat_map(|m| (0..m.channel_count()).filter_map(|i| m.signal_of(i)));
            summary(Language::English, t, &type_name_of(doc, c, t), has_channels(doc, c), signals)
        }
        None => "?".into(),
    }
}

/// What a slot of type `ty`, called `name`, is and has: `DI 16` when all its channels are of its type's kind, else how
/// many of each kind (`4 DI, 2 DQ, 2 AI`), after its name where that says more than its channels do (`Safety logic, 8 DI`).
pub(crate) fn summary<'a>(lang: Language, ty: CardType, name: &str, has_channels: bool, signals: impl IntoIterator<Item = &'a Signal>) -> String {
    let counts = crate::plc::signals::kind_counts(signals);
    let own = ty.first_signal().map(|s| s.kind());
    match counts.as_slice() {
        _ if !has_channels => name.to_string(),
        [] if own.is_some() => format!("{name} 0"),
        [] => name.to_string(),
        [(kind, n)] if own == Some(*kind) => format!("{name} {n}"),
        _ if own.is_some() || ty == CardType::Mixed => crate::plc::signals::counts_in(lang, &counts),
        _ => format!("{name}, {}", crate::plc::signals::counts_in(lang, &counts)),
    }
}

/// The refusal of a taken slot, with the way out.
pub(crate) fn taken_words(doc: &Document, rack: DeviceId, slot: u32, holder: DeviceId) -> String {
    // The card's own slot counts as taken: Enter offers a slot it is not in.
    let next = next_free_slot(doc, rack, None).map_or_else(|| "none is free".to_string(), |s| s.to_string());
    format!(
        "Slot {slot} of {} holds {} ({}). Pick another slot, or Enter for the next free one ({next}).",
        crate::devices::tags::tag_words(doc, rack),
        crate::devices::tags::tag_words(doc, holder),
        type_words(doc, holder)
    )
}

/// Put `card` in `rack` at `slot` (or take it out with `None`), adding the change to `ops`.
pub fn put(doc: &Document, ops: &mut Vec<Op>, card: DeviceId, to: Option<(DeviceId, u32)>) {
    edit::module(doc, ops, card, |m| {
        m.rack = to.map(|(r, _)| r);
        m.slot = to.and_then(|(_, s)| u16::try_from(s).ok());
    });
}

/// The ops putting `card` in `rack` at `slot` (or taking it out with `None`), only what changes.
pub(crate) fn slot_ops(doc: &Document, card: DeviceId, to: Option<(DeviceId, u32)>) -> Vec<Op> {
    let mut ops = Vec::new();
    put(doc, &mut ops, card, to);
    ops
}

/// What deleting rack `rack` adds: every card naming it
/// taken out of its slot, and how many cards that is; every node naming it as its CPU names none.
pub(crate) fn release_cards(doc: &Document, rack: DeviceId, except: &BTreeSet<DeviceId>) -> (Vec<Op>, usize) {
    let mut ops = Vec::new();
    let mut n = 0;
    for c in doc.plc_modules(rack).filter(|c| !except.contains(c)) {
        ops.extend(slot_ops(doc, c, None));
        n += 1;
    }
    for c in doc.plc_nodes(rack).filter(|c| !except.contains(c)) {
        edit::station(doc, &mut ops, c, |s| s.head.set_cpu(None));
    }
    (ops, n)
}

/// `6 cards are now in no rack.`
pub(crate) fn released_words(n: usize) -> String {
    if n == 1 { "1 slot is now in no node.".into() } else { format!("{n} slots are now in no node.") }
}

/// A rack named by `t`: a hex ID or a tag.
///
/// # Errors
/// Nothing of that name, or it is not a rack.
pub fn rack_named(doc: &Document, t: &str) -> Result<DeviceId, CmdError> {
    let c = crate::devices::tags::device_named(doc, t)?;
    if !edit::station_of(doc, c).is_some() {
        return Err(CmdError::refused(format!(
            "{} is not a node: a node is headed by a CPU or a bus coupler.",
            crate::devices::tags::tag_words(doc, c)
        )));
    }
    Ok(c)
}

/// A card named by `t`: a hex ID or a tag, of a device that is a card (not a rack).
///
/// # Errors
/// Nothing of that name, a rack, or a device that is not a PLC slot.
pub(crate) fn card_named(doc: &Document, t: &str) -> Result<DeviceId, CmdError> {
    let c = crate::devices::tags::device_named(doc, t)?;
    match crate::plc::card_type_of(doc, c) {
        Some(t) if t.is_rack() => Err(CmdError::refused(format!(
            "{} is a {}: it heads a node and is not one of its slots.",
            crate::devices::tags::tag_words(doc, c),
            t.noun()
        ))),
        Some(_) => Ok(c),
        None => Err(CmdError::refused(format!("{} is not a PLC slot.", crate::devices::tags::tag_words(doc, c)))),
    }
}

/// The rack a card goes in when none is named: its own, else the only rack.
///
/// # Errors
/// No rack, or several and none named.
pub fn default_rack(doc: &Document, card: Option<DeviceId>) -> Result<DeviceId, CmdError> {
    if let Some(RackRef::Rack(r)) = card.map(|c| rack_ref(doc, c)) {
        return Ok(r);
    }
    let all = racks(doc);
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
pub(crate) fn slot_number(text: &str) -> Result<u32, CmdError> {
    crate::fields::plc_slot(text)
        .ok()
        .filter(|n| *n <= MAX_SLOT)
        .ok_or_else(|| CmdError::refused(format!("A slot is a whole number from 0 to {MAX_SLOT}.")))
}

/// Where a card goes, worked out against `doc`.
///
/// # Errors
/// The refusals: no rack, a taken slot (unless `swap`), a slot outside the rack.
pub(crate) fn plan_slot(doc: &Document, card: DeviceId, rack: Option<DeviceId>, slot: Option<u32>, swap: bool) -> Result<Vec<Op>, CmdError> {
    let rack = match rack {
        Some(r) => r,
        None => default_rack(doc, Some(card))?,
    };
    let (first, n) = slot_range(doc, rack);
    let last = first.saturating_add(n).saturating_sub(1);
    let rack_words = crate::devices::tags::tag_words(doc, rack);
    let slot = match slot {
        Some(s) => s,
        // `slot` absent is the next free slot; the card's own slot
        // counts as taken, so a card already in the rack moves.
        None => next_free_slot(doc, rack, None).ok_or_else(|| {
            CmdError::refused(format!("{rack_words}'s {n} slots are all taken. Raise its slot count (plc.slots), or pick another node."))
        })?,
    };
    if !(first..=last).contains(&slot) {
        return Err(CmdError::refused(format!(
            "{rack_words} has slots {first}–{last}. Pick a slot in that range, or raise its slot count (plc.slots)."
        )));
    }
    let mut ops = Vec::new();
    put(doc, &mut ops, card, Some((rack, slot)));
    if let Some(other) = holder_of_slot(doc, rack, slot, Some(card)) {
        if !swap {
            return Err(CmdError::refused(taken_words(doc, rack, slot, other)));
        }
        // The other card takes this card's place: its old slot in a rack, else no rack.
        let back = match (rack_ref(doc, card), slot_of(doc, card)) {
            (RackRef::Rack(r), Some(s)) => Some((r, s)),
            _ => None,
        };
        put(doc, &mut ops, other, back);
    }
    Ok(ops)
}

/// `-N01 slot 5`, or `no rack`.
pub fn place_words(doc: &Document, card: DeviceId) -> String {
    match (rack_ref(doc, card), slot_of(doc, card)) {
        (RackRef::Rack(r), Some(s)) => format!("{} slot {s}", crate::devices::tags::tag_words(doc, r)),
        (RackRef::Rack(r), None) => format!("{} (no slot)", crate::devices::tags::tag_words(doc, r)),
        _ => "no node".into(),
    }
}

/// Where a card body `place`d goes: `rack` (`None`: absent, the rack of the
/// last card placed, else the only rack, else none; `Some(None)`: null, no rack; else an ID or a
/// tag) and `slot` as written (absent: the next free one). `Ok(None)` when the card goes in no rack.
///
/// # Errors
/// An unknown rack, a slot that is not a number or not in the rack, a taken slot.
pub fn place_target(
    doc: &Document, rack: Option<Option<&str>>, slot: Option<&str>, last_card: Option<DeviceId>,
) -> Result<Option<(DeviceId, u32)>, CmdError> {
    let rack = match rack {
        Some(None) => return Ok(None),
        Some(Some(t)) => rack_named(doc, t)?,
        None => {
            let last = last_card.and_then(|c| match rack_ref(doc, c) {
                RackRef::Rack(r) => Some(r),
                _ => None,
            });
            match last.or_else(|| default_rack(doc, None).ok()) {
                Some(r) => r,
                None => return Ok(None),
            }
        }
    };
    let (first, n) = slot_range(doc, rack);
    let last = first.saturating_add(n).saturating_sub(1);
    let slot = match slot {
        None => next_free_slot(doc, rack, None).ok_or_else(|| full_words(doc, rack, n))?,
        Some(t) => slot_number(t)?,
    };
    if !(first..=last).contains(&slot) {
        return Err(CmdError::refused(format!(
            "{} has slots {first}–{last}. Pick a slot in that range.",
            crate::devices::tags::tag_words(doc, rack)
        )));
    }
    if let Some(other) = holder_of_slot(doc, rack, slot, None) {
        return Err(CmdError::refused(taken_words(doc, rack, slot, other)));
    }
    Ok(Some((rack, slot)))
}

/// A new card placed in a slot: its station and slot set on the device the place transaction
/// creates (in `ops`).
pub fn put_new_card(doc: &Document, ops: &mut Vec<Op>, card: DeviceId, rack: DeviceId, slot: u32) {
    put(doc, ops, card, Some((rack, slot)));
}

/// What merging device `from` into `into` adds to `ops` (the merge's ops so far) for rack `from`:
/// `into` takes `from`'s station data with its rack body, unless it is a
/// station already, and `from`'s cards are re-pointed to it (a slot clash then shows as
/// `slot-twice`, with its fix). Nothing when `from` is not a rack.
pub(crate) fn merge_into(doc: &Document, ops: &mut Vec<Op>, from: DeviceId, into: DeviceId) {
    let Some(station) = edit::station_of(doc, from).cloned() else { return };
    // `from`'s representations, its rack body among them, move to `into`, which so becomes the rack
    // (a merge that would give `into` two heads is refused before this).
    if !edit::station_of(doc, into).is_some() {
        edit::modify(doc, ops, into, |t| *t = ecad_model::DeviceType::PlcRack(station));
    }
    for (c, _) in cards_naming(doc, from) {
        if c != into {
            edit::module(doc, ops, c, |m| m.rack = Some(into));
        }
    }
    for c in doc.plc_nodes(from) {
        edit::station(doc, ops, c, |s| s.head.set_cpu(Some(into).filter(|x| *x != c)));
    }
}

/// The I/O card types with a body of their own:
/// their bodies have the same connection points (`L+`, `M`) at the same places, so the
/// body's symbol is swapped and nothing it is wired to moves.
pub const IO_TYPES: [CardType; 5] = [CardType::Di, CardType::Dq, CardType::Ai, CardType::Ao, CardType::Iol];

/// An I/O card type as a call names it: one of [`IO_TYPES`] by its code (`DO` reads as DQ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoType(pub CardType);

impl crate::commands::input::Words for IoType {
    const WORDS: &'static [&'static str] = &["DI", "DQ", "AI", "AO", "IOL"];

    fn read(text: &str) -> Option<IoType> {
        CardType::parse(text).filter(|t| IO_TYPES.contains(t)).map(IoType)
    }
}

/// What a list of slot types is grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeGroup {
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
    let of = |t: CardType| crate::plc::types::stated(t);
    let mut out = Vec::new();
    for (group, types) in [
        (G::Channels, &[CardType::Di, CardType::Dq, CardType::Ai, CardType::Ao, CardType::Mixed, CardType::Iol][..]),
        (G::PositionAndDrives, &[CardType::Position, CardType::Measurement]),
    ] {
        out.extend(types.iter().filter_map(|t| Some((t.code(), group, of(*t)?))));
    }
    for (word, kind) in [("STEPPER DRIVE", DriveKind::Stepper), ("SERVO DRIVE", DriveKind::Servo), ("DC MOTOR DRIVE", DriveKind::DcMotor)] {
        out.push((word, G::PositionAndDrives, drive(kind)));
    }
    for (group, types) in [
        (G::Supply, &[CardType::Ps, CardType::Pm, CardType::PotentialDistribution, CardType::Fusing][..]),
        (G::Other, &[CardType::Cm, CardType::SafetyLogic]),
    ] {
        out.extend(types.iter().filter_map(|t| Some((t.code(), group, of(*t)?))));
    }
    out
}

/// Before the name of a slot type of the person's own, where a type is written as text (`custom: Weighing`).
pub const OWN_TYPE: &str = ecad_model::objects::plc::CUSTOM_SIGNAL;

/// What can head a node: a CPU or a bus coupler.
pub const HEAD_TYPES: [CardType; 2] = [CardType::Cpu, CardType::Im];

/// The name a person reads for the stated type `t`: `DI`, `Servo drive`, or their own name for it.
pub fn stated_name(t: &Stated) -> String {
    match t {
        Stated::Custom(name) => name.to_string(),
        Stated::Drive(d) => drive_name(d.kind).to_string(),
        _ => CardType::of_stated(t).shown().to_string(),
    }
}

/// A slot's PLC type as a call names it: one of [`slot_types`] by its word (`DO` reads as DQ), or `custom:` and a name of
/// the person's own.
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
            (Stated::Drive(a), Stated::Drive(b)) => a.kind == b.kind,
            (a, b) => a == b,
        };
        let word = slot_types().into_iter().find(|(_, _, t)| same(t)).map(|(w, ..)| w);
        word.unwrap_or_else(|| CardType::of_stated(&self.0).code()).to_string()
    }
}

impl crate::commands::input::Words for SlotType {
    const WORDS: &'static [&'static str] = &[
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
        let t = if t.eq_ignore_ascii_case("do") { "DQ" } else { t };
        slot_types().into_iter().find(|(w, ..)| w.eq_ignore_ascii_case(t)).map(|(.., s)| SlotType(s))
    }
}

/// The PLC type of a slot or of a node's head as a call names it (`coupler` reads as IM, `DO` as DQ).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlcType {
    Head(CardType),
    Slot(SlotType),
}

impl PlcType {
    /// As a call names it.
    pub fn text(&self) -> String {
        match self {
            PlcType::Head(t) => t.code().to_string(),
            PlcType::Slot(t) => t.text(),
        }
    }
}

impl crate::commands::input::Words for PlcType {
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

    fn read(text: &str) -> Option<PlcType> {
        let t = if text.trim().eq_ignore_ascii_case("coupler") { "IM" } else { text.trim() };
        let head = HEAD_TYPES.into_iter().find(|h| h.code().eq_ignore_ascii_case(t));
        head.map(PlcType::Head).or_else(|| SlotType::read(text).map(PlcType::Slot))
    }
}

/// `a DQ card`, `an AO card`.
pub fn with_article(t: CardType) -> String {
    let noun = t.noun();
    let an = matches!(t, CardType::Ai | CardType::Ao | CardType::Iol | CardType::Im | CardType::EndCap);
    format!("{} {noun}", if an { "an" } else { "a" })
}

/// What a card type's channels are: `digital outputs`, `analogue inputs`.
pub(crate) fn signal_words(t: CardType) -> &'static str {
    match t {
        CardType::Di => "digital inputs",
        CardType::Dq => "digital outputs",
        CardType::Ai => "analogue inputs",
        CardType::Ao => "analogue outputs",
        CardType::Iol => "IO-Link ports",
        _ => "channels",
    }
}

/// What changing a slot's type does, for the confirm step and the echo: it keeps its `channels` (`None`: it has
/// none), or this says why it cannot. `Its channels become analogue outputs (they were digital outputs); PLC variables and descriptions stay. It
/// keeps its 16 channels.`
pub fn change_words(from: CardType, to: CardType, channels: Option<u32>) -> String {
    let n = channels.map(|n| if n == 1 { "1 channel".to_string() } else { format!("{n} channels") });
    match (n, to.first_signal().is_some()) {
        (Some(n), true) => format!(
            "Its channels become {} (they were {}); PLC variables and descriptions stay. It keeps its {n}.",
            signal_words(to),
            signal_words(from)
        ),
        (Some(n), false) if to.keeps_channels() => format!("It keeps its {n}, each as it is."),
        (Some(n), false) => format!("It cannot keep its {n}: {} has none.", with_article(to)),
        (None, _) if to.has_channels() => "It takes the project's channel count for its new type.".to_string(),
        (None, _) => "Neither type has channels.".to_string(),
    }
}
