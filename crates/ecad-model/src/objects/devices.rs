//! What a device is: its [`DeviceType`], one of twelve groups, each with its own
//! data.
//!
//! # Semantics
//! A device's type is stored, never worked out from its symbol, its tag or a property word: the
//! symbol declares it ([`crate::Definition::device_type`]) and placing that symbol as a new device
//! copies it. Adding a symbol to an existing device never changes the type; changing it is one
//! [`crate::Op::ModifyDevice`].
//!
//! Each group exists because it has fields and methods no other group has; a group is added only
//! when a symbol needs fields or a calculation no group has. The groups start from IEC 81346-2's
//! top-level classes.
//!
//! This module holds the stored data only. The calculations on it (supply, load, protection,
//! switching…) are traits in `ecad-electrical`, implemented on these types;
//! the PLC groups' data is in [`crate::objects::plc`].
#![deny(clippy::wildcard_enum_match_arm)]

use serde::{Deserialize, Serialize};

use crate::objects::parts::PartLine;

crate::word_enum! {
    /// The group of a [`DeviceType`], without its data: for lists, filters and messages.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum DeviceGroup {
        PowerSupply,
        Protection,
        Switching,
        Sensor,
        Motor,
        Load,
        Indicator,
        TerminalStrip,
        Connector,
        PlcNode,
        PlcSlot,
        Busbar,
        General,
    }
}

/// Where a rating field's value comes from: what decides whether the rating line on the drawing shows
/// it by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldSource {
    /// What the device is (what a sensor senses): its symbol gives it, a person changes it, and it is no rating.
    Kind,
    /// The nameplate: shown by default.
    Plate,
    /// How the device is used in this design (a motor's starting, a lamp's flashing): shown by
    /// default.
    Design,
    /// The datasheet: kept, not shown unless the template adds it.
    Datasheet,
}

/// One rating field of a group, declared once: its word (in a template, `setprop rating.<word>`,
/// the agent's view), its label, where its value comes from, its value type, and how it is read and
/// written on a device's type.
///
/// # Semantics
/// `get` is the value as the drawing shows it, `None` when it is not set or this kind of device in
/// the group has no such field. `set` writes it from text through the type's parser
/// ([`fields::FieldValue`]); empty text clears it. The upper limits are the group's
/// ([`DeviceType::problem`]).
#[derive(Debug, Clone, Copy)]
pub struct RatingField {
    pub word: &'static str,
    /// As a person reads it (`Rated voltage`).
    pub label: &'static str,
    pub source: FieldSource,
    pub ty: fields::FieldType,
    /// The words its value is written after in a rating text.
    pub marker: Marker,
    pub get: fn(&DeviceType) -> Option<String>,
    pub set: fn(&mut DeviceType, Option<&str>) -> Result<(), fields::FieldError>,
    /// Whether `text` is a value of its type, on any kind of device in the group.
    pub reads: fn(&str) -> bool,
}

/// The words a rating field's value is written after (`cos φ 0.85`, `curve C`), from [`marks`].
/// Edited on its own, the field takes its value with or without them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marker {
    /// None: the value alone (`16 A`).
    None,
    /// In a rating text the value is read only after one of these words (`eff 91 %`): the value
    /// alone is another field's, or asked about.
    Needed(&'static [&'static str]),
    /// One of these words may come before the value (`curve C` or `C`).
    Allowed(&'static [&'static str]),
}

impl Marker {
    /// Its words; empty for [`Marker::None`].
    pub fn words(self) -> &'static [&'static str] {
        match self {
            Marker::None => &[],
            Marker::Needed(w) | Marker::Allowed(w) => w,
        }
    }

    /// Whether lower-case `text` starts with one of its words, as a word of its own.
    pub fn starts(self, text: &str) -> bool {
        self.words().iter().any(|w| text == *w || text.strip_prefix(w).is_some_and(|r| r.starts_with(' ')))
    }
}

impl PartialEq for RatingField {
    fn eq(&self, other: &Self) -> bool {
        self.word == other.word && self.label == other.label && self.source == other.source && self.ty == other.ty
    }
}

/// `parts`' texts joined by `, `.
pub(crate) fn join_parts(parts: &[(&str, String)]) -> String {
    parts.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(", ")
}

