//! Checks.

pub mod list;
pub mod panel;

use ecad_electrical::checks::{Check, Kind, Severity};
use ecad_widgets::prim::Tone;

/// The message id of a check kind's words (the Show list's): `checks.kind.<its JSON name>`, `open-end` as
/// `open_end`.
pub fn kind_id(k: Kind) -> String {
    format!("checks.kind.{}", k.name().replace('-', "_"))
}

/// A check kind's words in the language shown.
pub fn kind_words(k: Kind) -> String {
    crate::text::by_id(&kind_id(k)).to_string()
}

/// What Checks says of the rows that `of` picks, the worst first, as Properties lists them. While Checks is being read it says
/// so: nothing found yet is not a pass.
pub(crate) fn said_of(t: &crate::shell::app::App, of: impl Fn(&Check) -> bool) -> Vec<(String, Tone)> {
    if t.panel.checks.building {
        return vec![(ecad_text_macros::tr!("plc.detail.checks_being_read").to_string(), Tone::Neutral)];
    }
    let mut found: Vec<(&Check, u8, Tone)> = t
        .panel
        .checks
        .rows()
        .iter()
        .map(|r| &r.check)
        .filter(|c| of(c))
        .map(|c| {
            let (rank, tone) = match c.severity() {
                Severity::Error => (0, Tone::Error),
                Severity::Warning => (1, Tone::Warning),
                Severity::Note => (2, Tone::Neutral),
            };
            (c, rank, tone)
        })
        .collect();
    found.sort_by_key(|(_, rank, _)| *rank);
    found.into_iter().map(|(c, _, tone)| (line(c), tone)).collect()
}

/// A row's text in the language shown: its kind's words, or the sentence the row says of its own ([`which`]).
pub fn what(c: &Check) -> String {
    if c.own_sentence().is_some() { which(c) } else { kind_words(c.kind) }
}

/// The row's own words (the object it names, or its own sentence) in the language shown: the check built a
/// [`Sentence`](ecad_electrical::checks::Sentence), and a `checks.which.*` message with its English as the template
/// carries the other languages ([`crate::text::said`]).
pub fn which(c: &Check) -> String {
    crate::text::said(&c.said)
}

/// A check in one line: [`what`] and the object it names (`Cable core not assigned (…): -W01 GNYE`), without a
/// full stop.
pub fn line(c: &Check) -> String {
    let what = what(c);
    let what = what.trim_end_matches('.');
    let which = which(c);
    let which = which.trim_end_matches('.');
    if which.is_empty() || what.contains(which) { what.to_string() } else { format!("{what}: {which}") }
}
