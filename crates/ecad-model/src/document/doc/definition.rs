//! Symbol definitions: text slots, defaults, connection point places.

use serde::{Deserialize, Serialize};

use crate::geometry::geom::Pt;
use crate::geometry::point::PointKey;
use crate::geometry::units::Radians;
use crate::naming::text::Text;

use super::{device::*, drawing::*, settings::*};
use crate::objects::behaviour::{Behaviour, Graphic, SymbolStates};
use crate::objects::devices::DeviceType;
use crate::objects::panel_side::{DrawnFor, PanelSide};
use crate::objects::role::PartRole;

/// The device text a symbol slot places: one of the device's own
/// texts, or the rating of one of its connection points (`rating.A1`).
///
/// # Semantics
/// Stored as its word (`tag`, `manufacturer_part_no`, `rating.A1`), so a file reads as it always did. A
/// point's label is 1 to 64 characters with no control character.
///
/// # Example
/// ```
/// use ecad_model::SlotText;
/// assert_eq!(SlotText::parse("rating.A1"), Some(SlotText::PointRating("A1".into())));
/// assert_eq!(SlotText::ManufacturerPartNo.word(), "manufacturer_part_no");
/// assert_eq!(SlotText::parse("colour"), None);
/// assert_eq!(serde_json::to_string(&SlotText::Tag).unwrap(), r#""tag""#);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum SlotText {
    Tag,
    Description,
    Rating,
    ManufacturerPartNo,
    Manufacturer,
    SupplierPartNo,
    Function,
    Location,
    /// The rating of the connection point keyed so in the symbol: of the label it has on the device.
    PointRating(String),
    /// A contact table row's nth label (1 to 3: a change-over's common, NC side and NO side), `contact_label.2`.
    ContactLabel(u8),
    /// A contact table row's place: where that contact is drawn.
    ContactPlace,
    /// The number of a reference arrow's wire.
    WireNumber,
    /// Where a reference arrow's other end is.
    ReferencePlace,
}

impl SlotText {
    /// The device's own texts, in the order a symbol lists them.
    pub const OWN: [SlotText; 8] = [
        SlotText::Tag,
        SlotText::Description,
        SlotText::Rating,
        SlotText::ManufacturerPartNo,
        SlotText::Manufacturer,
        SlotText::SupplierPartNo,
        SlotText::Function,
        SlotText::Location,
    ];

    /// A reference arrow's texts, in the order its symbol lists them.
    pub const ARROW: [SlotText; 3] = [SlotText::WireNumber, SlotText::ReferencePlace, SlotText::Description];

    /// Most characters of a point label in [`SlotText::PointRating`].
    pub(crate) const MAX_LABEL: usize = 64;

    /// Its word, as stored and typed (`manufacturer_part_no`, `rating.A1`).
    pub fn word(&self) -> std::borrow::Cow<'static, str> {
        use std::borrow::Cow;
        Cow::Borrowed(match self {
            SlotText::Tag => "tag",
            SlotText::Description => "description",
            SlotText::Rating => "rating",
            SlotText::ManufacturerPartNo => "manufacturer_part_no",
            SlotText::Manufacturer => "manufacturer",
            SlotText::SupplierPartNo => "supplier_part_no",
            SlotText::Function => "function",
            SlotText::Location => "location",
            SlotText::PointRating(l) => return Cow::Owned(format!("rating.{l}")),
            SlotText::ContactLabel(n) => return Cow::Owned(format!("contact_label.{n}")),
            SlotText::ContactPlace => "contact_place",
            SlotText::WireNumber => "wire_number",
            SlotText::ReferencePlace => "reference_place",
        })
    }

    /// The slot text a word names, if it names one.
    pub fn parse(word: &str) -> Option<SlotText> {
        if let Some(l) = word.strip_prefix("rating.") {
            let ok = !l.is_empty() && l.chars().count() <= Self::MAX_LABEL && !l.chars().any(char::is_control);
            return ok.then(|| SlotText::PointRating(l.to_string()));
        }
        if let Some(n) = word.strip_prefix("contact_label.") {
            return n.parse::<u8>().ok().filter(|n| (1..=3).contains(n)).map(SlotText::ContactLabel);
        }
        SlotText::OWN.into_iter().chain([SlotText::ContactPlace, SlotText::WireNumber, SlotText::ReferencePlace]).find(|t| t.word() == word)
    }
}

