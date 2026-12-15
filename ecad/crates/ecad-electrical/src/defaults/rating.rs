//! The defaults: the `rating` area. Standard and project levels;
//! a cable's own `rating.ambient`, `rating.method`, `rating.voltage`, `rating.system` and
//! `rating.vd_limit` (and a conductor's `rating.bundling`) are read by [`crate::circuits`] from the
//! object itself, since the registry has no cable level.

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

use ecad_model::objects::devices::DeviceGroup;

ecad_model::word_enum! {
    /// The supply system a rating is checked for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SupplySystem {
        #[strum(serialize = "ac1")]
        Ac1,
        #[strum(serialize = "ac3")]
        Ac3,
        Dc,
    }
}

const GROUP: &str = "Rating";
const SP: &[Level] = &[Level::Standard, Level::Project];

const fn entry(key: &'static str, label: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group: GROUP, kind, slot: Slot::new(&crate::defaults::data::DATA), levels: SP, project: ProjectSource::Property }
}

/// The bases a subject may use.
pub(crate) const BASES: &[&str] = &["datasheet", "table", "manual"];

fn bundling_or_none(s: &str) -> bool {
    s.trim().eq_ignore_ascii_case("none") || crate::devices::ratings::parse::bundling(s).is_some()
}

pub(crate) static WIRE_BASIS: Entry = entry("rating.wire_basis", "Panel wire basis", Kind::Choice(BASES));
pub(crate) static CABLE_BASIS: Entry = entry("rating.cable_basis", "Field cable basis", Kind::Choice(BASES));
pub(crate) static PANEL_TEMPERATURE: Entry = entry("rating.panel_temperature", "Panel temperature (\u{b0}C)", Kind::Number { min: -40.0, max: 90.0 });
pub(crate) static AMBIENT: Entry = entry("rating.ambient", "Field ambient (\u{b0}C)", Kind::Number { min: -40.0, max: 90.0 });
/// The project's rating table: none until the user enters or imports one.
pub(crate) static TABLE: Entry = entry("rating.table", "Rating table", Kind::Style(&crate::styles::ratingtable::CATALOGUE));
/// Not set: × 1.00 is used, with a warning.
pub(crate) static BUNDLING: Entry = entry("rating.bundling", "Bundling", Kind::Parsed { max_chars: 32, parse: bundling_or_none });
pub(crate) static METHOD: Entry = entry("rating.method", "Installation method", Kind::Choice(&crate::devices::ratings::dataset::METHODS));
pub(crate) static VOLTAGE: Entry =
    entry("rating.voltage", "Supply voltage when the potentials give none (V)", Kind::Number { min: 1.0, max: 1000.0 });
pub(crate) static SYSTEM: Entry =
    entry("rating.system", "Supply system when the potentials give none", Kind::Choice(<SupplySystem as ecad_model::Word>::WORDS));
pub(crate) static VD_LIMIT: Entry = entry("rating.vd_limit", "Volt-drop limit (%)", Kind::Number { min: 0.5, max: 20.0 });
/// How far a motor's rated voltage may be from its supply's before Checks flags it.
pub(crate) static SUPPLY_TOLERANCE: Entry = entry("rating.supply_tolerance", "Motor voltage tolerance (%)", Kind::Number { min: 0.0, max: 50.0 });

/// The field words of a rating-line template for `group`: words of its fields, separated by
/// commas, each once, in the order shown; `None` when one is not a field of the group.
pub(crate) fn template_words(group: DeviceGroup, text: &str) -> Option<Vec<&'static str>> {
    let fields: &[ecad_model::objects::devices::RatingField] = group.rating_fields();
    let mut out: Vec<&'static str> = Vec::new();
    for w in text.split(',').map(str::trim) {
        let f = fields.iter().find(|f| f.word.eq_ignore_ascii_case(w))?;
        if out.contains(&f.word) {
            return None;
        }
        out.push(f.word);
    }
    (!out.is_empty()).then_some(out)
}

/// Declares the rating-line template entry of each group with a rating line, once: its static,
/// its key (`rating.template.<group word>`) and label, and the group it parses for; [`TEMPLATES`]
/// and [`TEMPLATE_ENTRIES`] list them in this order.
macro_rules! templates {
    ($($name:ident: $group:ident, $word:literal, $label:literal;)+) => {
        $(
            pub(crate) static $name: Entry = entry(
                concat!("rating.template.", $word),
                concat!("Rating line: ", $label),
                Kind::Parsed { max_chars: 200, parse: |s| template_words(DeviceGroup::$group, s).is_some() },
            );
        )+
        /// Each group's template entry.
        pub(crate) static TEMPLATES: &[(DeviceGroup, &Entry)] = &[$((DeviceGroup::$group, &$name)),+];
        /// The template entries, in the order Standards ▸ Defaults lists them (after [`ENTRIES`]).
        pub(crate) static TEMPLATE_ENTRIES: &[&Entry] = &[$(&$name),+];
    };
}

// The rating line on the drawing: which of a group's fields it shows, in order. Built in: the
// plate and design fields; a datasheet field shows when a template adds it. A group has a rating
// line when it has plate or design fields (`DeviceGroup::default_template`).
templates! {
    TEMPLATE_POWER_SUPPLY: PowerSupply, "power_supply", "power supply";
    TEMPLATE_PROTECTION: Protection, "protection", "protection";
    TEMPLATE_SWITCHING: Switching, "switching", "switching device";
    TEMPLATE_SENSOR: Sensor, "sensor", "sensor";
    TEMPLATE_MOTOR: Motor, "motor", "motor";
    TEMPLATE_LOAD: Load, "load", "load";
    TEMPLATE_INDICATOR: Indicator, "indicator", "indicator";
    TEMPLATE_BUSBAR: Busbar, "busbar", "busbar";
}

/// The template entry of `group`, when its devices have a rating line.
pub(crate) fn template_entry(group: DeviceGroup) -> Option<&'static Entry> {
    TEMPLATES.iter().find(|(g, _)| *g == group).map(|(_, e)| *e)
}

/// Every entry of this file, in the order Standards ▸ Defaults lists them.
pub(crate) static ENTRIES: &[&Entry] =
    &[&WIRE_BASIS, &CABLE_BASIS, &PANEL_TEMPERATURE, &AMBIENT, &TABLE, &BUNDLING, &METHOD, &VOLTAGE, &SYSTEM, &VD_LIMIT, &SUPPLY_TOLERANCE];
