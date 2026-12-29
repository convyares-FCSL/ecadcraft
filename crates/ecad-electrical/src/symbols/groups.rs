//! The groups the symbol lists show: each symbol is in one, by what the symbol says of itself.

use ecad_model::{Definition, SymbolFamily, Word as _};

use super::catalogue::of_definition;
use super::project::starter_of_origin;

ecad_model::word_enum! {
    /// The group of its kind a symbol is listed in, in the order the lists show them. `Other` is for a project's symbol that
    /// says nothing of its kind.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum SymbolGroup {
        Contacts,
        /// Coils and what a circuit drives: motors, valves, heaters.
        Actuators,
        Protection,
        /// Power supplies and transformers.
        Supplies,
        Sensors,
        /// Signals and lamps.
        Signals,
        Terminals,
        Connectors,
        /// Reference arrows.
        References,
        Plc,
        Other,
    }
}

impl SymbolGroup {
    /// The group of definition `d`: the type it was given, else the group of the built-in it is or was drawn from.
    pub fn of(d: &Definition) -> SymbolGroup {
        let given = d.defaults.family.and_then(|f| match f {
            SymbolFamily::Basic => None,
            SymbolFamily::Contacts => Some(SymbolGroup::Contacts),
            SymbolFamily::Protection => Some(SymbolGroup::Protection),
            SymbolFamily::Sensors => Some(SymbolGroup::Sensors),
            SymbolFamily::Actuators => Some(SymbolGroup::Actuators),
            SymbolFamily::Connectors => Some(SymbolGroup::Connectors),
            SymbolFamily::Plc => Some(SymbolGroup::Plc),
            SymbolFamily::Other => Some(SymbolGroup::Other),
        });
        let from = || d.derived_from.as_ref().and_then(starter_of_origin).or_else(|| of_definition(d)).map(|s| s.group);
        given.or_else(from).unwrap_or(SymbolGroup::Other)
    }

    /// The type a copy of a built-in in this group is given, where a symbol's types have one for it.
    pub(crate) fn family(self) -> Option<SymbolFamily> {
        match self {
            SymbolGroup::Contacts => Some(SymbolFamily::Contacts),
            SymbolGroup::Actuators => Some(SymbolFamily::Actuators),
            SymbolGroup::Protection => Some(SymbolFamily::Protection),
            SymbolGroup::Sensors => Some(SymbolFamily::Sensors),
            SymbolGroup::Connectors => Some(SymbolFamily::Connectors),
            SymbolGroup::Plc => Some(SymbolFamily::Plc),
            SymbolGroup::Supplies | SymbolGroup::Signals | SymbolGroup::Terminals | SymbolGroup::References | SymbolGroup::Other => None,
        }
    }

    /// Whether lower-case text `q` is in its word: how a search finds a whole group.
    pub(crate) fn said_by(self, q: &str) -> bool {
        self.word().contains(q)
    }
}
