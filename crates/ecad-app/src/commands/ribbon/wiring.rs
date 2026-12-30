//! Wiring's tabs: Wires, Cables, Connectors and Potentials.

use super::devices::DEVICES;
use super::lists::{DELETE_ROW, DUPLICATE_ROW, EXPORT, GO_TO_PAGE, PLAIN, REPORT_GROUP, REPORT_UPDATE, SHOW_COLUMNS};
use super::*;
use crate::commands::reach::Reach;
use ecad_electrical::cables::commands::core_edit::Grouping;
use ecad_electrical::lists::columns::ListKind;

/// What a Cables ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CableRun {
    /// Assign the picked cable, which is not drawn yet, in the drawing.
    Assign,
    /// Draw the picked cable with its ends the other way round.
    Swap,
    /// Add the next core the picked cable's type offers.
    AddCore,
    /// Mark the picked core of a cable with a type spare (it stays one of the type's cores).
    Spare,
    /// Put the picked cores in a pair or a group together, or take them out of theirs.
    Together(Grouping),
}

impl CableRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::Command;
        match self {
            CableRun::Assign => Command("cableslash"),
            CableRun::Swap | CableRun::AddCore => Command("cableedit"),
            CableRun::Spare => Command("setprop"),
            CableRun::Together(_) => Command("coreedit"),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    match tab {
        Tab::Wires => WIRES,
        Tab::Cables => CABLES,
        Tab::Connectors => PLAIN,
        Tab::Potentials => POTENTIALS,
        _ => DEVICES,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[WIRES, CABLES, PLAIN, POTENTIALS];

pub(crate) const FIX_NUMBER: Button = b("Fix number", Icon::Number, None, Run::Action("wire.fix"));

pub(crate) const FREE_NUMBER: Button = b("Free number", Icon::Number, None, Run::Action("wire.free"));

pub(crate) const TAKE_OFF: Button = b("Take numbers off", Icon::Number, None, Run::Action("numbering.wires.takeoff"));

/// Wiring ▸ Wires: a wire is drawn, so none is added or duplicated here.
const WIRES: &[Group] = &[WIRE_ROWS, GO_TO_PAGE, WIRES_NUMBER, SHOW_COLUMNS, WIRES_DATA, REPORT_GROUP];

/// [`WIRES`] once a page shows the wire list.
pub const WIRES_ON_PAGE: &[Group] = &[WIRE_ROWS, GO_TO_PAGE, WIRES_NUMBER, SHOW_COLUMNS, WIRES_DATA, REPORT_UPDATE];

const WIRE_ROWS: Group = g("Rows", 4, &[DELETE_ROW], &[]);

const WIRES_NUMBER: Group = g(
    "Number",
    4,
    &[
        b("Number wires", Icon::Number, None, Run::Shell(ShellRun::NumberWires)),
        b("Renumber", Icon::Number, None, Run::Shell(ShellRun::RenumberWires)),
    ],
    &[],
);

const WIRES_DATA: Group = g("Data", 2, &[b("Import", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Wires))), EXPORT], &[]);

/// Wiring ▸ Cables: the cable picked, or a new one.
const CABLES: &[Group] = &[CABLE, CORES, GO_TO_PAGE, SHOW_COLUMNS, CABLES_DATA, REPORT_GROUP];

/// [`CABLES`] once a page shows the cable list.
pub const CABLES_ON_PAGE: &[Group] = &[CABLE, CORES, GO_TO_PAGE, SHOW_COLUMNS, CABLES_DATA, REPORT_UPDATE];

const CABLE: Group = g(
    "Cable",
    4,
    &[
        b("Add cable", Icon::Plus, None, Run::Shell(ShellRun::Row(RowRun::Add))),
        b("Assign", Icon::CableBundle, None, Run::Shell(ShellRun::Cable(CableRun::Assign))),
        b("Add core", Icon::Plus, None, Run::Shell(ShellRun::Cable(CableRun::AddCore))),
        b("Remove", Icon::Delete, Some("action.delete"), Run::Shell(ShellRun::Row(RowRun::Delete))),
        in_panel(DUPLICATE_ROW),
        more("Mark spare", Icon::Minus, Run::Shell(ShellRun::Cable(CableRun::Spare))),
        more("Swap ends", Icon::Mirror, Run::Shell(ShellRun::Cable(CableRun::Swap))),
    ],
    &[],
);

/// The cores picked in the Cores table.
const CORES: Group = g(
    "Cores",
    3,
    &[
        b("Pair", Icon::CableBundle, None, Run::Shell(ShellRun::Cable(CableRun::Together(Grouping::Pair)))),
        b("Group", Icon::WireSet, None, Run::Shell(ShellRun::Cable(CableRun::Together(Grouping::Group)))),
        b("Ungroup", Icon::Disconnect, None, Run::Shell(ShellRun::Cable(CableRun::Together(Grouping::None)))),
    ],
    &[],
);

const CABLES_DATA: Group = g("Data", 1, &[b("Import", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Cables))), EXPORT], &[]);

/// Wiring ▸ Potentials: add and remove; its cells are typed in the table.
const POTENTIALS: &[Group] = &[g(
    "Potential",
    2,
    &[
        b("Add potential", Icon::Plus, None, Run::Shell(ShellRun::Potential(true))),
        b("Remove", Icon::Delete, None, Run::Shell(ShellRun::Potential(false))),
    ],
    &[],
)];
