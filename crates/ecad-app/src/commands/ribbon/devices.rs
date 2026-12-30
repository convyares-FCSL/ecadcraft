//! Devices' tabs: Devices, Parts list, Purchase list and Structure.

use super::lists::{ADD_ROW, DELETE_ROW, DUPLICATE_ROW, EXPORT, GO_TO, REPORT_GROUP, REPORT_UPDATE, SHOW};
use super::*;
use crate::commands::reach::Reach;
use ecad_electrical::lists::columns::ListKind;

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

impl StructureRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::Command;
        match self {
            StructureRun::AddLocation | StructureRun::AddFunction | StructureRun::AddUnder | StructureRun::AddBeside => Command("designationadd"),
            StructureRun::Remove | StructureRun::RemoveUnused => Command("designationremove"),
            StructureRun::Merge => Command("designationmerge"),
            StructureRun::MoveUp | StructureRun::MoveUnder | StructureRun::MoveTo => Command("designationmove"),
            StructureRun::MakeDefault => Command("projectprops"),
            StructureRun::ShowDevices => Command("devices"),
        }
    }
}

/// What a ribbon button of Devices \u{25b8} Parts list or Devices \u{25b8} Purchase list does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartsRun {
    /// Group by part, or back by location.
    Group,
    /// Add an item that is on no page.
    Item,
    /// Group by supplier, or not at all.
    Supplier,
    /// Group by the groups a person named, or not at all.
    MyGroups,
    /// Name a new group.
    NewGroup,
    /// Write the list to a CSV file.
    CsvFile,
}

impl PartsRun {
    /// What an agent runs to do the same.
    pub(crate) const fn reach(self) -> Reach {
        use Reach::Command;
        match self {
            PartsRun::Group | PartsRun::Supplier | PartsRun::MyGroups | PartsRun::CsvFile => Command("bom"),
            PartsRun::NewGroup => Command("bomgroup"),
            PartsRun::Item => Command("bomitem"),
        }
    }
}

/// The groups of `tab`.
pub(super) fn groups(tab: Tab) -> &'static [Group] {
    match tab {
        Tab::Structure => STRUCTURE,
        Tab::PartsList => PARTS_LIST,
        Tab::PurchaseList => PURCHASE_LIST,
        _ => DEVICES,
    }
}

/// Every tab's groups.
pub(crate) const TABS: &[&[Group]] = &[DEVICES, PARTS_LIST, PURCHASE_LIST, STRUCTURE];

/// The Devices list's row tools: Place draws what the device picked has still to draw.
const DEVICE_ROWS: Group =
    g("Rows", 4, &[ADD_ROW, b("Place", Icon::Pin, None, Run::Shell(ShellRun::Row(RowRun::Place))), DUPLICATE_ROW, DELETE_ROW], &[]);

pub(crate) const PARTS_CSV_FILE: Button = b("CSV file", Icon::Save, None, Run::Shell(ShellRun::Parts(PartsRun::CsvFile)));

/// A device list comes in here as well as going out.
const DEVICE_DATA: Group = g("Data", 2, &[b("Import", Icon::Folder, None, Run::Shell(ShellRun::ImportList(ListKind::Devices))), EXPORT], &[]);

/// Devices ▸ Devices.
pub(crate) const DEVICES: &[Group] = &[DEVICE_ROWS, GO_TO, SHOW, DEVICE_DATA, REPORT_GROUP];

/// [`DEVICES`] once a page shows the device list.
pub const DEVICES_ON_PAGE: &[Group] = &[DEVICE_ROWS, GO_TO, SHOW, DEVICE_DATA, REPORT_UPDATE];

/// Devices ▸ Parts list: put it in the book, then the tables' own.
const PARTS_LIST: &[Group] = &[PARTS_ROWS, PARTS_ORDER, PARTS_SHOW, PARTS_DATA, REPORT_GROUP];

/// [`PARTS_LIST`] once a page shows the list.
pub const PARTS_LIST_ON_PAGE: &[Group] = &[PARTS_ROWS, PARTS_ORDER, PARTS_SHOW, PARTS_DATA, REPORT_UPDATE];

const PARTS_ROWS: Group = g("Rows", 4, &[b("Add item", Icon::Plus, None, Run::Shell(ShellRun::Parts(PartsRun::Item)))], &[]);

/// The order a person gives the parts.
const PARTS_ORDER: Group = g(
    "Order",
    3,
    &[
        b("New group", Icon::Plus, None, Run::Shell(ShellRun::Parts(PartsRun::NewGroup))),
        b("My groups", Icon::Table, None, Run::Shell(ShellRun::Parts(PartsRun::MyGroups))),
    ],
    &[],
);

const BY_PART: Button = b("By part", Icon::Number, None, Run::Shell(ShellRun::Parts(PartsRun::Group)));

const PARTS_SHOW: Group = g("Show", 3, &[BY_PART], &[]);

/// Devices ▸ Purchase list: what is ordered from whom.
const PURCHASE_LIST: &[Group] = &[PARTS_ROWS, PARTS_ORDER, PURCHASE_SHOW, PARTS_DATA, REPORT_GROUP];

/// [`PURCHASE_LIST`] once a page shows the list.
pub const PURCHASE_LIST_ON_PAGE: &[Group] = &[PARTS_ROWS, PARTS_ORDER, PURCHASE_SHOW, PARTS_DATA, REPORT_UPDATE];

const PURCHASE_SHOW: Group = g("Show", 3, &[BY_PART, b("By supplier", Icon::Table, None, Run::Shell(ShellRun::Parts(PartsRun::Supplier)))], &[]);

const PARTS_DATA: Group = g("Data", 2, &[b("Export", Icon::Share, None, Run::Menu(Menu::ExportParts))], &[]);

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
];
