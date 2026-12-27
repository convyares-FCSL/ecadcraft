//! The ribbon's contents: for each workspace's tab, its captioned groups of buttons. Like the action
//! table ([`crate::commands::actions`]) this is data and defines no command: a button names an
//! action, a tool group (its last-used tool, as the tool strip's group button did), a shell command
//! the window runs ([`ShellRun`]), or is drawn in its place greyed with its reason ([`Run::Off`]).
//! A test checks every action named is in the action table.
//!
//! A group has a fixed row of buttons on the ribbon and a panel under its caption with the rest of it: the buttons that
//! are never in the row ([`Stand::Panel`]), those a narrow window sent there, and the tools of the tool groups it lists.
//! What stands in the row of Draw ▸ Schematic fits at 1920 x 1080. When the ribbon is too narrow, buttons go into
//! their groups' panels in the order of their [`Stand::Until`], then groups fold into their caption button in the order of
//! their `fold` (lowest first), and nothing is cut. A group that [`STAYS`] keeps the rest of its row at any width.
//! The groups used all day fold last; one whose buttons are all greyed folds first.

use ecad_electrical::lists::columns::ListKind;
use ecad_electrical::panel::commands::{LabelSet, LookOrNone};
use ecad_model::objects::panel_labels::LabelShows;
use ecad_widgets::Icon;
use serde::{Deserialize, Serialize};

use crate::commands::actions::ToolGroup;
use crate::shell::{LeftTab, Tab, Workspace};
use crate::sketch::Tool;

/// What a ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// Run an action of the action table, by id, as its flyout item does.
    Action(&'static str),
    /// Start the tool group's last-used tool (its flyout is in the caption's list).
    Group(ToolGroup),
    /// Open the button's own list under it.
    Menu(Menu),
    /// Something the window does.
    Shell(ShellRun),
    /// Drawn in place, greyed: not in this release, and why.
    Off(&'static str),
}

/// What the window does for a [`Run::Shell`] button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellRun {
    /// Open the list of the side panels, each ticked while it is on.
    SidePanels,
    /// Open or close a left panel.
    Panel(LeftTab),
    /// Flip one of the page view's drawing modes: `snap`, `grid` or `ortho`.
    Mode(&'static str),
    /// Open or close the Device card (the Edit buttons).
    Properties,
    /// The views of the panel layout page shown, in its Properties.
    Views,
    /// The Checks list, every check in the project.
    Checks,
    /// The Checks list with the checks of the page shown.
    PageChecks,
    /// Go to the next check of the Checks list (`true`), or to the one before.
    StepCheck(bool),
    /// Fit the page.
    Fit,
    /// Fit what is selected.
    ZoomSelection,
    /// Open the selection filter's menu in the bottom bar.
    Filters,
    /// One of a report page's own actions.
    ReportPage(ReportPageRun),
    /// Pick out the selected wire's potential, the open ends or the selected device's symbols over the page, or stop.
    Show(ecad_engine::pointer::shown::What),
    /// Open or close the companion half beside the page (Reports in Draw).
    Split,
    /// A page after the one shown.
    NewPage,
    NewFolder,
    /// Rename the page shown in its Book row.
    RenamePage,
    /// Delete the page shown.
    DuplicatePage,
    DeletePage,
    /// Move the page shown one place up or down in the book.
    MovePage(bool),
    RenumberPages,
    /// Settings ▸ Sheet and frame.
    SheetSettings,
    /// Library ▸ Title blocks.
    TitleBlocks,
    /// Calculations ▸ Power or Heat.
    Calculations(Tab),
    /// Renumber the project's devices.
    Renumber,
    /// The shown table's rows, as CSV or Excel.
    TableExport(TableExport),
    /// The Import a list dialog.
    ImportList(ListKind),
    /// Add to project: a generated page of the shown table's kind.
    TableAddPage,
    /// Put the shown list's choices on the page that shows it.
    TableUpdatePage,
    /// Open **Labels**: the files for the label printer.
    Labels,
    /// The shown table's column chooser.
    TableColumns,
    /// One of PLC's own actions.
    Plc(PlcRun),
    /// One of Calculations' own actions.
    Calc(CalcRun),
    /// One of Publish's own actions.
    Publish(PublishRun),
    /// Something done to the row picked in the list shown, the same in every list.
    Row(RowRun),
    /// Number the wires picked in the Wires table, or every wire with none picked, that have no number.
    NumberWires,
    /// The Renumber dialog on the picked wires, or on every wire with none picked.
    RenumberWires,
    /// One of Wiring ▸ Cables' own actions.
    Cable(CableRun),
    /// One of Terminals ▸ Strips' own actions.
    Terminals(TerminalsRun),
    /// Wiring ▸ Potentials: add a potential (`true`), or remove the picked one.
    Potential(bool),
    /// Group the shown table by its next groupable column, then by none.
    TableGroup,
    /// One of Panels' own actions.
    Panels(PanelsRun),
    /// Ask whether to delete the enclosure of the page shown, or the one picked in Panels.
    DeleteEnclosure,
    /// Label what is picked on a panel layout page, or everything on it.
    PanelLabel(LabelRun),
    /// One of the Library's own actions.
    Library(LibraryRun),
    /// One of Publish \u{25b8} Revisions' own actions.
    Revision(RevisionRun),
    /// One of Devices \u{25b8} Parts list's own actions.
    Parts(PartsRun),
    /// One of Devices \u{25b8} Structure's own actions.
    Structure(StructureRun),
}

/// What a row of the Layout tab's label lists does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelRun {
    /// The labels that say this look like this: those of what is picked, or with nothing picked the whole page's.
    Look(LabelShows, LookOrNone),
    /// Label everything on the page with these, spread so that none overlaps.
    Auto(LabelSet),
}

/// A ribbon button's own list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Tag,
    BomRef,
    AutoPlace,
    /// The shown table's rows, as CSV or Excel.
    Export,
    /// The Parts list as a file, CSV or Excel.
    ExportParts,
    /// The ways to mirror, under Mirror X's own click.
    Mirror,
    /// Another page of a list that has one, under Update page's own click.
    AnotherPage,
    /// The rest that is done to wire numbers, under Number wires' own click.
    WireNumbers,
    /// The same for the rows of the Wires table.
    TableWireNumbers,
}

