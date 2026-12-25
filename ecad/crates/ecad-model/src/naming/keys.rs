//! The property keys a project may store, in one list.
//!
//! The property bags hold only presentation choices, the defaults registry's values
//! stored per object, and keys a person adds by hand. Every key the program itself reads or writes is
//! named here once:
//! - [`KEYS`]: a fixed key (`tag`, `number`), with its [`Area`], the objects that may hold it and the
//!   shape of its value. It also holds each key not yet moved into a struct field; a key that moves is
//!   taken out and added to [`RESERVED`].
//! - [`FAMILIES`]: keys built from a pattern (`text.<kind>.style`), one
//!   [`Family::build`] / [`Family::parse`] pair for all of them.
//! - [`RESERVED`]: keys that became struct fields. A bag holding one is a read error.
//!
//! The defaults registry's own entries (`text.tag.height`) are listed by the registry in
//! ecad-electrical, not here; [`area_of`] still classifies them by their first word.
//!
//! This module excludes what a key's value means: [`PropsExt`] reads a value's shape (yes/no,
//! whole number, text), and the module that owns a key decides what it does.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use crate::Properties;
use crate::naming::words::{self, Word};

/// A property key the program reads or writes, named once in [`KEYS`] (or built by a
/// [`Family`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PropKey(pub &'static str);

impl PropKey {
    /// The key text, as stored.
    pub fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for PropKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

crate::word_enum! {
    /// What part of the project a key belongs to: the one place a key's prefix is read.
    /// Views route property writes by it.
    ///
    /// The first nineteen are the defaults registry's areas, in its order and with its words (a
    /// registry key starts with `<word>.`); the rest classify the stored keys outside the registry.
    /// The transitional areas go as their keys become struct fields, leaving the registry
    /// areas and [`Area::Free`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Area {
        Text,
        Wiring,
        Wire,
        Tags,
        Revisions,
        Print,
        Symbol,
        TerminalBlock,
        Connector,
        #[strum(serialize = "strippage")]
        StripPage,
        Bom,
        Location,
        Continuation,
        Plc,
        Page,
        Front,
        Rating,
        Panel,
        Power,
        /// A device's, wire's or cable's identity: its tag or wire number and whether it is fixed.
        Identity,
        /// Tag numbering's project state: provisional tags, high-water resets.
        Numbering,
        /// The `=` function and `+` location codes stored on a page or the project.
        Designation,
        /// Anything else: a person's own property.
        Free,
    }
}

impl Area {
    /// The defaults registry's areas, in its order.
    pub const REGISTRY: [Area; 19] = [
        Area::Text,
        Area::Wiring,
        Area::Wire,
        Area::Tags,
        Area::Revisions,
        Area::Print,
        Area::Symbol,
        Area::TerminalBlock,
        Area::Connector,
        Area::StripPage,
        Area::Bom,
        Area::Location,
        Area::Continuation,
        Area::Plc,
        Area::Page,
        Area::Front,
        Area::Rating,
        Area::Panel,
        Area::Power,
    ];

    /// Whether this is one of the registry's areas.
    pub fn is_registry(self) -> bool {
        Area::REGISTRY.contains(&self)
    }
}

/// An object that may hold a property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Holder {
    Project,
    Page,
    Device,
    Wire,
    Cable,
    Representation,
}

/// The shape a key's stored value must have.
#[derive(Debug, Clone, Copy)]
pub enum ValueSpec {
    /// Free text of 1 to this many characters.
    Text { max_chars: usize },
    /// A yes/no value ([`words::flag`]); written `yes` or `no`.
    Flag,
    /// A whole number of at most `max` ([`words::uint`]).
    Uint { max: u32 },
    /// Text that the module owning the key reads with its own rule (a tag, a sheet spec, a link
    /// range).
    Ruled,
}

/// A fixed key and what may hold it.
#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    pub key: PropKey,
    pub area: Area,
    pub holders: &'static [Holder],
    pub value: ValueSpec,
}

/// Keys built from a pattern: each `{}` is one part (a word, an id, a number). Every part but a
/// last one at the end of the pattern is one dot-free segment; a last part at the very end may hold
/// dots.
#[derive(Debug, Clone, Copy)]
pub struct Family {
    /// `text.{}.style`.
    pub pattern: &'static str,
    pub area: Area,
    pub holders: &'static [Holder],
    pub value: ValueSpec,
}

impl Family {
    /// The number of parts the pattern takes.
    pub fn arity(&self) -> usize {
        self.pattern.matches("{}").count()
    }

