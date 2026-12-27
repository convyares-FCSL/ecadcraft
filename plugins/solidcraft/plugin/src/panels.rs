//! The plugin's panels as it declares them to SolidCraft, the same as the manifest's `runtime.ui`, and the entries that show and hide them.
//!
//! # Semantics
//! - SolidCraft asks for the declaration on every run and compares it with the manifest. It is written out here, so that no run has to
//!   read the manifest for it. A test holds the two the same.
//! - **Devices** has all that a part is assigned to in one table, with nothing under it, so that it always has the panel's whole height.
//!   **Rails**, the rails found, and **Messages**, what the last run said, are panels of their own, and each has its button.
//! - Messages has the message in one row of a list, whole, as SolidCraft alone knows how wide the panel is and breaks the lines itself.
//! - Messages is open from the start, as nothing else in the panels says what a run did. SolidCraft remembers a panel that was closed under an
//!   earlier version, so the first run that says something opens it too ([`show_messages_once`]). After that it is as the person left it.
//! - SolidCraft puts a new panel directly under the first one on the side that its zones name first, and remembers from then on where the person
//!   has it. It goes by the id and the zones, so changing either loses the place.
//! - The entries `devices`, `rails`, `messages` and `tags` change one thing over, `show-or-hide` sets any of them. SolidCraft does not tell a
//!   plugin what is open, so for a panel they go by what was chosen last ([`Shown`]): after one was closed with its ×, the first press hides
//!   what is hidden already, and the second shows it. The tags are in the design, so theirs is always right.
//! - SolidCraft draws no plugin's button as pressed, so what became of the tags is said.
//!
//! Excludes: what fills the panels (`links`, `waiting`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::list::Pane;
use crate::{Error, Host, links, pick, record, tags};

/// The cabinet and the devices, to assign parts to.
pub const DEVICES: &str = "devices";
/// The rails found.
pub const RAILS: &str = "rails";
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
    ItemList(ItemList),
    Table(Table),
}

/// A list of rows with one text each, their `label`. SolidCraft breaks a row's text into as many lines as the panel's width needs, which it does
/// for no other text that can change: a table's cell and a form's field cut it off. It scrolls when the panel is lower than the text.
#[derive(Debug, Serialize)]
pub struct ItemList {
    pub bind: &'static str,
    pub on_select: Option<&'static str>,
}

/// A table.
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

const OF_RAILS: &[Column] = &[column("rail", "Rail"), column("size", "Size"), column("location", "Location")];
const OF_DEVICES: &[Column] = &[column("device", "Device"), column("part", "Part"), column("location", "Location")];

/// The columns of the list `pane`, in the order of [`crate::list::Row::cells`].
pub fn columns(pane: Pane) -> &'static [Column] {
    match pane {
        Pane::Rails => OF_RAILS,
        Pane::Devices => OF_DEVICES,
    }
}

/// What the plugin declares. The lists are closed at first, as SolidCraft docks any other panel as soon as the plugin loads.
pub const UI: Ui = Ui {
    ui_version: 1,
    panels: &[
        Panel {
            id: DEVICES,
            title: "Devices",
            zones: &[Zone::Right, Zone::Left],
            default_height: 1200,
            initially_visible: false,
            layout: Layout { root: 0, nodes: &[rows(OF_DEVICES)] },
        },
        Panel {
            id: RAILS,
            title: "Rails",
            zones: &[Zone::Left, Zone::Right],
            default_height: 202,
            initially_visible: false,
            layout: Layout { root: 0, nodes: &[rows(OF_RAILS)] },
        },
        Panel {
            id: MESSAGES,
            title: "Messages",
            zones: &[Zone::Bottom, Zone::Right, Zone::Left],
            default_height: 160,
            initially_visible: true,
            layout: Layout {
                root: 0,
                nodes: &[
                    node(Widget::Group(&[1, 2])),
                    node(Widget::ItemList(ItemList { bind: "/rows", on_select: None })),
                    node(Widget::Text("After an undo, or a part added or deleted, press Import/Refresh.")),
                ],
            },
        },
    ],
    workspaces: &[],
};

/// Which panels are shown, as chosen last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub devices: bool,
    pub rails: bool,
    /// None is before it was shown or chosen: SolidCraft opens it by itself then.
    pub messages: Option<bool>,
}

/// `devices`, `rails`, `messages` or `tags`, which `what` is: show it when it is hidden, else hide it.
///
/// # Errors
/// As [`set`].
pub(crate) fn change_over(host: &mut dyn Host, what: &str) -> Result<Value, Error> {
    let last = host.panels_shown()?;
    let is_on = match what {
        "devices" => last.devices,
        "rails" => last.rails,
        "messages" => last.messages.unwrap_or(true),
        _ => tags::is_on(&record::document(host)?),
    };
    set(host, &json!({what: !is_on}))
}

/// `show-or-hide`: show or hide the two lists, the messages and the tags in the 3D view, each as `params` says and one left out not at all.
/// What is shown is filled as things are now. A design with no panel's devices is said to be one, with what to do.
///
/// # Errors
/// Whatever SolidCraft refuses, or as [`links::show`].
pub(crate) fn set(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let mut now = host.panels_shown()?;
    let mut said: Vec<String> = Vec::new();
    if let Some(on) = params["tags"].as_bool() {
        said.push(format!("Tags {}.", if on { "on" } else { "off" }));
        said.extend(tags::turn(host, on)?.trouble);
    }
    let (devices, rails) = (params["devices"].as_bool(), params["rails"].as_bool());
    if devices == Some(true) || rails == Some(true) {
        let list = links::show(host)?;
        if list["devices"].is_null() {
            said.extend(list["said"].as_str().map(str::to_string));
        }
    }
    if let Some(on) = devices {
        host.show_panel(DEVICES, on)?;
        now.devices = on;
    }
    if let Some(on) = rails {
        host.show_panel(RAILS, on)?;
        now.rails = on;
    }
    if let Some(on) = params["messages"].as_bool() {
        if on {
            let last = pick::kept(host)?.said;
            host.fill_messages(&last);
        }
        host.show_panel(MESSAGES, on)?;
        now.messages = Some(on);
    }
    host.keep_panels_shown(now)?;
    let has_tags = tags::is_on(&record::document(host)?);
    let said = if said.is_empty() { Value::Null } else { json!(said.join(" ")) };
    Ok(json!({"devices": now.devices, "rails": now.rails, "messages": now.messages.unwrap_or(true), "tags": has_tags, "said": said}))
}

/// Open Messages unless it was opened or chosen before.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn show_messages_once(host: &mut dyn Host) -> Result<(), Error> {
    let shown = host.panels_shown()?;
    if shown.messages.is_some() {
        return Ok(());
    }
    host.show_panel(MESSAGES, true)?;
    host.keep_panels_shown(Shown { messages: Some(true), ..shown })
}