impl Menu {
    /// The list: its heading and its rows. An Export list starts with `last`, the kind of file chosen last.
    pub const fn group(self, last: TableExport) -> Group {
        match self {
            Menu::Tag => g("Tag", 0, TAG_LOOKS, &[]),
            Menu::BomRef => g("BOM ref", 0, BOM_REF_LOOKS, &[]),
            Menu::AutoPlace => g("Auto place", 0, AUTO_PLACE, &[]),
            Menu::Export => match last {
                TableExport::Copy => g("Export", 0, &[TABLE_CSV, TABLE_EXCEL], &[]),
                TableExport::Excel => g("Export", 0, &[TABLE_EXCEL, TABLE_CSV], &[]),
            },
            Menu::ExportParts => match last {
                TableExport::Copy => g("Export", 0, &[PARTS_CSV, PARTS_EXCEL], &[]),
                TableExport::Excel => g("Export", 0, &[PARTS_EXCEL, PARTS_CSV], &[]),
            },
            Menu::Mirror => g("Mirror", 0, MIRRORS, &[]),
            Menu::AnotherPage => g("Page", 0, &[ADD_PAGE], &[]),
            Menu::WireNumbers => g("Wire numbers", 0, WIRE_NUMBERS, &[]),
            Menu::TableWireNumbers => g("Wire numbers", 0, &[FIX_NUMBER, FREE_NUMBER, TAKE_OFF], &[]),
        }
    }
}

impl Run {
    /// The list a right-click on the button opens: other ways to do the same. Its rows are in its group's list too.
    pub const fn more(self) -> Option<Menu> {
        match self {
            Run::Action(id) if matches!(id.as_bytes(), b"edit.mirror") => Some(Menu::Mirror),
            Run::Action(id) if matches!(id.as_bytes(), b"numbering.wires.unnumbered") => Some(Menu::WireNumbers),
            Run::Shell(ShellRun::NumberWires) => Some(Menu::TableWireNumbers),
            Run::Shell(ShellRun::TableUpdatePage) => Some(Menu::AnotherPage),
            _ => None,
        }
    }
}
const MIRRORS: &[Button] = &[b("Mirror in a line", Icon::Mirror, None, Run::Action("edit.mirror_line"))];
/// Number wires: the wires picked that have no number, or every one of the project.
const NUMBER_WIRES: Button = b("Number wires", Icon::Number, None, Run::Action("numbering.wires.unnumbered"));
const FIX_NUMBER: Button = b("Fix number", Icon::Number, None, Run::Action("wire.fix"));
const FREE_NUMBER: Button = b("Free number", Icon::Number, None, Run::Action("wire.free"));
const TAKE_OFF: Button = b("Take numbers off", Icon::Number, None, Run::Action("numbering.wires.takeoff"));
const WIRE_NUMBERS: &[Button] = &[
    b("This page only", Icon::Number, None, Run::Action("numbering.wires.page")),
    b("Renumber all", Icon::Number, None, Run::Action("numbering.wires")),
    b("Edit number", Icon::Number, None, Run::Action("wire.editnumber")),
    FIX_NUMBER,
    FREE_NUMBER,
    TAKE_OFF,
];

const fn label(name: &'static str, what: LabelShows, look: LookOrNone) -> Button {
    b(name, Icon::TextSlot, None, Run::Shell(ShellRun::PanelLabel(LabelRun::Look(what, look))))
}
const fn auto(name: &'static str, labels: LabelSet) -> Button {
    b(name, Icon::DeviceGrid, None, Run::Shell(ShellRun::PanelLabel(LabelRun::Auto(labels))))
}
const TAG_LOOKS: &[Button] = &[
    label("Inline", LabelShows::Tag, LookOrNone::Inline),
    label("Leader", LabelShows::Tag, LookOrNone::Leader),
    label("Balloon", LabelShows::Tag, LookOrNone::Balloon),
    label("Not shown", LabelShows::Tag, LookOrNone::None),
];
const BOM_REF_LOOKS: &[Button] = &[
    label("Balloon", LabelShows::BomRef, LookOrNone::Balloon),
    label("Leader", LabelShows::BomRef, LookOrNone::Leader),
    label("Inline", LabelShows::BomRef, LookOrNone::Inline),
    label("Not shown", LabelShows::BomRef, LookOrNone::None),
];
const AUTO_PLACE: &[Button] = &[auto("Tags", LabelSet::Tags), auto("BOM refs", LabelSet::BomRefs), auto("Tags and BOM refs", LabelSet::Both)];

/// What a button does to the row picked in the list shown ([`crate::workspace::rows`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowRun {
    /// Add a row: draw a device, or make a strip or a cable that is not drawn yet.
    Add,
    /// Place the next symbol of the device picked.
    Place,
    /// Another row like the one picked.
    Duplicate,
    /// Delete what the row is, in one undo step.
    Delete,
    /// Go to the page it is drawn on.
    ItsPage,
    /// Go to its place on the panel layout page.
    OnPanel,
}

/// What a Devices \u{25b8} Structure ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureRun {
    AddLocation,
    AddFunction,
    /// Remove the picked entry, when nothing uses it.
    Remove,
    /// Remove every entry nothing uses.
    RemoveUnused,
    /// Merge the picked entry into another, picked from the list.
    Merge,
    /// Type a new entry under the picked one, or beside it.
    AddUnder,
    AddBeside,
    /// Move the picked entry, with everything under it: up a level, under the one above it, or to an entry picked.
    MoveUp,
    MoveUnder,
    MoveTo,
    /// Make the picked entry the project's own.
    MakeDefault,
    /// Devices, searched for the picked entry.
    ShowDevices,
}

/// Why the parts list cannot be seen on its sheet from here.
const WHY_ON_SHEET: &str = "The list on its sheet comes later; Add to project makes its page in the book.";

/// What a Devices \u{25b8} Parts list ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartsRun {
    /// Group by part, or back by location.
    Group,
    /// Add an item that is on no page.
    Item,
    /// Write the list to a file.
    Export(TableExport),
}

/// What an Export button makes of the rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableExport {
    /// CSV: on the clipboard, or the Parts list as a file.
    #[default]
    Copy,
    /// An Excel workbook.
    Excel,
}

/// What a report page's ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportPageRun {
    /// Open the list the page is made from.
    List,
    /// The page's rows, as CSV or Excel.
    Export(TableExport),
    /// Its columns, group or filter: the page's Properties, at that line.
    Properties(crate::reports::to_page::Aspect),
}

/// What a Publish \u{25b8} Revisions ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevisionRun {
    /// Issue the pending revision without a release (the Revisions window asks first).
    Issue,
    /// Show the picked issued revision read-only.
    Reopen,
    /// Open the picked revision's release folder.
    OpenFolder,
    /// Go to Release's Revisions tab.
    Tab,
    /// List and mark what changed since the picked revision, or since the last one issued.
    Compare,
    /// Draw revision clouds round what changed since the last one issued.
    Clouds,
}