    /// The key with these parts; `None` when the count is wrong, a part is empty, or a part that
    /// must be one segment holds a dot.
    pub fn build(&self, parts: &[&str]) -> Option<String> {
        let pieces: Vec<&str> = self.pattern.split("{}").collect();
        if parts.len() + 1 != pieces.len() {
            return None;
        }
        let mut out = String::with_capacity(self.pattern.len() + parts.iter().map(|p| p.len()).sum::<usize>());
        for (i, piece) in pieces.iter().enumerate() {
            out.push_str(piece);
            if let Some(part) = parts.get(i) {
                let open_end = i + 2 == pieces.len() && pieces.last().is_some_and(|p| p.is_empty());
                if part.is_empty() || (!open_end && part.contains('.')) {
                    return None;
                }
                out.push_str(part);
            }
        }
        Some(out)
    }

    /// The parts of `key` when it is one of this family's keys.
    pub fn parse<'k>(&self, key: &'k str) -> Option<Vec<&'k str>> {
        let pieces: Vec<&str> = self.pattern.split("{}").collect();
        let (first, rest) = pieces.split_first()?;
        let mut tail = key.strip_prefix(first)?;
        let mut parts = Vec::with_capacity(rest.len());
        for (i, piece) in rest.iter().enumerate() {
            let last = i + 1 == rest.len();
            let part = if last && piece.is_empty() {
                std::mem::take(&mut tail)
            } else {
                let end = tail.find('.').unwrap_or(tail.len());
                let (part, after) = tail.split_at(end);
                tail = after.strip_prefix(piece)?;
                part
            };
            if part.is_empty() {
                return None;
            }
            parts.push(part);
        }
        tail.is_empty().then_some(parts)
    }
}

/// A device's description.
pub const DESCRIPTION: PropKey = PropKey(crate::objects::devices::DESCRIPTION_KEY);
/// A device's part number.
pub const PART_NUMBER: PropKey = PropKey(crate::objects::devices::PART_NUMBER_KEY);
/// A device's maker.
pub const MAKER: PropKey = PropKey(crate::objects::devices::MAKER_KEY);
/// A device's article number.
pub(crate) const ARTICLE_NUMBER: PropKey = PropKey(crate::objects::devices::ARTICLE_KEY);
/// A device's supplier.
pub(crate) const SUPPLIER: PropKey = PropKey(crate::objects::devices::SUPPLIER_KEY);
/// A device's type text.
pub(crate) const TYPE_TEXT: PropKey = PropKey(crate::objects::devices::TYPE_KEY);
/// A device's or cable's tag.
pub const TAG: PropKey = PropKey(crate::naming::tag::TAG_KEY);
/// Whether the project gives provisional tags (yes/no).
pub(crate) const NUMBERING_PROVISIONAL: PropKey = PropKey(crate::naming::tag::PROVISIONAL_SETTING);
/// A wire's number.
pub const WIRE_NUMBER: PropKey = PropKey(crate::connectivity::WIRE_NUMBER);
/// Whether a wire's number is fixed (yes/no).
pub const WIRE_NUMBER_FIXED: PropKey = PropKey(crate::connectivity::WIRE_NUMBER_FIXED);
/// The `=` function code of a page or the project.
pub const FUNCTION: PropKey = PropKey(crate::document::book::FUNCTION_KEY);
/// The `+` location code of a page or the project.
pub const LOCATION: PropKey = PropKey(crate::document::book::LOCATION_KEY);

/// The fixed keys the program stores outside the defaults registry. One key per line, so a change adds or
/// removes lines.
#[rustfmt::skip]
pub const KEYS: &[KeySpec] = &[
    KeySpec { key: TAG, area: Area::Identity, holders: &[Holder::Cable], value: ValueSpec::Ruled },
    KeySpec { key: NUMBERING_PROVISIONAL, area: Area::Numbering, holders: &[Holder::Project], value: ValueSpec::Flag },
    KeySpec { key: FUNCTION, area: Area::Designation, holders: &[Holder::Page, Holder::Project], value: ValueSpec::Ruled },
    KeySpec { key: LOCATION, area: Area::Designation, holders: &[Holder::Page, Holder::Project], value: ValueSpec::Ruled },
];

/// The key families. One family per line.
#[rustfmt::skip]
pub const FAMILIES: &[Family] = &[
    Family { pattern: "text.{}.{}.style", area: Area::Text, holders: &[Holder::Project, Holder::Page, Holder::Device, Holder::Representation], value: ValueSpec::Ruled },
    Family { pattern: "text.{}.{}.show", area: Area::Text, holders: &[Holder::Project, Holder::Page, Holder::Device, Holder::Representation], value: ValueSpec::Ruled },
];

