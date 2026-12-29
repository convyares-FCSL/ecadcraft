//! Draw's tabs: the page's own tools by its type, Pages and Check.

use super::devices::DEVICES;
use super::lists::STEP;
use super::wiring::{FIX_NUMBER, FREE_NUMBER, TAKE_OFF};
use super::*;
use crate::commands::reach::{self, Reach};

/// What a report page's ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportPageRun {
    /// Open the list the page is made from.
    List,
    /// Open that list at the row of the line picked on the page.
    Row,
    /// The page's rows, as CSV or Excel.
    Export(TableExport),
    /// Its columns, group or filter: the page's Properties, at that line.
    Properties(crate::reports::to_page::Aspect),
}

impl ReportPageRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            ReportPageRun::List | ReportPageRun::Row => Window(reach::GO_TO),
            ReportPageRun::Properties(_) => Command("report"),
            ReportPageRun::Export(_) => {
                Window("copies the page's rows to the clipboard, or saves them as Excel; the list's own command answers them")
            }
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab, page: PageType) -> &'static [Group] {
    match tab {
        Tab::Page => match page {
            // A panel layout page opened in Draw keeps Draw's tools; its own are in Panels.
            PageType::Schematic | PageType::Panel => SCHEMATIC,
            PageType::SingleLine => SINGLE_LINE,
            PageType::Report => REPORT,
        },
        Tab::Pages => PAGES,
        Tab::Check => CHECK,
        _ => DEVICES,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[SCHEMATIC, SINGLE_LINE, REPORT, PAGES, CHECK];

pub(crate) const MIRRORS: &[Button] = &[b("Mirror in a line", Icon::Mirror, None, Run::Action("edit.mirror_line"))];

/// Number wires: the wires picked that have no number, or every one of the project.
const NUMBER_WIRES: Button = b("Number wires", Icon::Number, None, Run::Action("numbering.wires.unnumbered"));

pub(crate) const WIRE_NUMBERS: &[Button] = &[
    b("This page only", Icon::Number, None, Run::Action("numbering.wires.page")),
    b("Renumber all", Icon::Number, None, Run::Action("numbering.wires")),
    b("Edit number", Icon::Number, None, Run::Action("wire.editnumber")),
    FIX_NUMBER,
    FREE_NUMBER,
    TAKE_OFF,
];

const MODIFY: Group = g(
    "Modify",
    STAYS,
    &[
        b("Move", Icon::Move, Some("edit.move"), Run::Action("edit.move")),
        until(4, b("Scoot", Icon::ChevronsRight, None, Run::Action("edit.scoot"))),
        until(3, b("Rotate", Icon::Rotate, Some("action.rotate"), Run::Action("edit.rotate"))),
        in_panel(b("Grab", Icon::Connect, Some("edit.grab"), Run::Action("edit.grab"))),
        in_panel(b("Mirror X", Icon::Mirror, Some("action.mirror"), Run::Action("edit.mirror"))),
        more("Mirror Y", Icon::Mirror, Run::Action("edit.mirror_y")),
        more("Lock in place", Icon::Snap, Run::Action("symbol.lock")),
        more("Unlock", Icon::Move, Run::Action("symbol.unlock")),
        in_panel(b("Edit", Icon::Edit, Some("edit.properties"), Run::Shell(ShellRun::Properties))),
    ],
    &[ToolGroup::Modify],
);

/// Draw ▸ Schematic. A narrow window takes the row's buttons into the panels from the right, and Wire and Move stay.
const SCHEMATIC: &[Group] = &[
    g(
        "Place",
        3,
        &[
            b("Device", Icon::Pin, Some("tool.device"), Run::Action("place.symbol")),
            b("Terminal", Icon::TerminalBlockPin, Some("tool.terminal"), Run::Action("place.terminal_block")),
            b("PLC slot", Icon::Plc, None, Run::Action("place.plc_slot")),
            until(6, b("Connector", Icon::Connector, None, Run::Action("place.connector"))),
            more("Link symbols", Icon::Connect, Run::Action("device.linksymbols")),
            more("Strip accessory", Icon::TerminalBlock, Run::Action("terminal_block.accessorytool")),
        ],
        &[ToolGroup::Device, ToolGroup::TerminalBlock, ToolGroup::Plc],
    ),
    g(
        "Wire",
        STAYS,
        &[
            b("Wire", Icon::WireBend, Some("tool.wire"), Run::Action("wire.tool")),
            until(7, b("Multi-wire", Icon::WireSet, None, Run::Action("wire.multi"))),
            until(6, b("Bridge", Icon::Wire, Some("tool.bridge"), Run::Action("wire.bridge"))),
            until(5, b("Add reference", Icon::GoTo, Some("tool.continue"), Run::Action("reference.add"))),
            more("Potential", Icon::Line, Run::Action("wire.potentialline")),
            more("Make busbar", Icon::Connect, Run::Action("wire.busbar")),
            more("Wire order", Icon::Number, Run::Shell(ShellRun::Mode("wireorder"))),
            more("Turn", Icon::Rotate, Run::Action("wire.turn")),
            more("Dot / Angle", Icon::Junction, Run::Shell(ShellRun::Mode("teeform"))),
            more("Join", Icon::Junction, Run::Action("wire.jointool")),
            more("Connect", Icon::Connect, Run::Action("wire.connecttool")),
            more("Disconnect", Icon::Disconnect, Run::Action("wire.disconnecttool")),
            more("Go to reference", Icon::GoTo, Run::Action("reference.gototool")),
        ],
        &[ToolGroup::Wire],
    ),
    g(
        "Cable",
        2,
        &[
            b("Cable", Icon::CableBundle, Some("tool.cable"), Run::Action("cable.slash")),
            until(4, b("Cable view", Icon::Eye, None, Run::Action("cable.viewtool"))),
            more("Draw as text", Icon::Cable, Run::Action("cable.astext")),
            more("Draw with a slash", Icon::Cable, Run::Action("cable.asslash")),
            more("Twist or screen mark", Icon::Cable, Run::Action("cable.mark")),
            more("Core labels", Icon::Number, Run::Action("cable.corestool")),
            more("Add to cable", Icon::Cable, Run::Action("cable.add")),
            more("Take off cable", Icon::Disconnect, Run::Action("wire.takeoffcable")),
            more("Join", Icon::Junction, Run::Action("cable.jointool")),
            more("Add reference", Icon::GoTo, Run::Action("reference.add")),
            more("Go to reference", Icon::GoTo, Run::Action("reference.gototool")),
        ],
        &[ToolGroup::Cable],
    ),
    g(
        "Number",
        1,
        &[
            NUMBER_WIRES,
            until(3, b("Align", Icon::TerminalBlock, None, Run::Action("text.aligntool"))),
            more("Copy number", Icon::Duplicate, Run::Action("wire.numberagain")),
            more("Above / Inline", Icon::TextSlot, Run::Action("wire.turnnumber")),
            more("Renumber devices", Icon::Number, Run::Shell(ShellRun::Renumber)),
            more("Not used", Icon::Close, Run::Action("point.notused")),
        ],
        &[],
    ),
    MODIFY,
    g(
        "Annotate",
        0,
        &[
            until(2, b("Text", Icon::Text, Some("tool.text"), Run::Action("text.text"))),
            until(1, b("Location", Icon::LocationBox, Some("tool.location"), Run::Action("box.location"))),
            more("Line", Icon::Pencil, Run::Action("draw.line")),
            more("Image", Icon::Image, Run::Action("draw.image")),
            more("Show or hide text", Icon::Eye, Run::Action("text.showhidetool")),
            more("Move text", Icon::Move, Run::Action("text.movetool")),
        ],
        &[ToolGroup::Text, ToolGroup::Location, ToolGroup::Draw],
    ),
];

/// Draw ▸ Single-line: drawn like a schematic page until single-line comes.
const SINGLE_LINE: &[Group] = &[
    g("Place", 5, &[b("Device", Icon::Pin, Some("tool.device"), Run::Group(ToolGroup::Device))], &[ToolGroup::Device]),
    g(
        "Connect",
        4,
        &[
            b("Line", Icon::WireBend, Some("tool.wire"), Run::Action("wire.tool")),
            b("Add reference", Icon::GoTo, Some("tool.continue"), Run::Action("reference.add")),
        ],
        &[ToolGroup::Wire],
    ),
    g(
        "Annotate",
        3,
        &[
            b("Text", Icon::Text, Some("tool.text"), Run::Group(ToolGroup::Text)),
            b("Location", Icon::LocationBox, Some("tool.location"), Run::Group(ToolGroup::Location)),
        ],
        &[ToolGroup::Text, ToolGroup::Location],
    ),
    MODIFY,
];

/// Draw ▸ Report: a generated page; nothing draws.
const REPORT: &[Group] = &[
    g(
        "Go to",
        2,
        &[
            b("Open its list", Icon::Table, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::List))),
            b("Row of this line", Icon::GoTo, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::Row))),
        ],
        &[],
    ),
    g(
        "Show",
        0,
        &[
            b("Columns", Icon::Table, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::Properties(crate::reports::to_page::Aspect::Columns)))),
            b("Group", Icon::Number, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::Properties(crate::reports::to_page::Aspect::Group)))),
            b("Filter", Icon::Filter, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::Properties(crate::reports::to_page::Aspect::Filter)))),
        ],
        &[],
    ),
    g("Sheet", 3, &[b("Title block", Icon::NewPage, None, Run::Shell(ShellRun::TitleBlocks))], &[]),
    g("Data", 1, &[b("Export", Icon::Share, None, Run::Menu(Menu::ExportReport))], &[]),
];