/// What a Library ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryRun {
    /// Edit the picked symbol (a built-in one as a project copy).
    Edit,
    /// Place the picked symbol on the page that was open.
    Place,
    /// Make a symbol of the lines picked on the page that was open, or picked there now.
    FromDrawing,
    /// A tool of the title block editor.
    Tool(Tool),
    /// Show sample values in the title block.
    Sample,
    /// Snap to the title block's millimetre grid.
    Snap,
    /// The title block's frame and zones.
    Frame,
    /// A new title block.
    NewBlock,
    /// A title block from a DXF.
    ImportDxf,
    /// The project's images.
    Images(ImagesRun),
}

/// What a Library \u{25b8} Images ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagesRun {
    /// A picture into the project.
    Add,
    /// Another picture for the picked image.
    Replace,
    /// The picked image out of the project.
    Remove,
    /// The picked image onto a page: it follows the pointer.
    Place,
    /// The first page or device that uses the picked image.
    GoTo,
    /// Pictures nothing needs any more out of the file.
    CleanUp,
}

/// What a Panels ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelsRun {
    /// Go to Panels ▸ Panels.
    Manager,
    /// Type a new location in Devices ▸ Structure.
    Location,
    /// Give the picked location an enclosure at the standard's size.
    Enclosure,
    /// Make the picked enclosure's layout page.
    Page,
    /// Open the picked enclosure's layout page.
    OnItsPage,
    /// Go to Panels ▸ 3D.
    Drawing,
    /// Open the layout page of the enclosure meant.
    Layout,
    /// Write the enclosure meant for a 3D program.
    Export,
    /// Take the panel as its 3D design has it.
    UpdateFrom3d,
    /// Stop following the 3D design.
    Detach,
    /// Follow the 3D design again.
    Follow,
}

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
}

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

/// What a Publish ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishRun {
    /// Make an output set, copy the one shown, type its name, or delete it.
    NewSet,
    DuplicateSet,
    RenameSet,
    DeleteSet,
    /// Tick every page of the set.
    TickAll,
    /// Tick only the pages changed since the last issued revision.
    ChangedOnly,
    /// Open Release for the pending revision.
    Release,
    /// Export the ticked pages as PDF, or as DXF, as the right side's Export does.
    ExportPdf,
    ExportDxf,
    /// Open the Print window on the ticked pages.
    Print,
}

/// What a Calculations ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcRun {
    /// Show the Peak column and count peaks against the limit.
    Peak,
    /// Count groups of loads that are never all on at once.
    Diversity,
    /// Show only the sources above the warn level.
    AboveWarn,
    /// Go to the page the picked source is drawn on.
    GoPage,
    /// Go to the picked enclosure's panel layout page.
    GoPanel,
    /// Go to the picked source on its panel page.
    SourceOnPanel,
}

/// What a PLC ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlcRun {
    /// Place a CPU or a bus coupler: a new node.
    AddNode,
    /// The picked node's address style and first bytes, in Properties.
    Addresses,
    /// Add a slot in the node's first free place, from the catalogue.
    AddSlot,
    /// Draw the picked slot on a page of its own, and go to the page it is drawn on.
    MakePage,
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

/// One button.
#[derive(Debug, Clone, Copy)]
pub struct Button {
    /// Its label, English or a message id (looked up where it is drawn).
    pub label: &'static str,
    pub icon: Icon,
    /// The id of its key in [`crate::shell::keymap`], if it has one: its key cap shows the key bound now, and a key that
    /// is not a tool or editing key of its own runs this button ([`crate::shell::keymap::Entry::ribbon`]).
    pub key: Option<&'static str>,
    pub run: Run,
    pub stand: Stand,
}

/// Where a button stands in its group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// In the row, for as long as its group is open.
    Row,
    /// In the row until the window is too narrow, then in the panel, before any group folds: 1 goes first.
    Until(u8),
    /// In the panel only.
    Panel,
}

/// One captioned group.
#[derive(Debug, Clone, Copy)]
pub struct Group {
    pub caption: &'static str,
    pub buttons: &'static [Button],
    /// Tool groups whose tools the caption's list adds.
    pub tools: &'static [ToolGroup],
    /// Folding order when the ribbon is too narrow: lowest folds first, and [`STAYS`] never.
    pub fold: u8,
}

/// The `fold` of a group that never becomes one button.
pub const STAYS: u8 = u8::MAX;

/// The type of the page shown, which names Draw's first tab and picks its groups.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PageType {
    #[default]
    Schematic,
    SingleLine,
    /// A generated page (a parts list, a terminal plan): nothing draws.
    Report,
    /// A panel layout page (shown in Panels ▸ Layout).
    Panel,
}

impl PageType {
    /// Draw's first tab's name on this page type, in the language shown.
    pub fn tab_label(self) -> &'static str {
        match self {
            PageType::Schematic => ecad_text_macros::tr!("terminal_strips.detail.schematic"),
            PageType::SingleLine => ecad_text_macros::tr!("page_types.single_line"),
            PageType::Report => ecad_text_macros::tr!("reports.list.report"),
            PageType::Panel => ecad_text_macros::tr!("commands.ribbon.layout_tab"),
        }
    }
}

const fn b(label: &'static str, icon: Icon, key: Option<&'static str>, run: Run) -> Button {
    Button { label, icon, key, run, stand: Stand::Row }
}
/// A button that is the first to go into its group's panel on a narrow window.
const fn early(label: &'static str, icon: Icon, run: Run) -> Button {
    until(1, b(label, icon, None, run))
}
/// A button that goes into its group's panel after every [`early`] one, before any group folds.
const fn next_early(label: &'static str, icon: Icon, run: Run) -> Button {
    until(2, b(label, icon, None, run))
}
/// `button`, in its group's row until `n`'s turn comes on a narrow window.
const fn until(n: u8, button: Button) -> Button {
    Button { stand: Stand::Until(n), ..button }
}
/// `button`, in its group's panel only.
const fn in_panel(button: Button) -> Button {
    Button { stand: Stand::Panel, ..button }
}
/// A button in its group's panel only, with no key.
const fn more(label: &'static str, icon: Icon, run: Run) -> Button {
    in_panel(b(label, icon, None, run))
}
const fn off(label: &'static str, icon: Icon, why: &'static str) -> Button {
    Button { label, icon, key: None, run: Run::Off(why), stand: Stand::Row }
}
const fn g(caption: &'static str, fold: u8, buttons: &'static [Button], tools: &'static [ToolGroup]) -> Group {
    Group { caption, buttons, tools, fold }
}

/// Why the tools the design shows and ECAD cannot do yet are greyed.
pub const WHY_WINDOWS: &str = "Editors in their own window come later.";
pub const WHY_REPORT_LINE: &str = "Picking a line of a report page comes later; Its manager opens the list.";
pub const WHY_SOLIDCRAFT: &str = "The SolidCraft link's update and compare come later.";
pub const WHY_LIBRARY: &str = "Library tools on the ribbon come later; the Library's own panel has them.";

