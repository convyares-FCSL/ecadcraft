//! Terminals' tabs: Strips, Terminal list and Connectors.

use super::lists::{DATA, DELETE_ROW, DUPLICATE_ROW, GO_TO, LABELS, REPORT_GROUP, REPORT_UPDATE, SHOW, SHOW_COLUMNS};
use super::*;
use crate::commands::reach::Reach;

/// What a Terminals ribbon button does, on the strip and the terminal picked in the tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsRun {
    /// A new strip, with one spare position.
    New,
    /// Renumber the picked strip's terminals.
    Renumber,
    /// A spare position after the picked terminal.
    Insert,
    MoveUp,
    MoveDown,
    /// The picked terminals' wires change clamps, top to bottom.
    Swap,
    /// The picked level becomes a terminal of its own, and a fuse terminal a device.
    Promote,
    /// The picked terminal becomes a level of the one before it.
    Demote,
    /// Join the picked terminals with a jumper bar.
    JumperBar,
    /// Take off the jumper bar on the picked terminals.
    RemoveJumperBar,
    /// Paste terminals, a row each, from the clipboard.
    Paste,
    /// Place the end stops, end plates and partitions the picked strips' rule asks for.
    PlaceByRule,
    /// Open the accessory menu for the picked terminal and its strip.
    Accessory,
    /// Open the list of fuse terminals that are devices of their own: the one chosen becomes a terminal of the picked strip.
    ToPosition,
}

impl TerminalsRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::Command;
        match self {
            TerminalsRun::New => Command("stripnew"),
            TerminalsRun::Renumber => Command("renumber"),
            TerminalsRun::Insert | TerminalsRun::MoveUp | TerminalsRun::MoveDown | TerminalsRun::Swap => Command("stripposition"),
            TerminalsRun::Promote | TerminalsRun::Demote => Command("stripposition"),
            TerminalsRun::JumperBar | TerminalsRun::RemoveJumperBar => Command("jumperbar"),
            TerminalsRun::Accessory => Command("accessory"),
            TerminalsRun::Paste => Command("strippaste"),
            TerminalsRun::PlaceByRule => Command("placebyrule"),
            TerminalsRun::ToPosition => Command("toposition"),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    match tab {
        Tab::Strips => TERMINALS,
        _ => PLAIN,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[TERMINALS, PLAIN];

/// Terminals ▸ Strips: the row picked (a strip or a terminal of it), the strip, its links and accessories. What is for
/// terminals of more than one level, or is seldom done, is in the panels.
const TERMINALS: &[Group] = &[
    g(
        "Rows",
        4,
        &[
            b("Insert", Icon::Plus, None, Run::Shell(ShellRun::Terminals(TerminalsRun::Insert))),
            DUPLICATE_ROW,
            DELETE_ROW,
            b("Move up", Icon::ChevronUp, None, Run::Shell(ShellRun::Terminals(TerminalsRun::MoveUp))),
            b("Move down", Icon::ChevronDown, None, Run::Shell(ShellRun::Terminals(TerminalsRun::MoveDown))),
            in_panel(b("Paste", Icon::Paste, Some("action.paste"), Run::Shell(ShellRun::Terminals(TerminalsRun::Paste)))),
            more("Swap top and bottom", Icon::Mirror, Run::Shell(ShellRun::Terminals(TerminalsRun::Swap))),
            more("Promote", Icon::ChevronsLeft, Run::Shell(ShellRun::Terminals(TerminalsRun::Promote))),
            more("Demote", Icon::ChevronsRight, Run::Shell(ShellRun::Terminals(TerminalsRun::Demote))),
            more("Make strip position", Icon::TerminalBlock, Run::Shell(ShellRun::Terminals(TerminalsRun::ToPosition))),
        ],
        &[],
    ),
    GO_TO,
    g(
        "Strip",
        5,
        &[
            b("New strip", Icon::Plus, None, Run::Shell(ShellRun::Terminals(TerminalsRun::New))),
            b("Renumber", Icon::Number, None, Run::Shell(ShellRun::Terminals(TerminalsRun::Renumber))),
        ],
        &[],
    ),
    g(
        "Connect",
        3,
        &[
            b("Jumper bar", Icon::Connect, None, Run::Shell(ShellRun::Terminals(TerminalsRun::JumperBar))),
            b("Accessory", Icon::Pin, None, Run::Shell(ShellRun::Terminals(TerminalsRun::Accessory))),
            more("Remove jumper bar", Icon::Disconnect, Run::Shell(ShellRun::Terminals(TerminalsRun::RemoveJumperBar))),
            more("Place by rule", Icon::Checks, Run::Shell(ShellRun::Terminals(TerminalsRun::PlaceByRule))),
        ],
        &[],
    ),
    SHOW,
    DATA,
    g("Report", 1, &[LABELS], &[]),
];

/// A list that is read only (Terminals ▸ Connectors and Terminal list): its row's drawing, the list and its page.
const PLAIN: &[Group] = &[GO_TO, SHOW_COLUMNS, DATA, REPORT_GROUP];

/// [`PLAIN`] once a page shows the list.
pub const PLAIN_ON_PAGE: &[Group] = &[GO_TO, SHOW_COLUMNS, DATA, REPORT_UPDATE];
