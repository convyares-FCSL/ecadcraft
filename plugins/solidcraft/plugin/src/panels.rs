//! The plugin's panels as it declares them to SolidCraft, the same as the manifest's `runtime.ui`, and the entries that show and hide them.
//!
//! # Semantics
//! - SolidCraft asks for the declaration on every run and compares it with the manifest. It is written out here, so that no run has to
//!   read the manifest for it. A test holds the two the same.
//! - The three lists are a panel each, so that SolidCraft folds and sizes them one by one, and are shown and hidden together. All panels are
//!   closed until the person asks for them.
//! - SolidCraft opens a panel that is new to its column directly under the first one there, and those asked for in one run in the order of
//!   the hash of the plugin's id, the panel's and its zones. A panel of its own stands first on the right, if only a hidden one. So the ids are
//!   such that the devices are opened first and the cabinet last, which has the cabinet on top. A test holds that.
//! - SolidCraft gives the height of a column to the panel opened last first, and keeps the height the manifest names whatever is in the panel. So the
//!   cabinet has room for its five rows, the rails for three, and the devices ask for more than there is and get the rest.
//! - The entries `devices`, `messages` and `tags` change one thing over, `show-or-hide` sets any of them. SolidCraft does not tell a plugin
//!   what is open, so for a panel they go by what was chosen last ([`Shown`]): after one was closed with its ×, the first press hides what
//!   is hidden already or closes the others, and the second shows all. The tags are in the design, so theirs is always right.
//! - SolidCraft draws no plugin's button as pressed, so what became of the tags is said.
//!
//! Excludes: what fills the panels (`links`, `waiting`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::list::Pane;
use crate::{Error, Host, links, pick, record, tags};

/// The cabinet's own parts, the rails found, and the devices with the last message under them. The ids decide the order they open in.
pub const CABINET: &str = "cabinet-items";
pub const RAILS: &str = "rails";
pub const DEVICES: &str = "devices";
/// What the last run said, in full.
pub const MESSAGES: &str = "messages";

#[derive(Debug, Serialize)]
pub struct Ui {
    pub ui_version: u32,
    pub panels: &'static [Panel],
    /// None: the buttons are in groups of SolidCraft's own tabs, by the `slots` of the manifest.
    pub workspaces: &'static [()],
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
    Table(Table),
}

/// A table. Its cells are the only text that can change and has the whole width: a form's field keeps room for a label, and a bar has no
/// text but its per cent.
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

const fn node(widget: Widget) -> Node {
    Node { widget }
}

const fn column(key: &'static str, label: &'static str) -> Column {
    Column { key, label, unit: None }
}

/// A list whose rows go to their part.
const fn rows(columns: &'static [Column]) -> Node {
    let (on_select, on_edit) = (Some("goto"), Some("goto"));
    node(Widget::Table(Table { bind: "/rows", row_id: "id", columns, select: Pick::Single, on_select, on_edit }))
}

/// A panel in the column on the right.
const fn at_the_side(id: &'static str, title: &'static str, default_height: u32, nodes: &'static [Node]) -> Panel {
    Panel { id, title, zones: &[Zone::Right, Zone::Left], default_height, initially_visible: false, layout: Layout { root: 0, nodes } }
}

const OF_CABINET: &[Column] = &[column("part", "Part"), column("assigned", "Assigned")];
const OF_RAILS: &[Column] = &[column("rail", "Rail"), column("size", "Size"), column("location", "Location")];
const OF_DEVICES: &[Column] = &[column("device", "Device"), column("part", "Part"), column("location", "Location")];

/// The columns of the list `pane`, in the order of [`crate::list::Row::cells`].
pub fn columns(pane: Pane) -> &'static [Column] {
    match pane {
        Pane::Cabinet => OF_CABINET,
        Pane::Rails => OF_RAILS,
        Pane::Devices => OF_DEVICES,
    }
}

/// What the plugin declares. Its panels are closed at first, as SolidCraft docks any other as soon as the plugin loads.
pub const UI: Ui = Ui {
    ui_version: 1,
    panels: &[
        at_the_side(CABINET, "Cabinet", 274, &[rows(OF_CABINET)]),
        at_the_side(RAILS, "Rails", 202, &[rows(OF_RAILS)]),
        Panel {
            id: DEVICES,
            title: "Devices",
            zones: &[Zone::Right, Zone::Left],
            default_height: 1200,
            initially_visible: false,
            layout: Layout {
                root: 0,
                nodes: &[
                    node(Widget::Group(&[1, 2])),
                    rows(OF_DEVICES),
                    // SolidCraft keeps its room free, so that a long list scrolls above it.
                    node(Widget::Table(Table {
                        bind: "/status",
                        row_id: "id",
                        columns: &[column("text", "Last message")],
                        select: Pick::None,
                        on_select: None,
                        on_edit: None,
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
                    node(Widget::Text("After an undo, or a part added or deleted, press Import/Refresh.")),
                ],
            },
        },
    ],
    workspaces: &[],
};

/// Which panels are shown, as chosen last: the three lists together, and the messages. None is before anything was chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub devices: bool,
    pub messages: bool,
}

/// `devices`, `messages` or `tags`, which `what` is: show it when it is hidden, else hide it.
///
/// # Errors
/// As [`set`].
pub(crate) fn change_over(host: &mut dyn Host, what: &str) -> Result<Value, Error> {
    let last = host.panels_shown()?;
    let is_on = match what {
        "devices" => last.devices,
        "messages" => last.messages,
        _ => tags::is_on(&record::document(host)?),
    };
    set(host, &json!({what: !is_on}))
}

/// `show-or-hide`: show or hide the lists, the messages and the tags in the 3D view, each as `params` says and one left out not at all.
/// What is shown is filled as things are now.
///
/// # Errors
/// Whatever SolidCraft refuses, or as [`links::show`].
pub(crate) fn set(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let mut now = host.panels_shown()?;
    let mut said = Value::Null;
    if let Some(on) = params["tags"].as_bool() {
        let trouble = tags::turn(host, on)?.trouble;
        let status = format!("Tags {}", if on { "on" } else { "off" });
        said = json!(format!("{status}. {}", trouble.unwrap_or_default()).trim_end());
        pick::change(host, |k| k.status.clone_from(&status))?;
        host.show_status(&status);
    }
    if let Some(on) = params["devices"].as_bool() {
        if on {
            links::show(host, None)?;
        }
        for pane in Pane::ALL {
            host.show_panel(pane.panel(), on)?;
        }
        now.devices = on;
    }
    if let Some(on) = params["messages"].as_bool() {
        if on {
            let last = pick::kept(host)?.said;
            host.fill_messages(&last);
        }
        host.show_panel(MESSAGES, on)?;
        now.messages = on;
    }
    host.keep_panels_shown(now)?;
    let has_tags = tags::is_on(&record::document(host)?);
    Ok(json!({"devices": now.devices, "messages": now.messages, "tags": has_tags, "said": said}))
}