const SPLIT: Button = b("Split", Icon::Table, None, Run::Shell(ShellRun::Split));
const DETACH: Button = off("Detach", Icon::Share, WHY_WINDOWS);
const NEW_WINDOW: Button = off("New window", Icon::NewPage, WHY_WINDOWS);
const EDITORS: Group = g("Editors", 1, &[SPLIT, DETACH, NEW_WINDOW], &[]);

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
        "Manager",
        2,
        &[
            b("Its manager", Icon::Table, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::List))),
            off("Row of this line", Icon::GoTo, WHY_REPORT_LINE),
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
    g(
        "Data",
        1,
        &[
            b("Export CSV", Icon::Share, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::Export(TableExport::Copy)))),
            b("Export Excel", Icon::Share, None, Run::Shell(ShellRun::ReportPage(ReportPageRun::Export(TableExport::Excel)))),
        ],
        &[],
    ),
];

/// Panels ▸ Layout (and a panel layout page's tools): mount, place, annotate, modify.
const LAYOUT: &[Group] = &[
    g("Views", 1, &[b("Views", Icon::Table, None, Run::Shell(ShellRun::Views))], &[]),
    g(
        "Mount",
        4,
        &[
            b("Rail", Icon::Line, Some("tool.rail"), Run::Group(ToolGroup::Rail)),
            b("Trunking", Icon::Rectangle, Some("tool.trunking"), Run::Group(ToolGroup::Trunking)),
            b("Cut-out", Icon::Circle, Some("tool.cutout"), Run::Group(ToolGroup::CutOut)),
            b("Fitted plate", Icon::Rectangle, None, Run::Action("panel.fitted_plate")),
        ],
        &[ToolGroup::Rail, ToolGroup::Trunking, ToolGroup::CutOut],
    ),
    g(
        "Place",
        3,
        &[b("From list", Icon::Pin, None, Run::Action("panel.place")), b("By tag", Icon::Pin, None, Run::Action("panel.place_tag"))],
        &[ToolGroup::PanelDevice],
    ),
    g(
        "Labels",
        3,
        &[
            b("Tag", Icon::TextSlot, None, Run::Menu(Menu::Tag)),
            b("BOM ref", Icon::ConnectionPoint, None, Run::Menu(Menu::BomRef)),
            b("Auto place", Icon::DeviceGrid, None, Run::Menu(Menu::AutoPlace)),
        ],
        &[],
    ),
    g(
        "Annotate",
        2,
        &[
            b("Dimension", Icon::Polyline, Some("tool.dimension"), Run::Group(ToolGroup::Dimension)),
            b("Text", Icon::Text, Some("tool.text"), Run::Group(ToolGroup::Text)),
            b("Line", Icon::Pencil, None, Run::Group(ToolGroup::Draw)),
            next_early("Image", Icon::Image, Run::Action("draw.image")),
        ],
        &[ToolGroup::Dimension, ToolGroup::Text, ToolGroup::Draw],
    ),
    g(
        "Modify",
        0,
        &[
            b("Move", Icon::Move, Some("edit.move"), Run::Action("panel.move")),
            b("Copy", Icon::Duplicate, None, Run::Action("panel.copy")),
            b("Array on panel", Icon::DeviceGrid, None, Run::Action("panel.array")),
            b("Rotate", Icon::Rotate, Some("action.rotate"), Run::Action("panel.rotate")),
            b("Mirror X", Icon::Mirror, Some("action.mirror"), Run::Action("edit.mirror")),
            b("Mirror Y", Icon::Mirror, None, Run::Action("edit.mirror_y")),
            b("Edit", Icon::Edit, Some("edit.properties"), Run::Shell(ShellRun::Properties)),
            more("Close up", Icon::Collapse, Run::Action("footprint.closeup")),
        ],
        &[ToolGroup::Modify],
    ),
    g(
        "This panel",
        1,
        &[
            next_early("In Panels", Icon::Table, Run::Shell(ShellRun::Panels(PanelsRun::Manager))),
            b("Drawing from 3D", Icon::Cube, None, Run::Shell(ShellRun::Panels(PanelsRun::Drawing))),
            next_early("Other views", Icon::GoTo, Run::Action("footprint.goto")),
            early("Delete enclosure", Icon::Delete, Run::Shell(ShellRun::DeleteEnclosure)),
        ],
        &[],
    ),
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
    g(
        "Go",
        3,
        &[
            b("Next", Icon::ChevronRight, Some("check.next"), Run::Shell(ShellRun::StepCheck(true))),
            b("Previous", Icon::ChevronLeft, Some("check.previous"), Run::Shell(ShellRun::StepCheck(false))),
        ],
        &[],
    ),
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

/// The panels at the side of the window, by message id: in English they share **Panels** with the cabinets, in French and
/// German they do not.
pub(crate) const SIDE_PANELS: &str = "shell.ribbon.side_panels";

/// Every workspace's View tab.
const VIEW: &[Group] = &[
    g(
        "Display",
        4,
        &[
            b("Grid", Icon::Grid, None, Run::Shell(ShellRun::Mode("grid"))),
            b("Snap", Icon::Snap, None, Run::Shell(ShellRun::Mode("snap"))),
            b("Ortho", Icon::Ortho, None, Run::Shell(ShellRun::Mode("ortho"))),
            b("Points", Icon::ConnectionPoint, None, Run::Shell(ShellRun::Mode("points"))),
            early("Show hidden text", Icon::Eye, Run::Shell(ShellRun::Mode("hiddentext"))),
        ],
        &[],
    ),
    g(
        SIDE_PANELS,
        3,
        &[
            b(SIDE_PANELS, Icon::Properties, None, Run::Shell(ShellRun::SidePanels)),
            b("Checks", Icon::Checks, Some("check.checks"), Run::Shell(ShellRun::Checks)),
            b("Filters", Icon::Filter, None, Run::Shell(ShellRun::Filters)),
        ],
        &[],
    ),
    g(
        "Measure",
        3,
        &[
            b("Distance", Icon::Polyline, Some("measure.distance"), Run::Action("measure.distance")),
            b("Area", Icon::Rectangle, Some("measure.area"), Run::Action("measure.area")),
        ],
        &[],
    ),
    g(
        "Navigate",
        2,
        &[
            b("Zoom to selection", Icon::Search, Some("zoom_selection"), Run::Shell(ShellRun::ZoomSelection)),
            b("Fit", Icon::Fit, Some("fit"), Run::Shell(ShellRun::Fit)),
        ],
        &[],
    ),
    EDITORS,
];

const ADD_ROW: Button = b("Add", Icon::Plus, None, Run::Shell(ShellRun::Row(RowRun::Add)));
const DUPLICATE_ROW: Button = b("Duplicate", Icon::Duplicate, Some("action.duplicate"), Run::Shell(ShellRun::Row(RowRun::Duplicate)));
const DELETE_ROW: Button = b("Delete", Icon::Delete, Some("action.delete"), Run::Shell(ShellRun::Row(RowRun::Delete)));
/// A list's row tools, on the row picked in it.
const ROWS: Group = g("Rows", 4, &[ADD_ROW, DUPLICATE_ROW, DELETE_ROW], &[]);
/// The Devices list's row tools: Place draws what the device picked has still to draw.
const DEVICE_ROWS: Group =
    g("Rows", 4, &[ADD_ROW, b("Place", Icon::Pin, None, Run::Shell(ShellRun::Row(RowRun::Place))), DUPLICATE_ROW, DELETE_ROW], &[]);
const SHOW: Group = g(
    "Show",
    3,
    &[b("Group", Icon::Number, None, Run::Shell(ShellRun::TableGroup)), b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns))],
    &[],
);
/// The shown rows as a file: its list has CSV and Excel.
const EXPORT: Button = b("Export", Icon::Share, None, Run::Menu(Menu::Export));
const TABLE_CSV: Button = b("CSV", Icon::Share, None, Run::Shell(ShellRun::TableExport(TableExport::Copy)));
const TABLE_EXCEL: Button = b("Excel", Icon::Table, None, Run::Shell(ShellRun::TableExport(TableExport::Excel)));
const PARTS_CSV: Button = b("CSV", Icon::Share, None, Run::Shell(ShellRun::Parts(PartsRun::Export(TableExport::Copy))));
const PARTS_EXCEL: Button = b("Excel", Icon::Table, None, Run::Shell(ShellRun::Parts(PartsRun::Export(TableExport::Excel))));
const DATA: Group = g("Data", 2, &[off("Import", Icon::Folder, WHY_IMPORT), EXPORT], &[]);
/// An I/O list comes in here as well as going out.
const IO_DATA: Group = g("Data", 2, &[b("Import I/O list", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Io))), EXPORT], &[]);
/// A device list comes in here as well as going out.
const DEVICE_DATA: Group = g("Data", 2, &[b("Import", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Devices))), EXPORT], &[]);
/// Why the tables' Import is greyed.
const WHY_IMPORT: &str = "Importing a list comes later.";
const GO_TO: Group = g(
    "Go to",
    3,
    &[
        b("Its page", Icon::GoTo, None, Run::Shell(ShellRun::Row(RowRun::ItsPage))),
        b("On panel", Icon::Rectangle, None, Run::Shell(ShellRun::Row(RowRun::OnPanel))),
    ],
    &[],
);
/// A table as a page of the book: this is its report.
const REPORT_GROUP: Group = g("Report", 1, &[ADD_PAGE, LABELS], &[]);
const ADD_PAGE: Button = b("Add to project", Icon::NewPage, None, Run::Shell(ShellRun::TableAddPage));
/// [`REPORT_GROUP`] of a list that a page shows already; Add to project is in its list, for another page.
const REPORT_UPDATE: Group = g("Report", 1, &[b("Update page", Icon::NewPage, None, Run::Shell(ShellRun::TableUpdatePage)), LABELS], &[]);
/// The labels of the whole project, for the label printer.
const LABELS: Button = b("Labels", Icon::Number, None, Run::Shell(ShellRun::Labels));
const TABLE: &[Group] = &[DEVICE_ROWS, SHOW, DEVICE_DATA, REPORT_GROUP, GO_TO, EDITORS];
/// [`TABLE`] of Devices once a page shows the device list.
pub const DEVICES_ON_PAGE: &[Group] = &[DEVICE_ROWS, SHOW, DEVICE_DATA, REPORT_UPDATE, GO_TO, EDITORS];

