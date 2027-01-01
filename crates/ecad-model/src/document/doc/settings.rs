//! Project settings and the content hash.

use serde::{Deserialize, Serialize};

use crate::naming::id::{DefinitionId, LibraryId};

/// SHA-256 of a definition's canonical form, as 64 lower-case hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContentHash(pub [u8; 32]);

impl ContentHash {
    /// The 64-hex-digit form.
    pub fn hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Parse the 64-hex-digit form.
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.as_bytes();
        if t.len() != 64 {
            return None;
        }
        let mut out = [0u8; 32];
        for (i, slot) in out.iter_mut().enumerate() {
            let pair = std::str::from_utf8(t.get(2 * i..2 * i + 2)?).ok()?;
            *slot = u8::from_str_radix(pair, 16).ok()?;
        }
        Some(Self(out))
    }
}

impl Serialize for ContentHash {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Self::parse(&text).ok_or_else(|| serde::de::Error::custom("content hash must be 64 hex digits"))
    }
}

/// Where an embedded definition came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    /// The library's stable identity.
    pub library: LibraryId,
    /// The definition's ID inside that library.
    pub definition: DefinitionId,
    /// The library transaction that last changed the definition (its version).
    pub library_seq: u64,
    /// Hash of the definition content as embedded.
    pub content_hash: ContentHash,
}

impl Origin {
    /// The symbol this definition is a copy of: its library and its definition there.
    pub fn symbol(&self) -> crate::naming::prefix::SymbolId {
        crate::naming::prefix::SymbolId { library: self.library, definition: self.definition }
    }
}

/// Units of lengths and coordinates in the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LengthUnit {
    #[default]
    Millimetre,
    Inch,
}

impl LengthUnit {
    /// Its sign, as written after a length.
    pub fn sign(self) -> &'static str {
        match self {
            LengthUnit::Millimetre => "mm",
            LengthUnit::Inch => "in",
        }
    }

    /// A length `v` on a page, in drawing units, in words: `12.5 mm`, `0.375 in`.
    pub fn said(self, v: f64) -> String {
        let places = match self {
            LengthUnit::Millimetre => 1,
            LengthUnit::Inch => 3,
        };
        let text = format!("{v:.places$}");
        format!("{} {}", text.trim_end_matches('0').trim_end_matches('.'), self.sign())
    }
}

/// Project-wide settings. Set at creation; changed only by a recorded op.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectSettings {
    pub length_unit: LengthUnit,
    /// How many digits automatic tag numbers are padded to, when the project chose
    /// (`None` follows the built-in, [`ProjectSettings::tag_padding`]). Values
    /// above [`crate::naming::tag::MAX_PADDING`] count as that maximum.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_padding: Option<u8>,
    /// The project's own tag prefix per symbol, by the symbol's identity (a starter's fixed ID, a
    /// project symbol's lineage), overriding a starter's built-in IEC 81346 default or a project
    /// symbol's own. Empty by default.
    #[serde(with = "crate::naming::prefix::by_symbol")]
    pub tag_prefixes: crate::naming::prefix::TagPrefixes,
    /// The prefix of new cable tags, when the project chose one (not a `tag_prefixes`
    /// entry). `None` follows the built-in `W`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cable_prefix: Option<crate::naming::prefix::TagPrefix>,
    /// The prefix of new busbar tags, when the project chose one. `None` follows the built-in `WB`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub busbar_prefix: Option<crate::naming::prefix::TagPrefix>,
    /// What each type letter stands for, in the project's words; left out of the file while empty.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub letter_words: crate::naming::prefix::LetterWords,
    /// How wires are numbered and what each potential defaults to. Left out of
    /// the file while it holds [`WiringSettings::default`](crate::connectivity::wiring::WiringSettings::default).
    pub wiring: crate::connectivity::wiring::WiringSettings,
    /// The project's sheet: size and grid of every page's frame unless a page sets its own,
    /// when the project chose one (`None` follows the
    /// built-in, [`ProjectSettings::sheet`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<crate::document::sheet::SheetSpec>,
    /// What a new page's number adds to the number before it, when the project
    /// chose ([`ProjectSettings::page_number_step`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_number_step: Option<u32>,
    /// How cross-references name a place, when the project chose
    /// ([`ProjectSettings::reference_style`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_style: Option<ReferenceStyle>,
    /// Where a device's contact mirror table goes unless the device says otherwise:
    /// `auto` by default, and then left out of every file.
    #[serde(skip_serializing_if = "ContactMirror::is_below")]
    pub contact_mirror: ContactMirror,
    /// The project's diversity groups; left out of the file while empty.
    #[serde(skip_serializing_if = "crate::objects::power::PowerSettings::is_empty")]
    pub power: crate::objects::power::PowerSettings,
    /// What every terminal strip's blank part fields, bar length and marker card take; left out of the file while empty.
    #[serde(skip_serializing_if = "crate::objects::devices::StripDefaults::is_empty")]
    pub strips: crate::objects::devices::StripDefaults,
    /// The project's required-field rules and display names, over the standard's; left out of the file while empty.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub fields: crate::objects::fields::FieldRules,
    /// The checks the project switches on or off, over the standard's; left out of the file while empty.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub checks: crate::objects::checks::CheckSwitches,
    /// The project's logo: on the cover, and in each logo box of a title block that has none of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<crate::ImageId>,
}

