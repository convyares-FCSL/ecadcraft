//! Draw's tabs. On a page that is drawn: Home, with what is used all day, then a tab for each kind of work (Place, Wire,
//! Cable, Number, Modify, Annotate), each with every command of its kind as a button. On a report page: Report. Then Pages
//! and Check, on either.
//!
//! A command that stands on several tabs is one [`Button`] here, so it has the same name, icon and key on each.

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

/// The groups of `tab`. A report page has none of the drawing tabs, and shows its own first tab in their place.
pub(super) fn groups(tab: Tab, page: PageType) -> &'static [Group] {
    match tab {
        Tab::Pages => PAGES,
        Tab::Check => CHECK,
        _ if page == PageType::Report => REPORT,
        Tab::Place => PLACE,
        Tab::Wire => WIRE,
        Tab::Cable => CABLE,
        Tab::Number => NUMBER,
        Tab::Modify => MODIFY,
        Tab::Annotate => ANNOTATE,
        _ if page == PageType::SingleLine => SINGLE_LINE,
        _ => HOME,
    }
}

/// The tabs that are for drawing: a key of a button on any of them works on them all.
pub(super) const DRAWING: &[&[Group]] = &[HOME, PLACE, WIRE, CABLE, NUMBER, MODIFY, ANNOTATE];

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[HOME, SINGLE_LINE, PLACE, WIRE, CABLE, NUMBER, MODIFY, ANNOTATE, REPORT, PAGES, CHECK];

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

const DEVICE: Button = b("Device", Icon::Pin, Some("tool.device"), Run::Action("place.symbol"));
const TERMINAL: Button = b("Terminal", Icon::TerminalBlockPin, Some("tool.terminal"), Run::Action("place.terminal_block"));
const PLC: Button = b("PLC", Icon::Plc, None, Run::Action("place.plc_slot"));
const CONNECTOR: Button = b("Connector", Icon::Connector, None, Run::Action("place.connector"));
const DRAW_WIRE: Button = b("Wire", Icon::WireBend, Some("tool.wire"), Run::Action("wire.tool"));
const MULTI_WIRE: Button = b("Multi-wire", Icon::WireSet, None, Run::Action("wire.multi"));
const ADD_REFERENCE: Button = b("Add reference", Icon::GoTo, Some("tool.continue"), Run::Action("reference.add"));
const DRAW_CABLE: Button = b("Cable", Icon::CableBundle, Some("tool.cable"), Run::Action("cable.slash"));
const CABLE_VIEW: Button = b("Cable view", Icon::Eye, None, Run::Action("cable.viewtool"));
const ALIGN: Button = b("Align", Icon::TerminalBlock, None, Run::Action("text.aligntool"));
const MOVE: Button = b("Move", Icon::Move, Some("edit.move"), Run::Action("edit.move"));
const SCOOT: Button = b("Scoot", Icon::ChevronsRight, None, Run::Action("edit.scoot"));
const ROTATE: Button = b("Rotate", Icon::Rotate, Some("action.rotate"), Run::Action("edit.rotate"));
const TEXT: Button = b("Text", Icon::Text, Some("tool.text"), Run::Action("text.text"));
const LOCATION: Button = b("Location", Icon::LocationBox, Some("tool.location"), Run::Action("box.location"));
const FUNCTION: Button = b("Function", Icon::LocationBox, None, Run::Action("box.function"));

/// References, the same for wires and cables: what is clicked says which.
const REFERENCES: Group = tab("References", 1, &[ADD_REFERENCE, b("Go to reference", Icon::GoTo, None, Run::Action("reference.gototool"))]);

/// Draw ▸ Home: what is used all day. A narrow window takes the buttons into the panels from the right, and Wire and Move
/// stay.
const HOME: &[Group] = &[
    tab("Place", 3, &[DEVICE, TERMINAL, PLC, until(6, CONNECTOR)]),
    tab("Wire", STAYS, &[DRAW_WIRE, until(7, MULTI_WIRE), until(5, ADD_REFERENCE)]),
    tab("Cable", 2, &[DRAW_CABLE, until(4, CABLE_VIEW)]),
    tab("Number", 1, &[NUMBER_WIRES, until(3, ALIGN)]),
    tab("Modify", STAYS, &[MOVE, until(4, SCOOT), until(3, ROTATE)]),
    tab("Annotate", 0, &[until(2, TEXT), until(1, LOCATION), until(1, FUNCTION)]),
];