/// The groups of `tab` in `workspace`, on a page of `page` type (Draw's first tab).
pub fn groups(workspace: Workspace, tab: Tab, page: PageType) -> &'static [Group] {
    match (workspace, tab) {
        (_, Tab::View) => VIEW,
        (Workspace::Draw, Tab::Page) => match page {
            PageType::Schematic => SCHEMATIC,
            PageType::SingleLine => SINGLE_LINE,
            PageType::Report => REPORT,
            PageType::Panel => LAYOUT,
        },
        (Workspace::Draw, Tab::Pages) => PAGES,
        (Workspace::Draw, Tab::Check) => CHECK,
        (Workspace::Panels, Tab::Layout) => LAYOUT,
        (Workspace::Panels, Tab::PanelsManager) => PANELS_MANAGER,
        (Workspace::Panels, Tab::ThreeD) => THREE_D,
        (Workspace::Devices, Tab::Structure) => STRUCTURE,
        (Workspace::Devices, Tab::PartsList) => PARTS_LIST,
        (Workspace::Wiring, Tab::Wires) => WIRES,
        (Workspace::Wiring, Tab::Cables) => CABLES,
        (Workspace::Wiring, Tab::Potentials) => POTENTIALS,
        (Workspace::Plc, Tab::Network) => NETWORK,
        (Workspace::Plc, Tab::Cards) => PLC,
        (Workspace::Calculations, Tab::Power) => POWER,
        (Workspace::Calculations, Tab::Heat) => HEAT,
        (Workspace::Release, Tab::Publish) => OUTPUT,
        (Workspace::Release, Tab::Revisions) => REVISIONS,
        (Workspace::Library, Tab::Parts) => LIBRARY_PARTS,
        (Workspace::Library, Tab::TitleBlocks) => TITLE_BLOCKS,
        (Workspace::Library, Tab::Images) => IMAGES,
        (Workspace::Library, _) => LIBRARY,
        (Workspace::Terminals, Tab::Strips) => TERMINALS,
        (Workspace::Terminals, Tab::Connectors | Tab::TerminalList) | (Workspace::Plc, Tab::IoList) => PLAIN,
        _ => TABLE,
    }
}

