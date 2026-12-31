//! Panels' tabs: Panels, Layout and 3D.

use super::devices::DEVICES;
use super::lists::REPORT_GROUP;
use super::*;
use crate::commands::reach::{self, Reach};
use ecad_electrical::panel::commands::{LabelSet, LookOrNone};
use ecad_model::objects::panel_labels::LabelShows;

/// What a row of the 2D Layout tab's label lists does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelRun {
    /// The labels that say this look like this: those of what is picked, or with nothing picked the whole page's.
    Look(LabelShows, LookOrNone),
    /// Label everything on the page with these, spread so that none overlaps.
    Auto(LabelSet),
}

impl LabelRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::Command;
        match self {
            LabelRun::Look(..) => Command("panellabel"),
            LabelRun::Auto(_) => Command("panelautoplace"),
        }
    }
}

/// What a Panels ribbon button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelsRun {
    /// Go to Panels ▸ Manage.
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

impl PanelsRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            PanelsRun::Manager | PanelsRun::Drawing | PanelsRun::Layout => Window(reach::VIEW),
            PanelsRun::OnItsPage => Window(reach::GO_TO),
            PanelsRun::Location => Command("designationadd"),
            PanelsRun::Enclosure => Command("enclosure"),
            PanelsRun::Page => Command("newpage"),
            PanelsRun::Export => Command("panelexport"),
            PanelsRun::UpdateFrom3d => Command("panelfrom3d"),
            PanelsRun::Detach => Command("paneldetach"),
            PanelsRun::Follow => Command("panelfollow"),
        }
    }
}

/// The parts of an enclosure that Panels ▸ Manage ▸ Detail draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailPart {
    Plate,
    Door,
    /// The other sides that have something on them, the inside of the door among them.
    Sides,
}

/// What a button of Panels ▸ Manage does to the enclosure picked, or to what is picked in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManageRun {
    /// Draw a part of the picked enclosure in Detail, or leave it out.
    Show(DetailPart),
    /// Draw a gland plate on the picked enclosure's layout page.
    GlandPlate,
    /// Place the picked device on the layout page.
    Place,
    /// Go to what is picked on its layout page.
    OnPanel,
    /// Copy what is picked, on its layout page.
    Duplicate,
    /// Delete what is picked, or take a device off the panel.
    Delete,
    /// The column chooser of Contents.
    Columns,
    /// Show the picked enclosure in Properties.
    Properties,
}

