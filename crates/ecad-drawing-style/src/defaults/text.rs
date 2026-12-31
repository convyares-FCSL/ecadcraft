//! The text defaults: the project font, which texts are shown, the wire label height and bold
//! in the stroke font.
//!
//! Read them through [`crate::text`] (`text_style`, `text_shown`), not by key. A kind's cap
//! height, weight and font are fields of its text style ([`crate::catalogues::text`]).

use ecad_model::objects::user_table::with_each;
use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Value};
use ecad_model::{UserFieldNo, Word as _};

const GROUP: &str = "Text";
/// Standard and project.
const SP: &[Level] = &[Level::Standard, Level::Project];
/// Standard, project, page.
const SPG: &[Level] = &[Level::Standard, Level::Project, Level::Page];
/// Standard, project, object (a cable).
const SPO: &[Level] = &[Level::Standard, Level::Project, Level::Object];
/// Standard, project, page, object (device, symbol, conductor).
const SPGO: &[Level] = &[Level::Standard, Level::Project, Level::Page, Level::Object];
/// The heights a project may set: cap heights (baseline to the top of a capital), millimetres
/// (a text height is drawn as its cap height).
const HEIGHT: Kind = Kind::Length { min: 0.5, max: 10.0 };
const SHOW: Kind = Kind::Flag;
const SHOW_RUN: Kind = Kind::Choice(<ecad_model::look::Shown as ecad_model::Word>::WORDS);

const SHOW_PLACE: Kind = Kind::Choice(<ecad_model::look::ShownPlace as ecad_model::Word>::WORDS);

const fn entry(key: &'static str, label: &'static str, kind: Kind, levels: &'static [Level]) -> Entry {
    Entry { key, label, group: GROUP, kind, slot: Slot::new(&crate::defaults::data::DATA), levels, project: ProjectSource::Property }
}

/// The wire label height the project chose (`settings.wiring.label_height`), or `None` when it
/// chose none (F2: a chosen value equal to the built-in is still chosen).
pub(crate) fn wire_label_height(s: &ecad_model::ProjectSettings) -> Option<Value<'_>> {
    s.wiring.label_height.map(Value::Length)
}

// --- Font ------------------------------------------------------------------------------------

/// The project font family. Missing fonts fall back; the stored value never changes.
pub static FONT: Entry = entry("text.font", "Font", Kind::Text { max_chars: 64 }, SP);

/// The sheet font: Barlow Semi Condensed, Regular, SemiBold and Bold, which
/// the app registers with the canvas's font table at start. A project with its own
/// `text.font` keeps it.
pub const SHEET_FONT: &str = ecad_model::palette::sheet_font::FAMILY;
/// The built-in font, now the first fallback where the sheet font is not registered (a build
/// or a test without it): drawn with when found, else the stroke font.
pub(crate) const FALLBACK_FONT: &str = "BIZ UDPGothic";

// --- The wire label height ----------------------------------------------------------

/// Stored in `settings.wiring.label_height`, never as a property. It is
/// the project field of the `wire_label` text style's height, not a registry entry of its own.
pub static WIRE_LABEL_HEIGHT: Entry = Entry {
    key: ecad_model::look::WIRE_LABEL_HEIGHT_KEY,
    label: "Wire label cap height",
    group: GROUP,

    kind: HEIGHT,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Settings(wire_label_height),
};

// --- Shown ----------------------------------------------------------------------