impl DeviceGroup {
    /// The fields its rating line can show, in their default order; empty for a group with no
    /// rating line.
    pub fn rating_fields(self) -> &'static [RatingField] {
        match self {
            DeviceGroup::PowerSupply => power_supply::FIELDS,
            DeviceGroup::Protection => protection::FIELDS,
            DeviceGroup::Switching => switching::FIELDS,
            DeviceGroup::Sensor => sensor::FIELDS,
            DeviceGroup::Motor => motor::FIELDS,
            DeviceGroup::Load => load::FIELDS,
            DeviceGroup::Indicator => indicator::FIELDS,
            DeviceGroup::Connector => CONNECTOR_FIELDS,
            DeviceGroup::PlcNode => &[],
            DeviceGroup::PlcSlot => PLC_SLOT_FIELDS,
            DeviceGroup::Busbar => busbar::FIELDS,
            DeviceGroup::TerminalStrip | DeviceGroup::General => &[],
        }
    }

    /// Its rating field with word `word`.
    pub fn rating_field(self, word: &str) -> Option<&'static RatingField> {
        self.rating_fields().iter().find(|f| f.word == word)
    }

    /// The fields its rating line shows by default: the plate and design fields, in order.
    pub fn default_template(self) -> Vec<&'static str> {
        self.rating_fields().iter().filter(|f| matches!(f.source, FieldSource::Plate | FieldSource::Design)).map(|f| f.word).collect()
    }

    /// Whether a symbol of the group draws its rating line beside it as a text of its own (a
    /// motor's nameplate, a lamp's colour and voltage); the others show their rating in the
    /// symbol's slots or not at all.
    pub fn draws_rating_text(self) -> bool {
        match self {
            DeviceGroup::Motor | DeviceGroup::Indicator => true,
            DeviceGroup::PowerSupply
            | DeviceGroup::Protection
            | DeviceGroup::Switching
            | DeviceGroup::Sensor
            | DeviceGroup::Load
            | DeviceGroup::TerminalStrip
            | DeviceGroup::Connector
            | DeviceGroup::PlcNode
            | DeviceGroup::PlcSlot
            | DeviceGroup::Busbar
            | DeviceGroup::General => false,
        }
    }

    /// The group's name as a person reads it (`Power supply`).
    pub fn label(self) -> &'static str {
        match self {
            DeviceGroup::PowerSupply => "Power supply",
            DeviceGroup::Protection => "Protection",
            DeviceGroup::Switching => "Switching",
            DeviceGroup::Sensor => "Sensor",
            DeviceGroup::Motor => "Motor",
            DeviceGroup::Load => "Load",
            DeviceGroup::Indicator => "Indicator",
            DeviceGroup::TerminalStrip => "Terminal strip",
            DeviceGroup::Connector => "Connector",
            DeviceGroup::PlcNode => "PLC node",
            DeviceGroup::PlcSlot => "PLC slot",
            DeviceGroup::Busbar => "Busbar",
            DeviceGroup::General => "General",
        }
    }
}

/// What a device is: its group and the data only that group has.
///
/// # Semantics
/// Written as the group's word with its data (`{"protection": {…}}`), or the bare word for a group
/// without data (`"general"`). An unknown group or field is a read error.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::{DeviceGroup, DeviceType, Protection};
/// let t = DeviceType::Protection(Protection::default());
/// assert_eq!(t.group(), DeviceGroup::Protection);
/// assert_eq!(serde_json::to_string(&t).unwrap(), r#"{"protection":{"fuse":{}}}"#);
/// assert_eq!(serde_json::to_string(&DeviceType::General).unwrap(), r#""general""#);
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceType {
    /// G and T: power supplies, batteries, transformers.
    PowerSupply(PowerSupply),
    /// F, and Q's protective switches: fuses, MCBs, RCDs, RCBOs, fuse banks, electronic circuit protectors.
    Protection(Protection),
    /// K and S: relays, contactors, SSRs, timers, push buttons, selectors, switch-disconnectors.
    Switching(Switching),
    /// B: proximity, float, limit and interlock switches, temperature sensors.
    Sensor(Box<Sensor>),
    /// M: motors.
    Motor(Motor),
    /// E and MB: heaters, valves, solenoids and other consumers.
    Load(Load),
    /// P: lamps, beacons, buzzers, meters.
    Indicator(Indicator),
    /// X: DIN-rail terminals.
    TerminalStrip(TerminalStrip),
    /// X: plugs, sockets, bulkheads. (Boxed: a group with much data keeps every op small.)
    Connector(Box<Connector>),
    /// K: a PLC node, with a CPU or a coupler at its head.
    PlcNode(PlcNode),
    /// K: an I/O, power or other slot in a node.
    PlcSlot(PlcSlot),
    /// WB: a busbar joining terminals as one conductor.
    Busbar(Busbar),
    /// Everything else: no fields and no methods of its own.
    #[default]
    General,
}

