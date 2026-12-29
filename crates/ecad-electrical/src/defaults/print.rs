//! The print and project defaults: append `pub static` entries and list them in
//! [`ENTRIES`].
//!
//! The tag style's defaults are `pub const` in `ecad_model::naming::tag`, which
//! `ecad-model`'s numbering and merge read without the registry; these entries name them.

use crate::CmdError;
use crate::locations::designations::Aspect;
use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

ecad_model::word_enum! {
    /// How continuation sheets are numbered.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ContinuationNumbers {
        Sequence,
    }
}
ecad_model::word_enum! {
    /// How a missing value is marked on a print.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MissingMark {
        Boxed,
    }
}
ecad_model::word_enum! {
    /// Where a contact table goes when the title block is in the way.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ContactTableFallback {
        RightThenLift,
    }
}
ecad_model::word_enum! {
    /// Whether prints are black or in the wires' colours.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PrintColour {
        Mono,
        Colour,
    }
}

const GROUP: &str = "Print";
/// Standard and project (no command writes these project keys in v0.15).
const SP: &[Level] = &[Level::Standard, Level::Project];

const fn entry(key: &'static str, label: &'static str, kind: Kind) -> Entry {
    entry_at(SP, key, label, kind)
}

const fn entry_at(levels: &'static [Level], key: &'static str, label: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group: GROUP, kind, slot: Slot::new(&crate::defaults::data::DATA), levels, project: ProjectSource::Property }
}

/// How a generated page's continuation sheets are numbered: `sequence` is the
/// trailing digits plus one (`400, 401`), else `N2`, `N3`.
pub static CONTINUATION_NUMBERS: Entry =
    entry("print.continuation_numbers", "Continuation sheet numbers", Kind::Choice(<ContinuationNumbers as ecad_model::Word>::WORDS));

/// How a missing value in a generated table is marked: `boxed` is `?` in a box.
pub static MISSING_MARK: Entry = entry("print.missing_mark", "Missing value mark", Kind::Choice(<MissingMark as ecad_model::Word>::WORDS));

/// `ecad.missing-box`: how far the box round a missing value is inset into its cell.
pub static MISSING_BOX_INSET: Entry = entry("print.missing_box_inset", "Missing value box inset", Kind::Length { min: 0.0, max: 2.0 });

/// Where an automatic contact table goes when it would meet the title block:
/// right of its head, else lifted.
pub static CONTACT_TABLE_FALLBACK: Entry =
    entry("print.contact_table_fallback", "Contact table clear of the title block", Kind::Choice(<ContactTableFallback as ecad_model::Word>::WORDS));

/// The room kept between an automatic contact table and the title block's top line.
pub static CONTACT_TABLE_CLEARANCE: Entry =
    entry("print.contact_table_clearance", "Contact table gap above the title block", Kind::Length { min: 0.0, max: 20.0 });

/// Whether contact tables print their contacts' descriptions (a switching device may say otherwise).
pub static CONTACT_TABLE_DESCRIPTIONS: Entry = entry(
    "print.contact_table_descriptions",
    "Contact table descriptions",
    Kind::Choice(<ecad_model::objects::devices::TableDescriptions as ecad_model::Word>::WORDS),
);

/// Which contacts contact tables list (a switching device may say otherwise).
pub static CONTACT_TABLE_ROWS: Entry =
    entry("print.contact_table_rows", "Contact table rows", Kind::Choice(<ecad_model::objects::devices::TableRows as ecad_model::Word>::WORDS));

/// The most sheets one file of a printed book holds; 0: the whole book is one file.
pub static SHEETS_PER_FILE: Entry =
    entry("print.sheets_per_file", "Sheets in one PDF, 0 for the whole book", Kind::Number { min: 0.0, max: 100_000.0 });

/// The most sheets one file of a printed book of `doc` holds; none: the whole book is one file ([`SHEETS_PER_FILE`]).
pub fn sheets_per_file(doc: &ecad_model::Document) -> Option<usize> {
    let n = ecad_model::registry::resolve(doc, &SHEETS_PER_FILE, ecad_model::registry::Scope::project()).number();
    (n >= 1.0).then_some(n as usize)
}

/// An entry only the project sets: Publish is where a person sets it, so no standard holds it.
const fn in_publish(key: &'static str, label: &'static str, kind: Kind) -> Entry {
    entry_at(&[Level::Project], key, label, kind)
}

/// Whether a page that is not released carries [`DRAFT_TEXT`] across it, light and under the drawing.
pub static DRAFT: Entry = in_publish("print.draft", "Watermark on pages not released", Kind::Flag);

