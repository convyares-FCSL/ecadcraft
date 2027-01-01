//! The default values that no list of settings shows: a library gives them, and a person sets the thing they are for in its own place, such
//! as the letters of a project's cables in Devices.

use ecad_model::objects::wire::Colours;
use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, ProjectSource, Value};

const fn unlisted(key: &'static str, label: &'static str, group: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group, kind, slot: Slot::new(&crate::defaults::data::DATA), levels: &[], project: ProjectSource::Settings(|_| None) }
}

const LETTERS: Kind = Kind::Parsed { max_chars: 8, parse: |t| ecad_model::naming::prefix::TagPrefix::stored(t).is_some() };

/// What the tags of cables start with where the project says nothing else.
pub(crate) static CABLE_PREFIX: Entry = unlisted("cable.prefix", "Cable prefix", "Tags", LETTERS);

/// What the tags of busbars start with where the project says nothing else.
pub(crate) static BUSBAR_PREFIX: Entry = unlisted("busbar.prefix", "Busbar prefix", "Tags", LETTERS);

/// The colours offered first for a wire or a core, with commas between them.
pub(crate) static USUAL_COLOURS: Entry = unlisted(
    "wiring.usual_colours",
    "Usual colours",
    "Wires",
    Kind::Parsed { max_chars: 200, parse: |t| t.split(',').all(|c| Colours::parse(c).is_some()) },
);

/// How many positions a jumper bar has where neither its strip nor the project says.
pub(crate) static JUMPER_BAR: Entry = unlisted("strip.jumper_bar", "Jumper bar", "Terminal strips", Kind::Number { min: 1.0, max: 1000.0 });

/// Every entry of this file.
pub(crate) static ENTRIES: &[&Entry] = &[&super::settings::SHEET, &CABLE_PREFIX, &BUSBAR_PREFIX, &USUAL_COLOURS, &JUMPER_BAR];

/// The text a library gives for `entry`.
pub(crate) fn text(entry: &'static Entry) -> &'static str {
    if let Value::Text(t) = entry.builtin() { t } else { "" }
}