impl std::fmt::Display for SlotText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.word())
    }
}

/// A word that names no device text a slot may place.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a device text")]
pub struct NotASlotText(pub String);

impl TryFrom<String> for SlotText {
    type Error = NotASlotText;
    fn try_from(s: String) -> std::result::Result<SlotText, NotASlotText> {
        SlotText::parse(&s).ok_or(NotASlotText(s))
    }
}

impl From<SlotText> for String {
    fn from(t: SlotText) -> String {
        t.word().into_owned()
    }
}

/// Where a device text of a placed copy goes, in the symbol's frame (a definition's text slots). An anchor
/// only: size and style come from the text styles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextSlot {
    /// The device text it places.
    pub text: SlotText,
    pub at: Pt,
    #[serde(default, skip_serializing_if = "is_default")]
    pub h: TextHAlign,
    #[serde(default, skip_serializing_if = "is_default")]
    pub v: TextVAlign,
    /// Counter-clockwise.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation: Radians,
}

/// How a placed copy of a symbol joins a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Join {
    /// A device of its own: a new tag on each placement.
    #[default]
    Device,
    /// Part of a named device.
    Part,
}

impl Join {
    /// The word a person types and sees: `device` or `part`.
    pub fn word(self) -> &'static str {
        match self {
            Join::Device => "device",
            Join::Part => "part",
        }
    }

    /// The join a word names, ignoring case and spaces around it.
    pub fn of_word(w: &str) -> Option<Join> {
        [Join::Device, Join::Part].into_iter().find(|j| j.word().eq_ignore_ascii_case(w.trim()))
    }
}

/// Why a symbol default was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SymbolDefaultError {
    /// A `join` that is neither `device` nor `part`.
    #[error("A symbol joins a device as `device` or `part`.")]
    Join,
    /// A text value that is too long or holds a hidden character.
    #[error("The symbol's {which}: {error}.")]
    Text { which: &'static str, error: crate::naming::text::TextError },
    /// A `has_polarity` that is neither yes nor no.
    #[error("A symbol's has_polarity is yes or no.")]
    HasPolarity,
    /// A `family` that is none of the families' words.
    #[error("A symbol's family is one of: {}.", <SymbolFamily as crate::naming::words::Word>::WORDS.join(", "))]
    Family,
}

crate::word_enum! {
    /// What kind of symbol a symbol is, in the order the symbol lists show the kinds: the lists group by it. `Other` is for
    /// one that fits none of the others.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum SymbolFamily {
        Contacts,
        /// Coils and what a circuit drives: motors, valves, heaters.
        Actuators,
        Protection,
        /// Power supplies and transformers.
        Supplies,
        Sensors,
        /// Signals and lamps.
        Signals,
        Terminals,
        Connectors,
        /// Reference arrows.
        References,
        Plc,
        Other,
    }
}

/// One of a symbol's own default values, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SymbolDefault {
    Key,
    Prefix,
    Description,
    Rating,
    Join,
    Aliases,
    Family,
    HasPolarity,
}

impl SymbolDefault {
    /// Every default, in the order a symbol lists them.
    pub const ALL: [SymbolDefault; 8] = [
        SymbolDefault::Key,
        SymbolDefault::Prefix,
        SymbolDefault::Description,
        SymbolDefault::Rating,
        SymbolDefault::Join,
        SymbolDefault::Aliases,
        SymbolDefault::Family,
        SymbolDefault::HasPolarity,
    ];