/// What the watermark says.
pub static DRAFT_TEXT: Entry = in_publish("print.draft_text", "Watermark text", Kind::Text { max_chars: 40 });

/// Whether every page says in its foot which day it was printed.
pub static PRINT_DATE: Entry = in_publish("print.date", "Print date in the footer", Kind::Flag);

/// What is set in Release, Publish and nowhere in Settings.
pub static IN_PUBLISH: &[&Entry] = &[&DRAFT, &DRAFT_TEXT, &PRINT_DATE];

/// Whether pages show only the clouds of this revision, or every revision's ([`crate::releases::clouds`]).
pub static CURRENT_CLOUDS: Entry = entry("print.current_clouds", "Only this revision's clouds", Kind::Flag);

/// What pages carry beside the drawing: as the project says, or an output set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Marks {
    /// Pages not released have [`DRAFT_TEXT`] across them.
    pub watermark: bool,
    /// Pages say the day they were printed.
    pub print_date: bool,
}

impl Marks {
    /// As `doc`'s own pages have them.
    pub fn of_project(doc: &ecad_model::Document) -> Marks {
        let on = |e| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).flag();
        Marks { watermark: on(&DRAFT), print_date: on(&PRINT_DATE) }
    }

    /// As an output set's pages have them.
    pub fn of_set(set: &ecad_model::objects::output_set::OutputSettings) -> Marks {
        Marks { watermark: set.watermark, print_date: set.print_date }
    }
}

/// The words of `doc`'s watermark.
pub(crate) fn draft_text(doc: &ecad_model::Document) -> String {
    use crate::language::{Language, Prints as _};
    Language::of(doc).own(doc, &DRAFT_TEXT)
}

