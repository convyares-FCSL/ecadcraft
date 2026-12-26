//! The plugin's panels and workspace as it declares them to SolidCraft, the same as the manifest's `runtime.ui`.
//!
//! # Semantics
//! - SolidCraft asks for the declaration on every run and compares it with the manifest. It is written out here and not read
//!   from the manifest, as reading that would take much of the small budget SolidCraft gives the run on opening the workspace. A test holds the two the same.
//!
//! Excludes: what fills the panel (`links`, `waiting`).

use serde::Serialize;

/// The panel: the list of what a part can be, with the last result under it.
pub const PANEL: &str = "devices";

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
    /// The height it opens at, in points. The manifest alone tells SolidCraft: its records of a panel have no height.
    pub default_height: u32,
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
    Table(Table),
}

/// A table of which rows can be picked.
#[derive(Debug, Serialize)]
pub struct Table {
    pub bind: &'static str,
    /// The cell that names a row for the entries, in a table whose rows can be picked.
    pub row_id: &'static str,
    pub columns: &'static [Column],
    pub select: Pick,
    pub on_select: Option<&'static str>,
    pub on_edit: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pick {
    None,
    Single,
}

#[derive(Debug, Serialize)]
pub struct Column {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: Option<&'static str>,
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

const fn column(key: &'static str, label: &'static str) -> Column {
    Column { key, label, unit: None }
}

/// What the plugin declares.
pub const UI: Ui = Ui {
    ui_version: 1,
    panels: &[Panel {
        id: PANEL,
        title: "ECAD Devices",
        zones: &[Zone::Right, Zone::Left],
        default_height: 900,
        layout: Layout {
            root: 0,
            nodes: &[
                node(Widget::Group(&[2, 1, 3])),
                node(Widget::Table(Table {
                    bind: "/said",
                    row_id: "id",
                    columns: &[column("line", "Last result")],
                    select: Pick::None,
                    on_select: None,
                    on_edit: None,
                })),
                node(Widget::Table(Table {
                    bind: "/rows",
                    row_id: "id",
                    columns: &[column("tag", "Tag"), column("part_number", "Part number"), column("part", "3D part")],
                    select: Pick::Single,
                    on_select: Some("goto"),
                    on_edit: Some("goto"),
                })),
                node(Widget::Text("After an undo, or a part added or deleted, press Refresh.")),
            ],
        },
    }],
    workspaces: &[Workspace {
        id: "ecad",
        name: "ECAD",
        icon: "ws_design",
        applies_to: &[Kind::Part, Kind::Assembly, Kind::Drawing],
        ribbon: &[Tab {
            name: "ECAD",
            groups: &[
                Group { name: "Panel", entries: &["import-picked", "refresh", "send"] },
                Group { name: "Tag", entries: &["assign", "unassign", "assign-by-name", "make-box"] },
                Group { name: "Drawing", entries: &["detailed", "outline"] },
            ],
        }],
        panels: &[(Zone::Right, &[PANEL])],
        builtin_panels: &["browser"],
        on_enter: Some("open"),
        on_exit: None,
    }],
};