/// Terminals ▸ Strips: a new strip, the row picked (a strip or a terminal of it), its links and accessories, then the
/// tables' own.
const TERMINALS: &[Group] = &[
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
        "Rows",
        4,
        &[
            b("Insert", Icon::Plus, None, Run::Shell(ShellRun::Terminals(TerminalsRun::Insert))),
            b("Paste", Icon::Paste, Some("action.paste"), Run::Shell(ShellRun::Terminals(TerminalsRun::Paste))),
            DUPLICATE_ROW,
            DELETE_ROW,
            b("Move up", Icon::ChevronUp, None, Run::Shell(ShellRun::Terminals(TerminalsRun::MoveUp))),
            b("Move down", Icon::ChevronDown, None, Run::Shell(ShellRun::Terminals(TerminalsRun::MoveDown))),
            b("Swap top and bottom", Icon::Mirror, None, Run::Shell(ShellRun::Terminals(TerminalsRun::Swap))),
            b("Promote", Icon::ChevronsLeft, None, Run::Shell(ShellRun::Terminals(TerminalsRun::Promote))),
            b("Demote", Icon::ChevronsRight, None, Run::Shell(ShellRun::Terminals(TerminalsRun::Demote))),
            early("Make strip position", Icon::TerminalBlock, Run::Shell(ShellRun::Terminals(TerminalsRun::ToPosition))),
        ],
        &[],
    ),
    g(
        "Connect",
        3,
        &[
            b("Jumper bar", Icon::Connect, None, Run::Shell(ShellRun::Terminals(TerminalsRun::JumperBar))),
            b("Remove jumper bar", Icon::Disconnect, None, Run::Shell(ShellRun::Terminals(TerminalsRun::RemoveJumperBar))),
            b("Accessory", Icon::Pin, None, Run::Shell(ShellRun::Terminals(TerminalsRun::Accessory))),
            b("Place by rule", Icon::Checks, None, Run::Shell(ShellRun::Terminals(TerminalsRun::PlaceByRule))),
        ],
        &[],
    ),
    SHOW,
    DATA,
    g("Report", 1, &[LABELS], &[]),
    GO_TO,
    EDITORS,
];

/// Devices ▸ Parts list: put it in the book, then the tables' own.
const PARTS_LIST: &[Group] = &[
    g("Rows", 4, &[b("Item", Icon::Plus, None, Run::Shell(ShellRun::Parts(PartsRun::Item)))], &[]),
    g(
        "Show",
        3,
        &[b("By part", Icon::Number, None, Run::Shell(ShellRun::Parts(PartsRun::Group))), off("On the sheet", Icon::NewPage, WHY_ON_SHEET)],
        &[],
    ),
    g("Data", 2, &[b("Export", Icon::Share, None, Run::Menu(Menu::ExportParts))], &[]),
    REPORT_GROUP,
    EDITORS,
];

/// Wiring ▸ Wires: wires are drawn, not added here, so Add and Duplicate are greyed and say so.
const WIRES: &[Group] = &[ROWS, WIRES_NUMBER, WIRES_SHOW, WIRES_DATA, REPORT_GROUP, GO_TO, EDITORS];
const WIRES_NUMBER: Group = g(
    "Number",
    4,
    &[
        b("Number wires", Icon::Number, None, Run::Shell(ShellRun::NumberWires)),
        b("Renumber", Icon::Number, None, Run::Shell(ShellRun::RenumberWires)),
    ],
    &[],
);
const WIRES_SHOW: Group = g("Show", 3, &[b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns))], &[]);
const WIRES_DATA: Group = g("Data", 2, &[b("Import", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Wires))), EXPORT], &[]);

/// [`WIRES`] once a page shows the wire list.
pub const WIRES_ON_PAGE: &[Group] = &[ROWS, WIRES_NUMBER, WIRES_SHOW, WIRES_DATA, REPORT_UPDATE, GO_TO, EDITORS];

/// [`CABLES`] once a page shows the cable list.
pub const CABLES_ON_PAGE: &[Group] = &[CABLE, CABLES_DETAIL, CABLES_SHOW, CABLES_DATA, REPORT_UPDATE, GO_TO, EDITORS];

/// A list that is read only (Terminals ▸ Connectors and Terminal list, PLC ▸ I/O list): the list, its page and its row's
/// drawing.
const PLAIN: &[Group] = &[CABLES_SHOW, LIST_DATA, REPORT_GROUP, GO_TO, EDITORS];
/// [`PLAIN`] once a page shows the list.
pub const PLAIN_ON_PAGE: &[Group] = &[CABLES_SHOW, LIST_DATA, REPORT_UPDATE, GO_TO, EDITORS];
/// A list that only goes out.
const LIST_DATA: Group = g("Data", 1, &[EXPORT], &[]);

/// Wiring ▸ Cables: add or assign a cable, turn and go to the one picked, then the table's own.
const CABLES: &[Group] = &[CABLE, CABLES_DETAIL, CABLES_SHOW, CABLES_DATA, REPORT_GROUP, GO_TO, EDITORS];
const CABLE: Group = g(
    "Cable",
    4,
    &[
        b("Add cable", Icon::Plus, None, Run::Shell(ShellRun::Row(RowRun::Add))),
        DUPLICATE_ROW,
        b("Assign", Icon::CableBundle, None, Run::Shell(ShellRun::Cable(CableRun::Assign))),
        b("Add core", Icon::Plus, None, Run::Shell(ShellRun::Cable(CableRun::AddCore))),
        b("Remove", Icon::Delete, Some("action.delete"), Run::Shell(ShellRun::Row(RowRun::Delete))),
        b("Mark spare", Icon::Minus, None, Run::Shell(ShellRun::Cable(CableRun::Spare))),
    ],
    &[],
);
const CABLES_DETAIL: Group = g("Detail", 2, &[b("Swap ends", Icon::Mirror, None, Run::Shell(ShellRun::Cable(CableRun::Swap)))], &[]);
const CABLES_SHOW: Group = g("Show", 2, &[b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns))], &[]);
const CABLES_DATA: Group = g("Data", 1, &[b("Import", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Cables))), EXPORT], &[]);

/// Wiring ▸ Potentials: add and remove; its cells are typed in the table.
const POTENTIALS: &[Group] = &[
    g(
        "Potential",
        2,
        &[
            b("Add potential", Icon::Plus, None, Run::Shell(ShellRun::Potential(true))),
            b("Remove", Icon::Delete, None, Run::Shell(ShellRun::Potential(false))),
        ],
        &[],
    ),
    EDITORS,
];

/// Calculations ▸ Power: what the table counts and shows, where to go, then the tables' own.
const POWER: &[Group] = &[
    g(
        "Show",
        4,
        &[
            b("Peak", Icon::Eye, None, Run::Shell(ShellRun::Calc(CalcRun::Peak))),
            b("Diversity", Icon::Number, None, Run::Shell(ShellRun::Calc(CalcRun::Diversity))),
            b("Above warn", Icon::Filter, None, Run::Shell(ShellRun::Calc(CalcRun::AboveWarn))),
        ],
        &[],
    ),
    g(
        "Go",
        3,
        &[
            b("On its page", Icon::GoTo, None, Run::Shell(ShellRun::Calc(CalcRun::GoPage))),
            b("In Panels", Icon::Rectangle, None, Run::Shell(ShellRun::Calc(CalcRun::SourceOnPanel))),
        ],
        &[],
    ),
    g("Data", 2, &[b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns)), EXPORT], &[]),
    EDITORS,
];

