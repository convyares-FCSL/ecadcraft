//! PLC's tabs: Slots, I/O list and Network.

use super::lists::{DATA, EXPORT, GO_TO, LABELS, ON_PANEL, REPORT_GROUP, REPORT_UPDATE, SHOW_COLUMNS};
use super::*;
use crate::commands::reach::{self, Reach};
use crate::plc::menu::PlcDo;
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
    /// What its right-click menu does too, to the node in view.
    Node(PlcDo),
    /// The same, to the slots picked.
    Slot(PlcDo),
    /// Fill PLC variables and descriptions from a tag table of the PLC project.
    ImportVariables,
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
            PlcRun::Node(PlcDo::AddToProject) => Command("newpage"),
            PlcRun::Slot(PlcDo::AddToProject) => Command("plcpage"),
            PlcRun::Node(PlcDo::GoTo) | PlcRun::Slot(PlcDo::GoTo) => Window(reach::GO_TO),
            PlcRun::Node(PlcDo::Properties) | PlcRun::Slot(PlcDo::Properties) => Command("setprop"),
            PlcRun::Node(PlcDo::Duplicate) | PlcRun::Slot(PlcDo::Duplicate) => Command("ecadduplicate"),
            PlcRun::Node(PlcDo::Delete) | PlcRun::Slot(PlcDo::Delete) => Command("ecaddelete"),
            PlcRun::ImportVariables => Command("plcimport"),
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

/// An I/O list from a file.
const IMPORT_IO: Button = b("Import", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Io)));

/// An I/O list comes in here as well as going out.
const IO_DATA: Group = g("Data", 2, &[IMPORT_IO, EXPORT], &[]);

/// PLC ▸ I/O list: [`PLAIN`], and an I/O list comes in here too.
const IO_LIST: &[Group] = &[GO_TO, SHOW_COLUMNS, IO_DATA, REPORT_GROUP];

/// [`IO_LIST`] once a page shows the list.
pub const IO_LIST_ON_PAGE: &[Group] = &[GO_TO, SHOW_COLUMNS, IO_DATA, REPORT_UPDATE];

/// PLC: the node, with the PLC variables of its CPU; its slots, with the I/O list; their channels; then the tables' own.
const PLC: &[Group] = &[
    g(
        "Node",
        6,
        &[
            b("Add node", Icon::Plus, None, Run::Shell(ShellRun::Plc(PlcRun::AddNode))),
            b("Duplicate", Icon::Duplicate, Some("action.duplicate"), Run::Shell(ShellRun::Plc(PlcRun::Node(PlcDo::Duplicate)))),
            b("Delete", Icon::Delete, None, Run::Shell(ShellRun::Plc(PlcRun::Node(PlcDo::Delete)))),
            b("Add to project", Icon::NewPage, None, Run::Shell(ShellRun::Plc(PlcRun::Node(PlcDo::AddToProject)))),
            b("Go to", Icon::GoTo, None, Run::Shell(ShellRun::Plc(PlcRun::Node(PlcDo::GoTo)))),
            b("Import", Icon::Folder, None, Run::Shell(ShellRun::Plc(PlcRun::ImportVariables))),
            b("Export", Icon::Share, None, Run::Shell(ShellRun::Plc(PlcRun::ExportVariables))),
            // Properties of the node has them too.
            more("Addresses", Icon::Number, Run::Shell(ShellRun::Plc(PlcRun::Addresses))),
        ],
        &[],
    ),
    g(
        "Slot",
        5,
        &[
            b("Add slot", Icon::Plus, None, Run::Shell(ShellRun::Plc(PlcRun::AddSlot))),
            b("Duplicate", Icon::Duplicate, Some("action.duplicate"), Run::Shell(ShellRun::Plc(PlcRun::Slot(PlcDo::Duplicate)))),
            // Del is left out: with a channel picked it would take the whole slot.
            b("Delete", Icon::Delete, None, Run::Shell(ShellRun::Plc(PlcRun::Slot(PlcDo::Delete)))),
            b("Add to project", Icon::NewPage, None, Run::Shell(ShellRun::Plc(PlcRun::Slot(PlcDo::AddToProject)))),
            b("Go to", Icon::GoTo, None, Run::Shell(ShellRun::Plc(PlcRun::Slot(PlcDo::GoTo)))),
            IMPORT_IO,
            EXPORT,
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
    SHOW_COLUMNS,
    // The page of the nodes is added in Node.
    g("Report", 1, &[LABELS], &[]),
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