pub static TAG_SHOW: Entry = entry("text.tag.show", "Tag shown", SHOW_RUN, SPGO);
/// The run rule for strip terminals, used where `text.tag.show` is not set.
pub(crate) static TAG_SHOW_STRIP: Entry = entry("text.tag.show.strip", "Strip terminal tag shown", SHOW_RUN, SP);
/// The run rule for PLC channels, used where `text.tag.show` is not set.
pub(crate) static TAG_SHOW_PLC: Entry = entry("text.tag.show.plc", "PLC channel tag shown", SHOW_RUN, SP);
pub(crate) static POINT_LABEL_SHOW: Entry = entry("text.point_label.show", "Connection point labels shown", SHOW, SPGO);
pub(crate) static DESCRIPTION_SHOW: Entry = entry("text.description.show", "Description shown", SHOW, SPGO);
pub(crate) static PART_NUMBER_SHOW: Entry = entry("text.manufacturer_part_no.show", "Manufacturer Part No shown", SHOW, SPGO);
/// Read for (symbol, device, page, project): the manufacturer, before the part number on the small lines.
pub(crate) static MANUFACTURER_SHOW: Entry = entry("text.manufacturer.show", "Manufacturer shown", SHOW, SPGO);
/// Read for (symbol, device, page, project): the device's location on the small lines. `text.location.show` is the label of
/// a location box.
pub(crate) static DEVICE_LOCATION_SHOW: Entry = entry("text.device_location.show", "Location shown at a symbol", SHOW_PLACE, SPGO);
/// Read for (symbol, device, page, project): the device's function on the small lines.
pub(crate) static FUNCTION_SHOW: Entry = entry("text.function.show", "Function shown at a symbol", SHOW_PLACE, SPGO);
/// Read for (symbol, device, page, project): the user fields of a device by number, the last of the small lines.
pub(crate) static USER_SHOW: [Entry; UserFieldNo::COUNT] = {
    let mut all = [const { entry("", "", SHOW, SPGO) }; UserFieldNo::COUNT];
    let mut i = 0;
    while i < all.len() {
        let n = UserFieldNo::ALL[i];
        std::mem::forget(std::mem::replace(&mut all[i], entry(n.show_key(), n.show_label(), SHOW, SPGO)));
        i += 1;
    }
    all
};
/// Where the place of a symbol's coil or contacts prints.
pub static PLACE_SIDE: Entry =
    entry("text.place.side", "Place of the coil or contacts", Kind::Choice(<ecad_model::look::PlaceSide as ecad_model::Word>::WORDS), SP);
pub(crate) static CONTINUATION_NAME_SHOW: Entry = entry("text.continuation_name.show", "Reference name shown", SHOW, SPGO);
pub(crate) static REFERENCE_SHOW: Entry = entry("text.reference.show", "References shown", SHOW, SPGO);
pub(crate) static CONTINUATION_CAPTION_SHOW: Entry = entry("text.continuation_caption.show", "Reference captions shown", SHOW, SPG);
pub(crate) static LOCATION_SHOW: Entry = entry("text.location.show", "Location labels shown", SHOW, SPG);
/// Read for (conductor, page, project).
pub(crate) static WIRE_LABEL_SHOW: Entry = entry("text.wire_label.show", "Wire labels shown", SHOW, SPGO);
/// Read for (symbol, device, page, project): a contact table's title, its device's tag above it.
pub(crate) static TABLE_HEADER_SHOW: Entry = entry("text.table_header.show", "Contact table titles shown", SHOW, SPGO);
/// Read for (symbol, device, page, project): a PLC cell's channel number.
pub(crate) static CHANNEL_NUMBER_SHOW: Entry = entry("text.channel_number.show", "PLC channel numbers shown", SHOW, SPGO);

/// Read for (cable, project): a text cable's length beside its core line.
pub(crate) static CABLE_LENGTH_SHOW: Entry = entry("text.cable_length.show", "Cable lengths shown", SHOW, SPO);

/// The lineweight of bold text drawn in the stroke-font fallback.
pub(crate) static BOLD_STROKE_WEIGHT: Entry =
    entry("text.bold_stroke_weight", "Bold lineweight in the stroke font", Kind::Length { min: 0.13, max: 2.11 }, SP);

/// Every entry of this file, in the order `defaults` lists them.
pub static ENTRIES: &[&Entry] = {
    static ALL: [&Entry; BEFORE.len() + UserFieldNo::COUNT + AFTER.len()] = with_each(BEFORE, &USER_SHOW.each_ref(), AFTER);
    &ALL
};

/// Those before the user fields.
const BEFORE: &[&Entry] = &[
    &FONT,
    &TAG_SHOW,
    &TAG_SHOW_STRIP,
    &TAG_SHOW_PLC,
    &POINT_LABEL_SHOW,
    &DESCRIPTION_SHOW,
    &PART_NUMBER_SHOW,
    &MANUFACTURER_SHOW,
    &DEVICE_LOCATION_SHOW,
    &FUNCTION_SHOW,
];

/// Those after them.
const AFTER: &[&Entry] = &[
    &PLACE_SIDE,
    &CONTINUATION_NAME_SHOW,
    &REFERENCE_SHOW,
    &CONTINUATION_CAPTION_SHOW,
    &LOCATION_SHOW,
    &WIRE_LABEL_SHOW,
    &TABLE_HEADER_SHOW,
    &CHANNEL_NUMBER_SHOW,
    &CABLE_LENGTH_SHOW,
    &BOLD_STROKE_WEIGHT,
];
