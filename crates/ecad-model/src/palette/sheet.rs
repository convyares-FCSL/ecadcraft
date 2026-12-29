//! Canvas colours: the white sheet and the dark sheet, two sets of values under the same names
//! ([`SHEETS`]). Whether a meaning prints is data ([`prints`]): ink
//! prints, overlay never does.

use crate::palette::Color;

/// What a mark on the sheet means. Each meaning has a colour on each sheet and a shape
/// ([`crate::palette::marker`]), so none relies on hue alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Meaning {
    /// The paper itself.
    Sheet,
    /// Symbols, text, default wire.
    Ink,
    /// Zone labels, pin labels, references.
    Ink2,
    /// The 5 mm dot grid.
    Grid,
    /// A connection point: hollow ring.
    ConnectionPoint,
    /// A wire end attached to a connection point: solid dot.
    WireEndAttached,
    /// A wire end attached to nothing: hollow square.
    LooseEnd,
    /// Cable slash and cable references.
    Cable,
    /// Error, orphan reference, refused preview.
    Error,
    /// Warning (overlay).
    Warning,
    /// The missing-data warning marker: the one warning that prints.
    MissingData,
    /// Provisional tag or wire number, pending revision.
    Provisional,
    /// A jumper bar.
    JumperBar,
    /// Where a coil or its contacts are drawn.
    Place,
    /// Selection.
    Selection,
    /// Placement preview.
    PlacementPreview,
    /// The agent's last write.
    AgentWrite,
}

impl Meaning {
    /// Every meaning, in declaration order.
    pub const ALL: [Meaning; 17] = [
        Meaning::Sheet,
        Meaning::Ink,
        Meaning::Ink2,
        Meaning::Grid,
        Meaning::ConnectionPoint,
        Meaning::WireEndAttached,
        Meaning::LooseEnd,
        Meaning::Cable,
        Meaning::Error,
        Meaning::Warning,
        Meaning::MissingData,
        Meaning::Provisional,
        Meaning::JumperBar,
        Meaning::Place,
        Meaning::Selection,
        Meaning::PlacementPreview,
        Meaning::AgentWrite,
    ];

    /// The token name in `tokens.md` (`connection_point`).
    pub const fn name(self) -> &'static str {
        match self {
            Meaning::Sheet => "sheet",
            Meaning::Ink => "ink",
            Meaning::Ink2 => "ink_2",
            Meaning::Grid => "grid",
            Meaning::ConnectionPoint => "connection_point",
            Meaning::WireEndAttached => "wire_end_attached",
            Meaning::LooseEnd => "loose_end",
            Meaning::Cable => "cable",
            Meaning::Error => "error",
            Meaning::Warning => "warning",
            Meaning::MissingData => "missing_data",
            Meaning::Provisional => "provisional",
            Meaning::JumperBar => "jumper_bar",
            Meaning::Place => "place",
            Meaning::Selection => "selection",
            Meaning::PlacementPreview => "placement_preview",
            Meaning::AgentWrite => "agent_write",
        }
    }
}

/// Whether marks of this meaning are printed (in ink). The sheet itself prints as white paper,
/// which is not a mark; every overlay meaning (markers, selection, previews, agent) never prints.
///
/// # Example
/// ```
/// use ecad_model::palette::sheet::{prints, Meaning};
/// assert!(prints(Meaning::Ink));
/// assert!(!prints(Meaning::Selection));
/// ```
pub const fn prints(meaning: Meaning) -> bool {
    matches!(
        meaning,
        Meaning::Ink | Meaning::Ink2 | Meaning::Cable | Meaning::Provisional | Meaning::JumperBar | Meaning::Place | Meaning::MissingData
    )
}

/// One sheet's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// Its word in a command (`white`).
    pub word: &'static str,
    /// Whether this is the dark sheet: colour codes draw in their on-dark shade on it. Read this,
    /// never a comparison of colours, so a palette change cannot flip which shade is drawn.
    pub dark: bool,
    pub sheet: Color,
    pub ink: Color,
    pub ink_2: Color,
    pub grid: Color,
    pub connection_point: Color,
    pub wire_end_attached: Color,
    pub loose_end: Color,
    pub cable: Color,
    pub error: Color,
    /// Warnings, the missing-data marker included.
    pub warning: Color,
    pub provisional: Color,
    pub jumper_bar: Color,
    pub place: Color,
    /// The selection colour; its 12 % fill is [`Sheet::selection_fill`].
    pub selection: Color,
    /// The placement preview's colour (the selection colour); its 8 % fill is [`Sheet::preview_fill`].
    pub placement_preview: Color,
    pub agent_write: Color,
}

