//! The ribbon's contents: for each workspace's tab, its captioned groups of buttons. Like the action
//! table ([`crate::commands::actions`]) this is data and defines no command: a button names an
//! action, a tool group (its last-used tool, as the tool strip's group button did), a shell command
//! the window runs ([`ShellRun`]). What is not built has no button.
//! A test checks every action named is in the action table.
//!
//! Each workspace has a file of its own: its tabs, what only its buttons run and how an agent does the same. What every
//! list has is in `lists.rs`, and the View tab in `view.rs`. A new workspace is one file, its arm in [`groups`] and its
//! line in [`all`].
//!
//! A group has a fixed row of buttons on the ribbon and a panel under its caption with the rest of it: the buttons that
//! are never in the row ([`Stand::Panel`]), those a narrow window sent there, and the tools of the tool groups it lists.
//! Draw's tabs have every command in a row, so their captions open nothing on a full screen.
//! What stands in the row of every tab fits at 1920 x 1080. When the ribbon is too narrow, buttons go into
//! their groups' panels in the order of their [`Stand::Until`], then groups fold into their caption button in the order of
//! their `fold` (lowest first), and nothing is cut. A group that [`STAYS`] keeps the rest of its row at any width.
//! The groups used all day fold last.

mod calculations;
mod devices;
mod draw;
mod library;
mod lists;
mod panels;
mod plc;
mod release;
mod simulation;
mod terminals;
mod view;
mod wiring;

pub use calculations::CalcRun;
pub use devices::{DEVICES_ON_PAGE, PARTS_LIST_ON_PAGE, PURCHASE_LIST_ON_PAGE, PartsRun, StructureRun};
pub use draw::ReportPageRun;
pub use library::{BuilderRun, ImagesRun, LibrariesRun, LibraryRun, PANEL_SIDE, SYMBOL_SIDE, TITLE_BLOCK_BUILT_IN, WORKS_SIDE};
pub use lists::{PLAIN_ON_PAGE, RowRun, TableExport};
pub use panels::{DetailPart, LabelRun, ManageRun, PanelsRun};
pub use plc::{IO_LIST_ON_PAGE, PLC_JOINED, PlcRun};
pub use release::{PublishRun, RevisionRun};
pub use simulation::{LIVE_JOINED, MANAGE_PLC, MANAGE_PLC_JOINED, MANAGE_RESULTS, MANAGE_SETTINGS, PlcLinkRun, SimulationRun};
pub use terminals::{TerminalsPart, TerminalsRun};
pub(crate) use view::SIDE_PANELS;
pub use wiring::{CABLES_ON_PAGE, CableRun, WIRES_ON_PAGE, WireTypeRun};

use devices::PARTS_CSV_FILE;
use draw::{MIRRORS, REPORT_CSV, REPORT_EXCEL, WIRE_NUMBERS};
use lists::{ADD_PAGE, TABLE_CSV, TABLE_EXCEL};
use panels::{AUTO_PLACE, BOM_REF_LOOKS, TAG_LOOKS};
use view::VIEW;
use wiring::{FIX_NUMBER, FREE_NUMBER, TAKE_OFF};

use ecad_electrical::lists::columns::ListKind;
use ecad_widgets::Icon;

use crate::commands::actions::ToolGroup;
use crate::shell::{LeftTab, Tab, Workspace};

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
    /// Settings ▸ Sheets.
    SheetSettings,
    /// Settings ▸ Project.
    ProjectInfo,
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
    /// Go to Release ▸ Labels: the files for the label printer.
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
    /// One of Wiring ▸ Wire types' own actions.
    WireType(WireTypeRun),
    /// Group the shown table by its next groupable column, then by none.
    TableGroup,
    /// One of Panels' own actions.
    Panels(PanelsRun),
    /// Something done to what is picked in Panels ▸ Manage.
    Manage(ManageRun),
    /// Show or hide what Panels ▸ 3D says about the link.
    AboutLink,
    /// Ask whether to delete the enclosure of the page shown, or the one picked in Panels.
    DeleteEnclosure,
    /// Label what is picked on a panel layout page, or everything on it.
    PanelLabel(LabelRun),
    /// One of the Library's own actions.
    Library(LibraryRun),
    /// One of Publish \u{25b8} Revisions' own actions.
    Revision(RevisionRun),
    /// One of Devices \u{25b8} Parts list's and Purchase list's own actions.
    Parts(PartsRun),
    /// One of Devices \u{25b8} Structure's own actions.
    Structure(StructureRun),
    /// One of Simulation's own actions.
    Simulation(SimulationRun),
}