/// Draw ▸ Home on a single-line page: what is drawn there, and the way to the schematic.
const SINGLE_LINE: &[Group] = &[
    tab(
        "page_types.single_line",
        STAYS,
        &[
            b("single_line.button.symbol", Icon::Pin, None, Run::Action("singleline.symbol")),
            b("single_line.supply", Icon::Power, None, Run::Action("singleline.supply")),
            b("single_line.button.feed", Icon::CableBundle, None, Run::Action("singleline.feed")),
            b("single_line.button.busbar", Icon::Line, None, Run::Action("singleline.busbar")),
            b("single_line.button.way", Icon::Flow, None, Run::Action("singleline.way")),
            b("single_line.other_picture", Icon::GoTo, None, Run::Action("singleline.other")),
        ],
    ),
    tab("Modify", STAYS, &[MOVE, until(3, ROTATE)]),
    tab("Annotate", 0, &[until(2, TEXT), until(1, LOCATION), until(1, FUNCTION)]),
];

/// Draw ▸ Place. The buttons of a whole strip and of a slot by its number go first on a narrow window.
const PLACE: &[Group] = &[
    tab("Symbols", 3, &[DEVICE, CONNECTOR, b("Link symbols", Icon::Connect, None, Run::Action("device.linksymbols"))]),
    tab(
        "Terminals",
        2,
        &[
            TERMINAL,
            b("Across wires", Icon::TerminalBlock, None, Run::Action("place.terminal_blocks")),
            b("Jumper bar", Icon::Connect, None, Run::Action("terminal_block.jumper_bar")),
            b("Accessory", Icon::Plus, None, Run::Action("terminal_block.accessorytool")),
            b("Swap top and bottom", Icon::Mirror, None, Run::Action("terminal_block.swap")),
            early("Reorder strip", Icon::Move, Run::Action("terminal_block.reorder")),
            early("Renumber", Icon::Number, Run::Action("terminal_block.renumber")),
            early("Terminal manager", Icon::ShowRow, Run::Action("terminal_block.manager")),
        ],
    ),
    tab(
        "PLC",
        1,
        &[
            PLC,
            b("Nodes and slots", Icon::Devices, None, Run::Action("plc.nodes")),
            b("Detail page", Icon::NewPage, None, Run::Action("plc.page")),
            early("Slot…", Icon::Edit, Run::Action("plc.slot_number")),
            early("Channel…", Icon::Connect, Run::Action("plc.channels")),
            OUTLINE,
        ],
    ),
];

/// Draw ▸ Wire.
const WIRE: &[Group] = &[
    tab("Draw", 5, &[DRAW_WIRE, MULTI_WIRE, b("Bridge", Icon::Wire, Some("tool.bridge"), Run::Action("wire.bridge"))]),
    REFERENCES,
    tab(
        "Potential",
        2,
        &[
            b("Potential line", Icon::Line, None, Run::Action("wire.potentialline")),
            b("Make busbar", Icon::Connect, None, Run::Action("wire.busbar")),
        ],
    ),
    tab(
        "Join",
        4,
        &[
            b("Join", Icon::Junction, None, Run::Action("wire.jointool")),
            b("Connect", Icon::Connect, None, Run::Action("wire.connecttool")),
            b("Disconnect", Icon::Disconnect, None, Run::Action("wire.disconnecttool")),
        ],
    ),
    tab(
        "Order",
        3,
        &[
            b("Wire order", Icon::Number, None, Run::Shell(ShellRun::Mode("wireorder"))),
            b("Turn", Icon::Rotate, None, Run::Action("wire.turn")),
            b("Dot / Angle", Icon::Junction, None, Run::Shell(ShellRun::Mode("teeform"))),
        ],
    ),
    tab("Tidy", 0, &[b("Tidy wires", Icon::WireBend, None, Run::Action("edit.tidywires"))]),
];

/// Draw ▸ Cable.
const CABLE: &[Group] = &[
    tab("Draw", 4, &[DRAW_CABLE, b("Join", Icon::Junction, None, Run::Action("cable.jointool"))]),
    tab(
        "Look",
        2,
        &[
            CABLE_VIEW,
            b("As text", Icon::TextSlot, None, Run::Action("cable.astext")),
            b("As a slash", Icon::Cable, None, Run::Action("cable.asslash")),
        ],
    ),
    tab(
        "Cores",
        3,
        &[
            b("Core labels", Icon::Number, None, Run::Action("cable.corestool")),
            b("Add to cable", Icon::Plus, None, Run::Action("cable.add")),
            b("Take off cable", Icon::Disconnect, None, Run::Action("wire.takeoffcable")),
            b("Twist or screen", Icon::Cable, None, Run::Action("cable.mark")),
        ],
    ),
    REFERENCES,
];