impl DeviceType {
    /// The group, without its data.
    pub fn group(&self) -> DeviceGroup {
        match self {
            DeviceType::PowerSupply(_) => DeviceGroup::PowerSupply,
            DeviceType::Protection(_) => DeviceGroup::Protection,
            DeviceType::Switching(_) => DeviceGroup::Switching,
            DeviceType::Sensor(_) => DeviceGroup::Sensor,
            DeviceType::Motor(_) => DeviceGroup::Motor,
            DeviceType::Load(_) => DeviceGroup::Load,
            DeviceType::Indicator(_) => DeviceGroup::Indicator,
            DeviceType::TerminalStrip(_) => DeviceGroup::TerminalStrip,
            DeviceType::Connector(_) => DeviceGroup::Connector,
            DeviceType::PlcNode(_) => DeviceGroup::PlcNode,
            DeviceType::PlcSlot(_) => DeviceGroup::PlcSlot,
            DeviceType::Busbar(_) => DeviceGroup::Busbar,
            DeviceType::General => DeviceGroup::General,
        }
    }

    /// A group's type with its default data (what a symbol declares before any value is filled
    /// in).
    pub fn of_group(group: DeviceGroup) -> DeviceType {
        match group {
            DeviceGroup::PowerSupply => DeviceType::PowerSupply(PowerSupply::default()),
            DeviceGroup::Protection => DeviceType::Protection(Protection::default()),
            DeviceGroup::Switching => DeviceType::Switching(Switching::default()),
            DeviceGroup::Sensor => DeviceType::Sensor(Box::default()),
            DeviceGroup::Motor => DeviceType::Motor(Motor::default()),
            DeviceGroup::Load => DeviceType::Load(Load::default()),
            DeviceGroup::Indicator => DeviceType::Indicator(Indicator::default()),
            DeviceGroup::TerminalStrip => DeviceType::TerminalStrip(TerminalStrip::default()),
            DeviceGroup::Connector => DeviceType::Connector(Box::default()),
            DeviceGroup::PlcNode => DeviceType::PlcNode(PlcNode::default()),
            DeviceGroup::PlcSlot => DeviceType::PlcSlot(PlcSlot::default()),
            DeviceGroup::Busbar => DeviceType::Busbar(Busbar::default()),
            DeviceGroup::General => DeviceType::General,
        }
    }

    /// Whether its group holds a rating in typed fields: a device of
    /// such a group with none of them set has no rating, whatever its note says.
    pub fn has_rating_fields(&self) -> bool {
        match self {
            DeviceType::Protection(_) => true,
            // A push button or selector is commonly unrated: only a coil or an SSR is warned about.
            DeviceType::Switching(s) => s.operator_kind() != OperatorKind::Manual,
            // A contact or a thermocouple has no supply: only a powered sensor is warned about.
            DeviceType::Sensor(s) => s.output.is_powered(),
            DeviceType::PowerSupply(_) | DeviceType::Motor(_) | DeviceType::Load(_) | DeviceType::Indicator(_) | DeviceType::Busbar(_) => true,
            DeviceType::TerminalStrip(_) | DeviceType::Connector(_) | DeviceType::PlcNode(_) | DeviceType::PlcSlot(_) | DeviceType::General => false,
        }
    }

    /// Whether it is only the name of other devices together (a PLC node): it has no symbol, part or place in a panel of
    /// its own.
    pub fn is_collection(&self) -> bool {
        matches!(self, DeviceType::PlcNode(_))
    }