impl ManageRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::{Command, Window};
        match self {
            ManageRun::Show(_) | ManageRun::Columns | ManageRun::Properties => Window(reach::VIEW),
            ManageRun::OnPanel => Window(reach::GO_TO),
            ManageRun::GlandPlate => Command("fittedplate"),
            ManageRun::Place => Command("placefootprint"),
            ManageRun::Duplicate => Command("panelcopy"),
            ManageRun::Delete => Command("deletepanelitem"),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    match tab {
        Tab::Layout => LAYOUT,
        Tab::PanelsManager => PANELS_MANAGER,
        Tab::ThreeD => THREE_D,
        _ => DEVICES,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[LAYOUT, THREE_D, PANELS_MANAGER];

const fn label(name: &'static str, what: LabelShows, look: LookOrNone) -> Button {
    b(name, Icon::TextSlot, None, Run::Shell(ShellRun::PanelLabel(LabelRun::Look(what, look))))
}

const fn auto(name: &'static str, labels: LabelSet) -> Button {
    b(name, Icon::DeviceGrid, None, Run::Shell(ShellRun::PanelLabel(LabelRun::Auto(labels))))
}

pub(crate) const TAG_LOOKS: &[Button] = &[
    label("Inline", LabelShows::Tag, LookOrNone::Inline),
    label("Leader", LabelShows::Tag, LookOrNone::Leader),
    label("Balloon", LabelShows::Tag, LookOrNone::Balloon),
    label("Not shown", LabelShows::Tag, LookOrNone::None),
];

pub(crate) const BOM_REF_LOOKS: &[Button] = &[
    label("Balloon", LabelShows::BomRef, LookOrNone::Balloon),
    label("Leader", LabelShows::BomRef, LookOrNone::Leader),
    label("Inline", LabelShows::BomRef, LookOrNone::Inline),
    label("Not shown", LabelShows::BomRef, LookOrNone::None),
];

pub(crate) const AUTO_PLACE: &[Button] =
    &[auto("Tags", LabelSet::Tags), auto("BOM refs", LabelSet::BomRefs), auto("Tags and BOM refs", LabelSet::Both)];

/// Panels ▸ 2D Layout (and a panel layout page's tools): mount, place, annotate, modify.
pub(crate) const LAYOUT: &[Group] = &[
    g("Views", 1, &[b("Views", Icon::Table, None, Run::Shell(ShellRun::Views))], &[]),
    g(
        "Mount",
        4,
        &[
            b("Rail", Icon::Line, Some("tool.rail"), Run::Group(ToolGroup::Rail)),
            b("Trunking", Icon::Rectangle, Some("tool.trunking"), Run::Group(ToolGroup::Trunking)),
            b("Cut-out", Icon::Circle, Some("tool.cutout"), Run::Group(ToolGroup::CutOut)),
            b("Fitted plate", Icon::Rectangle, None, Run::Action("panel.fitted_plate")),
            more("Comb busbar", Icon::Connect, Run::Action("panel.busbar")),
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
            more("Note", Icon::Edit, Run::Action("panel.note")),
            more("Line", Icon::Pencil, Run::Action("draw.line")),
            more("Image", Icon::Image, Run::Action("draw.image")),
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
            in_panel(b("Mirror X", Icon::Mirror, Some("action.mirror"), Run::Action("edit.mirror"))),
            more("Mirror Y", Icon::Mirror, Run::Action("edit.mirror_y")),
            in_panel(b("Edit", Icon::Edit, Some("edit.properties"), Run::Shell(ShellRun::Properties))),
            more("Close up", Icon::Collapse, Run::Action("footprint.closeup")),
            more("Mirror in a line", Icon::Mirror, Run::Action("edit.mirror_line")),
            more("Trim", Icon::Disconnect, Run::Action("edit.trim")),
            more("Extend", Icon::Line, Run::Action("edit.extend")),
            more("Align in a row", Icon::TerminalBlock, Run::Action("edit.align_row")),
            more("Align in a column", Icon::TerminalBlockPin, Run::Action("edit.align_column")),
            more("Array", Icon::DeviceGrid, Run::Action("edit.array")),
            more("Match properties", Icon::Properties, Run::Action("edit.match")),
        ],
        &[],
    ),
    g(
        "This panel",
        1,
        &[
            b("Drawing from 3D", Icon::Cube, None, Run::Shell(ShellRun::Panels(PanelsRun::Drawing))),
            next_early("Other views", Icon::GoTo, Run::Action("footprint.goto")),
            more("New page", Icon::NewPage, Run::Shell(ShellRun::NewPage)),
            more("In Panels", Icon::Table, Run::Shell(ShellRun::Panels(PanelsRun::Manager))),
            more("Delete enclosure", Icon::Delete, Run::Shell(ShellRun::DeleteEnclosure)),
        ],
        &[],
    ),
];

/// The button that runs `run`.
const fn m(label: &'static str, icon: Icon, run: ManageRun) -> Button {
    b(label, icon, None, Run::Shell(ShellRun::Manage(run)))
}

/// Panels ▸ Manage: a group for each of its three panels. The keys of Duplicate and Delete are for the list clicked last.
const PANELS_MANAGER: &[Group] = &[
    g(
        "Enclosure",
        4,
        &[
            b("New location", Icon::Plus, None, Run::Shell(ShellRun::Panels(PanelsRun::Location))),
            b("Enclosure", Icon::Rectangle, None, Run::Shell(ShellRun::Panels(PanelsRun::Enclosure))),
            b("Panel page", Icon::NewPage, None, Run::Shell(ShellRun::Panels(PanelsRun::Page))),
            b("Its page", Icon::GoTo, None, Run::Shell(ShellRun::Panels(PanelsRun::OnItsPage))),
            b("Delete", Icon::Delete, Some("action.delete"), Run::Shell(ShellRun::DeleteEnclosure)),
            more("Drawing from 3D", Icon::Cube, Run::Shell(ShellRun::Panels(PanelsRun::Drawing))),
        ],
        &[],
    ),
    g(
        "Detail",
        2,
        &[
            m("Plate", Icon::Rectangle, ManageRun::Show(DetailPart::Plate)),
            m("inspector.panel_page.door", Icon::Rectangle, ManageRun::Show(DetailPart::Door)),
            m("Sides", Icon::Cube, ManageRun::Show(DetailPart::Sides)),
            m("Gland plate", Icon::Plus, ManageRun::GlandPlate),
        ],
        &[],
    ),
    g(
        "Contents",
        3,
        &[
            m("Place", Icon::Pin, ManageRun::Place),
            m("On panel", Icon::GoTo, ManageRun::OnPanel),
            Button { key: Some("action.duplicate"), ..m("Duplicate", Icon::Duplicate, ManageRun::Duplicate) },
            Button { key: Some("action.delete"), ..m("Delete", Icon::Delete, ManageRun::Delete) },
            m("Columns", Icon::Table, ManageRun::Columns),
        ],
        &[],
    ),
    REPORT_GROUP,
];

/// Panels ▸ 3D: a panel's way to its 3D design and back onto its layout page.
const THREE_D: &[Group] = &[
    g(
        "SolidCraft",
        3,
        &[
            b("Export for 3D", Icon::Share, None, Run::Shell(ShellRun::Panels(PanelsRun::Export))),
            b("Update from 3D", Icon::History, None, Run::Shell(ShellRun::Panels(PanelsRun::UpdateFrom3d))),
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
    g("Views", 1, &[b("Views", Icon::Table, None, Run::Shell(ShellRun::Views))], &[]),
    g("Help", 1, &[b("panels.three_d.about", Icon::Info, None, Run::Shell(ShellRun::AboutLink))], &[]),
];
