//! The wire type choice: a registry entry whose value is a wire type's ID (a wire's own;
//! the built-in `none` is its potential's). What the style says is [`ecad_model::registry::styles::field`].

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

const GROUP: &str = "Styles";

/// A conductor's wire type: its own; the built-in `none` is its potential's.
pub(crate) static WIRE_TYPE: Entry = Entry {
    key: "wire.type",
    label: "Wire type",
    group: GROUP,

    kind: Kind::Style(&crate::styles::wire::CATALOGUE),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: &[Level::Object],
    project: ProjectSource::Property,
};

/// Every entry of this file, in the order `defaults` lists them.
pub(crate) static ENTRIES: &[&Entry] = &[&WIRE_TYPE];
