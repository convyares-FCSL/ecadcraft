//! Checks.

pub mod list;
pub mod panel;

use ecad_electrical::checks::{Check, Kind};

/// The message id of a check kind's words (the Show list's): `checks.kind.<its JSON name>`, `open-end` as
/// `open_end`.
pub fn kind_id(k: Kind) -> String {
    format!("checks.kind.{}", k.name().replace('-', "_"))
}

/// A check kind's words in the language shown.
pub fn kind_words(k: Kind) -> String {
    crate::text::by_id(&kind_id(k)).to_string()
}

/// A row's text in the language shown: its kind's words, or the sentence the row says of its own (English
/// until the checks give their values as data).
pub fn what(c: &Check) -> String {
    c.own_sentence().map_or_else(|| kind_words(c.kind), str::to_string)
}