/// Draw ▸ Number.
const NUMBER: &[Group] = &[
    tab(
        "Wires",
        4,
        &[
            NUMBER_WIRES,
            b("This page only", Icon::Pages, None, Run::Action("numbering.wires.page")),
            b("Renumber all", Icon::Number, None, Run::Action("numbering.wires")),
            b("Edit number", Icon::Edit, None, Run::Action("wire.editnumber")),
            b("Copy number", Icon::Duplicate, None, Run::Action("wire.numberagain")),
        ],
    ),
    tab(
        "Keep",
        3,
        &[
            Button { icon: Icon::Lock, ..FIX_NUMBER },
            Button { icon: Icon::Snap, ..FREE_NUMBER },
            Button { icon: Icon::Close, ..TAKE_OFF },
            b("Not used", Icon::Disconnect, None, Run::Action("point.notused")),
        ],
    ),
    tab("Position", 2, &[ALIGN, b("Above / Inline", Icon::TextSlot, None, Run::Action("wire.turnnumber"))]),
    tab("Devices", 1, &[b("Renumber devices", Icon::Number, None, Run::Shell(ShellRun::Renumber))]),
];

/// Draw ▸ Modify.
const MODIFY: &[Group] = &[
    tab("Move", 5, &[MOVE, b("Grab", Icon::Connect, Some("edit.grab"), Run::Action("edit.grab")), SCOOT, ROTATE]),
    tab(
        "Mirror",
        2,
        &[
            b("Mirror X", Icon::Mirror, Some("action.mirror"), Run::Action("edit.mirror")),
            b("Mirror Y", Icon::Mirror, None, Run::Action("edit.mirror_y")),
            b("In a line", Icon::Mirror, None, Run::Action("edit.mirror_line")),
        ],
    ),
    tab("Lines", 1, &[b("Trim", Icon::Disconnect, None, Run::Action("edit.trim")), b("Extend", Icon::Line, None, Run::Action("edit.extend"))]),
    tab(
        "Align",
        3,
        &[
            b("In a row", Icon::TerminalBlock, None, Run::Action("edit.align_row")),
            b("In a column", Icon::TerminalBlockPin, None, Run::Action("edit.align_column")),
            b("Array", Icon::DeviceGrid, None, Run::Action("edit.array")),
        ],
    ),
    tab(
        "Symbol",
        4,
        &[
            b("Lock", Icon::Lock, None, Run::Action("symbol.lock")),
            b("Unlock", Icon::Move, None, Run::Action("symbol.unlock")),
            b("Match", Icon::Properties, None, Run::Action("edit.match")),
            b("Edit", Icon::Edit, Some("edit.properties"), Run::Shell(ShellRun::Properties)),
        ],
    ),
];

/// The outline of a device or a PLC: on Place with the PLC tools, and on Annotate with the boxes.
const OUTLINE: Button = b("Outline", Icon::Box, None, Run::Action("box.outline"));

/// Draw ▸ Annotate.
const ANNOTATE: &[Group] = &[
    tab(
        "Text",
        4,
        &[
            TEXT,
            b("Move text", Icon::Move, None, Run::Action("text.movetool")),
            b("Show or hide", Icon::Eye, None, Run::Action("text.showhidetool")),
            b("Find and replace", Icon::Search, Some("text.find"), Run::Action("text.find")),
        ],
    ),
    tab("Boxes", 3, &[LOCATION, FUNCTION, OUTLINE]),
    tab(
        "Draw",
        2,
        &[
            b("Line", Icon::Line, None, Run::Action("draw.line")),
            b("Polyline", Icon::Polyline, None, Run::Action("draw.polyline")),
            b("Rectangle", Icon::Rectangle, None, Run::Action("draw.rectangle")),
            b("Circle", Icon::Circle, None, Run::Action("draw.circle")),
            b("Arc", Icon::Arc, None, Run::Action("draw.arc")),
            b("Cloud", Icon::Cloud, None, Run::Action("text.cloud")),
        ],
    ),
    tab(
        "Insert",
        1,
        &[b("Image", Icon::Image, None, Run::Action("draw.image")), b("Background", Icon::NewPage, None, Run::Action("draw.background"))],
    ),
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
            b(
                "reports.panel.group",
                Icon::Number,
                None,
                Run::Shell(ShellRun::ReportPage(ReportPageRun::Properties(crate::reports::to_page::Aspect::Group))),
            ),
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
    g("Project", 0, &[b("Project info", Icon::Properties, None, Run::Shell(ShellRun::ProjectInfo))], &[]),
];

/// Draw ▸ Check.
const CHECK: &[Group] = &[
    g(
        "Checks",
        4,
        &[
            b("This page", Icon::Checks, None, Run::Shell(ShellRun::PageChecks)),
            b("Project", Icon::Checks, Some("check.checks"), Run::Shell(ShellRun::Checks)),
        ],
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
