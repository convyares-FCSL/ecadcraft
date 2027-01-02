//! Style records.
//!
//! A **style record** is
//! what a standard or a project stores about one style of a catalogue: its name and the fields it
//! sets. A **style reference** ([`StyleRef`]) names a style by a stable ID: a built-in word
//! (`tag`, `box`, `panel`) or an own style's `#<32 hex>`.
//!
//! This module holds only stored data and its shape rules. What a catalogue's fields mean, its
//! built-in styles and how a field resolves live in `ecad-engine` (`styles`). Excluded: the
//! standard whose layer a record may be in ([`crate::objects::library`]).

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::objects::library::LibraryOrigin;

pub mod cable;
pub mod connector;
pub mod frame;
pub mod gland;
pub mod heat;
pub(crate) mod location;
pub mod page;
pub mod rating;
pub mod terminal;
pub mod text;
pub mod wire;
pub mod wire_sizes;

pub use crate::objects::kept_part::KeptPart;
pub use crate::objects::slot_terminals::PlcPart;
pub use cable::CableType;
pub use connector::{ConnectorLayout, SavedConnector};
pub use frame::FrameStyle;
pub use gland::GlandType;
pub use heat::HeatTransferEntry;
pub use location::LocationStyle;
pub use page::PageType;
pub use rating::RatingTable;
pub use terminal::TerminalType;
pub use text::{StyleColour, TextStyle};
pub use wire::WireType;

/// The most styles a layer may hold per catalogue. Guard, not a default: it keeps a hostile
/// file from making the catalogue tables and the users index unbounded. Records past it are kept
/// in the document, ignored by readers and reported by Checks.
pub const MAX_STYLES_PER_CATALOGUE: usize = 1_000;
/// The most fields one call may set on a style. Guard: it keeps a call bounded.
pub const MAX_FIELDS_PER_STYLE: usize = 64;
/// The longest style or standard name, in characters. Guard: names are labels in tables.
pub const MAX_NAME_CHARS: usize = 64;
/// The longest catalogue word or built-in style word, in characters.
pub(crate) const MAX_WORD_CHARS: usize = 32;

/// Where a style record lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleLayer {
    /// The project's standard (only when it has one).
    Standard,
    /// The project itself.
    Project,
}

impl StyleLayer {
    /// Its word: `standard` or `project`.
    pub fn word(self) -> &'static str {
        match self {
            StyleLayer::Standard => "standard",
            StyleLayer::Project => "project",
        }
    }
}

impl crate::Word for StyleLayer {
    const ALL: &'static [StyleLayer] = &[StyleLayer::Standard, StyleLayer::Project];
    const WORDS: &'static [&'static str] = &["standard", "project"];

    fn word(self) -> &'static str {
        StyleLayer::word(self)
    }

    fn parse(text: &str) -> Option<StyleLayer> {
        StyleLayer::ALL.iter().copied().find(|l| l.word() == text)
    }
}

crate::word_enum! {
    /// A style catalogue: which kind of style a record or a
    /// reference is. One variant per catalogue; a later catalogue adds one.
    ///
    /// The variants are in their words' order, so a map keyed by catalogue ([`StyleCatalogues`])
    /// is written in the same order as when it was keyed by the word: same file bytes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum StyleCatalogue {
        Cable,
        Connector,
        Frame,
        Gland,
        #[strum(serialize = "heattransfer")]
        HeatTransfer,
        Location,
        Page,
        Part,
        #[strum(serialize = "parttype")]
        PartType,
        #[strum(serialize = "plcpart")]
        PlcPart,
        #[strum(serialize = "ratingtable")]
        RatingTable,
        TerminalType,
        Text,
        Wire,
    }
}

impl fmt::Display for StyleCatalogue {
    /// Its stored word.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(crate::naming::words::Word::word(*self))
    }
}

/// Whether `w` is a well-formed catalogue word or built-in style word: 1–32 characters of
/// `a-z 0-9 _`.
pub fn is_word(w: &str) -> bool {
    !w.is_empty() && w.len() <= MAX_WORD_CHARS && w.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

/// Whether a property `key` is a style choice: `text.<kind>.style`,
/// `location.style`, `print.frame.style`, `wire.type` or `page.type`. Objects
/// holding one are the style's explicit users, kept in the document's index
/// ([`crate::Document::style_users`]).
pub fn is_choice_key(key: &str) -> bool {
    matches!(key, "location.style" | "print.frame.style" | "wire.type" | "page.type")
        || key.strip_prefix("text.").and_then(|r| r.strip_suffix(".style")).is_some_and(is_word)
}

/// Whether `name` is a usable style or standard name: 1–64 characters, no control characters,
/// not only spaces.
pub fn is_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= MAX_NAME_CHARS && !name.chars().any(char::is_control)
}