crate::word_enum! {
    /// Where the contact mirror table under a coil goes by default. A device's own
    /// `mirror` property overrides it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum ContactMirror {
        /// Under the coil, at the project's distance (`print.contact_table_gap`).
        #[default]
        Below,
        /// Right of the coil.
        Right,
        /// No tables (texts under contacts remain).
        Off,
    }
}

impl ContactMirror {
    /// Whether it is the default (`below`), which files leave out.
    pub fn is_below(&self) -> bool {
        *self == ContactMirror::Below
    }
}

/// How a cross-reference names a page and a place on it (`2/B5`). The zone's letter comes first whichever
/// axis is lettered
/// ([`crate::connectivity::derive::place_text`]). Other styles (US) come later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ReferenceStyle {
    /// `105-B-3`: page number, then the zone, letter first.
    PageColumnRow,
    /// `/105.3`: page number and column.
    PageColumn,
    /// `105/B3`: page number, then the zone, letter first (the default of a
    /// new project).
    #[default]
    PageZone,
}

impl ReferenceStyle {
    /// The words of the styles, as `projectprops` and the defaults data write them.
    pub const WORDS: &'static [&'static str] = &["page-zone", "page-column-row", "page-column"];

    /// Its word.
    pub fn word(self) -> &'static str {
        match self {
            ReferenceStyle::PageZone => "page-zone",
            ReferenceStyle::PageColumnRow => "page-column-row",
            ReferenceStyle::PageColumn => "page-column",
        }
    }

    /// The style a word names, if any.
    pub fn parse(word: &str) -> Option<ReferenceStyle> {
        [ReferenceStyle::PageZone, ReferenceStyle::PageColumnRow, ReferenceStyle::PageColumn].into_iter().find(|s| s.word() == word.trim())
    }
}

impl ProjectSettings {
    /// The potentials whose wire (its type, colour, size and look) is all that `after` has otherwise; `None` when anything
    /// else differs too.
    pub fn rewired(&self, after: &ProjectSettings) -> Option<std::collections::BTreeSet<crate::PotentialId>> {
        let (was, now) = (&self.wiring.potentials, &after.wiring.potentials);
        if was.len() != now.len() || was.iter().zip(now).any(|(b, a)| b.id != a.id) {
            return None;
        }
        let mut rest = after.clone();
        let mut out = std::collections::BTreeSet::new();
        for (b, a) in was.iter().zip(&mut rest.wiring.potentials) {
            if (&b.wire_type, &b.colours, &b.smallest_size, &b.look) != (&a.wire_type, &a.colours, &a.smallest_size, &a.look) {
                out.insert(a.id);
                (a.wire_type, a.colours, a.smallest_size, a.look) = (b.wire_type.clone(), b.colours.clone(), b.smallest_size, b.look.clone());
            }
        }
        (rest == *self).then_some(out)
    }

    /// The project's own prefix for `symbol`.
    pub fn prefix_of(&self, symbol: crate::naming::prefix::SymbolId) -> Option<&crate::naming::prefix::TagPrefix> {
        self.tag_prefixes.get(&symbol)
    }
}

/// What the project chose, and where it chose nothing what its libraries say ([`crate::naming::builtins`]).
impl crate::Document {
    /// The tag padding.
    pub fn tag_padding(&self) -> u8 {
        self.settings.tag_padding.unwrap_or_else(|| self.said().settings.tag_padding)
    }

    /// The project sheet. A chosen one counts when it is within the limits.
    pub fn sheet(&self) -> crate::document::sheet::SheetSpec {
        self.settings.sheet.filter(|s| s.check().is_ok()).unwrap_or_else(|| self.said().settings.sheet)
    }

    /// The page number step, within its limits.
    pub fn page_number_step(&self) -> u32 {
        let step = self.settings.page_number_step.unwrap_or_else(|| self.said().settings.page_number_step);
        step.clamp(1, crate::naming::builtins::MAX_PAGE_NUMBER_STEP)
    }

    /// The reference style.
    pub fn reference_style(&self) -> ReferenceStyle {
        self.settings.reference_style.unwrap_or_else(|| self.said().settings.reference_style)
    }

    /// In which words the colours of conductors are written.
    pub fn colour_style(&self) -> crate::geometry::colour::ColourWords {
        self.settings.wiring.colour_style.unwrap_or_else(|| self.said().settings.colour_style)
    }

    /// How the colours of conductors are written.
    pub fn colour_writer(&self) -> crate::geometry::colour::ColourWriter {
        crate::geometry::colour::ColourWriter { words: self.colour_style(), table: self.colours().clone() }
    }

    /// The digits of a wire number, 1 to [`crate::connectivity::wiring::MAX_DIGITS`].
    pub fn wire_digits(&self) -> usize {
        let digits = self.settings.wiring.digits.unwrap_or_else(|| self.said().settings.wire_digits);
        usize::from(digits.clamp(1, crate::connectivity::wiring::MAX_DIGITS))
    }

    /// The margins of a frame that says none.
    pub fn margins(&self) -> crate::document::sheet::Margins {
        self.said().settings.margins
    }

    /// The height of the built-in title block under the drawing area, in millimetres.
    pub fn title_block_height(&self) -> f64 {
        self.said().settings.title_block_height
    }
}
