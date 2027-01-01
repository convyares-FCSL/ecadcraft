//! Style choices: registry entries whose value is a
//! style ID. Which style an object uses resolves through the levels like any entry; what the style
//! says is [`ecad_model::registry::styles::field`].
//!
//! - `text.<kind>.style`: S P O (object: the component or conductor owning the text). No page
//!   level (a page picks no text style).
//! - `location.style`: S P O (object: the location box).
//! - `print.frame.style`: S P G (a frame belongs to the sheet).

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

const GROUP: &str = "Styles";
const SPO: &[Level] = &[Level::Standard, Level::Project, Level::Object];
const SPG: &[Level] = &[Level::Standard, Level::Project, Level::Page];

const fn text(key: &'static str, label: &'static str) -> Entry {
    Entry {
        key,
        label,
        group: GROUP,

        kind: Kind::Style(&crate::catalogues::text::CATALOGUE),
        slot: Slot::new(&crate::defaults::data::DATA),
        levels: SPO,
        project: ProjectSource::Property,
    }
}

pub(crate) static TAG: Entry = text("text.tag.style", "Tag style");
pub(crate) static POINT_LABEL: Entry = text("text.point_label.style", "Connection point label style");
pub(crate) static DESCRIPTION: Entry = text("text.description.style", "Description style");
pub(crate) static MANUFACTURER_PART_NO: Entry = text("text.manufacturer_part_no.style", "Manufacturer Part No style");
pub(crate) static CONTINUATION_NAME: Entry = text("text.continuation_name.style", "Reference name style");
pub(crate) static REFERENCE: Entry = text("text.reference.style", "Reference style");
/// Continuation caption, a built-in text style.
pub(crate) static CONTINUATION_CAPTION: Entry = text("text.continuation_caption.style", "Reference caption style");
pub(crate) static WIRE_LABEL: Entry = text("text.wire_label.style", "Wire label style");
pub(crate) static CABLE_TEXT: Entry = text("text.cable_text.style", "Cable text style");
pub(crate) static LOCATION_LABEL: Entry = text("text.location.style", "Location label style");
pub(crate) static TITLE_VALUE: Entry = text("text.title_value.style", "Title block value style");
pub(crate) static TITLE_CAPTION: Entry = text("text.title_caption.style", "Title block caption style");
pub(crate) static TITLE_MAIN: Entry = text("text.title_main.style", "Title style");
pub(crate) static GRID: Entry = text("text.grid.style", "Grid label style");
pub(crate) static TABLE: Entry = text("text.table.style", "Table text style");
pub(crate) static TABLE_HEADER: Entry = text("text.table_header.style", "Table header style");
pub(crate) static FREE: Entry = text("text.free.style", "Free text style");
pub(crate) static TITLE_PAGE: Entry = text("text.title_page.style", "Title block page number style");
pub(crate) static TITLE_REV: Entry = text("text.title_rev.style", "Title block revision style");
pub(crate) static TITLE_NUMBER: Entry = text("text.title_number.style", "Title block drawing number style");
pub(crate) static TABLE_HEADING: Entry = text("text.table_heading.style", "Table heading style");
pub(crate) static COVER: Entry = text("text.cover.style", "Cover title style");
pub(crate) static CHANNEL_TEXT: Entry = text("text.channel_text.style", "PLC channel text style");
pub(crate) static ADDRESS: Entry = text("text.address.style", "PLC address style");
pub(crate) static CHANNEL_NUMBER: Entry = text("text.channel_number.style", "PLC channel number style");
pub(crate) static TERMINAL_TEXT: Entry = text("text.terminal_text.style", "Terminal text style");
pub(crate) static CABLE_LENGTH: Entry = text("text.cable_length.style", "Cable length style");
pub(crate) static PANEL_TAG: Entry = text("text.panel_tag.style", "Style of tags on panels and PLC sheets");

/// Every text style choice, in the order of `TextKind::ALL`.
pub(crate) static TEXT: &[&Entry] = &[
    &TAG,
    &POINT_LABEL,
    &DESCRIPTION,
    &MANUFACTURER_PART_NO,
    &CONTINUATION_NAME,
    &REFERENCE,
    &CONTINUATION_CAPTION,
    &WIRE_LABEL,
    &CABLE_TEXT,
    &LOCATION_LABEL,
    &TITLE_VALUE,
    &TITLE_CAPTION,
    &TITLE_MAIN,
    &GRID,
    &TABLE,
    &TABLE_HEADER,
    &FREE,
    &TITLE_PAGE,
    &TITLE_REV,
    &TITLE_NUMBER,
    &TABLE_HEADING,
    &COVER,
    &CHANNEL_TEXT,
    &ADDRESS,
    &CHANNEL_NUMBER,
    &TERMINAL_TEXT,
    &CABLE_LENGTH,
    &PANEL_TAG,
];

/// A location box's style.
pub(crate) static LOCATION: Entry = Entry {
    key: "location.style",
    label: "Location box style",
    group: GROUP,

    kind: Kind::Style(&crate::catalogues::location::CATALOGUE),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPO,
    project: ProjectSource::Property,
};

/// A page's frame and title block style.
pub(crate) static FRAME: Entry = Entry {
    key: "print.frame.style",
    label: "Frame style",
    group: GROUP,

    kind: Kind::Style(&crate::catalogues::frame::CATALOGUE),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPG,
    project: ProjectSource::Property,
};

/// Every entry of this file, in the order `defaults` lists them.
pub(crate) static ENTRIES: &[&Entry] = &[
    &TAG,
    &POINT_LABEL,
    &DESCRIPTION,
    &MANUFACTURER_PART_NO,
    &CONTINUATION_NAME,
    &REFERENCE,
    &CONTINUATION_CAPTION,
    &WIRE_LABEL,
    &CABLE_TEXT,
    &LOCATION_LABEL,
    &TITLE_VALUE,
    &TITLE_CAPTION,
    &TITLE_MAIN,
    &GRID,
    &TABLE,
    &TABLE_HEADER,
    &FREE,
    &TITLE_PAGE,
    &TITLE_REV,
    &TITLE_NUMBER,
    &TABLE_HEADING,
    &COVER,
    &CHANNEL_TEXT,
    &ADDRESS,
    &CHANNEL_NUMBER,
    &TERMINAL_TEXT,
    &CABLE_LENGTH,
    &PANEL_TAG,
    &LOCATION,
    &FRAME,
];
