//! The look's built-in values: read from the libraries in the program, as the electrical rules' are ([`VALUES`]), through [`DATA`] (the
//! loader is [`ecad_model::registry::data`]).

use ecad_electrical::defaults::data::VALUES;
use ecad_model::registry::Entry;
use ecad_model::registry::data::DataSet;

use crate::defaults::{styles, text};

/// Every area's entries: one line per area.
#[rustfmt::skip]
pub static LISTS: &[&[&Entry]] = &[
    text::ENTRIES,
    styles::ENTRIES,
];

/// The look's data set: the values of the entries of [`LISTS`], the wire label height (the
/// project field of the `wire_label` text style, not listed in the registry) and the look's style
/// catalogues.
pub static DATA: DataSet = DataSet::new(&VALUES, LISTS, &[&text::WIRE_LABEL_HEIGHT], crate::catalogues::CATALOGUES);