/// Keys that became struct fields: a property bag holding one is a read error.
/// Keys move here from [`KEYS`] when they become fields. One key per line.
#[rustfmt::skip]
pub const RESERVED: &[PropKey] = &[
    // A page's fields.
    PropKey(crate::document::book::NUMBER_KEY),
    PropKey(crate::document::book::FOLDER_KEY),
    PropKey(crate::document::sheet::SHEET_KEY),
    PropKey(crate::document::sheet::TITLE_BLOCK_KEY),
    PropKey(crate::document::sheet::GENERATED_KEY),
    PropKey(crate::document::page::STRIP_KEY),
    PropKey(crate::document::sheet::PAGE_TYPE_KEY),
    // A wire's number and its fixed flag are `Wire.number`.
    WIRE_NUMBER,
    WIRE_NUMBER_FIXED,
    // The contacts a part offers and where its table goes.
    PropKey("contacts"),
    PropKey("mirror"),
    // A PLC module's and station's fields.
    PropKey("plc.rack"),
    PropKey("plc.slot"),
    PropKey("plc.channels"),
    PropKey("plc.addr.start.input"),
    PropKey("plc.addr.start.output"),
    PropKey("plc.addr.size"),
    PropKey("plc.kind"),
];

/// Keys that became struct fields on one holder only: a page's and the
/// project's location and function are ids now. A device's own fields are [`DEVICE_FIELDS`].
#[rustfmt::skip]
pub const RESERVED_ON: &[(Holder, PropKey)] = &[
    (Holder::Page, LOCATION),
    (Holder::Page, FUNCTION),
    (Holder::Project, LOCATION),
    (Holder::Project, FUNCTION),
    // The project's info.
    (Holder::Project, PropKey("title")),
    (Holder::Project, PropKey("drawing_number")),
    (Holder::Project, PropKey("customer")),
    (Holder::Project, PropKey("site")),
    (Holder::Project, PropKey("status")),
    (Holder::Project, PropKey("cover.notes")),
    // A PLC station's own slots, first slot and first bytes, and a module's own first channel, pin layout and
    // bytes a channel, are `PlcRack` and `PlcModule` fields (the project's defaults keep these keys).
    (Holder::Device, PropKey("plc.slots")),
    (Holder::Device, PropKey("plc.slot.first")),
    (Holder::Device, PropKey("plc.address.start.input")),
    (Holder::Device, PropKey("plc.address.start.output")),
    (Holder::Device, PropKey("plc.channel.first")),
    (Holder::Device, PropKey("plc.pins")),
    (Holder::Device, PropKey("plc.address.analog.bytes")),
    (Holder::Device, PropKey("plc.address.iol.bytes")),
    // A wire's own type is `Wire.wire_type`.
    (Holder::Wire, PropKey(crate::connectivity::wiring::WIRE_CATEGORY)),
    // A cable's type is `Cable.cable_type`.
    (Holder::Cable, PropKey(crate::document::doc::cable::CABLE_TYPE_KEY)),
    // A cable's own shield.
    (Holder::Cable, PropKey("shield")),
    // A cable's design current is its field.
    (Holder::Cable, PropKey("load")),
    // A cable's tag (with its state) and its description are `Cable.tag` and
    // `Cable.description`, as a device's are.
    (Holder::Cable, TAG),
    (Holder::Cable, PropKey(crate::objects::devices::DESCRIPTION_KEY)),
    // A cable's planned ends are `Cable.ends`.
    (Holder::Cable, PropKey("gland.from")),
    (Holder::Cable, PropKey("gland.to")),
    (Holder::Cable, PropKey("end.from.shield_inside")),
    (Holder::Cable, PropKey("end.to.shield_inside")),
    (Holder::Cable, PropKey("end.from.shield_earthed")),
    (Holder::Cable, PropKey("end.to.shield_earthed")),
    (Holder::Cable, PropKey("end.from.location")),
    (Holder::Cable, PropKey("end.from.function")),
    (Holder::Cable, PropKey("end.to.location")),
    (Holder::Cable, PropKey("end.to.function")),
    // A cable's type as written is `Cable.type_text` (its notation's cores `Cable.type_cores`).
    (Holder::Cable, PropKey(crate::document::doc::cable::TYPE_KEY)),
    // A terminal strip's offer is `TerminalStrip.offer`.
    (Holder::Device, PropKey("terminal_blocks")),
];

/// Key prefixes that became struct fields on one holder: the project's location and function
/// lists (`designation.l.<id>.code`), revision rows (`rev.<n>.<field>`) and folders
pub const RESERVED_PREFIXES: &[(Holder, &str)] = &[
    (Holder::Project, "designation."),
    (Holder::Project, crate::document::project::REVISIONS_KEY),
    (Holder::Project, "folder."),
    // A connector's halves are fields of its type.
    (Holder::Device, "half."),
    // A device's user field values are its `user` map.
    (Holder::Device, "user."),
    // A PLC channel's own data (`plc.ch.<i>.<field>`).
    (Holder::Device, "plc.ch."),
    // A core's Not used is its purpose.
    (Holder::Cable, "unused."),
    // A cable's rating inputs are its fields.
    (Holder::Cable, "rating."),
    // A terminal strip's jumper bars, accessories, level labels and parts are `TerminalStrip` fields; the project's
    // strip defaults are `ProjectSettings.strips`.
    (Holder::Device, "jumper_bar."),
    (Holder::Device, "acc."),
    (Holder::Device, "block_label."),
    (Holder::Device, "end_stop."),
    (Holder::Device, "end_plate."),
    (Holder::Device, "end_plate_pe."),
    (Holder::Device, "partition."),
    (Holder::Device, "marker."),
    (Holder::Device, "strip_label."),
    (Holder::Device, "jumper."),
    (Holder::Device, "part_number.terminal_block"),
    (Holder::Device, "maker.terminal_block"),
    (Holder::Device, "description.terminal_block"),
    (Holder::Device, "article_number.terminal_block"),
    (Holder::Project, "strip_"),
];