    /// The rating fields this device takes, in its group's order: those of [`DeviceGroup::rating_fields`] its kind has.
    /// What is offered for it and what is written on it both go by the field's `set`.
    pub fn rating_fields(&self) -> impl Iterator<Item = &'static RatingField> {
        self.group().rating_fields().iter().filter(|f| (f.set)(&mut self.clone(), None) != Err(fields::FieldError::NotHere))
    }

    /// Its set rating fields as shown, each with its field word ([`DeviceGroup::rating_fields`]),
    /// in the order [`DeviceType::rating`] writes them.
    pub fn rating_parts(&self) -> Vec<(&'static str, String)> {
        self.group().rating_fields().iter().filter(|f| f.source != FieldSource::Kind).filter_map(|f| (f.get)(self).map(|v| (f.word, v))).collect()
    }

    /// Its rating line by a template: the set fields named by `words`, in that order, joined by
    /// `, `; `None` when none of them is set. A word the group has no field for shows nothing.
    pub fn rating_line(&self, words: &[&str]) -> Option<String> {
        let parts = self.rating_parts();
        let shown: Vec<(&str, String)> = words.iter().filter_map(|w| parts.iter().find(|(p, _)| p == w)).map(|(w, v)| (*w, v.clone())).collect();
        (!shown.is_empty()).then(|| join_parts(&shown))
    }

    /// Its typed rating as shown (`curve B, 16 A`), when a rating field is set.
    /// A field that only says how the device is used (an indicator's flashing) is not a rating.
    pub fn rating(&self) -> Option<String> {
        let parts = self.rating_parts();
        (!parts.is_empty() && *self != self.unrated()).then(|| join_parts(&parts))
    }

    /// The same type with its rating fields empty (its kind and contacts kept).
    pub fn unrated(&self) -> DeviceType {
        match self {
            DeviceType::Protection(p) => DeviceType::Protection(p.unrated()),
            DeviceType::Switching(s) => DeviceType::Switching(s.unrated()),
            DeviceType::Sensor(s) => DeviceType::Sensor(Box::new(s.unrated())),
            DeviceType::Motor(m) => DeviceType::Motor(m.unrated()),
            DeviceType::Load(l) => DeviceType::Load(l.unrated()),
            DeviceType::Indicator(i) => DeviceType::Indicator(i.unrated()),
            DeviceType::PowerSupply(p) => DeviceType::PowerSupply(p.unrated()),
            DeviceType::Busbar(_) => DeviceType::Busbar(Busbar::default()),
            // A strip's ratings are its fuses'; what is on its rail, its jumper bars, parts and offer stay.
            DeviceType::TerminalStrip(s) => DeviceType::TerminalStrip(s.unrated()),
            DeviceType::Connector(_) | DeviceType::PlcNode(_) | DeviceType::PlcSlot(_) | DeviceType::General => self.clone(),
        }
    }

    /// Why its data is not well formed, if it is not.
    pub fn problem(&self) -> Option<String> {
        match self {
            DeviceType::Protection(p) => p.problem(),
            DeviceType::Connector(c) => c.problem(),
            DeviceType::Switching(s) => s.problem(),
            DeviceType::Sensor(s) => s.problem(),
            DeviceType::TerminalStrip(s) => s.problem(),
            DeviceType::Motor(m) => m.problem(),
            DeviceType::Load(l) => l.problem(),
            DeviceType::Indicator(i) => i.problem(),
            DeviceType::PowerSupply(p) => p.problem(),
            DeviceType::PlcSlot(m) => m.problem(),
            DeviceType::Busbar(b) => b.problem(),
            DeviceType::PlcNode(_) | DeviceType::General => None,
        }
    }

    /// Whether this is [`DeviceType::General`] (left out of a definition's file record).
    pub fn is_general(&self) -> bool {
        matches!(self, DeviceType::General)
    }

    /// A terminal strip's data, when it is one.
    pub fn as_strip(&self) -> Option<&TerminalStrip> {
        match self {
            DeviceType::TerminalStrip(s) => Some(s),
            DeviceType::PowerSupply(_)
            | DeviceType::Protection(_)
            | DeviceType::Switching(_)
            | DeviceType::Sensor(_)
            | DeviceType::Motor(_)
            | DeviceType::Load(_)
            | DeviceType::Indicator(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => None,
        }
    }

    /// A connector's data, when it is one.
    pub fn as_connector(&self) -> Option<&Connector> {
        match self {
            DeviceType::Connector(c) => Some(c),
            DeviceType::PowerSupply(_)
            | DeviceType::Protection(_)
            | DeviceType::Switching(_)
            | DeviceType::Sensor(_)
            | DeviceType::Motor(_)
            | DeviceType::Load(_)
            | DeviceType::Indicator(_)
            | DeviceType::TerminalStrip(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => None,
        }
    }

    /// A protective device's data, when it is one.
    pub fn as_protection(&self) -> Option<&Protection> {
        match self {
            DeviceType::Protection(p) => Some(p),
            DeviceType::PowerSupply(_)
            | DeviceType::Switching(_)
            | DeviceType::Sensor(_)
            | DeviceType::Motor(_)
            | DeviceType::Load(_)
            | DeviceType::Indicator(_)
            | DeviceType::TerminalStrip(_)
            | DeviceType::Connector(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::Busbar(_)
            | DeviceType::General => None,
        }
    }
}

/// A [`RatingField`] stored in plain fields of a group's data: its word, label, source and value
/// type, how it shows (the type's own way unless `show` says) and the marker words it may start
/// with as shown (`after`, a list of [`marks`]), then, per kind of device that has it, the pattern
/// and the field.
macro_rules! rating_field {
    (@field $word:literal, $label:literal, $source:ident, $ty:ty, $show:expr, $marker:expr, $($pat:pat => $place:expr),+) => {
        $crate::objects::devices::RatingField {
            word: $word,
            label: $label,
            source: $crate::objects::devices::FieldSource::$source,
            ty: <$ty as $crate::objects::devices::fields::FieldValue>::TYPE,
            marker: $marker,
            get: |t| {
                $(if let $pat = t {
                    return $place.map($show);
                })+
                None
            },
            set: |t, v| {
                const MARKER: $crate::objects::devices::Marker = $marker;
                $(if let $pat = t {
                    return $crate::objects::devices::fields::put_after::<$ty>(MARKER.words(), &mut $place, v);
                })+
                Err($crate::objects::devices::fields::FieldError::NotHere)
            },
            reads: |v| {
                const MARKER: $crate::objects::devices::Marker = $marker;
                $crate::objects::devices::fields::put_after::<$ty>(MARKER.words(), &mut None, Some(v)).is_ok()
            },
        }
    };
    ($word:literal, $label:literal, $source:ident, $ty:ty, show $show:expr, after $after:expr, $($pat:pat => $place:expr),+ $(,)?) => {
        rating_field!(@field $word, $label, $source, $ty, $show, $crate::objects::devices::Marker::Needed($after), $($pat => $place),+)
    };
    ($word:literal, $label:literal, $source:ident, $ty:ty, show $show:expr, allow $allow:expr, $($pat:pat => $place:expr),+ $(,)?) => {
        rating_field!(@field $word, $label, $source, $ty, $show, $crate::objects::devices::Marker::Allowed($allow), $($pat => $place),+)
    };
    ($word:literal, $label:literal, $source:ident, $ty:ty, show $show:expr, $($pat:pat => $place:expr),+ $(,)?) => {
        rating_field!(@field $word, $label, $source, $ty, $show, $crate::objects::devices::Marker::None, $($pat => $place),+)
    };
    ($word:literal, $label:literal, $source:ident, $ty:ty, $($pat:pat => $place:expr),+ $(,)?) => {
        rating_field!(@field $word, $label, $source, $ty, <$ty as $crate::objects::devices::fields::FieldValue>::show, $crate::objects::devices::Marker::None, $($pat => $place),+)
    };
}

pub mod busbar;
pub mod contacts;
pub(crate) mod current_ratio;
pub mod fields;
pub(crate) mod frequency;
pub mod indicator;
pub(crate) mod ip_code;
pub mod load;
pub mod marks;
pub mod motor;
pub mod power_supply;
pub mod protection;
pub mod reading;
pub mod sensor;
pub mod switching;
pub(crate) mod terminal_strip;
pub(crate) mod vector_group;
pub use contacts::{ContactEntry, ContactLabel, ContactPoles, ContactSet, ContactTable, OwnTable, PoleKind, TableDescriptions, TableRows};

pub use power_supply::{PowerSupply, Psu, Transformer};

pub use vector_group::VectorGroup;

pub use current_ratio::CurrentRatio;

pub use protection::{
    Breaker, CurrentRange, ElectronicProtector, Fuse, FuseBank, FuseClass, FuseSize, MotorBreaker, Overload, Poles, Protection, ProtectionKind, Rcbo,
    Rcd, ResidualType, SingleFuse, TripClass, TripCurve,
};

pub use switching::{Control, Operator, OperatorKind, Switching};

pub use sensor::{Output, Sensing, Sensor};

pub use motor::{DutyType, EfficiencyClass, InsulationClass, Motor, MotorKind, Phases, Starting, WindingConnection};

pub use load::Load;

pub use busbar::Busbar;

pub use indicator::{Indicator, IndicatorColour, SignalType};

pub use ip_code::IpCode;

pub use frequency::{FrequencyRange, RatedFrequency};

pub use terminal_strip::{
    Accessory, AccessoryName, BAR_LENGTHS, BlockFunction, CARD_SIZES, GapItem, LevelLabel, MAX_LEVEL_LABEL, MAX_OFFER, MAX_PLACE_ITEMS,
    PositionLabel, StripDefaults, StripItem, StripItemKind, StripPart, TerminalBlock, TerminalNumbering, TerminalStrip, TerminalTypeRef, TypeCount,
    TypePart,
};

/// A connector: its family, pins and the part of each half.
///
/// # Semantics
/// - `family` is the one its symbol declares (a pin's symbol declares [`ConnectorFamily::Plain`]);
///   a half drawn with another family's symbol is the Checks row `connector-family`.
/// - `pins` is the pin count typed for the connector (1 to [`MAX_PINS`]); `None` takes the
///   symbols'.
/// - `pin_names` is a typed list of pin names in pin order (each 1 to [`MAX_PIN_NAME`]
///   characters, all different ignoring case, at most [`MAX_PINS`]); names not drawn yet are kept.
/// - `pin_descriptions` says what a pin carries, by its name; a pin without one is not in it.
/// - `socket` and `plug` are each half's own part, whole ([`PartLine`]): counted in pieces, so with no stock length.
/// - `mating` is whether it has mating halves (a socket and a plug): set by its
///   starter (a half or pin) or the `connector` command, never worked out from its symbol. A
///   one-piece connector (a bulkhead, `rj45`) is Connector-typed with `mating` false.
/// - `ignored` are the Checks rows its person chose to ignore.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connector {
    pub family: ConnectorFamily,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pins: Option<PinCount>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pin_names: Vec<PinName>,
    /// What each pin carries, by the pin's name: said once for both halves.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub pin_descriptions: std::collections::BTreeMap<PinName, PinDescription>,
    #[serde(default, skip_serializing_if = "PartLine::is_blank")]
    pub socket: PartLine,
    #[serde(default, skip_serializing_if = "PartLine::is_blank")]
    pub plug: PartLine,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mating: bool,
    /// Its rated current per contact, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_current: Option<crate::geometry::units::Amps>,
    /// Its rated voltage, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_voltage: Option<crate::geometry::units::Volts>,
    /// Its degree of protection when mated, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_rating: Option<IpCode>,
    /// The largest conductor its contacts take, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cross_section_max: Option<crate::geometry::units::Mm2>,
}

impl Connector {
    /// A connector of `family` with nothing else set.
    pub fn of_family(family: ConnectorFamily) -> Connector {
        Connector { family, ..Connector::default() }
    }

    /// The part of half `plug` (`false`: the socket).
    pub fn half(&self, plug: bool) -> &PartLine {
        if plug { &self.plug } else { &self.socket }
    }

    /// The part of half `plug`, to change.
    pub fn half_mut(&mut self, plug: bool) -> &mut PartLine {
        if plug { &mut self.plug } else { &mut self.socket }
    }

    /// Whether `key` is one of its `setprop` keys (`pins`, `pin_names`, `pin.<name>.description`,
    /// `half.<s|p>.<field>`).
    pub(crate) fn is_key(key: &str) -> bool {
        key == "pins" || key == "pin_names" || key.starts_with("half.") || Connector::pin_described(key).is_some()
    }

    /// The pin whose description `key` names (`pin.3.description`).
    pub fn pin_described(key: &str) -> Option<&str> {
        key.strip_prefix("pin.")?.strip_suffix(".description")
    }

    /// What pin `name` carries, when somebody said.
    pub fn pin_description(&self, name: &str) -> Option<&str> {
        self.pin_descriptions.iter().find(|(n, _)| n.as_str() == name).map(|(_, d)| d.as_str())
    }

    /// The value `setprop`'s `key` names, as text: the pin count, the pin names joined by commas, or a
    /// field of a half's part ([`PartLine::text`]).
    pub fn value(&self, key: &str) -> Option<String> {
        if key == "pins" {
            return self.pins.map(|n| n.get().to_string());
        }
        if key == "pin_names" {
            return (!self.pin_names.is_empty()).then(|| self.pin_names.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(","));
        }
        if let Some(pin) = Connector::pin_described(key) {
            return self.pin_description(pin).map(str::to_string);
        }
        if let Some(rest) = key.strip_prefix("half.") {
            let (side, field) = rest.split_once('.')?;
            let h = match side {
                "s" => &self.socket,
                "p" => &self.plug,
                _ => return None,
            };
            return h.text(field);
        }
        None
    }

    /// Why it is not well formed, if it is not: a pin count out of range, too many pin names, or a
    /// name twice (ignoring case).
    pub fn problem(&self) -> Option<String> {
        if let Some(n) = self.pins
            && !(1..=MAX_PINS).contains(&n.get())
        {
            return Some(format!("a connector has 1 to {MAX_PINS} pins, not {}", n.get()));
        }
        if self.pin_names.len() > usize::from(MAX_PINS) {
            return Some(format!("a connector has at most {MAX_PINS} pin names"));
        }
        if self.pin_descriptions.len() > usize::from(MAX_PINS) {
            return Some(format!("a connector has at most {MAX_PINS} pin descriptions"));
        }
        let within = |x: f64, max: f64| x.is_finite() && x > 0.0 && x <= max;
        if self.rated_current.is_some_and(|a| !within(a.0, CONNECTOR_MAX_AMPS))
            || self.rated_voltage.is_some_and(|v| !within(v.0, CONNECTOR_MAX_VOLTS))
            || self.cross_section_max.is_some_and(|s| !within(s.0, CONNECTOR_MAX_MM2))
        {
            return Some("a rating value of a connector is out of range".to_string());
        }
        for (half, name) in [(&self.socket, "socket"), (&self.plug, "plug")] {
            if let Some(why) = half.problem_in_pieces() {
                return Some(format!("a connector's {name}: {why}"));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for n in &self.pin_names {
            if n.as_str().trim().is_empty() || !seen.insert(n.as_str().to_lowercase()) {
                return Some(format!("pin name \"{n}\" is empty or listed twice"));
            }
        }
        None
    }
}

/// Most pins a connector has.
pub const MAX_PINS: u8 = 64;
/// The largest rated current per contact of a connector, in amperes.
const CONNECTOR_MAX_AMPS: f64 = 1000.0;
/// The largest rated voltage of a connector, in volts.
const CONNECTOR_MAX_VOLTS: f64 = 1500.0;
/// The largest cross-section a connector's contact takes, in square millimetres.
const CONNECTOR_MAX_MM2: f64 = 300.0;

/// A connector's rating fields, all from its datasheet: it has no rating line of its own, so they
/// show in the Device tab, answers and BOM columns.
/// A PLC slot's rating fields, from its datasheet: it has no rating line. One can draw nothing from the backplane.
static PLC_SLOT_FIELDS: &[RatingField] = &[
    rating_field!("supply", "Supply", Datasheet, crate::geometry::units::RatedVoltage, DeviceType::PlcSlot(m) => m.supply),
    rating_field!("power", "Power", Datasheet, crate::geometry::units::Watts, DeviceType::PlcSlot(m) => m.power),
    rating_field!(
        "backplane_capacity",
        "Backplane capacity",
        Datasheet,
        crate::geometry::units::MilliAmps,
        DeviceType::PlcSlot(m) => m.backplane_capacity
    ),
    RatingField {
        word: "backplane_current_drawn",
        label: "Backplane current drawn",
        source: FieldSource::Datasheet,
        ty: fields::FieldType::SmallCurrent,
        marker: Marker::None,
        get: |t| if let DeviceType::PlcSlot(m) = t { fields::shown(m.backplane_current_drawn) } else { None },
        set: |t, v| {
            let DeviceType::PlcSlot(m) = t else { return Err(fields::FieldError::NotHere) };
            fields::put_draw(&mut m.backplane_current_drawn, v)
        },
        reads: |v| fields::put_draw(&mut None, Some(v)).is_ok(),
    },
];

static CONNECTOR_FIELDS: &[RatingField] = &[
    rating_field!("current", "Rated current per contact", Datasheet, crate::geometry::units::Amps, DeviceType::Connector(c) => c.rated_current),
    rating_field!("voltage", "Rated voltage", Datasheet, crate::geometry::units::Volts, DeviceType::Connector(c) => c.rated_voltage),
    rating_field!("ip_rating", "IP rating (mated)", Datasheet, IpCode, DeviceType::Connector(c) => c.ip_rating),
    rating_field!(
        "cross_section_max",
        "Largest cross-section",
        Datasheet,
        crate::geometry::units::Mm2,
        DeviceType::Connector(c) => c.cross_section_max
    ),
];
/// Most characters of a pin name.
pub const MAX_PIN_NAME: usize = 8;
/// A pin name (`PE`, `13`).
pub type PinName = crate::naming::text::Text<MAX_PIN_NAME>;
/// A connector's pin count.
pub type PinCount = std::num::NonZeroU8;

/// Most characters of a listed family's word, and of a family's own name.
const MAX_FAMILY: usize = 32;
/// The name of a connector family of one's own.
pub type FamilyName = crate::naming::text::Text<MAX_FAMILY>;
/// Most characters of a pin's description.
pub const MAX_PIN_DESCRIPTION: usize = 64;
/// What a connector's pin carries, in words (`24 V`, `CAN H`, `Shield`).
pub type PinDescription = crate::naming::text::Text<MAX_PIN_DESCRIPTION>;

/// The word of a listed connector family: 1 to 32 lower-case letters, digits and underscores, stored as it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct FamilyWord(Box<str>);

impl FamilyWord {
    fn new(word: &str) -> Option<FamilyWord> {
        let ok = (1..=MAX_FAMILY).contains(&word.len()) && word.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'));
        ok.then(|| FamilyWord(word.into()))
    }
}

impl<'de> Deserialize<'de> for FamilyWord {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let word = String::deserialize(d)?;
        FamilyWord::new(&word).ok_or_else(|| serde::de::Error::custom(format!("`{}` is not a connector family's word", word.escape_debug())))
    }
}

/// A connector family: both halves of one connector have one.
///
/// # Semantics
/// Which families there are, with their names, usual pin counts and pin names, is data the electrical rules read; a file holds the
/// word only. So a word the program has no family for reads, and shows as it is.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::ConnectorFamily;
/// assert_eq!(serde_json::to_string(&ConnectorFamily::listed("m12")).unwrap(), r#""m12""#);
/// let own = ConnectorFamily::Custom("Hopper plug".parse().unwrap());
/// assert_eq!(serde_json::to_string(&own).unwrap(), r#"{"custom":"Hopper plug"}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorFamily {
    /// No family said.
    #[default]
    Plain,
    /// One of one's own, by its name.
    Custom(FamilyName),
    /// One of the listed families, by its word.
    #[serde(untagged)]
    Listed(FamilyWord),
}

impl ConnectorFamily {
    /// The word of [`ConnectorFamily::Plain`].
    const PLAIN: &str = "plain";

    /// The family of word `word`; [`ConnectorFamily::Plain`] for text that is not a family's word.
    pub fn listed(word: &str) -> ConnectorFamily {
        match FamilyWord::new(word) {
            Some(w) if word != Self::PLAIN => ConnectorFamily::Listed(w),
            _ => ConnectorFamily::Plain,
        }
    }

    /// Its word (one of one's own: its name).
    pub fn word(&self) -> &str {
        match self {
            ConnectorFamily::Plain => Self::PLAIN,
            ConnectorFamily::Custom(name) => name,
            ConnectorFamily::Listed(w) => &w.0,
        }
    }
}

pub use crate::objects::plc::{PlcNode, PlcSlot};

/// A device's rating note: text that does not read as its group's
/// rating ("see datasheet", a vendor code), never a second copy of the rating.
pub type RatingNote = crate::naming::text::Text<64>;

/// The `setprop` key of a device's rating (its typed rating fields, or its note).
pub const RATING_KEY: &str = "rating";
/// A fuse bank's output rating, or a strip's fuse position rating: `rating.<n>`.
pub const RATING_OF_PREFIX: &str = "rating.";

/// A device's description.
pub type Description = crate::naming::text::Text<256>;

/// A part's number, manufacturer or supplier part number.
pub type PartText = crate::naming::text::Text<64>;

/// The `setprop` key of a device's description.
pub const DESCRIPTION_KEY: &str = "description";
/// The word of a device's main part number (read with [`crate::Device::get`]; set with `partset`).
pub const MANUFACTURER_PART_NO_KEY: &str = "manufacturer_part_no";
/// The `setprop` key of a device's manufacturer (its `manufacturer` field).
pub const MANUFACTURER_KEY: &str = "manufacturer";
/// The `setprop` key of a device's supplier part number.
pub const SUPPLIER_PART_NO_KEY: &str = "supplier_part_no";
/// The `setprop` key of a device's supplier (who it is ordered from).
pub const SUPPLIER_KEY: &str = "supplier";
/// The key of the web address of a part's datasheet.
pub const DATASHEET_KEY: &str = "datasheet";
/// The key of the web address of the company's own place for a part.
pub const LINK_KEY: &str = "link";

/// One of a device's text fields ([`crate::Device`]), named by the `setprop` key that routes to it
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextField {
    Description,
}

impl TextField {
    /// Every text field, in the device's order.
    pub const ALL: [TextField; 1] = [TextField::Description];

    /// The `setprop` key that names it.
    pub fn key(self) -> &'static str {
        match self {
            TextField::Description => DESCRIPTION_KEY,
        }
    }

    /// The field `key` names, if it names one.
    pub fn of_key(key: &str) -> Option<TextField> {
        TextField::ALL.into_iter().find(|f| f.key() == key)
    }

    /// The most characters it holds.
    pub fn max_chars(self) -> usize {
        match self {
            TextField::Description => Description::MAX,
        }
    }

    /// Its name in messages and the inspector.
    pub fn label(self) -> &'static str {
        match self {
            TextField::Description => "description",
        }
    }
}
