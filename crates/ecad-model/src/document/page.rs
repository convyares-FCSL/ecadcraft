//! What a page is: its kind and its title.
//!
//! # Semantics
//! - [`PageKind`] says what a page is: a drawn page, or a page whose content ECAD generates from the
//!   project ([`GenKind`]). It is set when the page is made and never inferred from its title,
//!   type or contents.
//! - A page's look (its page type, sheet, frame, title block) is separate: the page type is a
//!   style reference ([`crate::Page::page_type`]). A panel layout page ([`PageKind::PanelLayout`])
//!   names its enclosure and its scale; its page type follows from the kind (`panel`).
//!
//! This module excludes how a generated page is drawn and paginated (ecad-electrical's
//! `generated`).
#![deny(clippy::wildcard_enum_match_arm)]

use serde::{Deserialize, Serialize};

use crate::naming::id::{DeviceId, EnclosureId, ReportId};
use crate::naming::text::Text;
use crate::objects::panel::{PanelView, Scale};

/// The old page property naming a terminal plan's one strip; now [`PageKind::TerminalStrip`]
/// (a reserved key).
pub(crate) const STRIP_KEY: &str = "strip";

/// Most characters of a page title.
pub const MAX_PAGE_TITLE: usize = 200;

/// A page's title: one line of 1 to [`MAX_PAGE_TITLE`] characters.
pub type PageTitle = Text<MAX_PAGE_TITLE>;

crate::word_enum! {
    /// What a generated page shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum GenKind {
        Cover,
        Contents,
        Revisions,
        #[strum(serialize = "bom-location")]
        BomLocation,
        /// The terminal plan of every strip (one strip's is [`PageKind::TerminalStrip`]).
        TerminalBlocks,
        /// The cable schedule.
        Cables,
        /// The node overview, before the I/O list.
        #[strum(serialize = "plcnodes")]
        PlcNodes,
        /// The I/O list.
        #[strum(serialize = "iolist")]
        IoList,
        /// The I/O test sheet: each channel with a box to tick and a place to sign.
        #[strum(serialize = "iotest")]
        IoTest,
        /// The network page: each network's devices and the cables between their ports.
        Network,
        /// The cable types used: manufacturer, part number, used length and number of cables per type.
        #[strum(serialize = "cable-types")]
        CableTypes,
        /// Every fuse, a bank's outputs one by one, with what each supplies.
        Fuses,
        /// A report ([`PageKind::Report`], which names it).
        Report,
        /// The wire types used: manufacturer, part number, size, colour, number of wires and length per type.
        #[strum(serialize = "wire-types")]
        WireTypes,
    }
}

impl GenKind {
    /// Whether its content comes from the report models (built for it on first show).
    pub fn needs_reports(self) -> bool {
        match self {
            GenKind::BomLocation
            | GenKind::TerminalBlocks
            | GenKind::Cables
            | GenKind::PlcNodes
            | GenKind::IoList
            | GenKind::IoTest
            | GenKind::Network
            | GenKind::CableTypes
            | GenKind::Fuses
            | GenKind::Report
            | GenKind::WireTypes => true,
            GenKind::Cover | GenKind::Contents | GenKind::Revisions => false,
        }
    }

    /// Whether it belongs to the front matter (the Front sheet page type); every other kind is a
    /// report's.
    pub(crate) fn is_front(self) -> bool {
        match self {
            GenKind::Cover | GenKind::Contents | GenKind::Revisions => true,
            GenKind::BomLocation
            | GenKind::TerminalBlocks
            | GenKind::Cables
            | GenKind::PlcNodes
            | GenKind::IoList
            | GenKind::IoTest
            | GenKind::Network
            | GenKind::CableTypes
            | GenKind::Fuses
            | GenKind::Report
            | GenKind::WireTypes => false,
        }
    }

    /// The default title of a new page of this kind.
    pub fn title(self) -> &'static str {
        match self {
            GenKind::Cover => "Cover",
            GenKind::Contents => "Contents",
            // A new revisions page is the Revision history.
            GenKind::Revisions => "Revision history",
            GenKind::BomLocation => "BOM by location",
            GenKind::TerminalBlocks => "Terminal plan",
            GenKind::Cables => "Cable schedule",
            GenKind::PlcNodes => "PLC nodes",
            GenKind::IoList => "I/O list",
            GenKind::IoTest => "I/O test sheet",
            GenKind::Network => "Network",
            GenKind::CableTypes => "Cable types",
            GenKind::Fuses => "Fuses",
            GenKind::Report => "Report",
            GenKind::WireTypes => "Wire types",
        }
    }
}