/// A stable reference to a style of one catalogue. A name is only a label.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StyleRef {
    /// A built-in style's word, unique in its catalogue; never renamed or reused.
    Builtin(String),
    /// An own style, added by a standard or a project: a 128-bit ID from the project's
    /// [`crate::IdAllocator`], the same in a standard and every project that copies it.
    Own(u128),
}

impl StyleRef {
    /// A built-in word reference, if `w` is a well-formed word.
    pub fn builtin(w: &str) -> Option<StyleRef> {
        is_word(w).then(|| StyleRef::Builtin(w.to_string()))
    }

    /// Parse the written form: a built-in word, or `#` and 32 hex digits. Surrounding spaces are
    /// ignored; anything else is `None`.
    pub fn parse(text: &str) -> Option<StyleRef> {
        let t = text.trim();
        match t.strip_prefix('#') {
            Some(hex) => crate::naming::id::hex_id(hex).map(StyleRef::Own),
            None => StyleRef::builtin(t),
        }
    }

    /// The written form (`tag`, `#00ab…`).
    pub fn text(&self) -> String {
        match self {
            StyleRef::Builtin(w) => w.clone(),
            StyleRef::Own(id) => format!("#{id:032x}"),
        }
    }

    /// Whether it names a built-in style.
    pub fn is_builtin(&self) -> bool {
        matches!(self, StyleRef::Builtin(_))
    }
}

impl From<u128> for StyleRef {
    fn from(v: u128) -> Self {
        StyleRef::Own(v)
    }
}

impl fmt::Debug for StyleRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

impl fmt::Display for StyleRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

impl Serialize for StyleRef {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for StyleRef {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        StyleRef::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("{text:?} is not a style reference (a word, or # and 32 hex digits)")))
    }
}

/// What a standard or a project stores about one style: its name
/// and its typed body. For a built-in style the name is empty and the body holds only the fields
/// it overrides.
///
/// The body's catalogue is the catalogue the record is filed under; a record filed under another
/// catalogue is refused on apply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleRecord {
    /// Its name: an own style's label; none for an override of a built-in style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<StyleName>,
    /// Whose it is; left out of the file for a type on the lists.
    #[serde(default, skip_serializing_if = "RecordKind::is_listed")]
    pub kind: RecordKind,
    /// The library it came from; left out for one made in the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<LibraryOrigin>,
    pub body: StyleBody,
}

crate::word_enum! {
    /// Whose a style record is.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum RecordKind {
        /// A style on its catalogue's list, for any object to use.
        #[default]
        Listed,
        /// The values typed for the one cable, wire or cable end that uses it (**Custom**): it has no name, is on no
        /// list and goes when its user does.
        Custom,
    }
}

impl RecordKind {
    /// Whether it is on its catalogue's list.
    pub fn is_listed(&self) -> bool {
        *self == RecordKind::Listed
    }
}

/// A style or standard name: 1–64 characters, one line, no hidden character.
pub type StyleName = crate::naming::text::Text<MAX_NAME_CHARS>;

impl StyleRecord {
    /// A record with `name` (none when empty or not a valid name) and `body`.
    pub fn new(name: impl AsRef<str>, body: StyleBody) -> StyleRecord {
        StyleRecord { name: StyleName::new(name.as_ref()).ok(), kind: RecordKind::Listed, origin: None, body }
    }

    /// An unnamed record of `catalogue` that sets nothing.
    pub fn empty(catalogue: StyleCatalogue) -> StyleRecord {
        StyleRecord { name: None, kind: RecordKind::Listed, origin: None, body: StyleBody::empty(catalogue) }
    }

    /// A **Custom** record holding `body`.
    pub fn custom(body: StyleBody) -> StyleRecord {
        StyleRecord { name: None, kind: RecordKind::Custom, origin: None, body }
    }

    /// Its name's text, empty when it has none.
    pub fn name_str(&self) -> &str {
        self.name.as_ref().map_or("", |n| n.as_str())
    }

    /// Which catalogue its body belongs to.
    pub fn catalogue(&self) -> StyleCatalogue {
        self.body.catalogue()
    }

