//! The plugin's panels and workspace as it declares them to SolidCraft, the same as the manifest's `runtime.ui`.
//!
//! # Semantics
//! - SolidCraft asks for the declaration on every run and compares it with the manifest. It is written out here and not read
//!   from the manifest, as reading that would take much of the small budget SolidCraft gives the run on opening the workspace. A test holds the two the same.
//!
//! Excludes: what fills the panels (`waiting`, `links`).

use serde::Serialize;

/// The panel with the panels waiting and the last result, and the one with the devices.
pub const WAITING_PANEL: &str = "guide";
pub const DEVICES_PANEL: &str = "devices";

#[derive(Debug, Serialize)]
pub struct Ui {
    pub ui_version: u32,
    pub panels: &'static [Panel],
    pub workspaces: &'static [Workspace],
}

#[derive(Debug, Serialize)]
pub struct Panel {
    pub id: &'static str,
    pub title: &'static str,
    pub zones: &'static [Zone],
    pub layout: Layout,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Zone {
    Left,
    Right,
    Bottom,
}

#[derive(Debug, Serialize)]
pub struct Layout {
    pub root: u32,
    pub nodes: &'static [Node],
}

#[derive(Debug, Serialize)]
pub struct Node {
    pub widget: Widget,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Widget {
    Group(&'static [u32]),
    Text(&'static str),
    Toolbar(&'static [Button]),
    Table(Table),
    ItemList(List),
}

#[derive(Debug, Serialize)]
pub struct Button {
    pub label: &'static str,
    pub icon: Option<&'static str>,
    pub entry: &'static str,
}

/// A table of which one row can be picked.
#[derive(Debug, Serialize)]
pub struct Table {
    pub bind: &'static str,
    pub row_id: &'static str,
    pub columns: &'static [Column],
    pub select: Pick,
    pub on_select: Option<&'static str>,
    pub on_edit: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pick {
    Single,
}

#[derive(Debug, Serialize)]
pub struct Column {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct List {
    pub bind: &'static str,
    pub on_select: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Workspace {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub applies_to: &'static [Kind],
    pub ribbon: &'static [Tab],
    pub panels: &'static [(Zone, &'static [&'static str])],
    pub builtin_panels: &'static [&'static str],
    pub on_enter: Option<&'static str>,
    pub on_exit: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Part,
    Assembly,
    Drawing,
}

#[derive(Debug, Serialize)]
pub struct Tab {
    pub name: &'static str,
    pub groups: &'static [Group],
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub name: &'static str,
    pub entries: &'static [&'static str],
}

const fn node(widget: Widget) -> Node {
    Node { widget }
}

const fn button(label: &'static str, entry: &'static str) -> Button {
    Button { label, icon: None, entry }
}

const fn column(key: &'static str, label: &'static str) -> Column {
    Column { key, label, unit: None }
}

/// What the plugin declares.
pub const UI: Ui = Ui {
    ui_version: 1,
    panels: &[
        Panel {
            id: WAITING_PANEL,
            title: "ECAD Panel",
            zones: &[Zone::Right, Zone::Left],
            layout: Layout {
                root: 0,
                nodes: &[
                    node(Widget::Group(&[1, 2, 3, 4, 5, 6, 7, 8])),
                    node(Widget::Text("Panels waiting")),
                    node(Widget::Toolbar(&[button("Refresh", "refresh"), button("Import selected", "import-selected")])),
                    node(Widget::Table(Table {
                        bind: "/waiting",
                        row_id: "file",
                        columns: &[
                            column("project", "Project"),
                            column("panel", "Panel"),
                            column("devices", "Devices"),
                            column("exported", "Exported"),
                        ],
                        select: Pick::Single,
                        on_select: None,
                        on_edit: Some("import-selected"),
                    })),
                    node(Widget::Text("Last result")),
                    node(Widget::ItemList(List { bind: "/last_run", on_select: None })),
                    node(Widget::Text("Import into a new design. A double-click on a panel imports it too.")),
                    node(Widget::Text(
                        "Send drawing: draws the plate and the door as they are now and writes the drawing back for the same project in ECADCraft.",
                    )),
                    node(Widget::Text("Send again after any change. Your views, dimensions and notes on the drawing stay.")),
                ],
            },
        },
        Panel {
            id: DEVICES_PANEL,
            title: "ECAD Devices",
            zones: &[Zone::Bottom, Zone::Right, Zone::Left],
            layout: Layout {
                root: 0,
                nodes: &[
                    node(Widget::Group(&[1, 2, 3, 4])),
                    node(Widget::Toolbar(&[button("Assign", "assign"), button("Unassign", "unassign"), button("Refresh", "devices")])),
                    node(Widget::ItemList(List { bind: "/state", on_select: None })),
                    node(Widget::Table(Table {
                        bind: "/devices",
                        row_id: "id",
                        columns: &[
                            column("tag", "Tag"),
                            column("description", "Description"),
                            column("part_number", "Part number"),
                            column("location", "Location"),
                            column("part", "3D part"),
                        ],
                        select: Pick::Single,
                        on_select: Some("goto"),
                        on_edit: Some("goto"),
                    })),
                    node(Widget::Text(
                        "Click a device to go to its part. To assign: select the part in 3D, click the device, press Assign. After an undo, or a part added, copied or deleted, press Refresh.",
                    )),
                ],
            },
        },
    ],
    workspaces: &[Workspace {
        id: "ecad",
        name: "ECAD",
        icon: "ws_design",
        applies_to: &[Kind::Part, Kind::Assembly, Kind::Drawing],
        ribbon: &[Tab { name: "Panel", groups: &[Group { name: "ECAD Panel", entries: &["open-import", "open-drawing"] }] }],
        panels: &[(Zone::Right, &[WAITING_PANEL]), (Zone::Bottom, &[DEVICES_PANEL])],
        builtin_panels: &["browser"],
        on_enter: Some("refresh"),
        on_exit: None,
    }],
};