    /// Its name in a command's `defaults` (`prefix`).
    pub fn word(self) -> &'static str {
        match self {
            SymbolDefault::Key => "key",
            SymbolDefault::Prefix => "prefix",
            SymbolDefault::Description => "description",
            SymbolDefault::Rating => "rating",
            SymbolDefault::Join => "join",
            SymbolDefault::Aliases => "aliases",
            SymbolDefault::Family => "family",
            SymbolDefault::HasPolarity => "has_polarity",
        }
    }

    /// The default a name names, exactly.
    pub fn of_word(w: &str) -> Option<SymbolDefault> {
        SymbolDefault::ALL.into_iter().find(|d| d.word() == w)
    }
}

/// A symbol's own default values: typed fields, each left out of
/// the file when not set. A starter has none but `has_polarity`, and
/// a reference arrow its `family`.
///
/// # Semantics
/// - `key` names a project symbol; `prefix` is a new device's tag prefix; `description` and
///   `rating` are a new device's texts (the rating read against the definition's device type when
///   the symbol is saved); `join` says whether a placed copy is a device of its own or a part of a
///   named one; `aliases` are search words; `family` groups symbols in the library.
/// - `has_polarity` says that a device of the symbol works one way round only, so Checks reports one whose + and - are
///   swapped; a device may say otherwise ([`Device::has_polarity`](crate::Device)). Which point is + and which is - is
///   each point's ([`ConnectionPointDef`]).
/// - Text values are kept trimmed and never empty: [`SymbolDefaults::set`] clears a value given as
///   blank. Lengths and shapes are the symbol command's rules.
///
/// # Example
/// ```
/// use ecad_model::{Join, SymbolDefault, SymbolDefaults};
/// let mut d = SymbolDefaults::default();
/// d.set(SymbolDefault::Key, " float1 ").unwrap();
/// d.set(SymbolDefault::Join, "Part").unwrap();
/// d.set(SymbolDefault::Aliases, "level, float").unwrap();
/// assert_eq!(d.key.as_ref().map(|k| k.as_str()), Some("float1"));
/// assert_eq!(d.join, Some(Join::Part));
/// assert_eq!(d.get(SymbolDefault::Aliases).as_deref(), Some("level, float"));
/// assert_eq!(
///     serde_json::to_string(&d).unwrap(),
///     r#"{"key":"float1","join":"part","aliases":["level","float"]}"#
/// );
/// assert!(d.set(SymbolDefault::Join, "both").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolDefaults {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Text<64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<Text<64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Text<400>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<Text<200>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<Join>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<Text<200>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<SymbolFamily>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_polarity: bool,
}

impl SymbolDefaults {
    /// Whether no default is set.
    pub fn is_empty(&self) -> bool {
        *self == SymbolDefaults::default()
    }

    /// Default `which` as text (`join` as its word, `aliases` joined by `, `), if set.
    pub fn get(&self, which: SymbolDefault) -> Option<String> {
        match which {
            SymbolDefault::Key => self.key.as_ref().map(Text::to_string),
            SymbolDefault::Prefix => self.prefix.as_ref().map(Text::to_string),
            SymbolDefault::Description => self.description.as_ref().map(Text::to_string),
            SymbolDefault::Rating => self.rating.as_ref().map(Text::to_string),
            SymbolDefault::Join => self.join.map(|j| j.word().to_string()),
            SymbolDefault::Aliases => (!self.aliases.is_empty()).then(|| self.aliases.iter().map(Text::as_str).collect::<Vec<_>>().join(", ")),
            SymbolDefault::Family => self.family.map(|f| crate::naming::words::Word::word(f).to_string()),
            SymbolDefault::HasPolarity => self.has_polarity.then(|| crate::naming::words::flag_word(true).to_string()),
        }
    }

