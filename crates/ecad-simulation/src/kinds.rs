//! The symbol that draws a device: what it says of it, and what a symbol is called.

use ecad_electrical::devices::tags::rep_definition;
use ecad_electrical::symbols::catalogue::of_definition;
use ecad_model::objects::behaviour::{Behaviour, FunctionKind};
use ecad_model::{Definition, DeviceType, Document, PartRole, Representation};

/// What the symbol of a representation says of the device it draws.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Says<'d> {
    pub(crate) behaviour: &'d Behaviour,
    /// The type a device placed from it starts with.
    pub(crate) device_type: &'d DeviceType,
    pub(crate) is_built_in: bool,
    part: PartRole,
}

impl<'d> Says<'d> {
    pub(crate) fn of(doc: &'d Document, r: &Representation) -> Option<Says<'d>> {
        let (d, _) = rep_definition(doc, r)?;
        Some(Says { behaviour: &d.behaviour, device_type: &d.device_type, is_built_in: of_definition(d).is_some(), part: d.part_role })
    }

    /// Whether it says what it draws: a built-in one always does.
    pub(crate) fn is_known(self) -> bool {
        self.is_built_in || !self.behaviour.is_empty()
    }

    /// Whether it draws contacts of a device and not the device itself.
    pub(crate) fn is_contact(self) -> bool {
        !self.behaviour.main.ways.is_empty() && self.part != PartRole::Head
    }

    /// How a hand works the switch it draws; `None` for one that draws none.
    pub(crate) fn by_hand(self) -> Option<FunctionKind> {
        self.behaviour.main.kind.filter(|is| is_by_hand(*is))
    }
}

/// Whether a hand works what is `is`, in two places: a switch that turns has more.
pub(crate) fn is_by_hand(is: FunctionKind) -> bool {
    matches!(is, FunctionKind::Button | FunctionKind::Switch | FunctionKind::Disconnect)
}

/// What the symbol `r` shows is called: a built-in one by its key, any other by its own key, else by its name.
pub fn symbol_name(doc: &Document, r: &Representation) -> Option<String> {
    Some(definition_name(rep_definition(doc, r)?.0))
}

/// What symbol `d` is called, in the same way.
pub(crate) fn definition_name(d: &Definition) -> String {
    let own = || d.defaults.key.as_ref().map_or_else(|| d.name.to_string(), ToString::to_string);
    of_definition(d).map_or_else(own, |s| ecad_model::Word::word(s.key).to_string())
}