    /// Its title block, if it is a frame style holding one.
    pub fn title_block(&self) -> Option<&crate::objects::title_block::TitleBlockLayout> {
        match &self.body {
            StyleBody::Frame(f) => f.title_block.as_ref(),
            StyleBody::Cable(_)
            | StyleBody::Connector(_)
            | StyleBody::Location(_)
            | StyleBody::Page(_)
            | StyleBody::Gland(_)
            | StyleBody::HeatTransfer(_)
            | StyleBody::Part(_)
            | StyleBody::PartType(_)
            | StyleBody::PlcPart(_)
            | StyleBody::RatingTable(_)
            | StyleBody::TerminalType(_)
            | StyleBody::Text(_)
            | StyleBody::Wire(_) => None,
        }
    }
}

/// A style record's typed body: one variant per catalogue, so a record can only
/// hold its own catalogue's fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum StyleBody {
    Cable(CableType),
    /// A connector saved to make others from.
    Connector(Box<SavedConnector>),
    Frame(FrameStyle),
    Gland(GlandType),
    #[serde(rename = "heattransfer")]
    HeatTransfer(HeatTransferEntry),
    Location(LocationStyle),
    Page(PageType),
    /// A part taken from a library, by its Manufacturer Part No.
    Part(Box<KeptPart>),
    #[serde(rename = "parttype")]
    PartType(ListedPartType),
    /// A PLC part, by its Manufacturer Part No, with its terminals.
    #[serde(rename = "plcpart")]
    PlcPart(PlcPart),
    #[serde(rename = "ratingtable")]
    RatingTable(RatingTable),
    /// A terminal type the project uses.
    TerminalType(TerminalType),
    Text(TextStyle),
    Wire(WireType),
}

impl StyleBody {
    /// A body of `catalogue` that sets nothing.
    pub fn empty(catalogue: StyleCatalogue) -> StyleBody {
        match catalogue {
            StyleCatalogue::Cable => StyleBody::Cable(CableType::default()),
            StyleCatalogue::Connector => StyleBody::Connector(Box::default()),
            StyleCatalogue::Frame => StyleBody::Frame(FrameStyle::default()),
            StyleCatalogue::Gland => StyleBody::Gland(GlandType::default()),
            StyleCatalogue::Location => StyleBody::Location(LocationStyle::default()),
            StyleCatalogue::Page => StyleBody::Page(PageType::default()),
            StyleCatalogue::Part => StyleBody::Part(Box::default()),
            StyleCatalogue::PartType => StyleBody::PartType(ListedPartType::default()),
            StyleCatalogue::PlcPart => StyleBody::PlcPart(PlcPart::default()),
            StyleCatalogue::RatingTable => StyleBody::RatingTable(RatingTable::default()),
            StyleCatalogue::HeatTransfer => StyleBody::HeatTransfer(HeatTransferEntry::default()),
            StyleCatalogue::TerminalType => StyleBody::TerminalType(TerminalType::default()),
            StyleCatalogue::Text => StyleBody::Text(TextStyle::default()),
            StyleCatalogue::Wire => StyleBody::Wire(WireType::default()),
        }
    }

    /// Which catalogue it belongs to.
    pub fn catalogue(&self) -> StyleCatalogue {
        match self {
            StyleBody::Cable(_) => StyleCatalogue::Cable,
            StyleBody::Connector(_) => StyleCatalogue::Connector,
            StyleBody::Frame(_) => StyleCatalogue::Frame,
            StyleBody::Gland(_) => StyleCatalogue::Gland,
            StyleBody::Location(_) => StyleCatalogue::Location,
            StyleBody::Page(_) => StyleCatalogue::Page,
            StyleBody::Part(_) => StyleCatalogue::Part,
            StyleBody::PartType(_) => StyleCatalogue::PartType,
            StyleBody::PlcPart(_) => StyleCatalogue::PlcPart,
            StyleBody::RatingTable(_) => StyleCatalogue::RatingTable,
            StyleBody::HeatTransfer(_) => StyleCatalogue::HeatTransfer,
            StyleBody::TerminalType(_) => StyleCatalogue::TerminalType,
            StyleBody::Text(_) => StyleCatalogue::Text,
            StyleBody::Wire(_) => StyleCatalogue::Wire,
        }
    }

