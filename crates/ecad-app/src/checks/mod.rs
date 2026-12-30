//! Checks.

pub mod column;
pub mod list;
pub mod panel;

use ecad_electrical::checks::{About, Check, Kind, Severity};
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

/// What Checks has on what a panel shows, the worst first.
#[derive(Debug, Clone, Default)]
pub(crate) struct Found {
    /// The checks are still being read: nothing found yet is not a pass.
    pub(crate) reading: bool,
    /// All it is of is on pages with checks and references off: nothing found is not a pass.
    pub(crate) off: bool,
    pub(crate) rows: std::sync::Arc<Vec<panel::Row>>,
}

impl crate::shell::app::App {
    /// What Checks has on the objects `of` and what belongs to them ([`ecad_electrical::checks::shown`]): what every panel
    /// that shows checks asks. Neither an ignored row nor a check that is off is in it; a kind the Checks screen is told
    /// not to list is.
    pub(crate) fn checks_on(&mut self, of: &[About]) -> Found {
        if self.panel.checks.building {
            return Found { reading: true, ..Found::default() };
        }
        let (serial, panel) = (self.seen.project_serial, &mut self.panel.checks);
        let Some(p) = self.project.clone() else { return Found::default() };
        p.read(&mut self.cad.session, |p, _| panel.on(serial, p, of)).unwrap_or_default()
    }
}

/// The tone a severity is shown in.
pub(crate) fn tone(s: Severity) -> Tone {
    match s {
        Severity::Error => Tone::Error,
        Severity::Warning => Tone::Warning,
        Severity::Note => Tone::Neutral,
    }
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
