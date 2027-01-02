//! The defaults: the `rating` area. Standard and project levels;
//! a cable's own `rating.ambient`, `rating.method`, `rating.voltage`, `rating.system` and
//! `rating.vd_limit` (and a conductor's `rating.bundling`) are read by [`crate::circuits`] from the
//! object itself, since the registry has no cable level.

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

use ecad_model::objects::devices::DeviceGroup;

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
pub(crate) static VD_LIMIT: Entry = entry("rating.vd_limit", "Volt-drop limit (%)", Kind::Number { min: 0.5, max: 20.0 });
/// Of the way from the supply to a load, all of it together ([`crate::circuits::load_drop`]).
pub(crate) static LOAD_VD_LIMIT: Entry =
    entry("rating.load_vd_limit", "Volt-drop limit from supply to load (%)", Kind::Number { min: 0.5, max: 20.0 });
/// How far a motor's rated voltage may be from its supply's before Checks flags it.
pub(crate) static SUPPLY_TOLERANCE: Entry = entry("rating.supply_tolerance", "Supply voltage tolerance (%)", Kind::Number { min: 0.0, max: 50.0 });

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

/// The kind of a value that names rating fields of one group, in the order they are shown.
macro_rules! rating_words {
    ($group:ident) => {
        Kind::Parsed { max_chars: 200, parse: |s| template_words(DeviceGroup::$group, s).is_some() }
    };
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
                rating_words!($group),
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

// What stands under a device's tag on a single-line page, one field to a line. A group that is not here shows its rating line.
static SINGLE_LINE_POWER_SUPPLY: Entry = entry("rating.single_line.power_supply", "Single-line page: power supply", rating_words!(PowerSupply));
static SINGLE_LINE_PROTECTION: Entry = entry("rating.single_line.protection", "Single-line page: protection", rating_words!(Protection));
static SINGLE_LINE_SWITCHING: Entry = entry("rating.single_line.switching", "Single-line page: switching device", rating_words!(Switching));
static SINGLE_LINE_MOTOR: Entry = entry("rating.single_line.motor", "Single-line page: motor", rating_words!(Motor));
static SINGLE_LINE_LOAD: Entry = entry("rating.single_line.load", "Single-line page: load", rating_words!(Load));
static SINGLE_LINE_BUSBAR: Entry = entry("rating.single_line.busbar", "Single-line page: busbar", rating_words!(Busbar));

static SINGLE_LINE: &[(DeviceGroup, &Entry)] = &[
    (DeviceGroup::PowerSupply, &SINGLE_LINE_POWER_SUPPLY),
    (DeviceGroup::Protection, &SINGLE_LINE_PROTECTION),
    (DeviceGroup::Switching, &SINGLE_LINE_SWITCHING),
    (DeviceGroup::Motor, &SINGLE_LINE_MOTOR),
    (DeviceGroup::Load, &SINGLE_LINE_LOAD),
    (DeviceGroup::Busbar, &SINGLE_LINE_BUSBAR),
];

/// Those entries, in the order Standards ▸ Defaults lists them.
pub(crate) static SINGLE_LINE_ENTRIES: &[&Entry] =
    &[&SINGLE_LINE_POWER_SUPPLY, &SINGLE_LINE_PROTECTION, &SINGLE_LINE_SWITCHING, &SINGLE_LINE_MOTOR, &SINGLE_LINE_LOAD, &SINGLE_LINE_BUSBAR];

/// The entry of `group` that says what stands under its devices' tags on a single-line page.
pub(crate) fn single_line_entry(group: DeviceGroup) -> Option<&'static Entry> {
    SINGLE_LINE.iter().find(|(g, _)| *g == group).map(|(_, e)| *e)
}

/// The template entry of `group`, when its devices have a rating line.
pub(crate) fn template_entry(group: DeviceGroup) -> Option<&'static Entry> {
    TEMPLATES.iter().find(|(g, _)| *g == group).map(|(_, e)| *e)
}

/// Every entry of this file, in the order Standards ▸ Defaults lists them.
pub(crate) static ENTRIES: &[&Entry] =
    &[&WIRE_BASIS, &CABLE_BASIS, &PANEL_TEMPERATURE, &AMBIENT, &TABLE, &BUNDLING, &METHOD, &VD_LIMIT, &LOAD_VD_LIMIT, &SUPPLY_TOLERANCE];
