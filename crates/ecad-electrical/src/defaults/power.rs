//! The defaults: the `power` area. Standard and project levels: the share of capacity above which a
//! source is reported, an enclosure's ambient and inside limit when it has none of its own, and whether
//! loads start one at a time or all at once.

use ecad_model::Document;
use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Scope};

const GROUP: &str = "Power";
const SP: &[Level] = &[Level::Standard, Level::Project];

const fn entry(key: &'static str, label: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group: GROUP, kind, slot: Slot::new(&crate::defaults::data::DATA), levels: SP, project: ProjectSource::Property }
}

/// The words of `power.starts`.
pub(crate) const STARTS: &[&str] = &["one", "all"];

pub(crate) static WARN_LEVEL: Entry = entry("power.warn_level", "Warn level (%)", Kind::Number { min: 1.0, max: 100.0 });
pub(crate) static AMBIENT: Entry = entry("power.ambient", "Enclosure ambient (\u{b0}C)", Kind::Number { min: -60.0, max: 120.0 });
pub(crate) static INSIDE_LIMIT: Entry = entry("power.inside_limit", "Enclosure inside limit (\u{b0}C)", Kind::Number { min: -60.0, max: 120.0 });
pub(crate) static STARTS_ENTRY: Entry = entry("power.starts", "Loads start", Kind::Choice(STARTS));

/// Every entry of this file, in the order `defaults` lists them.
pub(crate) static ENTRIES: &[&Entry] = &[&WARN_LEVEL, &AMBIENT, &INSIDE_LIMIT, &STARTS_ENTRY];

/// The project's warn level, as a share (0.8).
pub fn warn_level(doc: &Document) -> f64 {
    ecad_model::registry::resolve(doc, &WARN_LEVEL, Scope::project()).number() / 100.0
}

/// Whether every load starts at once.
pub fn all_start(doc: &Document) -> bool {
    ecad_model::registry::resolve(doc, &STARTS_ENTRY, Scope::project()).text() == "all"
}

/// The project's ambient and inside limit for an enclosure with none of its own, °C.
pub fn heat_defaults(doc: &Document) -> (f64, f64) {
    (
        ecad_model::registry::resolve(doc, &AMBIENT, Scope::project()).number(),
        ecad_model::registry::resolve(doc, &INSIDE_LIMIT, Scope::project()).number(),
    )
}
