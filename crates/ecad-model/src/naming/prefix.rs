//! Tag prefixes as a project stores them: the prefix itself ([`TagPrefix`]) and the symbol it is
//! for ([`SymbolId`]), by identity: the library the symbol belongs to and its definition there. A
//! symbol's word or key is only its name; renaming it never moves its prefix.
//!
//! This module checks the form only. Whether an identity names a built-in starter or a project
//! symbol is the electrical crate's (it holds the catalogue), checked when a project is opened.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{DefinitionId, LibraryId};

/// Most letters in a tag prefix.
pub const MAX_PREFIX_LETTERS: usize = 10;

/// A tag prefix (IEC 81346): 1 to [`MAX_PREFIX_LETTERS`] ASCII letters, upper case, without `-`.
///
/// # Example
/// ```
/// use ecad_model::naming::prefix::TagPrefix;
/// assert_eq!(TagPrefix::typed(" -ka ").map(|p| p.to_string()), Some("KA".to_string()));
/// assert!(TagPrefix::typed("K1").is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TagPrefix(Box<str>);

impl TagPrefix {
    /// A prefix as a person types it: trimmed, an optional leading `-`, any case.
    pub fn typed(text: &str) -> Option<TagPrefix> {
        let t = text.trim();
        let t = t.strip_prefix('-').unwrap_or(t);
        TagPrefix::stored(&t.to_ascii_uppercase())
    }

    /// A prefix exactly as stored: 1 to [`MAX_PREFIX_LETTERS`] upper-case ASCII letters.
    pub fn stored(text: &str) -> Option<TagPrefix> {
        ((1..=MAX_PREFIX_LETTERS).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_uppercase())).then(|| TagPrefix(text.into()))
    }

    /// The letters.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TagPrefix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for TagPrefix {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

/// Strict: a file holds the stored form only.
impl<'de> Deserialize<'de> for TagPrefix {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        TagPrefix::stored(&text).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "tag prefix `{}` is not 1 to {MAX_PREFIX_LETTERS} upper-case letters",
                crate::naming::text::clip(&text, 24)
            ))
        })
    }
}

/// A symbol by identity: the library it belongs to and its definition there. A built-in starter
/// is its fixed ID in the starter library; a project symbol is its lineage (the first version's ID)
/// in the project-symbol library, so every version and every rename is the same symbol.
///
/// # Example
/// ```
/// use ecad_model::naming::prefix::SymbolId;
/// use ecad_model::{DefinitionId, LibraryId};
/// let a = SymbolId { library: LibraryId(1), definition: DefinitionId(2) };
/// assert_ne!(a, SymbolId { library: LibraryId(2), definition: DefinitionId(2) });
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SymbolId {
    /// The library the symbol belongs to.
    pub library: LibraryId,
    /// The symbol's definition inside that library.
    pub definition: DefinitionId,
}

/// Written `<library>/<definition>`, each as 32 lower-case hex digits: the form a property key
/// names a symbol by (`symbol.<id>.description`).
impl fmt::Display for SymbolId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}/{:032x}", self.library.0, self.definition.0)
    }
}

impl SymbolId {
    /// The symbol written as [`SymbolId`]'s `Display` form, exactly; `None` for anything else.
    ///
    /// # Example
    /// ```
    /// use ecad_model::naming::prefix::SymbolId;
    /// use ecad_model::{DefinitionId, LibraryId};
    /// let a = SymbolId { library: LibraryId(1), definition: DefinitionId(2) };
    /// assert_eq!(SymbolId::parse(&a.to_string()), Some(a));
    /// assert_eq!(SymbolId::parse("1/2"), None);
    /// ```
    pub fn parse(text: &str) -> Option<SymbolId> {
        // The written form is lower case only, so a key has one spelling.
        let hex = |t: &str| crate::hex_id(t).filter(|v| format!("{v:032x}") == t);
        let (library, definition) = text.split_once('/')?;
        Some(SymbolId { library: LibraryId(hex(library)?), definition: DefinitionId(hex(definition)?) })
    }
}

