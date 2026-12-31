//! What a PLC slot is ([`SlotKind`]): its code, its words, the symbol that draws it and the signal its channels start with.

use crate::defaults::{self};
use crate::symbols::StarterKey;
use ecad_model::objects::plc::{ChannelKind, Signal};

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
    /// A type of the person's own; its name is [`crate::plc::node::type_name_of`].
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
    /// ([`crate::plc::node::has_channels`]).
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

    /// Its PLC type as a person reads it: its code (`DI`), else its word. A slot's own is [`crate::plc::node::type_name_of`].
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
