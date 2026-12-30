//! Terminals' tabs: Strips and Terminal list.

use super::lists::{DATA, LABELS, PLAIN, SHOW};
use super::*;
use crate::commands::reach::{self, Reach};

/// What the rows of Terminals \u{25b8} Strips are: a strip of the upper list, or a terminal or an accessory of the strip shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsPart {
    Strip,
    Terminal,
    Accessory,
}

/// What a Terminals ribbon button or an item of a row's menu does, on the strips and the terminals picked in the tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalsRun {
    /// A new strip, with one spare position.
    New,
    /// Renumber the picked strip's terminals.
    Renumber,
    /// Show the picked strip's terminal plan page.
    Plan,
    /// A spare position after the strip's last.
    AddLast,
    /// Show the picked strip in Properties, where its tag and its words are typed.
    Properties,
    /// Duplicate, delete or go to what is picked of one of the lists, whichever was clicked last.
    Row(TerminalsPart, RowRun),
    /// A spare position before each picked terminal.
    InsertBefore,
    /// A spare position after each picked terminal, or the strip's last with none picked.
    Insert,
    MoveUp,
    MoveDown,
    /// The picked terminals' wires change clamps, top to bottom.
    Swap,
    /// Type another number or name for the picked terminals in the table.
    Number,
    /// Pick another type for the picked terminals in the table.
    Type,
    /// The picked levels become terminals of their own, and a fuse terminal a device.
    Promote,
    /// The picked terminals become levels of the one before them.
    Demote,
    /// Join the picked terminals with a jumper bar.
    JumperBar,
    /// Join the picked terminal and the next one with a jumper bar.
    JumperToNext,
    /// Take off the jumper bar on the picked terminals.
    RemoveJumperBar,
    /// Paste terminals, a row each, from the clipboard.
    Paste,
    /// Place the end stops, end plates and partitions the picked strips' rule asks for.
    PlaceByRule,
    /// Open the accessory menu for the picked terminals and their strip.
    Accessory,
    /// Open the list of fuse terminals that are devices of their own: the one chosen becomes a terminal of the picked strip.
    ToPosition,
}

impl TerminalsRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            TerminalsRun::New => Command("stripnew"),
            TerminalsRun::Renumber => Command("renumber"),
            TerminalsRun::Plan => Window(reach::GO_TO),
            TerminalsRun::Properties => Window(reach::VIEW),
            TerminalsRun::Row(TerminalsPart::Terminal, RowRun::Duplicate | RowRun::Delete) => Command("stripposition"),
            TerminalsRun::Row(TerminalsPart::Accessory, RowRun::Delete) => Command("accessory"),
            TerminalsRun::Row(_, run) => run.reach(),
            TerminalsRun::AddLast | TerminalsRun::InsertBefore => Command("stripposition"),
            TerminalsRun::Insert | TerminalsRun::MoveUp | TerminalsRun::MoveDown | TerminalsRun::Swap => Command("stripposition"),
            TerminalsRun::Number => Command("terminalblocklabel"),
            TerminalsRun::Type | TerminalsRun::Promote | TerminalsRun::Demote => Command("stripposition"),
            TerminalsRun::JumperBar | TerminalsRun::JumperToNext | TerminalsRun::RemoveJumperBar => Command("jumperbar"),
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

/// The button that runs `run`.
const fn t(label: &'static str, icon: Icon, run: TerminalsRun) -> Button {
    b(label, icon, None, Run::Shell(ShellRun::Terminals(run)))
}

/// The button that runs `run` on what is picked of `part`.
const fn on(part: TerminalsPart, label: &'static str, icon: Icon, run: RowRun) -> Button {
    t(label, icon, TerminalsRun::Row(part, run))
}

/// Duplicate and Delete of `part`; their keys are for the list clicked last.
const fn duplicate(part: TerminalsPart) -> Button {
    Button { key: Some("action.duplicate"), ..on(part, "Duplicate", Icon::Duplicate, RowRun::Duplicate) }
}

const fn delete(part: TerminalsPart) -> Button {
    Button { key: Some("action.delete"), ..on(part, "Delete", Icon::Delete, RowRun::Delete) }
}

/// Terminals ▸ Strips: a group for the strips of the upper list, one for the terminals of the strip shown and one for its
/// accessories. What is for terminals of more than one level, or is seldom done, is in the panels.
const TERMINALS: &[Group] = &[
    g(
        "Strip",
        4,
        &[
            t("New strip", Icon::Plus, TerminalsRun::New),
            t("Renumber", Icon::Number, TerminalsRun::Renumber),
            t("Its plan", Icon::GoTo, TerminalsRun::Plan),
            on(TerminalsPart::Strip, "On panel", Icon::Rectangle, RowRun::OnPanel),
            duplicate(TerminalsPart::Strip),
            delete(TerminalsPart::Strip),
            in_panel(on(TerminalsPart::Strip, "Its page", Icon::GoTo, RowRun::ItsPage)),
            in_panel(t("Place by rule", Icon::Checks, TerminalsRun::PlaceByRule)),
        ],
        &[],
    ),
    g(
        "Terminal",
        5,
        &[
            t("Add", Icon::Plus, TerminalsRun::Insert),
            duplicate(TerminalsPart::Terminal),
            delete(TerminalsPart::Terminal),
            t("Move up", Icon::ChevronUp, TerminalsRun::MoveUp),
            t("Move down", Icon::ChevronDown, TerminalsRun::MoveDown),
            t("Jumper bar", Icon::Connect, TerminalsRun::JumperBar),
            on(TerminalsPart::Terminal, "Its page", Icon::GoTo, RowRun::ItsPage),
            in_panel(b("Paste", Icon::Paste, Some("action.paste"), Run::Shell(ShellRun::Terminals(TerminalsRun::Paste)))),
            in_panel(t("Remove jumper bar", Icon::Disconnect, TerminalsRun::RemoveJumperBar)),
            in_panel(t("Swap top and bottom", Icon::Mirror, TerminalsRun::Swap)),
            in_panel(t("Change number", Icon::Number, TerminalsRun::Number)),
            in_panel(t("Change type", Icon::TerminalBlock, TerminalsRun::Type)),
            in_panel(t("Promote", Icon::ChevronsLeft, TerminalsRun::Promote)),
            in_panel(t("Demote", Icon::ChevronsRight, TerminalsRun::Demote)),
            in_panel(t("Make strip position", Icon::TerminalBlock, TerminalsRun::ToPosition)),
        ],
        &[],
    ),
    g("Accessory", 3, &[t("Add", Icon::Pin, TerminalsRun::Accessory), delete(TerminalsPart::Accessory)], &[]),
    SHOW,
    DATA,
    g("Report", 1, &[LABELS], &[]),
];