    /// The fields it sets, as `(key, stored text)`: for messages and the inspector.
    pub fn entries(&self) -> Vec<(String, String)> {
        match self {
            StyleBody::Cable(c) => c.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::Connector(c) => c.entries(),
            StyleBody::Gland(g) => g.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::Page(p) => p.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::Part(p) => p.entries(),
            StyleBody::PartType(ListedPartType {}) => Vec::new(),
            StyleBody::PlcPart(p) => p.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::RatingTable(r) => r.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::HeatTransfer(h) => h.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::TerminalType(t) => t.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::Location(l) => l.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::Text(t) => t.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::Frame(f) => f.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
            StyleBody::Wire(w) => w.entries().into_iter().map(|(k, v)| (k.to_string(), v)).collect(),
        }
    }

    /// Whether it sets nothing.
    pub fn is_empty(&self) -> bool {
        match self {
            StyleBody::Cable(c) => *c == CableType::default(),
            StyleBody::Connector(c) => **c == SavedConnector::default(),
            StyleBody::Gland(g) => *g == GlandType::default(),
            StyleBody::Page(p) => *p == PageType::default(),
            StyleBody::Part(p) => **p == KeptPart::default(),
            StyleBody::PartType(ListedPartType {}) => true,
            StyleBody::PlcPart(p) => *p == PlcPart::default(),
            StyleBody::RatingTable(r) => *r == RatingTable::default(),
            StyleBody::HeatTransfer(h) => *h == HeatTransferEntry::default(),
            StyleBody::TerminalType(t) => *t == TerminalType::default(),
            StyleBody::Location(l) => *l == LocationStyle::default(),
            StyleBody::Text(t) => *t == TextStyle::default(),
            StyleBody::Frame(f) => *f == FrameStyle::default(),
            StyleBody::Wire(w) => *w == WireType::default(),
        }
    }

    /// The stored text of field `key`, if the body sets it.
    pub fn entry(&self, key: &str) -> Option<String> {
        self.entries().into_iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Its cable type, if it is one.
    pub fn cable(&self) -> Option<&CableType> {
        match self {
            StyleBody::Cable(c) => Some(c),
            StyleBody::Connector(_)
            | StyleBody::Frame(_)
            | StyleBody::Location(_)
            | StyleBody::Page(_)
            | StyleBody::Gland(_)
            | StyleBody::HeatTransfer(_)
            | StyleBody::Part(_)
            | StyleBody::PartType(_)
            | StyleBody::PlcPart(_)
            | StyleBody::RatingTable(_)
            | StyleBody::TerminalType(_)
            | StyleBody::Text(_)
            | StyleBody::Wire(_) => None,
        }
    }

    /// Its frame style, if it is one.
    pub fn frame(&self) -> Option<&FrameStyle> {
        match self {
            StyleBody::Frame(f) => Some(f),
            StyleBody::Cable(_)
            | StyleBody::Connector(_)
            | StyleBody::Location(_)
            | StyleBody::Page(_)
            | StyleBody::Gland(_)
            | StyleBody::HeatTransfer(_)
            | StyleBody::Part(_)
            | StyleBody::PartType(_)
            | StyleBody::PlcPart(_)
            | StyleBody::RatingTable(_)
            | StyleBody::TerminalType(_)
            | StyleBody::Text(_)
            | StyleBody::Wire(_) => None,
        }
    }

    /// Its page type, if it is one.
    pub fn page(&self) -> Option<&PageType> {
        match self {
            StyleBody::Page(p) => Some(p),
            StyleBody::Cable(_)
            | StyleBody::Connector(_)
            | StyleBody::Frame(_)
            | StyleBody::Location(_)
            | StyleBody::Gland(_)
            | StyleBody::HeatTransfer(_)
            | StyleBody::Part(_)
            | StyleBody::PartType(_)
            | StyleBody::PlcPart(_)
            | StyleBody::RatingTable(_)
            | StyleBody::TerminalType(_)
            | StyleBody::Text(_)
            | StyleBody::Wire(_) => None,
        }
    }

    /// Its text style, if it is one.
    pub fn text(&self) -> Option<&TextStyle> {
        match self {
            StyleBody::Text(t) => Some(t),
            StyleBody::Cable(_)
            | StyleBody::Connector(_)
            | StyleBody::Frame(_)
            | StyleBody::Location(_)
            | StyleBody::Page(_)
            | StyleBody::Gland(_)
            | StyleBody::HeatTransfer(_)
            | StyleBody::Part(_)
            | StyleBody::PartType(_)
            | StyleBody::PlcPart(_)
            | StyleBody::RatingTable(_)
            | StyleBody::TerminalType(_)
            | StyleBody::Wire(_) => None,
        }
    }

    /// Its PLC part, if it is one.
    pub fn plc_part(&self) -> Option<&PlcPart> {
        if let StyleBody::PlcPart(p) = self { Some(p) } else { None }
    }

    /// What the project keeps of a library's part, if it is one.
    pub fn part(&self) -> Option<&KeptPart> {
        if let StyleBody::Part(p) = self { Some(p) } else { None }
    }

    /// Its terminal type, if it is one.
    pub fn terminal_type(&self) -> Option<&TerminalType> {
        if let StyleBody::TerminalType(t) = self { Some(t) } else { None }
    }

    /// Its saved connector, if it is one.
    pub fn connector(&self) -> Option<&SavedConnector> {
        if let StyleBody::Connector(c) = self { Some(c) } else { None }
    }

    /// Its wire type, if it is one.
    pub fn wire(&self) -> Option<&WireType> {
        match self {
            StyleBody::Wire(w) => Some(w),
            StyleBody::Cable(_)
            | StyleBody::Connector(_)
            | StyleBody::Frame(_)
            | StyleBody::Location(_)
            | StyleBody::Page(_)
            | StyleBody::Gland(_)
            | StyleBody::HeatTransfer(_)
            | StyleBody::Part(_)
            | StyleBody::PartType(_)
            | StyleBody::PlcPart(_)
            | StyleBody::RatingTable(_)
            | StyleBody::TerminalType(_)
            | StyleBody::Text(_) => None,
        }
    }
}

/// A part type on the project's list (**Save as type** on an accessory): its name says all of it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListedPartType {}

/// A layer's style records: catalogue → style → record.
pub type StyleCatalogues = BTreeMap<StyleCatalogue, BTreeMap<StyleRef, StyleRecord>>;

/// The record `layer` holds for `(catalogue, id)` in `doc`, if any.
pub fn record<'a>(doc: &'a crate::Document, layer: StyleLayer, catalogue: StyleCatalogue, id: &StyleRef) -> Option<&'a StyleRecord> {
    layer_of(doc, layer)?.get(&catalogue)?.get(id)
}

