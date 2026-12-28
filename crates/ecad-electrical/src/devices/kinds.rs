//! The kinds of object a person can point at on a page: what
//! the wheel and the action table are keyed by. Shared by the engine's hover (`interact::kind`)
//! and the app's action table.

/// The kinds of thing a wheel is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ObjectKind {
    /// A device's symbol (a tagged or untagged component, not a terminal strip).
    Device,
    /// A drawing aid: a continuation arrow or a location box.
    Aid,
    /// The dashed line that links symbols of one device.
    SymbolLink,
    /// A wire, away from its ends.
    Wire,
    /// A wire's end (attached or loose).
    WireEnd,
    /// A terminal of a terminal strip (the DIN-rail device), or a jumper bar's line on the strip.
    TerminalBlock,
    /// A cable's slash or fan.
    Cable,
    /// A text: a device's tag, a wire's label, or free text.
    Text,
    /// A cable reference end or a device cross-reference.
    Reference,
    /// The page where nothing is under the cursor.
    EmptyPage,
    /// A page's row in the Pages tab.
    PageRow,
    /// More than one object selected, or plain drawn geometry.
    Mixed,
    /// A device's footprint on a panel layout page.
    Footprint,
    /// A rail, trunking run, cut-out or dimension on a panel layout page.
    PanelItem,
    /// An enclosure: the outline, caption or overall size of its plate or door on a panel layout page.
    Enclosure,
}

impl ObjectKind {
    pub const ALL: [ObjectKind; 15] = [
        ObjectKind::Device,
        ObjectKind::Aid,
        ObjectKind::SymbolLink,
        ObjectKind::Wire,
        ObjectKind::WireEnd,
        ObjectKind::TerminalBlock,
        ObjectKind::Cable,
        ObjectKind::Text,
        ObjectKind::Reference,
        ObjectKind::EmptyPage,
        ObjectKind::PageRow,
        ObjectKind::Mixed,
        ObjectKind::Footprint,
        ObjectKind::PanelItem,
        ObjectKind::Enclosure,
    ];

    /// Its name in words.
    pub const fn words(self) -> &'static str {
        match self {
            ObjectKind::Device => "device",
            ObjectKind::Aid => "drawing aid",
            ObjectKind::SymbolLink => "symbol link",
            ObjectKind::Wire => "wire",
            ObjectKind::WireEnd => "wire end",
            ObjectKind::TerminalBlock => "terminal_block",
            ObjectKind::Cable => "cable",
            ObjectKind::Text => "text",
            ObjectKind::Reference => "reference",
            ObjectKind::EmptyPage => "page",
            ObjectKind::PageRow => "page row",
            ObjectKind::Mixed => "selection",
            ObjectKind::Footprint => "footprint",
            ObjectKind::PanelItem => "panel item",
            ObjectKind::Enclosure => "enclosure",
        }
    }
}
