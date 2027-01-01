//! Defaults (graphical terminal-strip pages). Append
//! `pub static` entries and list them in [`ENTRIES`].
//!
//! Read them through `crate::strip_page::Geometry::of` and `crate::strip_page::style_of`, not
//! by key. Guards (most cable lanes, leads per side, far devices) are constants in
//! `crate::strip_page`, not entries.

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

ecad_model::word_enum! {
    /// How a terminal strip page draws its strip.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum StripPageForm {
        Table,
        Graphic,
    }
}

/// Standard and project.
const SP: &[Level] = &[Level::Standard, Level::Project];
/// Standard, project and page.
const SPG: &[Level] = &[Level::Standard, Level::Project, Level::Page];

const GROUP: &str = "Terminal strip pages";

/// The style words, as registered.
pub const TABLE: &str = "table";
pub const GRAPHIC: &str = "graphic";

/// `terminal_block.plan.style`: how a `connection_points` page draws, the table or the strip graphic.
/// Page, then project, then the standard, then `table`.
pub static STYLE: Entry = Entry {
    key: "terminal_block.plan.style",
    label: "Terminal plan style",
    group: GROUP,

    kind: Kind::Choice(<StripPageForm as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPG,
    project: ProjectSource::Property,
};

/// One length entry of the strip layout.
macro_rules! length {
    ($name:ident, $key:literal, $label:literal, $min:literal, $max:literal) => {
        #[doc = concat!("`", $key, "`: ", $label, ", millimetres.")]
        pub static $name: Entry = Entry {
            key: $key,
            label: $label,
            group: GROUP,

            kind: Kind::Length { min: $min, max: $max },
            slot: Slot::new(&crate::defaults::data::DATA),
            levels: SP,
            project: ProjectSource::Property,
        };
    };
}

length!(PITCH, "strippage.pitch", "Terminal column width", 5.0, 20.0);
length!(BODY, "strippage.body", "Terminal body height", 10.0, 40.0);
length!(LEAD, "strippage.lead", "Lead length", 10.0, 60.0);
length!(BAND_Y, "strippage.band_y", "Strip band from the top", 60.0, 200.0);
length!(TAGBOX, "strippage.tagbox", "Strip tag box width", 10.0, 40.0);
length!(BAR, "strippage.bar", "Cable bar below the targets", 2.0, 20.0);
length!(MARGIN, "strippage.margin", "Right margin of a strip sheet", 0.0, 30.0);

length!(TARGET_BELOW, "strippage.target_below", "Room for the text below a lead", 12.0, 30.0);
length!(TARGET_ABOVE, "strippage.target_above", "Room for the text above a lead", 15.0, 80.0);
length!(END_BOX, "strippage.end_box_height", "Height of an end device's box", 8.0, 12.0);

length!(JUMPER_BAR_GAP, "strippage.jumper_bar_gap", "Space between jumper bars", 1.0, 5.0);
length!(CABLE_GAP, "strippage.cable_gap", "Space between cable bars", 1.5, 10.0);
length!(CABLE_BOX_WIDTH, "strippage.cable_box_width", "Cable box width", 7.5, 20.0);
length!(CABLE_BOX_HEIGHT, "strippage.cable_box_height", "Cable box height", 10.0, 40.0);

/// `strippage.tag_scale`: the strip tag's height as a multiple of the table heading's.
pub static TAG_SCALE: Entry = Entry {
    key: "strippage.tag_scale",
    label: "Strip tag size (× heading)",
    group: GROUP,

    kind: Kind::Number { min: 1.0, max: 4.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// One display option of a graphic strip page: set for the project, changeable on one page.
macro_rules! option {
    ($name:ident, $key:literal, $label:literal) => {
        #[doc = concat!("`", $key, "`: ", $label, " (for the project, changeable on a page).")]
        pub static $name: Entry = Entry {
            key: $key,
            label: $label,
            group: GROUP,

            kind: Kind::Flag,
            slot: Slot::new(&crate::defaults::data::DATA),
            levels: SPG,
            project: ProjectSource::Property,
        };
    };
}

option!(CABLE_BOX, "strippage.cable_box", "Cable bar and box");
option!(CORE_COLOURS, "strippage.core_colours", "Core colour names");
option!(END_DEVICES, "strippage.end_devices", "End devices beyond the targets");

/// Every entry of this file, in the order `defaults` lists them.
pub static ENTRIES: &[&Entry] = &[
    &STYLE,
    &PITCH,
    &BODY,
    &LEAD,
    &BAND_Y,
    &TAGBOX,
    &BAR,
    &MARGIN,
    &TAG_SCALE,
    &TARGET_BELOW,
    &TARGET_ABOVE,
    &END_BOX,
    &JUMPER_BAR_GAP,
    &CABLE_GAP,
    &CABLE_BOX_WIDTH,
    &CABLE_BOX_HEIGHT,
    &CABLE_BOX,
    &CORE_COLOURS,
    &END_DEVICES,
];