    /// Sets default `which` from typed text, trimmed; blank text clears it. `aliases` is a list
    /// separated by commas.
    ///
    /// # Errors
    /// [`SymbolDefaultError`]: a `join` that is neither `device` nor `part`, or a text that is too
    /// long or holds a hidden character.
    pub fn set(&mut self, which: SymbolDefault, value: &str) -> std::result::Result<(), SymbolDefaultError> {
        fn text<const N: usize>(which: SymbolDefault, v: &str) -> std::result::Result<Option<Text<N>>, SymbolDefaultError> {
            if v.is_empty() {
                return Ok(None);
            }
            Text::new(v).map(Some).map_err(|error| SymbolDefaultError::Text { which: which.word(), error })
        }
        let v = value.trim();
        match which {
            SymbolDefault::Key => self.key = text(which, v)?,
            SymbolDefault::Prefix => self.prefix = text(which, v)?,
            SymbolDefault::Description => self.description = text(which, v)?,
            SymbolDefault::Rating => self.rating = text(which, v)?,
            SymbolDefault::Join => {
                self.join = if v.is_empty() { None } else { Some(Join::of_word(v).ok_or(SymbolDefaultError::Join)?) };
            }
            SymbolDefault::Aliases => {
                self.aliases = v
                    .split(',')
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .map(|a| Text::new(a).map_err(|error| SymbolDefaultError::Text { which: which.word(), error }))
                    .collect::<std::result::Result<_, _>>()?;
            }
            SymbolDefault::Family => {
                self.family =
                    if v.is_empty() { None } else { Some(<SymbolFamily as crate::naming::words::Word>::parse(v).ok_or(SymbolDefaultError::Family)?) };
            }
            SymbolDefault::HasPolarity => {
                self.has_polarity = !v.is_empty() && crate::naming::words::flag(v).ok_or(SymbolDefaultError::HasPolarity)?;
            }
        }
        Ok(())
    }
}

/// Most characters of a definition's name.
pub const MAX_DEFINITION_NAME: usize = 128;
/// A definition's (symbol's) name.
pub type DefinitionName = Text<MAX_DEFINITION_NAME>;

/// A project-local copy of a library definition.
///
/// # Semantics
/// - Of a symbol that draws itself (`smart`), `graphics` and `connection_points` are only ever what comes of it: two such symbols are the same when
///   what they are made of is, whatever those two hold. Nothing else sets them ([`Definition::draw_itself`]), and a document refuses a symbol whose
///   picture is another (I7).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Definition {
    pub name: DefinitionName,
    pub origin: Option<Origin>,
    pub graphics: Vec<Graphic>,
    pub connection_points: Vec<ConnectionPointDef>,
    /// Groups of terminal keys joined inside the device: every terminal of one
    /// group is on one net. Empty for almost every definition, and then left out of the file so
    /// existing content hashes do not change. A bridge may name a key the placement writes rather
    /// than one of the definition's own (a connector half bridges the side keys
    /// `.s` and `.p`; [`crate::document::invariant::is_placement_key`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bridges: Vec<Vec<PointKey>>,
    /// Where the device texts of a placed copy go. Empty for the starters, whose
    /// anchors are catalogue code; left out of the file when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<TextSlot>,
    /// The symbol's own default values; left out of the file when empty.
    #[serde(default, skip_serializing_if = "SymbolDefaults::is_empty")]
    pub defaults: SymbolDefaults,
    /// The origin of the definition an edited copy came from. Never followed by
    /// the reader, so a cycle cannot loop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<Origin>,
    /// What a device this symbol starts is: placing the symbol as a new
    /// device copies it. Left out of the file for [`DeviceType::General`].
    #[serde(default, skip_serializing_if = "DeviceType::is_general")]
    pub device_type: DeviceType,
    /// A placed copy's part in its device: copied into the
    /// representation's [`Role::Part`](crate::objects::role::Role::Part) when the symbol is placed. Left out of the file for
    /// [`PartRole::Other`].
    #[serde(default, skip_serializing_if = "PartRole::is_other")]
    pub part_role: PartRole,
    /// What the device it draws does in a circuit: its kind, what its points are for, its contacts. Left out of the file while
    /// it says nothing.
    #[serde(default, skip_serializing_if = "says_nothing")]
    pub behaviour: Box<Behaviour>,
    /// The states it can be drawn in. Left out of the file while it has none.
    #[serde(default, skip_serializing_if = "has_none")]
    pub states: Box<SymbolStates>,
    /// What it is made of, where it draws itself: then its graphics and its connection points are worked out of this and of its behaviour
    /// ([`Definition::draw_itself`]), and only this is stored. Left out of the file for a symbol that is as it is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smart: Option<Box<crate::objects::smart::Smart>>,
    /// How the device it draws stands on a panel. Left out of the file while it says nothing.
    #[serde(default, skip_serializing_if = "is_unsaid")]
    pub panel: Box<PanelSide>,
    /// Which drawing it is made for. Left out of the file for a schematic.
    #[serde(default, skip_serializing_if = "DrawnFor::is_schematic")]
    pub drawn_for: DrawnFor,
}