/// The project's own tag prefixes, one per symbol.
pub type TagPrefixes = BTreeMap<SymbolId, TagPrefix>;

/// What a type letter stands for, in the project's words: 1 to 60 characters on one line.
pub type LetterText = crate::naming::text::Text<60>;

/// The words of the project's type letters (`K`: `Contactors and relays`), by the letter: a tag prefix.
pub type LetterWords = BTreeMap<TagPrefix, LetterText>;

/// One stored tag prefix: a row of [`by_symbol`].
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PrefixRow {
    library: LibraryId,
    definition: DefinitionId,
    prefix: TagPrefix,
}

/// [`TagPrefixes`] as stored: a list of `{library, definition, prefix}` rows in identity order. A
/// file that names one symbol twice is a read error.
///
/// # Example
/// ```
/// use ecad_model::naming::prefix::{SymbolId, TagPrefix, TagPrefixes};
/// use ecad_model::{DefinitionId, LibraryId};
/// #[derive(serde::Serialize, serde::Deserialize)]
/// struct S(#[serde(with = "ecad_model::naming::prefix::by_symbol")] TagPrefixes);
/// let mut m = TagPrefixes::new();
/// m.insert(SymbolId { library: LibraryId(1), definition: DefinitionId(2) }, TagPrefix::typed("KA").unwrap());
/// let text = serde_json::to_string(&S(m.clone())).unwrap();
/// assert_eq!(serde_json::from_str::<S>(&text).unwrap().0, m);
/// ```
pub mod by_symbol {
    use serde::de::Error as _;
    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serializer};

    use super::{PrefixRow, SymbolId, TagPrefixes};

    /// Write the rows.
    ///
    /// # Errors
    /// The serializer's.
    pub fn serialize<S: Serializer>(map: &TagPrefixes, s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(map.len()))?;
        for (id, prefix) in map {
            seq.serialize_element(&PrefixRow { library: id.library, definition: id.definition, prefix: prefix.clone() })?;
        }
        seq.end()
    }

    /// Read the rows; one symbol twice is an error.
    ///
    /// # Errors
    /// A malformed row, or a symbol named twice.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<TagPrefixes, D::Error> {
        let rows = Vec::<PrefixRow>::deserialize(d)?;
        let mut map = TagPrefixes::new();
        for r in rows {
            let id = SymbolId { library: r.library, definition: r.definition };
            if map.insert(id, r.prefix).is_some() {
                return Err(D::Error::custom(format!("tag prefixes name symbol {:032x} of library {:032x} twice", id.definition.0, id.library.0)));
            }
        }
        Ok(map)
    }
}

mod schema {
    use std::borrow::Cow;

    use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

    impl JsonSchema for super::TagPrefix {
        fn schema_name() -> Cow<'static, str> {
            "TagPrefix".into()
        }
        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({"type": "string", "pattern": "^[A-Z]{1,10}$"})
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_read_only_their_stored_form() {
        for (text, ok) in [("KA", true), ("ka", false), ("-K", false), ("K1", false), ("", false), ("ABCDEFGHIJK", false)] {
            assert_eq!(serde_json::from_value::<TagPrefix>(serde_json::json!(text)).is_ok(), ok, "{text}");
        }
    }

    #[test]
    fn a_symbol_named_twice_is_refused() {
        #[derive(Deserialize)]
        struct S(
            #[serde(with = "by_symbol")]
            #[allow(dead_code)]
            TagPrefixes,
        );
        let row = serde_json::json!({"library": format!("{:032x}", 1), "definition": format!("{:032x}", 2), "prefix": "KA"});
        assert!(serde_json::from_value::<S>(serde_json::json!([row.clone()])).is_ok());
        assert!(serde_json::from_value::<S>(serde_json::json!([row.clone(), row])).is_err());
        assert!(serde_json::from_value::<S>(serde_json::json!([{"library": "x", "definition": "y", "prefix": "KA"}])).is_err());
        assert!(serde_json::from_value::<S>(serde_json::json!({"starter:coil": "KA"})).is_err());
    }
}