/// A ribbon button's own list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Tag,
    BomRef,
    AutoPlace,
    /// The shown table's rows, as CSV or Excel.
    Export,
    /// The same of a list of parts, and the list as a CSV file.
    ExportParts,
    /// The rows of the report page shown, as CSV or Excel.
    ExportReport,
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
                TableExport::Copy => g("Export", 0, &[TABLE_CSV, TABLE_EXCEL, PARTS_CSV_FILE], &[]),
                TableExport::Excel => g("Export", 0, &[TABLE_EXCEL, TABLE_CSV, PARTS_CSV_FILE], &[]),
            },
            Menu::ExportReport => match last {
                TableExport::Copy => g("Export", 0, &[REPORT_CSV, REPORT_EXCEL], &[]),
                TableExport::Excel => g("Export", 0, &[REPORT_EXCEL, REPORT_CSV], &[]),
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
    /// Whether the caption's list also has what a right-click on a button offers ([`Run::more`]): not where that has buttons
    /// of its own on a tab.
    pub adds_more: bool,
    /// Folding order when the ribbon is too narrow: lowest folds first, and [`STAYS`] never.
    pub fold: u8,
}

/// The `fold` of a group that never becomes one button.
pub const STAYS: u8 = u8::MAX;

/// The type of the page shown, which says whether Draw has its drawing tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PageType {
    /// A page that is drawn: a schematic.
    #[default]
    Schematic,
    /// A single-line page: Draw's first tab has its tools.
    SingleLine,
    /// A generated page (a parts list, a terminal plan): nothing draws.
    Report,
    /// A panel layout page (shown in Panels ▸ 2D Layout).
    Panel,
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

const fn g(caption: &'static str, fold: u8, buttons: &'static [Button], tools: &'static [ToolGroup]) -> Group {
    Group { caption, buttons, tools, adds_more: true, fold }
}

/// A group of one of Draw's tabs: all of it is in its row, so its caption opens nothing until a narrow window takes a button
/// out of the row.
const fn tab(caption: &'static str, fold: u8, buttons: &'static [Button]) -> Group {
    Group { caption, buttons, tools: &[], adds_more: false, fold }
}

/// The groups of `tab` in `workspace`, on a page of `page` type (Draw's drawing tabs).
pub fn groups(workspace: Workspace, tab: Tab, page: PageType) -> &'static [Group] {
    if tab == Tab::View {
        return VIEW;
    }
    match workspace {
        Workspace::Draw => draw::groups(tab, page),
        Workspace::Panels => panels::groups(tab),
        Workspace::Devices => devices::groups(tab),
        Workspace::Terminals => terminals::groups(tab),
        Workspace::Plc => plc::groups(tab),
        Workspace::Wiring => wiring::groups(tab),
        Workspace::Calculations => calculations::groups(tab),
        Workspace::Release => release::groups(tab),
        Workspace::Library => library::groups(tab),
        Workspace::Simulation => simulation::groups(tab),
    }
}

/// The groups whose buttons' keys work while `tab` is shown: its own, and on one of Draw's drawing tabs those of them all.
pub(crate) fn keyed(workspace: Workspace, tab: Tab, page: PageType) -> Option<&'static [&'static [Group]]> {
    (workspace == Workspace::Draw && tab.draws() && page != PageType::Report).then_some(draw::DRAWING)
}

/// Every group of every tab, for the tests.
pub fn all() -> impl Iterator<Item = &'static Group> {
    let of = [draw::TABS, panels::TABS, devices::TABS, terminals::TABS, plc::TABS, wiring::TABS, calculations::TABS, release::TABS, library::TABS];
    [&[VIEW][..]].into_iter().chain(of).chain([simulation::TABS]).flatten().copied().flatten()
}
