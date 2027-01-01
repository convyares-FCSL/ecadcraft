//! The prefix of a new device's tag: what a project may set for a symbol, and what it has set.

use crate::symbols::Starter;
use ecad_model::Document;

/// Most letters in a tag prefix a project may set.
pub const MAX_PREFIX_LETTERS: usize = ecad_model::naming::prefix::MAX_PREFIX_LETTERS;

/// A prefix as a project may set it: 1 to [`MAX_PREFIX_LETTERS`] ASCII letters, with or without a
/// leading `-`; stored in upper case without the `-`.
pub(crate) fn valid_prefix(text: &str) -> Option<String> {
    ecad_model::naming::prefix::TagPrefix::typed(text).map(|p| p.to_string())
}

/// Set (with `None` remove) the prefix of symbol `of` in `s`, the settings of `doc`: the
/// prefix its libraries give, or text that is not a prefix, is stored as none.
pub(crate) fn set_symbol_prefix(doc: &Document, s: &mut ecad_model::ProjectSettings, of: ecad_model::naming::prefix::SymbolId, prefix: Option<&str>) {
    let builtin = crate::symbols::catalogue::by_symbol(of).map(|x| crate::defaults::symbols::library_prefix(doc, x));
    match prefix.and_then(ecad_model::naming::prefix::TagPrefix::typed) {
        Some(p) if builtin != Some(p.as_str()) => {
            s.tag_prefixes.insert(of, p);
        }
        Some(_) | None => {
            s.tag_prefixes.remove(&of);
        }
    }
}

/// Set (with `None` remove) the prefix of the starter a word names, as [`set_symbol_prefix`]
/// stores it under the starter's identity. A word no starter has changes nothing: the commands
/// that call this resolve the word through the catalogue and refuse an unknown one first.
pub(crate) fn set_starter_prefix(doc: &Document, s: &mut ecad_model::ProjectSettings, word: &str, prefix: Option<&str>) {
    if let Some(starter) = crate::symbols::catalogue::by_key(word) {
        set_symbol_prefix(doc, s, starter.symbol(), prefix);
    }
}

/// The project's own prefix of the starter a word names, if it set one.
pub(crate) fn starter_prefix<'a>(s: &'a ecad_model::ProjectSettings, word: &str) -> Option<&'a ecad_model::naming::prefix::TagPrefix> {
    crate::symbols::catalogue::by_key(word).and_then(|x| s.prefix_of(x.symbol()))
}

/// The tag prefix a new device of symbol `s` gets in this project (letters, without `-`): the
/// project's own (`tag_prefixes`), else the built-in IEC 81346 default. A value a hostile file
/// stored that is not a valid prefix is ignored.
pub fn prefix_for(doc: &Document, s: &Starter) -> String {
    // A slot's terminal has no prefix of its own: a slot it begins is tagged as any slot is.
    let key = if s.kind == crate::symbols::Kind::SlotTerminal { crate::symbols::StarterKey::Plcdi } else { s.key };
    crate::defaults::symbols::prefix(doc, key)
}
