//! The plugin's panels and workspace as it declares them to SolidCraft, the same as the manifest's `runtime.ui`.
//!
//! # Semantics
//! - SolidCraft asks for the declaration on every run and compares it with the manifest. It is written out here and not read
//!   from the manifest, as reading that would take much of the small budget SolidCraft gives the run on opening the workspace. A test holds the two the same.
//!
//! Excludes: what fills the panel (`links`, `waiting`).

use serde::Serialize;

/// The list of what a part can be.
pub const PANEL: &str = "devices";
/// What the last run said, closed until the person opens it.
pub const MESSAGES: &str = "messages";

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
    /// Whether it is open before the plugin opens it; told by the manifest alone as well.
    pub initially_visible: bool,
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
    Form(Form),
    Table(Table),
}

/// Lines that show a value and cannot be typed in. SolidCraft's fixed text cannot change, so what does is one of these.
#[derive(Debug, Serialize)]
pub struct Form {
    pub bind: &'static str,
    pub fields: &'static [Field],
}

/// A read-only line of text.
#[derive(Debug, Serialize)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: FieldKind,
    pub choices: &'static [&'static str],
    pub on_change: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldKind {
    Text,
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

/// The label of a field or a column that needs none: SolidCraft refuses an empty one and one of spaces. Its font has this character, with no width.
const NO_LABEL: &str = "\u{200b}";

/// What the plugin declares. Its panels are closed until the workspace opens them, as SolidCraft docks any other in Design too.
pub const UI: Ui = Ui {
    ui_version: 1,
    panels: &[
        Panel {
            id: PANEL,
            title: "Devices",
            zones: &[Zone::Right, Zone::Left],
            default_height: 1200,
            initially_visible: false,
            layout: Layout {
                root: 0,
                nodes: &[
                    node(Widget::Group(&[1, 2])),
                    node(Widget::Table(Table {
                        bind: "/rows",
                        row_id: "id",
                        columns: &[column("text", NO_LABEL)],
                        select: Pick::Single,
                        on_select: Some("goto"),
                        on_edit: Some("goto"),
                    })),
                    node(Widget::Form(Form {
                        bind: "/status",
                        fields: &[Field { key: "text", label: NO_LABEL, kind: FieldKind::Text, choices: &[], on_change: None }],
                    })),
                ],
            },
        },
        Panel {
            id: MESSAGES,
            title: "Messages",
            zones: &[Zone::Bottom, Zone::Right, Zone::Left],
            default_height: 160,
            initially_visible: false,
            layout: Layout {
                root: 0,
                nodes: &[
                    node(Widget::Group(&[1, 2])),
                    node(Widget::Table(Table {
                        bind: "/rows",
                        row_id: "id",
                        columns: &[column("text", "Last result")],
                        select: Pick::None,
                        on_select: None,
                        on_edit: None,
                    })),
                    node(Widget::Text("After an undo, or a part added or deleted, press Refresh.")),
                ],
            },
        },
    ],
    workspaces: &[Workspace {
        id: "ecad",
        name: "ECAD",
        icon: "ws_design",
        applies_to: &[Kind::Part, Kind::Assembly, Kind::Drawing],
        ribbon: &[Tab {
            name: "ECAD",
            groups: &[
                Group { name: "Panel", entries: &["import-picked", "refresh", "send", "messages"] },
                Group { name: "Tag", entries: &["assign", "unassign", "assign-by-name", "make-box"] },
                Group { name: "Drawing", entries: &["detailed", "outline"] },
            ],
        }],
        panels: &[(Zone::Right, &[PANEL]), (Zone::Bottom, &[MESSAGES])],
        builtin_panels: &["browser"],
        on_enter: Some("open"),
        on_exit: Some("leave"),
    }],
};
