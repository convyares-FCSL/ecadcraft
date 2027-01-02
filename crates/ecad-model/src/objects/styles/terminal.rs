//! Terminal types: the `terminal_type` catalogue's typed record. It is what a library says of a type, and a project has one of each type that
//! its strips use. The type's name is the record's.
//!
//! A terminal block names its type by [`TerminalTypeRef`]. Which types a project keeps, and what a type means on a strip, is
//! `ecad-electrical`'s `terminal_strips`.

use std::any::Any;
use std::fmt;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::geometry::units::{Amps, Volts};
use crate::naming::id::{LibraryId, id_of};
use crate::naming::prefix::SymbolId;
use crate::naming::text::Text;
use crate::objects::styles::StyleRef;
use crate::objects::wire_range::WireRange;

/// The longest word of a terminal type: what it is called in a sentence, its code and the name of a level.
pub const MAX_WORD: usize = 64;

/// The key of a strip's terminal types in the document's index of style users; never a property.
pub const TERMINAL_TYPE_KEY: &str = "terminal_type";

/// What a library says of a terminal type. What a library leaves out is blank here too.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalType {
    /// What it is called in a sentence and over a plan: `two-level`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_name: Option<Text<MAX_WORD>>,
    /// What a count of terminals names it by (`PE` in `12+2PE`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<Text<MAX_WORD>>,
    /// The symbol of the whole terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<SymbolId>,
    /// The name of each level of one deck, level 1 first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<Text<MAX_WORD>>,
    /// How many decks repeat those levels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decks: Option<u8>,
    /// The levels joined inside, by number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bridged: Vec<Vec<u8>>,
    /// Whether it opens the circuit between its two clamps.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub breaks: bool,
    /// The level that is PE.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pe_level: Option<u8>,
    /// Where it stands in a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u16>,
    /// What its data sheet says it carries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_current: Option<Amps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_voltage: Option<Volts>,
    /// The sizes of wire that a clamp takes, where its part says none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_sizes: Option<WireRange>,
}

impl TerminalType {
    /// The fields it sets, as `(key, stored text)`, in field order.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let numbers = |of: &[u8]| of.iter().map(ToString::to_string).collect::<Vec<_>>().join(",");
        let joined = |of: Vec<String>, by: &str| Some(of.join(by)).filter(|t| !t.is_empty());
        [
            ("short_name", self.short_name.as_ref().map(ToString::to_string)),
            ("code", self.code.as_ref().map(ToString::to_string)),
            ("symbol", self.symbol.map(|s| s.to_string())),
            ("levels", joined(self.levels.iter().map(ToString::to_string).collect(), ",")),
            ("decks", self.decks.map(|n| n.to_string())),
            ("bridged", joined(self.bridged.iter().map(|g| numbers(g)).collect(), "/")),
            ("breaks", self.breaks.then(|| crate::naming::words::flag_word(true).to_string())),
            ("pe_level", self.pe_level.map(|n| n.to_string())),
            ("order", self.order.map(|n| n.to_string())),
            ("rated_current", self.rated_current.map(|a| a.to_string())),
            ("rated_voltage", self.rated_voltage.map(|v| v.to_string())),
            ("wire_sizes", self.wire_sizes.map(|s| s.to_string())),
        ]
        .into_iter()
        .filter_map(|(k, v)| Some((k, v?)))
        .collect()
    }
}

/// The terminal type a block is of: the style record the project keeps of it.
///
/// Its number is made from the library and the key of the type there, so it is the same in every project and on every branch. It is written as
/// any reference to a style is (`#` and 32 hex digits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TerminalTypeRef(pub u128);

impl TerminalTypeRef {
    /// Type `key` of `library`.
    ///
    /// # Example
    /// ```
    /// use ecad_model::LibraryId;
    /// use ecad_model::objects::styles::terminal::TerminalTypeRef;
    /// let fuse = TerminalTypeRef::of(LibraryId(1), "terminal_block_fuse");
    /// assert_eq!(fuse, TerminalTypeRef::of(LibraryId(1), "terminal_block_fuse"));
    /// assert_ne!(fuse, TerminalTypeRef::of(LibraryId(2), "terminal_block_fuse"));
    /// ```
    pub fn of(library: LibraryId, key: &str) -> TerminalTypeRef {
        TerminalTypeRef(id_of(library.0.to_be_bytes().into_iter().chain(key.bytes())))
    }

    /// The type a style reference names; `None` for a built-in style's word.
    pub fn of_style(id: &StyleRef) -> Option<TerminalTypeRef> {
        if let StyleRef::Own(n) = id { Some(TerminalTypeRef(*n)) } else { None }
    }

    /// Its record's place in the `terminal_type` catalogue.
    pub fn style(self) -> StyleRef {
        StyleRef::Own(self.0)
    }
}

impl fmt::Display for TerminalTypeRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.style().fmt(f)
    }
}

impl Serialize for TerminalTypeRef {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.style().serialize(s)
    }
}

impl<'de> Deserialize<'de> for TerminalTypeRef {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = StyleRef::deserialize(d)?;
        TerminalTypeRef::of_style(&id).ok_or_else(|| serde::de::Error::custom(format!("{id} is no terminal type (# and 32 hex digits)")))
    }
}

type Made = Box<dyn Any + Send + Sync + UnwindSafe + RefUnwindSafe>;

/// What a reader made of a project's terminal types, kept with the indexes of a document. Clones share it.
#[derive(Clone, Default)]
pub(crate) struct KeptTypes(Arc<OnceLock<Made>>);

/// It follows from what is stored, so it makes no two indexes differ.
impl PartialEq for KeptTypes {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl fmt::Debug for KeptTypes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeptTypes")
    }
}

impl crate::Document {
    /// What `make` makes of the project's terminal types, made once until one of them changes. There is one reader, `ecad-electrical`'s: `None`
    /// for another kind of answer than the first one asked for.
    pub fn of_terminal_types<T: Any + Send + Sync + UnwindSafe + RefUnwindSafe>(&self, make: impl FnOnce(&Self) -> T) -> Option<&T> {
        let kept: &dyn Any = self.index.terminal_types.0.get_or_init(|| Box::new(make(self))).as_ref();
        kept.downcast_ref()
    }

    /// Every terminal type the project keeps.
    pub fn terminal_type_records(&self) -> impl Iterator<Item = (TerminalTypeRef, &crate::StyleRecord)> {
        let all = self.styles().get(&crate::StyleCatalogue::TerminalType).into_iter().flatten();
        all.filter_map(|(id, r)| Some((TerminalTypeRef::of_style(id)?, r)))
    }

    /// Forgets what was made of the terminal types, one of which changes.
    pub(crate) fn terminal_types_changed(&mut self) {
        self.index.terminal_types = KeptTypes::default();
    }

    /// What the project keeps of terminal type `r`.
    #[must_use]
    pub fn terminal_type_record(&self, r: TerminalTypeRef) -> Option<&crate::StyleRecord> {
        crate::objects::styles::record(self, crate::StyleLayer::Project, crate::StyleCatalogue::TerminalType, &r.style())
    }
}
