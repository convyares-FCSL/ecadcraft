//! Registry entries: a page's type (page level only)
//! and what the cover, the built-in title block and the report tables look like (standard and project).

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

const GROUP: &str = "Pages";
const G: &[Level] = &[Level::Page];
const SP: &[Level] = &[Level::Standard, Level::Project];
const SWITCH: Kind = Kind::Flag;

const fn toggle(key: &'static str, label: &'static str) -> Entry {
    Entry { key, label, group: "Cover", kind: SWITCH, slot: Slot::new(&crate::defaults::data::DATA), levels: SP, project: ProjectSource::Property }
}

/// The cover's block toggles, standard and project only.
pub static NOTES: Entry = toggle("front.cover.notes", "Notes");
pub static WIRE_COLOURS: Entry = toggle("front.cover.wire_colours", "Wire colours");
pub static SYMBOL_LEGEND: Entry = toggle("front.cover.symbol_legend", "Symbol legend");
pub static REVISIONS: Entry = toggle("front.cover.revisions", "Revisions");
pub static STRUCTURE_TAGS: Entry = toggle("front.cover.structure_tags", "Structure tags");
pub static CUSTOMER_SITE: Entry = toggle("front.cover.customer_site", "Customer and site");
/// The order of the cover's blocks, line by line, with the share each has of its line ([`crate::defaults::cover::Order`]).
pub static COVER_BLOCKS: Entry = look(
    "front.cover.blocks",
    "Order of the cover's blocks",
    "Cover",
    Kind::Parsed { max_chars: 200, parse: |t| crate::defaults::cover::Order::parse(t).is_some() },
);
/// The side of the cover its logo is on.
pub static COVER_LOGO_SIDE: Entry = look("front.cover.logo_side", "Cover logo side", "Cover", Kind::Choice(<LogoSide as ecad_model::Word>::WORDS));

ecad_model::word_enum! {
    /// A side of the cover.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LogoSide {
        Left,
        Right,
    }
}

/// What an empty cover heading is stored as: the cover shows the title alone.
pub const NO_HEADING: &str = "none";

