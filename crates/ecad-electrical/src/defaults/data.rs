//! The electrical rules' built-in values: read from the libraries in the program ([`VALUES`]), through [`DATA`] (the loader is
//! [`ecad_model::registry::data`]).

use ecad_model::registry::Entry;
use ecad_model::registry::data::{DataSet, Values};

use crate::defaults::{
    bom, connectors, continuations, lines, pages, panel, plc, power, print, rating, settings, strip_pages, styles, symbols, terminal_blocks, text,
    unlisted, wires,
};

/// The default values of the libraries in the program: ISO, then the base it stands on. Every set of entries reads these.
pub static VALUES: Values = Values::new(ecad_iso::values);

/// The values that symbols and terminal types say of themselves: tag letters, and the names of levels and the descriptions of terminals.
static OF_THINGS: Values =
    Values::new(|| vec![("the terminal types of library/iso", terminal_blocks::of_types()), ("the symbols of library/iso", symbols::letters())]);

/// Every area's entries: one line per area, so an area added adds one line.
#[rustfmt::skip]
pub static LISTS: &[&[&Entry]] = &[
    text::ENTRIES,
    wires::ENTRIES,
    print::ENTRIES,
    symbols::ENTRIES,
    terminal_blocks::ENTRIES,
    connectors::ENTRIES,
    strip_pages::ENTRIES,
    bom::ENTRIES,
    styles::ENTRIES,
    symbols::BUILDER_ENTRIES,
    continuations::ENTRIES,
    plc::ENTRIES,
    pages::ENTRIES,
    rating::ENTRIES,
    rating::TEMPLATE_ENTRIES,
    rating::SINGLE_LINE_ENTRIES,
    power::ENTRIES,
    settings::ENTRIES,
    panel::ENTRIES,
    lines::ENTRIES,
];

/// The electrical rules' data set: the values of the entries of [`LISTS`] and of the style catalogues. Those of
/// [`unlisted`] are in no list.
pub static DATA: DataSet = DataSet::new(&VALUES, LISTS, unlisted::ENTRIES, crate::styles::CATALOGUES).with_later(&OF_THINGS);