/// What a page is: where its content comes from. How it looks and which rules it follows is its page type
/// ([`super::sheet::page_type_of`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PageKind {
    /// A page a person draws on.
    #[default]
    Drawn,
    /// A page whose content ECAD draws from the project; nothing drawn on it is stored.
    /// `Generated(GenKind::Terminals)` is a real page: the terminal plan of every strip in the
    /// project, one after another; a plan of one strip is [`PageKind::TerminalStrip`].
    Generated(GenKind),
    /// The terminal plan of one terminal strip: a generated
    /// [`GenKind::TerminalBlocks`] page that shows only `strip`.
    TerminalStrip { strip: DeviceId },
    /// One report ([`crate::objects::report`]): a generated [`GenKind::Report`] page. Its columns and rows are the report's,
    /// so two pages of one report show the same.
    Report { report: ReportId },
    /// The panel layout of one enclosure: its `view` (plate and door, whole, unless it says otherwise) at `scale`.
    /// Positions on it are face millimetres, so a new scale or view moves nothing stored. An enclosure may have
    /// several pages: its overview and detail views.
    PanelLayout {
        enclosure: EnclosureId,
        scale: Scale,
        #[serde(default, skip_serializing_if = "PanelView::is_default")]
        view: PanelView,
    },
}

impl PageKind {
    /// A generated page of kind `what` showing everything.
    pub fn generated(what: GenKind) -> PageKind {
        PageKind::Generated(what)
    }

    /// What it generates, if it is generated: a one-strip terminal plan is a
    /// [`GenKind::TerminalBlocks`] page.
    pub fn generated_kind(self) -> Option<GenKind> {
        match self {
            PageKind::Generated(what) => Some(what),
            PageKind::TerminalStrip { .. } => Some(GenKind::TerminalBlocks),
            PageKind::Report { .. } => Some(GenKind::Report),
            PageKind::Drawn | PageKind::PanelLayout { .. } => None,
        }
    }

    /// Its name on screen.
    pub fn name(self) -> &'static str {
        match self {
            PageKind::Drawn => "Drawn",
            PageKind::PanelLayout { .. } => "Panel layout",
            PageKind::Generated(what) => what.title(),
            PageKind::TerminalStrip { .. } => GenKind::TerminalBlocks.title(),
            PageKind::Report { .. } => GenKind::Report.title(),
        }
    }

    /// The one strip a terminal plan shows, if it is a one-strip plan.
    pub fn strip(self) -> Option<DeviceId> {
        match self {
            PageKind::TerminalStrip { strip } => Some(strip),
            PageKind::Generated(_) | PageKind::Report { .. } | PageKind::Drawn | PageKind::PanelLayout { .. } => None,
        }
    }

    /// The report it shows, if it shows one.
    pub fn report(self) -> Option<ReportId> {
        match self {
            PageKind::Report { report } => Some(report),
            PageKind::Generated(_) | PageKind::TerminalStrip { .. } | PageKind::Drawn | PageKind::PanelLayout { .. } => None,
        }
    }

    /// The enclosure a panel layout page shows, if it is one.
    pub fn enclosure(self) -> Option<EnclosureId> {
        match self {
            PageKind::PanelLayout { enclosure, .. } => Some(enclosure),
            PageKind::Drawn | PageKind::Generated(_) | PageKind::TerminalStrip { .. } | PageKind::Report { .. } => None,
        }
    }

    /// Whether `other` is the same kind of page: equal, except that a panel layout page's scale and view and
    /// the report a report page shows may differ (a `ModifyPage` may change only those).
    pub fn same_kind(self, other: PageKind) -> bool {
        match (self, other) {
            (PageKind::PanelLayout { enclosure: a, .. }, PageKind::PanelLayout { enclosure: b, .. }) => a == b,
            (PageKind::Report { .. }, PageKind::Report { .. }) => true,
            (a, b) => a == b,
        }
    }

    /// Whether it is a drawn page (left out of records: the default).
    pub fn is_drawn(&self) -> bool {
        *self == PageKind::Drawn
    }
}
