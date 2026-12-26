//! The plugin's panels as it declares them to SolidCraft, the same as the manifest's `runtime.ui`.
//!
//! # Semantics
//! - SolidCraft asks for the declaration on every run and compares it with the manifest. It is written out here, so that no run has to
//!   read the manifest for it. A test holds the two the same.
//! - Both panels are closed until the person asks for them with the entry `panels` ([`Shown`]). SolidCraft does not tell a plugin that one was
//!   closed with its ×, so what is kept is what was chosen last, for the ticks of the next form, and not what is open.
//!
//! - The form has a third tick for the tags in the 3D view, which are in the design and not in a panel: it stands as the design has them.
//!
//! Excludes: what fills the panel (`links`, `waiting`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Error, Host, links, pick, record, tags};

/// The list of what a part can be.
pub const PANEL: &str = "devices";
/// What the last run said, closed until the person opens it.
pub const MESSAGES: &str = "messages";

#[derive(Debug, Serialize)]
pub struct Ui {
    pub ui_version: u32,
    pub panels: &'static [Panel],
    /// None: the buttons are in a group of SolidCraft's own tab Assemble, by the `slots` of the manifest.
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

/// What the plugin declares. Its panels are closed at first, as SolidCraft docks any other as soon as the plugin loads.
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
                        columns: &[column("device", "Device"), column("part", "Location, part")],
                        select: Pick::Single,
                        on_select: Some("goto"),
                        on_edit: Some("goto"),
                    })),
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

/// Which panels are shown, as chosen last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub devices: bool,
    pub messages: bool,
}

/// What the form is ticked with before anything was chosen.
impl Default for Shown {
    fn default() -> Shown {
        Shown { devices: true, messages: false }
    }
}

/// What SolidCraft asks before it opens the form of `panels`, or runs it with a tick left out: the ticks as they were chosen last, and
/// whether the design has the tags.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn ticks(host: &mut dyn Host) -> Result<Value, Error> {
    let last = host.panels_shown()?;
    let has_tags = tags::is_on(&record::document(host)?);
    Ok(json!({"devices": {"default": last.devices}, "messages": {"default": last.messages}, "tags": {"default": has_tags}}))
}

/// `panels`: show or hide each panel, filled as things are now, and the tags in the 3D view.
///
/// # Errors
/// Whatever SolidCraft refuses, or as [`links::show`].
pub(crate) fn show(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let last = host.panels_shown()?;
    let tick = |key: &str, last: bool| params[key].as_bool().unwrap_or(last);
    let now = Shown { devices: tick("devices", last.devices), messages: tick("messages", last.messages) };
    // Left out, they stay as they are.
    let tagged = params["tags"].as_bool().map(|on| tags::turn(host, on)).transpose()?.unwrap_or_default();
    if now.devices {
        links::show(host, None)?;
    }
    if now.messages {
        let said = pick::kept(host)?.said;
        host.fill_messages(&said);
    }
    host.show_panel(PANEL, now.devices)?;
    host.show_panel(MESSAGES, now.messages)?;
    host.keep_panels_shown(now)?;
    let has_tags = tags::is_on(&record::document(host)?);
    Ok(json!({"devices": now.devices, "messages": now.messages, "tags": has_tags, "said": tagged.trouble}))
}