/// The words after the project's title in the cover heading; empty (stored as
/// [`NO_HEADING`]) leaves the title alone.
pub static HEADING: Entry = Entry {
    key: "front.cover.heading",
    label: "Cover heading",
    group: "Cover",

    kind: Kind::Text { max_chars: 64 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// A page's type: a style of catalogue `page`, at page level only (a type is a property of the
/// page, never a project default). The built-in is the Schematic type; a page's resolved type
/// also reads its generated kind ([`crate::styles::page::type_of`]).
pub static PAGE_TYPE: Entry = Entry {
    key: "page.type",
    label: "Page type",
    group: GROUP,

    kind: Kind::Style(&crate::styles::page::CATALOGUE),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: G,
    project: ProjectSource::Property,
};

const fn look(key: &'static str, label: &'static str, group: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group, kind, slot: Slot::new(&crate::defaults::data::DATA), levels: SP, project: ProjectSource::Property }
}

const fn mm(min: f64, max: f64) -> Kind {
    Kind::Length { min, max }
}

/// A size as a multiple of the `Cover` text style's height.
const TIMES: Kind = Kind::Number { min: 0.05, max: 1.0 };

/// The cover's sizes, on A3: they grow and shrink with the sheet.
pub static COVER_LINE: Entry = look("front.cover.line_height", "Cover line height", "Cover", mm(5.0, 10.0));
pub static COVER_GAP: Entry = look("front.cover.block_gap", "Space between cover blocks", "Cover", mm(0.0, 20.0));
pub static COVER_SYMBOL_WIDTH: Entry = look("front.cover.symbol_width", "Cover symbol width", "Cover", mm(5.0, 40.0));
pub static COVER_SYMBOL_HEIGHT: Entry = look("front.cover.symbol_height", "Cover symbol height", "Cover", mm(5.0, 40.0));
pub static COVER_LOGO_WIDTH: Entry = look("front.cover.logo_width", "Cover logo width", "Cover", mm(10.0, 120.0));
pub static COVER_BLOCK_TITLE: Entry = look("front.cover.block_title", "Cover block title size (× cover text)", "Cover", TIMES);
pub static COVER_BODY: Entry = look("front.cover.body", "Cover text size in blocks (× cover text)", "Cover", TIMES);
pub static COVER_COLUMN_HEAD: Entry = look("front.cover.column_head", "Cover column heading size (× cover text)", "Cover", TIMES);
pub static COVER_CUSTOMER: Entry = look("front.cover.customer", "Cover customer line size (× cover text)", "Cover", TIMES);

const TITLE_BLOCK: &str = "Title block";

/// The rows and columns of a title block that takes them from here ([`ecad_model::objects::title_block::TrackSize`]), as the base's does. The
/// block's own height is fixed, so the bottom row takes what the two above it leave; every value in range leaves it room.
pub static TITLE_TOP_ROW: Entry = look("page.title_block.top_row", "Title block top row height", TITLE_BLOCK, mm(12.5, 17.5));
pub static TITLE_MIDDLE_ROW: Entry = look("page.title_block.middle_row", "Title block middle row height", TITLE_BLOCK, mm(7.5, 15.0));
pub static TITLE_DRAWING_COLUMN: Entry = look("page.title_block.drawing_column", "Drawing number column width", TITLE_BLOCK, mm(50.0, 110.0));
pub static TITLE_PROJECT_COLUMN: Entry = look("page.title_block.project_column", "Project column width", TITLE_BLOCK, mm(60.0, 150.0));
pub static TITLE_REV_BOX: Entry = look("page.title_block.rev_box", "Rev box width", TITLE_BLOCK, mm(15.0, 40.0));
pub static TITLE_REVISION_ROWS: Entry =
    look("page.title_block.revision_rows", "Revision rows in the title block", TITLE_BLOCK, Kind::Number { min: 3.0, max: 12.0 });

/// The built-in title block's entries.
pub static TITLE_BLOCK_ENTRIES: &[&Entry] =
    &[&TITLE_TOP_ROW, &TITLE_MIDDLE_ROW, &TITLE_DRAWING_COLUMN, &TITLE_PROJECT_COLUMN, &TITLE_REV_BOX, &TITLE_REVISION_ROWS];

const TABLES: &str = "Report tables";

/// The rows of a report's table, and the weight of its rules (the cover's too).
pub static TABLE_ROW: Entry = look("page.report.row_height", "Table row height", TABLES, mm(3.0, 20.0));
pub static TABLE_HEADER: Entry = look("page.report.header_height", "Table heading height", TABLES, mm(3.0, 30.0));
pub static TABLE_LINE: Entry = look("page.report.line_weight", "Table line weight", TABLES, super::LINE_WEIGHT);

const NETWORK: &str = "Network page";

/// The box of a device on the network page, and the room between two boxes side by side and between two rows.
pub(crate) static NETWORK_BOX_WIDTH: Entry = look("page.network.box_width", "Width of a device's box", NETWORK, mm(35.0, 80.0));
pub(crate) static NETWORK_BOX_HEIGHT: Entry = look("page.network.box_height", "Height of a device's box", NETWORK, mm(21.0, 50.0));
pub(crate) static NETWORK_BOX_GAP: Entry = look("page.network.box_gap", "Room between two boxes", NETWORK, mm(20.0, 80.0));
pub(crate) static NETWORK_ROW_GAP: Entry = look("page.network.row_gap", "Room between two rows of boxes", NETWORK, mm(4.0, 30.0));

/// Every entry of this file.
pub static ENTRIES: &[&Entry] = &[
    &PAGE_TYPE,
    &NOTES,
    &WIRE_COLOURS,
    &SYMBOL_LEGEND,
    &REVISIONS,
    &STRUCTURE_TAGS,
    &CUSTOMER_SITE,
    &HEADING,
    &COVER_LINE,
    &COVER_GAP,
    &COVER_SYMBOL_WIDTH,
    &COVER_SYMBOL_HEIGHT,
    &COVER_LOGO_WIDTH,
    &COVER_BLOCKS,
    &COVER_LOGO_SIDE,
    &COVER_BLOCK_TITLE,
    &COVER_BODY,
    &COVER_COLUMN_HEAD,
    &COVER_CUSTOMER,
    &TITLE_TOP_ROW,
    &TITLE_MIDDLE_ROW,
    &TITLE_DRAWING_COLUMN,
    &TITLE_PROJECT_COLUMN,
    &TITLE_REV_BOX,
    &TITLE_REVISION_ROWS,
    &TABLE_ROW,
    &TABLE_HEADER,
    &TABLE_LINE,
    &NETWORK_BOX_WIDTH,
    &NETWORK_BOX_HEIGHT,
    &NETWORK_BOX_GAP,
    &NETWORK_ROW_GAP,
];