/// Calculations ▸ Heat: where to go, then the tables' own.
const HEAT: &[Group] = &[
    g("Go", 3, &[b("In Panels", Icon::Rectangle, None, Run::Shell(ShellRun::Calc(CalcRun::GoPanel)))], &[]),
    g("Data", 2, &[b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns)), EXPORT], &[]),
    EDITORS,
];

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
            b("Make its page", Icon::NewPage, None, Run::Shell(ShellRun::Plc(PlcRun::MakePage))),
            b("Go to its page", Icon::GoTo, None, Run::Shell(ShellRun::Plc(PlcRun::GoPage))),
        ],
        &[],
    ),
    // The node or the slot picked. Del is left out: with a channel picked it would take the whole slot.
    g(
        "Rows",
        5,
        &[
            DUPLICATE_ROW,
            b("Delete", Icon::Delete, None, Run::Shell(ShellRun::Row(RowRun::Delete))),
            b("On panel", Icon::Rectangle, None, Run::Shell(ShellRun::Row(RowRun::OnPanel))),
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
    g("Show", 2, &[b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns))], &[]),
    IO_DATA,
    REPORT_GROUP,
    EDITORS,
];

/// Panels ▸ Panels: the picked location's enclosure and its pages. Rails, trunking and devices are drawn on
/// the layout page.
const PANELS_MANAGER: &[Group] = &[
    g(
        "Locations",
        3,
        &[
            b("Location", Icon::Plus, None, Run::Shell(ShellRun::Panels(PanelsRun::Location))),
            b("Enclosure", Icon::Rectangle, None, Run::Shell(ShellRun::Panels(PanelsRun::Enclosure))),
            early("Delete enclosure", Icon::Delete, Run::Shell(ShellRun::DeleteEnclosure)),
        ],
        &[],
    ),
    g(
        "Pages",
        2,
        &[
            b("Panel page", Icon::Plus, None, Run::Shell(ShellRun::Panels(PanelsRun::Page))),
            b("On its page", Icon::GoTo, None, Run::Shell(ShellRun::Panels(PanelsRun::OnItsPage))),
            b("Drawing from 3D", Icon::Cube, None, Run::Shell(ShellRun::Panels(PanelsRun::Drawing))),
        ],
        &[],
    ),
    REPORT_GROUP,
    EDITORS,
];

/// Panels ▸ 3D: a panel's way to its 3D design and back onto its layout page.
const THREE_D: &[Group] = &[
    g(
        "SolidCraft",
        3,
        &[
            b("Export for 3D", Icon::Share, None, Run::Shell(ShellRun::Panels(PanelsRun::Export))),
            b("Update from 3D", Icon::History, None, Run::Shell(ShellRun::Panels(PanelsRun::UpdateFrom3d))),
            off("Send", Icon::Share, WHY_SOLIDCRAFT),
            off("Open 3D", Icon::Cube, WHY_SOLIDCRAFT),
        ],
        &[],
    ),
    g(
        "3D link",
        2,
        &[
            b("Detach from 3D", Icon::Disconnect, None, Run::Shell(ShellRun::Panels(PanelsRun::Detach))),
            b("Follow 3D again", Icon::Connect, None, Run::Shell(ShellRun::Panels(PanelsRun::Follow))),
        ],
        &[],
    ),
    g(
        "This panel",
        1,
        &[
            b("In Panels", Icon::Table, None, Run::Shell(ShellRun::Panels(PanelsRun::Manager))),
            b("Layout page", Icon::GoTo, None, Run::Shell(ShellRun::Panels(PanelsRun::Layout))),
        ],
        &[],
    ),
];

/// Devices \u{25b8} Structure: the two lists' own commands, on the list last clicked in.
const STRUCTURE: &[Group] = &[
    g(
        "Add",
        3,
        &[
            b("Location", Icon::Plus, None, Run::Shell(ShellRun::Structure(StructureRun::AddLocation))),
            b("Function", Icon::Plus, None, Run::Shell(ShellRun::Structure(StructureRun::AddFunction))),
        ],
        &[],
    ),
    g(
        "Entry",
        2,
        &[
            b("Merge into", Icon::Connect, None, Run::Shell(ShellRun::Structure(StructureRun::Merge))),
            b("Remove", Icon::Delete, Some("action.delete"), Run::Shell(ShellRun::Structure(StructureRun::Remove))),
            b("Remove unused", Icon::Delete, None, Run::Shell(ShellRun::Structure(StructureRun::RemoveUnused))),
        ],
        &[],
    ),
    EDITORS,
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
    g("Show", 2, &[b("Columns", Icon::Table, None, Run::Shell(ShellRun::TableColumns))], &[]),
    g("Data", 1, &[EXPORT], &[]),
    EDITORS,
];

const OUTPUT: &[Group] = &[
    g(
        "Sets",
        0,
        &[
            b("New set", Icon::Plus, None, Run::Shell(ShellRun::Publish(PublishRun::NewSet))),
            b("Duplicate", Icon::Duplicate, None, Run::Shell(ShellRun::Publish(PublishRun::DuplicateSet))),
            b("Rename", Icon::Edit, None, Run::Shell(ShellRun::Publish(PublishRun::RenameSet))),
            b("Delete", Icon::Delete, None, Run::Shell(ShellRun::Publish(PublishRun::DeleteSet))),
        ],
        &[],
    ),
    g(
        "Pages",
        3,
        &[
            b("Tick all", Icon::Checks, None, Run::Shell(ShellRun::Publish(PublishRun::TickAll))),
            b("Changed only", Icon::Filter, None, Run::Shell(ShellRun::Publish(PublishRun::ChangedOnly))),
        ],
        &[],
    ),
    g(
        "Export",
        4,
        &[
            b("PDF", Icon::Share, None, Run::Shell(ShellRun::Publish(PublishRun::ExportPdf))),
            b("DXF", Icon::Share, None, Run::Shell(ShellRun::Publish(PublishRun::ExportDxf))),
            LABELS,
            b("Print", Icon::Share, None, Run::Shell(ShellRun::Publish(PublishRun::Print))),
        ],
        &[],
    ),
    // Release and Compare are Publish \u{25b8} Revisions'.
    g("Revision", 1, &[b("Revisions", Icon::History, None, Run::Shell(ShellRun::Revision(RevisionRun::Tab)))], &[]),
];