/// Draw ▸ Pages.
const PAGES: &[Group] = &[
    g(
        "New",
        4,
        &[b("Page", Icon::Plus, Some("page.new"), Run::Shell(ShellRun::NewPage)), b("Folder", Icon::Folder, None, Run::Shell(ShellRun::NewFolder))],
        &[],
    ),
    g(
        "This page",
        3,
        &[
            b("Rename", Icon::Edit, None, Run::Shell(ShellRun::RenamePage)),
            b("Duplicate", Icon::Duplicate, None, Run::Shell(ShellRun::DuplicatePage)),
            b("Delete", Icon::Delete, None, Run::Shell(ShellRun::DeletePage)),
        ],
        &[],
    ),
    g(
        "Order",
        2,
        &[
            b("Move up", Icon::ChevronUp, None, Run::Shell(ShellRun::MovePage(false))),
            b("Move down", Icon::ChevronDown, None, Run::Shell(ShellRun::MovePage(true))),
            b("Renumber", Icon::Number, None, Run::Shell(ShellRun::RenumberPages)),
        ],
        &[],
    ),
    g(
        "Sheet",
        1,
        &[
            b("Sheet and frame", Icon::NewPage, None, Run::Shell(ShellRun::SheetSettings)),
            b("Title block", Icon::Table, None, Run::Shell(ShellRun::TitleBlocks)),
        ],
        &[],
    ),
];

