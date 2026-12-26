//! Output sets: what each reader of the book gets (the workshop, the customer, the site), kept with the project.
//!
//! # Semantics
//! - An [`OutputSet`] has [`OutputSettings`] (its name, PDF or DXF, colour, weights, watermark, print date, the layers it leaves out and
//!   whether a release writes it) and the pages it leaves out. A page it says nothing of is in it, so a new page is in every
//!   set until a person takes it out.
//! - A page is left out as a whole, or by the sheets of a report ([`LeftOut`]): a report left out whole stays out when it
//!   grows by a sheet. A mark on a page since removed says nothing, and holds again when the page comes back.
//! - The sets are kept in `Document.output_sets`. `CreateOutputSet` and `DeleteOutputSet` record a whole set,
//!   `ModifyOutputSet` its settings and `SetOutputPage` one page of it, so ticking a page records that page alone.
//! - Nothing drawn depends on them: a set changed is no change to the drawings.
//!
//! This module excludes printing, and the whole book, which is no set.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::naming::id::{OutputSetId, PageId};
use crate::naming::text::Text;

/// An output set's name.
pub type OutputSetName = Text<40>;

crate::word_enum! {
    /// The kind of file an output set is written as.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum OutputFormat {
        /// One book.
        #[default]
        Pdf,
        /// One drawing for each sheet.
        Dxf,
    }
}

crate::word_enum! {
    /// The DXF version written.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum DxfVersion {
        /// DXF 2000 (AC1015): read by the oldest programs; text in one code page, other characters as `\U+` escapes.
        #[strum(serialize = "2000")]
        V2000,
        /// DXF 2004 (AC1018); text in one code page, other characters as `\U+` escapes.
        #[strum(serialize = "2004")]
        V2004,
        /// DXF 2007 (AC1021): the first with UTF-8 text.
        #[strum(serialize = "2007")]
        V2007,
        /// DXF 2010 (AC1024).
        #[strum(serialize = "2010")]
        V2010,
        /// DXF 2013 (AC1027).
        #[strum(serialize = "2013")]
        V2013,
        /// DXF 2018 (AC1032), the default.
        #[default]
        #[strum(serialize = "2018")]
        V2018,
    }
}

crate::word_enum! {
    /// Something drawn on the pages that an output set may leave out.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum PrintLayer {
        /// The numbers, sizes and colours beside the wires.
        WireLabels,
        /// The boxes round what is in one location, with their names.
        LocationBoxes,
        /// The dashed lines that join the symbols of one device.
        LinkLines,
        /// The labels on panel layouts.
        PanelLabels,
    }
}

/// How an output set is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ecad_merge_derive::Merge3)]
#[serde(deny_unknown_fields)]
pub struct OutputSettings {
    pub name: OutputSetName,
    pub format: OutputFormat,
    #[merge(label = "DXF version")]
    pub dxf_version: DxfVersion,
    /// Symbols as plain shapes in a DXF, else as blocks.
    #[merge(label = "exploded symbols")]
    pub explode: bool,
    /// Everything in black, else wires and texts in their colours.
    #[merge(label = "black")]
    pub black: bool,
    /// Lines in their weights, else all thin.
    #[merge(label = "line weights")]
    pub line_weights: bool,
    /// Sheet text in the regular face, else semi-bold as on screen.
    #[merge(label = "regular text")]
    pub regular_text: bool,
    /// Pages not released carry the project's watermark text.
    pub watermark: bool,
    /// Every page says in its foot which day it was printed.
    #[merge(label = "print date")]
    pub print_date: bool,
    /// What its pages are drawn without; left out while there is none.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    #[merge(with = crate::merge::output_set::layers)]
    pub without: BTreeSet<PrintLayer>,
    /// A release writes it beside the book.
    #[merge(label = "in a release")]
    pub release: bool,
}

/// What of a page an output set leaves out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeftOut {
    /// All of it, however many sheets it has.
    Page,
    /// These sheets of a report, counted from 0.
    Sheets(BTreeSet<u32>),
}

/// One output set of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputSet {
    pub settings: OutputSettings,
    /// The pages it leaves out; left out while it has them all.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub left_out: BTreeMap<PageId, LeftOut>,
}

/// The project's output sets.
pub type OutputSets = BTreeMap<OutputSetId, OutputSet>;

impl OutputSet {
    /// Whether sheet `sheet` (from 0) of `page` is in the set.
    pub fn has(&self, page: PageId, sheet: usize) -> bool {
        match self.left_out.get(&page) {
            None => true,
            Some(LeftOut::Page) => false,
            Some(LeftOut::Sheets(s)) => !u32::try_from(sheet).is_ok_and(|n| s.contains(&n)),
        }
    }
}