/// Publish \u{25b8} Revisions: the pending revision is typed in its row; these act on it or on the picked one.
const REVISIONS: &[Group] = &[
    g(
        "Pending",
        3,
        &[
            b("Release", Icon::Checks, None, Run::Shell(ShellRun::Publish(PublishRun::Release))),
            b("Issue", Icon::Number, None, Run::Shell(ShellRun::Revision(RevisionRun::Issue))),
        ],
        &[],
    ),
    g(
        "Issued",
        2,
        &[
            b("Reopen", Icon::Eye, None, Run::Shell(ShellRun::Revision(RevisionRun::Reopen))),
            b("Open folder", Icon::Folder, None, Run::Shell(ShellRun::Revision(RevisionRun::OpenFolder))),
        ],
        &[],
    ),
    g(
        "History",
        1,
        &[
            b("History", Icon::History, None, Run::Shell(ShellRun::Panel(LeftTab::History))),
            b("Compare", Icon::History, None, Run::Shell(ShellRun::Revision(RevisionRun::Compare))),
            b("Cloud what changed", Icon::Cloud, None, Run::Shell(ShellRun::Revision(RevisionRun::Clouds))),
        ],
        &[],
    ),
];

/// Why a shared library cannot be opened.
const WHY_ECADLIB: &str = "Shared libraries come later.";

/// Library \u{25b8} Symbols.
const LIBRARY: &[Group] = &[
    g(
        "New",
        3,
        &[
            b("Symbol", Icon::NewSymbol, None, Run::Action("symbol.new")),
            b("Symbol from drawing", Icon::Pencil, None, Run::Shell(ShellRun::Library(LibraryRun::FromDrawing))),
            off("Open .ecadlib", Icon::Folder, WHY_ECADLIB),
        ],
        &[],
    ),
    g(
        "Symbol",
        2,
        &[
            b("Edit", Icon::Edit, None, Run::Shell(ShellRun::Library(LibraryRun::Edit))),
            b("Place", Icon::Pin, None, Run::Shell(ShellRun::Library(LibraryRun::Place))),
        ],
        &[],
    ),
    g("Find", 1, &[b("Find symbol", Icon::Search, None, Run::Action("find.symbol"))], &[]),
];

/// Library \u{25b8} Parts: read from the project until the catalogue comes.
const LIBRARY_PARTS: &[Group] = &[g("New", 1, &[off("Part", Icon::Plus, WHY_LIBRARY)], &[])];

const fn images(run: ImagesRun) -> Run {
    Run::Shell(ShellRun::Library(LibraryRun::Images(run)))
}

/// Library \u{25b8} Images: the pictures the project keeps.
const IMAGES: &[Group] = &[
    g("New", 3, &[b("Add image", Icon::Plus, None, images(ImagesRun::Add))], &[]),
    g(
        "Image",
        2,
        &[
            b("Place", Icon::Pin, None, images(ImagesRun::Place)),
            b("Go to", Icon::GoTo, None, images(ImagesRun::GoTo)),
            b("Replace", Icon::Folder, None, images(ImagesRun::Replace)),
            b("Remove", Icon::Delete, None, images(ImagesRun::Remove)),
        ],
        &[],
    ),
    g("File", 1, &[b("Clean up", Icon::Checks, None, images(ImagesRun::CleanUp))], &[]),
];

/// Library \u{25b8} Title blocks: the editor's tools.
const TITLE_BLOCKS: &[Group] = &[
    g(
        "New",
        4,
        &[
            b("Title block", Icon::Plus, None, Run::Shell(ShellRun::Library(LibraryRun::NewBlock))),
            b("Import DXF", Icon::Folder, None, Run::Shell(ShellRun::Library(LibraryRun::ImportDxf))),
        ],
        &[],
    ),
    g(
        "Draw",
        3,
        &[
            b("Select", Icon::Select, Some("titleblock.select"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Select)))),
            b("Line", Icon::Line, Some("titleblock.line"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Line)))),
            early("Polyline", Icon::Polyline, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Polyline)))),
            b("Rectangle", Icon::Rectangle, None, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Rectangle)))),
            early("Circle", Icon::Circle, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Circle)))),
            early("Arc", Icon::Arc, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Arc)))),
            b("Text", Icon::Text, Some("titleblock.text"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Text)))),
            b("Field", Icon::Table, Some("titleblock.field"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Field)))),
            b("Logo", Icon::Folder, Some("titleblock.logo"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Logo)))),
        ],
        &[],
    ),
    g(
        "Modify",
        5,
        &[
            b("Move", Icon::Move, None, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Move)))),
            b("Copy", Icon::Duplicate, None, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Copy)))),
            b("Rotate", Icon::Rotate, Some("action.rotate"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Rotate)))),
            b("Mirror X", Icon::Mirror, Some("action.mirror"), Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::MirrorX)))),
            early("Mirror Y", Icon::Mirror, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::MirrorY)))),
            early("Mirror in a line", Icon::Mirror, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::MirrorLine)))),
            next_early("Trim", Icon::Disconnect, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Trim)))),
            next_early("Extend", Icon::Line, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Extend)))),
            early("Align in a row", Icon::TerminalBlock, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::AlignRow)))),
            early("Align in a column", Icon::TerminalBlockPin, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::AlignColumn)))),
            early("Array", Icon::DeviceGrid, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Array)))),
            early("Match properties", Icon::Properties, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Match)))),
            early("Fillet", Icon::Arc, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Fillet)))),
            early("Chamfer", Icon::Polyline, Run::Shell(ShellRun::Library(LibraryRun::Tool(Tool::Chamfer)))),
        ],
        &[],
    ),
    g(
        "Show",
        2,
        &[
            b("Sample values", Icon::Eye, None, Run::Shell(ShellRun::Library(LibraryRun::Sample))),
            b("Snap 1 mm", Icon::Snap, None, Run::Shell(ShellRun::Library(LibraryRun::Snap))),
        ],
        &[],
    ),
    g("Sheet", 1, &[b("Frame", Icon::NewPage, None, Run::Shell(ShellRun::Library(LibraryRun::Frame)))], &[]),
];

/// Every group of every tab, for the tests.
pub fn all() -> impl Iterator<Item = &'static Group> {
    [
        SCHEMATIC,
        SINGLE_LINE,
        REPORT,
        LAYOUT,
        PAGES,
        CHECK,
        VIEW,
        TABLE,
        TERMINALS,
        PLC,
        PANELS_MANAGER,
        THREE_D,
        STRUCTURE,
        NETWORK,
        OUTPUT,
        REVISIONS,
        LIBRARY,
        LIBRARY_PARTS,
        TITLE_BLOCKS,
        IMAGES,
        PARTS_LIST,
        WIRES,
        CABLES,
        POTENTIALS,
        POWER,
        HEAT,
    ]
    .into_iter()
    .flatten()
}