/// The white sheet: what prints, and what a page is drawn on unless the theme has a page of its own.
pub const PAPER: Sheet = Sheet {
    word: "white",
    dark: false,
    sheet: Color::hex(0xFFFFFF),
    ink: Color::hex(0x16191D),
    ink_2: Color::hex(0x5A616B),
    grid: Color::hex(0xC9CDD4),
    connection_point: Color::hex(0x0A8F94),
    wire_end_attached: Color::hex(0x17A05B),
    loose_end: Color::hex(0x7C8591),
    cable: Color::hex(0x7A3FE0),
    error: Color::hex(0xD7281E),
    warning: Color::hex(0xA86400),
    provisional: Color::hex(0xCF1F7A),
    jumper_bar: Color::hex(0x0A8F94),
    place: Color::hex(0xC81010),
    selection: Color::hex(0x1F6FEB),
    placement_preview: Color::hex(0x1F6FEB),
    agent_write: Color::hex(0x5F8F00),
};

/// The dark sheet.
pub const DARK: Sheet = Sheet {
    word: "dark",
    dark: true,
    sheet: Color::hex(0x141619),
    ink: Color::hex(0xE4E6E9),
    ink_2: Color::hex(0x9299A3),
    grid: Color::hex(0x34383F),
    connection_point: Color::hex(0x45CFD3),
    wire_end_attached: Color::hex(0x55D68B),
    loose_end: Color::hex(0x8B94A1),
    cable: Color::hex(0xB48CFF),
    error: Color::hex(0xFF6B5E),
    warning: Color::hex(0xF2B84B),
    provisional: Color::hex(0xFF7AB8),
    jumper_bar: Color::hex(0x45CFD3),
    place: Color::hex(0xFF6B6B),
    selection: Color::hex(0x5B9BFF),
    placement_preview: Color::hex(0x5B9BFF),
    agent_write: Color::hex(0xB9E34A),
};

/// Every sheet. A theme names the one its pages are shown on.
pub const SHEETS: [&Sheet; 2] = [&PAPER, &DARK];

/// Selection fill opacity, %.
pub const SELECTION_FILL_PERCENT: u8 = 12;
/// Placement preview fill opacity, %.
pub const PREVIEW_FILL_PERCENT: u8 = 8;

impl Sheet {
    /// The sheet called `word` (capitals do not matter).
    pub fn named(word: &str) -> Option<&'static Sheet> {
        SHEETS.into_iter().find(|s| s.word.eq_ignore_ascii_case(word))
    }

    /// The colour of a meaning on this sheet.
    pub const fn color(&self, meaning: Meaning) -> Color {
        match meaning {
            Meaning::Sheet => self.sheet,
            Meaning::Ink => self.ink,
            Meaning::Ink2 => self.ink_2,
            Meaning::Grid => self.grid,
            Meaning::ConnectionPoint => self.connection_point,
            Meaning::WireEndAttached => self.wire_end_attached,
            Meaning::LooseEnd => self.loose_end,
            Meaning::Cable => self.cable,
            Meaning::Error => self.error,
            Meaning::Warning | Meaning::MissingData => self.warning,
            Meaning::Provisional => self.provisional,
            Meaning::JumperBar => self.jumper_bar,
            Meaning::Place => self.place,
            Meaning::Selection => self.selection,
            Meaning::PlacementPreview => self.placement_preview,
            Meaning::AgentWrite => self.agent_write,
        }
    }

    /// The selection's fill: the selection colour at 12 %.
    pub const fn selection_fill(&self) -> Color {
        self.selection.at_percent(SELECTION_FILL_PERCENT)
    }

    /// The placement preview's fill: its colour at 8 %.
    pub const fn preview_fill(&self) -> Color {
        self.placement_preview.at_percent(PREVIEW_FILL_PERCENT)
    }
}