/// Draw ▸ Check.
const CHECK: &[Group] = &[
    g(
        "Checks",
        4,
        &[b("This page", Icon::Checks, None, Run::Shell(ShellRun::PageChecks)), b("Project", Icon::Checks, None, Run::Shell(ShellRun::Checks))],
        &[],
    ),
    STEP,
    g(
        "Show",
        2,
        &[
            b("Potential", Icon::Line, None, Run::Shell(ShellRun::Show(ecad_engine::pointer::shown::What::Potential))),
            b("Open ends", Icon::Eye, None, Run::Shell(ShellRun::Show(ecad_engine::pointer::shown::What::OpenEnds))),
            b("Representations", Icon::Connect, None, Run::Shell(ShellRun::Show(ecad_engine::pointer::shown::What::Symbols))),
        ],
        &[],
    ),
    g(
        "Power",
        1,
        &[
            b("Loads", Icon::Power, None, Run::Shell(ShellRun::Calculations(Tab::Power))),
            b("Heat", Icon::Power, None, Run::Shell(ShellRun::Calculations(Tab::Heat))),
        ],
        &[],
    ),
];

pub(crate) const REPORT_CSV: Button = b("CSV", Icon::Share, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::Export(TableExport::Copy))));

pub(crate) const REPORT_EXCEL: Button = b("Excel", Icon::Table, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::Export(TableExport::Excel))));
