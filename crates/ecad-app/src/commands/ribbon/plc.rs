//! PLC's tabs: Slots, I/O list and Network.

use super::lists::{DATA, DUPLICATE_ROW, EXPORT, GO_TO, ON_PANEL, REPORT_GROUP, REPORT_UPDATE, SHOW_COLUMNS};
use super::*;
use crate::commands::reach::{self, Reach};
use ecad_electrical::lists::columns::ListKind;

/// What a PLC ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlcRun {
    /// Place a CPU or a bus coupler: a new node.
    AddNode,
    /// The picked node's address style and first bytes, in Properties.
    Addresses,
    /// Add a slot in the node's first free place, from the catalogue.
    AddSlot,
    /// Ask which slots go on pages of their own, draw them there and go to the first.
    AddToProject,
    /// Go to the page the picked slot is drawn on.
    GoPage,
    /// Fill tags and descriptions from an I/O list file.
    ImportIo,
    /// Write the tag table for the PLC project.
    ExportVariables,
    /// Make PLC variables for the picked slot's channels.
    MakeVariables,
    /// State the picked channels not used, or used again.
    NotUsed,
    /// Add a network connection to the picked node or device.
    AddNetwork,
    /// The cable at the picked connection's port, in Properties.
    Connect,
    /// The picked connection's address, in Properties.
    NetworkAddress,
}

impl PlcRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            PlcRun::AddNode => Command("plcadd"),
            PlcRun::Addresses => Command("plcaddress"),
            PlcRun::AddSlot => Command("plcadd"),
            PlcRun::AddToProject => Command("plcpage"),
            PlcRun::GoPage => Window(reach::GO_TO),
            PlcRun::ImportIo => Command("plcimport"),
            PlcRun::ExportVariables => Command("plcexport"),
            PlcRun::MakeVariables => Command("plcmakevariables"),
            PlcRun::NotUsed => Command("plcchannel"),
            PlcRun::AddNetwork | PlcRun::NetworkAddress => Command("networkconnection"),
            PlcRun::Connect => Command("networkcable"),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    match tab {
        Tab::Network => NETWORK,
        Tab::Cards => PLC,
        _ => IO_LIST,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[PLC, IO_LIST, NETWORK];

/// An I/O list comes in here as well as going out.
const IO_DATA: Group = g("Data", 2, &[b("Import I/O list", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Io))), EXPORT], &[]);

/// PLC ▸ I/O list: [`PLAIN`], and an I/O list comes in here too.
const IO_LIST: &[Group] = &[GO_TO, SHOW_COLUMNS, IO_DATA, REPORT_GROUP];

/// [`IO_LIST`] once a page shows the list.
pub const IO_LIST_ON_PAGE: &[Group] = &[GO_TO, SHOW_COLUMNS, IO_DATA, REPORT_UPDATE];

/// PLC: the node, its slots, their channels, the PLC project's tags, then the tables' own.
const PLC: &[Group] = &[
    g(
        "Node",
        6,
        &[
            b("Add node", Icon::Plus, None, Run::Shell(ShellRun::Plc(PlcRun::AddNode))),
            b("Addresses", Icon::Number, None, Run::Shell(ShellRun::Plc(PlcRun::Addresses))),
        ],
        &[],
    ),
    g(
        "Slots",
        5,
        &[
            b("Add slot", Icon::Plus, None, Run::Shell(ShellRun::Plc(PlcRun::AddSlot))),
            b("Add to project", Icon::NewPage, None, Run::Shell(ShellRun::Plc(PlcRun::AddToProject))),
            b("Go to its page", Icon::GoTo, None, Run::Shell(ShellRun::Plc(PlcRun::GoPage))),
            // The node or the slot picked. Del is left out: with a channel picked it would take the whole slot.
            in_panel(DUPLICATE_ROW),
            more("Delete", Icon::Delete, Run::Shell(ShellRun::Row(RowRun::Delete))),
            in_panel(ON_PANEL),
        ],
        &[],
    ),
    g(
        "Channels",
        4,
        &[
            b("Not used", Icon::Delete, None, Run::Shell(ShellRun::Plc(PlcRun::NotUsed))),
            b("Make PLC variables", Icon::Number, None, Run::Shell(ShellRun::Plc(PlcRun::MakeVariables))),
        ],
        &[],
    ),
    g(
        "PLC project",
        3,
        &[
            b("Import PLC variables", Icon::Folder, None, Run::Shell(ShellRun::Plc(PlcRun::ImportIo))),
            b("Export PLC variables", Icon::Share, None, Run::Shell(ShellRun::Plc(PlcRun::ExportVariables))),
        ],
        &[],
    ),
    SHOW_COLUMNS,
    IO_DATA,
    REPORT_GROUP,
];

/// PLC ▸ Network: the node, the networks and their connections, then the tables' own.
const NETWORK: &[Group] = &[
    g("Node", 4, &[b("Add node", Icon::Plus, None, Run::Shell(ShellRun::Plc(PlcRun::AddNode)))], &[]),
    g(
        "Network",
        3,
        &[
            b("Add network", Icon::Plus, None, Run::Shell(ShellRun::Plc(PlcRun::AddNetwork))),
            b("Connect", Icon::Connect, None, Run::Shell(ShellRun::Plc(PlcRun::Connect))),
            b("Addresses", Icon::Number, None, Run::Shell(ShellRun::Plc(PlcRun::NetworkAddress))),
        ],
        &[],
    ),
    SHOW_COLUMNS,
    DATA,
];