impl PartialEq for Definition {
    fn eq(&self, other: &Self) -> bool {
        let Definition {
            name,
            origin,
            graphics,
            connection_points,
            bridges,
            texts,
            defaults,
            derived_from,
            device_type,
            part_role,
            behaviour,
            states,
            smart,
            panel,
            drawn_for,
        } = self;
        // What comes of it is never compared, only what it comes of.
        let is_drawn_alike = smart.is_some() || (*graphics == other.graphics && *connection_points == other.connection_points);
        *smart == other.smart
            && is_drawn_alike
            && *name == other.name
            && *origin == other.origin
            && *bridges == other.bridges
            && *texts == other.texts
            && *defaults == other.defaults
            && *derived_from == other.derived_from
            && *device_type == other.device_type
            && *part_role == other.part_role
            && *behaviour == other.behaviour
            && *states == other.states
            && *panel == other.panel
            && *drawn_for == other.drawn_for
    }
}

fn says_nothing(b: &Behaviour) -> bool {
    b.is_empty()
}

fn has_none(s: &SymbolStates) -> bool {
    s.is_empty()
}

fn is_unsaid(p: &PanelSide) -> bool {
    p.is_empty()
}

impl Definition {
    /// Whether it says where the texts of a placed copy go, so that no tag block is drawn for it: any slot but the
    /// ratings of its own connection points, which are drawn as well as the block.
    pub fn places_own_texts(&self) -> bool {
        self.texts.iter().any(|t| !matches!(t.text, SlotText::PointRating(_)))
    }

    /// A definition named `name` with nothing in it yet: no origin, graphics, connection points,
    /// bridges, text slots or defaults; a general device; part role other.
    pub fn new(name: DefinitionName) -> Self {
        Definition {
            name,
            origin: None,
            graphics: Vec::new(),
            connection_points: Vec::new(),
            bridges: Vec::new(),
            texts: Vec::new(),
            defaults: SymbolDefaults::default(),
            derived_from: None,
            device_type: DeviceType::default(),
            part_role: PartRole::default(),
            behaviour: Box::default(),
            states: Box::default(),
            smart: None,
            panel: Box::default(),
            drawn_for: DrawnFor::default(),
        }
    }

    /// Works out its graphics and its connection points, where it draws itself. Called once when it is made or read, and never after.
    pub fn draw_itself(&mut self) {
        if let Some(smart) = &self.smart {
            let picture = smart.first_picture(&self.behaviour.main);
            (self.graphics, self.connection_points) = (picture.graphics, picture.points);
        }
    }

    /// The keys of every point it can draw: its own, and those that one which draws itself has with the most it may draw.
    pub fn every_key(&self) -> Vec<PointKey> {
        match &self.smart {
            Some(smart) => smart.every_key(&self.behaviour.main),
            None => self.connection_points.iter().map(|p| p.key.clone()).collect(),
        }
    }

    /// The keys bridged to `key` inside the device (not `key` itself), from [`Definition::bridges`].
    pub(crate) fn bridged_with<'a>(&'a self, key: &'a PointKey) -> impl Iterator<Item = &'a PointKey> + 'a {
        self.bridges.iter().filter(move |g| g.contains(key)).flat_map(|g| g.iter()).filter(move |k| *k != key)
    }
}