/// Whether `key` became a struct field on `holder` ([`RESERVED`], [`RESERVED_ON`],
/// [`RESERVED_PREFIXES`], [`DEVICE_FIELDS`]).
pub fn is_reserved_on(holder: Holder, key: &str) -> bool {
    is_reserved(key)
        || (holder == Holder::Device && DEVICE_FIELDS.iter().any(|k| k.0 == key))
        || RESERVED_ON.iter().any(|(h, k)| *h == holder && k.0 == key)
        || RESERVED_PREFIXES.iter().any(|(h, p)| *h == holder && key.starts_with(p))
}

/// The fixed key `key`, if it is one.
pub fn spec(key: &str) -> Option<&'static KeySpec> {
    KEYS.iter().find(|s| s.key.0 == key)
}

/// The family `key` belongs to, if any.
pub fn family_of(key: &str) -> Option<&'static Family> {
    FAMILIES.iter().find(|f| f.parse(key).is_some())
}

/// Whether `key` became a struct field ([`RESERVED`]).
pub fn is_reserved(key: &str) -> bool {
    RESERVED.iter().any(|k| k.0 == key)
}

/// A connector's pin count (a field of its type).
pub const PINS: PropKey = PropKey("pins");
/// A connector's typed pin names.
pub(crate) const PIN_NAMES: PropKey = PropKey("pin_names");
/// A device's rating (its group's typed fields, or its note).
pub const RATING: PropKey = PropKey(crate::objects::devices::RATING_KEY);

/// Keys that became fields of [`crate::Device`] while other holders still keep
/// them in their bags (a cable's `tag`): a device's bag holding one is a read error,
/// and `SetProperty` refuses them on a device.
pub const DEVICE_FIELDS: &[PropKey] =
    &[TAG, DESCRIPTION, PART_NUMBER, MAKER, ARTICLE_NUMBER, SUPPLIER, TYPE_TEXT, LOCATION, FUNCTION, PINS, PIN_NAMES, RATING];

/// The area `key` belongs to.
///
/// # Semantics
/// A fixed key's or a family's own area; else the registry area its first word names (`print.…`
/// is [`Area::Print`]); else [`Area::Free`].
pub fn area_of(key: &str) -> Area {
    if let Some(s) = spec(key) {
        return s.area;
    }
    if let Some(f) = family_of(key) {
        return f.area;
    }
    let first = key.split('.').next().unwrap_or(key);
    match Area::REGISTRY.iter().find(|a| a.word() == first) {
        Some(a) if key.len() > first.len() => *a,
        Some(_) | None => Area::Free,
    }
}

/// Whether `key` belongs to `area` ([`area_of`]).
pub fn in_area(key: &str, area: Area) -> bool {
    area_of(key) == area
}

/// The text kind a text key names (`reference` of `text.reference.show`): a [`Area::Text`] key's
/// second segment.
pub fn text_kind(key: &str) -> Option<&str> {
    if area_of(key) != Area::Text {
        return None;
    }
    key.split('.').nth(1)
}

/// Typed readers on a property bag. A value that does not have the shape asked for reads as
/// `None`, like a missing one.
pub trait PropsExt {
    /// The text stored under `key`.
    fn text(&self, key: PropKey) -> Option<&str>;

    /// The yes/no value stored under `key` ([`words::flag`]).
    fn flag(&self, key: PropKey) -> Option<bool> {
        self.text(key).and_then(words::flag)
    }

    /// The whole number of at most `max` stored under `key` ([`words::uint`]).
    fn uint(&self, key: PropKey, max: u32) -> Option<u32> {
        self.text(key).and_then(|t| words::uint(t, max))
    }

    /// The word of `E` stored under `key` ([`Word::parse`]).
    fn word<E: Word>(&self, key: PropKey) -> Option<E> {
        self.text(key).and_then(E::parse)
    }
}

impl PropsExt for Properties {
    fn text(&self, key: PropKey) -> Option<&str> {
        self.get(key.0).map(String::as_str)
    }
}