/// The record `layer` holds for `(catalogue, id)`, within [`MAX_STYLES_PER_CATALOGUE`]: past the
/// bound a record counts as absent (by ID order). The rank costs at most the bound.
pub(crate) fn bounded_record<'a>(doc: &'a crate::Document, layer: StyleLayer, catalogue: StyleCatalogue, id: &StyleRef) -> Option<&'a StyleRecord> {
    let map = layer_of(doc, layer)?.get(&catalogue)?;
    let r = map.get(id)?;
    if map.len() > MAX_STYLES_PER_CATALOGUE && map.range(..id).take(MAX_STYLES_PER_CATALOGUE).count() >= MAX_STYLES_PER_CATALOGUE {
        return None;
    }
    Some(r)
}

/// The style records of `layer` in `doc` (`None` for the standard layer of a project whose standard is no company's).
pub fn layer_of(doc: &crate::Document, layer: StyleLayer) -> Option<&StyleCatalogues> {
    match layer {
        StyleLayer::Project => Some(&doc.styles),
        StyleLayer::Standard => doc.company().map(|s| &s.styles),
    }
}

/// Write `after` as the record of `(catalogue, id)` in `cats`, removing it (and an emptied
/// catalogue) for `None`. Returns the record it replaced.
pub(crate) fn put(cats: &mut StyleCatalogues, catalogue: StyleCatalogue, id: &StyleRef, after: Option<&StyleRecord>) -> Option<StyleRecord> {
    match after {
        Some(r) => cats.entry(catalogue).or_default().insert(id.clone(), r.clone()),
        None => {
            let inner = cats.get_mut(&catalogue)?;
            let old = inner.remove(id);
            if inner.is_empty() {
                cats.remove(&catalogue);
            }
            old
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_references_parse_and_print() {
        assert_eq!(StyleRef::parse("tag"), Some(StyleRef::Builtin("tag".into())));
        assert_eq!(StyleRef::parse(" panel "), Some(StyleRef::Builtin("panel".into())));
        let own = StyleRef::Own(0xab);
        assert_eq!(StyleRef::parse(&own.text()), Some(own.clone()));
        assert_eq!(own.text().len(), 33);
        for bad in ["", "Tag", "a-b", "#12", "#zz000000000000000000000000000000", &"x".repeat(33)] {
            assert_eq!(StyleRef::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn names_are_bounded() {
        assert!(is_name("Tag large"));
        assert!(!is_name(""));
        assert!(!is_name("  "));
        assert!(!is_name("a\u{7}b"));
        assert!(!is_name(&"n".repeat(65)));
    }
}