/// Tags are written with a leading `-`.
pub static TAG_DASH: Entry = Entry {
    key: ecad_model::naming::tag::DASH_KEY,
    label: "Leading - on tags",
    group: "Tags",

    kind: Kind::Choice(ecad_model::naming::tag::DASH_WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// Tags are written in upper case, or as typed.
pub static TAG_CASE: Entry = Entry {
    key: ecad_model::naming::tag::CASE_KEY,
    label: "Tag case",
    group: "Tags",

    kind: Kind::Choice(ecad_model::naming::tag::CASE_WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// What prints between a sub-part's parent tag and its own name (`-B07 X01`): the word `space`, or 1 to 3
/// characters that are not letters, digits, spaces, dots, colons or commas (`/`, `-`).
pub static SUB_SEPARATOR: Entry = Entry {
    key: SUB_SEPARATOR_KEY,
    label: "Separator between a device and its sub-part",
    group: "Tags",

    kind: Kind::Parsed { max_chars: 5, parse: sub_separator_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

ecad_model::word_enum! {
    /// What a symbol prints of its device's designation.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum TagForm {
        /// The tag alone, with the function and the location as texts of their own.
        #[default]
        Tag,
        /// The function, the location and the tag in one (`=TRF+CP1-K11`).
        Full,
    }
}

/// What a symbol prints of its device's designation ([`TagForm`]).
pub static TAG_FORM: Entry = Entry {
    key: "tags.form",
    label: "Tag at a symbol",
    group: "Tags",

    kind: Kind::Choice(<TagForm as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

ecad_model::word_enum! {
    /// How a symbol's tag shows its location or its function where the symbol's box or page says otherwise: the whole
    /// designation (`+SITE+ROOM+CP1-K01`), the last level alone (`+CP1-K01`), or not at all (`-K01`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum OnTag {
        #[default]
        Full,
        Local,
        None,
    }
}

/// How a symbol's tag shows its location ([`OnTag`]).
pub static TAG_LOCATION: Entry = Entry {
    key: "tags.location",
    label: "Location on the drawing's tags",
    group: "Tags",

    kind: Kind::Choice(<OnTag as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// How a symbol's tag shows its function ([`OnTag`]).
pub static TAG_FUNCTION: Entry = Entry {
    key: "tags.function",
    label: "Function on the drawing's tags",
    group: "Tags",

    kind: Kind::Choice(<OnTag as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// How the tags of `doc` show aspect `a`.
pub(crate) fn on_tag(doc: &ecad_model::Document, a: Aspect) -> OnTag {
    let entry = match a {
        Aspect::Location => &TAG_LOCATION,
        Aspect::Function => &TAG_FUNCTION,
    };
    ecad_model::registry::resolve(doc, entry, ecad_model::registry::Scope::project()).choice().unwrap_or_default()
}

/// What the labels of the location boxes show ([`ecad_model::objects::aid::BoxShows`]), where a box does not say its own.
pub static BOX_SHOWS: Entry = Entry {
    key: "tags.box_shows",
    label: "Location boxes show",
    group: "Tags",

    kind: Kind::Choice(<ecad_model::objects::aid::BoxShows as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// What the location boxes of `doc` that do not say their own show.
pub(crate) fn box_shows(doc: &ecad_model::Document) -> ecad_model::objects::aid::BoxShows {
    ecad_model::registry::resolve(doc, &BOX_SHOWS, ecad_model::registry::Scope::project()).choice().unwrap_or_default()
}

/// The key of [`SUB_SEPARATOR`].
pub const SUB_SEPARATOR_KEY: &str = "tags.sub.separator";
/// The stored word for a space separator.
pub const SPACE: &str = "space";

fn sub_separator_ok(t: &str) -> bool {
    let n = t.chars().count();
    t == SPACE
        || ((1..=3).contains(&n) && !t.chars().any(|c| c.is_alphanumeric() || c.is_whitespace() || c.is_control() || matches!(c, '.' | ':' | ',')))
}

/// The separator a sub-part prints with in `doc`: [`SUB_SEPARATOR`] with `space` read as one space.
pub fn sub_separator(doc: &ecad_model::Document) -> String {
    let t = ecad_model::registry::resolve(doc, &SUB_SEPARATOR, ecad_model::registry::Scope::project()).text();
    if t == SPACE || !sub_separator_ok(&t) { " ".to_string() } else { t }
}

/// The revision table's columns: `field[:Header][@width], …`, widths in
/// millimetres on A3; Description takes the rest.
pub static REVISION_COLUMNS: Entry = Entry {
    key: crate::releases::revisions::COLUMNS_KEY,
    label: "Revision columns",
    group: "Revisions",

    kind: Kind::Parsed { max_chars: crate::releases::revisions::MAX_COLUMNS_CHARS, parse: crate::releases::revisions::columns_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The revisions page's own columns, written as [`REVISION_COLUMNS`]; `same` (the built-in) uses the
/// title block's.
pub static REVISION_PAGE_COLUMNS: Entry = Entry {
    key: crate::releases::revisions::PAGE_COLUMNS_KEY,
    label: "Revisions page columns",
    group: "Revisions",

    kind: Kind::Parsed { max_chars: crate::releases::revisions::MAX_COLUMNS_CHARS, parse: crate::releases::revisions::page_columns_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The width of a custom revision column that does not give one.
pub static REVISION_CUSTOM_WIDTH: Entry = Entry {
    key: "revisions.custom_width",
    label: "Custom revision column width",
    group: "Revisions",

    kind: Kind::Length { min: crate::releases::revisions::MIN_WIDTH_MM, max: crate::releases::revisions::MAX_WIDTH_MM },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// How the title block marks changes since the newest issue.
pub static REVISION_PENDING: Entry = Entry {
    key: crate::releases::revisions::PENDING_KEY,
    label: "Pending changes marker",
    group: "Revisions",

    kind: Kind::Choice(<crate::releases::revisions::PendingStyle as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The project's tag style: its padding, and the dash and case resolved through
/// this registry ([`TAG_DASH`], [`TAG_CASE`]). The same as `ecad_model::naming::tag::Style::of`, which
/// `ecad-model` reads without the registry (a test keeps them equal).
pub fn tag_style(doc: &ecad_model::Document) -> ecad_model::naming::tag::Style {
    use ecad_model::naming::tag::{Case, MAX_PADDING, Style};
    use ecad_model::naming::words::Word;
    let word = |e: &Entry| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).word();
    Style {
        padding: doc.settings().tag_padding().min(MAX_PADDING),
        dash: ecad_model::naming::words::flag(word(&TAG_DASH)).unwrap_or(true),
        case: Case::parse(word(&TAG_CASE)).unwrap_or_default(),
    }
}

/// Whether prints are `mono` (black, with the colour code in the wire
/// label; the built-in default) or `colour` (wires in their colours, two-colour wires with the
/// second colour's dashes, everything else in ink). A print command's own `colour` wins.
pub static COLOUR: Entry = Entry {
    key: "print.colour",
    label: "Print colour",
    group: GROUP,

    kind: Kind::Choice(<PrintColour as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// Whether `doc` prints mono ([`COLOUR`] is `mono`, the default).
pub fn mono(doc: &ecad_model::Document) -> bool {
    ecad_model::registry::resolve(doc, &COLOUR, ecad_model::registry::Scope::project()).choice::<PrintColour>() != Some(PrintColour::Colour)
}

/// A print colour as a call names it: mono, or colour (also `color` and `screen`).
impl crate::commands::input::Words for PrintColour {
    const WORDS: &'static [&'static str] = <PrintColour as ecad_model::Word>::WORDS;

    fn read(text: &str) -> Option<PrintColour> {
        match text.trim().to_ascii_lowercase().as_str() {
            "mono" => Some(PrintColour::Mono),
            "colour" | "color" | "screen" => Some(PrintColour::Colour),
            _ => None,
        }
    }
}

/// A print command's `colour` parameter, or the project's [`COLOUR`] when it gives none: whether
/// to print mono.
///
/// # Errors
/// A value that is not a print colour, in words.
pub fn mono_param(doc: &ecad_model::Document, params: &serde_json::Value) -> Result<bool, CmdError> {
    match params.get("colour") {
        None | Some(serde_json::Value::Null) => Ok(mono(doc)),
        Some(v) => v
            .as_str()
            .and_then(<PrintColour as crate::commands::input::Words>::read)
            .map(|c| mono_of(doc, Some(c)))
            .ok_or(CmdError::input(COLOUR_WORDS)),
    }
}

/// The refusal of a `colour` that is not a print colour.
pub const COLOUR_WORDS: &str = "`colour` is \"mono\" (black, the colour code in the wire label) or \"colour\" (wire colours)";

/// Whether to print mono: as `colour` says, else as the project's [`COLOUR`] says.
pub fn mono_of(doc: &ecad_model::Document, colour: Option<PrintColour>) -> bool {
    colour.map_or_else(|| mono(doc), |c| c == PrintColour::Mono)
}

ecad_model::word_enum! {
    /// How a printed date reads: `iso` YYYY-MM-DD, `dmy` DD/MM/YYYY, `mdy` MM/DD/YYYY.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum DateFormat {
        #[default]
        Iso,
        Dmy,
        Mdy,
    }
}

/// How every printed date reads ([`DateFormat`]): the revisions page, the contents and the title block.
pub static DATE_FORMAT: Entry = Entry {
    key: "print.date_format",
    label: "Printed dates",
    group: "Print",

    kind: Kind::Choice(<DateFormat as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `text` (a `YYYY-MM-DD` date) as the project prints dates ([`DATE_FORMAT`]); any other text as it is.
pub fn date_text(doc: &ecad_model::Document, text: &str) -> String {
    let Ok(d) = chrono::NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d") else { return text.to_string() };
    let f: DateFormat = ecad_model::registry::resolve(doc, &DATE_FORMAT, ecad_model::registry::Scope::project()).choice().unwrap_or_default();
    match f {
        DateFormat::Iso => d.format("%Y-%m-%d").to_string(),
        DateFormat::Dmy => d.format("%d/%m/%Y").to_string(),
        DateFormat::Mdy => d.format("%m/%d/%Y").to_string(),
    }
}

ecad_model::word_enum! {
    /// Which revision the revisions page lists first.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum RevisionOrder {
        #[default]
        Newest,
        Oldest,
    }
}

/// Which revision the revisions page lists first ([`RevisionOrder`]).
pub static REVISION_ORDER: Entry = Entry {
    key: "revisions.page.order",
    label: "Revisions page order",
    group: "Revisions",

    kind: Kind::Choice(<RevisionOrder as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// The project's [`REVISION_ORDER`].
pub fn revision_order(doc: &ecad_model::Document) -> RevisionOrder {
    ecad_model::registry::resolve(doc, &REVISION_ORDER, ecad_model::registry::Scope::project()).choice().unwrap_or_default()
}

/// Every entry of this file, in the order `defaults` lists them.
pub static ENTRIES: &[&Entry] = &[
    &TAG_DASH,
    &TAG_CASE,
    &SUB_SEPARATOR,
    &TAG_LOCATION,
    &TAG_FUNCTION,
    &BOX_SHOWS,
    &TAG_FORM,
    &REVISION_COLUMNS,
    &REVISION_PAGE_COLUMNS,
    &REVISION_CUSTOM_WIDTH,
    &REVISION_PENDING,
    &REVISION_ORDER,
    &DATE_FORMAT,
    &crate::language::LANGUAGE,
    &CONTINUATION_NUMBERS,
    &MISSING_MARK,
    &MISSING_BOX_INSET,
    &CONTACT_TABLE_FALLBACK,
    &CONTACT_TABLE_CLEARANCE,
    &CONTACT_TABLE_DESCRIPTIONS,
    &CONTACT_TABLE_ROWS,
    &COLOUR,
    &SHEETS_PER_FILE,
    &DRAFT,
    &DRAFT_TEXT,
    &PRINT_DATE,
    &CURRENT_CLOUDS,
];
